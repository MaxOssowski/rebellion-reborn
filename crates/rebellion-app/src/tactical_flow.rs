//! Production tactical-battle entry shared by campaign and test-only transports.

use std::collections::HashMap;

use rebellion_core::dat::Faction;
use rebellion_core::ids::{FleetKey, SystemKey};
use rebellion_core::troop_transport::TroopTransportState;
use rebellion_core::world::GameWorld;
use rebellion_render::{
    BattleSession, CombatWinner, GameMessage, MessageCategory, MessageLog, TacticalState,
};

use crate::GameMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BattleEntry {
    pub system: SystemKey,
    pub attacker: FleetKey,
    pub defender: FleetKey,
    pub player_is_attacker: bool,
    pub tick: u64,
    pub rng_seed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BattleEntryError {
    MissingSystem,
    SameFleet,
    MissingFleet,
    NotOrbitingSystem,
    SameFaction,
    MultipleDeathStars,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BattleReturn {
    pub winner: Option<CombatWinner>,
    pub winner_fleet: Option<FleetKey>,
    pub player_won: bool,
}

/// Compact strategic-world projection used to prove that a played tactical
/// result survives the transition back to the campaign. The fields are all
/// derived from the two source fleets named by the battle session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BattlePersistenceSnapshot {
    pub attacker_present: bool,
    pub defender_present: bool,
    pub attacker_capital_ships: usize,
    pub defender_capital_ships: usize,
    pub attacker_fighter_squadrons: u32,
    pub defender_fighter_squadrons: u32,
    pub attacker_has_death_star: bool,
    pub defender_has_death_star: bool,
}

/// Read the strategic state owned by a tactical session without mutating it.
pub(crate) fn persistence_snapshot(
    session: &BattleSession,
    world: &GameWorld,
) -> BattlePersistenceSnapshot {
    let fleet = |key| {
        world.fleets.get(key).map(|fleet| {
            (
                fleet.capital_ships.len(),
                fleet
                    .fighters
                    .iter()
                    .map(|fighter| fighter.count)
                    .sum::<u32>(),
                fleet.has_death_star,
            )
        })
    };
    let attacker = fleet(session.attacker_fleet);
    let defender = fleet(session.defender_fleet);
    BattlePersistenceSnapshot {
        attacker_present: attacker.is_some(),
        defender_present: defender.is_some(),
        attacker_capital_ships: attacker.map_or(0, |value| value.0),
        defender_capital_ships: defender.map_or(0, |value| value.0),
        attacker_fighter_squadrons: attacker.map_or(0, |value| value.1),
        defender_fighter_squadrons: defender.map_or(0, |value| value.1),
        attacker_has_death_star: attacker.is_some_and(|value| value.2),
        defender_has_death_star: defender.is_some_and(|value| value.2),
    }
}

/// Summarize a completed tactical session without mutating strategic state.
/// Auto-resolve uses this after its result has already been integrated.
pub(crate) fn summarize_results(session: &BattleSession) -> BattleReturn {
    BattleReturn {
        winner: session.winner,
        winner_fleet: match session.winner {
            Some(CombatWinner::Attacker) => Some(session.attacker_fleet),
            Some(CombatWinner::Defender) => Some(session.defender_fleet),
            Some(CombatWinner::Draw) | None => None,
        },
        player_won: match session.winner {
            Some(CombatWinner::Attacker) => session.player_is_attacker,
            Some(CombatWinner::Defender) => !session.player_is_attacker,
            Some(CombatWinner::Draw) | None => false,
        },
    }
}

/// Enter the actual tactical scene after validating the system and both fleets.
/// No state is changed when the request is invalid.
pub(crate) fn begin_player_battle(
    world: &GameWorld,
    troop_transport: &TroopTransportState,
    entry: BattleEntry,
    tactical: &mut TacticalState,
    cooldowns: &mut HashMap<SystemKey, u64>,
    messages: &mut MessageLog,
    game_mode: &mut GameMode,
) -> Result<(), BattleEntryError> {
    let system = world
        .systems
        .get(entry.system)
        .ok_or(BattleEntryError::MissingSystem)?;
    if entry.attacker == entry.defender {
        return Err(BattleEntryError::SameFleet);
    }
    let attacker = world
        .fleets
        .get(entry.attacker)
        .ok_or(BattleEntryError::MissingFleet)?;
    let defender = world
        .fleets
        .get(entry.defender)
        .ok_or(BattleEntryError::MissingFleet)?;
    if attacker.location != entry.system
        || defender.location != entry.system
        || !system.fleets.contains(&entry.attacker)
        || !system.fleets.contains(&entry.defender)
    {
        return Err(BattleEntryError::NotOrbitingSystem);
    }
    if attacker.is_alliance == defender.is_alliance {
        return Err(BattleEntryError::SameFaction);
    }
    if attacker.has_death_star && defender.has_death_star {
        return Err(BattleEntryError::MultipleDeathStars);
    }

    tactical.begin_battle(
        world,
        entry.system,
        entry.attacker,
        entry.defender,
        entry.player_is_attacker,
        entry.tick,
        entry.rng_seed,
    );
    tactical.board_contents(world, troop_transport);
    cooldowns.insert(entry.system, entry.tick);
    messages.push(GameMessage::at_system(
        entry.tick,
        format!("Battle at {} — entering tactical combat!", system.name),
        MessageCategory::Combat,
        entry.system,
    ));
    *game_mode = GameMode::TacticalCombat;
    Ok(())
}

/// The states the Battle Alert's answer changes.
pub(crate) struct AnswerStates<'a> {
    pub ai: &'a rebellion_core::ai::AIState,
    pub ai2: Option<&'a rebellion_core::ai::AIState>,
    pub movement: &'a mut rebellion_core::movement::MovementState,
    pub troop_transport: &'a mut TroopTransportState,
    pub blockade: &'a mut rebellion_core::blockade::BlockadeState,
    /// The planet squadrons that took off for the battle (taken).
    pub sorties: &'a mut Vec<rebellion_core::squadrons::Sortie>,
    pub session_log: &'a mut rebellion_data::session::SessionLog,
    /// The day and the place in it of the answer.
    pub tick: u64,
    pub moment: rebellion_data::session::OrderMoment,
}

