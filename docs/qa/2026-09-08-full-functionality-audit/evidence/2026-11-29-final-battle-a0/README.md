# A0 final battle, 2026-11-29

Copy of `.artifacts/a0-vm/2026-11-29-final-battle-24/README.md` (the folder with the saves, tools and frames is not committed). Hashes of the folder:

```
6a59bbac78a6daad  ./a-00-wrongbit-d89-no-event.png
37e74619050c9fef  ./b-00-leia-recruitment-mission.png
cc187bd7830b2142  ./c-00-run1-d315.png
ec4311033af7fa12  ./d-00-d367-before.png
9024c5bcdf0f3a02  ./d-01-d369-final-battle-in-index.png
251a01ff4f4df93d  ./d-02-rerun-index-strip.png
22adbcc397e6a50e  ./saves/FB3-ingame-b.SAV
b58dbd86cd38601d  ./saves/FB3-ingame-d107.SAV
a95e7c5e96f9af85  ./saves/FB3-ingame-d315-after.SAV
592346d462b8d026  ./saves/FB3-ingame-d345-rerun.SAV
9504920dea1205b1  ./saves/FB-luke3-d2.SAV
d0774d6ecaadc792  ./saves/FB-luke-d2.SAV
7a3648bed7c69ee6  ./saves/FB-luke-d89-ingame.SAV
8382a11f23f68d32  ./tools/chars.py
99da9d225d6a50dd  ./tools/lukeready.py
9beebfc165a6588d  ./tools/pull3.sh
ee9c8ca458cd9bd0  ./z-00-guest-slots.png
```

Original REBEXE.EXE, Windows 10 VM, QMP screendumps, run 03:05-03:54 CET. Nothing committed from this folder.
Hashes in `SHA256SUMS` (frames of the rerun in `seq/`, own `SHA256SUMS`).

## Setup

`FB-luke-d2` (d0774d6e) is a genuine new Alliance game (day 2) edited by `tools/lukeready.py`: Luke moved
captive to Coruscant with the Emperor (Vader on Mon Calamari), Force 120, `+0xac` bit 0 (captured).
Its first version set `+0xb0 |= 5`, which is the wrong bit: `FUN_00544da0` tests `+0xb0 & 2`, and
`Luke_SetFinalBattleReady` (`FUN_0056f6c0`) writes mask 2 (`FUN_0053a640(2, ...)`). So "bit 2" in
`ghidra/notes/final-battle.md` means mask `0x2` (bit 1). `FB-luke3-d2` (9504920d) sets `+0xb0 = 0x3`
(KnowsHeritage `0x1`, FinalBattleReady `0x2`) in all three records.

The story checks (`FUN_00549910`) run on events about Luke, Leia, Han, Chewbacca, Vader or the Emperor
(`FUN_005438a0` filter in the handlers). The trigger used: Leia sent on a Recruitment mission at Yavin (b-00).
In-game saves were pulled to the host (`tools/pull3.sh`) and read with `tools/chars.py`.

## Results

| Save | Day | State |
|---|---|---|
| FB-luke-d89-ingame (wrong bit) | 89 | Leia's mission done, Vader still on Mon Calamari, no story message (a-00) |
| FB3-ingame-b (FB-luke3) | not recorded (after day 18) | Vader in Coruscant's list, `+0x78 = 0x380`, not usable: DarthToLuke's Move order ran |
| FB3-ingame-d107 | 107 | the same bits (hyp: Vader moved again by the Empire; `+0x78` bit `0x80` is a mission, a Move order included) |
| FB3-ingame-d315-after (run 1 from d107) | 315 | all three at Svivren; Luke `+0xac` 0xb2 (free), `+0x98` = 2; Vader and the Emperor `+0xac` bit 0 (captured): Luke won (Force 120 >= GNPRTB 6151 = 100) and the three moved to the winner's destination |
| FB3-ingame-d345-rerun (run 2 from d107) | 345 | no battle yet, Vader on a mission at Coruscant (timing depends on the Empire's use of Vader) |

Run 3, from d345 with the Message Index open (seq/, d-00, d-01): between day 367 and day 369 the
Alliance's index gains, newest first, "Emperor Palpatine Captured", "Darth Vader Captured",
"Luke Skywalker Escaped", "The Final Battle" — so in the order The Final Battle, Luke escaped, Vader
captured, the Emperor captured, on one day. No film or pop-up was shown for it (every-3-s frames). Later
entries: "Luke Goes to Dagobah", "Luke Leaves Dagobah", "Luke Skywalker Force Growth", "Luke Skywalker
Arrives at Svivren". The game goes on (Standard game; Coruscant not taken).

The port posted only The Final Battle; it now also posts notification `0x1e0`'s escape and capture
messages after it (`final_battle_messages`).

Guest slot 3 restored from `C:\savebak1123`; six slots equal (z-00).
