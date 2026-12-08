// Opt-in native UI updates check: two retained revisions, one browser document, no model.
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

const require = createRequire(import.meta.url);
const { chromium, devices } = require(process.env.TESSERA_TEST_PLAYWRIGHT_MODULE);
const binary = process.env.TESSERA_TEST_PLANNOTATOR;
const keepOpen = process.argv.includes('--keep-open');
if (!binary) throw new Error('Set the pinned native Plannotator executable');
const root = mkdtempSync(path.join(tmpdir(), 'tessera-inbox-updates-'));
const repo = path.join(root, 'repo');
const data = path.join(root, 'data');
mkdirSync(repo); mkdirSync(data);
writeFileSync(path.join(data, 'config.json'), JSON.stringify({ inboxCodeReview: true }));
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^(PLANNOTATOR_|CODEX_|GIT_)/.test(key)));
Object.assign(env, { PLANNOTATOR_DATA_DIR: data, PLANNOTATOR_BROWSER: 'none',
  PLANNOTATOR_INBOX_CONNECT: '0', PLANNOTATOR_INBOX_NOTES: '0', PLANNOTATOR_UPDATE_CHECK: '0',
  PLANNOTATOR_AI: 'disabled', PLANNOTATOR_SHARE: 'disabled', GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_SYSTEM: '/dev/null' });
const native = (...args) => execFileSync(binary, args, { env, cwd: repo, encoding: 'utf8', timeout: 15000 });
const call = (tool, args) => JSON.parse(native('inbox', 'call', tool, JSON.stringify(args)));
const patch = word => `diff --git a/example.txt b/example.txt\n--- a/example.txt\n+++ b/example.txt\n@@ -1 +1 @@\n-before\n+${word}\n`;
let browser;
console.log(`UI updates fixture: ${root}`);
try {
  native('inbox', '--open');
  const status = JSON.parse(native('inbox', 'status', '--json'));
  const origin = `http://127.0.0.1:${status.port}`;
  const publish = (word, previous) => call('submit_guide', {
    project_path: repo, body: `Live update ${word}`, review: true,
    ...(previous ? { reply_to: previous.message_id } : { thread: 'No-reload UI test' }),
    guide: { title: `Revision ${word}`, intent: 'Verify live updates without reloading',
      sections: [{ title: 'Change', overview: `Revision ${word}`, diffs: [] }], unplacedFiles: [] },
    patch: patch(word), idempotency_key: `live-update-${word}`
  });
  const first = publish('one');
  browser = await chromium.launch({ headless: true });
  const views = [];
  for (const [name, options] of [['desktop', { viewport: { width: 1440, height: 1000 } }], ['mobile', devices['iPhone 13']]]) {
    const context = await browser.newContext(options);
    const page = await context.newPage();
    let documentLoads = 0;
    page.on('request', request => { if (request.isNavigationRequest() && request.frame() === page.mainFrame()) documentLoads++; });
    await page.goto(`${origin}/#thread=${encodeURIComponent(first.thread_id)}`);
    await page.getByText('Revision one', { exact: true }).first().waitFor({ state: 'visible', timeout: 20000 });
    const token = `${name}-${Date.now()}`;
    await page.evaluate(value => { window.__tesseraTestDocument = value; }, token);
    views.push({ name, page, token, initialLoads: documentLoads, loads: () => documentLoads });
  }
  const second = publish('two', first);
  if (second.thread_id !== first.thread_id || second.guide.sha256 === first.guide.sha256) throw new Error('Revision binding failed');
  for (const view of views) {
    await view.page.getByText('Revision two', { exact: true }).first().waitFor({ state: 'visible', timeout: 20000 });
    if (view.loads() !== view.initialLoads || await view.page.evaluate(() => window.__tesseraTestDocument) !== view.token) {
      throw new Error(`${view.name}: document replaced after publishing a revision`);
    }
    await view.page.screenshot({ path: path.join(root, `${view.name}-updated.png`) });
  }
  const result = { passed: true, origin, root, thread: first.thread_id, message: second.message_id, revisions: [first.guide.sha256, second.guide.sha256],
    browserDocuments: views.map(view => ({ profile: view.name, initialLoads: view.initialLoads, finalLoads: view.loads(), sameDocument: true })),
    scope: 'Native preview publication and desktop/mobile-emulated UI live updates; no real phone or agent delivery' };
  writeFileSync(path.join(root, 'result.json'), JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result));
} catch (error) {
  console.error(error);
  if (browser) for (const context of browser.contexts()) for (const page of context.pages()) {
    writeFileSync(path.join(root, 'failure.txt'), (await page.locator('body').innerText()).slice(0, 8000));
    await page.screenshot({ path: path.join(root, 'failure.png') }).catch(() => {});
  }
  process.exitCode = 1;
} finally {
  if (browser) await browser.close();
  if (!keepOpen || process.exitCode) native('inbox', 'stop');
}