/// The Battle Alert's Simulate Results (0x65) or, with `player_retreats`,
/// Retreat (0x67): the abstract battle (FUN_004362b0 answer 1, state 8,
/// built after the answer) from `seed`, the seed its day drew with the
/// battle, kept in the session log so its replay answers the same battle (stage 5 of
/// `docs/plans/2026-11-24-player-orders-in-replay.md`).
pub(crate) fn answer_battle_alert(
    world: &mut GameWorld,
    session: &BattleSession,
    player_retreats: bool,
    seed: u32,
    states: AnswerStates<'_>,
) -> rebellion_core::combat::SpaceCombatResult {
    let player_is_alliance = session.player_is_attacker == session.attacker_is_alliance;
    states.session_log.record_battle(
        session.start_tick,
        world
            .systems
            .get(session.system)
            .map(|system| system.dat_id),
        states.tick,
        states.moment,
        player_is_alliance,
        player_retreats,
    );
    rebellion_data::player_battle::resolve_player_battle(
        world,
        rebellion_data::player_battle::BattleStates {
            ai: states.ai,
            ai2: states.ai2,
            movement: states.movement,
            troop_transport: states.troop_transport,
            blockade: states.blockade,
            tick: states.tick,
        },
        &pending_battle(session, std::mem::take(states.sorties), seed),
        player_is_alliance,
        player_retreats,
    )
}

/// The commanded battle's outcome ([`rebellion_data::player_battle::battle_outcome`],
/// shared with the abstract battle), with the winner the session named.
pub(crate) fn tactical_outcome(
    session: &BattleSession,
    world: &GameWorld,
) -> rebellion_data::player_battle::TacticalOutcome<FleetKey> {
    let winner = session.winner.map(|winner| match winner {
        CombatWinner::Attacker => rebellion_core::combat::CombatSide::Attacker,
        CombatWinner::Defender => rebellion_core::combat::CombatSide::Defender,
        CombatWinner::Draw => rebellion_core::combat::CombatSide::Draw,
    });
    rebellion_data::player_battle::battle_outcome(session, world, winner)
}

fn pending_battle(
    session: &BattleSession,
    sorties: Vec<rebellion_core::squadrons::Sortie>,
    seed: u32,
) -> rebellion_data::player_battle::PendingBattle {
    rebellion_data::player_battle::PendingBattle {
        system: session.system,
        attacker_fleet: session.attacker_fleet,
        defender_fleet: session.defender_fleet,
        start_tick: session.start_tick,
        sorties,
        seed,
    }
}

/// Apply the production tactical session back to the strategic world.
/// Campaign entry and the direct test launcher share this exact identity and
/// loss transport instead of maintaining fixture-specific return logic.
pub(crate) fn apply_results(
    session: &BattleSession,
    world: &mut GameWorld,
    troop_transport: &mut TroopTransportState,
) -> BattleReturn {
    let outcome = tactical_outcome(session, world);
    let before = rebellion_core::loyalty::battle_watch(world, session.system);
    rebellion_data::player_battle::commit_losses(world, &outcome);
    troop_transport.destroy_untransportable_cargo(world);
    let winner = outcome.winner.and_then(|winner| {
        rebellion_data::player_battle::battle_winner(winner, Some(outcome.attacker_is_alliance))
    });
    rebellion_core::loyalty::settle_battle(world, before, session.system, winner);
    summarize_results(session)
}

/// The end of the battle the player commanded: its outcome goes to the
/// session log, then to the galaxy with its aftermath (the sorties' return,
/// the loser's withdrawal, the blockade's change), through the function
/// the session replay applies it with (stage 6 of
/// `docs/plans/2026-11-24-player-orders-in-replay.md`). A battle left
/// without a winner (Simulate Remainder) is finished by the abstract
/// battle in the same commit, and the replay fights it again from the
/// logged outcome.
pub(crate) fn finish_tactical_battle(
    world: &mut GameWorld,
    session: &BattleSession,
    states: AnswerStates<'_>,
) -> rebellion_data::player_battle::BattleCommit {
    let player_is_alliance = session.player_is_attacker == session.attacker_is_alliance;
    let outcome = tactical_outcome(session, world);
    states.session_log.record_tactical_battle(
        session.start_tick,
        world
            .systems
            .get(session.system)
            .map(|system| system.dat_id),
        states.tick,
        states.moment,
        player_is_alliance,
        outcome.by_name(world, states.sorties),
    );
    rebellion_data::player_battle::apply_tactical_outcome(
        world,
        rebellion_data::player_battle::BattleStates {
            ai: states.ai,
            ai2: states.ai2,
            movement: states.movement,
            troop_transport: states.troop_transport,
            blockade: states.blockade,
            tick: states.tick,
        },
        // The commanded battle is fought; no battle is built from a seed.
        &pending_battle(session, std::mem::take(states.sorties), 0),
        &outcome,
        player_is_alliance,
    )
}

/// The side that won as the battle's session names it.
pub(crate) fn session_winner(winner: Option<Faction>, attacker_is_alliance: bool) -> CombatWinner {
    match winner {
        Some(faction) if (faction == Faction::Alliance) == attacker_is_alliance => {
            CombatWinner::Attacker
        }
        Some(_) => CombatWinner::Defender,
        None => CombatWinner::Draw,
    }
}

/// The abstract battle that finished a commanded battle, onto the
/// commanded battle's session for its Battle Results: each ship it fought
/// by its place, and each squadron by its fleet and class in the battle's
/// order. port: the original's report after Simulate Remainder is not
/// traced. A unit the commanded battle already lost, or saw leave, stays
/// as it was; one still in it that the abstract battle did not field
/// (lost, or left in a lost carrier) is lost.
pub(crate) fn project_remainder(
    session: &mut BattleSession,
    remainder: &rebellion_data::player_battle::Remainder,
) {
    for ship in session
        .ships
        .iter_mut()
        .filter(|ship| ship.alive && !ship.retreated)
    {
        let fought = remainder.ships.iter().find(|fought| {
            fought.ship.fleet == ship.fleet && fought.ship.place == ship.fleet_ship_index
        });
        let (hull, alive, escaped) = fought.map_or((0, false, false), |fought| {
            (fought.hull, fought.alive, fought.escaped)
        });
        ship.hull_current = hull.clamp(0, ship.hull_max);
        ship.alive = alive;
        ship.retreated = escaped;
        if !ship.alive {
            ship.shield = 0;
        }
        ship.refresh_subsystem_condition();
    }
    let mut craft: HashMap<
        (FleetKey, rebellion_core::ids::FighterKey),
        std::collections::VecDeque<u32>,
    > = HashMap::new();
    for &(fleet, class, count) in &remainder.squadrons {
        craft.entry((fleet, class)).or_default().push_back(count);
    }
    for fighter in session
        .fighters
        .iter_mut()
        .filter(|fighter| fighter.alive && fighter.squad_count > 0)
    {
        let count = craft
            .get_mut(&(fighter.fleet, fighter.class_key))
            .and_then(std::collections::VecDeque::pop_front)
            .unwrap_or(0);
        fighter.squad_count = count;
        if count == 0 {
            fighter.alive = false;
            fighter.hull_current = 0.0;
            fighter.shield = 0.0;
        }
    }
}

