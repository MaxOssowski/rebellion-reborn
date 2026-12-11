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

## Not covered here

Native against WASM over these 5,000 days (the batch's replay sweep
compares them over 200 days, seeds 1-3), and the remaining F-011 items:
headless and interactive paths, and mid-combat state.

`logs/SHA256SUMS` holds the logs' hashes.
