"""Editor notes stay local until one explicit batch reaches the assigned Inbox session."""
import http.server
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import unittest

ROOT = Path(__file__).resolve().parents[1]


class EditorNotes(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='tessera notes ')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.repo = self.base / 'worktree'; self.repo.mkdir()
        subprocess.run(['git', 'init', '-qb', 'task/test', str(self.repo)], check=True, capture_output=True)
        subprocess.run(['git', '-C', str(self.repo), 'config', 'user.name', 'Test'], check=True)
        subprocess.run(['git', '-C', str(self.repo), 'config', 'user.email', 't@example.invalid'], check=True)
        (self.repo / 'file.txt').write_text('BASE\nsecond\nthird\n')
        self.git('add', 'file.txt'); self.git('commit', '-qm', 'base')
        self.rows = [{'project': {'root': str(self.repo), 'name': 'test'},
                      'sessions': [{'host': 'codex', 'session': 'explicit-session'}]}]
        self.messages = {}; self.posts = []; self.lose_response = False
        owner = self
        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *args): pass
            def answer(self, value):
                data = json.dumps(value).encode(); self.send_response(200)
                self.send_header('Content-Length', str(len(data))); self.end_headers(); self.wfile.write(data)
            def do_GET(self):
                if self.path.endswith('/sessions'):
                    self.answer({'projects': owner.rows, 'serverSession': 'nonce'})
                else:
                    self.answer({'serverSession': 'nonce'})
            def do_POST(self):
                value = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if value.get('serverSession') != 'nonce':
                    self.send_error(409); return
                owner.posts.append(value)
                result = owner.messages.setdefault(value['idempotency_key'],
                    {'thread_id': 'msg_notes', 'message': {'to': value['to']}})
                if owner.lose_response:
                    owner.lose_response = False; self.close_connection = True; return
                self.answer(result)
        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.addCleanup(server.server_close); self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        native = self.base / 'native'
        native.write_text('#!/usr/bin/python3\nimport json,os,sys\n'
            'if sys.argv[1:3]==["inbox","status"]: print(json.dumps({"running":True,"port":int(os.environ["TEST_PORT"])}))\n'
            'else: print(json.dumps({"decision":"dismissed","message":""}))\n')
        native.chmod(0o700)
        self.env = {**os.environ, 'XDG_STATE_HOME': str(self.base / 'state'),
                    'TESSERA_PLANNOTATOR': str(native),
                    'TESSERA_REVIEW_RUNTIME': str(ROOT / 'target/debug/tessera-review'),
                    'TEST_PORT': str(server.server_port)}
        link = self.base / 'bin/pln'; link.parent.mkdir(); link.symlink_to(ROOT / 'bin/pln'); self.pln = str(link)

    def git(self, *args):
        return subprocess.run(['git', '-C', str(self.repo), *args], check=True,
                              capture_output=True, text=True).stdout

    def call(self, *args, data=None):
        return subprocess.run([self.pln, *args], cwd=self.repo, env=self.env,
                              input=data, capture_output=True, text=True, timeout=20)

    def bind(self):
        result = self.call('agent', 'codex', 'explicit-session')
        self.assertEqual(result.returncode, 0, result.stderr)

    def add(self, path='file.txt', side='new', lines=(1, 1), excerpt='BASE',
            text='Fix this', revision=None):
        revision = revision or {'kind': 'file', 'label': 'Working tree',
                                'right': {'source': 'working'}}
        result = self.call('note', 'add', data=json.dumps({
            'path': path, 'side': side, 'line_start': lines[0], 'line_end': lines[1],
            'excerpt': excerpt, 'text': text, 'revision': revision,
        }))
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)['draft']

    def snapshot(self):
        return (self.git('rev-parse', 'HEAD'), self.git('symbolic-ref', '-q', 'HEAD'),
                self.git('status', '--porcelain=v2', '--untracked-files=all'),
                self.git('diff', '--cached', '--binary'))

    def notes(self):
        result = self.call('note', 'list', '--json')
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def send(self, ids=None):
        data = json.dumps({'ids': ids} if ids is not None else {})
        result = self.call('note', 'send', data=data)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def test_save_never_sends_and_explicit_batch_keeps_context(self):
        self.bind()
        before = self.snapshot()
        draft = self.add(text='Please rename this')
        self.assertFalse(self.posts)
        self.assertEqual(before, self.snapshot(), 'saving changed Git state')
        listed = self.notes()
        self.assertEqual(len(listed['drafts']), 1)
        self.assertEqual(listed['recipient']['session'], 'explicit-session')
        self.assertEqual(listed['drafts'][0]['id'], draft['id'])
        self.assertFalse(listed['drafts'][0]['changed'])
        result = self.send([draft['id']])
        self.assertEqual(result['status'], 'accepted')
        self.assertEqual(len(self.posts), 1)
        body = self.posts[0]['body']
        self.assertIn('file.txt:1-1', body)
        self.assertIn('Please rename this', body)
        self.assertIn('BASE', body)
        self.assertEqual(self.notes()['drafts'], [])
        self.assertEqual(len(self.messages), 1)
        self.assertEqual(before, self.snapshot(), 'sending changed Git state')

    def test_batch_spans_revisions_and_selection_excludes_a_draft(self):
        self.bind()
        first = self.add(text='Working tree note')
        (self.repo / 'file.txt').write_text('BASE\nCHANGED\nthird\n')
        self.git('add', 'file.txt')
        revision = {'kind': 'working', 'label': 'Working changes',
                    'left': {'source': 'index', 'stage': 0},
                    'right': {'source': 'working'}}
        second = self.add(lines=(2, 2), excerpt='CHANGED', text='Index version note',
                          revision=revision)
        third = self.add(lines=(3, 3), excerpt='third', text='Excluded note')
        self.call('note', 'update', data=json.dumps({'id': third['id'], 'selected': False}))
        result = self.send()
        self.assertEqual(result['status'], 'accepted')
        self.assertEqual(result['count'], 2)
        body = self.posts[0]['body']
        self.assertIn('Working tree note', body)
        self.assertIn('Index version note', body)
        self.assertNotIn('Excluded note', body)
        self.assertEqual(len(self.notes()['drafts']), 1)
        self.assertEqual(self.notes()['drafts'][0]['id'], third['id'])
        self.assertTrue(first['id'] != second['id'])


    def test_old_side_deleted_line_keeps_the_reviewed_excerpt(self):
        self.bind()
        (self.repo / 'file.txt').write_text('BASE\nthird\n')
        revision = {'kind': 'working', 'label': 'Working changes',
                    'left': {'source': 'index', 'stage': 0},
                    'right': {'source': 'working'}}
        draft = self.add(side='old', lines=(2, 2), excerpt='second',
                         text='This deletion loses context', revision=revision)
        listed = self.notes()['drafts'][0]
        self.assertEqual(listed['excerpt'], 'second')
        self.assertEqual(listed['side'], 'old')
        result = self.send([draft['id']])
        self.assertEqual(result['status'], 'accepted')
        body = self.posts[0]['body']
        self.assertIn('(old)', body)
        self.assertIn('This deletion loses context', body)
        self.assertIn('second', body)
        # Staging the deletion changes the old side; the anchor is reported, not moved.
        self.git('add', 'file.txt')
        changed = self.notes()['drafts']
        self.assertEqual(changed, [])
        self.assertEqual(len(self.messages), 1)

    def test_code_change_is_reported_without_moving_the_anchor(self):
        self.bind()
        draft = self.add(text='Old excerpt')
        (self.repo / 'file.txt').write_text('DIFFERENT\nsecond\nthird\n')
        listed = self.notes()['drafts'][0]
        self.assertEqual(listed['id'], draft['id'])
        self.assertEqual(listed['excerpt'], 'BASE')
        self.assertEqual(listed['line_start'], 1)
        self.assertTrue(listed['changed'])
        result = self.send()
        self.assertEqual(result['status'], 'accepted')
        self.assertIn('Old excerpt', self.posts[0]['body'])
        self.assertIn('BASE', self.posts[0]['body'])

    def test_lost_response_retries_the_same_native_key_and_receipt(self):
        self.bind()
        draft = self.add()
        self.lose_response = True
        result = self.send([draft['id']])
        self.assertEqual(result['status'], 'unconfirmed')
        receipt = result['receipt']
        self.assertTrue(Path(receipt).exists())
        self.assertEqual(len(self.messages), 1)
        pending = self.notes()
        self.assertEqual(len(pending['pending']), 1)
        retry = self.call('note', 'retry', data='{}')
        self.assertEqual(retry.returncode, 0, retry.stderr)
        self.assertEqual(json.loads(retry.stdout)['status'], 'accepted')
        self.assertEqual(len(self.messages), 1)
        self.assertEqual(len(self.posts), 2)
        self.assertEqual(self.posts[0]['idempotency_key'], self.posts[1]['idempotency_key'])
        self.assertEqual(self.notes()['drafts'], [])
        self.assertEqual(self.send()['status'], 'empty')


    def test_unconfirmed_batch_can_be_discarded_and_sent_again(self):
        self.bind()
        draft = self.add(text='First attempt')
        self.lose_response = True
        first = self.send([draft['id']])
        self.assertEqual(first['status'], 'unconfirmed')
        first_key = self.posts[0]['idempotency_key']
        discard = self.call('note', 'discard', data='{}')
        self.assertEqual(discard.returncode, 0, discard.stderr)
        self.assertEqual(json.loads(discard.stdout)['status'], 'discarded')
        listed = self.notes()
        self.assertEqual(len(listed['drafts']), 1)
        self.assertEqual(listed['drafts'][0]['status'], 'draft')
        self.assertFalse(listed['drafts'][0]['selected'])
        self.assertEqual(listed['pending'], [])
        update = self.call('note', 'update', data=json.dumps({'id': draft['id'], 'selected': True}))
        self.assertEqual(update.returncode, 0, update.stderr)
        second = self.send()
        self.assertEqual(second['status'], 'accepted')
        self.assertNotEqual(self.posts[-1]['idempotency_key'], first_key)
        self.assertEqual(self.notes()['drafts'], [])

    def test_no_assignment_fails_closed_and_never_sends(self):
        draft = self.add()
        result = self.call('note', 'send', data=json.dumps({'ids': [draft['id']]}))
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.posts)
        self.assertEqual(len(self.notes()['drafts']), 1)


    def test_last_turn_patch_anchor_keeps_the_saved_patch_context(self):
        self.bind()
        patch = self.base / 'iteration.patch'
        lines = ['diff --git a/file.txt b/file.txt', '--- a/file.txt', '+++ b/file.txt',
                 '@@ -1 +1 @@', '-BASE', '+changed in iteration']
        patch.write_text('\n'.join(lines) + '\n')
        revision = {'kind': 'last-turn', 'label': 'Last Turn · completed',
                    'left': {'source': 'patch', 'patch': str(patch)},
                    'right': {'source': 'patch', 'patch': str(patch)},
                    'iteration': 'iteration-one'}
        draft = self.add(side='new', lines=(6, 6), excerpt='+changed in iteration',
                         text='Note on the saved iteration', revision=revision)
        listed = self.notes()['drafts'][0]
        self.assertEqual(listed['revision']['kind'], 'last-turn')
        self.assertFalse(listed['changed'])
        patch.unlink()
        unavailable = self.notes()['drafts'][0]
        self.assertTrue(unavailable['unavailable'])
        self.assertTrue(unavailable['changed'])
        patch.write_text('\n'.join(lines) + '\n')
        result = self.send([draft['id']])
        self.assertEqual(result['status'], 'accepted')
        body = self.posts[0]['body']
        self.assertIn('Last Turn patch lines 6-6', body)
        self.assertIn('+changed in iteration', body)

    def test_stale_excerpt_is_rejected(self):
        result = self.call('note', 'add', data=json.dumps({
            'path': 'file.txt', 'side': 'new', 'line_start': 1, 'line_end': 1,
            'excerpt': 'NOT THE FILE', 'text': 'x',
            'revision': {'kind': 'file', 'label': 'Working tree', 'right': {'source': 'working'}},
        }))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('changed', result.stderr)
        self.assertEqual(self.notes()['drafts'], [])

    def test_note_paths_cannot_escape_the_worktree(self):
        for path in ['../outside', '/etc/hosts']:
            result = self.call('note', 'add', data=json.dumps({
                'path': path, 'side': 'new', 'line_start': 1, 'line_end': 1,
                'excerpt': '', 'text': 'x',
                'revision': {'kind': 'file', 'label': 'Working tree', 'right': {'source': 'working'}},
            }))
            self.assertNotEqual(result.returncode, 0)
        self.assertFalse(list((self.base / 'state').rglob('drafts/*.json')))


if __name__ == '__main__':
    unittest.main()