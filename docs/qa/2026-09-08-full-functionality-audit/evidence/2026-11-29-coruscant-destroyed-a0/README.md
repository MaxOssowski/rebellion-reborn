# Coruscant destroyed by the Death Star, against A0

Date: 2026-11-29. Tracker item "Ekran końcowy z każdej drogi" (victory),
F-005.

## How

Earlier tries could not bring a Death Star to an Alliance-held Coruscant:
the only Empire-player saves with one were header side-flipped, and the
original ignores orders there. With the save editor
(`ghidra/notes/original-save-format.md`) a genuine new Empire game was used:
STDE-d2 with Fleet 1's Imperial Star Destroyer retyped to a Death Star
(`dspatch.py`, part 13), Coruscant's 17 regiments and squadrons moved to
Balmorra (`fleetmove2.py`) and Coruscant flipped to the Alliance
(`sideflip.py`); the header is not touched, so the player's orders work.
Second save: the Emperor moved off Coruscant to Balmorra (only in the views
that held him) and the Emperor and Vader marked captive (`captive.py`, the
partial capture of part 13). Saves, frames and tools are in
`.artifacts/a0-vm/2026-11-29-coruscant-destroyed-23/` (not committed).

## Results

1. Fleet 1's menu, Planetary Bombardment, offers Destroy System (a-01); it
   plays the destroy film with "The Death Star has destroyed the Alliance
   system Coruscant." (a-02, a-03).
2. **Leaders free (Standard game): the game goes on.** After the film the
   strategy screen returns with Coruscant an asteroid field; no caption
   film, no ending; on day 13-15 the index holds only Maintenance Shortfall
   (a-04, a-05). The port plays no film for bit `0x200` and ends nothing.
3. **Emperor and Vader captive: the Alliance wins at once.** The destroy
   film, about 20 s on the strategy screen with the Imperial advisor, the
   Empire's defeat film, the crawl "Your failure is now complete. The
   Galactic Empire lies in ruins and the galaxy is in the hands of the
   Rebels. ... a new age of Imperial order....", then the main menu (b-01,
   b-02). The port decides the same win from the word (`victory.rs`, test
   `a_destroyed_coruscant_wins_the_standard_game_for_the_alliance_only_with_both_leaders_held`)
   and plays the advisor's speech, the defeat film for an Empire player and
   the crawl.

What this does not support: the captures come from edited saves (Death
Star, Coruscant's side, the partial captives), so nothing about how a game
reaches that state; which ending film number plays is read from the port's
table, not from the frames.

## Captures

| File | SHA-256 |
|---|---|
| `a-00-dscora-coruscant-alliance-fleet1-ds-d4.png` | `8e5753579f009aa2bfc1806d11251df8f6f6753191aeceb91e227a644faa6e79` |
| `a-01-bombardment-submenu-destroy-system.png` | `d2c285a9220b3de7a4a3db54b7f5bfceb8e5e00fdd8483700de1e6719e60b35c` |
| `a-02-destroy-film-caption.png` | `3d1a9089c32e34bb57363336cdfb0003a2432a11c68969275c84a630b2748b99` |
| `a-03-free-leaders-sequence.png` | `21d4b25671f60728a20e68119998a0aa3c64c697df8bea8609ba9987ce35352a` |
| `a-04-free-leaders-game-goes-on-d13.png` | `13bac6477074b50aa899fc1883f90d1141893af84b4d27e8e389941c7e895164` |
| `a-05-free-leaders-index-d15.png` | `28770f0639b1dbbbe33458f28ea5890d3edd710bacf659005fd4a4dc38ace1a2` |
| `b-00-captive-leaders-save-d4.png` | `c2726b61edde41f4d933d129024c9ac2ba093b44c84805913d5490a4cfebd21f` |
| `b-01-captive-sequence-destroy-advisor-defeat-film-crawl.png` | `6d4b0da4e535d9ff8c6dd297c32ca7115502c6f4e1a8a5d75ce00960d5e36694` |
| `b-02-captive-crawl-to-main-menu.png` | `6ef430982fc54eb299644624162bc69297f190063478aaca08d579633361c4e7` |
| `z-00-guest-slots.png` | `2edf07d07faa32c7778b9693c9476e5437d65d14edb7efab351bcd2be46eb769` |
