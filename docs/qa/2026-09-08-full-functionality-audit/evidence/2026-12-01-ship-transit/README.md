# Five 5,000-day campaigns: ships in transit against the original (F-007, roadmap M1)

Date: 2026-12-01. Owner decision of the same day: the M1 guide "transit
≤10% of fleets" is replaced by a comparison with the original. The 10%
guide was set by the audit on 2026-09-10 for the retired heuristic AI; the
original keeps 18.0% of its ships in transit
(`../2026-11-29-original-transit/README.md`, counted by ship).

## The criterion

Across the five seeds, the Empire's capital ships in transit, summed over
every snapshot, are within 0.5× to 1.5× of the original's 18.0%, that is
9.0% to 27.0%. The original count is the Empire's (its AI against an idle
Alliance), so the Alliance's share is a diagnostic. hyp: the tolerance is
ours; the original has one measured game, so it stays until more original
games are counted.

The measure is the one the original's count uses: a ship counts as in
transit when its fleet is on its way. The port moves a single ship as a
fleet of its own, so the earlier count of fleets in transit
(`../2026-11-28-five-campaigns/`) is not comparable.

## Run

Built from `66ca61b8` with the snapshot change of this commit
(`campaign_snapshot` gains `ships` and `ships_in_transit` per side).
`rebellion-playtest data/base --dual-ai --ticks 5000 --seed N --output cN.jsonl`
for seeds 1 to 5, the setup of 2026-11-28 (Standard galaxy). Snapshots every
250 days. The JSONL logs are kept in `.artifacts/campaigns/2026-12-01-ship-transit/`
(not committed); SHA-256, first 16 hex digits: c1 `501b7009f8611417`,
c2 `b38ad1d437e53752`, c3 `d902725dc44ef474`, c4 `acb4a3736f818c0c`,
c5 `4364c8605cd9a1a7`.

| Seed | End | Snapshots | Empire ships in transit | mean / most | Alliance ships in transit | mean / most |
|---|---|---|---|---|---|---|
| 1 | day 5000 | 20 | 18 of 353, 5.1% | 6.7% / 67% | 6 of 92, 6.5% | 4.3% / 33% |
| 2 | day 5000 | 20 | 41 of 687, 6.0% | 6.8% / 49% | 57 of 115, 49.6% | 33.2% / 100% |
| 3 | Empire wins day 2928 | 11 | 62 of 439, 14.1% | 17.4% / 47% | 10 of 78, 12.8% | 14.0% / 40% |
| 4 | day 5000 | 20 | 69 of 531, 13.0% | 11.7% / 50% | 103 of 473, 21.8% | 23.2% / 80% |
| 5 | day 5000 | 20 | 212 of 585, 36.2% | 31.7% / 62% | 99 of 220, 45.0% | 48.7% / 100% |
| all | | 91 | **402 of 2,595, 15.5%** | | 275 of 978, 28.1% | |

## Result

**Passes**: the Empire's 15.5% lies within 9.0% to 27.0% of the original's
18.0%. Per game the port ranges from 5.1% to 36.2%; the original's one game
(18.0%) lies inside that range.

Differences from the original's measurement, recorded, not corrected: the
original game ran 1,400 days on the Large galaxy with 50-day samples and an
idle Alliance; these runs are 5,000 days on the Standard galaxy, both sides
under the AI, with 250-day samples. On the Large galaxy with the Empire AI
alone the port gave 13.4% (`../2026-11-29-original-transit/`), also inside
the band.
