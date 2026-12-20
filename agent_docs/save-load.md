---
title: "Save/Load System"
description: "Native and browser save v152, canonical fingerprints, campaign setup, continuation state, troop cargo, regiment withdraw percents, deliveries, each side's object views, the squadrons' losses, the system copies' bits and uprising bits, and the v116 to v139 migrations"
category: "agent-docs"
created: 2026-03-15
updated: 2026-12-14
tags: [save-load, bincode, migration, serialization, wasm, determinism]
---

# Save/Load System

`crates/rebellion-data/src/save.rs` owns native files and browser storage.
`crates/rebellion-app/src/main.rs` converts between a live campaign and the
serializable snapshot. The current format is v152 (v141: a special force's
`on_hidden_mission`; v142: `MissionKind::Autorouting`; v143: module `0xe`
and the AI's ship names; v144: the free slots' reuse order; v145: the
special forces' ids and each side's copies of them; v146: the message
log; v147: the squadrons' ids; v148: each side's squadron copies; v149: the ships squadrons on their way are bound for; v150: what a day queued for its end; v151: the products a side change destroyed; v152: the ships the missions' teams rode). v116
to v149 still load (below); no other version does.

v139 keeps v138's layout. A v138 or older save was made before every
system rolled its energy and raw materials (`RimSystem_vtbc`
`FUN_0056a550`, `CoreSystem_vtbc` `FUN_00566d40`): its unpopulated
systems hold 0/0. `decode_body` rolls each system left without energy
from a stream seeded by its id (`seeds::roll_missing_resources`), and a
side's explored copy still showing 0/0 takes the new values.

## Native format (v152)

```text
[magic: 8 bytes "OPENREB\0"]
[version: u32 LE]             — SAVE_VERSION = 37
[save_name: u32 len + UTF-8]
[timestamp_secs: u64 LE]
[mod_count: u32 LE]
  for each mod:
    [name_len: u32 + name: UTF-8]
    [version_len: u32 + version: UTF-8]
[mod_hash: u64 LE]            — FNV-1a over sorted name/version pairs
[fingerprint_version: u16 LE]
[state_fingerprint: u64 LE]
[bincode body: SaveState]
```

The fingerprint is versioned separately from the save format. It is a
domain-separated FNV-1a digest of canonical JSON and is intended for replay
comparison and corruption detection, not authentication.

## SaveState

Every mutable campaign subsystem required by the app is serialized:

| Field | Type |
|-------|------|
| `world` | `GameWorld`; each system keeps the squadrons on its planet (v46); each capital ship its id and the world the last id given (v51); each character its `ForcePotential`, `ForceAware` and Force base `+0x8e` (v69) its Force discoverer `+0xa4` (v70) and `ForceTraining` `+0x90` (v71), and its abode; the world's abodes from ABODESD (v72); Luke's `DagobahCompleted` (v73); each character's `Encounter` key `+0x9c` and encounter day (v74), and its barred escape (`CanEscape` cleared by the Final Battle, v76); each abode's special forces and Han's CapturedByBountyHunters (`+0xb0` bit 2) (v77); each character's `CommandKind` `+0x96` (v85) and its name for each command (v86); v87 drops `jedi.rs`'s `force_tier`, `force_experience` and `is_discovered_jedi`; v88 drops the invented `betrayal` state; v89 adds each regiment class's `uprising_defense` (class `+0x58`, its loss value); v91 adds each MISSNSD record's leave rule (`+0x68`, column 10); v93 adds each character's Adrift (`+0x78` bit 6); v102 adds each system's last arrived side (`System::last_arrival`, `+0x78` bits 6..7, F-033); v103 replaces each capital ship's `shield_weapon_packed` byte with its six subsystem hit counters (`ShipInstance::subsystem_hits`, `+0x64`, F-032); v104 adds each character's Retired mark (`Character::is_retired`, destruction reason `0x14` from a Retire order, `FUN_00534c00`); v105 adds each fleet's special forces aboard (`Fleet::special_forces`, `FUN_00536da0(ship, 3)`); v106 adds the ship each squadron rides on (`FighterEntry::carrier`, a `ShipInstance::id`: a squadron's container is a capital ship or a system, `FUN_00500b40`, `FUN_004fe160`); v107 adds the ship each character rides on (`Character::ship`, a `ShipInstance::id`, seated on the fleet's first living ship; its loss sets the character Adrift, `FUN_004ef2e0`); v111 adds each fleet's creation serial (`FleetNames::serials`, the order a container's children keep by object key, `FUN_005f5100`); v113 adds the per-side, per-class ship counters (`FleetNames::ship_numbers`) that name capital ships "{class} {N}" (`FUN_00517760`); v114 adds each system's fleet for the side's built ships (`FleetNames::ship_spares`, the bit-1 spare `FUN_005097d0`, `ship-deployment-fleet.md`); v115 adds each MISSNSD record's explored-container rule (`+0x70`, column 12, `FUN_00592600`) |
| `clock` | `GameClock`; v109 adds the scheduler's sub-tick count (`FUN_004fcee0`, `+0xc`), which the agent's advice reads |
| `manufacturing` | `ManufacturingState`: one queue and one Destination per system and production area (v30); a queue keeps its build points and each unit its cost in points (v34); v110 adds each production area's Reserved mark (`0x216`, `ManuMgr_SetReserved` `FUN_00529710`); v116 adds each unit's name, given when it is ordered ("{class} {N}" for a capital ship, `FUN_0052a140`, `FUN_00517760`) |
| `missions` | `MissionState`: missions, travelling members, and each captive's escape timer and escaped characters on the road (v35); each mission's Jedi Training teacher `+0xa8` (v71); its abode target, first training day and phase-10 success, and each member transit's abode (v73); each mission's origin abode and each escapee transit's abode, for Han's trip to Jabba's Palace (v77); each mission's members with a remove request (role `+0x78` bit 2), set when a member is captured (v90); the Return order (`MissionKind::Return`, v91); a Move's target fleet, boarded on landing (v92) |
| `events` | `EventState`; v75 drops the port's `SetHeritageKnown` action |
| `ai` | `AIState`: busy characters (the battle cooldowns of the port's fleet heuristics went in v58), the strategy's research planners with their held designer, site, target, mission, unread report and failures (v37), the day's order count and the round robin's module (v38; the evaluation tick is gone), the priority scan's cursor, each module's priority and undecided orders, and the mission module's next entry (v39), the yard marks the modules keep on system records (v40), the kept record `+0x30` bits, the controller's yard token and module 1's fields and sites (v41), module 2's fields and sites (v42), and module 3's fields and sites and the controller's shield goal `+0x374` (v43), module 5's fields and sites (v44), module 6's fields and sites (v45), module 7's fields and sites and the controller's squadron goals `+0x388..+0x390` (v47), module `0xb`'s fields and sites (v48), and the strategy's posture, kind, growth flags and sector plans, the controller's garrison goals `+0x37c..+0x384`, and the day each system was last seen (record `+0x44`) (v49), module 8's fields and sector planners (v50), the AI's ship record holds by ship id (v51), its fleet record holds and each sector planner's ships, fleets, counts, requests and plan wants (v52), each plan object's fleet and search cursor (v53), each fleet record hold's plan target `+0x2c` (v54), each plan object's walk cursor `+0x30` (v55), kind 2's visited systems `+0x5c` and the swept sectors (sector record `+0x2c` `0x20000000`) (v56), and kind 4's target system `+0x5c` (v57); v58 drops module 8's `decided` flag with the stand-in fleet heuristics it served; v80 adds the mission planners (`mission_planners`: kind, team, decoys, target, gathering place); v81 makes their target optional, adds the standing flag and the claimed system, and keeps the system records' `+0x2c` claims (`record_claims`); v82 adds each planner's claimed sector and keeps the sector records' `+0x28` claims (`sector_claims`); v83 adds each planner's mission, unread report, failure count and pending check or abort; v84 adds each mission planner's owning sector planner and subtype, each sector planner's cancellation, held counts and held bits, and the mission module's take cursor |
| `movement` | `MovementState` |
| `fog_alliance`, `fog_empire` | `FogState` |
| `player_is_alliance` | `bool` |
| `blockade` | `BlockadeState`; v62 adds the support timer `0x386` of each blockaded system; v89 adds each blockade's blockader and its assault and bombardment losses (`System_vt220`, `ghidra/notes/betrayal-and-loyalty.md`) |
| `uprising` | `UprisingState`; v62 adds each revolt's support timer `0x384`, v63 its side, v67 the resource incident timer `0x390` |
| (`death_star`) | removed in v96: the strategic Death Star state held only an unsourced battle shield flag; v94 had dropped its construction timer and v95 its unreachable fleet pointer. A Death Star shield (DEFFACSD 4) acts only in the tactical battle |
| `research` | `ResearchState`: each side's level, points and Done flag per tree; the invented projects are gone (v36); v65 adds each side's yard research timer `0x381` |
| `victory` | `VictoryState`; v79 adds the victory conditions word (galaxy `+0x74`, `victory::conditions_word`); v97 drops `death_star_active` and `death_star_location`, which nothing read |
| `economy` | `EconomyState`; v61 adds each system's smuggling percent (`+0x6c`), v63 the hook inputs last seen, v64 drops the invented maintenance cooldowns, v67 the incident flags and the resource-discovery arming, v99 drops the invented KDY `production_modifier` (F-023), v101 the invented support bands (`last_support_tier`, F-031) |
| `autoscrap` | `AutoscrapState`: each side's autoscrap timer `0x382` (v64) |
| `informant` | `InformantState`: each held system's informant timer `0x38e` (v66) |
| `healing` | `HealingState`: each healing character's timer `0x388`; v68 also adds `Character::injury` |
| `force_discovery` | `ForceDiscoveryState`: each discovering trainer's timer `0x389` (v70) |
| `dagobah` | `DagobahState`: timer `0x392` and `LukeDagobahRequired` (v73) |
| `final_battle` | `FinalBattleState`: the mission manager's FinalBattleReady and FinalBattle bits (v76) |
| `jabba` | `JabbaState`: the mission manager's BountyHuntersActive bit and timer `0x393` (v77) |
| `seat_of_power` | `SeatOfPowerState`: the character manager's SeatOfPower bit (`+0x58` bit 1) and whether its first check ran (v78) |
| `sim_rng` | `Xoshiro256PlusPlus` |
| `ai2` | `Option<AIState>` |
| `repair` | `RepairState`; v98 adds each repairing ship's timer `0x380` (due day, FastRepair period), by ship id |
| `production` | `ProductionState`: each side's raw and refined stockpiles, the refineries waiting for raw material, and every mine's and refinery's cycle and upkeep allocation (v33); the yards waiting for refined material and every yard's cycle (v34) |
| `combat_cooldowns` | `HashMap<SystemKey, u64>` |
| ~~`game_config`~~ | Removed in v135: the tuning configuration (`GameConfig`) no rule read once the production heuristic went. A v116 to v134 body loses it on load (`save::RetiredTuning`, 76 bytes after `combat_cooldowns`), and its fingerprint is checked with it (v59 had dropped `AiConfig`'s `alliance_deploy_budget`, `empire_deploy_budget` and `ds_retreat_strength_ratio`; v60 its `max_attack_fronts`, `battle_cooldown_ticks`, `proximity_divisor` and the four `weight_*` attack scoring weights) |
| `campaign_config` | `CampaignConfig` |
| `troop_transport` | `TroopTransportState`; it keeps the squadrons travelling on their own (v47); v59 drops the fleets' hold; v112 adds the headquarters' trip (`headquarters_move::HeadquartersTransit`) |
| `deliveries` | `DeliveryState`; v100 adds each delivery's side, for its autoroute when its destination is destroyed; v116 adds the name its order gave it |
| `player_agent` | `PlayerAgent`; v108 adds Translate Counterpart (`DAT_006b28b0` bit `0x1000`), the advisor's update flag (`DAT_006b28bc`) and its schedule's last days (the advisor class `+0x168`), as `FUN_004397a0` saves them; the next free days (`+0x16c`) load as 0 (`FUN_00439550`); v109 adds the agent's advice: `+0x148` (the last advice's sub-tick), `+0x150` (the windows seen and the list built) and `+0x154` (the advice not yet posted) (`ghidra/notes/agent-advice-list.md`) |
| `object_views` | `ObjectViews` (v117, the last field): each side's views of the other side's regiments, keyed by the regiment's object id (`DatId`, its class family and a running number; `regiment_ids` maps the live regiments), live or frozen by `FUN_004f9a60` (`ghidra/notes/per-side-object-views.md`). The loaders copy it into `GameWorld::object_views`, which the world's own encoding skips. v118 adds each side's system views (`alliance_systems`, `empire_systems`, by the system's id: its control, support, energy and raw material, and its facilities, planet squadrons, special forces and characters). v119 adds each side's extras (`alliance_extras`, `empire_extras`, by the system's id: the fleets in orbit by creation serial, the missions aimed there by id and side, and the squadrons, special forces and characters it saw leave for the system while it does not see it). v120 adds each side's details (`alliance_details`, `empire_details`: the fleets with their names, ships, squadrons, regiments and characters, and the missions with their kind and members), kept as seen until the side sees the system again. v121 adds each side's character copies (`alliance_characters`, `empire_characters`, by the character's id: the system whose copy last held it and the copied ship it rode, or no place once that copy went live without it; the Personnel Finder's "Location Unknown", `FUN_00465bb0`). v122 adds each side's character copy state bits (`alliance_character_states`, `empire_character_states`, by the character's id: on a mission, its mission hidden, en route; a character absent has none). v123 adds each side's character copy command words (`alliance_character_commands`, `empire_character_commands`: `+0x96` as the copy last synced, `FUN_004f04f0`). The debug `see_everything` flag is not saved |
| `products` | `Products` (v124, the last field): each ordered unit not yet finished, in its container (`rebellion_core::products`; `FUN_0052a140` creates it at the order, Existing and not Completed): a capital ship in the target's spare fleet, a regiment, squadron or special force in the target system. v125 adds the products' trips as their last field (`Products::trips`: a finished product travelling from its yard to its container, by id, with its arrival day). The loaders copy it into `GameWorld::products`, which the world's own encoding skips |
| `squadron_damage` | `Vec<DamagedSquadron>` (v126): each squadron below full strength, its losses (`+0x60`) and repair timer `0x380`, by its place (a fleet's or a planet's entry index, or a transit's index; `squadrons::damaged_squadrons`, `ghidra/notes/squadron-strength.md`). `FighterEntry::damage` and `SquadronTransit::lost` are skipped by their own encodings; the loaders put them back (`squadrons::restore_damaged_squadrons`). An older save has none, so its squadrons load whole |
| `system_copy_bits` | `SystemCopyBitsMap` (v127, the last field): each side's copies' explored and destroyed bits by the system's id (`ObjectViews::system_bits`, `ghidra/notes/fog-of-war.md`). The views' own encoding skips it; the loaders put it back. An older save has none: each side then reads the system's own `exploration_status` (`object_views::side_explored`) |
| `ai_command_planners`, `ai_sector_links` | module `0xc` of each AI player (v129, v130); see `save.rs` |
| `day_rolls` | `Vec<f64>` (v133, the last field): the rolls the app drew for the current day at its start, as the headless runner draws a day's (1024 from `sim_rng`); the day's end takes the rest from `ai_day.roll_cursor`. An older save has none |
| `research_planner_bits` | `(Vec<u32>, Option<Vec<u32>>)` (v134, the last field): each research planner's `+0x20` bits (`ResearchPlanner::pending`: `0x80` past its failure limit, the Mission Report's check and abort), of `ai` then `ai2`, in the planners' order. The AI's own encoding skips them; the loaders put them back (`save::restore_research_bits`). An older save has none |
| `ai_module_a` | `(ModuleA, Option<ModuleA>)` (v136, the last field): module `0xa` of `ai` then `ai2` (`FUN_004cc6b0`: its cycle, planner walk, site, destination, class, counts and sites). The AI's own encoding skips it; the loaders put it back (`save::restore_module_a`). An older save ran none and starts it afresh |
| `ai_module9` | `(Module9, Option<Module9>)` (v137, the last field): module 9 of `ai` then `ai2` (`FUN_004cf0a0`: its state, planner walk and the headquarters planners, each with its state, held ships, fleet, system, balance and refresh flag). The AI's own encoding skips it; the loaders put it back (`save::restore_module9`). An older save ran none and starts with no planners |
| `production_fleets` | `(Vec<((SystemKey, ProductionArea), FleetKey)>, Vec<(u64, FleetKey)>)` (v138): each production area whose Destination (`0x214`) is a fleet (`ManufacturingState::destination_fleet`; a shipyard or training manager may name one, `FUN_00537180`), and each product's fleet target (`Product::target_fleet`) by id. The manufacturing and product encodings skip them; the loaders put them back (`save::restore_production_fleets`). An older save has none |
| `escape_requests` | `Vec<CharacterKey>` (v140, the last field): each captive whose escape roll (`FUN_00561990`) hit while it was on a mission, a jailer's Move included (EscapeRequest, `+0xac` bit 9). `FUN_004ef0c0` frees it once it leaves the mission (`MissionState::escape_requests`). The mission encoding skips it; the loaders put it back. An older save has none |
| `ai_ship_names` | `(ModuleE, Option<ModuleE>, ShipNames)` (v143, the last field): module `0xe` of `ai` then `ai2` (`FUN_004d2810`: the ships named this cycle, the walk's record, where it resumes, and each size list's next name) and the names it gives, read from the player's TEXTSTRA at load (`GameWorld::ship_names`). The AI's and the world's own encodings skip them; the loaders put them back (`save::restore_ship_names`). A v142 or older save ran no module `0xe` and has no names, so its ships keep the names they have |
| `slot_order` | `rebellion_core::slot_order::SlotOrder` (v144, the last field): each world map that gains and loses entries (characters, fleets, regiments, special forces, the three facility maps) and its free slots in the order it reuses them, as the key each held last. A slot map hands out the slot freed last, but its serde encoding rebuilds the free list highest first, so before v144 a loaded game gave its next regiment or facility another key than the game that went on, and a dual-AI campaign reloaded every 50 days ended differently (seed 1, day 100; `tests/save_resume.rs`). The loaders rebuild each map with the same keys and this order (`save::restore_slot_order`). A v143 or older save has none, and its maps reuse their free slots highest first |
| `force_copies` | `rebellion_core::object_views::ForceCopies` (v145, the last field): each special force's object id (its class family and a running number of its own) and, for each side, where its copy of each other-side unit stands: on a seen planet or on a trip to a system it did not see (`ObjectViews::force_copies`). A side keeps one copy of an object, in one container (`FUN_005844e0`), so a unit seen elsewhere leaves the frozen system copy or trip that held it (`object_views::move_force_copy`). The views' own encoding skips it; the loaders put it back. A v144 or older save has none: at load each side's copy of a unit on a planet it sees is placed there (`object_views::place_special_forces`) |
| `message_log` | `String` (v146, the last field): the message manager as the interactive game's `MessageLog::save_text` writes it, JSON of its messages (text, title, rail, side, unread mark, picture, sounds, assault report, lifetime, posting sub-tick), the categories' posting options and its counters. A message's system is saved by its id. The original saves its message manager with the game (`MessageManager_Load`, `FUN_00488a30`; the messages' texts stand in its saves), so a loaded game keeps its Message Index and each message expires 300 sub-ticks after it was posted, as before the save. Empty in a headless runner's save. A v145 or older save has none and loads with an empty log |
| `squadron_ids` | `rebellion_core::squadrons::SquadronIds` (v147, the last field): the last running number a squadron's id took and, for each fleet's, planet's and transit's squadrons that have ids, where they stand (the place and entry index, as `squadron_damage` names them) and their ids (`FighterEntry::ids`, `SquadronTransit::ids`). In the original each squadron is an object of its own (`FightSquad`, families `0x1c..0x1f`); the port's entries hold alike squadrons by count, so an entry keeps the ids of its squadrons, its class family over a running number of the port's. The day's step numbers the squadrons without one (`squadrons::number_squadrons`, before the side copies), so a save, a load and a run without either give the same ids. The world's and the transits' own encodings skip them; the loaders put them back (`squadrons::restore_squadron_ids`). A v146 or older save has none: its squadrons take theirs at the next day's numbering |
| `squadron_copies` | `rebellion_core::object_views::SquadronCopies` (v148): for each side, where its copy of each other-side squadron stands, by the squadron's id: on a planet, aboard a fleet in orbit (the system and the fleet's serial) or on a trip to a system it did not see (`ObjectViews::squadron_copies`). A side keeps one copy of an object, in one container (`FUN_005844e0`; `FUN_00556390` moves it to its destination), so a squadron seen elsewhere leaves the frozen system, fleet or trip copy that held it (`object_views::move_squadron_copy`), two squadrons on two trips are two, and one seen leaving again is not copied twice. The views' own encoding skips it; the loaders put it back. A v147 or older save has none: each side's copies of the squadrons it sees are placed at the next day's step |
| `squadron_carriers` | `Vec<Option<u64>>` (v149): each squadron transit's ship (`SquadronTransit::ship`), in the transits' order. A Move onto a fleet from another system puts the squadron aboard a ship at once (`FUN_00556390`; the leg builder `FUN_00552300` picks the ship with the most room left, `FUN_00500b40`), so it rides that ship into whatever fleet the ship joins while it travels. The transits' own encoding skips it; the loaders put it back. A v148 or older save has none: its squadrons bound for a fleet land in it on no ship |
| `day_queues` | `DayQueues` (v150): what a day queued for its end, by original id: the intelligence pushes and target syncs its missions made (`Event319_Handle` `FUN_0050d5a0`; `ObjectViews::pushes`, `partial_pushes`, `target_syncs`) and the systems whose holder changed with the new holder (`GameWorld::side_changes`, taken by the day's squadron step). The app runs the day's AI passes between its start and its end, one a sub-tick (`FUN_0041dff0` phase 8), so a save can fall between (`ai_day`, v132). The world's own encoding skips them; the loaders put them back. A v149 or older save has none |
| `lost_products` | `Vec<u64>` (v151): the unfinished products a side change's autoroute destroyed with no place to go (`FUN_00515480` slot `+0xac(2)`; `Products::lost`), by product id. The side change takes place at the day's end and the products leave their queues at the next day's manufacturing step, so a save made at the day's end holds them. The products' own encoding skips them; the loaders put them back. A v150 or older save has none: such a product stays in its queue |
| `mission_origin_ships` | `Vec<Option<(FleetKey, u64)>>` (v152, the last field): each active mission's ship, in the missions' order (`ActiveMission::origin_ship`): the capital ship its lead character rode when phase 2 settled the location (`+0x70`, `Role_vt268` `FUN_00536490`), where a Pickup's prisoners go (`FUN_0056da80`). The missions' own encoding skips it; the loaders put it back. A v151 or older save has none: a Pickup's prisoners go to the team's system |
| `ai_day` | `rebellion_core::ai_schedule::AiDay` (v132, the last field): the current day's AI passes (the passes the day has, those run, the bombardment stream's state, and the day's end owed: the loyalty watch and the days it closes). The app runs one pass a sub-tick, so a save made within a day resumes at its next pass. A v131 or older save was made between days and loads with a finished day |
| `system_copy_uprisings` | `SystemCopyUprisings` (v131): each side's copies' uprising bit (`+0x88` bit 2) by the system's id (`ObjectViews::system_uprisings`, `ghidra/notes/fog-of-war.md`). The views' own encoding skips it; the loaders put it back. A v130 or older save's copies take each system's own bit at load (`object_views::seed_uprisings`) |

Loading restores the RNG, dual-AI state, repair episodes, and combat memory
instead of reseeding or clearing them. `campaign_config` keeps the selected
difficulty, galaxy-size label, player faction, and victory mode. The clock
keeps its original Game Speed and partial day, so a game saved while paused
reloads paused. The save also holds each regiment's blockade withdraw
percent and rolled journey (v128; `BlockadeState`'s `embarked` map),
the fleets holding regiments loaded through the Fleet window (v24),
regiments travelling on their own (v25), the fleet a moving fleet joins on
arrival (v26), the fleet naming mode (v28), and the player's Manage
Garrisons and Manage Production automation, the Agent Advice setting, renamed
fleets and ships, and each production area's destination (v29),
`UprisingState`, queue destinations and en-route deliveries, missions with
their member lists, phase, and timer, members travelling to a mission
target, and the MISSNSD and SPECFCSD records.

## Deterministic fingerprints

Unordered sets and maps use stable human-readable serialization for the
fingerprint. Typed-key maps become sorted key/value sequences because JSON
object keys must be strings. The adapters intentionally leave non-human
serialization unchanged, preserving the historical bincode layout.

Sequence order that carries gameplay meaning remains ordered. A matching
fingerprint proves only that one recorded logical snapshot matches. F-011B4
adds exact-artifact native/WASM checkpoint equivalence for the seed-42 fixture;
interactive app/playtest and combat-path convergence remain open.

## The v116 to v137 migrations

The loader reads `SAVE_VERSION` (138), `V137`, `V136`, `V135`, `V134`, `V133`, `V132`, `V131`, `V130`, `V129`, `V128`, `V127`, `V126`, `V125`, `V124`, `V123`, `V122`, `V121`, `V120`, `V119`, `V118`, `V117` and
`MIGRATED_VERSION` (116). Any other version is rejected with a message to
start a new game.

A v116 body lacks only the trailing `object_views` field, a v117 body only
that field's six trailing maps (system views, extras and details), a v118
body four (extras and details) and a v119 body two (details); v117 to v120
bodies also lack the two character copy maps, v117 to v121 bodies the
two character copy state maps, v117 to v122 bodies the two command
maps, every older body the products, v124 bodies the products'
trips, every older body the squadron losses, and every older body the system copy bits, so `migrate_body` appends the empty encoding before decoding. The fingerprint is checked as the old
version wrote it (`fingerprint_as`: its version in the hash, without the
missing keys). Then a v116 save takes `object_views::seed_from_fog` (each
side's views of the other side's regiments and of the systems its fog
shows, live or frozen by today's state) and a v117 save
`seed_systems_from_fog` (its regiment views stay); each of the three then
takes `seed_extras_from_fog` (v116 to v118) and `seed_details_from_fog`
(v116 to v119, which also seeds the character copies); a v120 save takes
`seed_characters_from_copies` from its saved system and fleet copies.
A v121 save's copies load without state bits, a v122 save's without
command words. Every body before v132 lacks the AI day (`ai_day`) and
loads with a finished day, since it was made between days. Every body
before v134 lacks the research planners' bits and loads with none. Every
body before v135 holds the retired tuning configuration after
`combat_cooldowns`; `strip_retired_tuning` cuts it out after the tails
are appended, and the old fingerprint is checked with it as its
`game_config` key (`fingerprint_with`). Every body before v136 lacks
module `0xa` (`ai_module_a`) and starts it afresh; every body before v137
lacks module 9 (`ai_module9`) and starts with no planners; every body
before v138 lacks the production fleet Destinations and loads with none
(the port refused a fleet Destination before). A v123 or older save's queued units are placed in their
containers on load (`products::reconcile`); its deliveries stay trips.
A v127 body has v128's layout, but its blockade map tracked regiments
aboard fleets, which the original never rolls
(`ghidra/notes/move-order.md`, "Re-traced 2026-11-19"), so a v127 or
older save drops it (`BlockadeState::forget_fleet_borne_percents`).
The browser reads a slot's v130, v129, v128, v127, v126, v125, v124, v123, v122, v121, v120, v119,
v118, v117, then v116 keys when it has no v131 ones; Delete removes all.

Changing `SaveState`, or any type it holds, including `GameWorld`, changes the
bincode layout. Bincode is positional, so `#[serde(default)]` does not keep old
files readable. Bump `SAVE_VERSION` for every layout change. Once saves are
released, restore versioned migration before the next layout change.

## Browser storage

WASM keeps each slot as a body and versioned JSON metadata under
version-keyed entries:

```text
rebellion_save_v<SAVE_VERSION>_<slot>
rebellion_meta_v<SAVE_VERSION>_<slot>
```

Since 2026-11-21 the body is the bincode `SaveState` zlib-compressed
(`miniz_oxide`, level 6, already in the tree through `png`) and stored as
raw bytes (`browser_saves::StoredValue::Bytes`, a `Uint8Array` in
IndexedDB). An older build's body, an unpadded base64 bincode string
(`StoredValue::Text`), still loads; nothing rewrites it until the slot is
saved again. Metadata stays a JSON string. The page bridge reads a value
with `rebellion_saves_get` (a string; -3 when it holds bytes) or
`rebellion_saves_get_bytes` (-3 when it holds a string), and writes bytes
with `rebellion_saves_put_bytes`.

Metadata includes the full save name, game tick, and fingerprint with its
`u64` value encoded as a decimal string so JavaScript cannot truncate it. A
slot is read from the newest version that has both entries (see above).

Since 2026-11-20 the entries live in IndexedDB (database `open-rebellion`,
store `saves`), through `rebellionSaveStore` in `web/gl.js`:

- `load()` waits for `rebellionSaveStore.open()`, which reads every entry
  into memory; the game's synchronous reads (`list_saves`, `load_slot`)
  come from that copy.
- A save stages body and metadata and commits them in one IndexedDB
  transaction (`browser_saves::save_slot`). The copy changes at once; the
  transaction completes in the background and the game polls its ticket
  (`save::save_write_status`). A failed transaction puts the copy back, so
  the slot shows what the disk holds.
- Game Options holds the window (`GameOptionsState::save_in_flight`) until
  the commit settles, then shows the original's message: REBDLOG 0x1217
  "Selected Game Saved Successfully" or 0x1219 "Selected Game Failed To
  Save" (`FUN_00408240`). A `QuotaExceededError` shows 0x1219 like
  any other failure (the original has no disk-full string); its cause goes
  to the console only. A corrupt save keeps the existing behaviour: an
  unreadable header leaves its row empty (`FUN_00415cd0`), a corrupt body
  fails its load on the error line.
- On the first load, save entries an older build left in `localStorage`
  are copied into IndexedDB and then removed from `localStorage`; if the
  copy fails they stay there for the next load.
- Where IndexedDB cannot be opened (a blocked or private context), the slots
  stay in `localStorage`, written synchronously with the same statuses.
  `localStorage` holds only strings, so a byte body is kept there as
  `bytes:` and its base64 (outside the base64 alphabet and JSON, so no
  older entry reads as one); the migration turns it back into bytes.
  `rebellionSaveStore.entries()` and `write()` use the same form.
- The settings (`rebellion_settings_v1`) stay in `localStorage`.

The slot logic is generic over `browser_saves::SaveStore`; native unit
tests run it on `MemoryStore`, which can settle commits late, fail them
over a quota, or fail reads. `tools/interface-parity/save-storage.mjs`
checks the browser path: a compressed byte body, save, reload, load,
migration of an old base64 body and of a `bytes:` one, the body's size
against the old base64 form, and a full quota (Chromium
`Storage.overrideQuotaForOrigin`). With `GATE_BROWSER=firefox` it and
`game-options-smoke.mjs` run in the installed Firefox over WebDriver BiDi
(`tools/interface-parity/browser-under-test.mjs`); the quota step is
Chromium-only and skipped there.

## API

```rust
let fingerprint = save_slot(saves_dir, slot, name, &state, &active_mods)?;
let fingerprint = save_slot_no_mods(saves_dir, slot, name, &state)?;
let (meta, state) = load_slot(saves_dir, slot)?;
let occupied = list_saves(saves_dir);
delete_slot(saves_dir, slot)?;
```

Native saves live at `<saves_dir>/<slot>.reb`. The data layer keeps ten
slots (`MAX_SAVE_SLOTS`); the UI, the original's Game Options window, lists
and writes only the first six (`game_options::SAVE_ROWS`).

## Safe change checklist

1. Add the field to `SaveState` and the live snapshot/restore path.
2. Bump `SAVE_VERSION`. The browser key prefixes follow it.
3. Add round-trip, corruption, and exact-continuation tests.
4. Regenerate the seed-42 replay golden, since the version is hashed into
   every fingerprint, and name the cause in the commit.
5. Run workspace tests, the seeded fingerprint probe, WASM/package checks, and
   an independent browser save/reload/load/continue pass with bitmap and error gates.

Current verification evidence:
[F-011A fingerprints](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-08-state-fingerprints.md)
[F-011B1 continuation](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-state-continuation.md),
[F-011B2 replay contract](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-replay-contract.md),
[F-011B3 replay execution](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-replay-execution.md),
[F-011B4 native/WASM replay equivalence](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-replay-wasm-equivalence.md),
[F-016B campaign setup](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-09-game-setup-propagation.md),
and [F-007E troop transport and occupation](../docs/qa/2026-09-08-full-functionality-audit/evidence/2026-09-10-troop-transport-occupation.md).
