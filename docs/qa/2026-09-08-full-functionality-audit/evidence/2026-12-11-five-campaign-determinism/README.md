# Five 5,000-day campaigns repeat and resume alike (F-011)

Date: 2026-12-11. Engine: `df8e65c47` (save v144). Data: the owner's
`data/base`. Native release build, Linux.

## What ran

Seeds 1 to 5, dual AI, Medium speed, the AI passes run in a burst
(`AiPassSchedule::Burst`), 5,000 days each. Each seed ran three runners in
one process:

- `first` and `again` from the same seed, each with its own hash keys (every
  `HashMap` in a process draws other keys), so a walk in hash order would
  part them;
- `resumed`, saved to a slot and loaded again every 250 days.

Every 250 days the three fingerprints were compared. The whole run was
then repeated in a second process per seed.

## Result

- All 20 checkpoints of all five seeds: `first` = `again` = `resumed`.
- The second process gave the same 20 fingerprints for every seed
  (`logs/seedN-run1.txt` against `logs/seedN-run2.txt`, identical).
- Every seed's 20 fingerprints differ from one another: the games run on to
  day 5,000.

Before `df8e65c47` the resumed game parted from the others: seed 1 on day
100 (`slotmap`'s encoding rebuilt each map's free list highest first, so
the next object took another key after a load).

## Kept as a test

`crates/rebellion-data/tests/save_resume.rs`
`five_dual_ai_campaigns_of_5000_days_repeat_and_resume_alike` (ignored: it
needs the original data; about 5 minutes in release) runs the same check,
and `a_dual_ai_campaign_reloaded_every_50_days_ends_as_one_never_reloaded`
the short one (seeds 1 and 2, 400 days, a load every 50). The gate batch
runs only the tests that need no game files, so both are run by hand:

```bash
cargo test --release -p rebellion-data --test save_resume -- --ignored
```

## Native against WASM over 5,000 days

The batch's replay sweep (`rebellion_data::replay_sweep`,
`scripts/check-replay-equivalence.py --sweep`) compares native and WASM
over seeds 1-3 and 200 days. For this check its constants were raised for
one run (`sweep-5000-days.patch`, reverted after): seeds 1-5, 5,000 days,
a sample every 250 days, both AI schedules (burst and spread), and the
seed-42 battle case. The WASM was the interface-test build of that tree
(`scripts/build-interface-test-wasm.sh`, sha256
`2bc79b7caea7017b57a01d335cea8835fae40727b79a74b7640439f2b5179f3b`).

- Firefox 161.0.1 (`replay-report.mjs`): passed, 0 browser errors
  (`logs/sweep-firefox.json`).
- Chromium 158.0.8127.107 through the same Playwright runner
  (`GATE_BROWSER=chromium`, `CHROMIUM_PATH=/usr/bin/chromium`; the patch
  lets the script take `--browser chromium`): passed, 0 browser errors
  (`logs/sweep-chromium.json`). agent-browser's single evaluate timed out
  on a run this long, so it was not used.

All ten runs match native field by field, samples included, and the burst
and spread schedules end each seed on the same fingerprint (seed 1
`v1:78796ff68948da29`, seed 2 `v1:de41e26f2b167a82`, seed 3
`v1:445c862b15c39686`, seed 4 `v1:bf66fdb0d4259161`, seed 5
`v1:96d89d0c0352cd5a`). Both browsers'
summaries are identical.

## Not covered here

The remaining F-011 items: headless and interactive paths, and mid-combat
state.

`logs/SHA256SUMS` holds the logs' hashes.

## Resumed sweep in the gate batch (b339)

`eee35ef20` resumes the sweep's spread run from a save at every sample, in
native and in WASM, so every gate batch now checks a resumed game against the
burst run and native against WASM. Batch b339 (Linux, Firefox): workspace
4581 passed, fixtures 276 passed, all 41 gates 0, the 180-case battle run 0;
`replay-sweep-ff`: PASSED, 6 runs, 0 browser errors. F-011 is remediated
on this evidence (see the audit report).