/// A planet with regiments takes the holder the economy gives it
/// (`rebellion_core::economy::system_holder`, `FUN_0050b610`, which the
/// original runs as soon as a system's regiments change, `FUN_005109f0`):
/// one side's regiments alone take it, two sides' keep the previous side.
/// The original fights on the ground only in a Planetary Assault
/// (`ghidra/notes/planetary-assault.md`). Carried regiments stay aboard
/// until an order moves them (`ghidra/notes/regiment-unload.md`). The
/// simulation's step 3b (`rebellion_data::simulation`) does the same.
#[cfg(test)]
pub(crate) fn occupy(world: &mut GameWorld, tick: u64, log: &mut MessageLog) {
    let systems: Vec<SystemKey> = world.systems.keys().collect();
    for system in systems {
        occupy_system(world, system, tick, log);
    }
}

/// [`occupy`] for one system, as soon as its regiments change: a Planetary
/// Assault's landing (`FUN_0058c810` -> `FUN_004f6fd0`) moves the regiments
/// through event `0x320` (`FUN_00514a60`), whose system slot `+0xd0`
/// (`FUN_00508660`) recomputes the holder (`FUN_0050b610` ->
/// `FUN_0050a300` -> `FUN_00510d70`: `FUN_004f6f40`, event `0x31b`) in the
/// same pass of the scheduler's queue, before the next sub-tick.
pub(crate) fn occupy_system(
    world: &mut GameWorld,
    system: SystemKey,
    tick: u64,
    log: &mut MessageLog,
) {
    // The galaxy's part, shared with the replay
    // (rebellion_data::player_command::occupy_after_landing).
    if let Some(winner) = rebellion_data::player_command::occupy_after_landing(world, system, tick)
    {
        occupation_message(world, system, winner, tick, log);
    }
}

pub(crate) fn apply_system_occupation(
    world: &mut GameWorld,
    system: SystemKey,
    winner: Faction,
    tick: u64,
    log: &mut MessageLog,
) {
    // The galaxy's part, shared with the replay
    // (rebellion_data::player_command::occupy).
    if rebellion_data::player_command::occupy(world, system, winner, tick) {
        occupation_message(world, system, winner, tick, log);
    }
}

