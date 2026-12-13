//! The player's answer to a battle the app took (the Battle Alert's
//! Simulate Results, 0x65, or Retreat, 0x67): the abstract battle and its
//! aftermath, shared by the app and the session replay
//! (`docs/plans/2026-11-24-player-orders-in-replay.md`, stage 5), and the
//! outcome of the battle the player commanded (Take Command, stage 6).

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
    /// The battle's rand seed, drawn by its day with the battle
    /// ([`rebellion_core::abstract_battle::abstract_seed`] of the day's
    /// combat rolls): the answer's battle (state 8, built after the answer)
    /// starts its rand stream there, as the day's untaken battles do.
    pub seed: u32,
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
/// 1, state 8, which builds the battle after the answer): from the seed
/// its day drew (`battle.seed`), the AI side's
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
) -> SpaceCombatResult {
    let ais: Vec<&AIState> = std::iter::once(states.ai).chain(states.ai2).collect();
    let mut retreat_allowed = rebellion_core::ai_strategy::retreat_orders(
        &ais,
        world,
        states.movement,
        states.troop_transport,
        battle.system,
    );
    retreat_allowed[usize::from(!player_is_alliance)] = player_retreats;
    let fought = rebellion_core::abstract_battle::fight_space_battle(
        world,
        battle.system,
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, battle.attacker_fleet),
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, battle.defender_fleet),
        battle.seed,
        battle.start_tick,
        retreat_allowed,
    );
    let space_result = fought.result(world);
    let outcome = abstract_outcome(&fought, world);
    commit_battle(world, states, battle, &outcome, player_is_alliance);
    space_result
}

/// The abstract battle's result as the commanded battle's
/// ([`battle_outcome`]): `FUN_0040c780` reads the same module result for
/// states `0x16` and `0x17`.
#[must_use]
pub fn abstract_outcome(
    fought: &rebellion_core::abstract_battle::FoughtBattle,
    world: &GameWorld,
) -> TacticalOutcome<FleetKey> {
    let winner = match fought.outcome.winner {
        rebellion_core::tactical::CombatWinner::Attacker => CombatSide::Attacker,
        rebellion_core::tactical::CombatWinner::Defender => CombatSide::Defender,
        rebellion_core::tactical::CombatWinner::Draw => CombatSide::Draw,
    };
    battle_outcome(&fought.session, world, Some(winner))
}

