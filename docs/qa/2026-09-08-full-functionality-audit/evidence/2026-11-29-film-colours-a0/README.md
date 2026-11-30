# Film colours against A0

Date: 2026-11-29. Agent check. Tracker item "Media w przeglądarce": the
note said MDATA.003's colours differ from A0, and that it was unsettled
whether the game or DDrawCompat causes it.

## Method

Each A0 capture (Windows 10 VM, original REBEXE through GOG's DDrawCompat,
QMP screendumps) was matched against every frame of the original Smacker
file decoded by ffmpeg 7 (`smackvideo`, each frame with its own palette;
the port's own-data decoder matches ffmpeg frame for frame). Rows 78..401
for the 640 by 324 films, the whole picture for MDATA.000. Script:
nearest frame by grey level, then exact RGB comparison and the number of
distinct colours.

| Capture | Film | Best frame | Exact pixels | Colours A0 / decoded |
|---|---|---|---|---|
| `intro/natural/f036.png` | 000 | 152 | 100 % | 38 / 38 |
| `intro/natural/f048.png` | 000 | 218 | 100 % | 61 / 61 |
| `credits/c006.png` | 005 | 34 | 99.9 % (credit text) | 85 / 84 |
| `credits/c012.png` | 005 | 50 | 99.9 % | 205 / 204 |
| `2026-11-15-audio/pre05-alliance-frames/a-200820019.png` | 003 | 124 | 100 % | 129 / 129 |
| `.../a-200828020.png` | 003 | 244 | 15 % | 41 / 147 |
| `.../a-200843021.png` | 003 | 469 | 0 % | 36 / 166 |
| `new-alliance/t05.png` (older run) | 003 | 239 | 15 % | 43 / 118 |
| `new-alliance-game/n005.png` (older run) | 003 | 325 | 0 % | 37 / 118 |
| `2026-11-15-audio/pre05-empire-frames/e-203832857.png` | 004 | 65 | 100 % | 202 / 202 |
| `.../e-203844857.png` | 004 | 245 | 52 % | 87 / 130 |
| `.../e-203859857.png` | 004 | 470 | 50 % | 108 / 200 |

## Findings

- The intro (000), the credits (005) and the first seconds of both
  new-game films (003, 004) show exactly the film's own colours in A0, so
  the original, under DDrawCompat, applies each frame's palette.
- Later in the new-game films, in every A0 run, the picture keeps its
  shapes but takes at most about 44 colours: a grey ramp in steps of 8
  plus the Windows static colours (for example `C0DCC0`, `FFFBF0`,
  `808000`) and a few cyans. No palette in the game's bitmaps holds that
  set (best match: 14 of 44 colours, TACTICAL.DLL bitmaps). The film's
  window has lost the palette: its colours are mapped to a system palette
  the game did not set.
- All films go through the same Smacker buffer code (`FUN_005f70e0`
  `SmackBufferOpen`, `FUN_005f6ec0` `SmackBufferSetPalette`,
  `FUN_005f7240` `SmackBufferNewPalette` per frame); the app's state
  changes reset the system palette (`FUN_00414330` -> `FUN_004163d0`), and
  none builds a grey ramp. The loss happens only while a new game is
  being set up behind the film.

## Decision

The port keeps each film's own colours, which is what A0 shows for the
intro, the credits and the opening of the new-game films. The new-game
films' later colours depend on the palette the emulated 8-bit display
holds while the game sets up behind the film; whether a real 8-bit
Windows 9x display loses the palette the same way cannot be checked on
this VM. Recorded as a palette deviation with a note (owner rule of
2026-10-30: palette-step deviations are accepted with a note).

Owner decision 2026-11-29: the deviation is accepted. The port keeps each
film's own colours throughout; the A0 palette loss in the later frames of
the new-game films is not reproduced.
