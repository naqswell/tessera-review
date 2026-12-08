"""Final native UI decisions route only to an explicit native session; no providers."""
import contextlib
import http.server
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Feedback(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='tessera feedback ')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.repo = self.base / 'worktree'; self.repo.mkdir()
        subprocess.run(['git', 'init', '-qb', 'task/test', str(self.repo)], check=True, capture_output=True)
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
                if self.path.endswith('/sessions'): self.answer({'projects': owner.rows, 'serverSession': 'nonce'})
                elif self.path.endswith('/threads/msg_test_one'):
                    self.answer({'thread': {'messages': [{'to': {'host': 'codex', 'session': 'explicit-session'}}]}})
                else: self.answer({'serverSession': 'nonce'})
            def do_POST(self):
                value = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if value.get('serverSession') != 'nonce': self.send_error(409); return
                owner.posts.append(value)
                result = owner.messages.setdefault(value['idempotency_key'],
                    {'reply': {'to': value['to'], 'thread_id': 'msg_test_one'}} if self.path.endswith('/reply')
                    else {'thread_id': 'msg_test_one', 'message': {'to': value['to']}})
                if owner.lose_response:
                    owner.lose_response = False; self.close_connection = True; return
                self.answer(result)
        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.addCleanup(server.server_close); self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        native = self.base / 'native'
        native.write_text('#!/usr/bin/python3\nimport json,os,sys\nfrom pathlib import Path\n'
            'if sys.argv[1:3]==["inbox","status"]: print(json.dumps({"running":True,"port":int(os.environ["TEST_PORT"])}))\n'
            'else:\n Path(os.environ["TEST_CALLED"]).write_text(json.dumps(sys.argv[1:]))\n print(os.environ["TEST_DECISION"])\n')
        native.chmod(0o700)
        self.env = {**os.environ, 'XDG_STATE_HOME': str(self.base / 'state'), 'TESSERA_PLANNOTATOR': str(native),
                    'TESSERA_REVIEW_RUNTIME': str(ROOT / 'target/debug/tessera-review'),
                    'TEST_PORT': str(server.server_port), 'TEST_CALLED': str(self.base / 'called'),
                    'TEST_DECISION': json.dumps({'decision': 'annotated', 'message': 'Global note and file:27 feedback'})}
        # Exercise the installed symlink, not only direct checkout execution.
        link = self.base / 'bin/pln'; link.parent.mkdir(); link.symlink_to(ROOT / 'bin/pln'); self.pln = str(link)

    def call(self, *args):
        return subprocess.run([self.pln, *args], cwd=self.repo, env=self.env, capture_output=True, text=True, timeout=20)

    def bind(self):
        result = self.call('agent', 'codex', 'explicit-session')
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_final_feedback_global_lines_and_approval_without_threads_ui(self):
        self.bind()
        for outcome, message, sends in [('annotated', 'Global note and file:27 feedback', True),
                                         ('approved', 'Approved.', True), ('dismissed', 'Closed.', False),
                                         ('annotated', '  ', False)]:
            with self.subTest(outcome=outcome, message=message):
                self.env['TEST_DECISION'] = json.dumps({'decision': outcome, 'message': message})
                before = len(self.posts); result = self.call('staged')
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(len(self.posts), before + int(sends))
                if sends:
                    self.assertEqual(self.posts[-1]['to'], {'host': 'codex', 'session': 'explicit-session'})
                    self.assertIn(message, self.posts[-1].get('body', self.posts[-1].get('words', '')))
                    self.assertEqual(json.loads(result.stdout)['tessera']['status'], 'accepted')

    def test_no_binding_and_ambiguous_target_remain_local_and_native_args_survive(self):
        result = self.call('staged')
        self.assertEqual(result.returncode, 0, result.stderr); self.assertFalse(self.posts)
        self.bind()
        result = self.call('review', '--future-native-option')
        self.assertEqual(result.returncode, 0, result.stderr); self.assertFalse(self.posts)
        self.assertIn('--future-native-option', (self.base / 'called').read_text())

    def test_ended_assigned_session_never_falls_back_or_starts_review(self):
        self.bind(); self.rows[0]['sessions'][0]['session'] = 'another-session'
        result = self.call('staged')
        self.assertNotEqual(result.returncode, 0); self.assertFalse(self.posts)
        self.assertFalse((self.base / 'called').exists())

    def test_lost_response_retry_uses_same_native_key_and_receipt(self):
        self.bind(); self.lose_response = True
        result = self.call('staged')
        self.assertNotEqual(result.returncode, 0)
        receipt = next((self.base / 'state/tessera/review/receipts').glob('*.json'))
        self.assertEqual(len(self.messages), 1)
        retry = self.call('send', os.path.relpath(receipt, self.repo)); self.assertEqual(retry.returncode, 0, retry.stderr)
        self.assertEqual(len(self.messages), 1); self.assertEqual(len(self.posts), 2)
        self.assertEqual(self.posts[0]['idempotency_key'], self.posts[1]['idempotency_key'])
        self.assertEqual(self.call('send', str(receipt)).returncode, 0); self.assertEqual(len(self.posts), 2)
        binding = next((self.base / 'state/tessera/review/bindings').glob('*.json'))
        self.assertNotIn('pending_receipt', json.loads(binding.read_text()))

    def test_other_repository_cannot_supply_the_recipient(self):
        other = self.base / 'other'; other.mkdir()
        subprocess.run(['git', 'init', '-q', str(other)], check=True, capture_output=True)
        self.rows[0]['project']['root'] = str(other)
        self.assertNotEqual(self.call('agent', 'codex', 'explicit-session').returncode, 0)
        self.assertFalse(list((self.base / 'state').rglob('*.json')))

    def test_directory_target_never_inherits_the_callers_binding(self):
        other = self.base / 'other'; other.mkdir()
        subprocess.run(['git', 'init', '-q', str(other)], check=True, capture_output=True)
        self.bind(); result = self.call('staged', str(other))
        self.assertEqual(result.returncode, 0, result.stderr); self.assertFalse(self.posts)

    def test_receipts_cannot_launch_an_agent_or_add_uploads(self):
        file = self.base / 'invalid-receipt.json'
        packet = {'version': 1, 'worktree': str(self.repo), 'status': 'unconfirmed',
                  'request': {'to': {'launch': {'agent': 'codex'}}, 'body': 'test',
                              'idempotency_key': 'tessera-review-test'}}
        file.write_text(json.dumps(packet))
        self.assertNotEqual(self.call('send', str(file)).returncode, 0)
        packet['request']['to'] = {'host': 'codex', 'session': 'explicit-session'}
        packet['request']['uploads'] = ['unexpected']
        file.write_text(json.dumps(packet))
        self.assertNotEqual(self.call('send', str(file)).returncode, 0)
        self.assertFalse(self.posts)

    def test_invalid_native_message_is_preserved_but_never_delivered(self):
        self.bind()
        self.env['TEST_DECISION'] = json.dumps({'decision': 'annotated', 'message': None})
        result = self.call('staged')
        self.assertNotEqual(result.returncode, 0)
        self.assertIsNone(json.loads(result.stdout)['message'])
        self.assertFalse(self.posts)

    def test_inbox_opens_the_worktree_discussion_and_later_feedback_replies(self):
        self.bind()
        self.assertEqual(self.call('staged').returncode, 0)
        self.assertEqual(self.call('inbox').returncode, 0)
        self.assertEqual(json.loads((self.base / 'called').read_text()), ['inbox', '--open', 'msg_test_one'])
        self.assertEqual(self.call('staged').returncode, 0)
        self.assertIn('words', self.posts[-1])
        self.assertNotIn('body', self.posts[-1])
