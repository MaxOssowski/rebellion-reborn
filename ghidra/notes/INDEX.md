---
title: "Ghidra RE Notes — Index"
description: "Master index of 5,408 decompiled C files (5,207 by address, 201 named copies), Ghidra scripts, and recovered subsystem notes"
category: "ghidra"
created: 2026-03-13
updated: 2026-10-15
---

# Ghidra RE Notes — Index

**5,408 decompiled C files (5,207 `FUN_<address>.c` plus 201 named copies), Ghidra scripts, and indexed recovery notes**

Provenance: until 2026-09-26, 2,752 `FUN_<address>.c` files were empty placeholders from commit aa2b333. They were filled, and 188 functions cited elsewhere in the repo were added, with Ghidra 12.1.3 headless `CreateAndDecompileTargets.java` against the read-only project. 29 of those files explain instead of decompiling: 27 addresses lie inside another function and name it, 1 (`0x005587d0`) is a jump stub outside any function, and 1 records the only decompiler failure (`FUN_006197d2`, "Overlapping input varnodes"). No note is empty.

> **Local only (2026-12-05).** The `FUN_*.c` files are decompiler output of
> REBEXE.EXE, which the project does not own, so Git no longer tracks them
> (`.gitignore`). Code and notes still cite functions by address. To
> reproduce the corpus, run Ghidra on your own copy of the game
> (`ghidra/README.md`). The links below resolve only on a machine that has it.

## Scholar Documents

| File | Lines | Content |
|------|-------|---------|
| [annotated-functions.md](annotated-functions.md) | 1,662 | Struct layouts (+0x60 hull, +0x64 shield/weapon nibbles, +0x96 strength, +0xac alive), renamed variables, 50 event IDs (0x127-0x370), game rules |
| [modders-taxonomy.md](modders-taxonomy.md) | 805 | 10 game systems categorized for total conversion mods (Yuuzhan Vong, Thrawn, KOTOR). Function addresses, GNPRTB params, mod guidance per system |
| [rust-implementation-guide.md](rust-implementation-guide.md) | 1,267 | Maps decompiled C to Open Rebellion's `advance()` pattern. `CombatSystem::resolve_space()`, `GnprtbParams`, `MstbTable`, 15 new CapitalShipClass fields |
| [cpp-class-hierarchy.md](cpp-class-hierarchy.md) | 445 | CRebObject → CNotifyObject → CCombatUnit hierarchy. 19 vtable slots, 6 vtable pointer constants, complete field layout, setter-notify-event pattern |
| [entity-system.md](entity-system.md) | 668 | DatId family table from the DAT files (2026-11-22); characters (8 enhanced skills, Force/Jedi 6-tier system, betrayal), game objects (5 destruction variants), fleets (4 events), factions (Alliance/Empire/Neutral bits) |
| [mission-event-cookbook.md](mission-event-cookbook.md) | 724 | 9+ mission types (FUN_0050d5a0 13-case switch), 4 story event chains (Dagobah, Vader, Palace, Bounty), event ID registry (0x12c-0x370), Thrawn Campaign example |
| [economy-systems.md](economy-systems.md) | 478 | Resources (energy/material at +0x5c-0x68), 5 ControlKind states, uprising (UPRIS1TB/2TB), blockade manufacturing halt, repair (GNPRTB 0x305/0x386), 36 system notif handlers |

## Reference Documents

| File | Lines | Content |
|------|-------|---------|
| [combat-formulas.md](combat-formulas.md) | ~200 | **Master reference** — binary overview, 111 GNPRTB mappings, confirmed functions, scripted events, Ghidra scripts |
| [COMBAT-SUMMARY.md](COMBAT-SUMMARY.md) | ~115 | Misread chain (MissionMgr story checks shown as combat; banner 2026-11-22); combat call chain diagram, confirmed formulas, entity type codes, implementation readiness |

## Combat Subsystem Docs

