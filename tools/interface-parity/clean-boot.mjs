// Clean-package boot check (implementation evidence, not original-game
// acceptance): the public own-data package (scripts/package-web.sh
// --own-data), unpacked into an empty folder and served as it is, boots
// in a browser with no game files anywhere. Its files match its
// SHA256SUMS; the page asks for the game's folder, links the folder help
// and the licenses and carries the fan-project notice; a folder without
// REBEXE.EXE is refused with a message; the page fetches nothing but the
// package's own files (the absent data/runtime.orpk aside), and logs no
// error. CI runs it on GitHub-hosted runners (.github/workflows/ci.yml).
//
// Run: node tools/interface-parity/clean-boot.mjs DIR [OUTPUT_DIR]
// CHROMIUM_PATH names the browser (default: Playwright's own Chromium);
// GATE_BROWSER=firefox runs it in the installed Firefox.
import { browserName, launchUnderTest } from './browser-under-test.mjs';
import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';

const [site, outputArg] = process.argv.slice(2);
if (!site) {
  console.error('usage: clean-boot.mjs DIR [OUTPUT_DIR]');
  process.exit(2);
}
const output = outputArg ?? path.join(os.tmpdir(), 'open-rebellion-clean-boot');
await fs.mkdir(output, { recursive: true });

// The package's own files, as SHA256SUMS lists them.
function parseSums(text) {
  return text.trim().split('\n').map(line => {
    const match = /^([0-9a-f]{64}) [ *]?\.\/(.+)$/.exec(line);
    if (!match) throw new Error(`a SHA256SUMS line is not "<sha256>  ./<file>": ${line}`);
    return { sha256: match[1], file: match[2] };
  });
}

const sums = parseSums(await fs.readFile(path.join(site, 'SHA256SUMS'), 'utf8'));
const listed = new Set(sums.map(entry => entry.file));
for (const { sha256, file } of sums) {
  const digest = crypto.createHash('sha256').update(await fs.readFile(path.join(site, file))).digest('hex');
  if (digest !== sha256) throw new Error(`${file}: sha256 ${digest}, SHA256SUMS says ${sha256}`);
}
const present = (await fs.readdir(site, { recursive: true, withFileTypes: true }))
  .filter(entry => entry.isFile())
  .map(entry => path.relative(site, path.join(entry.parentPath ?? entry.path, entry.name)))
  .filter(file => file !== 'SHA256SUMS');
const unlisted = present.filter(file => !listed.has(file));
if (unlisted.length) throw new Error(`files outside SHA256SUMS: ${unlisted}`);
for (const want of ['index.html', 'gl.js', 'open-rebellion.wasm']) {
  if (!listed.has(want)) throw new Error(`the package has no ${want}`);
}