/// What a battle's session left behind, in the roster places
/// `FUN_0040c780` commits: every fleet that fought (the two that named the
/// battle, then each other fleet whose units took part), each ship's hull,
/// hit counters and fate, each squadron's craft and dock, the Death Star's
/// fate (destroyed, or its hull spent by the trench run, `FUN_005ba420`),
/// the winner and the battle's rand stream.
#[must_use]
pub fn battle_outcome(
    session: &rebellion_core::tactical::BattleSession,
    world: &GameWorld,
    winner: Option<CombatSide>,
) -> TacticalOutcome<FleetKey> {
    let mut fleets = vec![session.attacker_fleet, session.defender_fleet];
    for fleet in session
        .ships
        .iter()
        .map(|ship| ship.fleet)
        .chain(session.fighters.iter().map(|fighter| fighter.fleet))
    {
        if !fleets.contains(&fleet) {
            fleets.push(fleet);
        }
    }
    let ships = session
        .ships
        .iter()
        .map(|ship| TacticalShip {
            ship: ShipPlace {
                fleet: ship.fleet,
                place: ship.fleet_ship_index,
            },
            hull: ship.hull_current.clamp(0, ship.hull_max),
            hits: world
                .fleets
                .get(ship.fleet)
                .and_then(|fleet| fleet.capital_ships.get(ship.fleet_ship_index))
                .and_then(|inst| world.capital_ship_classes.get(inst.class))
                .map(|class| ship.strategic_hits(class)),
            alive: ship.alive,
            escaped: ship.retreated,
        })
        .collect();
    // A squadron docked on a ship the session does not list is left out,
    // as the commit passes it by.
    let squadrons = session
        .fighters
        .iter()
        .filter_map(|fighter| {
            let docked = fighter.recovery_state
                == rebellion_core::tactical::TacticalFighterRecoveryState::Recovered;
            let dock = match fighter.recovery_target.filter(|_| docked) {
                Some(index) => {
                    let ship = session.ships.get(index)?;
                    Some(ShipPlace {
                        fleet: ship.fleet,
                        place: ship.fleet_ship_index,
                    })
                }
                None => None,
            };
            Some(TacticalSquadron {
                fleet: fighter.fleet,
                place: fighter.fleet_fighter_index,
                craft: fighter.squad_count,
                docked,
                dock,
                in_hangar: fighter.in_hangar,
                nth: fighter.fleet_squadron_index as usize,
            })
        })
        .collect();
    TacticalOutcome {
        fleets,
        attacker_is_alliance: session.attacker_is_alliance,
        ships,
        squadrons,
        death_star: session.death_star.map(|death_star| DeathStarFate {
            is_attacker: death_star.is_attacker,
            destroyed: death_star.destroyed || death_star.hull <= 0.0,
        }),
        winner,
        rng_state: session.tactical_rng.state(),
    }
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
    /// Which of the entry's squadrons it is (the battle's
    /// `fleet_squadron_index`): it keeps that squadron's id
    /// ([`FighterEntry::ids`]). A session log from before it names none.
    #[serde(default)]
    pub nth: usize,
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
                    nth: squadron.nth,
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

/// Commit the commanded battle's `outcome` to the galaxy
/// ([`commit_battle`], the same for the abstract and the commanded battle),
/// then its aftermath, for the player of `player_is_alliance`'s side.
pub fn apply_tactical_outcome(
    world: &mut GameWorld,
    states: BattleStates<'_>,
    battle: &PendingBattle,
    outcome: &TacticalOutcome<FleetKey>,
    player_is_alliance: bool,
) -> BattleCommit {
    commit_battle(world, states, battle, outcome, player_is_alliance)
}

/// What a committed battle changed besides the losses.
#[derive(Debug, Clone, Default)]
pub struct BattleCommit {
    /// The side that won.
    pub winner: Option<Faction>,
    /// The winner's loyalty shift (`FUN_00560d00`).
    pub loyalty: Option<rebellion_core::loyalty::LoyaltyShift>,
    /// The loser's units sent away (`FUN_00516ef0`).
    pub withdrawals: Vec<rebellion_core::abstract_battle::Withdrawal>,
    /// The abstract battle that finished a commanded battle left without a
    /// winner (Simulate Remainder).
    pub remainder: Option<Remainder>,
}

/// The abstract battle that finished a commanded battle (`FUN_0040c780`
/// with no winner and word 6: state `0x16` back to 8).
#[derive(Debug, Clone)]
pub struct Remainder {
    /// Its report against the galaxy after the commanded battle's losses.
    pub result: SpaceCombatResult,
    /// Each ship as it left it, by its place before the commanded
    /// battle's losses (the place the commanded battle knew it by).
    pub ships: Vec<TacticalShip<FleetKey>>,
    /// Each squadron as it left it: its fleet, class and craft, in the
    /// battle's order.
    pub squadrons: Vec<(FleetKey, rebellion_core::ids::FighterKey, u32)>,
}

/// [`commit_losses`], then [`battle_aftermath`], then the cargo no ship
/// can carry any more.
///
/// An outcome with no winner is a commanded battle the player left to the
/// abstract battle (Simulate Remainder, command `0x7c` -> `FUN_005bf290`,
/// word 6). `FUN_0040c780` then stores no winner, commits the losses so
/// far and sends state `0x16` back to 8, which builds the abstract battle
/// from the fleets as they now stand; its result is committed, and state 9
/// follows once ([`Remainder`]).
pub fn commit_battle(
    world: &mut GameWorld,
    states: BattleStates<'_>,
    battle: &PendingBattle,
    outcome: &TacticalOutcome<FleetKey>,
    player_is_alliance: bool,
) -> BattleCommit {
    let before = rebellion_core::loyalty::battle_watch(world, battle.system);
    let retreat_allowed = outcome
        .winner
        .is_none()
        .then(|| remainder_retreat(world, &states, battle.system, player_is_alliance));
    let places = surviving_places(world, outcome);
    let rng_state = commit_losses(world, outcome);
    let mut remainder = None;
    let mut winner = outcome.winner;
    if let Some(retreat_allowed) = retreat_allowed {
        states.troop_transport.destroy_untransportable_cargo(world);
        let fought = fight_remainder(world, battle, outcome, rng_state, retreat_allowed);
        winner = Some(match fought {
            None => remainder_side_left(world, battle.system, outcome.attacker_is_alliance),
            Some(fought) => {
                let result = fought.result(world);
                let finished = abstract_outcome(&fought, world);
                let ships = finished
                    .ships
                    .iter()
                    .filter_map(|ship| {
                        let place = *places.get(&(ship.ship.fleet, ship.ship.place))?;
                        Some(TacticalShip {
                            ship: place,
                            ..*ship
                        })
                    })
                    .collect();
                let squadrons = fought
                    .session
                    .fighters
                    .iter()
                    .map(|fighter| (fighter.fleet, fighter.class_key, fighter.squad_count))
                    .collect();
                commit_losses(world, &finished);
                remainder = Some(Remainder {
                    result,
                    ships,
                    squadrons,
                });
                finished.winner.unwrap_or(CombatSide::Draw)
            }
        });
    }
    let winner =
        winner.and_then(|winner| battle_winner(winner, Some(outcome.attacker_is_alliance)));
    let mut commit = battle_aftermath(
        world,
        states.movement,
        states.troop_transport,
        states.blockade,
        (battle.system, &battle.sorties),
        winner,
        before,
        states.tick,
    );
    states.troop_transport.destroy_untransportable_cargo(world);
    commit.remainder = remainder;
    commit
}

/// The retreat words (Alliance, Empire) state 8 reads for the abstract
/// battle after a commanded one: the answers to the alert
/// (`FUN_004362b0`), the AI side's from the galaxy as it was then (no day
/// passes in a battle, so it is read before the losses), and the player's
/// Take Command, which clears its word (`+0x3c` 0).
fn remainder_retreat(
    world: &GameWorld,
    states: &BattleStates<'_>,
    system: SystemKey,
    player_is_alliance: bool,
) -> [bool; 2] {
    let ais: Vec<&AIState> = std::iter::once(states.ai).chain(states.ai2).collect();
    let mut orders = rebellion_core::ai_strategy::retreat_orders(
        &ais,
        world,
        states.movement,
        states.troop_transport,
        system,
    );
    orders[usize::from(!player_is_alliance)] = false;
    orders
}

/// The abstract battle state 8 builds again after a commanded battle with
/// no winner: every fleet of both sides still at the system, the first of
/// each side naming it (the battle's own two while they stand). port: its
/// rand stream continues the commanded battle's (`rng_state`, after the
/// injuries), the original's one `FUN_0061a310` stream. `None` when a side
/// has no fleet left.
fn fight_remainder(
    world: &GameWorld,
    battle: &PendingBattle,
    outcome: &TacticalOutcome<FleetKey>,
    rng_state: u32,
    retreat_allowed: [bool; 2],
) -> Option<rebellion_core::abstract_battle::FoughtBattle> {
    let lead = |named: FleetKey, is_alliance: bool| {
        let at_system = |key: FleetKey| {
            world.fleets.get(key).is_some_and(|fleet| {
                fleet.location == battle.system && fleet.is_alliance == is_alliance
            })
        };
        if at_system(named) {
            return Some(named);
        }
        world
            .systems
            .get(battle.system)?
            .fleets
            .iter()
            .copied()
            .find(|&key| at_system(key))
    };
    let attacker = lead(battle.attacker_fleet, outcome.attacker_is_alliance)?;
    let defender = lead(battle.defender_fleet, !outcome.attacker_is_alliance)?;
    Some(rebellion_core::abstract_battle::fight_space_battle(
        world,
        battle.system,
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, attacker),
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, defender),
        rng_state,
        battle.start_tick,
        retreat_allowed,
    ))
}

/// The winner when a side has no fleet left for the abstract battle:
/// the side that has one (`FUN_005ae9c0` beats a side with no active
/// unit, words 1 and 3), or neither.
fn remainder_side_left(
    world: &GameWorld,
    system: SystemKey,
    attacker_is_alliance: bool,
) -> CombatSide {
    let present = |is_alliance: bool| {
        world.systems.get(system).is_some_and(|value| {
            value.fleets.iter().any(|&key| {
                world
                    .fleets
                    .get(key)
                    .is_some_and(|fleet| fleet.is_alliance == is_alliance)
            })
        })
    };
    match (
        present(attacker_is_alliance),
        present(!attacker_is_alliance),
    ) {
        (true, false) => CombatSide::Attacker,
        (false, true) => CombatSide::Defender,
        _ => CombatSide::Draw,
    }
}

