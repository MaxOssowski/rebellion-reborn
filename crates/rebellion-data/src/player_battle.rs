//! The player's answer to a battle the app took (the Battle Alert's
//! Simulate Results, 0x65, or Retreat, 0x67): the abstract battle and its
//! aftermath, shared by the app and the session replay
//! (`docs/plans/2026-11-24-player-orders-in-replay.md`, stage 5), and the
//! outcome of the battle the player commanded (Take Command, stage 6).

use rand::Rng;
use rebellion_core::ai::AIState;
use rebellion_core::blockade::{BlockadeState, BlockadeSystem};
use rebellion_core::combat::{CombatSide, SpaceCombatResult};
use rebellion_core::dat::Faction;
use rebellion_core::ids::{FleetKey, SystemKey};
use rebellion_core::movement::MovementState;
use rebellion_core::squadrons::{self, Sortie};
use rebellion_core::troop_transport::TroopTransportState;
use rebellion_core::world::{FighterEntry, GameWorld, SquadronDamage};
use serde::{Deserialize, Serialize};

/// A battle the app took for the player, waiting for the answer.
#[derive(Debug, Clone)]
pub struct PendingBattle {
    pub system: SystemKey,
    pub attacker_fleet: FleetKey,
    pub defender_fleet: FleetKey,
    /// The day the battle began.
    pub start_tick: u64,
    /// The planet squadrons that took off for it (`squadrons::scramble`).
    pub sorties: Vec<Sortie>,
}

/// The states the answer changes or reads.
pub struct BattleStates<'a> {
    pub ai: &'a AIState,
    pub ai2: Option<&'a AIState>,
    pub movement: &'a mut MovementState,
    pub troop_transport: &'a mut TroopTransportState,
    pub blockade: &'a mut BlockadeState,
    /// The day of the answer.
    pub tick: u64,
}

/// The side that won, from the battle's winner and its attacker's side
/// (FUN_00517270 -> FUN_00560d00 credit the winner).
#[must_use]
pub fn battle_winner(winner: CombatSide, attacker_is_alliance: Option<bool>) -> Option<Faction> {
    let attacker = attacker_is_alliance?;
    match winner {
        CombatSide::Attacker => Some(Faction::of_alliance(attacker)),
        CombatSide::Defender => Some(Faction::of_alliance(!attacker)),
        CombatSide::Draw => None,
    }
}

/// Resolve the taken battle as the abstract battle (FUN_004362b0 answer
/// 1, state 8): 256 rolls from `rng` (the save's `sim_rng`), the AI side's
/// retreat order (FUN_00485d50) and the player's, every fleet of both
/// sides (FUN_0040c780), the losses, the sorties' return, the winner's
/// loyalty shift, the loser's withdrawal (FUN_00516ef0) and the blockade's
/// change (FUN_0050a0b0 -> FUN_00510b80).
pub fn resolve_player_battle(
    world: &mut GameWorld,
    states: BattleStates<'_>,
    battle: &PendingBattle,
    player_is_alliance: bool,
    player_retreats: bool,
    rng: &mut impl Rng,
) -> SpaceCombatResult {
    let battle_before = rebellion_core::loyalty::battle_watch(world, battle.system);
    let attacker_is_alliance = world
        .fleets
        .get(battle.attacker_fleet)
        .map(|fleet| fleet.is_alliance);
    let combat_rolls: Vec<f64> = (0..256).map(|_| rng.gen::<f64>()).collect();
    let ais: Vec<&AIState> = std::iter::once(states.ai).chain(states.ai2).collect();
    let mut retreat_allowed = rebellion_core::ai_strategy::retreat_orders(
        &ais,
        world,
        states.movement,
        states.troop_transport,
        battle.system,
    );
    retreat_allowed[usize::from(!player_is_alliance)] = player_retreats;
    let (space_result, _) = rebellion_core::abstract_battle::resolve_space_battle(
        world,
        battle.system,
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, battle.attacker_fleet),
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, battle.defender_fleet),
        rebellion_core::abstract_battle::abstract_seed(&combat_rolls),
        battle.start_tick,
        retreat_allowed,
    );
    // The abstract battle's seed takes the first roll; the lost ships'
    // passengers draw their injuries from the rest.
    crate::integrator::apply_space_combat_result_inner(
        &space_result,
        world,
        combat_rolls.get(1..).unwrap_or_default(),
    );
    squadrons::recover(world, &battle.sorties);
    let winner = battle_winner(space_result.winner, attacker_is_alliance);
    rebellion_core::loyalty::settle_battle(world, battle_before, battle.system, winner);
    let withdrawals = rebellion_core::abstract_battle::withdraw_loser(
        world,
        states.movement,
        &mut states.troop_transport.squadrons,
        battle.system,
        winner,
        states.tick,
    );
    BlockadeSystem::after_withdrawal(states.blockade, world, battle.system, &withdrawals);
    states.troop_transport.destroy_untransportable_cargo(world);
    space_result
}

