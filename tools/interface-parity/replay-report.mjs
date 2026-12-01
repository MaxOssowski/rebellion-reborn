// The browser half of scripts/check-replay-equivalence.py for a browser that
// agent-browser does not drive: opens the replay page in the browser under
// test (browser-under-test.mjs; GATE_BROWSER=firefox for Firefox), waits for
// window.__openRebellionReplay, and prints one JSON line with the fields the
// Python gate reads (report, page_state, errors, requests, responses).
//
// Run: GATE_BROWSER=firefox node tools/interface-parity/replay-report.mjs URL [TIMEOUT_SECONDS]
import { browserName, launchUnderTest } from './browser-under-test.mjs';

const [url, timeoutArg = '900'] = process.argv.slice(2);
if (!url) {
  console.error('usage: replay-report.mjs URL [TIMEOUT_SECONDS]');
  process.exit(2);
}
const deadline = Date.now() + Number(timeoutArg) * 1000;

const browser = await launchUnderTest();
const errors = [];
const responses = [];
let pageState = null;
try {
  const page = await browser.newPage();
  page.on('pageerror', (error) => errors.push(String(error)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  page.on('response', (response) => responses.push({ url: response.url(), status: response.status() }));
  await page.goto(url);
  for (;;) {
    pageState = await page.evaluate(() => ({
      report: window.__openRebellionReplay || null,
      menuActive: document.getElementById('main-menu-semantics')?.dataset.active || null,
      canvasWidth: document.getElementById('glcanvas')?.width || 0,
      canvasHeight: document.getElementById('glcanvas')?.height || 0,
      video: Boolean(document.querySelector('video')),
    }));
    if (pageState.report !== null) break;
    if (Date.now() > deadline) break;
    await page.waitForTimeout(500);
  }
} finally {
  await browser.close();
}
console.log(JSON.stringify({
  browser: `${browserName} ${browser.version()}`,
  report: pageState?.report ?? null,
  page_state: pageState,
  errors,
  requests: responses.map((response) => response.url),
  responses,
}));
