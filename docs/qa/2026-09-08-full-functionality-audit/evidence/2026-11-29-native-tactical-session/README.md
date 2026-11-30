# A played tactical battle in a native session

Date: 2026-11-29. Agent check, not a human one. F-011, tracker item "Ten sam
wynik natywnie i w przeglądarce" (stage 6 of
`docs/plans/2026-11-24-player-orders-in-replay.md`).

Native release build on Xvfb (`:99`, 1280x1024), launched by
`scripts/launch-native.sh --seed 42 --commands` with the one line
`Start game: Alliance` (Easy, Small Galaxy, Standard Game). Driven with
xdotool by the script `battlerun.sh` kept with the run:

1. The Yavin fleet (2 ships) gets Move to Bortras: the palette's
   `Open fleet icon menu: Yavin`, Move, then Bortras in the Sesswenna sector
   window.
2. Game Speed Fast from the day readout's menu.
3. Battle at Bortras. Take Command; the battle is unpaused and runs
   with no further input to its end ("The Alliance fleet is victorious").
   The Empire's planet squadron took off for it (a sortie group).
4. The Battle Summary closes; the palette's Check Session Replay runs.

Result (`game.log`):

```
[battle_alert] command=take_command resource=10725 status=paused_tactical
[session] Session replay matches the game: 6 commands, day 86, 0 unrecorded
```

Two earlier runs found two faults, both fixed before this run:

| Run | Check Session Replay | Cause | Fix |
|---|---|---|---|
| with the palette's See Everything (debug) | `no battle waits at system DatId(142)` | the debug view changes `object_views::side_explored`, which the AI reads; the replay does not have the flag (not saved), so its AI acted otherwise. | none in code: the check is not valid with the debug view; recorded as a finding |
| first run without it | differs, 1 unrecorded; replay `subsystem_hits` 1, game 0 | the Empire's sortie group (`squadrons::scramble`) has no creation serial, so the outcome had no name and was not logged; the replay fought the battle automatically | `player_battle::FleetName::Sortie`: a sortie group is named by its place among the battle's sorties |
| second run | differs at `/fog_empire/visible` only | the app's day presentation advances the Empire's fog (`DayStep::FogAdvanced`); the session replay never advanced the side the player does not play | the replay's `BattleTaker` advances it |

Files are kept in `.artifacts/native-session/2026-11-29-tactical/` (not
committed; screenshots show original art). SHA-256 (first 16 hex digits):

| File | SHA-256 |
|---|---|
| `game.log` | `2aa1e2aaf16fdc64` |
| `ordered.png` | `4d59002c322d49b9` |
| `alert.png` | `a8f29d884481c400` |
| `summary.png` | `80a83663cec3b1e3` |
| `check.png` | `6a1088d07d00cd80` |

Binary: `0f7f46d2ea1b0133cd6208755a1ba903882ce5023e059fcd42d234a0555646ff`,
source 989e01b3 with the two fixes uncommitted (`binary.txt`).

## 2026-11-30: the same run with See Everything on

The first row of the table above recorded that the check is not valid with
the debug view. Since c8b05495 the debug view is the windows' only: the AI,
the missions and the orders read the side's copies (`object_views::side_*`),
the windows `shown_*`. The run was repeated with `battlerun-se.sh`, which
differs from `battlerun.sh` only in its command file: `Start game: Alliance`
then `See Everything (debug)` (`[dev-command] done` in the log).

```
[battle_alert] command=take_command resource=10725 status=paused_tactical
[session] Session replay matches the game: 6 commands, day 86, 0 unrecorded
```

The battle alert, the summary lines and the session line are the same as
in the run without the debug view (their log lines hash alike,
`5d4ee41a4836` by md5 in both logs).

Files in `.artifacts/native-session/2026-11-30-see-everything/` (not
committed; screenshots show original art). SHA-256 (first 16 hex digits):

| File | SHA-256 |
|---|---|
| `game.log` | `5eb40ee3db48cc19` |
| `ordered.png` | `7b5c2883e8d79aaf` |
| `alert.png` | `a8f29d884481c400` |
| `summary.png` | `0c73734d094256a4` |
| `check.png` | `31e493f7f124a78f` |
| `battlerun-se.sh` | `0ab7bf73e5133a76` |

Binary: `81b6a30245f1362ccfaca76be0035684b8e46de7b10f21c8680ca102a90fcb81`,
source 2086585f (the crates clean; the tree held only the untracked files
and the modified, uncommitted `web/open-rebellion.wasm`).