/// Where each ship the commit keeps will stand after it: its fleet and
/// roster place then, to the place it has now. [`commit_losses`] keeps a
/// ship alive with hull, or escaped with hull, and closes the roster's gaps.
fn surviving_places(
    world: &GameWorld,
    outcome: &TacticalOutcome<FleetKey>,
) -> std::collections::HashMap<(FleetKey, usize), ShipPlace<FleetKey>> {
    let mut places = std::collections::HashMap::new();
    for &fleet_key in &outcome.fleets {
        let Some(fleet) = world.fleets.get(fleet_key) else {
            continue;
        };
        let mut kept = 0;
        for (place, ship) in fleet.capital_ships.iter().enumerate() {
            let stays = ship.alive
                && outcome
                    .ships
                    .iter()
                    .find(|result| result.ship.fleet == fleet_key && result.ship.place == place)
                    .is_none_or(|result| (result.alive || result.escaped) && result.hull > 0);
            if stays {
                places.insert(
                    (fleet_key, kept),
                    ShipPlace {
                        fleet: fleet_key,
                        place,
                    },
                );
                kept += 1;
            }
        }
    }
    places
}

/// State 9 after a battle's losses: the sorties land back
/// (`squadrons::recover`), the winner's loyalty shift (`FUN_00517270` ->
/// `FUN_00560d00`, from the losses since `before`), the loser's withdrawal
/// (`FUN_00516ef0`) and the blockade's change (`FUN_0050a0b0` ->
/// `FUN_00510b80`). The headless day, Simulate Results and the commanded
/// battle all end here.
#[expect(
    clippy::too_many_arguments,
    reason = "The battle's place and sorties, its winner, the losses' watch and the states it changes."
)]
pub fn battle_aftermath(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    blockade: &mut BlockadeState,
    (system, sorties): (SystemKey, &[Sortie]),
    winner: Option<Faction>,
    before: rebellion_core::loyalty::BattleWatch,
    tick: u64,
) -> BattleCommit {
    squadrons::recover(world, sorties);
    let loyalty = rebellion_core::loyalty::settle_battle(world, before, system, winner);
    let withdrawals = rebellion_core::abstract_battle::withdraw_loser(
        world,
        movement,
        &mut troop_transport.squadrons,
        system,
        winner,
        tick,
    );
    BlockadeSystem::after_withdrawal(blockade, world, system, &withdrawals);
    BattleCommit {
        winner,
        loyalty,
        withdrawals,
        remainder: None,
    }
}

/// `FUN_0040c780`'s commit of a battle: each fleet's ships (hull, hit
/// counters, alive) and the Death Star, the squadrons
/// ([`commit_squadrons`]), and the lost ships' passengers and their
/// injuries, drawn from the battle's rand stream. Returns the stream's
/// state after the injuries.
pub fn commit_losses(world: &mut GameWorld, outcome: &TacticalOutcome<FleetKey>) -> u32 {
    // CapShip_vt11c's injury step for the characters the losses strand: at
    // most four draws each (chance, two spreads, the death roll). port: they
    // continue the battle's rand stream (FUN_0061a310) as fractions.
    let mut rng = rebellion_core::tactical::OriginalTacticalRng::new(outcome.rng_state);
    commit_losses_rolled(world, outcome, |count| {
        (0..4 * count)
            .map(|_| f64::from(rng.next_u15()) / 32_768.0)
            .collect()
    });
    rng.state()
}

