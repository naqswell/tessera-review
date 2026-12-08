// Optional native-fixture UI probe. Playwright is a test-only external dependency.
import { createRequire } from 'node:module';
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.TESSERA_TEST_PLAYWRIGHT_MODULE);
const [origin, thread, message, artifacts] = process.argv.slice(2);
const parsed = new URL(origin);
if (parsed.protocol !== 'http:' || !['127.0.0.1', 'localhost'].includes(parsed.hostname)) {
  throw new Error('Only an explicitly supplied loopback test Inbox is accepted');
}
await mkdir(artifacts, { recursive: true });
const browser = await chromium.launch({ headless: true });
const context = await browser.newContext({ viewport: { width: 1440, height: 1000 } });
const page = await context.newPage();
const requests = [];
page.on('request', request => {
  const url = new URL(request.url());
  if (request.method() === 'POST' && url.pathname.startsWith('/api/inbox/')) {
    requests.push({ method: request.method(), path: url.pathname });
  }
});
try {
  await page.goto(`${origin}/#thread=${encodeURIComponent(thread)}&guide=${encodeURIComponent(message)}`);
  const close = page.getByRole('button', { name: 'Close the review', exact: true });
  await close.waitFor({ state: 'visible', timeout: 30000 });
  await page.getByRole('button', { name: /^Approve/ }).first().waitFor({ state: 'visible', timeout: 10000 });
  await page.locator('[data-review-mode-choice="files"]').first().click();
  await page.getByText('after', { exact: true }).first().waitFor({ state: 'visible', timeout: 15000 });
  await page.screenshot({ path: path.join(artifacts, 'before-close.png') });
  await close.click();
  await close.waitFor({ state: 'hidden', timeout: 10000 });
  await page.waitForTimeout(1000);
  const allowed = new Set(['/api/inbox/window', `/api/inbox/threads/${thread}/seen`]);
  if (requests.some(request => !allowed.has(request.path))) {
    throw new Error('Opening/closing the review sent an unexpected mutation');
  }
  await page.screenshot({ path: path.join(artifacts, 'after-close.png') });
  const result = { passed: true, renderedDiff: true, action: 'Close the review', guide: message, thread, requests };
  await writeFile(path.join(artifacts, 'ui-result.json'), JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result));
} catch (error) {
  await page.screenshot({ path: path.join(artifacts, 'failure.png') }).catch(() => {});
  await writeFile(path.join(artifacts, 'failure.txt'), `${error}\n${(await page.locator('body').innerText()).slice(0, 7000)}`);
  throw error;
} finally {
  await context.close();
  await browser.close();
}