const types = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.wasm': 'application/wasm', '.txt': 'text/plain' };
const server = http.createServer(async (request, response) => {
  const file = decodeURIComponent(new URL(request.url, 'http://x').pathname).replace(/^\/+/, '') || 'index.html';
  if (!listed.has(file)) {
    response.statusCode = 404;
    return response.end();
  }
  response.setHeader('Content-Type', types[path.extname(file)] ?? 'application/octet-stream');
  response.end(await fs.readFile(path.join(site, file)));
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

// A folder with a file in it but no REBEXE.EXE.
const wrongFolder = await fs.mkdtemp(path.join(os.tmpdir(), 'clean-boot-folder-'));
await fs.mkdir(path.join(wrongFolder, 'NotTheGame'));
await fs.writeFile(path.join(wrongFolder, 'NotTheGame', 'README.TXT'), 'not the game\n');

const browser = await launchUnderTest();
const result = { status: 'fail', browser: `${browserName} ${browser.version()}`, files: sums.length, checks: [] };
const consoleLog = [], errors = [], network = [];
const check = name => result.checks.push(name);
try {
  check(`the package's ${sums.length} files match its SHA256SUMS and it holds no other file`);
  const context = await browser.newContext({ viewport: { width: 1280, height: 960 } });
  const page = await context.newPage();
  page.setDefaultTimeout(60000);
  page.on('console', message => {
    consoleLog.push(`${message.type()}: ${message.text()}`);
    // The browser's own line for a failed fetch: the requests are checked
    // below, the absent data/runtime.orpk allowed.
    if (message.type() === 'error' && !/^Failed to load resource:/.test(message.text())) errors.push(message.text());
  });
  page.on('pageerror', error => errors.push(String(error)));
  page.on('response', response => network.push({ url: response.url(), status: response.status() }));
  page.on('requestfailed', request => network.push({ url: request.url(), status: 'failed' }));
  const waitFor = async (predicate, what, ms = 60000) => {
    for (const deadline = Date.now() + ms; !(await predicate());) {
      if (Date.now() > deadline) throw new Error(`timed out waiting for ${what}`);
      await page.waitForTimeout(200);
    }
  };
  const screenshot = name => page.screenshot({ path: path.join(output, `${name}.png`) });

  await page.goto(origin + '/');
  await waitFor(() => page.evaluate(() => !document.getElementById('own-data').hidden), 'the folder picker');
  await page.waitForTimeout(500);
  await screenshot('01-asks-for-folder');
  check('the page asks for the game folder');

  const links = await page.evaluate(() => Array.from(document.querySelectorAll('#own-data a'), a => a.getAttribute('href')));
  for (const want of ['docs/players/game-folder.md', 'LICENSE.txt', 'THIRD_PARTY_LICENSES.txt']) {
    if (!links.some(href => href.endsWith(want))) throw new Error(`the panel has no link to ${want}: ${links}`);
  }
  for (const href of links.filter(href => !/^[a-z]+:/.test(href))) {
    const status = (await page.request.get(new URL(href, origin + '/').href)).status();
    if (status !== 200) throw new Error(`the panel's link ${href} answers ${status}`);
  }
  if (!/not affiliated with or endorsed by/.test(await page.textContent('#own-data-legal'))) {
    throw new Error('the panel has no fan-project notice');
  }
  check('the panel links the folder help and the licenses, the package serves its own, and it carries the fan-project notice');

  if (browserName === 'firefox') {
    // WebDriver BiDi cannot hand a folder to a file input (own-data.mjs):
    // the folder's one file goes to the input's change handler.
    await page.evaluate(() => {
      const file = new File(['not the game\n'], 'README.TXT');
      Object.defineProperty(file, 'webkitRelativePath', { value: 'NotTheGame/README.TXT' });
      const input = document.getElementById('own-data-input');
      Object.defineProperty(input, 'files', { configurable: true, get: () => [file] });
      input.dispatchEvent(new Event('change'));
    });
  } else {
    await page.setInputFiles('#own-data-input', path.join(wrongFolder, 'NotTheGame'));
  }
  await waitFor(async () => /no REBEXE\.EXE/.test(await page.locator('#own-data-status').textContent()), 'the refusal of a folder without REBEXE.EXE');
  if (await page.evaluate(() => document.getElementById('own-data').hidden)) throw new Error('the picker closed after the refusal');
  await screenshot('02-wrong-folder');
  check('a folder without REBEXE.EXE is refused with a message and the page keeps asking');

  const foreign = network.filter(entry => !entry.url.startsWith(origin + '/'));
  if (foreign.length) throw new Error(`requests outside the package's origin: ${JSON.stringify(foreign)}`);
  const missing = network.filter(entry => entry.status !== 200 && !entry.url.endsWith('/data/runtime.orpk'));
  if (missing.length) throw new Error(`requests that did not answer 200: ${JSON.stringify(missing)}`);
  check('every request stays on the package\'s origin and answers 200, data/runtime.orpk aside');
  if (errors.length) throw new Error(`the page logged errors: ${JSON.stringify(errors)}`);
  check('the page logs no error');
  result.status = 'pass';
} catch (error) {
  result.error = String(error?.stack ?? error);
} finally {
  result.network = network;
  await fs.writeFile(path.join(output, 'console.log'), consoleLog.join('\n') + '\n');
  await fs.writeFile(path.join(output, 'result.json'), JSON.stringify(result, null, 2) + '\n');
  await browser.close();
  server.close();
  await fs.rm(wrongFolder, { recursive: true, force: true });
}
console.log(JSON.stringify({ status: result.status, browser: result.browser, checks: result.checks, error: result.error }));
process.exit(result.status === 'pass' ? 0 : 1);