/// [`commit_losses`] with the injury rolls `rolls` gives for that many
/// stranded characters.
fn commit_losses_rolled(
    world: &mut GameWorld,
    outcome: &TacticalOutcome<FleetKey>,
    rolls: impl FnOnce(usize) -> Vec<f64>,
) {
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
        // A fleet whose Death Star ship fell has no Death Star.
        let death_star_ships = |alive: bool| {
            fleet
                .capital_ships
                .iter()
                .filter(|ship| !alive || ship.alive)
                .filter(|ship| {
                    world
                        .capital_ship_classes
                        .get(ship.class)
                        .is_some_and(rebellion_core::world::CapitalShipClass::is_death_star)
                })
                .count()
        };
        if death_star_ships(false) > 0 && death_star_ships(true) == 0 {
            fleet.has_death_star = false;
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
    let rolls = rolls(stranded.len());
    rebellion_core::missions::injure_passengers(world, &stranded, &rolls);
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
        // The battle made one unit per squadron of the entry; the nth keeps
        // the nth id.
        let id = source.ids.get(fighter.nth).copied();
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
            ids: id.into_iter().collect(),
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
                nth: 0,
            }],
            fleets,
            attacker_is_alliance: true,
            death_star: None,
            winner: Some(CombatSide::Attacker),
            rng_state: 9,
        }
    }

    use rebellion_core::world::{CapitalShipClass, Character, Fleet, ShipInstance, System};

    fn battle_system(world: &mut GameWorld) -> SystemKey {
        world.systems.insert(System {
            dat_id: rebellion_core::ids::DatId::new(0x9000_0001),
            name: "Test System".into(),
            ..Default::default()
        })
    }

    fn ship_fleet(
        world: &mut GameWorld,
        system: SystemKey,
        is_alliance: bool,
        hull: i32,
    ) -> FleetKey {
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            is_alliance,
            is_empire: !is_alliance,
            hull: hull.cast_unsigned(),
            ..CapitalShipClass::default()
        });
        let fleet = world.fleets.insert(Fleet {
            location: system,
            capital_ships: vec![ShipInstance::new(class, hull, is_alliance)],
            is_alliance,
            ..Default::default()
        });
        world.systems[system].fleets.push(fleet);
        fleet
    }

    fn outcome(fleets: Vec<FleetKey>) -> TacticalOutcome<FleetKey> {
        TacticalOutcome {
            fleets,
            attacker_is_alliance: true,
            ships: Vec::new(),
            squadrons: Vec::new(),
            death_star: None,
            winner: Some(CombatSide::Attacker),
            rng_state: 1,
        }
    }

    fn ship(fleet: FleetKey, place: usize, hull: i32, hits: Option<u32>) -> TacticalShip<FleetKey> {
        TacticalShip {
            ship: ShipPlace { fleet, place },
            hull,
            hits,
            alive: hull > 0,
            escaped: false,
        }
    }

    fn squadron(fleet: FleetKey, craft: u32) -> TacticalSquadron<FleetKey> {
        TacticalSquadron {
            fleet,
            place: 0,
            craft,
            docked: false,
            dock: None,
            in_hangar: false,
            nth: 0,
        }
    }

    fn wing(world: &mut GameWorld, count: u32) -> Fleet {
        let class = world
            .fighter_classes
            .insert(rebellion_core::world::FighterClass {
                is_alliance: true,
                squadron_size: 12,
                ..rebellion_core::world::FighterClass::default()
            });
        Fleet {
            fighters: vec![FighterEntry {
                class,
                count,
                carrier: None,
                damage: None,
                ids: Vec::new(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_battle_leaves_each_surviving_squadron_its_lost_craft() {
        // FUN_0040c780 -> FUN_0040d260: each squadron's losses (+0x60) are
        // its size less the craft that came back.
        let mut world = GameWorld::default();
        let fleet = Fleet {
            is_alliance: true,
            ..wing(&mut world, 3)
        };
        let fleet = world.fleets.insert(fleet);
        let mut result = outcome(vec![fleet]);
        result.squadrons = vec![squadron(fleet, 12), squadron(fleet, 9)];

        commit_losses(&mut world, &result);

        let fighters = &world.fleets[fleet].fighters;
        assert_eq!(squadrons::total(fighters), 2);
        assert_eq!((fighters[0].count, fighters[0].damage), (1, None));
        assert_eq!(
            fighters[1].damage,
            Some(SquadronDamage {
                lost: 3,
                repair: None
            })
        );
        assert_eq!(fighters[1].craft(12), 9);
    }

    #[test]
    fn a_surviving_squadron_keeps_its_own_id_and_a_lost_one_takes_its_id_away() {
        // FUN_0040c780 walks the squadron objects (FUN_0040d260 on each);
        // one with no craft back is destroyed (FUN_00503370), so its
        // object, and its id, are gone. The battle made one unit per
        // squadron (fleet_squadron_index), which `nth` names.
        let mut world = GameWorld::default();
        let fleet = Fleet {
            is_alliance: true,
            ..wing(&mut world, 3)
        };
        let fleet = world.fleets.insert(fleet);
        let ids = [0x1c00_0001, 0x1c00_0002, 0x1c00_0003].map(rebellion_core::ids::DatId::new);
        world.fleets[fleet].fighters[0].ids = ids.to_vec();
        let mut result = outcome(vec![fleet]);
        result.squadrons = vec![
            TacticalSquadron {
                nth: 0,
                ..squadron(fleet, 0)
            },
            TacticalSquadron {
                nth: 1,
                ..squadron(fleet, 12)
            },
            TacticalSquadron {
                nth: 2,
                ..squadron(fleet, 5)
            },
        ];

        commit_losses(&mut world, &result);

        let fighters = &world.fleets[fleet].fighters;
        let whole = fighters
            .iter()
            .find(|entry| entry.damage.is_none())
            .unwrap();
        let damaged = fighters
            .iter()
            .find(|entry| entry.damage.is_some())
            .unwrap();
        assert_eq!(whole.ids, vec![ids[1]]);
        assert_eq!(damaged.ids, vec![ids[2]]);
    }

    #[test]
    fn fighter_losses_update_rosters_and_set_the_defeated_fleets_officers_adrift() {
        let mut world = GameWorld::default();
        let attacker = Fleet {
            is_alliance: true,
            ..wing(&mut world, 4)
        };
        let attacker = world.fleets.insert(attacker);
        let defender = wing(&mut world, 3);
        let defender = world.fleets.insert(defender);
        let captive = world.characters.insert(Character {
            name: "Defeated Officer".into(),
            is_empire: true,
            current_fleet: Some(defender),
            ..Character::default()
        });
        world.fleets[defender].characters.push(captive);
        let mut result = outcome(vec![attacker, defender]);
        result.squadrons = vec![squadron(attacker, 12), squadron(attacker, 12)];

        commit_losses(&mut world, &result);

        assert_eq!(world.fleets[attacker].fighters[0].count, 2);
        assert!(!world.fleets.contains_key(defender));
        // FUN_00556710 -> FUN_004ef2e0: the officer of the destroyed fleet
        // goes adrift where it stood, not captive (the capture this test
        // once asserted had no source; mission-lifecycle.md, "Adrift").
        let officer = &world.characters[captive];
        assert!(officer.adrift && !officer.is_captive);
        assert_eq!(officer.captured_by, None);
        assert_eq!(
            (officer.current_fleet, officer.current_system),
            (None, Some(SystemKey::default()))
        );
    }

    #[test]
    fn a_destroyed_fleets_officer_leaves_the_battle_on_an_adrift_order() {
        // FUN_00556710 -> FUN_004ef2e0 sets the officer adrift where its
        // fleet was destroyed; the next mission step (FUN_0054c7d0 ->
        // FUN_00549230) sends it on an Adrift order 0x44000004 to the
        // nearest system of its side (FUN_00543040).
        use rebellion_core::missions::{MissionKind, MissionState, MissionSystem};
        use rebellion_core::world::ControlKind;
        let mut world = GameWorld::default();
        let battle = battle_system(&mut world);
        world.systems[battle].control = ControlKind::Controlled(Faction::Alliance);
        world.systems[battle].exploration_status = rebellion_core::dat::ExplorationStatus::Explored;
        world.systems[battle].is_populated = true;
        let mut home = world.systems[battle].clone();
        home.x = 100;
        home.control = ControlKind::Controlled(Faction::Empire);
        let home = world.systems.insert(home);
        let winner = Fleet {
            location: battle,
            is_alliance: true,
            ..wing(&mut world, 4)
        };
        let winner = world.fleets.insert(winner);
        let beaten = Fleet {
            location: battle,
            ..wing(&mut world, 3)
        };
        let beaten = world.fleets.insert(beaten);
        let officer = world.characters.insert(Character {
            name: "Officer".into(),
            is_empire: true,
            current_fleet: Some(beaten),
            current_system: Some(battle),
            ..Character::default()
        });
        world.fleets[beaten].characters.push(officer);
        let mut result = outcome(vec![winner, beaten]);
        result.squadrons = (0..4).map(|_| squadron(winner, 12)).collect();
        commit_losses(&mut world, &result);
        let mut missions = MissionState::new();

        let advance = MissionSystem::advance(
            &mut missions,
            &world,
            &rebellion_core::uprising::UprisingState::default(),
            &rebellion_core::research::ResearchState::default(),
            &[rebellion_core::tick::TickEvent { tick: 4 }],
            &[],
        );
        rebellion_core::missions::apply_advance_effects(&mut world, &advance.effects);

        let orders: Vec<_> = missions
            .missions()
            .iter()
            .map(|m| (m.kind, m.target_system))
            .collect();
        assert_eq!(orders, [(MissionKind::Adrift, home)]);
        let c = &world.characters[officer];
        assert!(c.on_mission && c.adrift && !c.is_captive);
    }

    // FUN_0040c780: a fleet whose Death Star ship fell has no Death Star,
    // also when the battle's Death Star object kept hull (the abstract
    // battle's fire destroys the ship, FUN_005af7a0, not the object).
    #[test]
    fn destroyed_death_star_clears_fleet_flag_while_escort_survives() {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let death_star_class = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: rebellion_core::ids::DatId::new(rebellion_core::world::DEATH_STAR_CLASS_ID),
            name: "Death Star".into(),
            is_empire: true,
            hull: 1_000,
            ..CapitalShipClass::default()
        });
        let escort_class = world.capital_ship_classes.insert(CapitalShipClass {
            name: "Escort".into(),
            is_empire: true,
            hull: 100,
            ..CapitalShipClass::default()
        });
        let defender = world.fleets.insert(Fleet {
            location: system,
            capital_ships: vec![
                ShipInstance::new(death_star_class, 1_000, false),
                ShipInstance::new(escort_class, 100, false),
            ],
            has_death_star: true,
            ..Default::default()
        });
        world.systems[system].fleets.push(defender);
        let mut result = outcome(vec![attacker, defender]);
        result.ships = vec![ship(defender, 0, 0, None), ship(defender, 1, 100, None)];
        result.death_star = Some(DeathStarFate {
            is_attacker: false,
            destroyed: false,
        });

        commit_losses(&mut world, &result);

        assert!(world.fleets.contains_key(defender));
        assert!(!world.fleets[defender].has_death_star);
        assert_eq!(world.fleets[defender].capital_ships.len(), 1);
        assert_eq!(world.fleets[defender].capital_ships[0].class, escort_class);
    }

    // FUN_0040cfc0 -> FUN_00501ae0 (reason 0xc) destroys a lost ship; its
    // GameObj_vt11c (FUN_004fb520) sets the characters aboard Adrift
    // (FUN_004ef2e0) where the fleet stands. The others stay aboard theirs.
    #[test]
    fn a_lost_ships_characters_go_adrift_and_the_fleet_keeps_the_rest() {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let defender = ship_fleet(&mut world, system, false, 100);
        let class = world.fleets[defender].capital_ships[0].class;
        world.fleets[defender]
            .capital_ships
            .push(ShipInstance::new(class, 100, false));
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
                    current_fleet: Some(defender),
                    current_system: Some(system),
                    ship: Some(ship),
                    ..Character::default()
                });
                world.fleets[defender].characters.push(key);
                key
            })
            .collect();
        let mut result = outcome(vec![attacker, defender]);
        result.ships = vec![ship(defender, 0, 0, None)];

        // The stranded officer's injury roll: chance 100, 50 + 15 + 1, and
        // a death roll of 89 that misses GNPRTB 2577 (25).
        commit_losses_rolled(&mut world, &result, |_| vec![0.0, 0.5, 0.5, 0.9]);

        assert_eq!(world.fleets[defender].capital_ships.len(), 1);
        assert_eq!(world.fleets[defender].characters, [officers[1]]);
        let lost = &world.characters[officers[0]];
        assert!(lost.adrift);
        assert_eq!(lost.injury, 66);
        assert!(!lost.is_killed);
        assert_eq!(world.characters[officers[1]].injury, 0);
        assert_eq!(
            (lost.current_fleet, lost.current_system),
            (None, Some(system))
        );
        assert!(!world.characters[officers[1]].adrift);
    }

    // FUN_0040cfc0: a surviving ship takes its hull and its +0x64 hit
    // counters back from the battle.
    #[test]
    fn a_battle_writes_back_a_ships_hit_counters() {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let fleet = ship_fleet(&mut world, system, true, 100);
        let mut result = outcome(vec![fleet]);
        result.ships = vec![ship(fleet, 0, 60, Some(0x0001_0203))];
        commit_losses(&mut world, &result);
        let ship = &world.fleets[fleet].capital_ships[0];
        assert_eq!(ship.hull_current, 60);
        assert_eq!(ship.subsystem_hits, 0x0001_0203);
    }

    /// An Alliance carrier with one squadron and an Imperial fleet with a
    /// Death Star at one system, and the battle's session over them.
    fn carrier_and_death_star() -> (
        GameWorld,
        FleetKey,
        FleetKey,
        rebellion_core::tactical::BattleSession,
    ) {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let alliance = ship_fleet(&mut world, system, true, 100);
        let carrier = world.fleets[alliance].capital_ships[0].class;
        world.capital_ship_classes[carrier].fighter_capacity = 2;
        let wing = wing(&mut world, 1).fighters;
        world.fleets[alliance].fighters = wing;
        let death_star = world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: rebellion_core::ids::DatId::new(rebellion_core::world::DEATH_STAR_CLASS_ID),
            is_empire: true,
            hull: 1_000,
            ..CapitalShipClass::default()
        });
        let empire = world.fleets.insert(Fleet {
            location: system,
            capital_ships: vec![ShipInstance::new(death_star, 1_000, false)],
            has_death_star: true,
            ..Default::default()
        });
        world.systems[system].fleets.push(empire);
        world.number_ships();
        let session = rebellion_core::tactical::BattleSession::new_for_fleets(
            &world,
            system,
            &[alliance],
            &[empire],
            true,
            1,
            7,
        )
        .session;
        (world, alliance, empire, session)
    }

    // FUN_0040c780 reads a squadron recovered on a ship (state +0x170 5)
    // as docked there; FUN_005ba420: a Death Star whose hull is spent (the
    // abstract trench run) or that the displayed battle destroyed is gone.
    #[test]
    fn the_outcome_reads_a_docked_squadron_and_the_death_star_s_fate() {
        use rebellion_core::tactical::TacticalFighterRecoveryState;
        let (world, alliance, _, mut session) = carrier_and_death_star();
        assert_eq!(session.fighters.len(), 1);
        session.fighters[0].recovery_state = TacticalFighterRecoveryState::Recovered;
        session.fighters[0].recovery_target = Some(0);
        let outcome = battle_outcome(&session, &world, None);
        assert!(outcome.squadrons[0].docked);
        assert_eq!(
            outcome.squadrons[0].dock,
            Some(ShipPlace {
                fleet: alliance,
                place: 0
            })
        );
        session.fighters[0].recovery_state = TacticalFighterRecoveryState::Docking;
        let outcome = battle_outcome(&session, &world, None);
        assert!(!outcome.squadrons[0].docked);
        assert_eq!(outcome.squadrons[0].dock, None);

        let fate = |session: &rebellion_core::tactical::BattleSession| {
            battle_outcome(session, &world, None)
                .death_star
                .map(|ds| ds.destroyed)
        };
        let ds = session
            .death_star
            .as_mut()
            .expect("the Imperial fleet's Death Star");
        ds.hull = 5.0;
        ds.destroyed = false;
        assert_eq!(fate(&session), Some(false));
        session.death_star.as_mut().unwrap().hull = 0.0;
        assert_eq!(fate(&session), Some(true));
        let ds = session.death_star.as_mut().unwrap();
        ds.hull = 5.0;
        ds.destroyed = true;
        assert_eq!(fate(&session), Some(true));
    }

    // port: the lost ships' passengers draw their injuries from the
    // battle's rand stream (FUN_0061a310) after the battle, as fractions of
    // its 15-bit draws, four for each character.
    #[test]
    fn the_injuries_continue_the_battle_s_rand_stream() {
        let fixture = || {
            let mut world = GameWorld::default();
            let system = battle_system(&mut world);
            let attacker = ship_fleet(&mut world, system, true, 100);
            let defender = ship_fleet(&mut world, system, false, 100);
            let class = world.fleets[defender].capital_ships[0].class;
            world.fleets[defender]
                .capital_ships
                .push(ShipInstance::new(class, 100, false));
            world.number_ships();
            let officers: Vec<_> = (0..2)
                .map(|place| {
                    let ship = world.fleets[defender].capital_ships[place].id;
                    let key = world.characters.insert(Character {
                        is_empire: true,
                        current_fleet: Some(defender),
                        current_system: Some(system),
                        ship: Some(ship),
                        ..Character::default()
                    });
                    world.fleets[defender].characters.push(key);
                    key
                })
                .collect();
            let mut result = outcome(vec![attacker, defender]);
            result.ships = vec![ship(defender, 0, 0, None), ship(defender, 1, 0, None)];
            result.rng_state = 0x1234;
            (world, officers, result)
        };
        let fates = |world: &GameWorld, officers: &[rebellion_core::ids::CharacterKey]| {
            officers
                .iter()
                .map(|&c| (world.characters[c].injury, world.characters[c].is_killed))
                .collect::<Vec<_>>()
        };
        let (mut drawn, officers, result) = fixture();
        commit_losses(&mut drawn, &result);
        let (mut rolled, _, _) = fixture();
        let mut rng = rebellion_core::tactical::OriginalTacticalRng::new(0x1234);
        let rolls: Vec<f64> = (0..8)
            .map(|_| f64::from(rng.next_u15()) / 32_768.0)
            .collect();
        commit_losses_rolled(&mut rolled, &result, |count| {
            assert_eq!(count, 2);
            rolls.clone()
        });
        assert_eq!(fates(&drawn, &officers), fates(&rolled, &officers));
        assert_ne!(fates(&drawn, &officers), [(0, false), (0, false)]);
    }

    // port: a fleet's Death Star flag with no Death Star ship is the
    // battle's separate Death Star object (fleet_join), which stays while
    // the battle leaves it whole.
    #[test]
    fn a_death_star_flag_without_its_ship_stays_while_the_battle_spares_it() {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let defender = ship_fleet(&mut world, system, false, 100);
        world.fleets[defender].has_death_star = true;
        let mut result = outcome(vec![attacker, defender]);
        result.death_star = Some(DeathStarFate {
            is_attacker: false,
            destroyed: false,
        });

        commit_losses(&mut world, &result);

        assert!(world.fleets[defender].has_death_star);
    }

    fn states<'a>(
        ai: &'a AIState,
        movement: &'a mut MovementState,
        troop_transport: &'a mut TroopTransportState,
        blockade: &'a mut BlockadeState,
    ) -> BattleStates<'a> {
        BattleStates {
            ai,
            ai2: None,
            movement,
            troop_transport,
            blockade,
            tick: 3,
        }
    }

    // State 9 after the commit (FUN_00516ef0, FUN_00517270): the battle's
    // winner, the attacker's side when the result names the attacker.
    #[test]
    fn a_committed_battle_names_its_winner() {
        let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
        let (mut movement, mut transport, mut blockade) = (
            MovementState::new(),
            TroopTransportState::default(),
            BlockadeState::default(),
        );
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let defender = ship_fleet(&mut world, system, false, 100);
        let battle = PendingBattle {
            system,
            attacker_fleet: attacker,
            defender_fleet: defender,
            start_tick: 1,
            sorties: Vec::new(),
            seed: 0,
        };
        let mut result = outcome(vec![attacker, defender]);
        result.ships = vec![ship(defender, 0, 0, None)];
        let mut copy = world.clone();

        let commit = commit_battle(
            &mut world,
            states(&ai, &mut movement, &mut transport, &mut blockade),
            &battle,
            &result,
            true,
        );
        assert_eq!(commit.winner, Some(Faction::Alliance));
        assert!(!world.fleets.contains_key(defender));
        assert_eq!(
            apply_tactical_outcome(
                &mut copy,
                states(&ai, &mut movement, &mut transport, &mut blockade),
                &battle,
                &result,
                true,
            )
            .winner,
            Some(Faction::Alliance)
        );
    }

    // FUN_004362b0: the player's answer gives the player's side its retreat
    // order (the commander's +0x80, FUN_005afb30); a side outmatched below
    // a third of the enemy's strength with a working hyperdrive leaves
    // (FUN_005d19a0, FUN_005d0f50), its ships escaping (state 9).
    #[test]
    fn the_player_s_retreat_lets_the_player_s_side_escape() {
        let fight = |retreats: bool| {
            let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
            let (mut movement, mut transport, mut blockade) = (
                MovementState::new(),
                TroopTransportState::default(),
                BlockadeState::default(),
            );
            let mut world = GameWorld::default();
            let system = battle_system(&mut world);
            let armed = |world: &mut GameWorld, is_alliance: bool, hull: u32, attack: u32| {
                let class = world.capital_ship_classes.insert(CapitalShipClass {
                    is_alliance,
                    is_empire: !is_alliance,
                    hull,
                    turbolaser_fore: attack,
                    weapon_recharge_rate: attack,
                    hyperdrive: 1,
                    sub_light_engine: 1,
                    ..CapitalShipClass::default()
                });
                let fleet = world.fleets.insert(Fleet {
                    location: system,
                    capital_ships: vec![ShipInstance::new(class, hull.cast_signed(), is_alliance)],
                    is_alliance,
                    ..Default::default()
                });
                world.systems[system].fleets.push(fleet);
                fleet
            };
            let alliance = armed(&mut world, true, 400, 1);
            let empire = armed(&mut world, false, 2_000, 8);
            let battle = PendingBattle {
                system,
                attacker_fleet: alliance,
                defender_fleet: empire,
                start_tick: 1,
                sorties: Vec::new(),
                seed: 5,
            };
            let result = resolve_player_battle(
                &mut world,
                states(&ai, &mut movement, &mut transport, &mut blockade),
                &battle,
                true,
                retreats,
            );
            let alive = world
                .fleets
                .get(alliance)
                .is_some_and(|fleet| fleet.capital_ships.iter().any(|ship| ship.alive));
            (alive, result.winner)
        };

        // The Alliance leaves the field to the Empire; without the order
        // it fights on and is destroyed.
        assert_eq!(fight(true), (true, CombatSide::Defender));
        assert_eq!(fight(false), (false, CombatSide::Defender));
    }

    // FUN_0040a050 state 8 builds the battle after the Battle Alert's
    // answer (`ghidra/notes/battle-flow.md`), so Simulate Results fights
    // the battle its day drew: the seed the day's untaken battles start
    // their rand stream from (`abstract_seed` of the day's combat rolls).
    #[test]
    fn simulate_results_fights_the_battle_its_day_drew() {
        let fight = |seed: u32| {
            let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
            let (mut movement, mut transport, mut blockade) = (
                MovementState::new(),
                TroopTransportState::default(),
                BlockadeState::default(),
            );
            let mut world = GameWorld::default();
            let system = battle_system(&mut world);
            let armed = |world: &mut GameWorld, is_alliance: bool| {
                let class = world.capital_ship_classes.insert(CapitalShipClass {
                    is_alliance,
                    is_empire: !is_alliance,
                    hull: 900,
                    turbolaser_fore: 6,
                    weapon_recharge_rate: 6,
                    ..CapitalShipClass::default()
                });
                let fleet = world.fleets.insert(Fleet {
                    location: system,
                    capital_ships: (0..3)
                        .map(|_| ShipInstance::new(class, 900, is_alliance))
                        .collect(),
                    is_alliance,
                    ..Default::default()
                });
                world.systems[system].fleets.push(fleet);
                fleet
            };
            let alliance = armed(&mut world, true);
            let empire = armed(&mut world, false);
            let (untaken, _) = rebellion_core::abstract_battle::resolve_space_battle(
                &world,
                system,
                &[alliance],
                &[empire],
                seed,
                1,
                [false; 2],
            );
            let battle = PendingBattle {
                system,
                attacker_fleet: alliance,
                defender_fleet: empire,
                start_tick: 1,
                sorties: Vec::new(),
                seed,
            };
            let answered = resolve_player_battle(
                &mut world,
                states(&ai, &mut movement, &mut transport, &mut blockade),
                &battle,
                true,
                false,
            );
            (format!("{untaken:?}"), format!("{answered:?}"))
        };

        let (untaken, answered) = fight(0x1234_5678);
        assert_eq!(answered, untaken);
        // The seed decides the battle: another draw fights another one.
        assert_ne!(fight(0x0bad_cafe).0, untaken);
    }

    // Simulate Remainder (command 0x7c -> FUN_005bf290, word 6) leaves the
    // commanded battle without a winner: FUN_0040c780 commits its losses
    // and state 0x16 goes back to 8, the abstract battle from the fleets as
    // they now stand (ghidra/notes/battle-flow.md, "The winner").
    #[test]
    fn a_commanded_battle_left_without_a_winner_ends_as_the_abstract_battle() {
        let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
        let (mut movement, mut transport, mut blockade) = (
            MovementState::new(),
            TroopTransportState::default(),
            BlockadeState::default(),
        );
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let armed = |world: &mut GameWorld, is_alliance: bool| {
            let class = world.capital_ship_classes.insert(CapitalShipClass {
                is_alliance,
                is_empire: !is_alliance,
                hull: 900,
                turbolaser_fore: 6,
                weapon_recharge_rate: 6,
                ..CapitalShipClass::default()
            });
            let fleet = world.fleets.insert(Fleet {
                location: system,
                capital_ships: (0..3)
                    .map(|_| ShipInstance::new(class, 900, is_alliance))
                    .collect(),
                is_alliance,
                ..Default::default()
            });
            world.systems[system].fleets.push(fleet);
            fleet
        };
        let alliance = armed(&mut world, true);
        let empire = armed(&mut world, false);
        let battle = PendingBattle {
            system,
            attacker_fleet: alliance,
            defender_fleet: empire,
            start_tick: 1,
            sorties: Vec::new(),
            seed: 0,
        };
        // The commanded battle sank the Empire's first ship and left the
        // Alliance's second at 40.
        let mut left = outcome(vec![alliance, empire]);
        left.ships = vec![ship(empire, 0, 0, None), ship(alliance, 1, 40, None)];
        left.winner = None;
        left.rng_state = 0x0bad_cafe;
        let mut expected_world = world.clone();
        let seed = commit_losses(&mut expected_world, &left);
        let expected = rebellion_core::abstract_battle::fight_space_battle(
            &expected_world,
            system,
            &[alliance],
            &[empire],
            seed,
            1,
            [false; 2],
        );
        assert_eq!(expected_world.fleets[empire].capital_ships.len(), 2);
        assert_eq!(
            expected_world.fleets[alliance].capital_ships[1].hull_current,
            40
        );

        let commit = commit_battle(
            &mut world,
            states(&ai, &mut movement, &mut transport, &mut blockade),
            &battle,
            &left,
            true,
        );
        let remainder = commit.remainder.expect("the abstract battle finished it");
        assert_eq!(
            format!("{:?}", remainder.result),
            format!("{:?}", expected.result(&expected_world))
        );
        let winner = abstract_outcome(&expected, &expected_world).winner;
        assert_eq!(
            commit.winner,
            winner.and_then(|winner| battle_winner(winner, Some(true)))
        );
        // Each ship it fought is named by its place in the commanded battle:
        // the Empire's two that stayed were its second and third.
        let mut empire_places: Vec<usize> = remainder
            .ships
            .iter()
            .filter(|ship| ship.ship.fleet == empire)
            .map(|ship| ship.ship.place)
            .collect();
        empire_places.sort_unstable();
        assert_eq!(empire_places, vec![1, 2]);
    }

    // FUN_004362b0: the AI side keeps the retreat word it answered the
    // alert with (FUN_00485d50 -> its strategy's slot +0x10; away from its
    // own system it retreats), the player's Take Command clears its own.
    #[test]
    fn the_remainder_keeps_the_ai_s_retreat_order_and_not_the_player_s() {
        let mut empire = AIState::new(rebellion_core::ai::AiFaction::Empire);
        empire.strategy.kind = 1;
        let mut alliance = AIState::new(rebellion_core::ai::AiFaction::Alliance);
        alliance.strategy.kind = 1;
        let (mut movement, mut transport, mut blockade) = (
            MovementState::new(),
            TroopTransportState::default(),
            BlockadeState::default(),
        );
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let mut both = states(&empire, &mut movement, &mut transport, &mut blockade);
        both.ai2 = Some(&alliance);
        assert_eq!(
            remainder_retreat(&world, &both, system, true),
            [false, true]
        );
        assert_eq!(
            remainder_retreat(&world, &both, system, false),
            [true, false]
        );
    }

    // surviving_places names each ship the commit keeps by its place
    // before the commit, as commit_losses closes the roster's gaps.
    #[test]
    fn each_kept_ship_is_named_by_its_place_before_the_commit() {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let fleet = ship_fleet(&mut world, system, true, 100);
        let class = world.fleets[fleet].capital_ships[0].class;
        world.fleets[fleet]
            .capital_ships
            .extend(ShipInstance::make(class, 100, true, 4));
        let mut left = outcome(vec![fleet]);
        let mut escaped = ship(fleet, 1, 50, None);
        escaped.alive = false;
        escaped.escaped = true;
        let mut dead_with_hull = ship(fleet, 2, 50, None);
        dead_with_hull.alive = false;
        let mut alive_without_hull = ship(fleet, 3, 0, None);
        alive_without_hull.alive = true;
        left.ships = vec![
            ship(fleet, 0, 10, None),
            escaped,
            dead_with_hull,
            alive_without_hull,
            ship(fleet, 4, 40, None),
        ];
        let places = surviving_places(&world, &left);
        commit_losses(&mut world, &left);
        let kept: Vec<i32> = world.fleets[fleet]
            .capital_ships
            .iter()
            .map(|ship| ship.hull_current)
            .collect();
        assert_eq!(kept, [10, 50, 40]);
        let named: Vec<usize> = (0..kept.len())
            .map(|index| places[&(fleet, index)].place)
            .collect();
        assert_eq!(named, [0, 1, 4]);
        assert_eq!(places.len(), 3);
    }

    // State 8 builds the battle from the fleets as they now stand: a side
    // whose named fleet fell is named by its next fleet at the system.
    #[test]
    fn the_remainder_is_named_by_each_side_s_fleet_still_standing() {
        let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
        let (mut movement, mut transport, mut blockade) = (
            MovementState::new(),
            TroopTransportState::default(),
            BlockadeState::default(),
        );
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let defender = ship_fleet(&mut world, system, false, 100);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let reserve = ship_fleet(&mut world, system, true, 100);
        let battle = PendingBattle {
            system,
            attacker_fleet: attacker,
            defender_fleet: defender,
            start_tick: 1,
            sorties: Vec::new(),
            seed: 0,
        };
        let mut left = outcome(vec![attacker, defender, reserve]);
        left.ships = vec![ship(attacker, 0, 0, None)];
        left.winner = None;
        let commit = commit_battle(
            &mut world,
            states(&ai, &mut movement, &mut transport, &mut blockade),
            &battle,
            &left,
            true,
        );
        let remainder = commit.remainder.expect("the abstract battle");
        assert_eq!(remainder.result.attacker_fleet, reserve);
        assert_eq!(remainder.result.defender_fleet, defender);
    }

    // FUN_005ae9c0 beats a side with no active unit (words 1 and 3): with
    // no fleet of one side left, the other wins without a battle.
    #[test]
    fn a_side_with_no_fleet_left_loses_the_remainder() {
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        assert_eq!(remainder_side_left(&world, system, true), CombatSide::Draw);
        let alliance = ship_fleet(&mut world, system, true, 100);
        assert_eq!(
            remainder_side_left(&world, system, true),
            CombatSide::Attacker
        );
        assert_eq!(
            remainder_side_left(&world, system, false),
            CombatSide::Defender
        );
        ship_fleet(&mut world, system, false, 100);
        assert_eq!(remainder_side_left(&world, system, true), CombatSide::Draw);
        world.systems[system].fleets.retain(|&key| key != alliance);
        assert_eq!(
            remainder_side_left(&world, system, true),
            CombatSide::Defender
        );

        let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
        let (mut movement, mut transport, mut blockade) = (
            MovementState::new(),
            TroopTransportState::default(),
            BlockadeState::default(),
        );
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let defender = ship_fleet(&mut world, system, false, 100);
        let battle = PendingBattle {
            system,
            attacker_fleet: attacker,
            defender_fleet: defender,
            start_tick: 1,
            sorties: Vec::new(),
            seed: 0,
        };
        let mut left = outcome(vec![attacker, defender]);
        left.ships = vec![ship(defender, 0, 0, None)];
        left.winner = None;
        let commit = commit_battle(
            &mut world,
            states(&ai, &mut movement, &mut transport, &mut blockade),
            &battle,
            &left,
            true,
        );
        assert!(commit.remainder.is_none());
        assert_eq!(commit.winner, Some(Faction::Alliance));
    }

    // A battle with a winner is committed as it is: no abstract battle.
    #[test]
    fn a_commanded_battle_with_a_winner_ends_there() {
        let ai = AIState::new(rebellion_core::ai::AiFaction::Empire);
        let (mut movement, mut transport, mut blockade) = (
            MovementState::new(),
            TroopTransportState::default(),
            BlockadeState::default(),
        );
        let mut world = GameWorld::default();
        let system = battle_system(&mut world);
        let attacker = ship_fleet(&mut world, system, true, 100);
        let defender = ship_fleet(&mut world, system, false, 100);
        let battle = PendingBattle {
            system,
            attacker_fleet: attacker,
            defender_fleet: defender,
            start_tick: 1,
            sorties: Vec::new(),
            seed: 0,
        };
        let commit = commit_battle(
            &mut world,
            states(&ai, &mut movement, &mut transport, &mut blockade),
            &battle,
            &outcome(vec![attacker, defender]),
            true,
        );
        assert!(commit.remainder.is_none());
        assert_eq!(world.fleets[defender].capital_ships[0].hull_current, 100);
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