/// What the tactical battle the player commanded left behind, as
/// `FUN_0040c780` commits it to the galaxy. The tactical engine's course
/// depends on the player's clicks frame by frame, so a replay applies this
/// instead of running it. Fleets are `F`: keys in the app, [`FleetName`]s
/// in a session log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TacticalOutcome<F = FleetName> {
    /// Every fleet that fought, in the commit's order: the two that named
    /// the battle, then each other fleet whose units took part.
    pub fleets: Vec<F>,
    /// The side of the battle's attacker.
    pub attacker_is_alliance: bool,
    /// The battle's ships, in the session's order.
    pub ships: Vec<TacticalShip<F>>,
    /// The battle's squadrons, in the session's order.
    pub squadrons: Vec<TacticalSquadron<F>>,
    pub death_star: Option<DeathStarFate>,
    /// `None` when the battle named no winner.
    pub winner: Option<CombatSide>,
    /// The battle's rand stream (`FUN_0061a310`) as it ended.
    pub rng_state: u32,
}

/// A ship by its fleet and its place in the fleet's roster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipPlace<F = FleetName> {
    pub fleet: F,
    pub place: usize,
}

/// One ship as the battle left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TacticalShip<F = FleetName> {
    pub ship: ShipPlace<F>,
    /// The hull, within 0 and the ship's maximum.
    pub hull: i32,
    /// The strategic hit counters (`FUN_0040cfc0`); `None` keeps the
    /// ship's own (a class the world does not know).
    pub hits: Option<u32>,
    pub alive: bool,
    /// It escaped the field (state 9, `FUN_005af910`).
    pub escaped: bool,
}

/// One squadron as the battle left it, by its fleet and its place in the
/// fleet's squadrons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TacticalSquadron<F = FleetName> {
    pub fleet: F,
    pub place: usize,
    /// The craft that came back.
    pub craft: u32,
    /// It docked (recovery state Recovered, `+0x170` 5).
    pub docked: bool,
    /// The ship it docked on, when it docked on one.
    pub dock: Option<ShipPlace<F>>,
    pub in_hangar: bool,
}

/// A fleet of the battle as the session log names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FleetName {
    /// By its creation serial ([`GameWorld::fleet_serial`]).
    Serial(u64),
    /// A group of a planet's squadrons made for the battle
    /// (`squadrons::scramble`), which has no serial, by its place among
    /// the battle's sorties.
    Sortie(usize),
}

/// The Death Star's fate in the battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathStarFate {
    pub is_attacker: bool,
    pub destroyed: bool,
}

