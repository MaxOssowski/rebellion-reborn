// The session check in the browser build (F-011, tracker item "Ten sam
// wynik natywnie i w przeglądarce"): with ?session-check=1 the page may ask
// the game to replay its session log and compare the result with its own
// state (crates/rebellion-app/src/web_session.rs, the native developer
// command Check Session Replay). A new game left to run must replay to the
// same state in the browser; without the query the call does nothing.
//
// Serves the release site in web/ (build first: ./scripts/build-wasm.sh).
// Run:  node session-check.mjs [--out=DIR] [--case=NAME]
// Env:  CHROMIUM_PATH (default /usr/bin/chromium); GATE_BROWSER=firefox
//       runs it in the installed Firefox (browser-under-test.mjs).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { browserName, launchUnderTest } from "./browser-under-test.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const SITE = path.join(ROOT, "web");
const args = Object.fromEntries(process.argv.slice(2).map((arg) => {
  const [key, value = "true"] = arg.replace(/^--/, "").split("=");
  return [key, value];
}));
const OUT = path.resolve(args.out ?? path.join(ROOT, ".artifacts/interface-parity",
  `session-check-${new Date().toISOString().replace(/[:.]/g, "-")}`));
const MIME = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm",
  ".json": "application/json", ".webm": "video/webm", ".orpk": "application/octet-stream" };

