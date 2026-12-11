---
title: "Rebellion Reborn"
description: "Claude Code instructions for the Rebellion Reborn Rust reimplementation"
updated: 2026-09-08
---

# Rebellion Reborn

Rebellion Reborn is a Rust, macroquad, and egui reimplementation of Star Wars
Rebellion (1998). It runs natively and as WebAssembly/WebGL in the browser.

The September 2026 audit is the source of truth: the project is not yet 100%
functional. Do not repeat historical parity percentages as verified results.

## Current Workflow

- Read `progress.json` first. It is the ignored live recovery record; the older
  native-video record is `archive/progress.archived-2026-04-07-native-video.json`.
- Work one audit feature at a time and keep its JSON, Markdown, roadmap, and
  progress evidence synchronized.
- After a feature passes its required gates, commit and push it before starting
  the next feature. Never mark a partial or inferred result complete.
- Work directly on `main`; the repository intentionally carries no other local
  or origin branches during this audit.
- Run browser acceptance yourself with `agent-browser`, or through
  `codex-orchestrator` with Astra at medium effort. Either way, retain
  screenshots, network logs, console logs, and artifact hashes.
- Run native GUI acceptance with `cua-driver`, which sends background right
  clicks and keys (F3) into the macroquad window. Install, permissions, and
  call quirks are in `agent_docs/agent-tooling.md` ("Native GUI Acceptance").
- v1.0 is the public own-data browser build (owner, 2026-11-25): the engine
  alone, the player supplies their own game folder. Never deploy
  `runtime.orpk` or the movies; credentials never go in Git.
- GitHub Actions (`.github/workflows/ci.yml`, hosted runners only; owner
  2026-12-02) runs the checks that need no game files: tests, fixtures,
  provenance, the wasm32 build, the clean own-data package's boot
  (`clean-boot.mjs`), harness and Go tests. The browser gate batch needs
  the original data and stays manual on the owner's machine.

## Commands

`~/.local/bin/cc` is not a C compiler. Use the sanitized PATH for Cargo:

```bash
env PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/Users/tomdimino/.cargo/bin cargo check --workspace
env PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/Users/tomdimino/.cargo/bin cargo test --workspace
env PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/Users/tomdimino/.cargo/bin cargo run -p rebellion-app -- data/base
./scripts/build-wasm.sh
./scripts/package-web.sh dev
```

The workspace is formatted and CI blocks on `cargo fmt --check --all`
(2026-12-11): run `cargo fmt --all` before committing. Strict Clippy still
has an audited baseline: run it scoped to touched code and do not describe
the workspace Clippy gate as green until its finding closes.

## Architecture

- `crates/rebellion-core` — headless runtime types and simulation; no rendering.
- `crates/rebellion-data` — DAT loading, seeding, and persistence.
- `crates/rebellion-render` — macroquad/egui rendering and interaction panels.
- `crates/rebellion-app` — native/WASM entry point and interactive loop.
- `crates/rebellion-playtest` — headless campaign runner and JSONL telemetry.
- `tools/dat-dumper` — DAT codecs and TEXTSTRA extraction.
- `web` and `scripts` — browser shell, WASM build, packaging, and asset staging.

## Invariants

- Keep binary-layout `dat` types separate from runtime `world` types.
- Preserve original `DatId` identity; never persist slotmap keys directly.
- Every DAT parser must round-trip the original bytes through `DatRecord`.
- Keep `rebellion-core` free of rendering and platform I/O dependencies.
- Route simulation mutations through ordered `GameEffect` values and the
  authoritative integrator; economy precedes manufacturing.
- Do not claim bitmap correctness from decode or HTTP success alone. Require a
  resource mapping, cache hit, and inspected screenshot on each claimed platform.
- Preserve user changes and unrelated untracked files. Do not stage broad paths.

## Testing

- Name each test as a behavior sentence, such as
  `pause_finishes_the_current_day_then_holds`.
- A test that asserts original-game behavior cites its source in a comment or
  constant: a Ghidra function, a resource ID, or a manual page. Tests of our
  own helpers and layout need no citation.
- Never delete, weaken, or broaden an assertion to make code pass. Change an
  expectation only with evidence that it was wrong.
- Regenerate replay goldens or fixtures only for a named cause, such as a save
  format change or recovered original behavior, and name it in the commit.
- When one change writes both code and its test, show the test fails without
  the change before calling it done.
- Before committing, run `cargo mutants` on the touched files and close or
  explain each surviving mutant. See `agent_docs/agent-tooling.md`.
- Before committing simulation code, run `cargo run -q -p provenance-scan --
  check`. New rules carry a source (`FUN_`, GNPRTB, DAT) or a `port:`/`hyp:`
  tag; the baseline of uncited items may only shrink.

## Git and Dependencies

- Use conventional, atomic commits and stage explicit files.
- The repository stands alone: it is no longer a fork and has no upstream
  remote. Its history was rewritten on 2026-12-08; commits cited by older
  documents are mapped to their new hashes in
  `docs/history/commit-map-2026-12-08.txt`.
- Never run `gh auth setup-git` or switch the active `gh` account to fix a push.
  Git pushes use the macOS keychain and the repository-scoped credential user.
- Ask before adding production dependencies, changing architecture, or breaking
  save/data/network formats.
- Never commit original game data, generated bitmap packs, secrets, or tokens.

## Detailed Guides

- `docs/qa/2026-09-08-full-functionality-audit/index.md` — audit entry point,
  evidence contract, feature ledger, and definition of done. Read for all work.
- `agent_docs/manual-cross-check.md` — read the manual before and after each
  interface feature and settle its claims against the trace. Read for UI work.
- `agent_docs/roadmap.md` — active milestones and v1.0 release sequence. Read when
  choosing or checking off work.
- `agent_docs/architecture.md` — crate graph and data flow. Read before structural
  changes.
- `agent_docs/simulation.md` — tick order and system patterns. Read for game logic.
- `agent_docs/save-load.md` — save schema and migration notes. Read for persistence.
- `agent_docs/assets.md` — bitmap and HD pipeline. Read for visual asset work.
- `agent_docs/dat-formats.md` — binary formats and codec rules. Read for DAT work.
- `agent_docs/agent-tooling.md` — Codex, Fable, Ghidra, QA, asset, and deployment
  skill routing. Read before delegating or selecting a specialized workflow.
