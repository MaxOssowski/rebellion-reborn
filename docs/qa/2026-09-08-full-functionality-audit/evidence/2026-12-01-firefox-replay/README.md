# Native and browser replays in Firefox (F-011, 2026-12-01)

The native/WASM replay checks ran only in Chromium (`agent-browser` and
`session-check.mjs`). Acceptance is Linux plus the browser (owner
2026-10-30, no macOS or Safari); this adds Firefox, the second browser the
storage gates already drive.

## Setup

- Linux, Mozilla Firefox 160.0 driven over WebDriver BiDi
  (`tools/interface-parity/browser-under-test.mjs`, `GATE_BROWSER=firefox`).
- Release site `web/` built by `scripts/build-wasm.sh` from `f5e8c95b`;
  `open-rebellion.wasm` SHA-256 `4ccae2d88a765053...`.
- New: `tools/interface-parity/replay-report.mjs` reads the page's replay
  report in the browser under test; `scripts/check-replay-equivalence.py
  --sweep --browser firefox` uses it. `session-check.mjs` takes
  `GATE_BROWSER=firefox`. Both run in the gate batch from b325.

## Replay sweep: passes

`python3 scripts/check-replay-equivalence.py --sweep --browser firefox`:
native (release) against WASM in Firefox, field by field, 0 browser errors.

| Seed | Schedule | Days | Final fingerprint | AI orders | Events | Space / ground battles |
|---|---|---|---|---|---|---|
| 1 | burst | 200 | `v1:1517094c93037…` | 1,395 | 4,757 | 5 / 5 |
| 1 | spread | 200 | same | 1,395 | 4,757 | 5 / 5 |
| 2 | burst | 200 | `v1:eea73929f23ed…` | 1,348 | 3,856 | 4 / 2 |
| 2 | spread | 200 | same | 1,348 | 3,856 | 4 / 2 |
| 3 | burst | 200 | `v1:ede8dd8d6b337…` | 1,594 | 4,701 | 4 / 6 |
| 3 | spread | 200 | same | 1,594 | 4,701 | 4 / 6 |

The battle case (seed 42, system 289, 2 against 3 ships) gives the same
automatic fingerprint `v1:e2020829f4c75d81` and the same tactical digest
`23204e5a3f8e6bd5` after 3,072 steps natively and in Firefox.

## Session check: passes

`GATE_BROWSER=firefox node tools/interface-parity/session-check.mjs`:
`new-game-replays` passes (a new game left to run replays to the page's own
state) and `off-without-query` passes (without `?session-check=1` the call
does nothing).

With the Chromium runs (`../2026-11-20-*`, `../2026-11-29-browser-session-check/`),
the replays match natively, in Chromium and in Firefox.