function serve(root) {
  const server = http.createServer(async (request, response) => {
    const url = new URL(request.url, "http://localhost");
    const file = path.join(root, decodeURIComponent(url.pathname === "/" ? "/index.html" : url.pathname));
    try {
      const bytes = await fs.readFile(file);
      response.writeHead(200, { "content-type": MIME[path.extname(file)] ?? "application/octet-stream" });
      response.end(bytes);
    } catch {
      response.writeHead(404);
      response.end();
    }
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

async function waitFor(page, predicate, description, timeout = 30_000) {
  const deadline = Date.now() + timeout;
  for (;;) {
    const value = await page.evaluate(predicate);
    if (value) return value;
    if (Date.now() > deadline) throw new Error(description);
    await page.waitForTimeout(100);
  }
}

const menuActive = () => document.getElementById("main-menu-semantics")?.dataset.active === "true";
const moviePlaying = () => window.__openRebellionCutscene?.state === 1;

// The intro's movies, skipped, then New Game (menu control 8) and its
// side's movie, skipped: the galaxy of a new Empire game.
async function newGame(page) {
  await waitFor(page, moviePlaying, "the logos play", 60_000);
  await page.locator("#glcanvas").focus();
  await page.mouse.click(320, 240);
  await waitFor(page, () => window.__openRebellionCutscene?.stem === "001", "the cinematic plays", 60_000);
  await page.keyboard.press("Escape");
  await waitFor(page, menuActive, "the main menu", 60_000);
  await page.evaluate(() => wasm_exports.open_rebellion_menu_activate(8));
  await waitFor(page, () => window.__openRebellionCutscene?.stem === "004"
    && window.__openRebellionCutscene?.state === 1,
    "the side's movie plays", 60_000);
  await page.keyboard.press("Escape");
  await waitFor(page, () => window.__openRebellionCutscene?.state !== 1 && !(document.getElementById("main-menu-semantics")
    ?.dataset.active === "true"), "the game starts after the movie", 60_000);
}

async function check(page) {
  await page.evaluate(() => {
    window.__openRebellionSession = undefined;
    wasm_exports.open_rebellion_session_check();
  });
  return waitFor(page, () => window.__openRebellionSession, "the session check answers", 120_000);
}

const CASES = {
  // A new game run for some days replays to the game's state in the
  // browser, as natively (evidence/2026-11-28-native-session-replay).
  async "new-game-replays"(page, shot, log) {
    await newGame(page);
    // The briefing holds the new game until its action 0xb, which runs it
    // at Slow (advisor_actions::release_new_game_hold).
    const deadline = Date.now() + 300_000;
    while (!log.some((line) => line.includes("[clock] new_game_released"))) {
      if (Date.now() > deadline) throw new Error("the briefing releases the new game");
      await page.waitForTimeout(500);
    }
    await shot("galaxy");
    const first = await check(page);
    // The Game Speed menu on the Empire's day readout (FUN_0042d190;
    // A0 status/08-speed: Pause, Very Slow, Slow, Medium, Fast in a frame
    // at (538, 25)..(623, 126)); Medium, a command the log keeps.
    const press = async (x, y, button) => {
      await page.mouse.move(x - 2, y - 2);
      await page.mouse.move(x, y);
      await page.mouse.down({ button });
      await page.waitForTimeout(80);
      await page.mouse.up({ button });
      await page.waitForTimeout(300);
    };
    await press(560, 20, "right");
    await shot("speed-menu");
    await press(580, 25 + 2 + 20 * 3.5, "left");
    // Days pass before the second check.
    await page.waitForTimeout(Number(args.wait ?? 60_000));
    const second = await check(page);
    await shot("after-days");
    const pattern = /^Session replay matches the game: (\d+) commands, day (\d+), (\d+) unrecorded$/;
    const a = pattern.exec(first);
    const b = pattern.exec(second);
    assert.ok(a, `first check: ${first}`);
    assert.ok(b, `second check: ${second}`);
    assert.equal(b[3], "0", "nothing unrecorded");
    assert.ok(Number(b[2]) >= 2, `days passed between the checks: ${first} | ${second}`);
    return { first, second };
  },
  // Without the query the call does nothing.
  async "off-without-query"(page) {
    await newGame(page);
    await page.evaluate(() => wasm_exports.open_rebellion_session_check());
    await page.waitForTimeout(3000);
    const answer = await page.evaluate(() => window.__openRebellionSession ?? null);
    assert.equal(answer, null, "no check without ?session-check=1");
    return { answer };
  },
};

async function run(browser, base, name) {
  const directory = path.join(OUT, name);
  await fs.mkdir(directory, { recursive: true });
  const context = await browser.newContext({ viewport: { width: 640, height: 480 } });
  const page = await context.newPage();
  const log = [];
  const errors = [];
  const shots = [];
  page.on("console", (message) => {
    log.push(message.text());
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("pageerror", (error) => errors.push(String(error)));
  const shot = async (label) => {
    const bytes = await page.screenshot({ path: path.join(directory, `${label}.png`) });
    shots.push({ label, sha256: createHash("sha256").update(bytes).digest("hex") });
  };
  try {
    await page.goto(name === "off-without-query" ? base : `${base}?session-check=1`);
    const checks = await CASES[name](page, shot, log);
    assert.deepEqual(errors, [], errors.join("; "));
    return { name, status: "pass", checks, shots,
      session_log: log.filter((line) => line.includes("[session]")) };
  } catch (error) {
    await shot("failure").catch(() => {});
    return { name, status: "fail", error: String(error.stack || error), errors };
  } finally {
    await fs.writeFile(path.join(directory, "console.log"), log.join("\n"));
    await context.close();
  }
}

await fs.mkdir(OUT, { recursive: true });
const server = await serve(SITE);
const base = `http://127.0.0.1:${server.address().port}/`;
const browser = browserName === "firefox" ? await launchUnderTest() : await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH ?? "/usr/bin/chromium",
  headless: true,
  args: ["--mute-audio", "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader",
    "--autoplay-policy=no-user-gesture-required"],
});
const browserVersion = `${browserName} ${browser.version()}`;
const results = [];
try {
  for (const name of Object.keys(CASES).filter((name) => !args.case || args.case === name)) {
    results.push(await run(browser, base, name));
  }
} finally {
  await browser.close();
  server.close();
}
const wasm = await fs.readFile(path.join(SITE, "open-rebellion.wasm"));
const summary = {
  browser: browserVersion,
  wasm_sha256: createHash("sha256").update(wasm).digest("hex"),
  results,
};
await fs.writeFile(path.join(OUT, "summary.json"), JSON.stringify(summary, null, 2));
console.log(JSON.stringify(summary, null, 2));
process.exit(results.every((result) => result.status === "pass") ? 0 : 1);
