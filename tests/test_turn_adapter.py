"""The OpenCode adapter maps supported lifecycle signals without owning delivery."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


@unittest.skipUnless(shutil.which('bun'), 'bun is required to execute the OpenCode plugin')
class OpenCodeAdapter(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='tessera opencode adapter ')
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.log = self.base / 'log'
        self.fake = self.base / 'runtime'
        self.fake.write_text('#!/usr/bin/python3\nimport json,os,sys\n'
                             'open(os.environ["ADAPTER_LOG"],"a").write('
                             'json.dumps({"argv":sys.argv[1:],"input":json.load(sys.stdin)})+"\\n")\n')
        self.fake.chmod(0o700)

    def run_adapter(self, script, extra_env=None):
        path = self.base / 'run.mjs'
        path.write_text(script)
        env = {**os.environ, 'ADAPTER_LOG': str(self.log),
               'TESSERA_REVIEW_RUNTIME': str(self.fake)}
        env.update(extra_env or {})
        result = subprocess.run(['bun', str(path)], capture_output=True, text=True, timeout=60, env=env)
        self.assertEqual(result.returncode, 0, result.stderr)
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def test_v1_events_map_prompt_idle_and_error(self):
        rows = self.run_adapter('''
          import plugin from %s;
          const server = await plugin.server({directory:'/repo'});
          for (const event of [
            {type:'session.next.prompt.admitted',properties:{sessionID:'ses_1'}},
            {type:'session.status',properties:{sessionID:'ses_1',status:{type:'busy'}}},
            {type:'session.execution.succeeded',data:{sessionID:'ses_1'}},
            {type:'session.execution.failed',data:{sessionID:'ses_1'},properties:{error:{message:'boom'}}},
          ]) await server.event({event});
        ''' % json.dumps(str(ROOT / 'adapters/opencode/tessera-last-turn.js')))
        self.assertEqual([row['input']['event'] for row in rows], ['prompt', 'idle', 'failed'])
        self.assertEqual(rows[0]['input']['session_id'], 'ses_1')
        self.assertEqual(rows[0]['input']['cwd'], '/repo')
        self.assertEqual(rows[2]['input']['reason'], 'boom')
        self.assertTrue(all(row['argv'] == ['turn', 'hook', 'opencode'] for row in rows))

    def test_v2_tui_status_transitions_supply_prompt_and_idle(self):
        rows = self.run_adapter('''
          import plugin from %s;
          let status = 'idle'; let listen;
          const ctx = {
            directory: '/repo-tui',
            ui: { router: { current: () => ({ type: 'session', sessionID: 'ses_tui' }) } },
            data: {
              listen: (fn) => { listen = fn; return () => {}; },
              session: {
                status: (_id) => status,
                root: (id) => id,
                get: (id) => ({ id, directory: '/repo-tui' }),
              },
            },
          };
          const cleanup = await plugin.setup(ctx);
          status = 'running';
          listen({ details: { type: 'session.status', data: { sessionID: 'ses_tui' } } });
          status = 'idle';
          listen({ details: { type: 'session.status', data: { sessionID: 'ses_tui' } } });
          await cleanup();
        ''' % json.dumps(str(ROOT / 'adapters/opencode/tessera-last-turn.js')))
        self.assertEqual([row['input']['event'] for row in rows], ['prompt', 'idle'])
        self.assertTrue(all(row['input']['session_id'] == 'ses_tui' for row in rows))
        self.assertTrue(all(row['input']['cwd'] == '/repo-tui' for row in rows))

    def test_debug_log_records_runtime_exit_without_blocking(self):
        fail = self.base / 'fail-runtime'
        fail.write_text('#!/usr/bin/python3\nimport sys\nsys.exit(7)\n')
        fail.chmod(0o700)
        debug = self.base / 'debug.log'
        plugin = json.dumps(str(ROOT / 'adapters/opencode/tessera-last-turn.js'))
        self.run_adapter('''
          import plugin from %s;
          const server = await plugin.server({directory:'/repo'});
          await server.event({event:{type:'session.execution.succeeded',data:{sessionID:'ses_7'}}});
        ''' % plugin, {'TESSERA_REVIEW_RUNTIME': str(fail), 'TESSERA_OPENCODE_DEBUG': str(debug)})
        rows = [json.loads(line) for line in debug.read_text().splitlines()]
        self.assertTrue(any(row.get('type') == 'hook-result' and row.get('status') == 7 for row in rows))
        self.assertEqual(rows[-1]['session'], 'ses_7')

    def test_v2_setup_registers_prompt_and_subscribes_to_idle(self):
        rows = self.run_adapter('''
          import plugin from %s;
          let prompt;
          const events = [{type:'session.execution.succeeded',data:{sessionID:'ses_2'}}];
          const ctx = {
            directory: '/repo2',
            session: { hook: async (name, fn) => { prompt = fn; } },
            event: { subscribe: async function* () { yield* events; } },
          };
          const cleanup = await plugin.setup(ctx);
          await prompt({sessionID:'ses_2', prompt:{text:'hi'}});
          await new Promise(r => setTimeout(r, 100));
          cleanup();
        ''' % json.dumps(str(ROOT / 'adapters/opencode/tessera-last-turn.js')))
        self.assertEqual([row['input']['event'] for row in rows], ['prompt', 'idle'])
        self.assertEqual(rows[0]['input']['cwd'], '/repo2')
        self.assertEqual(rows[1]['input']['session_id'], 'ses_2')


if __name__ == '__main__':
    unittest.main()