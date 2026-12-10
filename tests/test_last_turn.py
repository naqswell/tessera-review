"""Last Turn snapshots preserve Git state and keep readable, self-contained patches."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class LastTurn(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='tessera turn ')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.repo = (self.base / 'worktree').resolve(); self.repo.mkdir()
        self.git('init', '-qb', 'task/test')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 't@example.invalid')
        (self.repo / '.gitignore').write_text('ignored.txt\n')
        (self.repo / 'file.txt').write_text('base\nsecond\n')
        self.git('add', '.')
        self.git('commit', '-qm', 'base')
        self.state = self.base / 'state'
        self.env = {**os.environ, 'XDG_STATE_HOME': str(self.state),
                    'TESSERA_REVIEW_RUNTIME': str(ROOT / 'target/debug/tessera-review'),
                    'TESSERA_PLANNOTATOR': '/bin/false',
                    'TESSERA_LAST_TURN_GRACE_MS': '0'}
        link = self.base / 'bin/pln'; link.parent.mkdir()
        link.symlink_to(ROOT / 'bin/pln'); self.pln = str(link)

    def git(self, *args, check=True):
        result = subprocess.run(['git', '-C', str(self.repo), *args],
                                capture_output=True, text=True)
        if check:
            self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def bind(self, host='codex', session='thread-1'):
        root = str(self.repo)
        digest = hashlib.sha256(root.encode()).hexdigest()
        folder = self.state / 'tessera/review/bindings'; folder.mkdir(parents=True, exist_ok=True)
        (folder / f'{digest}.json').write_text(json.dumps({
            'version': 1, 'worktree': root, 'to': {'host': host, 'session': session},
        }))

    def hook(self, event, session='thread-1', harness='codex', **fields):
        payload = {'session_id': session, 'cwd': str(self.repo), **fields}
        if harness == 'codex':
            payload['hook_event_name'] = event
        else:
            payload['event'] = event
        result = subprocess.run([self.pln, 'turn', 'hook', harness], cwd=self.repo,
                                env=self.env, input=json.dumps(payload),
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result

    def current(self):
        result = subprocess.run([self.pln, 'turn', 'current', '--json'], cwd=self.repo,
                                env=self.env, capture_output=True, text=True, timeout=20)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def snapshot(self):
        return (self.git('rev-parse', '--show-toplevel').strip(),
                self.git('symbolic-ref', '-q', 'HEAD').strip(),
                self.git('rev-parse', 'HEAD').strip(),
                self.git('status', '--porcelain=v2', '--untracked-files=all'),
                self.git('diff', '--cached', '--binary'))

    def test_snapshot_preserves_git_state_and_retains_a_readable_patch(self):
        self.bind()
        (self.repo / 'file.txt').write_text('base\nSTAGED\n')
        self.git('add', 'file.txt')
        (self.repo / 'file.txt').write_text('base\nSTAGED\nunstaged\n')
        (self.repo / 'new.txt').write_text('untracked\n')
        (self.repo / 'ignored.txt').write_text('do not capture\n')
        before = self.snapshot()
        self.hook('UserPromptSubmit', turn_id='turn-1')
        running = self.current()
        self.assertEqual(running['current']['status'], 'running')
        self.assertEqual(running['latest']['status'], 'running')
        self.assertEqual(before, self.snapshot())
        (self.repo / 'file.txt').write_text('base\nSTAGED\nchanged during turn\n')
        (self.repo / 'new.txt').write_text('untracked changed\n')
        self.hook('Stop', turn_id='turn-1')
        state = self.current()
        self.assertEqual(state['latest']['status'], 'completed')
        self.assertEqual(state['latest']['boundary'], 'prompt-stop')
        patch_path = Path(state['latest']['patch'])
        self.assertTrue(patch_path.exists())
        patch = patch_path.read_text()
        self.assertIn('changed during turn', patch)
        self.assertIn('untracked changed', patch)
        self.assertNotIn('do not capture', patch)
        self.assertEqual(before, self.snapshot())
        # The patch itself remains the durable review artifact.
        self.git('gc', '--prune=now')
        self.assertTrue(patch_path.exists())
        self.assertIn('changed during turn', patch_path.read_text())
        self.assertEqual(len(state['latest']['files']), 2)

    def test_steering_keeps_the_first_baseline_and_stop_resume_keeps_one_iteration(self):
        self.bind()
        self.hook('UserPromptSubmit', turn_id='turn-1')
        first = self.current()['current']['id']
        (self.repo / 'file.txt').write_text('base\none\n')
        self.hook('UserPromptSubmit', turn_id='turn-1')
        mid = self.current()['current']
        self.assertEqual(mid['id'], first)
        (self.repo / 'file.txt').write_text('base\ntwo\n')
        self.env['TESSERA_LAST_TURN_GRACE_MS'] = '5000'
        self.hook('Stop', turn_id='turn-1')
        self.assertEqual(self.current()['latest']['status'], 'stopping')
        # A Stop continuation within the grace window reopens the same iteration.
        self.hook('UserPromptSubmit', turn_id='turn-1')
        resumed = self.current()['current']
        self.assertEqual(resumed['id'], first)
        (self.repo / 'file.txt').write_text('base\nthree\n')
        self.hook('Stop', turn_id='turn-1')
        self.env['TESSERA_LAST_TURN_GRACE_MS'] = '0'
        latest = self.current()['latest']
        self.assertEqual(latest['id'], first)
        self.assertEqual(latest['status'], 'completed')
        patch = Path(latest['patch']).read_text()
        self.assertIn('three', patch)

    def test_interrupt_and_failure_keep_available_changes(self):
        self.bind()
        self.hook('UserPromptSubmit', turn_id='turn-1')
        (self.repo / 'file.txt').write_text('base\ninterrupted\n')
        self.hook('Interrupt', turn_id='turn-1')
        state = self.current()['latest']
        self.assertEqual(state['status'], 'interrupted')
        self.assertIn('interrupted', Path(state['patch']).read_text())
        self.bind('opencode', 'ses_one')
        self.hook('prompt', session='ses_one', harness='opencode')
        (self.repo / 'file.txt').write_text('base\nfailed but saved\n')
        self.hook('failed', session='ses_one', harness='opencode', reason='provider error')
        failed = self.current()['latest']
        self.assertEqual(failed['status'], 'failed')
        self.assertIn('failed but saved', Path(failed['patch']).read_text())


    def test_tracked_ignored_and_filtered_content_are_captured_as_worktree_bytes(self):
        (self.repo / 'ignored.txt').write_text('tracked base\n')
        self.git('add', '-f', 'ignored.txt'); self.git('commit', '-qm', 'tracked ignored')
        (self.repo / '.gitattributes').write_text('filtered.txt filter=redact\n')
        self.git('config', 'filter.redact.clean', 'sed s/SECRET/REDACTED/g')
        (self.repo / 'filtered.txt').write_text('safe\n')
        self.git('add', '.gitattributes', 'filtered.txt'); self.git('commit', '-qm', 'filter')
        self.bind()
        before_fsck = self.git('fsck', '--unreachable', '--no-reflogs')
        self.hook('UserPromptSubmit', turn_id='turn-1')
        (self.repo / 'ignored.txt').write_text('tracked changed\n')
        (self.repo / 'filtered.txt').write_text('SECRET\n')
        self.hook('Stop', turn_id='turn-1')
        state = self.current()['latest']
        patch = Path(state['patch']).read_text()
        self.assertIn('tracked changed', patch)
        self.assertIn('SECRET', patch)
        self.assertNotIn('REDACTED', patch)
        self.assertNotIn('tracked changed', self.git('fsck', '--unreachable', '--no-reflogs'))
        self.assertEqual(before_fsck, '')

    def test_unreadable_file_marks_the_snapshot_incomplete(self):
        self.bind()
        (self.repo / 'file.txt').chmod(0)
        try:
            self.hook('UserPromptSubmit', turn_id='turn-1')
        finally:
            (self.repo / 'file.txt').chmod(0o644)
        state = self.current()['latest']
        self.assertEqual(state['status'], 'incomplete')
        self.assertIn('snapshot', state['error'].lower())
        self.assertIsNone(state['patch'])


    def test_repeated_opencode_idle_does_not_create_spurious_incomplete_records(self):
        self.bind('opencode', 'ses_one')
        self.hook('prompt', session='ses_one', harness='opencode')
        (self.repo / 'file.txt').write_text('base\nopencode\n')
        self.hook('idle', session='ses_one', harness='opencode')
        idle = self.current()['latest']
        self.assertEqual(idle['status'], 'completed')
        self.assertEqual(idle['boundary'], 'execution-idle')
        self.hook('idle', session='ses_one', harness='opencode')
        rows = json.loads(subprocess.run([self.pln, 'turn', 'list', '--json'], cwd=self.repo,
                                         env=self.env, capture_output=True, text=True).stdout)['iterations']
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]['status'], 'completed')


    def test_hook_uses_the_payload_cwd_outside_a_git_worktree(self):
        self.bind()
        payload = {'session_id': 'thread-1', 'cwd': str(self.repo),
                   'hook_event_name': 'UserPromptSubmit', 'turn_id': 'turn-1'}
        result = subprocess.run([self.pln, 'turn', 'hook', 'codex'], cwd=self.base,
                                env=self.env, input=json.dumps(payload),
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.current()['latest']['status'], 'running')


    def test_session_end_after_failed_stop_is_not_reported_complete(self):
        self.bind()
        self.hook('UserPromptSubmit', turn_id='turn-1')
        (self.repo / 'file.txt').chmod(0)
        try:
            self.hook('Stop', turn_id='turn-1')
        finally:
            (self.repo / 'file.txt').chmod(0o644)
        self.hook('SessionEnd', turn_id='turn-1')
        state = self.current()['latest']
        self.assertEqual(state['status'], 'incomplete')
        self.assertIsNone(state['patch'])
        self.assertIsNotNone(state['error'])


    def test_interrupt_with_unavailable_snapshot_still_persists_interrupted(self):
        self.bind()
        self.hook('UserPromptSubmit', turn_id='turn-1')
        (self.repo / 'file.txt').chmod(0)
        try:
            self.hook('Interrupt', turn_id='turn-1')
        finally:
            (self.repo / 'file.txt').chmod(0o644)
        state = self.current()['latest']
        self.assertEqual(state['status'], 'interrupted')
        self.assertIsNotNone(state['error'])

    def test_unassigned_and_mismatched_hooks_are_visible(self):
        # No assignment: the hook is silent on stdout/stderr, but not stateful.
        self.hook('prompt', session='ses_none', harness='opencode', turn_id='t1')
        unassigned = self.current()
        self.assertIsNone(unassigned['assigned'])
        self.assertEqual(unassigned['count'], 0)
        self.assertEqual(unassigned['last_ignored']['reason'], 'not-assigned')
        self.assertEqual(unassigned['last_ignored']['session'], 'ses_none')

        # A different exact session is visible as a mismatch, not as an empty state.
        self.bind(host='codex', session='thread-1')
        self.hook('idle', session='ses_none', harness='opencode', turn_id='t2')
        mismatch = self.current()
        self.assertEqual(mismatch['assigned'], {'host': 'codex', 'session': 'thread-1'})
        self.assertEqual(mismatch['last_ignored']['reason'], 'session-mismatch')
        self.assertEqual(mismatch['last_ignored']['session'], 'ses_none')
        self.assertEqual(mismatch['last_ignored']['assigned']['host'], 'codex')

        # A matching capture clears the ignored diagnostic.
        self.bind(host='opencode', session='ses_none')
        self.hook('prompt', session='ses_none', harness='opencode', turn_id='t3')
        (self.repo / 'file.txt').write_text('base\ncaptured\n')
        self.hook('idle', session='ses_none', harness='opencode', turn_id='t3')
        captured = self.current()
        self.assertIsNone(captured['last_ignored'])
        self.assertEqual(captured['latest']['status'], 'completed')

    def test_bind_sets_an_exact_session_without_a_connected_inbox(self):
        result = subprocess.run([self.pln, 'agent', '--bind', 'opencode', 'ses_manual'],
                                cwd=self.repo, env=self.env, capture_output=True, text=True, timeout=20)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('ses_manual', result.stdout)
        assigned = self.current()
        self.assertEqual(assigned['assigned'], {'host': 'opencode', 'session': 'ses_manual'})
        self.assertIsNone(assigned['last_ignored'])
        self.hook('prompt', session='ses_manual', harness='opencode', turn_id='manual-1')
        (self.repo / 'file.txt').write_text('base\nmanual\n')
        self.hook('idle', session='ses_manual', harness='opencode', turn_id='manual-1')
        self.assertEqual(self.current()['latest']['status'], 'completed')
        bad = subprocess.run([self.pln, 'agent', '--bind', 'opencode', 'bad session'],
                             cwd=self.repo, env=self.env, capture_output=True, text=True, timeout=20)
        self.assertNotEqual(bad.returncode, 0)
        self.assertIn('Invalid session', bad.stderr + bad.stdout)

    def test_other_sessions_and_unassigned_worktrees_are_ignored(self):
        self.bind()
        self.hook('UserPromptSubmit', session='other-thread', turn_id='turn-1')
        self.assertIsNone(self.current()['latest'])
        self.hook('Stop', session='other-thread', turn_id='turn-1')
        self.assertIsNone(self.current()['latest'])
        (self.state / 'tessera/review/bindings').rename(self.base / 'bindings-away')
        self.hook('UserPromptSubmit', turn_id='turn-1')
        self.assertIsNone(self.current()['latest'])


    def test_reassignment_finalizes_the_old_iteration_instead_of_merging_it(self):
        self.bind('codex', 'thread-1')
        self.hook('UserPromptSubmit', session='thread-1', turn_id='turn-1')
        (self.repo / 'file.txt').write_text('base\nlegacy\n')
        self.bind('codex', 'thread-2')
        self.hook('UserPromptSubmit', session='thread-2', turn_id='turn-2')
        (self.repo / 'file.txt').write_text('base\nreplacement\n')
        self.hook('Stop', session='thread-2', turn_id='turn-2')
        result = subprocess.run([self.pln, 'turn', 'list', '--json'], cwd=self.repo,
                                env=self.env, capture_output=True, text=True, timeout=20)
        rows = json.loads(result.stdout)['iterations']
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[0]['session'], 'thread-2')
        self.assertEqual(rows[0]['status'], 'completed')
        self.assertEqual(rows[1]['session'], 'thread-1')
        self.assertEqual(rows[1]['status'], 'incomplete')
        self.assertIn('legacy', Path(rows[1]['patch']).read_text())
        self.assertIn('replacement', Path(rows[0]['patch']).read_text())


    def test_clearing_assignment_during_work_marks_the_iteration_incomplete(self):
        self.bind()
        self.hook('UserPromptSubmit', turn_id='turn-1')
        (self.repo / 'file.txt').write_text('base\norphaned\n')
        digest = hashlib.sha256(str(self.repo).encode()).hexdigest()
        (self.state / 'tessera/review/bindings' / f'{digest}.json').unlink()
        state = self.current()['latest']
        self.assertEqual(state['status'], 'incomplete')
        self.assertIn('orphaned', Path(state['patch']).read_text())
        self.assertIn('assignment changed', state['error'].lower())


    def test_referenced_stopped_patch_is_not_replaced_by_a_new_prompt(self):
        self.bind()
        self.env['TESSERA_LAST_TURN_GRACE_MS'] = '5000'
        self.hook('UserPromptSubmit', turn_id='turn-1')
        (self.repo / 'file.txt').write_text('base\nreferenced\n')
        self.hook('Stop', turn_id='turn-1')
        old = self.current()['latest']
        self.assertEqual(old['status'], 'stopping')
        self.assertEqual(subprocess.run([self.pln, 'turn', 'reference', old['id']], cwd=self.repo,
                                        env=self.env, capture_output=True).returncode, 0)
        self.hook('UserPromptSubmit', turn_id='turn-2')
        rows = json.loads(subprocess.run([self.pln, 'turn', 'list', '--json'], cwd=self.repo,
                                         env=self.env, capture_output=True, text=True).stdout)['iterations']
        self.assertEqual(len(rows), 2)
        self.assertEqual(rows[1]['id'], old['id'])
        self.assertEqual(rows[1]['status'], 'completed')
        self.assertTrue(Path(rows[1]['patch']).exists())
        self.assertIn('referenced', Path(rows[1]['patch']).read_text())

    def test_retention_keeps_latest_limit_and_referenced_patches(self):
        self.bind()
        self.env['TESSERA_LAST_TURN_LIMIT'] = '2'
        ids = []
        for index in range(3):
            self.hook('UserPromptSubmit', turn_id=f'turn-{index}')
            (self.repo / 'file.txt').write_text(f'base\n{index}\n')
            self.hook('Stop', turn_id=f'turn-{index}')
            ids.append(self.current()['latest']['id'])
        listed = self.current()
        result = subprocess.run([self.pln, 'turn', 'list', '--json'], cwd=self.repo,
                                env=self.env, capture_output=True, text=True, timeout=20)
        self.assertEqual(result.returncode, 0, result.stderr)
        rows = json.loads(result.stdout)['iterations']
        self.assertEqual(len(rows), 2)
        self.assertEqual([row['id'] for row in rows], [ids[2], ids[1]])
        # Referenced versions survive the limit.
        self.assertEqual(subprocess.run([self.pln, 'turn', 'reference', ids[1]], cwd=self.repo,
                                        env=self.env, capture_output=True).returncode, 0)
        self.hook('UserPromptSubmit', turn_id='turn-4')
        (self.repo / 'file.txt').write_text('base\nfour\n')
        self.hook('Stop', turn_id='turn-4')
        rows = json.loads(subprocess.run([self.pln, 'turn', 'list', '--json'], cwd=self.repo,
                                         env=self.env, capture_output=True, text=True).stdout)['iterations']
        self.assertIn(ids[1], [row['id'] for row in rows])


if __name__ == '__main__':
    unittest.main()