| File | Subsystem | Key Functions |
|------|-----------|---------------|
| [space-combat.md](space-combat.md) | Misread: its "7-phase pipeline" is MissionMgr story steps, not combat (see battle-flow.md) | FUN_00549910, FUN_00544030, FUN_00544130, FUN_005443f0, FUN_005444e0, FUN_005445d0 |
| [abstract-battle.md](abstract-battle.md) | The abstract battle: two side commanders (0x66c428/0x66c3f8), their step FUN_005d14d0, strength FUN_005d0ce0/FUN_005b7a80, the 1200 stalemate destroys the weaker side; the port has no side commander | FUN_005ae9c0, FUN_005af5f0, FUN_005ae460, FUN_005d14d0, FUN_005d0ce0, FUN_005b7a80, FUN_005af7a0, FUN_005af910 |
| [ship-subsystem-damage.md](ship-subsystem-damage.md) | A capital ship's six 4-bit hit counters at +0x64 (shield, weapon, tractor, speed, primary and backup hyperdrive): into a battle, out through FUN_0040cfc0, the speed rule FUN_00500820 | FUN_00501510, FUN_005015a0, FUN_00501640, FUN_005016e0, FUN_00501780, FUN_00501820, FUN_005011f0, FUN_00501230, FUN_0040cfc0, FUN_005b0280, FUN_0040b8a0 |
| [assault-summary-window.md](assault-summary-window.md) | The Assault Summary (and bombardment summary) window: report class 0x65b870 and its unit lists, RCDATA titles 0x7090..0x709a, kind 7 opens it, kind 3 files it; same frame and rail as Battle Results | FUN_0044c410, FUN_0044c630, FUN_0044e3d0, FUN_0044e500, FUN_0044df90, FUN_00496770, FUN_00496f50, FUN_00497380, FUN_00497530 |
| [battle-summary-window.md](battle-summary-window.md) | The Battle Summary: forces page (rail 0x70/0x71, category bar, Operational/Destroyed columns), summary page, report texts 0x7001..0x7016, Display page (0x7010..0x7014, system and viewer-fleet buttons) | FUN_0046f360, FUN_004714e0, FUN_00471200, FUN_004724a0, FUN_0049b0f0 |
| [gid-markers.md](gid-markers.md) | The GID's per-system mark: value and size thresholds per display, personnel and fleet colours | FUN_0042b330, FUN_00426e70 |
| [gid-fleet-marks.md](gid-fleet-marks.md) | When Idle Fleets / Fleets Enroute draw 10160 (both sides): the player's copy of the system, enemy fleets frozen before bit 4 and sent to 0xf2, pushes | FUN_004feea0, FUN_004fb760, FUN_004f9d40, FUN_004fca30, FUN_004fcb50 |
| [advisor-briefing.md](advisor-briefing.md) | The opening briefing: the advisor panel loads ALBRIEF/EMBRIEF on a new game's first day; the advisor messages in GDATA C3POACT.SPT / IMP22ACT.SPT (format); the briefing is message 0x29 / 0x4a, map actions (Empire FUN_004c0fc0, Alliance FUN_004c30c0) and voice clips in turn; scheduled by each side's constructor, started by the idle clip's end; skip by click or Escape | FUN_0042adb0, FUN_0042d650, FUN_004c2c70, FUN_004c0ba0, FUN_0049c6f0, FUN_004c0a60, FUN_0042b1d0, FUN_004c27f0, FUN_004c0710, FUN_004c30c0, FUN_00425d00 |
| [battle-alert-window.md](battle-alert-window.md) | The Battle Alert's title 0x7020 and summary 0x7021..0x7025 by the system's side and last arrival; paint positions | FUN_0044f860, FUN_0049be60, FUN_0049c0d0 |
| [battle-flow.md](battle-flow.md) | A battle from start to result: FUN_0040a050's states, the tactical or abstract choice, both run the tactical module, FUN_0040c780 applies its result | FUN_0040a050, FUN_004362b0, FUN_0040b0e0, FUN_0040c780, FUN_005969d0, FUN_0050ceb0 |
| [tactical-impact-effect-path.md](tactical-impact-effect-path.md) | Tactical hit, damage, and destruction sprite dispatch | FUN_005a7500, FUN_005d39a0, FUN_005d3e90, FUN_005d41a0 |
| [tactical-sound-events-0x14-0x1c.md](tactical-sound-events-0x14-0x1c.md) | Tactical sound events 0x14..0x1e: superlaser beam, the selected unit's looping hum (DSBPLAY_LOOPING from FUN_005ba980(event, 0)), launch, opening arrival; 0x1a has no caller | FUN_005ba520, FUN_005b8df0, FUN_005b0100, FUN_005a9170, FUN_005a6d60, FUN_005baa60, FUN_00613b50, FUN_005a17e0 |
| [tactical-projectile-field-path.md](tactical-projectile-field-path.md) | Retained projectile geometry, interpolation, and tractor/gravity fields | FUN_005d3de0, FUN_005ee590, LAB_005eeb90, FUN_005d3ac0, FUN_005d3cc0 |
| [tactical-subsystem-field-command-path.md](tactical-subsystem-field-command-path.md) | Selected-capital subsystem bands and exact tractor/gravity source identity | FUN_005e45f0, FUN_005e7540, FUN_005e77c0, FUN_005b23e0 through FUN_005b25d0 |
| [tactical-subsystem-damage-path.md](tactical-subsystem-damage-path.md) | Live shield, hull, subsystem-hit, component-capacity, condition, and tractor-cancel rules | FUN_005b54d0, FUN_005b05c0, 0x005b1970, FUN_005b1770 through FUN_005b1bc0 |
| [tactical-subsystem-repair-mobility.md](tactical-subsystem-repair-mobility.md) | Subsystem repair cadence and selection plus engine and tractor mobility formulas | FUN_005b0330, FUN_005b1490, FUN_005b1ab0, FUN_005b17f0, FUN_005b16b0, FUN_005b1790 |
| [tactical-maneuver-movement.md](tactical-maneuver-movement.md) | Maneuver-state bonus, effective-power velocity, constructor direction state, and position integration | FUN_005ad750, FUN_005afb70, FUN_005b2f30, FUN_005cd640, FUN_005b0f70 |
| [tactical-attack-target-lifecycle.md](tactical-attack-target-lifecycle.md) | Typed attack-target invalidation, stable same-class replacement, and the separate weapon-loop boundary | FUN_005a7500, FUN_005a8c50 through FUN_005a8fc0, FUN_005d0b00, FUN_005b3a40, FUN_005b3f10 |
| [tactical-weapon-loop.md](tactical-weapon-loop.md) | Four capital battery arcs, family event order, range, energy queue, and recharge | FUN_005b05c0, FUN_005b3a40, FUN_005b3f10, FUN_005b6530, FUN_005b6320 |
| [tactical-fighter-combat.md](tactical-fighter-combat.md) | Fighter construction, float hull and shields, family and torpedo events, maneuver defense, and strategic return | FUN_005b9c60, FUN_005b49e0, FUN_005b7780, FUN_005b5100 through FUN_005b5f50 |
| [tactical-collision-formation.md](tactical-collision-formation.md) | Mesh collision envelope, strict overlap response, exact fighter-group assignment, and bounded formation facts | FUN_005ab0e0, FUN_005b2e60, FUN_005b2f30, FUN_005ae460, FUN_005c81d0 through FUN_005c83c0 |
| [tactical-death-star-path.md](tactical-death-star-path.md) | Separate Death Star object, laser path, source RNG, timed trench-run producer, ordered chatter, casualties, and exact 201/202 routing | FUN_005ba420, FUN_005ba5e0, FUN_005ba7f0, FUN_005cfec0, FUN_005d04e0, FUN_005d03f0, FUN_005ad7e0, FUN_0061a310 |
| [ground-combat.md](ground-combat.md) | Misread as ground combat: FUN_00560d50 is the 0x320 container change of a character or capital ship, FUN_005617b0 the Emperor's seat of power (re-traced 2026-11-22) | FUN_00560d50, FUN_004ee350, FUN_005617b0 |
| [bombardment.md](bombardment.md) | Orbital bombardment — Euclidean distance formula | FUN_00556430, FUN_0055d8c0, FUN_0055d860 |
| [blockade-troop-withdrawal.md](blockade-troop-withdrawal.md) | Regiments lost running a blockade: withdraw percent, per-regiment copy, departure roll, event 0x340 | FUN_0050b310, FUN_0055a020, FUN_00504990, FUN_00504a00, FUN_00508660 |
| [facility-ownership.md](facility-ownership.md) | Facility sides: seeded facilities take their system's side; a system's side change hands its completed facilities to the new side or removes those whose class cannot serve it; contested systems keep their holder; the HQ is not a yard; mine 0x2c, refinery 0x2d | FUN_00566de0, FUN_0056a6f0, FUN_00559850, FUN_00559a60, FUN_00510d70, FUN_004f6f40, FUN_00510820, FUN_004fae40, FUN_004f8680, FUN_004f27d0, FUN_0050e820, FUN_005267c0 |
| [blockade-bit.md](blockade-bit.md) | The system blockade bit (+0x88 0x20): its rule beside the battle bit, when it reruns, and why the Move confirmation only meets a stale bit | FUN_0050b8e0, FUN_0050a5f0, FUN_00509710, FUN_005131d0, FUN_00515ef0 |
| [uprising-incident.md](uprising-incident.md) | Table ids to DAT files; system incident bits; uprising lifecycle, incident score and outcome codes; Subdue support gain; disaster erosion; mission, decoy, foil, escape table consumers | FUN_0058b420, FUN_0050b800, FUN_0050c910, FUN_00559ce0, FUN_0050d030, FUN_0050d150, FUN_0055cb10, FUN_00511930, FUN_00559e10 |
| [character-command.md](character-command.md) | Character command `+0x96` (CommandKind: Commander, Admiral, General): orders `0x260..0x263`, their checks, one holder per fleet or system, loss on injury and capture, readers, module `0xc`'s command orders | FUN_004ee350, FUN_004ed750, FUN_00561bb0, FUN_004ef400, FUN_004eeed0, FUN_0053ebb0, FUN_00560d50 |
| [character-retire.md](character-retire.md) | The Retire order `0x242` on a character: event `0x230`, the checks (base, mission, command, capture), destruction with reason `0x14` ("Retired"), the confirmation text and picture | FUN_004f45b0, FUN_00540c40, FUN_004ed460, FUN_00533ba0, FUN_004f9860, FUN_00534c00, FUN_0049a350 |
| [captive-escape.md](captive-escape.md) | Captive escape: timer `0x38a` cadence (GNPRTB 2584/2585), event `0x317`, ESCAPETB input from captor guards and troops, captive side flip, autorouted destination (nearest friendly system) | FUN_004f1a80, FUN_004ef150, FUN_0057d670, FUN_00561990, FUN_0055e7e0, FUN_004eec60, FUN_004ef750 |
| [decoy-roll.md](decoy-roll.md) | Mission member lists (team, decoy, captured); the six resolution phases; decoy roll per defender (TDECOYTB/FDECOYTB, GNPRTB 3588) and FOILTB detection (GNPRTB 3584/3589); officer rank per detector; mission phases 0..0xb, the 0x4112 mode word, phase-10 per-member MSTB success roll, mission classes and record flags, decoy assignment | FUN_005898f0, FUN_00589a40, FUN_0058a020, FUN_0058a130, FUN_0058a1c0, FUN_00589620, FUN_0055e410, FUN_005888f0, FUN_005236e0, FUN_00521980, FUN_005227d0, FUN_00592f50, FUN_0054bb90 |
| [mission-lifecycle.md](mission-lifecycle.md) | Phase stepping and the ready bit, transit wait (phase 4) and timer 0x38b (phase 8, MISSNSD min + rand(spread)), repeat 10→8, the MISSNSD +0x28 record shift, per-class slots +0x274..+0x284 with first-read outcomes | FUN_005227d0, FUN_00524b70, FUN_00522980, FUN_00522280, FUN_00522a10, FUN_005236e0, FUN_00592f50, FUN_00592c80 |
| [ai-production-modules.md](ai-production-modules.md) | The AI production modules' state machines: modules 1, 2, 3, 5 and 6 read in full (sites, cycle states, Scrap/Destination/Build, the yard token, controller tallies) and the scheduler's completion rule | FUN_004dabe0, FUN_004db2f0, FUN_004e2120, FUN_004e21d0, FUN_004e25c0, FUN_004e2400, FUN_004e2760, FUN_004e2940, FUN_004e2c70, FUN_004e31b0, FUN_004e3530, FUN_004e3810, FUN_004e3f80, FUN_004d6d30, FUN_004d6da0, FUN_004d6e70, FUN_004d7060, FUN_004d76f0, FUN_004d7cf0, FUN_004d8460, FUN_004d8520, FUN_004cfed0, FUN_004cff20, FUN_004d0010, FUN_004d01a0, FUN_004d0480, FUN_004d0590, FUN_004d0610, FUN_0041bc10, FUN_004dd7a0, FUN_004dd840, FUN_004dd8d0, FUN_004dda00, FUN_004df440, FUN_004df9a0, FUN_004de6f0, FUN_004daca0, FUN_004daf10, FUN_004db510, FUN_004db820, FUN_004dbd60, FUN_004dbe70, FUN_004dc650, FUN_004dcc40, FUN_004dd050, FUN_004dd120, FUN_004199b0, FUN_00485b40 |
| [scrap-order.md](scrap-order.md) | The Scrap order `0x200`: its command, each class's check and destroy slots, reason `0x14`, and the half refined-cost refund | FUN_0053dd20, FUN_005796c0, FUN_00534c00, FUN_004f71d0, FUN_00530270 |
| [ai-galaxy-records.md](ai-galaxy-records.md) | The AI's world model: system, sector and class records, their refresh, flags and value arrays, and the sector/system queries the production modules use | FUN_004321e0, FUN_00433e40, FUN_00432350, FUN_0042dd00, FUN_00419a00, FUN_00431830, FUN_0041bd20 |
| [ai-mission-planning.md](ai-mission-planning.md) | Who fills mission team and decoy lists: mission orders 0x240..0x242 into command 0x250, the player dialog's team/decoy buttons, AI planners per kind, the candidate filter, decoy cap (+0xbc + 2) / 2 | FUN_0046c3c0, FUN_004f4a00, FUN_004f4b60, FUN_0042f830, FUN_004bced0, FUN_0047b360, FUN_0047d720, FUN_00403460 |
| [object-state-flags.md](object-state-flags.md) | `+0x50` state bits (usable, created, completed, destroyed, en route, existing) and the direct-child iterator modes | FUN_004f7410, FUN_004f6b90, FUN_005131d0, FUN_00513120, FUN_004fe540 |
| [planet-squadrons.md](planet-squadrons.md) | Fighter squadrons on a planet: a built squadron joins its system, the readers (presence, blockade, withdraw, drift, AI record, Defenses window, mission defenders), a squadron's order list and a fleet's room | FUN_0052a140, FUN_005039d0, FUN_00503a50, FUN_00509710, FUN_0050b8e0, FUN_0050b230, FUN_00433e40, FUN_00502fe0, FUN_00557ce0, FUN_00500b40, FUN_00587640 |
| [planet-squadrons-in-battle.md](planet-squadrons-in-battle.md) | Which units a battle takes (every fleet, then both sides' planet squadrons, deployed), how their losses return to the planet, and the garrison seeds that put squadrons on Coruscant, Yavin and the HQ | FUN_0040b0e0, FUN_0040be90, FUN_0040c780, FUN_0040d260, FUN_0040d320, FUN_0051aa50, FUN_0051ae20, FUN_0051be90, FUN_0051bf30 |
| [regiment-unload.md](regiment-unload.md) | Unloading a regiment by hand: drop targets, the group and command refusals (0x28 only toward another side, populated-planet rule), regiment speed GNPRTB 1, immediate same-system container change | FUN_00556390, FUN_00555920, FUN_0053d430, FUN_004f63f0, FUN_004f8630, FUN_004f6fd0 |
| [fleet-join-split.md](fleet-join-split.md) | Joining and splitting fleets: a move onto a fleet hands over its capital ships, an emptied fleet disbands, Create Fleet (0x270) fills a system's hidden spare fleet, a fleet holds only capital ships | FUN_004feca0, FUN_004ffc90, FUN_004fe630, FUN_0050be00, FUN_00512d00, FUN_00580b00, FUN_00509b40 |
| [ship-deployment-fleet.md](ship-deployment-fleet.md) | A ship order creates its products in the target system's bit-1 spare fleet at Confirm; the band shows the manager's DeploymentKey (+0x78), "Fleet" then "Fleet N"; the filled spare stays the spare | FUN_005385f0, FUN_00552300, FUN_0052a140, FUN_0052ac40, FUN_004591b0, FUN_0050bc60, FUN_004ff570 |
| [fleet-finder.md](fleet-finder.md) | The Fleet Finder (window type 0x15, 470x330): cockpit command 0x12e or F3, side tabs, name box with prefix match, a name-sorted list of the side's known fleets or ships, Display and double click open the Sector and Fleet windows | FUN_0042a0c0, FUN_00461750, FUN_00461960, FUN_00462be0, FUN_00462770, FUN_00462a50, FUN_00429440 |
| [sector-window-placement.md](sector-window-placement.md) | Sector windows: two at most, one per column; the first takes its sector's galaxy half (width 1023), a second the free column, a third replaces the window on its half | FUN_00429ce0 |
| [troop-finder.md](troop-finder.md) | The Troop Finder (window type 0x16, 470x330): command 0x130 or F4, Alliance and Imperial tabs, a name-sorted list of systems and fleets holding the tab's regiments with five count columns, opening the Defenses or Fleet window | FUN_0042a4d0, FUN_0046ce40, FUN_0046ea10, FUN_0046d8d0, FUN_0046df90, FUN_00429440 |
| [personnel-finder.md](personnel-finder.md) | The Personnel Finder (window type 0x17): command 0x12f or F5, side tabs, Characters and SpecForces views, the "Name - Location ( State ) " row text, open targets by object family | FUN_0042a180, FUN_00463500, FUN_00465bb0, FUN_00465540, FUN_00429440 |
| [production-destination.md](production-destination.md) | Per-area production managers (families 0xa0..0xaf), the Destination order 0x214 and where finished builds go | FUN_0052c170, FUN_00512700, FUN_0052b960, FUN_0052bee0, FUN_0055d8c0 |
| [manufacturing-build-selection.md](manufacturing-build-selection.md) | Manufacturing window type 9 and its 210x261 Build Selection child: pages, tabs, producer bands and their text, side art, band menus (Build/Stop/Destination/Rename/Reserved), facility item states, build-list filtering, exact controls, costs, timing fields, quantity bounds, and command routes | FUN_00452fc0, FUN_00455060, FUN_004568a0, FUN_00458480, FUN_00458080, FUN_00457c90, FUN_00456230, FUN_0052ae30, FUN_00437880, FUN_00437f80, FUN_00438620, FUN_00438800, FUN_00439160, FUN_00537ff0 |
| [manage-automation.md](manage-automation.md) | Manage Garrisons and Manage Production: module states (2 suspended), the toggle counter and bits, the per-cycle order cap, menu checkmarks | FUN_00439d60, FUN_00439e30, FUN_004cc990, FUN_00439950, FUN_00487900 |
| [message-index-rows.md](message-index-rows.md) | Message Index rows, selection, Delete (0x91), Display (0x65), the window's Close (0x28), and the Advice category's speed hold | FUN_004665f0, FUN_00468ab0, FUN_00468f20, FUN_00468fb0, FUN_004697b0, FUN_00469de0, FUN_00487ff0 |
| [message-expiry.md](message-expiry.md) | Messages clear themselves: FUN_0048a2a0 and slot +0x30, 300 scheduler sub-ticks after posting; advice, Future Jedi, assault reports and chat kept; Facility Idle while idle; held off while the index is open | FUN_0048a2a0, FUN_004c4fe0, FUN_004c4ce0, FUN_0048a610, FUN_0048c2b0, FUN_0048a060 |
| [message-pictures.md](message-pictures.md) | The background and foreground every message builder sets, the STRATEGY and Encyclopedia sources, and what the port attaches | FUN_0046a280, FUN_0045f970, FUN_004c5000, FUN_004927c0, FUN_00491500, FUN_004981c0, FUN_00497940, FUN_00496770, FUN_00497380, FUN_00499460, FUN_004960f0, FUN_0048fdf0, FUN_0048bbf0 |
| [mission-report-question.md](mission-report-question.md) | The Mission Report's "continue?" question: which families ask, the Message Index's checkmark and X, the held Abort | FUN_004927c0, FUN_00469de0, FUN_00467f10, FUN_004665f0, Class_0065b710_vt38, Class_0065b710_vt3c |
| [headquarters-overlay.md](headquarters-overlay.md) | The sector window's headquarters overlay: its hit test before the icons, its menu (Move, Confirmed Move, Encyclopedia, Status), its Defense Facility Status | FUN_0045bbb0, FUN_0045cc10, FUN_005fca00, Class_0066e148_vt4, FUN_00526c00, FUN_00444e20, FUN_0045cdc0 |
| [headquarters-move.md](headquarters-move.md) | Moving the Alliance headquarters: the object check and blockade refusal, own-side destinations only, the immediate container change, Enroute and the ETA in its Status | FUN_005269b0, FUN_004f9860, FUN_005555e0, FUN_0053d430, FUN_004f63f0, FUN_00556390, FUN_0044a470, FUN_004fd2b0 |
| [unfinished-facility.md](unfinished-facility.md) | A facility under construction or en route: its page menu, its Manufacturing Status (Under Construction / Enroute + ETA) and the marks 11571/11573/11506 under its picture, against A0 | FUN_00446c50, FUN_0044a470, FUN_004fd2b0, FUN_0042c3b0, FUN_00443130 |
| [betrayal-and-loyalty.md](betrayal-and-loyalty.md) | Betrayal is the mission phase only; the base loyalty `+0x66` and its four galaxy-event shifts (`FUN_00561910`) | FUN_00589f10, FUN_005341a0, FUN_00561910, FUN_004ef1e0, FUN_00560d00, FUN_00561280, FUN_005616a0, FUN_00561780 |
| [jedi-rs-replacement.md](jedi-rs-replacement.md) | Inventory of the invented `jedi.rs` (tiers, XP, flat detection, story events, panels, save fields) against the ported Force rules, and the plan to replace it | — |
| [seat-of-power-leadership.md](seat-of-power-leadership.md) | The seat of power's leadership bonus `+0x92` and the effective leadership `+0x88` | FUN_005618d0, FUN_004ee250, FUN_004eede0, FUN_004edc80, FUN_00562400 |
| [story-message-classes.md](story-message-classes.md) | Every story and special-event message class: notification, builder, texts, picture and sender | FUN_0048fa00, FUN_0048b6e0, FUN_0048ce80, FUN_0048d0f0, FUN_0048c9c0, FUN_0048d7f0, FUN_0048d9a0, FUN_0048b050, FUN_0048d470, FUN_0048e940 |
| [agent-advice.md](agent-advice.md) | Agent Advice: bit 0x8000 of DAT_006b28b0 (set is off), its difficulty default, the menu toggle, the Advice category's speed hold | FUN_00439320, FUN_00439e80, FUN_00487ff0, FUN_00439d60 |
| [agent-advice-list.md](agent-advice-list.md) | The agent's advice: the TEXTSTRA list (0x6000/0x6800, kinds and keys), the windows whose first opening posts advice, the 300-sub-tick period, the advice message; the advisor's clock is sub-ticks, not days | FUN_0048b460, FUN_00439f20, FUN_0043a0b0, FUN_00439bc0, FUN_00439fb0, FUN_0048b2e0, FUN_0051dea0 |
| [rename-order.md](rename-order.md) | Rename (0x203): the in-place name field, Enter commits a non-empty name, no length cap, the object's own name else its class name | FUN_004ac950, FUN_004f6270 |
| [agent-menu.md](agent-menu.md) | The Agent menu (STRATEGY list 0xdead, items 0x110..0x11e): right click on the advisor panel, labels, the nine items FUN_00487900 adds (A0), enabled and checked items, Alt+G/U/A/H accelerators | FUN_004420b0, FUN_00487900, FUN_00422ce0 |
| [status-window.md](status-window.md) | The Status window (type 0x1a, 379x272): object-menu Status 0x103 posts 0x468, the per-family fillers, the Character Status rows, the "Attached: " version check, the Encyclopedia and Close buttons, the Objectives (victory conditions, A0) and the placement FUN_00606980 | FUN_00442d70, FUN_00443130, FUN_0044b2d0, FUN_0044bb70, FUN_00606980, FUN_004486f0, FUN_0042a440, FUN_00486fb0, FUN_00449e00, FUN_0044a2e0, FUN_00406850 |
| [galaxy-view-input.md](galaxy-view-input.md) | The galaxy view's mouse messages: no wheel, no right press, no pan, so the star map is fixed | FUN_00422ce0 |
| [build-delivery.md](build-delivery.md) | Build queue products, completion, per-object transit time `max(1, isqrt(d^2) / GNPRTB 5120 * speed / 100)`, arrival event 0x387; corrects the bombardment misread | FUN_0052b960, FUN_0052bee0, FUN_00514a60, FUN_00556430, FUN_0055d8c0, FUN_0057be20, FUN_004fb520 |
| [timer-scheduler.md](timer-scheduler.md) | Frame loop and setup sequence, the day scheduler, timers 0x380 to 0x394 with their handlers; refutes the 0x1f0 master-tick claim | FUN_0040a050, FUN_005136d0, FUN_0041dff0, FUN_0051df30, FUN_00586130, FUN_005862a0 |
| [side-resource-monitors.md](side-resource-monitors.md) | The Raw Materials, Refined Materials and Maintenance monitors: side-object fields, setters, mine/refinery production hooks, a day-0 maintenance survey, and three unrecovered values | FUN_00422620, FUN_00429200, FUN_0052fff0, FUN_005323c0, FUN_00516360, FUN_0052fb30 |
| [manufacturing-manager.md](manufacturing-manager.md) | The production manager end to end: queue membership, build points from yard cycles, the current product, completion and overflow, the five commands, and the port's differences | FUN_0052a710, FUN_00529dd0, FUN_0052a430, FUN_0052b960, FUN_00529d70, FUN_0052a140 |
| [community-address-remap.md](community-address-remap.md) | The community disassembly is a different REBEXE build; region shifts and 43 remapped functions | FUN_00508250, FUN_0050b310, FUN_00559fe0, FUN_0055e410 |

## Decompiled Functions (5,408 files)

### By Game System

| System | Address Range | Key Functions | Decompiled |
|--------|--------------|---------------|------------|
| Game init / CRT | 0x401000-0x403e90 | entry, CRT boilerplate | ~100 |
| Galaxy map rendering (GDI) | 0x422000-0x43a000 | FUN_00422ce0 (11K), FUN_00433e40 (6K) | ~50 |
| UI dialogs / windows | 0x43a000-0x470000 | FUN_0044c630 (6K), FUN_004665f0 (6K); [Encyclopedia mapping](encyclopedia-window.md), [Message Index mapping](message-index-window.md), [Mission dialog](mission-dialog.md), [Object pop-up menu and targeting](object-popup-menu.md) | ~200 |
| Game logic / turn processing | 0x490000-0x4a0000 | FUN_004927c0 (9K) | ~50 |
| Character system | 0x4ee000-0x4f4000 | Enhanced skills, Force, loyalty | ~80 |
| Game object base | 0x4f4000-0x500000 | Faction handler, fleet events, mission destroy | ~60 |
| Capital ship combat | 0x500000-0x510000 | Hull/shield/weapon validators, damage setters | ~120 |
| System control | 0x510000-0x530000 | Battle/blockade/uprising/loyalty control, economy | ~150 |
| Side / victory | 0x530000-0x540000 | Victory conditions, recruitment, base skills | ~80 |
| Space combat pipeline | 0x540000-0x560000 | 7-phase auto-resolve, per-side resolvers | ~60 |
| Bombardment / ground | 0x550000-0x570000 | Bombardment formula, ground combat, repair | ~80 |
| Mission manager | 0x570000-0x580000 | Espionage, scripted events, Jedi training | ~40 |
| Tactical combat | 0x5a0000-0x5b0000 | FUN_005a7500 (4.8K), ship constructor | ~30 |
| DAT / GNPRTB loaders | 0x569000-0x590000 | Type registry, parsers, GNPRTB binding | ~30 |
| Ship database | 0x597000-0x598000 | FUN_00597610 (9K), all ship names | 1 |
| Networking / multiplayer | 0x5f0000-0x610000 | DirectPlay, CommMgr, latency config | ~30 |
| UI controls | 0x600000-0x610000 | Slider, drag list, strobe button | ~20 |
| CRT / runtime | 0x610000-0x660000 | Exception handling, memory, string ops | ~200+ |

### GNPRTB Parameter Functions

| Function | Lines | Purpose |
|----------|-------|---------|
| FUN_0053e450 | 240 | General parameter binding (34 bindings: 28 base + 6 per-side, IDs 0x0a00-0x0a21) |
| FUN_0055cb60 | 84 | Combat parameter binding (77 params: 25 base + 52 per-side, IDs 0x1400-0x1445) |
| FUN_00585640 | 27 | GNPRTB entry constructor (68-byte runtime struct, 8 i32 values) |
| FUN_00569280 | 12 | DAT type registry (5 parser types by info string) |
| FUN_0053e390 | — | Parameter → global address binder |
| FUN_0053e3e0 | — | Per-side parameter → global address binder |

### Validation Functions ("Invalid X value!")

| Function | Field | Offset | Range |
|----------|-------|--------|-------|
| FUN_00501490 | HullValueDamage | +0x60 | 0 to vtable+0x248 max |
| FUN_00501510 | ShieldRechargeRate | +0x64 bits 0-3 | 0-15 (4-bit nibble) |
| FUN_005015a0 | WeaponRechargeRate | +0x64 bits 4-7 | 0-15 (4-bit nibble) |
| FUN_005032c0 | SquadSizeDamage | +0x60 (polymorphic) | 0 to vtable+0x244 max |
| FUN_004ee030 | EnhancedLoyalty | +0x8a | 0 to 0x7fff |
| FUN_004ee470 | MissionHyperdriveModifier | +0x9a | 0 to unbounded |
| FUN_005341a0 | BaseLoyalty | +0x66 | 0-100 |
| FUN_00509cc0 | SystemEnergy | — | — |
| FUN_00509d40 | SystemEnergyAllocated | — | — |
| FUN_00509dc0 | SystemRawMaterial | — | — |
| FUN_00509e40 | SystemRawMaterialAllocated | — | — |

## Ghidra Scripts

| Script | Purpose | Output |
|--------|---------|--------|
| FindAllFunctions.py | Scan .text for x86 prologues, create functions | Console: before/after count |
| DumpStrings.py | Search all strings by keyword → file | ~/Desktop/rebellion-strings.txt |
| DumpCombatXrefs.py | Trace combat string → function xrefs | ~/Desktop/rebellion-combat-xrefs.txt |
| DumpCallers.py | Find direct callers (confirmed virtual dispatch) | ~/Desktop/rebellion-callers.txt |
| DumpCombatRegion.py | List all functions in 0x4f0000-0x540000 | ~/Desktop/rebellion-combat-region.txt |
| FindCombatMath.py | Search for combat math patterns | ~/Desktop/rebellion-combat-math.txt |
| DumpAllGameFunctions.py | Exhaustive 4,938-function catalog with strings | ~/Desktop/rebellion-all-functions.txt |
| DumpGNPRTBXrefs.py | Trace GNPRTB globals to consuming functions | ~/Desktop/rebellion-gnprtb-xrefs.txt |
