# M2: one battle state for the automatic and the tactical battle

Owner approval: 2026-11-29 ("M2 tak"), started 2026-11-30. Roadmap M2,
"Make automatic, tactical, and ground combat share resumable core state and
calculations".

## What the original does

- One battle object per battle. States 7 (tactical) and 8 (abstract) of
  `FUN_0040a050` both build it with `FUN_0040afa0` and `FUN_0040b0e0` ->
  `FUN_00595d60`, the same units for either mode; only the module's `+0x668`
  flag differs (`ghidra/notes/battle-flow.md`).
- The abstract mode steps those units through its own manager and side
  commanders (`DAT_006bc4a8`, `FUN_005ae9c0`, `FUN_005d14d0`); the tactical
  mode through the tactical manager (`DAT_006bc4a0`, `FUN_005c8780`). The
  two managers are separate code (`abstract-battle.md`, correction s55), so
  their calculations are not all shared.
- One reader applies either mode's result to the galaxy: `FUN_0040c780`
  (states `0x16` and `0x17`), then state 9's withdrawal (`FUN_00516ef0`) and
  loyalty (`FUN_00517270`).
- A tactical battle that names no winner and sets word 6 is run again as the
  abstract battle (state `0x16` back to 8) on the same units.
- Ground fighting is a separate event (Planetary Assault, `FUN_00563390`;
  `ground-combat.md`), not part of the space battle.

## What the port has (2026-11-30 map)

- Already shared: the units. `AbstractBattle` wraps the tactical
  `BattleSession`, built by `BattleSession::new_for_fleets`; capital damage,
  recharge, maneuverability, arc strengths, commander targeting and the
  withdrawal test are shared functions.
