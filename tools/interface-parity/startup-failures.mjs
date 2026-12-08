// Startup failures in the browser build (implementation evidence, not
// original-game acceptance; release review W1, W2, W3, W5 in
// docs/reports/2026-12-05-release-critic.md):
//
// 1. A host that answers the missing data/runtime.orpk with its page
//    (status 200, HTML) is taken as having no pack: the page asks for the
//    game's folder instead of the game failing.
// 2. A broken runtime pack stops the game with the crash screen: the
//    panic's message, the build, "Report the crash" filled in for the Crash
//    issue form, and Reload.
// 3. A kept pack the engine cannot use is dropped by "Choose another
//    folder", so the reload asks for the folder instead of failing again.
// 4. A saved game makes the page ask once to keep its storage; other
//    writes (options) do not.
//
// The gate serves the web folder itself, so it decides what
// data/runtime.orpk answers. Build the WASM first (scripts/build-wasm.sh):
//   CHROMIUM_PATH=/usr/bin/chromium node tools/interface-parity/startup-failures.mjs
// GATE_BROWSER=firefox runs it in the installed Firefox.
import { browserName, launchUnderTest } from './browser-under-test.mjs';
import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import http from 'node:http';
import path from 'node:path';

const webDir = process.env.STARTUP_WEB_DIR ?? 'web';
const output = process.env.STARTUP_OUTPUT ?? '/tmp/open-rebellion-startup-failures';
await fs.mkdir(output, { recursive: true });
const wasm = await fs.readFile(path.join(webDir, 'open-rebellion.wasm'));
const indexHtml = await fs.readFile(path.join(webDir, 'index.html'));