/// The line for a system taken. port: a log line only. Regiments taking
/// the planet set its control bits 0x30, so FUN_00510d70 leaves bit 0x2000
/// clear and System Joins (FUN_00499760) stays silent; notification 0x31b
/// has no message (FUN_00488de0).
pub(crate) fn occupation_message(
    world: &GameWorld,
    system: SystemKey,
    winner: Faction,
    tick: u64,
    log: &mut MessageLog,
) {
    let name = world
        .systems
        .get(system)
        .map_or("unknown", |value| value.name.as_str());
    log.push(GameMessage::at_system(
        tick,
        format!("{name} occupied by {winner:?}"),
        MessageCategory::Combat,
        system,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rebellion_core::dat::{ExplorationStatus, SectorGroup};
    use rebellion_core::ids::DatId;
    use rebellion_core::world::{
        CapitalShipClass, Character, ControlKind, Fleet, Sector, ShipInstance, System, TroopUnit,
    };

    fn opposing_empty_fleets() -> (GameWorld, SystemKey, FleetKey, FleetKey) {
        let mut world = GameWorld::default();
        let sector = world.sectors.insert(Sector {
            dat_id: DatId::new(1),
            name: "Test Sector".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: vec![],
        });
        let system = world.systems.insert(System {
            dat_id: DatId::new(2),
            name: "Test System".into(),
            sector,
            exploration_status: ExplorationStatus::Explored,
            popularity_alliance: 0.5,
            popularity_empire: 0.5,
            is_populated: true,
            ..Default::default()
        });
        let make_fleet = |is_alliance| Fleet {
            location: system,
            is_alliance,
            ..Default::default()
        };
        let attacker = world.fleets.insert(make_fleet(true));
        let defender = world.fleets.insert(make_fleet(false));
        world.systems[system].fleets = vec![attacker, defender];
        (world, system, attacker, defender)
    }

    /// An Alliance transport at a system of `control` carrying one
    /// regiment (not held), and with `defender` an Imperial regiment on
    /// the planet.
    fn transport_fixture(
        control: ControlKind,
        defender: bool,
    ) -> (
        GameWorld,
        SystemKey,
        FleetKey,
        rebellion_core::ids::TroopKey,
        TroopTransportState,
    ) {
        let mut world = GameWorld::default();
        let sector = world.sectors.insert(Sector {
            dat_id: DatId::new(11),
            name: "Ground Test Sector".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: vec![],
        });
        let system = world.systems.insert(System {
            dat_id: DatId::new(12),
            name: "Ground Test System".into(),
            sector,
            exploration_status: ExplorationStatus::Explored,
            popularity_alliance: 0.5,
            popularity_empire: 0.5,
            is_populated: true,
            control,
            ..Default::default()
        });
        let ship_class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(13),
            name: "Transport".into(),
            is_alliance: true,
            hull: 100,
            troop_capacity: 1,
            ..CapitalShipClass::default()
        });
        let fleet = world.fleets.insert(Fleet {
            location: system,
            capital_ships: vec![ShipInstance::new(ship_class, 100, true)],
            is_alliance: true,
            ..Default::default()
        });
        world.systems[system].fleets.push(fleet);
        let attacker = world.troops.insert(TroopUnit {
            class_dat_id: DatId::new(14),
            is_alliance: true,
            regiment_strength: 100,
        });
        world.systems[system].ground_units.push(attacker);
        if defender {
            let defender = world.troops.insert(TroopUnit {
                class_dat_id: DatId::new(15),
                is_alliance: false,
                regiment_strength: 100,
            });
            world.systems[system].ground_units.push(defender);
        }
        let mut transport = TroopTransportState::default();
        transport
            .embark(&mut world, fleet, &[attacker])
            .expect("fixture troop embarks");
        (world, system, fleet, attacker, transport)
    }

    #[test]
    fn an_occupation_hands_the_system_s_facilities_to_the_new_holder() {
        // FUN_00510d70 -> FUN_004f6f40: a change of holder passes each
        // facility its class serves to the new side (FUN_004f8680).
        let (mut world, system, _, _, _) =
            transport_fixture(ControlKind::Controlled(Faction::Empire), false);
        let class = DatId::new(0x2800_0001);
        world.buildable_classes.insert(
            class,
            rebellion_core::world::BuildableClass {
                is_alliance: true,
                is_empire: true,
                ..rebellion_core::world::BuildableClass::default()
            },
        );
        let yard = world.manufacturing_facilities.insert(
            rebellion_core::world::ManufacturingFacilityInstance {
                class_dat_id: class,
                side: Faction::Empire,
                is_shipyard: true,
            },
        );
        world.systems[system].manufacturing_facilities.push(yard);
        apply_system_occupation(
            &mut world,
            system,
            Faction::Alliance,
            43,
            &mut MessageLog::default(),
        );
        assert_eq!(world.manufacturing_facilities[yard].side, Faction::Alliance);
    }

    #[test]
    fn carried_regiments_stay_aboard_without_an_order() {
        // Nothing in the original lands cargo without an order
        // (ghidra/notes/regiment-unload.md, "What happens to the rest of the
        // cargo"); the port's automatic landing went on 2026-10-17. Over the
        // side's planet, another side's and a neutral one the regiment stays
        // aboard, and no planet changes hands.
        for control in [
            ControlKind::Controlled(Faction::Alliance),
            ControlKind::Controlled(Faction::Empire),
            ControlKind::Uncontrolled,
        ] {
            let (mut world, system, fleet, attacker, transport) = transport_fixture(control, false);
            let mut messages = MessageLog::default();
            occupy(&mut world, 41, &mut messages);
            assert_eq!(transport.cargo(fleet), &[attacker]);
            assert!(!world.systems[system].ground_units.contains(&attacker));
            assert_eq!(world.systems[system].control, control);
            assert!(messages.messages().is_empty());
        }
    }

    #[test]
    fn a_landing_takes_its_system_at_once_and_leaves_the_others() {
        // FUN_0058c810 lands the regiments (FUN_004f6fd0); event 0x320
        // (FUN_00514a60) runs the system's +0xd0 (FUN_00508660), which
        // recomputes the holder (FUN_0050b610 -> FUN_00510d70) in the
        // same pass, before the next sub-tick.
        let (mut world, system, fleet, attacker, mut transport) =
            transport_fixture(ControlKind::Controlled(Faction::Empire), false);
        transport
            .disembark_selected(&mut world, fleet, system, &[attacker])
            .expect("the regiment lands");
        let other = world.systems.keys().find(|&key| key != system);
        let before = other.map(|key| world.systems[key].control);
        occupy_system(&mut world, system, 7, &mut MessageLog::default());
        assert_eq!(
            world.systems[system].control,
            ControlKind::Controlled(Faction::Alliance)
        );
        assert_eq!(other.map(|key| world.systems[key].control), before);
    }

    #[test]
    fn one_side_s_regiments_alone_take_the_planet_and_two_sides_stand_together() {
        // No ground battle outside a Planetary Assault
        // (ghidra/notes/planetary-assault.md); port: one side's regiments
        // alone occupy the planet.
        let (mut world, system, _, _, _) =
            transport_fixture(ControlKind::Controlled(Faction::Empire), true);
        occupy(&mut world, 42, &mut MessageLog::default());
        assert_eq!(
            world.systems[system].control,
            ControlKind::Controlled(Faction::Empire)
        );
        assert_eq!(world.systems[system].ground_units.len(), 1);
        // Both sides' regiments on the planet (the Alliance's landed by its
        // order): no change, no casualties.
        let (mut world, system, fleet, attacker, mut transport) =
            transport_fixture(ControlKind::Controlled(Faction::Alliance), true);
        transport
            .disembark_selected(&mut world, fleet, system, &[attacker])
            .expect("the regiment lands");
        occupy(&mut world, 42, &mut MessageLog::default());
        assert_eq!(world.systems[system].ground_units.len(), 2);
        assert!(world.troops.contains_key(attacker));
        assert_eq!(
            world.systems[system].control,
            ControlKind::Controlled(Faction::Alliance)
        );
        // The Alliance's regiment alone on an Empire planet takes it.
        let (mut world, system, fleet, attacker, mut transport) =
            transport_fixture(ControlKind::Controlled(Faction::Empire), false);
        transport
            .disembark_selected(&mut world, fleet, system, &[attacker])
            .expect("the regiment lands");
        let mut messages = MessageLog::default();
        occupy(&mut world, 43, &mut messages);
        assert_eq!(
            world.systems[system].control,
            ControlKind::Controlled(Faction::Alliance)
        );
        // FUN_00510d70 leaves bit 0x2000 clear for a planet its regiments
        // took, so System Joins (FUN_00499760) posts nothing, and 0x31b
        // has no message (FUN_00488de0): the line stays off the index.
        assert!(messages.messages().iter().any(|message| {
            message.rail.is_none() && message.text.contains("occupied by Alliance")
        }));
        // The Empire's regiment alone on an Alliance planet takes it, the
        // Alliance's still aboard not counting.
        let (mut world, system, fleet, _, transport) =
            transport_fixture(ControlKind::Controlled(Faction::Alliance), true);
        assert_eq!(transport.carried_count(fleet), 1);
        occupy(&mut world, 44, &mut MessageLog::default());
        assert_eq!(
            world.systems[system].control,
            ControlKind::Controlled(Faction::Empire)
        );
        // FUN_0050b610 counts every regiment (FUN_00504cc0), one at
        // strength 0 too: with both sides' the holder stays. (The port's
        // occupation skipped it until 2026-10-17.)
        let (mut world, system, _, _, _) =
            transport_fixture(ControlKind::Controlled(Faction::Alliance), true);
        let spent = world.troops.insert(TroopUnit {
            class_dat_id: DatId::new(14),
            is_alliance: true,
            regiment_strength: 0,
        });
        world.systems[system].ground_units.push(spent);
        occupy(&mut world, 45, &mut MessageLog::default());
        assert_eq!(
            world.systems[system].control,
            ControlKind::Controlled(Faction::Alliance)
        );
    }

    #[test]
    fn both_player_sides_enter_the_same_production_tactical_path() {
        let (world, system, attacker, defender) = opposing_empty_fleets();
        for player_is_attacker in [true, false] {
            let mut tactical = TacticalState::default();
            let mut cooldowns = HashMap::new();
            let mut messages = MessageLog::default();
            let mut mode = GameMode::Galaxy;
            begin_player_battle(
                &world,
                &TroopTransportState::default(),
                BattleEntry {
                    system,
                    attacker,
                    defender,
                    player_is_attacker,
                    tick: 17,
                    rng_seed: 0x1111_0001,
                },
                &mut tactical,
                &mut cooldowns,
                &mut messages,
                &mut mode,
            )
            .unwrap();
            assert_eq!(mode, GameMode::TacticalCombat);
            assert_eq!(cooldowns.get(&system), Some(&17));
            let session = tactical.session.as_ref().unwrap();
            assert_eq!(session.attacker_fleet, attacker);
            assert_eq!(session.defender_fleet, defender);
            assert_eq!(session.player_is_attacker, player_is_attacker);
            assert_eq!(session.phase, rebellion_render::BattlePhase::Combat);
            assert!(session.paused, "the original Tactical Display opens paused");
            // The alert keeps its day's seed for Simulate Results' battle.
            assert_eq!(tactical.battle_seed, 0x1111_0001);
        }
    }

    #[test]
    fn the_remainder_s_result_lands_on_the_ships_by_their_place() {
        // port: the abstract battle after Simulate Remainder names each ship
        // by its place before the commanded battle's losses; a ship it did
        // not field is lost, one already lost stays as it was.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Corvette".into(),
            hull: 100,
            ..Default::default()
        });
        for fleet in [attacker, defender] {
            let is_alliance = world.fleets[fleet].is_alliance;
            world.fleets[fleet].capital_ships.extend(ShipInstance::make(
                class,
                100,
                is_alliance,
                3,
            ));
        }
        let mut tactical = TacticalState::default();
        begin_player_battle(
            &world,
            &TroopTransportState::default(),
            BattleEntry {
                system,
                attacker,
                defender,
                player_is_attacker: true,
                tick: 17,
                rng_seed: 0x1111_0005,
            },
            &mut tactical,
            &mut HashMap::new(),
            &mut MessageLog::default(),
            &mut GameMode::Galaxy,
        )
        .unwrap();
        let mut session = tactical.session.clone().unwrap();
        let at = |session: &BattleSession, fleet: FleetKey, place: usize| {
            session
                .ships
                .iter()
                .position(|ship| ship.fleet == fleet && ship.fleet_ship_index == place)
                .unwrap()
        };
        for ship in &mut session.ships {
            ship.shield = 5;
        }
        let lost = at(&session, defender, 0);
        session.ships[lost].alive = false;
        session.ships[lost].hull_current = 0;
        // One that escaped the commanded battle stays as it left.
        let gone = at(&session, attacker, 1);
        session.ships[gone].retreated = true;
        session.ships[gone].hull_current = 60;
        let place = |fleet: FleetKey, place: usize, hull: i32, escaped: bool| {
            rebellion_data::player_battle::TacticalShip {
                ship: rebellion_data::player_battle::ShipPlace { fleet, place },
                hull,
                hits: None,
                alive: hull > 0 && !escaped,
                escaped,
            }
        };
        let remainder = rebellion_data::player_battle::Remainder {
            result: rebellion_core::combat::SpaceCombatResult {
                attacker_fleet: attacker,
                defender_fleet: defender,
                system,
                winner: rebellion_core::combat::CombatSide::Attacker,
                ship_damage: Vec::new(),
                fighter_losses: Vec::new(),
                tick: 17,
            },
            ships: vec![
                place(defender, 1, 30, false),
                place(defender, 2, 0, false),
                place(attacker, 0, 70, true),
                place(attacker, 2, 100, false),
            ],
            squadrons: Vec::new(),
        };
        project_remainder(&mut session, &remainder);

        let state = |fleet, index| {
            let ship = &session.ships[at(&session, fleet, index)];
            (ship.alive, ship.retreated, ship.hull_current)
        };
        assert_eq!(state(defender, 0), (false, false, 0));
        assert_eq!(state(defender, 1), (true, false, 30));
        assert_eq!(state(defender, 2), (false, false, 0));
        assert_eq!(state(attacker, 0), (false, true, 70));
        assert_eq!(state(attacker, 1), (true, true, 60));
        assert_eq!(state(attacker, 2), (true, false, 100));
        let shield = |fleet, index| session.ships[at(&session, fleet, index)].shield;
        assert_eq!(shield(defender, 2), 0);
        assert_ne!(shield(attacker, 2), 0);
    }

    #[test]
    fn the_remainder_s_squadrons_land_by_fleet_and_class_in_order() {
        // port: each squadron the abstract battle fielded, by its fleet and
        // class in the battle's order; one it did not field is lost.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let wing = world
            .fighter_classes
            .insert(rebellion_core::world::FighterClass {
                dat_id: DatId::new(0x1c00_0001),
                is_alliance: true,
                squadron_size: 12,
                ..Default::default()
            });
        world.fleets[attacker]
            .fighters
            .push(rebellion_core::world::FighterEntry {
                class: wing,
                count: 4,
                carrier: None,
                damage: None,
                ids: Vec::new(),
            });
        let mut tactical = TacticalState::default();
        begin_player_battle(
            &world,
            &TroopTransportState::default(),
            BattleEntry {
                system,
                attacker,
                defender,
                player_is_attacker: true,
                tick: 17,
                rng_seed: 0x1111_0005,
            },
            &mut tactical,
            &mut HashMap::new(),
            &mut MessageLog::default(),
            &mut GameMode::Galaxy,
        )
        .unwrap();
        let mut session = tactical.session.clone().unwrap();
        assert_eq!(session.fighters.len(), 4);
        // The first squadron was lost in the commanded battle, the third
        // has no craft left in the field.
        session.fighters[0].alive = false;
        session.fighters[2].squad_count = 0;
        let remainder = rebellion_data::player_battle::Remainder {
            result: rebellion_core::combat::SpaceCombatResult {
                attacker_fleet: attacker,
                defender_fleet: defender,
                system,
                winner: rebellion_core::combat::CombatSide::Attacker,
                ship_damage: Vec::new(),
                fighter_losses: Vec::new(),
                tick: 17,
            },
            ships: Vec::new(),
            squadrons: vec![(defender, wing, 9), (attacker, wing, 5)],
        };
        project_remainder(&mut session, &remainder);
        let fighters: Vec<(bool, u32)> = session
            .fighters
            .iter()
            .map(|fighter| (fighter.alive, fighter.squad_count))
            .collect();
        let full = fighters[0].1;
        assert!(full > 0);
        assert_eq!(fighters, [(false, full), (true, 5), (true, 0), (false, 0)]);
        assert_eq!(session.fighters[3].hull_current, 0.0);
        assert_eq!(session.fighters[3].shield, 0.0);
        assert_ne!(session.fighters[1].hull_current, 0.0);
    }

    #[test]
    fn the_winning_side_is_named_by_the_attacker_s_side() {
        assert_eq!(
            session_winner(Some(Faction::Alliance), true),
            CombatWinner::Attacker
        );
        assert_eq!(
            session_winner(Some(Faction::Empire), true),
            CombatWinner::Defender
        );
        assert_eq!(
            session_winner(Some(Faction::Alliance), false),
            CombatWinner::Defender
        );
        assert_eq!(
            session_winner(Some(Faction::Empire), false),
            CombatWinner::Attacker
        );
        assert_eq!(session_winner(None, true), CombatWinner::Draw);
    }

    #[test]
    fn every_fleet_at_the_system_fights_and_takes_its_own_result() {
        // FUN_0040c780 applies a battle's result to every fleet at the
        // system (FUN_004ffe70), so each fleet of both sides fights; the
        // headless campaign's resolve_system_space_combat does the same.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Corvette".into(),
            hull: 100,
            ..Default::default()
        });
        for fleet in [attacker, defender] {
            let is_alliance = world.fleets[fleet].is_alliance;
            world.fleets[fleet]
                .capital_ships
                .push(ShipInstance::new(class, 100, is_alliance));
        }
        let reserve = world.fleets.insert(world.fleets[attacker].clone());
        world.systems[system].fleets.push(reserve);
        let mut tactical = TacticalState::default();
        begin_player_battle(
            &world,
            &TroopTransportState::default(),
            BattleEntry {
                system,
                attacker,
                defender,
                player_is_attacker: true,
                tick: 17,
                rng_seed: 0x1111_0005,
            },
            &mut tactical,
            &mut HashMap::new(),
            &mut MessageLog::default(),
            &mut GameMode::Galaxy,
        )
        .unwrap();
        let mut session = tactical.session.clone().unwrap();
        let fleets: Vec<FleetKey> = session.ships.iter().map(|ship| ship.fleet).collect();
        assert_eq!(fleets, [attacker, reserve, defender]);

        // The reserve's ship is lost; the lead fleet's is hit.
        session.ships[1].alive = false;
        session.ships[1].hull_current = 0;
        session.ships[0].hull_current = 40;
        session.winner = Some(CombatWinner::Attacker);
        apply_results(&session, &mut world, &mut TroopTransportState::default());

        assert!(!world.fleets.contains_key(reserve));
        assert!(!world.systems[system].fleets.contains(&reserve));
        assert_eq!(world.fleets[attacker].capital_ships[0].hull_current, 40);
        assert_eq!(world.fleets[defender].capital_ships[0].hull_current, 100);
    }

    #[test]
    fn a_ship_that_escaped_the_battle_keeps_its_hull() {
        // FUN_005d14d0 step 5: a capital ship with a working hyperdrive
        // escapes (FUN_005af910, state 9); it is not destroyed, as in the
        // abstract battle (`AbstractBattle::retreat`).
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Corvette".into(),
            hull: 100,
            ..Default::default()
        });
        for fleet in [attacker, defender] {
            let is_alliance = world.fleets[fleet].is_alliance;
            world.fleets[fleet]
                .capital_ships
                .push(ShipInstance::new(class, 100, is_alliance));
        }
        let mut session =
            BattleSession::new(&world, system, attacker, defender, true, 23, 0x1111_0006);
        // The tactical battle's leave: off the field, no longer alive there.
        session.ships[0].hull_current = 80;
        session.ships[0].alive = false;
        session.ships[0].retreated = true;
        session.winner = Some(CombatWinner::Defender);

        apply_results(&session, &mut world, &mut TroopTransportState::default());

        assert!(world.fleets.contains_key(attacker));
        let ship = &world.fleets[attacker].capital_ships[0];
        assert!(ship.alive);
        assert_eq!(ship.hull_current, 80);
    }

    #[test]
    fn a_ship_lost_in_the_battle_sets_its_characters_adrift() {
        // FUN_0040cfc0 -> FUN_00501ae0 (reason 0xc) destroys the lost ship;
        // its GameObj_vt11c (FUN_004fb520) sets the characters aboard
        // Adrift (FUN_004ef2e0). The fleet keeps the other ship's.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Corvette".into(),
            hull: 100,
            ..Default::default()
        });
        world.fleets[attacker]
            .capital_ships
            .push(ShipInstance::new(class, 100, true));
        for _ in 0..2 {
            world.fleets[defender]
                .capital_ships
                .push(ShipInstance::new(class, 100, false));
        }
        world.number_ships();
        let ids: Vec<u64> = world.fleets[defender]
            .capital_ships
            .iter()
            .map(|ship| ship.id)
            .collect();
        let officers: Vec<_> = ids
            .iter()
            .map(|&ship| {
                let key = world.characters.insert(Character {
                    is_empire: true,
                    current_system: Some(system),
                    current_fleet: Some(defender),
                    ship: Some(ship),
                    ..Character::default()
                });
                world.fleets[defender].characters.push(key);
                key
            })
            .collect();
        let mut session =
            BattleSession::new(&world, system, attacker, defender, true, 23, 0x1111_0007);
        let lost = session
            .ships
            .iter_mut()
            .find(|ship| ship.fleet == defender && ship.fleet_ship_index == 0)
            .unwrap();
        lost.hull_current = 0;
        lost.alive = false;
        session.winner = Some(CombatWinner::Attacker);

        apply_results(&session, &mut world, &mut TroopTransportState::default());

        assert_eq!(world.fleets[defender].capital_ships.len(), 1);
        assert_eq!(world.fleets[defender].characters, [officers[1]]);
        let officer = &world.characters[officers[0]];
        assert!(officer.adrift);
        assert_eq!(
            (officer.current_fleet, officer.current_system),
            (None, Some(system))
        );
        assert!(!world.characters[officers[1]].adrift);
    }

    #[test]
    fn each_character_of_the_lost_ships_draws_its_own_injury() {
        // CapShip_vt11c's injury step (FUN_004ef640 -> FUN_0053ea00) for
        // three major officers of combat 0, three draws each: chance 100, injury rand(100) +
        // rand(GNPRTB 2570 (29)) + 1, at most 130. Each draws from the
        // battle's stream; a short or unscaled stream would give the
        // highest draws, 130.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Corvette".into(),
            hull: 100,
            ..Default::default()
        });
        world.fleets[attacker]
            .capital_ships
            .push(ShipInstance::new(class, 100, true));
        world.fleets[defender]
            .capital_ships
            .push(ShipInstance::new(class, 100, false));
        world.number_ships();
        let ship = world.fleets[defender].capital_ships[0].id;
        let officers: Vec<_> = (0..3)
            .map(|_| {
                let key = world.characters.insert(Character {
                    is_empire: true,
                    is_major: true,
                    current_system: Some(system),
                    current_fleet: Some(defender),
                    ship: Some(ship),
                    ..Character::default()
                });
                world.fleets[defender].characters.push(key);
                key
            })
            .collect();
        let mut session =
            BattleSession::new(&world, system, attacker, defender, true, 23, 0x1111_0008);
        let lost = session
            .ships
            .iter_mut()
            .find(|ship| ship.fleet == defender)
            .unwrap();
        lost.hull_current = 0;
        lost.alive = false;
        session.winner = Some(CombatWinner::Attacker);

        apply_results(&session, &mut world, &mut TroopTransportState::default());

        for officer in officers {
            let injury = world.characters[officer].injury;
            assert!((1..130).contains(&injury), "{injury}");
        }
    }

    #[test]
    fn a_squadron_back_from_a_battle_keeps_the_craft_it_lost() {
        // FUN_0040c780 -> FUN_0040d260: a surviving squadron's losses +0x60
        // are its size less its craft (the tactical object's hull over 8,
        // FUN_005b9c60); it keeps its own entry beside the whole ones.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let carrier = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Carrier".into(),
            hull: 100,
            fighter_capacity: 2,
            ..Default::default()
        });
        let wing = world
            .fighter_classes
            .insert(rebellion_core::world::FighterClass {
                dat_id: DatId::new(0x1c00_0001),
                is_alliance: true,
                squadron_size: 12,
                ..Default::default()
            });
        world.fleets[attacker]
            .capital_ships
            .push(ShipInstance::new(carrier, 100, true));
        world.fleets[defender]
            .capital_ships
            .push(ShipInstance::new(carrier, 100, false));
        world.number_ships();
        let id = world.fleets[attacker].capital_ships[0].id;
        world.fleets[attacker].fighters = vec![rebellion_core::world::FighterEntry {
            class: wing,
            count: 2,
            carrier: Some(id),
            damage: None,
            ids: Vec::new(),
        }];
        let mut session =
            BattleSession::new(&world, system, attacker, defender, true, 23, 0x1111_0009);
        let hit = session
            .fighters
            .iter()
            .position(|fighter| fighter.fleet == attacker)
            .unwrap();
        session.fighters[hit].hull_current = 7.0 * 8.0;
        session.fighters[hit].refresh_craft_count();
        assert_eq!(session.fighters[hit].squad_count, 7);
        session.winner = Some(CombatWinner::Attacker);

        apply_results(&session, &mut world, &mut TroopTransportState::default());

        let fighters = &world.fleets[attacker].fighters;
        assert_eq!(rebellion_core::squadrons::total(fighters), 2);
        assert!(fighters
            .iter()
            .any(|entry| entry.carrier == Some(id) && entry.damage.is_none() && entry.count == 1));
        assert!(fighters.iter().any(|entry| entry.carrier == Some(id)
            && entry.damage
                == Some(rebellion_core::world::SquadronDamage {
                    lost: 5,
                    repair: None
                })));
    }

    #[test]
    fn a_surviving_squadron_rides_on_its_carrier_and_a_lost_carriers_dies_inside_it() {
        // A0 VM 2026-10-28 (Battle at Mon Calamari): squadrons still in the
        // field at the end were back aboard the carriers they launched
        // from. A docked one rides on the carrier it docked on (+0x164,
        // FUN_005b8570); a lost carrier's hangar dies with it
        // (FUN_005b2d20 -> FUN_005b8d80). port: one it launched stays in
        // the fleet on no ship. The planet takes none.
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        let carrier = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Carrier".into(),
            hull: 100,
            fighter_capacity: 2,
            ..Default::default()
        });
        let wing = world
            .fighter_classes
            .insert(rebellion_core::world::FighterClass {
                dat_id: DatId::new(0x1c00_0001),
                is_alliance: true,
                squadron_size: 12,
                sub_light_engine: 10,
                ..Default::default()
            });
        let other = world
            .fighter_classes
            .insert(rebellion_core::world::FighterClass {
                dat_id: DatId::new(0x1c00_0002),
                is_alliance: true,
                squadron_size: 12,
                sub_light_engine: 10,
                ..Default::default()
            });
        for _ in 0..2 {
            world.fleets[attacker]
                .capital_ships
                .push(ShipInstance::new(carrier, 100, true));
        }
        world.fleets[defender]
            .capital_ships
            .push(ShipInstance::new(carrier, 100, false));
        world.number_ships();
        let id = world.fleets[attacker].capital_ships[0].id;
        let kept = world.fleets[attacker].capital_ships[1].id;
        for (class, count, carrier) in [(wing, 2, id), (other, 1, id), (wing, 1, kept)] {
            world.fleets[attacker]
                .fighters
                .push(rebellion_core::world::FighterEntry {
                    class,
                    count,
                    carrier: Some(carrier),
                    damage: None,
                    ids: Vec::new(),
                });
        }
        let mut session =
            BattleSession::new(&world, system, attacker, defender, true, 23, 0x1111_0009);
        let ours: Vec<usize> = (0..session.fighters.len())
            .filter(|&index| session.fighters[index].fleet == attacker)
            .collect();
        assert_eq!(ours.len(), 4);
        // All start in their hangars (no hyperdrive); one of the lost
        // carrier's launches.
        assert!(ours.iter().all(|&index| session.fighters[index].in_hangar));
        let out = ours[1];
        session.fighters[out].in_hangar = false;
        session.fighters[out].alive = true;
        // The lost carrier's other squadron docked on the surviving one.
        let kept_index = session
            .ships
            .iter()
            .position(|ship| ship.fleet == attacker && ship.fleet_ship_index == 1)
            .unwrap();
        let returning = ours[3];
        session.fighters[returning].in_hangar = false;
        session.fighters[returning].alive = true;
        let docked = ours[2];
        session.fighters[docked].in_hangar = false;
        session.fighters[docked].recovery_state =
            rebellion_core::tactical::TacticalFighterRecoveryState::Recovered;
        session.fighters[docked].recovery_target = Some(kept_index);
        let lost = session
            .ships
            .iter_mut()
            .find(|ship| ship.fleet == attacker && ship.fleet_ship_index == 0)
            .unwrap();
        lost.hull_current = 0;
        lost.alive = false;
        session.winner = Some(CombatWinner::Defender);

        apply_results(&session, &mut world, &mut TroopTransportState::default());

        // The surviving carrier holds its own squadron, back from the
        // field, and the one that docked on it; the lost carrier's hangar
        // squadron died with it; its launched one is in the fleet on no
        // ship, as the carrier it would seat on is full.
        let fleet = &world.fleets[attacker];
        assert_eq!(rebellion_core::squadrons::total(&fleet.fighters), 3);
        assert_eq!(rebellion_core::squadrons::aboard(&fleet.fighters, kept), 2);
        assert!(fleet
            .fighters
            .iter()
            .any(|entry| entry.class == other && entry.carrier == Some(kept)));
        assert!(fleet
            .fighters
            .iter()
            .any(|entry| entry.class == wing && entry.carrier.is_none() && entry.count == 1));
        assert!(world.systems[system].fighters.is_empty());
    }

    #[test]
    fn invalid_entry_does_not_mutate_battle_state() {
        let (world, system, attacker, _defender) = opposing_empty_fleets();
        let mut tactical = TacticalState::default();
        let mut cooldowns = HashMap::new();
        let mut messages = MessageLog::default();
        let mut mode = GameMode::Galaxy;
        let result = begin_player_battle(
            &world,
            &TroopTransportState::default(),
            BattleEntry {
                system,
                attacker,
                defender: attacker,
                player_is_attacker: true,
                tick: 17,
                rng_seed: 0x1111_0002,
            },
            &mut tactical,
            &mut cooldowns,
            &mut messages,
            &mut mode,
        );
        assert_eq!(result, Err(BattleEntryError::SameFleet));
        assert_eq!(mode, GameMode::Galaxy);
        assert!(tactical.session.is_none());
        assert!(cooldowns.is_empty());
    }

    #[test]
    fn entry_rejects_two_death_stars_without_mutating_battle_state() {
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        world.fleets[attacker].has_death_star = true;
        world.fleets[defender].has_death_star = true;
        let mut tactical = TacticalState::default();
        let mut cooldowns = HashMap::new();
        let mut messages = MessageLog::default();
        let mut mode = GameMode::Galaxy;

        let result = begin_player_battle(
            &world,
            &TroopTransportState::default(),
            BattleEntry {
                system,
                attacker,
                defender,
                player_is_attacker: true,
                tick: 17,
                rng_seed: 0x1111_0003,
            },
            &mut tactical,
            &mut cooldowns,
            &mut messages,
            &mut mode,
        );

        assert_eq!(result, Err(BattleEntryError::MultipleDeathStars));
        assert_eq!(mode, GameMode::Galaxy);
        assert!(tactical.session.is_none());
        assert!(cooldowns.is_empty());
    }

    #[test]
    fn destroyed_losing_fleet_sets_its_officers_adrift_and_clears_fleet_assignment() {
        let (mut world, system, attacker, defender) = opposing_empty_fleets();
        world.fleets[attacker].has_death_star = true;
        let captive = world.characters.insert(Character {
            name: "Defeated Officer".into(),
            is_empire: true,
            current_system: Some(system),
            current_fleet: Some(defender),
            ..Character::default()
        });
        world.fleets[defender].characters.push(captive);
        let mut session =
            BattleSession::new(&world, system, attacker, defender, true, 23, 0x1111_0004);
        session.winner = Some(CombatWinner::Attacker);

        let before = persistence_snapshot(&session, &world);
        assert!(before.attacker_present);
        assert!(before.defender_present);
        assert!(before.attacker_has_death_star);

        apply_results(&session, &mut world, &mut TroopTransportState::default());

        let after = persistence_snapshot(&session, &world);
        assert!(after.attacker_present);
        assert!(!after.defender_present);
        assert!(after.attacker_has_death_star);

        assert!(world.fleets.contains_key(attacker));
        assert!(!world.fleets.contains_key(defender));
        // FUN_00556710 -> FUN_004ef2e0: adrift, not captive (the capture
        // this test once asserted had no source; mission-lifecycle.md,
        // "Adrift and the abodes").
        let officer = &world.characters[captive];
        assert!(officer.adrift && !officer.is_captive);
        assert_eq!(officer.captured_by, None);
        assert_eq!(officer.current_system, Some(system));
        assert_eq!(officer.current_fleet, None);
    }
}