- Not shared:
  1. Two result records and two loss writers:
     `SpaceCombatResult` + `integrator::apply_space_combat_result_inner`
     (alive-hull index, Death Star by class, squadrons by craft only,
     passenger rolls from `sim_rng`) and `player_battle::TacticalOutcome` +
     `apply_tactical_losses` (roster place, Death Star fate, docking and
     carriers, rolls from the battle's rand stream).
  2. Three copies of the aftermath: `simulation.rs` (headless day),
     `player_battle::resolve_player_battle` (Simulate/Retreat, replay),
     `player_battle::apply_tactical_outcome` (Take Command).
  3. Simulate Results builds its battle from 256 new rolls of the save's
     `sim_rng`, not from the seed its day drew for the battle (the one the
     alert's session and an untaken battle use).
  4. A tactical battle with no winner ends as a draw; nothing continues it
     as abstract (`abstract_battle::resolve_abstract` has no caller).
  5. No battle can be saved and resumed: `BattleSession` and
     `AbstractBattle` have no serde, and the save has no battle or sortie
     field.
  6. Calculation pairs per mode: fighter damage, fractional capital damage,
     weapon fire, target choice, retreat, Death Star, trench run, winner.

## Stages

Each stage is committed on its own, with a test that fails without it.

1. **One result, one commit.** The automatic battle's finished session gives
   the same `TacticalOutcome` as a commanded battle, and one function
   commits any battle (losses, sorties' return, loyalty, withdrawal,
   blockade) for the headless day, Simulate/Retreat, the replay and Take
   Command. `SpaceCombatResult` stays only as the telemetry and
   presentation record.
   Done 2026-11-30: `abstract_battle::fight_space_battle` returns the
   finished session; `player_battle::battle_outcome` reads either mode's
   session; `commit_losses` is the one loss writer (the old
   `apply_space_combat_result_inner` is gone, its six tests moved onto it)
   and `battle_aftermath` the one aftermath for the headless day,
   Simulate/Retreat, the replay and Take Command. Changes for the
   automatic battle: injuries from the battle's rand stream, squadrons'
   docking and carriers, and a fleet whose Death Star ship fell loses its
   Death Star in both modes.
2. **Simulate fights the day's battle.** Correction 2026-11-30: the
   original builds the battle object after the answer (state 8 builds it,
   as state 7 does; `battle-flow.md`), not at the alert, so the answer
   builds the battle again from the same fleets. What differed was its
   rand: the answer drew 256 new rolls from `sim_rng`, giving another battle
   than the day drew and moving every later day's rolls.
   Done 2026-11-30: `PendingBattle::seed` carries the day's seed
   (`abstract_seed` of the day's combat rolls, which `take_battle` now
   receives); Simulate/Retreat, the session replay and the app use it and
   draw nothing from `sim_rng`. A taken battle answered with Simulate
   Results is the battle the day would have fought without the alert
   (same orders).
3. **No winner: on as abstract.** A commanded battle that ends without a
   winner continues as the abstract battle on its units (state `0x16` ->
   8), after reading word 6's condition from the decompile.
   Read 2026-11-30: word 6 is the tactical manager's `+0xa08`, set only by
   its slot `+0x20` (`FUN_005bf290`, which also ends the battle at once,
   `+0x8c4`), called by command `0x7c` in `FUN_0059fd40`: Simulate
   Remainder in the battle options. The manager's update then returns at
   once (`FUN_005a9ec0`, `FUN_005bea30`), so the result words stay as the
   battle left them. `FUN_0040c780` gives a winner from words 1 and 3 when
   a side is out; otherwise it stores none, applies the losses so far to
   the fleets and sends state `0x16` back to 8, which builds the abstract
   battle from the fleets as they now stand and applies its result before
   state 9. The port's Simulate Remainder instead answers like the alert's
   Simulate Results: it fights a new abstract battle from the fleets as
   they stood before the commanded one, so the commanded battle's losses
   are undone. Fix: commit the commanded battle's losses, then (without a
   winner) fight the abstract battle from the galaxy, with the battle's
   rand stream continued (`port:` the original's one rand stream), commit
   it with the aftermath, and record both in the session log.
   Done 2026-11-30: Simulate Remainder ends the session at once
   (`BattleSession::end_for_the_remainder`: a winner only when the end
   wait runs, else none) and the app commits it at once. `commit_battle`
   takes an outcome with no winner as word 6: it commits the losses, then
   fights the abstract battle on every fleet of both sides still at the
   system, from the battle's rand stream after the injuries, with the AI
   side's retreat order read before the losses (the galaxy as at the
   alert) and the player's cleared (Take Command), commits that, then the
   aftermath once. The session log keeps the commanded outcome (winner
   `null`), and its replay fights the abstract battle again the same way.
   The Battle Results show the abstract battle's result on the commanded
   battle's units (`port:`, the original's report after it is not traced).
4. **A battle in the save.** `BattleSession`, `AbstractBattle` and the
   sorties serialize; a save made during a battle (Game Options in the
   battle) restores it. Save-format bump, named in the commit.
   Closed 2026-12-01 without code: the original saves no battle.
   `FUN_00407180` disables every Save row in states 0 and 20..23 (`0x14`
   to `0x17`, the running and the applying battle; `game-options.md`), and
   A0 TAC-06-C007 shows each Save grey in a battle's Game Options. The
   abstract battle runs inside one day's states 8 -> `0x15` -> `0x17`, so
   no save falls inside it either. The port does the same
   (`GameOptionsOrigin::TacticalBattle`,
   `tactical_options_reject_save_but_ask_load_and_restart`). Nothing to
   resume, so no save-format change.
