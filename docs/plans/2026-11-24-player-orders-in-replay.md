# Player orders in the replay (tracker platform 1)

Approved by the user on 2026-11-23 ("tak zapis rozkazów gracza"). Today a
replay holds only engine commands (`AdvanceTicks`, `SetSpeed`, ...), so no
app session can be replayed (`agent_docs/deterministic-replay.md`, "Next
implementation boundary").

## Boundary

The app turns a player's order into a `PanelAction`, and
`panel_actions::apply_panel_action` changes the state. Each state-changing
action moves, in stages, into a shared function in
`rebellion-data::player_command` that takes a `PlayerCommand` and the states
it touches and returns an outcome; the app maps the outcome to its messages
and sounds, and the replay runner applies the same command through
`ReplayCommand::Player`. One function, two callers, so the app and a replay
cannot drift.

## Identity

A replay names objects by ids that survive a fresh run from the same seed,
never by slotmap keys:

- systems and characters by their `DatId`;
- fleets by creation serial (`FleetNames::fleet_serial`, save v111);
- regiments by object id (`ObjectViews::regiment_id`).

## Stages

1. Fleet dispatch (`DispatchFleet`, with the regiments it carries): the
   shared function, the replay command, the app's call, a native test that
   the app's path and a replayed command give the same fingerprint.
2. The app records its commands with their tick and side (a session log),
   and a session can be written as a replay artifact.
3. The other orders, one family a stage: fleet join and split, character,
   regiment, squadron and special-force moves, missions, production
   (build, stop, reserve, destination), bombardment, assault, command and
   retire orders, renames.
4. A browser gate: a short scripted session replayed natively and in WASM
   to the same fingerprints.

Not in scope: a played tactical battle's own command stream (its own
stage later), and the format version stays 2 while commands are only
added (a file with a player command fails closed on an older reader).

## Progress (2026-11-24 night)

- Stage 1: fleet dispatch (99801c59).
- Stage 3a-3e: regiment, squadron, fleet-join and headquarters moves;
  production (Reserved, Stop, Build, Destinations to a system or a
  fleet); missions; renames, Create Fleet, ships into the spare fleet;
  Move of characters, special forces and groups; products' moves;
  command and Retire orders. Each order's app arm calls the same
  function the replay applies, and a seed-42 test per family compares the
  app path's fingerprint with the replay's.
- Stage 2: `session::SessionLog` and the app's logging (each order with
  its day and moment, speed changes) and the palette's "Check Session
  Replay"; `CampaignDayRunner::run_day_with_orders` puts an order between
  a day's AI passes, as the app's frame step does.
- Days one long frame begins together (one set of rolls, one day's
  passes) are logged and replayed together (b33ff69b).
- Every order's aftermath (`after_order`: an order's units placed in
  their containers) runs in the app and in the replay.
- Stage 3f: Planetary Bombardment and Assault. The galaxy's parts of a
  system's destruction (`destroy_system`) and of an occupation
  (`occupy`, `occupy_after_landing`) moved out of the app's
  `destroy_planet` / `apply_system_occupation` / `occupy_system`, which
  keep only their messages; the strike's stream is seeded by the day, as
  before.
- Seen on the way: the save-state fingerprint encodes slotmap key
  versions. A product's move stages and drops a fleet; a live world
  reuses the slot with a new version while a state loaded afresh hands
  out a first-version slot, so the same game state can fingerprint
  differently before and after a save and load. Replays run in one live
  runtime, so they are unaffected; a fingerprint across a save and load
  is not a game comparison until keys are normalised.

## Stage 5: the player's battle (2026-11-29 plan)

The app takes a day's first battle for the player (`take_battle`, at the
combat step of `day_head`, the start of the day): it opens the battle alert, stores the sorties,
marks the system's combat cooldown, and the day's other battles wait. The
player then answers: Simulate Results or Retreat resolve the abstract
battle with 256 rolls from `sim_rng` (part of the save), or Take Command
plays the tactical battle. The headless runner fought the battle at once
with the day's rolls, so a session with a battle never replayed.

1. A shared `resolve_player_battle` in rebellion-data (the app's
   AutoResolve arm without its messages and advisor): rolls from the
   state's `sim_rng`, the AI's retreat orders and the player's, the abstract
   battle, losses, sortie recovery, loyalty, the loser's withdrawal and the
   blockade's withdrawal hook.
2. The session log records each battle the app takes (day and system) and
   the player's answer as `PlayerCommand::ResolveBattle { system, retreat }`
   at its moment (`ReplayCommand::PlayerBattle`; a player command would
   need the AI states and `sim_rng`); a played tactical battle is counted
   as unrecorded.
3. The replay's day start takes the same battles (a presentation that
   answers `take_battle` for the recorded day and system, marks the
   cooldown and keeps the sorties) and applies the answer through the
   shared function.

Done 2026-11-29: `rebellion_data::player_battle` holds the answer, the app
and the replay call it, and `SessionLog::record_battle` keeps it; the
session test `a_battle_the_player_answered_replays_to_the_game_s_state`
(seed 42, Simulate Results and Retreat) reaches the game's state.

## Stage 6: the played tactical battle (2026-11-29 plan)

Take Command plays the battle in the tactical engine (`rebellion-render`,
`TacticalState`), whose course depends on the player's clicks frame by
frame. The replay does not run that engine; it applies the battle's
outcome, as the player's command, through the same function as the app.

1. `rebellion_data::player_battle::TacticalOutcome`: what
   `tactical_flow::apply_results` reads from the finished session, with
   stable names: each ship by its fleet's serial and roster place (hull,
   hit counters, alive, escaped), each squadron by its fleet's serial and
   fighter place (craft left, docked carrier, in a hangar), the Death
   Star's fate, the winner and the passengers' injury rolls (the battle's
   rand stream after it).
2. `apply_tactical_outcome` in rebellion-data: `apply_results`' body (the
   losses, the squadrons' commit, stranded passengers and their injuries,
   cargo, loyalty), then the sorties' return, the loser's withdrawal and
   the blockade's hook, as the frame loop does after it. The app builds the
   outcome from the session (`tactical_flow`), records it as
   `ReplayCommand::PlayerTacticalBattle { system, outcome }` and applies it
   through the same function; the replay applies it to the battle its day
   start took.
3. Test: the app's presentation takes a seed-42 battle, the tactical
   session runs headless to its end (Observe Battle, as the sweep's staged
   battle), the outcome is applied and logged, and the log replays to the
   app's state; the existing `apply_results` tests keep passing through the
   new function.

Done 2026-11-29: `TacticalOutcome<F>` names fleets by key in the app and by
creation serial in the log (`by_serial`, `by_key`); a squadron docked on a
ship the session does not list is left out, as the commit passes it by.
`apply_tactical_losses` is `apply_results`' body and `apply_tactical_outcome`
adds the aftermath; the app's `tactical_flow::finish_tactical_battle`
records `ReplayCommand::PlayerTacticalBattle` and applies it, and the
replay applies it to the battle its day start took. The test
`the_battle_the_player_commands_lands_in_the_session_log_and_replays`
plays two seed-42 battles headless with Observe Battle (the first no side
presses, so the player withdraws after 20 000 steps) and replays the log
to the app's state; it fails without the record (one entry instead of
three) and without the replay's application (the second battle's fleet is
gone).