// What data/runtime.orpk answers: 'page' (the index, 200), 'broken' (a pack
// header and nothing valid after it), or 'missing' (404).
let packAnswer = 'missing';
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const server = http.createServer(async (request, response) => {
  const pathname = decodeURIComponent(new URL(request.url, 'http://x').pathname);
  if (pathname === '/data/runtime.orpk') {
    if (packAnswer === 'page') {
      response.setHeader('Content-Type', 'text/html');
      return response.end(indexHtml);
    }
    if (packAnswer === 'broken') {
      return response.end(Buffer.concat([Buffer.from('ORPK'), Buffer.alloc(60, 0xee)]));
    }
    response.statusCode = 404;
    return response.end();
  }
  const relative = pathname === '/' ? 'index.html' : pathname.slice(1);
  if (!['index.html', 'gl.js', 'open-rebellion.wasm'].includes(relative)) {
    response.statusCode = 404;
    return response.end();
  }
  response.setHeader('Content-Type', types[path.extname(relative)]);
  response.end(await fs.readFile(path.join(webDir, relative)));
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const url = `http://127.0.0.1:${server.address().port}/`;

const browser = await launchUnderTest();
const result = {
  status: 'fail',
  browser: `${browserName} ${browser.version()}`,
  wasm_sha256: crypto.createHash('sha256').update(wasm).digest('hex'),
  checks: [],
};
const consoleLog = [], errors = [], network = [];
const context = await browser.newContext({ viewport: { width: 1280, height: 960 } });
// Count the page's requests to keep its storage.
await context.addInitScript(() => {
  window.__persistCalls = 0;
  if (navigator.storage && navigator.storage.persist) {
    const persist = navigator.storage.persist.bind(navigator.storage);
    navigator.storage.persist = () => { window.__persistCalls += 1; return persist(); };
    navigator.storage.persisted = () => Promise.resolve(false);
  }
});
const page = await context.newPage();
page.setDefaultTimeout(60000);
page.on('console', message => consoleLog.push(`${message.type()}: ${message.text()}`));
page.on('pageerror', error => errors.push(String(error)));
page.on('response', response => network.push({ url: response.url(), status: response.status() }));
const check = name => result.checks.push(name);
const screenshot = name => page.screenshot({ path: path.join(output, `${name}.png`) });
const waitFor = async (predicate, what, ms = 60000) => {
  for (const deadline = Date.now() + ms; !(await predicate());) {
    if (Date.now() > deadline) throw new Error(`timed out waiting for ${what}`);
    await page.waitForTimeout(200);
  }
};
const visible = id => page.evaluate(id => !document.getElementById(id).hidden, id);
const text = id => page.evaluate(id => document.getElementById(id).textContent, id);

try {
  // 1. The host's page in place of the pack.
  packAnswer = 'page';
  await page.goto(url);
  await waitFor(() => visible('own-data'), 'the folder picker');
  await page.waitForTimeout(1000);
  if (await visible('crash')) throw new Error('the crash screen showed for a page served as the pack');
  if (await text('own-data-status')) throw new Error(`the picker shows a failure: ${await text('own-data-status')}`);
  await screenshot('01-page-as-pack-asks-for-folder');
  check('a host page served as data/runtime.orpk counts as no pack: the page asks for the folder');

  // 2. A broken pack: the crash screen.
  packAnswer = 'broken';
  await page.goto(url);
  await waitFor(() => visible('crash'), 'the crash screen');
  const message = await text('crash-message');
  if (!/Invalid data\/runtime\.orpk/.test(message)) throw new Error(`crash message: ${message}`);
  if (!/main\.rs/.test(message)) throw new Error(`the crash message has no place: ${message}`);
  const build = await text('crash-build');
  if (!/^Build [0-9a-f]{7,}/.test(build)) throw new Error(`crash build line: ${build}`);
  const report = await page.getAttribute('#crash-report', 'href');
  const reportUrl = new URL(report);
  if (reportUrl.pathname !== '/MaxOssowski/rebellion-reborn/issues/new'
    || reportUrl.searchParams.get('template') !== 'crash.yml'
    || !reportUrl.searchParams.get('error').includes('Invalid data/runtime.orpk')
    || !reportUrl.searchParams.get('error').includes(build.split(' ')[1])) {
    throw new Error(`report link: ${report}`);
  }
  if (!(await page.evaluate(() => document.getElementById('crash-saves').hidden))) {
    throw new Error('the crash screen offers saves where there are none');
  }
  if (await page.evaluate(() => document.activeElement.id) !== 'crash-reload') {
    throw new Error('Reload does not have the focus');
  }
  await screenshot('02-broken-pack-crash-screen');
  result.crash_message = message;
  result.crash_build = build;
  check('a broken pack stops the game with the crash screen: message, place, build, filled Crash form, Reload');
  await Promise.all([page.waitForEvent('load'), page.click('#crash-reload')]);
  check('Reload reloads the page');

  // 3. A kept pack the engine cannot use.
  packAnswer = 'missing';
  await page.goto(url);
  await waitFor(() => visible('own-data'), 'the folder picker');
  const builder = await page.evaluate(() => wasm_exports.open_rebellion_own_data_builder());
  await page.evaluate(builder => new Promise((resolve, reject) => {
    const request = indexedDB.open('open-rebellion-own-data', 2);
    request.onupgradeneeded = () => {
      for (const name of ['packs', 'movies']) request.result.createObjectStore(name);
    };
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const tx = request.result.transaction('packs', 'readwrite');
      const pack = new Blob([new Uint8Array([79, 82, 80, 75, ...new Array(60).fill(0xee)])]);
      tx.objectStore('packs').put({ builder, pack, kept: Date.now() }, 'runtime');
      tx.oncomplete = () => { request.result.close(); resolve(); };
      tx.onerror = () => reject(tx.error);
    };
  }), builder);
  await page.reload();
  await waitFor(async () => /could not be built/.test(await text('own-data-status')), 'the failure of the kept pack');
  const button = await text('own-data-choose');
  if (button !== 'Choose another folder') throw new Error(`button: ${button}`);
  await screenshot('03-kept-pack-fails');
  await Promise.all([page.waitForEvent('load'), page.click('#own-data-choose')]);
  await waitFor(() => visible('own-data'), 'the folder picker after the reload');
  await page.waitForTimeout(1000);
  if (await text('own-data-status')) throw new Error(`after the reload: ${await text('own-data-status')}`);
  if (await text('own-data-choose') !== 'Choose game folder') throw new Error('the reload did not ask for the folder');
  const left = await page.evaluate(() => new Promise(resolve => {
    const request = indexedDB.open('open-rebellion-own-data');
    request.onsuccess = () => {
      const get = request.result.transaction('packs').objectStore('packs').get('runtime');
      get.onsuccess = () => { request.result.close(); resolve(get.result === undefined ? null : 'kept'); };
    };
  }));
  if (left !== null) throw new Error('the failed kept pack is still kept');
  await screenshot('04-asks-again');
  check('Choose another folder drops a kept pack that failed; the reload asks for the folder');

  // 4. Keeping the storage.
  const before = await page.evaluate(() => window.__persistCalls);
  await page.evaluate(() => rebellionSaveStore.write({ rebellion_options: '{}' }));
  await page.waitForTimeout(300);
  const afterOptions = await page.evaluate(() => window.__persistCalls);
  await page.evaluate(() => rebellionSaveStore.write({ rebellion_save_v142_9: 'bytes:AA==' }));
  await page.waitForTimeout(300);
  await page.evaluate(() => rebellionSaveStore.write({ rebellion_save_v142_9: null }));
  await page.waitForTimeout(300);
  const afterSave = await page.evaluate(() => window.__persistCalls);
  await page.evaluate(() => rebellionSaveStore.write({ rebellion_save_v142_8: 'bytes:AA==' }));
  await page.waitForTimeout(300);
  const afterSecond = await page.evaluate(() => window.__persistCalls);
  await page.evaluate(() => rebellionSaveStore.write({ rebellion_save_v142_8: null }));
  result.persist_calls = { before, afterOptions, afterSave, afterSecond };
  if (before !== 0 || afterOptions !== 0 || afterSave !== 1 || afterSecond !== 1) {
    throw new Error(`persist calls: ${JSON.stringify(result.persist_calls)}`);
  }
  check('the first saved game asks once to keep the storage; options and later saves do not');

  result.status = 'pass';
} catch (error) {
  result.error = String(error && error.stack || error);
  await screenshot('failure').catch(() => {});
} finally {
  result.page_errors = errors;
  await fs.writeFile(path.join(output, 'console.log'), consoleLog.join('\n'));
  await fs.writeFile(path.join(output, 'network.json'), JSON.stringify(network, null, 2));
  await fs.writeFile(path.join(output, 'result.json'), JSON.stringify(result, null, 2));
  await browser.close();
  server.close();
}
console.log(JSON.stringify(result, null, 2));
process.exit(result.status === 'pass' ? 0 : 1);