5. **Calculation pairs.** For each pair in "Not shared" 6, read both the
   abstract and the tactical function in the decompile. Merge only those the
   original shares; record the others as the original's own split.
   Read 2026-12-01. The abstract side step (`FUN_005d14d0`, strength
   `FUN_005d0ce0`, retreat `FUN_005d19a0`, leave `FUN_005d0f50`) and the
   tactical commander (`FUN_005c8780`) and turn (`FUN_005a9ec0`,
   `FUN_005bea30`) call these functions in common:
   - shared and already one function in the port: target choice
     (`FUN_005c9200`, `abstract_battle::commander_targets`), side strength
     (`FUN_005d0ce0` -> `FUN_005b7a80`, `side_strength`, also the
     tactical withdrawal test), the superlaser target list
     (`commander_superlaser_target`), Death Star operational and
     attackable (`FUN_005ba420`, `FUN_005ba450`), hull ratio, recharge and
     maneuverability (`FUN_005b1770`, slots `+0x60`/`+0x64`/`+0xbc`);
   - shared but two copies in the port, merged: the superlaser charge
     (`FUN_005ba7f0`, `TacticalDeathStar::charge_laser`, with the x87 sum
     rounded once) and the working hyperdrive (`FUN_005b1b70` ->
     `FUN_005b1bc0`: hits against installed drives;
     `original_ship_hyperdrive_works`, which had read the displayed
     condition in the tactical mode).
   The original's own split, kept as two:
   - fighter and capital damage: the abstract `FUN_005b54d0` (non-virtual,
     subsystem hits through slot `+0xa0`, its rand `FUN_00596f30`) and the
     tactical damage slots `FUN_005b5100`, `FUN_005b5b60`, `FUN_005b5f50`
     (`Class_0066c560_vtd8`: maneuverability divides a fighter's damage,
     subsystem hits posted as events `0x1e`..`0x22`, its rand
     `FUN_005aaf90`);
   - fractional capital damage: both keep shield `+0x3c0` and hull
     `+0x3cc` as floats (`fstp` at `0x5b5518`); the port's capital ship
     keeps integers, so the abstract carry and the tactical rounding
     (`original_tactical_integer_damage`) stay `port:` until hull and
     shield become floats;
   - weapon fire: the abstract rate `FUN_005b7780` per step against the
     tactical shots `FUN_005b3a40` -> `FUN_005b6530`;
   - retreat: one strength, two tests (`FUN_005d19a0` and `FUN_005c8780`'s
     review), both with the ratio `+0x24`;
   - the superlaser shot: the abstract step destroys its target at once,
     the tactical commander posts the beam (`FUN_005ba720`);
   - trench run: `FUN_005aefc0` against the tactical run's states 6/7
     (`FUN_005d03f0`);
   - winner: each manager writes its own result words (`FUN_005ae9c0`
     `0x5aec52`; the tactical end wait), and one reader takes them
     (`FUN_0040c780`; the port's `commit_battle` since stage 1).
6. **Ground.** Check what of the assault the original runs inside the battle
   object (none is known); record the finding. Planetary defenses in the
   space battle are checked against `FUN_00595d60`'s arguments.
   Read 2026-12-01. The assault (`FUN_00563390`) calls nothing of the
   battle module (its callees: `FUN_004fd450`, `FUN_004fd4d0`,
   `FUN_00506000`, `FUN_0058c0d0`, `FUN_0058c110`, `FUN_0058c1e0`), so
   ground fighting shares no state with the space battle, in the original
   as in the port. The battle build (`FUN_0040b0e0`) gives the people,
   regiments and special forces aboard each ship an object of the module
   (`FUN_0040c200`, `FUN_0040c4b0`, `FUN_0040c5f0` -> `FUN_005961e0` ->
   `FUN_00596df0`, 0x4c bytes) in either mode; the port does not seat them
   (`port:` at `original_jump_factor_index`), and their fate follows their
   ship in the one loss writer (stage 1). No defence facility joins: the
   planet's only input is the Death Star shield (`FUN_0040bcd0` ->
   `FUN_0051c270`, `planet-squadrons-in-battle.md`), as in
   `BattleSession::new_for_fleets`.

## Result (2026-12-01)

The two modes build one battle from the same units, commit through one
reader and one aftermath, answer Simulate with the day's battle, finish a
Simulate Remainder as the abstract battle, and share every calculation
the original shares. The original saves no battle, so "resumable" has
nothing to restore. Open `port:` items: the capital ship's integer hull
and shield (stage 5), and the module objects of the passengers (stage 6).

The roadmap's other M2 checks (identical fingerprints for auto and
tactical) follow from stages 1 to 3 where the original's rules allow.
