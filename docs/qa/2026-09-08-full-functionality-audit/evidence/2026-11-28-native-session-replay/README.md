# Native session replay against a played game

Date: 2026-11-28. Agent check, not a human one. The tracker item "Ten sam
wynik natywnie i w przeglądarce" (F-011) has the app keep a session log
(the start state and the player's commands with their day and place in the
day) and a developer command, Check Session Replay, that replays the log
and compares the result with the game. Until now it had been exercised by
tests only, never against a game played with the mouse.

## Setup

- Linux, `Xvfb :99` (1280 by 1024, Mesa software GL) driven by `xdotool`;
  the harness is in `agent_docs/agent-tooling.md` ("a nested X server with
  xdotool").
- `scripts/launch-native.sh --seed 42 --commands` with `Start game: Empire`
  only; every order below was given with the pointer.
- The command palette (grave accent) ran Check Session Replay; Export Game
  Log wrote the message log, and from `5f483db8` the result is also in
  `game.log` as `[session] ...`.
- Logs and screenshots are under
  `.artifacts/native-checks/2026-11-28-session-replay/` (original artwork,
  not committed; hashes in `screenshots.sha256`).

## Before the fix: no session ever matched

Built from `4ef0fff0` (binary `66d6c811...`):

| Run | Player commands | Day | Result |
|---|---|---|---|
| eight orders | regiment unload and load, Vader's Recruitment, Fleet 1 Confirmed Move to Chandrila, Fleet 2 Move to Balmorra, speed changes | 9 | differs |
| no orders | speed changes only | 3 | differs |

A temporary diagnostic (kept in `5f483db8`) named the differing paths of
the save form, the same in every run with or without orders:

```
/clock/accumulator: replay 0.0 game 0.248...
/clock/sub_tick: replay 0 game 122
/day_rolls: replay [] game [0.506...]
/player_agent/advice_list/entries: replay [] game [{"kind":6,"number":16},...]
/player_agent/advice_list/flags: replay 0 game 268435456
/player_agent/advisor_last_day: replay [] game [0,0,0,...]
```

Nothing of the simulation differed. These parts are the app's alone: the
frame clock's position and its sub-tick count (read only by the advisor and
the agent's advice), the open day's rolls (drawn from `sim_rng`, which
matched), and the agent's advice and advisor schedule, which windows the
player opens drive. The replay runs none of them, so from day 1 at any
speed (the sub-tick count is above zero) the check could not match.

## The fix (`5f483db8`)

`session::session_differences` compares the save forms with
`session::SESSION_UNCOMPARED` (those five paths) left out and names up to
64 differing paths; the app's message shows the first eight. Everything
else, the world, fleets, missions, AI, economy, `sim_rng` and the rest,
is still compared exactly. Tests: `a_session_comparison_leaves_out_the_frame_clock_and_the_advice`
(fails without the change), `a_session_comparison_names_a_simulation_difference`,
`the_differences_name_an_array_element_and_shorten_long_values`; mutants on
the comparison 14 of 14 caught.

## After the fix

The same eight orders, given again with the pointer in a new Empire game
(`orders-fixed/`):

```
[session] Session replay matches the game: 8 commands, day 8, 0 unrecorded
[session] Session replay matches the game: 8 commands, day 35, 0 unrecorded
```

Both fleets' trips (6 days to Chandrila and the Move to Balmorra) end well
before day 35, so the match covers the orders' effects, not only their
issue. Whether Vader's mission had ended by then was not checked. The
binary for this run was built from the tree committed as `5f483db8`
(`binary.txt` names its parent `4ef0fff0`, dirty).

## Not covered

- A player battle (the alert and the tactical battle) is still not in the
  session log; no battle occurred by day 35.
- The browser has no session check yet (developer mode is native only).
- One side (Empire) and one seed.
