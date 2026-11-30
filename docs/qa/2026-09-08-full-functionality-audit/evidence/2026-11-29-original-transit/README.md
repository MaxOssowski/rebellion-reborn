# Fleets in transit in the original (F-007, roadmap M1)

Date: 2026-11-29. Agent measurement, not a code change. The owner asked
whether the M1 guide "transit ≤10% of fleets" comes from the original. It
does not: it was set on 2026-09-10 for the retired heuristic AI. This run
measures the original's own share so that the guide can be set from it.

**Correction 2026-11-30: the first count missed most of the original's
movement.** The sections "Original" and "Result" below counted a fleet as
in transit only by the fleet's own `+0x50` bit `0x10`. That bit is set only
when a whole fleet moves. Ships moved by Create Fleet (`0x270`) or by
their own Move travel inside the destination's spare fleet
(`ghidra/notes/fleet-join-split.md`, "Spare fleets"; an en-route object is
in its destination's container, `FUN_00556390`), and that fleet's
`+0x50` lacks the bit. The ships themselves have it, and their `+0x44` is
their arrival day: in all 143 cases a day after the save's. Counted by
ship (`tools/count_ships.py`), the original moves more than the port. See
"Ships in transit" below; it replaces the result.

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
arrival day, `FUN_00556430`; `original-remaining.txt`). The original's
figures in this section rest on the fleet bit and its fleets only; the
section "Ships in transit" replaces them.

## Result (superseded 2026-11-30)

The first reading was: the original keeps 3.7% of fleets in transit on
average against 18% in the port, so a 10% guide holds for the original and
fails for the port. It counted the fleet bit only and is wrong; see the
correction above and the next section.

## Ships in transit (2026-11-30)

The same 27 saves, counted by ship (`original-ships.txt`), and the port on
`GalaxySize::Large` over 15 seeds (`port/ship-share-large.txt`: commit
58b904aa with the temporary count in `port/instrument2.patch`; days 50 to
1400 every 50; a port fleet in transit carries all its ships, so its
fleets and ships count the same way). The port had no Empire capital ship
in delivery (`DeliveryState`) at any sample, so none is missing from its
count.

| | Original, 1 game | Port, 15 games |
|---|---|---|
| Empire ships in transit, all samples | 143 of 796, 18.0% | 1,280 of 9,529, 13.4% |
| the same, mean of samples (most) | 21.7% (68%) | 15.4% |
| per game | | 6% to 24% |
| fleets holding ships with a ship in transit | 90 of 386, 23.3% | 868 of 5,714, 15.2% |
| days left of a trip in flight, median | 12 | 15 |
| ships that changed system between samples | 186 of 726, 25.6% | 438 of 2,562, 17.1% (seeds 1 to 5) |

The original's AI keeps more of its ships in transit than the port's, and
its one game lies inside the port's range per game. A 10% guide fails for
the original too. The extra movement seen in the port's fleet counts came
from the measure, not from the port's AI: the port moves single ships as
fleets of their own, which carry the bit the original sets only on its
ships. No change to the port's fleet movement follows from this
measurement.

Limits: one original game, one setup (idle Alliance, Empire AI); 50-day
samples; the bit `0x10` reading rests on `FUN_004f9860`, on the withdrawn
fleets and on every en-route ship's arrival day lying ahead, not on a
fleet watched in flight.

## Files

Kept in `.artifacts/a0-vm/2026-11-29-transit/` (not committed: saves of the
original). `saves/SHA256SUMS` 83aa18ce0a39e6bc, `original.txt`
d703b01d50fb6a2f, `original-ships.txt` 48309edb389671c3,
`tools/count_ships.py` de4bbec05efd4f07, `port/ship-share-large.txt`
47c01960aa0f04ca (first 16 hex digits). Tools in `tools/` (`count.py`
reads the saves with `~/VMs/rebellion-win10/savetree/st.py`). The six guest
slots were restored from `C:\savebak1123`; `fc /b` found no differences in
any (`shots/z-restore.png`).
