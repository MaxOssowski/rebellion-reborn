# Session check in the browser

Date: 2026-11-29. Agent check, not a human one. F-011, tracker item "Ten sam
wynik natywnie i w przeglądarce".

The browser build had no session check: the developer palette, where the
native Check Session Replay lives, is not compiled into a release browser
build. With `?session-check=1` the page may now call
`wasm_exports.open_rebellion_session_check()`; the game runs the same check
(`session_check` in `main.rs`: the session log's replay against the game's
state) and answers on `window.__openRebellionSession`
(`crates/rebellion-app/src/web_session.rs`, `web/index.html`
`registerSessionCheck`). Without the query the call does nothing.

Gate: `tools/interface-parity/session-check.mjs` (Chromium, swiftshader,
the release site in `web/`, WASM `d30c414074c7e21124cbf0f3e95d8d70e239764bdec9a0e9fc4b9bb137d3f9dc`). Output kept under
`session-check-2026-11-29T09-39-54-875Z` in `.artifacts/interface-parity/` (not committed).

| Case | Result |
|---|---|
| new-game-replays | a new Empire game: after the briefing releases it, "Session replay matches the game: 2 commands, day 0, 0 unrecorded"; Medium from the day readout's Game Speed menu, 60 s later "Session replay matches the game: 3 commands, day 3, 0 unrecorded" |
| off-without-query | no answer without the query |

Not covered: player orders other than speed changes and battles in the
browser (the native and test runs cover them).
