# Fleets in transit in the original (F-007, roadmap M1)

Date: 2026-11-29. Agent measurement, not a code change. The owner asked
whether the M1 guide "transit ≤10% of fleets" comes from the original. It
does not: it was set on 2026-09-10 for the retired heuristic AI. This run
measures the original's own share so that the guide can be set from it.

## Original

Original REBEXE.EXE (SHA-256 b3fe3997…ed6ab) on the Windows 10 VM (19045),
QMP input. New game: Alliance, Medium, Standard galaxy, Standard Game, Fast.
The player gave no orders; the Empire is the original's AI. Battle alerts
were answered with Simulate. The game was saved about every 50 days into the
guest slots and the saves copied out. The Empire won after day 1399 (end
film, then the new-game screen). Once, after Simulate (Battle at Vagran,
between day 363 and day 413), the original quit to the desktop; the run went on from the
day-363 save.

A fleet is counted as in transit when its `+0x50` has bit `0x10`: the
original refuses an order to an object en route with that bit
(`FUN_004f9860`, error 4). The save writes `+0x50` in each object's base
record (`FUN_004f9340`). The fleets counted are the master tree's fleets
(type 8) that hold anything; every system also carries empty fleet records.
In-transit fleets also have `0x800` set; the Alliance's only en-route
fleets followed "The Alliance fleet has withdrawn to …".

| Days sampled | Samples | Empire fleets | In transit, mean | In transit, most | Total |
|---|---|---|---|---|---|
| 31 to 1399 | 27 | 9 to 28 | 3.7% | 18% (2 of 11, day 31) | 13 of 386 |

Per sample: `.artifacts/a0-vm/2026-11-29-transit/original.txt`. In 15 of
27 samples no Empire fleet was in transit.

## Port, same setup

`rebellion-playtest data/base --seed N --ticks 1500 --ai-faction empire
--speed fast` (Empire AI, idle Alliance, Standard galaxy, Medium) at commit
767a63b9 with a temporary, uncommitted count every 50 days of fleets
holding anything, per side, and of their movement orders
(`port/sidecount.patch`). Days 50 to 1400:

| Seed | Samples | Empire fleets | In transit, mean | In transit, most | Total |
|---|---|---|---|---|---|
| 1 | 28 | 4 to 10 | 28% | 67% | 62 of 205 |
| 2 | 28 | 5 to 17 | 16% | 56% | 51 of 301 |
| 3 | 28 | 5 to 10 | 18% | 50% | 39 of 217 |
| 4 | 18 (game ended) | 5 to 11 | 34% | 71% | 47 of 145 |
| 5 | 28 | 6 to 15 | 21% | 70% | 67 of 294 |

All five: 266 of 1,162, 22.9%.

## Port on the same galaxy (correction)

The original's middle galaxy icon ("Standard") makes 150 systems (15
sectors); the port's playtest default `GalaxySize::Standard` makes 100. The
port's 150-system galaxy is `GalaxySize::Large`. The same five seeds on it
(temporary `GALAXY=large` switch, days 50 to 1400): 257 of 1,441, 17.8%
in transit (most 50% to 75% per seed); fleets that changed system between
50-day samples 14.2% (original 8.4%, `tools/moves.py`); days left of a trip
in flight, median 13 (original 8: the en-route fleet's `+0x44` is its
arrival day, `FUN_00556430`; `original-remaining.txt`).

## Result

The original's AI keeps far fewer fleets in transit: 3.7% on average and
at most 18%, against 18% on average and up to 75% in the port on the same galaxy. A 10% guide
on the mean holds for the original and fails for the port. The port's
Empire also has fewer fleets (4 to 17 against 9 to 28). Both point at the
port's AI fleet planning (`ai_plan.rs` moves, see
`2026-11-28-five-campaigns/`).

Limits: one original game, one setup (idle Alliance, Empire AI); 50-day
samples; the bit `0x10` reading rests on `FUN_004f9860` and the withdrawn
fleets, not on a fleet watched in flight.

## Files

Kept in `.artifacts/a0-vm/2026-11-29-transit/` (not committed: saves of the
original). `saves/SHA256SUMS` 83aa18ce0a39e6bc, `original.txt`
d703b01d50fb6a2f (first 16 hex digits). Tools in `tools/` (`count.py`
reads the saves with `~/VMs/rebellion-win10/savetree/st.py`). The six guest
slots were restored from `C:\savebak1123`; `fc /b` found no differences in
any (`shots/z-restore.png`).