impl<F: Copy> TacticalOutcome<F> {
    /// The same outcome with each fleet named by `name`; `None` when one
    /// has no name.
    pub fn map_fleets<G>(
        &self,
        mut name: impl FnMut(F) -> Option<G>,
    ) -> Option<TacticalOutcome<G>> {
        let mut place = |ship: ShipPlace<F>| {
            Some(ShipPlace {
                fleet: name(ship.fleet)?,
                place: ship.place,
            })
        };
        let ships = self
            .ships
            .iter()
            .map(|ship| {
                Some(TacticalShip {
                    ship: place(ship.ship)?,
                    hull: ship.hull,
                    hits: ship.hits,
                    alive: ship.alive,
                    escaped: ship.escaped,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let squadrons = self
            .squadrons
            .iter()
            .map(|squadron| {
                Some(TacticalSquadron {
                    fleet: place(ShipPlace {
                        fleet: squadron.fleet,
                        place: 0,
                    })?
                    .fleet,
                    place: squadron.place,
                    craft: squadron.craft,
                    docked: squadron.docked,
                    dock: match squadron.dock {
                        Some(dock) => Some(place(dock)?),
                        None => None,
                    },
                    in_hangar: squadron.in_hangar,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let fleets = self
            .fleets
            .iter()
            .map(|&fleet| place(ShipPlace { fleet, place: 0 }).map(|named| named.fleet))
            .collect::<Option<Vec<_>>>()?;
        Some(TacticalOutcome {
            fleets,
            attacker_is_alliance: self.attacker_is_alliance,
            ships,
            squadrons,
            death_star: self.death_star,
            winner: self.winner,
            rng_state: self.rng_state,
        })
    }
}

impl TacticalOutcome<FleetKey> {
    /// The outcome with each fleet named for the session log: by its
    /// creation serial, or a sortie's group by its place among `sorties`;
    /// `None` when a fleet has neither.
    #[must_use]
    pub fn by_name(&self, world: &GameWorld, sorties: &[Sortie]) -> Option<TacticalOutcome> {
        self.map_fleets(|fleet| match world.fleet_serial(fleet) {
            0 => sorties
                .iter()
                .position(|sortie| sortie.fleet == fleet)
                .map(FleetName::Sortie),
            serial => Some(FleetName::Serial(serial)),
        })
    }
}

impl TacticalOutcome {
    /// The outcome with each fleet by its key in `world`, a sortie's group
    /// by `sorties`; `None` when a name finds no fleet.
    #[must_use]
    pub fn by_key(
        &self,
        world: &GameWorld,
        sorties: &[Sortie],
    ) -> Option<TacticalOutcome<FleetKey>> {
        self.map_fleets(|name| match name {
            FleetName::Serial(serial) => world
                .fleets
                .keys()
                .find(|&fleet| world.fleet_serial(fleet) == serial),
            FleetName::Sortie(place) => sorties.get(place).map(|sortie| sortie.fleet),
        })
    }
}

/// Commit the commanded battle's `outcome` to the galaxy, then its
/// aftermath as after the abstract battle: the sorties' return, the loser's
/// withdrawal (FUN_00516ef0, state 9 follows the tactical battle too) and
/// the blockade's change (FUN_0050a0b0 -> FUN_00510b80). Returns the
/// winning side.
pub fn apply_tactical_outcome(
    world: &mut GameWorld,
    states: BattleStates<'_>,
    battle: &PendingBattle,
    outcome: &TacticalOutcome<FleetKey>,
) -> Option<Faction> {
    apply_tactical_losses(world, states.troop_transport, battle, outcome);
    squadrons::recover(world, &battle.sorties);
    let winner = outcome
        .winner
        .and_then(|winner| battle_winner(winner, Some(outcome.attacker_is_alliance)));
    let withdrawals = rebellion_core::abstract_battle::withdraw_loser(
        world,
        states.movement,
        &mut states.troop_transport.squadrons,
        battle.system,
        winner,
        states.tick,
    );
    BlockadeSystem::after_withdrawal(states.blockade, world, battle.system, &withdrawals);
    winner
}

/// `FUN_0040c780`'s commit of the commanded battle: each fleet's ships
/// (hull, hit counters, alive) and the Death Star, the squadrons
/// ([`commit_squadrons`]), the lost ships' passengers and their injuries,
/// the cargo no ship can carry, and the winner's loyalty shift.
pub fn apply_tactical_losses(
    world: &mut GameWorld,
    troop_transport: &mut TroopTransportState,
    battle: &PendingBattle,
    outcome: &TacticalOutcome<FleetKey>,
) {
    let battle_before = rebellion_core::loyalty::battle_watch(world, battle.system);
    let attacker_is_alliance = world
        .fleets
        .get(battle.attacker_fleet)
        .map(|fleet| fleet.is_alliance);
    for &fleet_key in &outcome.fleets {
        let is_attacker = world
            .fleets
            .get(fleet_key)
            .is_some_and(|fleet| fleet.is_alliance == outcome.attacker_is_alliance);
        let Some(fleet) = world.fleets.get_mut(fleet_key) else {
            continue;
        };
        if fleet.has_death_star {
            fleet.has_death_star = outcome.death_star.is_some_and(|death_star| {
                death_star.is_attacker == is_attacker && !death_star.destroyed
            });
        }
        for (roster_index, ship_inst) in fleet.capital_ships.iter_mut().enumerate() {
            if !ship_inst.alive {
                continue;
            }
            if let Some(result) = outcome
                .ships
                .iter()
                .find(|ship| ship.ship.fleet == fleet_key && ship.ship.place == roster_index)
            {
                ship_inst.hull_current = result.hull;
                // FUN_0040cfc0: the hit counters come back with the hull.
                if let Some(hits) = result.hits {
                    ship_inst.subsystem_hits = hits;
                }
                // A ship that escaped (state 9, FUN_005af910) left the
                // field but is not destroyed.
                ship_inst.alive = (result.alive || result.escaped) && ship_inst.hull_current > 0;
                if !ship_inst.alive {
                    ship_inst.hull_current = 0;
                }
            }
        }
    }
    commit_squadrons(world, outcome);
    let mut stranded = Vec::new();
    for &fleet_key in &outcome.fleets {
        // FUN_0040cfc0 -> FUN_00501ae0 (reason 0xc): each lost ship's
        // characters go adrift, then the ship leaves its fleet.
        stranded.extend(rebellion_core::missions::strand_lost_ships_passengers(
            world, fleet_key,
        ));
        if let Some(fleet) = world.fleets.get_mut(fleet_key) {
            fleet.capital_ships.retain(|ship| ship.alive);
        }
        let is_empty = world
            .fleets
            .get(fleet_key)
            .is_none_or(rebellion_core::world::Fleet::is_empty);
        if is_empty {
            // FUN_00556710 -> FUN_004ef2e0: the destroyed fleet's characters
            // go adrift where it stood (`missions::cast_adrift`).
            rebellion_core::missions::cast_adrift(world, fleet_key);
            if let Some(fleet) = world.fleets.get(fleet_key) {
                let location = fleet.location;
                if let Some(system) = world.systems.get_mut(location) {
                    system.fleets.retain(|&key| key != fleet_key);
                }
            }
            world.fleets.remove(fleet_key);
        }
    }
    // CapShip_vt11c's injury step for the characters the losses stranded:
    // at most four draws each (chance, two spreads, the death roll). port:
    // they continue the battle's rand stream (FUN_0061a310) as fractions.
    let mut rng = rebellion_core::tactical::OriginalTacticalRng::new(outcome.rng_state);
    let rolls: Vec<f64> = (0..4 * stranded.len())
        .map(|_| f64::from(rng.next_u15()) / 32_768.0)
        .collect();
    rebellion_core::missions::injure_passengers(world, &stranded, &rolls);
    troop_transport.destroy_untransportable_cargo(world);
    // FUN_00517270 -> FUN_00560d00: the winner's loyalty shift.
    let winner = outcome
        .winner
        .and_then(|winner| battle_winner(winner, attacker_is_alliance));
    rebellion_core::loyalty::settle_battle(world, battle_before, battle.system, winner);
}

/// `FUN_0040c780`'s commit of the squadrons: each one's count
/// (`FUN_0040d260`), then its parent (`FUN_0040d320`).
/// - A squadron docked on a carrier (`+0x170` 5) rides on it (`+0x164`,
///   set by the dock, `FUN_005b8570`).
/// - Any other survivor, in its hangar or still in the field, rides on the
///   carrier it launched from (`FUN_005b8c70`). A0 VM 2026-10-28, Battle at
///   Mon Calamari from the clean `resource turn 14` save: Red Group's seven
///   TIE squadrons flew around the Imperial Star Destroyer up to the last
///   frame, and afterwards six were aboard it and one aboard Victory
///   Destroyer 2, as before the battle (evidence
///   2026-10-28-squadron-parent-after-battle). The static reading of
///   `FUN_0040d320` would send them to the system; whatever docks them
///   first is not traced.
/// - A squadron whose carrier was lost dies with it when it was inside
///   (`FUN_005b2d20` -> `FUN_005b8d80`, the `GameObj_vt11c` cascade).
///   port: one in the field stays in its fleet on no ship, and
///   `number_ships` seats it; no clean run has shown this case.
/// - A planet's squadron (no carrier) stays in its sortie's fleet, and
///   `squadrons::recover` lands it again.
fn commit_squadrons(world: &mut GameWorld, outcome: &TacticalOutcome<FleetKey>) {
    let fought = &outcome.fleets;
    let classes: Vec<Vec<FighterEntry>> = fought
        .iter()
        .map(|&key| {
            world
                .fleets
                .get(key)
                .map(|fleet| fleet.fighters.clone())
                .unwrap_or_default()
        })
        .collect();
    for &key in fought {
        if let Some(fleet) = world.fleets.get_mut(key) {
            fleet.fighters.clear();
        }
    }
    let ship_id = |world: &GameWorld, ship: ShipPlace<FleetKey>| {
        let id = world
            .fleets
            .get(ship.fleet)?
            .capital_ships
            .get(ship.place)?
            .id;
        Some((ship.fleet, id))
    };
    for fighter in &outcome.squadrons {
        let Some(position) = fought.iter().position(|&key| key == fighter.fleet) else {
            continue;
        };
        let Some(source) = classes[position].get(fighter.place) else {
            continue;
        };
        let (class, launched_from) = (source.class, source.carrier);
        if fighter.craft == 0 {
            continue;
        }
        // FUN_0040d260: its losses (+0x60) are its size less the craft that
        // came back; a squadron already damaged keeps its repair timer.
        let size = world
            .fighter_classes
            .get(class)
            .map_or(0, |value| value.squadron_size);
        let damage = (fighter.craft < size).then(|| SquadronDamage {
            lost: size - fighter.craft,
            repair: source.damage.and_then(|damage| damage.repair),
        });
        let returning = |carrier| FighterEntry {
            class,
            count: 1,
            carrier,
            damage,
        };
        let (fleet_key, carrier) = match fighter.dock.filter(|_| fighter.docked) {
            Some(dock) => match ship_id(world, dock) {
                Some((fleet, id)) => (fleet, Some(id)),
                None => continue,
            },
            None => (fighter.fleet, launched_from),
        };
        let Some(fleet) = world.fleets.get_mut(fleet_key) else {
            continue;
        };
        let alive = |id: u64| {
            fleet
                .capital_ships
                .iter()
                .any(|ship| ship.id == id && ship.alive)
        };
        match carrier {
            Some(id) if alive(id) => {
                squadrons::put_entry(&mut fleet.fighters, returning(Some(id)));
            }
            Some(_) if fighter.docked || fighter.in_hangar => {}
            _ => squadrons::put_entry(&mut fleet.fighters, returning(None)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome_of(fleets: Vec<FleetKey>) -> TacticalOutcome<FleetKey> {
        TacticalOutcome {
            ships: vec![TacticalShip {
                ship: ShipPlace {
                    fleet: fleets[0],
                    place: 1,
                },
                hull: 5,
                hits: Some(2),
                alive: true,
                escaped: false,
            }],
            squadrons: vec![TacticalSquadron {
                fleet: fleets[1],
                place: 0,
                craft: 3,
                docked: true,
                dock: Some(ShipPlace {
                    fleet: fleets[0],
                    place: 1,
                }),
                in_hangar: false,
            }],
            fleets,
            attacker_is_alliance: true,
            death_star: None,
            winner: Some(CombatSide::Attacker),
            rng_state: 9,
        }
    }

    #[test]
    fn a_sortie_s_group_is_named_by_its_place_among_the_sorties() {
        // port: the session log's names. A group of a planet's squadrons
        // made for the battle (squadrons::scramble) has no creation serial.
        let mut world = GameWorld::default();
        let serialed = world.insert_fleet(rebellion_core::world::Fleet::default());
        let other = world.insert_fleet(rebellion_core::world::Fleet::default());
        let group = world.fleets.insert(rebellion_core::world::Fleet::default());
        let stray = world.fleets.insert(rebellion_core::world::Fleet::default());
        let sortie = |fleet| Sortie {
            system: SystemKey::default(),
            fleet,
            group: true,
            launched: Vec::new(),
        };
        let sorties = [sortie(other), sortie(group)];
        let outcome = outcome_of(vec![serialed, group]);
        let named = outcome
            .by_name(&world, &sorties)
            .expect("every fleet named");
        assert_eq!(
            named.fleets,
            [
                FleetName::Serial(world.fleet_serial(serialed)),
                FleetName::Sortie(1)
            ]
        );
        assert_eq!(named.squadrons[0].fleet, FleetName::Sortie(1));
        assert_eq!(
            named.ships[0].ship.fleet,
            FleetName::Serial(world.fleet_serial(serialed))
        );
        assert_eq!(named.by_key(&world, &sorties), Some(outcome));
        // A fleet with neither a serial nor a sortie has no name, and a
        // name that finds no fleet has no key.
        assert_eq!(
            outcome_of(vec![serialed, stray]).by_name(&world, &sorties),
            None
        );
        assert_eq!(named.by_key(&world, &sorties[..1]), None);
        let mut lost = named.clone();
        lost.fleets[0] = FleetName::Serial(99);
        assert_eq!(lost.by_key(&world, &sorties), None);
    }

    #[test]
    fn the_winner_is_the_attacker_s_side_or_the_other_and_no_one_in_a_draw() {
        // FUN_00517270: the attacker's side wins on Attacker.
        assert_eq!(
            battle_winner(CombatSide::Attacker, Some(true)),
            Some(Faction::Alliance)
        );
        assert_eq!(
            battle_winner(CombatSide::Attacker, Some(false)),
            Some(Faction::Empire)
        );
        assert_eq!(
            battle_winner(CombatSide::Defender, Some(true)),
            Some(Faction::Empire)
        );
        assert_eq!(
            battle_winner(CombatSide::Defender, Some(false)),
            Some(Faction::Alliance)
        );
        assert_eq!(battle_winner(CombatSide::Draw, Some(true)), None);
        assert_eq!(battle_winner(CombatSide::Attacker, None), None);
    }
}
