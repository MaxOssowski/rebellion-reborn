//! Joining and splitting fleets (`ghidra/notes/fleet-join-split.md`).
//!
//! A move whose destination is a fleet hands the mover's capital ships to
//! that fleet (`FUN_004ffc90`, `FUN_004feca0`); a fleet that has held ships
//! disbands when the last one leaves (`FUN_004fe630`). Create Fleet (`0x270`)
//! moves the selected ships into a new fleet in their own system
//! (`FUN_00580b00`, `FUN_00509b40`).
//!
//! The original's fleet holds only capital ships, and fighters, regiments
//! and characters ride aboard them. The port keeps those on the fleet's
//! lists: a whole fleet takes them along, and a split moves the squadrons
//! and characters aboard the ships that leave (each knows its ship). The
//! regiments stay with the fleet the ships came from unless every ship
//! leaves, except those the ships that stay have no room for, which go with
//! the ships that leave. port: which ship carries which regiment is not
//! modelled.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::ids::{FleetKey, SystemKey};
use crate::movement::{
    begin_faction_fleet_transit, fleet_move_confirms, validate_fleet_dispatch, FleetDispatchError,
    MovementState,
};
use crate::troop_transport::TroopTransportState;
use crate::world::{CapitalShipClass, Fleet, GameWorld};

/// What a fleet order moves: a whole fleet, or some of its capital ships
/// (indices into [`Fleet::capital_ships`], valid for the fleet's
/// [`roster`] when they were chosen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FleetMover {
    Fleet(FleetKey),
    Ships {
        fleet: FleetKey,
        ships: Vec<usize>,
        roster: u64,
    },
}

impl FleetMover {
    /// The fleet the mover belongs to.
    #[must_use]
    pub fn fleet(&self) -> FleetKey {
        match self {
            Self::Fleet(fleet) | Self::Ships { fleet, .. } => *fleet,
        }
    }
}

/// What a fleet order did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetOrderOutcome {
    /// The movers joined this fleet in its system.
    Joined(FleetKey),
    /// The movers left as this fleet; it joins its target on arrival, when
    /// it has one.
    Departed(FleetKey),
    /// The selected ships now form this new fleet in their system.
    Created(FleetKey),
}

/// Why a fleet order is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetOrderError {
    MissingFleet,
    /// The selection names no living ship of the fleet, or one twice.
    MissingShip,
    /// The fleet's ships changed after the selection was made, so its
    /// indices may name other ships.
    ShipsChanged,
    WrongFaction,
    /// A fleet or ship in hyperspace takes no orders (manual p. 121).
    InTransit,
    /// `FUN_00553aa0`: a move into the mover's own fleet (`0x26`).
    IntoItself,
    /// `FUN_00553410`: the destination fleet is another side's.
    OtherSideDestination,
    /// `FUN_00553410`: the destination fleet is en route.
    DestinationInTransit,
    /// The departure across systems is refused (`FUN_00555920`,
    /// `FUN_005287f0`).
    Dispatch(FleetDispatchError),
}

impl fmt::Display for FleetOrderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFleet => formatter.write_str("fleet no longer exists"),
            Self::MissingShip => formatter.write_str("the ship is no longer in the fleet"),
            Self::ShipsChanged => formatter.write_str("the fleet's ships have changed"),
            Self::WrongFaction => formatter.write_str("fleet is not controlled by the player"),
            Self::InTransit => formatter.write_str("fleet is in hyperspace"),
            Self::IntoItself => formatter.write_str("a fleet cannot move into itself"),
            Self::OtherSideDestination => {
                formatter.write_str("the destination belongs to another side")
            }
            Self::DestinationInTransit => {
                formatter.write_str("the destination fleet is in hyperspace")
            }
            Self::Dispatch(error) => error.fmt(formatter),
        }
    }
}

/// The player's own fleet, in orbit.
fn movable<'a>(
    world: &'a GameWorld,
    movement: &MovementState,
    fleet: FleetKey,
    expected_is_alliance: bool,
) -> Result<&'a Fleet, FleetOrderError> {
    let value = world
        .fleets
        .get(fleet)
        .ok_or(FleetOrderError::MissingFleet)?;
    if value.is_alliance != expected_is_alliance {
        return Err(FleetOrderError::WrongFaction);
    }
    if movement.is_in_transit(fleet) {
        return Err(FleetOrderError::InTransit);
    }
    Ok(value)
}

/// A fingerprint of `fleet`'s capital ships, in order. A ship order keeps
/// the one it was chosen against: a ship lost or gained since shifts the
/// indices, and the order is refused rather than move another ship.
#[must_use]
pub fn roster(world: &GameWorld, fleet: FleetKey) -> Option<u64> {
    let value = world.fleets.get(fleet)?;
    let mut hasher = DefaultHasher::new();
    for ship in &value.capital_ships {
        ship.class.hash(&mut hasher);
    }
    value.capital_ships.len().hash(&mut hasher);
    Some(hasher.finish())
}

/// The selected ships, sorted, each naming a living ship of the fleet once,
/// against the roster they were chosen from.
fn selected_ships(
    fleet: &Fleet,
    ships: &[usize],
    chosen: u64,
    now: u64,
) -> Result<Vec<usize>, FleetOrderError> {
    if chosen != now {
        return Err(FleetOrderError::ShipsChanged);
    }
    let mut sorted = ships.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.is_empty()
        || sorted.len() != ships.len()
        || sorted.iter().any(|&index| {
            !fleet
                .capital_ships
                .get(index)
                .is_some_and(|ship| ship.alive)
        })
    {
        return Err(FleetOrderError::MissingShip);
    }
    Ok(sorted)
}

/// The mover's ships, checked: every ship for a whole fleet.
fn mover_ships(
    world: &GameWorld,
    source: &Fleet,
    mover: &FleetMover,
) -> Result<Vec<usize>, FleetOrderError> {
    match mover {
        FleetMover::Fleet(_) => Ok((0..source.capital_ships.len()).collect()),
        FleetMover::Ships {
            fleet,
            ships,
            roster: chosen,
        } => selected_ships(
            source,
            ships,
            *chosen,
            roster(world, *fleet).ok_or(FleetOrderError::MissingFleet)?,
        ),
    }
}

/// `FUN_00553410` for a fleet destination: the player's side, and not en
/// route (`FUN_004fe0d0`).
fn accept_destination<'a>(
    world: &'a GameWorld,
    movement: &MovementState,
    target: FleetKey,
    is_alliance: bool,
) -> Result<&'a Fleet, FleetOrderError> {
    let value = world
        .fleets
        .get(target)
        .ok_or(FleetOrderError::MissingFleet)?;
    if value.is_alliance != is_alliance {
        return Err(FleetOrderError::OtherSideDestination);
    }
    if movement.is_in_transit(target) {
        return Err(FleetOrderError::DestinationInTransit);
    }
    Ok(value)
}

/// Whether a fleet bound for `target` can join it on arriving at `system`:
/// it still exists, orbits there, is of the same side and is not en route.
#[must_use]
pub fn joins_on_arrival(
    world: &GameWorld,
    movement: &MovementState,
    target: FleetKey,
    system: SystemKey,
    is_alliance: bool,
) -> bool {
    accept_destination(world, movement, target, is_alliance)
        .is_ok_and(|value| value.location == system)
}

/// Order a fleet's ships as the original keeps a container's children: in
/// an AVL tree by object key (`FUN_005f5100` rebalances, `FUN_005f5060`
/// starts at the leftmost node, `+0x10` is the next), so a joined ship
/// takes its place by key. A0 fleet3/05, 10: Corellian Corvette 1, joined to
/// the fleet of Medium Transport 1, is listed first. port: a ship's `id`
/// stands for its key; while a ship is unnumbered the order is kept.
fn order_ships(ships: &mut [crate::world::ShipInstance]) {
    if ships.iter().all(|ship| ship.id != 0) {
        ships.sort_by_key(|ship| ship.id);
    }
}

/// Move `from`'s ships, fighters, characters and cargo into `to` and remove
/// `from`: the fleet has given up its last ship (`FUN_004fe630`). The caller
/// has ended `from`'s transit.
pub fn merge_fleet_into(
    world: &mut GameWorld,
    troop_transport: &mut TroopTransportState,
    from: FleetKey,
    to: FleetKey,
) {
    if from == to || !world.fleets.contains_key(to) {
        return;
    }
    let Some(source) = world.fleets.remove(from) else {
        return;
    };
    if let Some(system) = world.systems.get_mut(source.location) {
        system.fleets.retain(|&fleet| fleet != from);
    }
    // FUN_00560d50: each ship that moves takes the commands aboard it.
    for &character in &source.characters {
        if let Some(value) = world.characters.get_mut(character) {
            let system = value.current_system;
            value.move_to(Some(to), system);
        }
    }
    let target = &mut world.fleets[to];
    target.capital_ships.extend(source.capital_ships);
    order_ships(&mut target.capital_ships);
    // The squadrons stay aboard their ships.
    // One below full strength keeps its own entry.
    for fighter in source.fighters {
        crate::squadrons::put_entry(&mut target.fighters, fighter);
    }
    for character in source.characters {
        if !target.characters.contains(&character) {
            target.characters.push(character);
        }
    }
    // Special forces aboard go with their ships too.
    for unit in source.special_forces {
        if !target.special_forces.contains(&unit) {
            target.special_forces.push(unit);
        }
    }
    target.has_death_star |= source.has_death_star;
    troop_transport.transfer_fleet(from, to);
    crate::products::follow_ships(world, from, to, None);
    world.name_flagship_fleets();
}

/// Move some of a fleet's ships into `to`, or the whole fleet when every
/// ship goes.
fn move_ships_into(
    world: &mut GameWorld,
    troop_transport: &mut TroopTransportState,
    from: FleetKey,
    ships: &[usize],
    to: FleetKey,
) {
    if ships.len() == world.fleets[from].capital_ships.len() {
        merge_fleet_into(world, troop_transport, from, to);
        return;
    }
    let ships_carried_it = holds_death_star_ship(world, from);
    let source = &mut world.fleets[from];
    let mut moved = Vec::with_capacity(ships.len());
    for &index in ships.iter().rev() {
        moved.push(source.capital_ships.remove(index));
    }
    moved.reverse();
    // The squadrons aboard the ships go with them (`FUN_00552300`: a ship's
    // cargo travels with it).
    let carriers = moved
        .iter()
        .filter(|ship| ship.id != 0)
        .map(|ship| ship.id)
        .collect::<Vec<_>>();
    let (going, staying): (Vec<_>, Vec<_>) = std::mem::take(&mut source.fighters)
        .into_iter()
        .partition(|entry| {
            entry
                .carrier
                .is_some_and(|carrier| carriers.contains(&carrier))
        });
    source.fighters = staying;
    // So do the characters aboard them (a character's container is its
    // ship, `FUN_00560d50` moves the commands aboard with it).
    let characters = std::mem::take(&mut source.characters);
    let (riding, staying): (Vec<_>, Vec<_>) = characters.into_iter().partition(|key| {
        world
            .characters
            .get(*key)
            .is_some_and(|c| c.ship.is_some_and(|ship| carriers.contains(&ship)))
    });
    world.fleets[from].characters = staying;
    for &key in &riding {
        if let Some(c) = world.characters.get_mut(key) {
            let system = c.current_system;
            c.move_to(Some(to), system);
        }
    }
    world.fleets[to].characters.extend(riding);
    crate::products::follow_ships(world, from, to, Some(&carriers));
    world.fleets[to].capital_ships.extend(moved);
    order_ships(&mut world.fleets[to].capital_ships);
    world.fleets[to].fighters.extend(going);
    // A Death Star among the ships flies under its own flag; a flag with
    // no Death Star ship is the separate tactical object and stays.
    if ships_carried_it {
        let kept = holds_death_star_ship(world, from);
        let gained = holds_death_star_ship(world, to);
        world.fleets[from].has_death_star = kept;
        world.fleets[to].has_death_star |= gained;
    }
    hand_over_excess_cargo(world, troop_transport, from, to);
    world.name_flagship_fleets();
}

/// Whether one of `fleet`'s capital ships is a Death Star.
fn holds_death_star_ship(world: &GameWorld, fleet: FleetKey) -> bool {
    world.fleets.get(fleet).is_some_and(|value| {
        value.capital_ships.iter().any(|ship| {
            world
                .capital_ship_classes
                .get(ship.class)
                .is_some_and(CapitalShipClass::is_death_star)
        })
    })
}

/// After ships leave `from` for `to`: the regiments `from`'s remaining ships
/// have no room for go with them, the last in key order first, as
/// [`TroopTransportState::destroy_untransportable_cargo`] would drop them.
/// Regiments travelling to board `from` keep their room.
fn hand_over_excess_cargo(
    world: &GameWorld,
    troop_transport: &mut TroopTransportState,
    from: FleetKey,
    to: FleetKey,
) {
    let room = TroopTransportState::fleet_capacity(world, from)
        .map_or(0, |room| usize::try_from(room).unwrap_or(usize::MAX));
    let room = room.saturating_sub(troop_transport.incoming_count(from));
    let excess: Vec<_> = troop_transport
        .cargo(from)
        .iter()
        .skip(room)
        .copied()
        .collect();
    troop_transport.transfer_some(from, to, &excess);
}

/// A new, empty fleet of `like`'s side in its system.
fn new_fleet(world: &mut GameWorld, like: FleetKey) -> FleetKey {
    let source = &world.fleets[like];
    let location = source.location;
    let fleet = world.insert_fleet(Fleet {
        location,
        is_alliance: source.is_alliance,
        ..Default::default()
    });
    if let Some(system) = world.systems.get_mut(location) {
        system.fleets.push(fleet);
        system.fleets.sort_unstable();
        // FUN_00508660: a new fleet joins the system.
        system.unit_joined(world.fleets[fleet].is_alliance);
    }
    fleet
}

/// The selected ships as a fleet of their own: the source itself when every
/// ship is selected, else a new fleet holding them.
fn split_off(
    world: &mut GameWorld,
    troop_transport: &mut TroopTransportState,
    fleet: FleetKey,
    ships: &[usize],
) -> FleetKey {
    let created = new_fleet(world, fleet);
    move_ships_into(world, troop_transport, fleet, ships, created);
    created
}

/// Create Fleet (`0x270`): the selected ships form a new fleet in their
/// system (`FUN_00580b00` routes them to their own system, where
/// `FUN_00509b40` gives the side's spare fleet). port: the fleet is made
/// when the order runs; the original fills a spare (`FUN_0050be00`).
///
/// # Errors
/// Refuses another side's fleet, a fleet in hyperspace, a selection that
/// names no living ship of the fleet, and one whose fleet's ships changed
/// since it was made.
pub fn create_fleet(
    world: &mut GameWorld,
    movement: &MovementState,
    troop_transport: &mut TroopTransportState,
    fleet: FleetKey,
    ships: &[usize],
    chosen: u64,
    expected_is_alliance: bool,
) -> Result<FleetKey, FleetOrderError> {
    let source = movable(world, movement, fleet, expected_is_alliance)?;
    let ships = mover_ships(
        world,
        source,
        &FleetMover::Ships {
            fleet,
            ships: ships.to_vec(),
            roster: chosen,
        },
    )?;
    Ok(split_off(world, troop_transport, fleet, &ships))
}

/// [`create_fleet`]'s checks without its effect: the order's validation.
///
/// # Errors
/// As [`create_fleet`].
pub fn check_create_fleet(
    world: &GameWorld,
    movement: &MovementState,
    fleet: FleetKey,
    ships: &[usize],
    chosen: u64,
    expected_is_alliance: bool,
) -> Result<(), FleetOrderError> {
    let source = movable(world, movement, fleet, expected_is_alliance)?;
    mover_ships(
        world,
        source,
        &FleetMover::Ships {
            fleet,
            ships: ships.to_vec(),
            roster: chosen,
        },
    )
    .map(|_| ())
}

/// A move whose destination is a fleet (`0x201` against a Fleet window's
/// `+0x70`). In the target's system the movers join it at once; elsewhere
/// they leave as a fleet and join it on arrival (port: the original makes
/// each ship a member at once, in hyperspace until it arrives, manual
/// p. 122).
///
/// # Errors
/// Refuses another side's fleet, a mover or target in hyperspace, a move
/// into the mover's own fleet, a selection naming no ship of the fleet, and
/// a refused departure.
pub fn join_fleet(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    mover: &FleetMover,
    target: FleetKey,
    expected_is_alliance: bool,
) -> Result<FleetOrderOutcome, FleetOrderError> {
    let fleet = mover.fleet();
    let (ships, destination) = checked_join(world, movement, mover, target, expected_is_alliance)?;
    if world.fleets[fleet].location == destination {
        match mover {
            FleetMover::Fleet(_) => merge_fleet_into(world, troop_transport, fleet, target),
            FleetMover::Ships { .. } => {
                move_ships_into(world, troop_transport, fleet, &ships, target);
            }
        }
        return Ok(FleetOrderOutcome::Joined(target));
    }
    let departing = depart(
        world,
        movement,
        troop_transport,
        fleet,
        &ships,
        destination,
        expected_is_alliance,
        false,
    )?;
    movement.set_join(departing, target);
    Ok(FleetOrderOutcome::Departed(departing))
}

/// The mover's checked ships and the target's system.
fn checked_join(
    world: &GameWorld,
    movement: &MovementState,
    mover: &FleetMover,
    target: FleetKey,
    expected_is_alliance: bool,
) -> Result<(Vec<usize>, SystemKey), FleetOrderError> {
    let fleet = mover.fleet();
    let source = movable(world, movement, fleet, expected_is_alliance)?;
    let ships = mover_ships(world, source, mover)?;
    if fleet == target {
        return Err(FleetOrderError::IntoItself);
    }
    let destination = accept_destination(world, movement, target, expected_is_alliance)?.location;
    Ok((ships, destination))
}

/// What [`join_fleet`] would refuse, without changing anything, and else
/// the target's system: the order's checks, then the departure's
/// (`validate_fleet_dispatch`) when the target lies in another system.
///
/// # Errors
/// [`join_fleet`]'s refusals.
pub fn validate_join(
    world: &GameWorld,
    movement: &MovementState,
    mover: &FleetMover,
    target: FleetKey,
    expected_is_alliance: bool,
) -> Result<SystemKey, FleetOrderError> {
    let (_, destination) = checked_join(world, movement, mover, target, expected_is_alliance)?;
    let fleet = mover.fleet();
    if world.fleets[fleet].location != destination {
        // Ships that leave as a fleet of their own pass the departure's
        // checks as their fleet does: the same side, system and orbit, and
        // living ships, each with a speed (`capital_ship_speed`).
        validate_fleet_dispatch(movement, world, fleet, destination, expected_is_alliance)
            .map_err(FleetOrderError::Dispatch)?;
    }
    Ok(destination)
}

/// Whether a fleet's valid move onto `target` asks for confirmation:
/// Confirmed Move always does, and Move does when the fleet would leave a
/// blockaded system of its side (`FUN_00487cc0`, [`fleet_move_confirms`]).
/// A join within the fleet's own system departs nowhere.
#[must_use]
pub fn join_confirms(
    world: &GameWorld,
    blockaded: &HashSet<SystemKey>,
    fleet: FleetKey,
    target: FleetKey,
    confirmed: bool,
) -> bool {
    if confirmed {
        return true;
    }
    let (Some(mover), Some(target)) = (world.fleets.get(fleet), world.fleets.get(target)) else {
        return false;
    };
    mover.location != target.location && fleet_move_confirms(world, blockaded, fleet, false)
}

/// A capital ship's own move to a system (`0x201`): a system holds no
/// capital ships (`FUN_00507750`), so the ships go into a fleet of their
/// own there (`FUN_005097d0`, the bit-1 spare); in their own system that is
/// Create Fleet. When every ship goes the fleet itself travels: the AI's
/// fleet Move (`FUN_004b0f90`) comes this way.
///
/// # Errors
/// As [`create_fleet`], and a refused departure.
#[expect(
    clippy::too_many_arguments,
    reason = "The order's state, its ships with their roster, and its destination and side."
)]
pub fn move_ships_to_system(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    fleet: FleetKey,
    ships: &[usize],
    chosen: u64,
    system: SystemKey,
    expected_is_alliance: bool,
) -> Result<FleetOrderOutcome, FleetOrderError> {
    move_ships(
        world,
        movement,
        troop_transport,
        (fleet, ships, chosen),
        system,
        expected_is_alliance,
        false,
    )
}

/// The AI's Create Fleet (`0x270`) with a destination (`FUN_004782a0`,
/// `FUN_00478690`, `FUN_00478aa0` set it from `FUN_00479220`): the ships
/// go into the side's spare (`FUN_00509b40`), so in their own system it is
/// [`create_fleet`]'s, and elsewhere they leave as a new fleet even when
/// every ship goes; the emptied fleet disbands (`FUN_004fe630`;
/// `ghidra/notes/fleet-join-split.md`).
///
/// # Errors
/// As [`move_ships_to_system`].
#[expect(
    clippy::too_many_arguments,
    reason = "The order's state, its ships with their roster, and its destination and side."
)]
pub fn create_fleet_for(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    fleet: FleetKey,
    ships: &[usize],
    chosen: u64,
    system: SystemKey,
    expected_is_alliance: bool,
) -> Result<FleetOrderOutcome, FleetOrderError> {
    move_ships(
        world,
        movement,
        troop_transport,
        (fleet, ships, chosen),
        system,
        expected_is_alliance,
        true,
    )
}

/// [`move_ships_to_system`]; with `ships_move` every ship leaving goes as
/// a new fleet rather than the fleet itself ([`depart`]).
fn move_ships(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    (fleet, ships, chosen): (FleetKey, &[usize], u64),
    system: SystemKey,
    expected_is_alliance: bool,
    ships_move: bool,
) -> Result<FleetOrderOutcome, FleetOrderError> {
    let source = movable(world, movement, fleet, expected_is_alliance)?;
    let ships = mover_ships(
        world,
        source,
        &FleetMover::Ships {
            fleet,
            ships: ships.to_vec(),
            roster: chosen,
        },
    )?;
    let source = &world.fleets[fleet];
    if source.location == system {
        // The route puts the ships in the side's bit-1 spare there
        // (`FUN_00552300` -> `FUN_005097d0`), which stays the spare once it
        // holds ships: a ship of the spare itself stays put (A0
        // 2026-11-13-drag/22-23), others join it. With no spare the ships
        // form one (port: the original fills an empty spare).
        let alliance = source.is_alliance;
        return Ok(match world.ship_spare(system, alliance) {
            Some(spare) if spare == fleet => FleetOrderOutcome::Joined(spare),
            Some(spare) => {
                move_ships_into(world, troop_transport, fleet, &ships, spare);
                FleetOrderOutcome::Joined(spare)
            }
            None => {
                let created = split_off(world, troop_transport, fleet, &ships);
                world.set_ship_spare(system, alliance, created);
                FleetOrderOutcome::Created(created)
            }
        });
    }
    depart(
        world,
        movement,
        troop_transport,
        fleet,
        &ships,
        system,
        expected_is_alliance,
        ships_move,
    )
    .map(FleetOrderOutcome::Departed)
}

/// The ships' own Move (`0x201`) to a system, whose objects are the ships
/// rather than their fleet (module `0xb`'s damaged ships, `FUN_004c8e90`;
/// the player's ships released on a system):
/// the leg puts each in the side's bit-1 spare at the destination
/// (`FUN_00552300` -> `FUN_005097d0`), which every ship moved there joins.
/// In their own system that is [`move_ships_to_system`]'s; elsewhere they
/// leave as a fleet that joins the spare on arrival, or becomes it
/// ([`MovementState::set_join_spare`]). Every ship leaving empties the old
/// fleet, which disbands (`FUN_004fe630`): the ships leave as a new fleet.
///
/// # Errors
/// As [`move_ships_to_system`].
#[expect(
    clippy::too_many_arguments,
    reason = "The order's state, its ships with their roster, and its destination and side."
)]
pub fn move_ships_into_spare(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    fleet: FleetKey,
    ships: &[usize],
    chosen: u64,
    system: SystemKey,
    expected_is_alliance: bool,
) -> Result<FleetOrderOutcome, FleetOrderError> {
    let outcome = move_ships(
        world,
        movement,
        troop_transport,
        (fleet, ships, chosen),
        system,
        expected_is_alliance,
        true,
    )?;
    if let FleetOrderOutcome::Departed(departing) = outcome {
        movement.set_join_spare(departing);
    }
    Ok(outcome)
}

/// Put a split's ships and cargo back where they were in `fleet` and
/// remove the split.
fn undo_split(
    world: &mut GameWorld,
    troop_transport: &mut TroopTransportState,
    split: FleetKey,
    fleet: FleetKey,
    ships: &[usize],
) {
    let Some(value) = world.fleets.remove(split) else {
        return;
    };
    troop_transport.transfer_fleet(split, fleet);
    crate::products::follow_ships(world, split, fleet, None);
    world.fleets[fleet].has_death_star |= value.has_death_star;
    if let Some(system) = world.systems.get_mut(value.location) {
        system.fleets.retain(|&key| key != split);
    }
    let source = &mut world.fleets[fleet];
    for (&index, ship) in ships.iter().zip(value.capital_ships) {
        source.capital_ships.insert(index, ship);
    }
}

/// Send the ships to `destination` as a fleet of their own. A split that
/// cannot depart is undone, so a refusal changes nothing. When every ship
/// goes, the fleet itself travels, unless `ships_move` (the ships' own
/// move to a system rather than the fleet's).
#[expect(
    clippy::too_many_arguments,
    reason = "The order's state, its ships, its destination and side, and whose move it is."
)]
fn depart(
    world: &mut GameWorld,
    movement: &mut MovementState,
    troop_transport: &mut TroopTransportState,
    fleet: FleetKey,
    ships: &[usize],
    destination: SystemKey,
    expected_is_alliance: bool,
    ships_move: bool,
) -> Result<FleetKey, FleetOrderError> {
    let whole = ships.len() == world.fleets[fleet].capital_ships.len();
    if whole && !ships_move {
        begin_faction_fleet_transit(movement, world, fleet, destination, expected_is_alliance)
            .map_err(FleetOrderError::Dispatch)?;
        return Ok(fleet);
    }
    if whole {
        // Every ship leaves for the destination's spare, a new fleet
        // (`FUN_00509b40`, `FUN_005097d0`), and the emptied fleet disbands
        // (`FUN_004fe630`; `ghidra/notes/fleet-join-split.md`). port: the
        // new fleet takes all the old one held, as a whole fleet would.
        validate_fleet_dispatch(movement, world, fleet, destination, expected_is_alliance)
            .map_err(FleetOrderError::Dispatch)?;
        let departing = split_off(world, troop_transport, fleet, ships);
        begin_faction_fleet_transit(
            movement,
            world,
            departing,
            destination,
            expected_is_alliance,
        )
        .map_err(FleetOrderError::Dispatch)?;
        return Ok(departing);
    }
    let departing = split_off(world, troop_transport, fleet, ships);
    if let Err(error) = validate_fleet_dispatch(
        movement,
        world,
        departing,
        destination,
        expected_is_alliance,
    ) {
        undo_split(world, troop_transport, departing, fleet, ships);
        return Err(FleetOrderError::Dispatch(error));
    }
    begin_faction_fleet_transit(
        movement,
        world,
        departing,
        destination,
        expected_is_alliance,
    )
    .map_err(FleetOrderError::Dispatch)?;
    Ok(departing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dat::{ExplorationStatus, SectorGroup};
    use crate::ids::{CapitalShipKey, DatId, TroopKey};
    use crate::world::{
        CapitalShipClass, Character, ControlKind, FighterEntry, Sector, ShipInstance, System,
        TroopUnit,
    };

    struct Setup {
        world: GameWorld,
        here: SystemKey,
        there: SystemKey,
        class: CapitalShipKey,
    }

    fn system(sector: crate::ids::SectorKey, x: u16) -> System {
        System {
            dat_id: DatId::new(0x9000_0000),
            name: format!("Sys{x}"),
            sector,
            x,
            exploration_status: ExplorationStatus::Explored,
            popularity_alliance: 0.5,
            popularity_empire: 0.5,
            is_populated: true,
            ..Default::default()
        }
    }

    fn setup() -> Setup {
        let mut world = GameWorld::default();
        let sector = world.sectors.insert(Sector {
            dat_id: DatId::new(0x9200_0000),
            name: "Test".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: vec![],
        });
        let here = world.systems.insert(system(sector, 0));
        let there = world.systems.insert(system(sector, 50));
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            name: "Cruiser".into(),
            is_alliance: true,
            hull: 100,
            hyperdrive: 80,
            troop_capacity: 2,
            ..CapitalShipClass::default()
        });
        Setup {
            world,
            here,
            there,
            class,
        }
    }

    /// A fleet of `hulls.len()` ships at `system`, told apart by hull.
    fn fleet(setup: &mut Setup, system: SystemKey, hulls: &[i32], is_alliance: bool) -> FleetKey {
        let class = setup.class;
        let key = setup.world.fleets.insert(Fleet {
            location: system,
            capital_ships: hulls
                .iter()
                .map(|&hull| ShipInstance::new(class, hull, is_alliance))
                .collect(),
            is_alliance,
            ..Default::default()
        });
        setup.world.systems[system].fleets.push(key);
        setup.world.systems[system].fleets.sort_unstable();
        key
    }

    fn hulls(world: &GameWorld, fleet: FleetKey) -> Vec<i32> {
        world.fleets[fleet]
            .capital_ships
            .iter()
            .map(|ship| ship.hull_current)
            .collect()
    }

    fn embark(setup: &mut Setup, transport: &mut TroopTransportState, fleet: FleetKey) -> TroopKey {
        let location = setup.world.fleets[fleet].location;
        let troop = setup.world.troops.insert(TroopUnit {
            class_dat_id: DatId::new(0x1000_0001),
            is_alliance: true,
            regiment_strength: 100,
        });
        setup.world.systems[location].ground_units.push(troop);
        transport.embark(&mut setup.world, fleet, &[troop]).unwrap();
        troop
    }

    // FUN_004ffc90 → FUN_004feca0: a fleet moved onto a fleet hands it every
    // ship; FUN_004fe630: the emptied fleet disbands. port: the fleet's
    // fighters, characters and cargo go with its ships.
    #[test]
    fn a_fleet_moved_onto_another_in_its_system_hands_over_everything_and_disbands() {
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let target = fleet(&mut setup, here, &[30], true);
        let fighter = setup.world.fighter_classes.insert(Default::default());
        setup.world.fleets[mover].fighters.push(FighterEntry {
            class: fighter,
            count: 2,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
        setup.world.fleets[target].fighters.push(FighterEntry {
            class: fighter,
            count: 1,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
        let admiral = setup.world.characters.insert(Character {
            name: "Admiral".into(),
            is_alliance: true,
            current_fleet: Some(mover),
            command: crate::character_command::CommandKind::Admiral,
            ..Default::default()
        });
        setup.world.fleets[mover].characters.push(admiral);
        setup.world.fleets[mover].has_death_star = true;
        let unit = setup
            .world
            .special_forces
            .insert(crate::world::SpecialForceUnit {
                class_dat_id: crate::ids::DatId::new(0x3c00_0004),
                is_alliance: true,
                skills: [0; 8],
                on_mission: false,
                on_hidden_mission: false,
            });
        setup.world.fleets[mover].special_forces.push(unit);
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, mover);
        let mut movement = MovementState::new();

        let outcome = join_fleet(
            &mut setup.world,
            &mut movement,
            &mut transport,
            &FleetMover::Fleet(mover),
            target,
            true,
        );

        assert_eq!(outcome, Ok(FleetOrderOutcome::Joined(target)));
        let world = &setup.world;
        assert!(!world.fleets.contains_key(mover));
        assert_eq!(world.systems[here].fleets, [target]);
        assert_eq!(hulls(world, target), [30, 10, 20]);
        assert_eq!(world.fleets[target].fighters.len(), 1);
        assert_eq!(world.fleets[target].fighters[0].count, 3);
        assert_eq!(world.fleets[target].characters, [admiral]);
        assert_eq!(world.characters[admiral].current_fleet, Some(target));
        // FUN_00560d50: a capital ship that moves clears the commands aboard.
        assert_eq!(
            world.characters[admiral].command,
            crate::character_command::CommandKind::None
        );
        assert!(world.fleets[target].has_death_star);
        // The special forces aboard the ships go with them.
        assert_eq!(world.fleets[target].special_forces, [unit]);
        assert_eq!(transport.cargo(target), [troop]);
        assert!(movement.is_empty());
    }

    // port: fleet_name_bank's signature names follow their flagship class.
    #[test]
    fn a_fleet_joined_by_its_sides_flagship_class_takes_the_signature_name() {
        let mut setup = setup();
        setup
            .world
            .start_fleet_naming(crate::world::FleetNaming::Canonical);
        let here = setup.here;
        let target = fleet(&mut setup, here, &[30], true);
        let cruiser = setup.world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: crate::fleet_name_bank::MON_CALAMARI_CRUISER,
            ..CapitalShipClass::default()
        });
        let mover = fleet(&mut setup, here, &[10], true);
        setup.world.fleets[mover].capital_ships[0].class = cruiser;
        let mut transport = TroopTransportState::default();

        merge_fleet_into(&mut setup.world, &mut transport, mover, target);

        assert_eq!(setup.world.fleet_name(target), Some("Rebel Command Fleet"));
    }

    // FUN_004feca0 moves ships one by one; port: the fighters and cargo stay
    // with the fleet the ships left.
    // port: the merge's own guard; the callers never pass these.
    #[test]
    fn merging_a_fleet_into_itself_or_a_missing_fleet_changes_nothing() {
        let mut setup = setup();
        let here = setup.here;
        let kept = fleet(&mut setup, here, &[10, 20], true);
        let gone = fleet(&mut setup, here, &[30], true);
        setup.world.fleets.remove(gone);
        setup.world.systems[here].fleets.retain(|&key| key != gone);
        let mut transport = TroopTransportState::default();

        merge_fleet_into(&mut setup.world, &mut transport, kept, kept);
        merge_fleet_into(&mut setup.world, &mut transport, kept, gone);

        assert_eq!(hulls(&setup.world, kept), [10, 20]);
        assert_eq!(setup.world.systems[here].fleets, [kept]);
    }

    #[test]
    fn ships_moved_onto_another_fleet_leave_the_rest_of_their_fleet_behind() {
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20, 30], true);
        let target = fleet(&mut setup, here, &[40], true);
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, mover);

        let chosen = roster(&setup.world, mover).unwrap();
        let outcome = join_fleet(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            &FleetMover::Ships {
                fleet: mover,
                ships: vec![2, 0],
                roster: chosen,
            },
            target,
            true,
        );

        assert_eq!(outcome, Ok(FleetOrderOutcome::Joined(target)));
        assert_eq!(hulls(&setup.world, mover), [20]);
        assert_eq!(hulls(&setup.world, target), [40, 10, 30]);
        assert_eq!(transport.cargo(mover), [troop]);
    }

    // FUN_00552300: a ship's cargo travels with it, so the squadrons aboard
    // the moved ships go with them and the others stay.
    #[test]
    fn moved_ships_take_the_squadrons_aboard_them() {
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let target = fleet(&mut setup, here, &[40], true);
        setup.world.number_ships();
        let ids = setup.world.fleets[mover]
            .capital_ships
            .iter()
            .map(|ship| ship.id)
            .collect::<Vec<_>>();
        for (&carrier, count) in ids.iter().zip([1, 2]) {
            setup.world.fleets[mover].fighters.push(FighterEntry {
                class: crate::ids::FighterKey::default(),
                count,
                carrier: Some(carrier),
                damage: None,
                ids: Vec::new(),
            });
        }
        let mut transport = TroopTransportState::default();
        let chosen = roster(&setup.world, mover).unwrap();
        let outcome = join_fleet(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            &FleetMover::Ships {
                fleet: mover,
                ships: vec![0],
                roster: chosen,
            },
            target,
            true,
        );
        assert_eq!(outcome, Ok(FleetOrderOutcome::Joined(target)));
        let carried = |fleet: FleetKey| {
            setup.world.fleets[fleet]
                .fighters
                .iter()
                .map(|entry| (entry.carrier, entry.count))
                .collect::<Vec<_>>()
        };
        assert_eq!(carried(target), [(Some(ids[0]), 1)]);
        assert_eq!(carried(mover), [(Some(ids[1]), 2)]);
    }

    // FUN_005f5100 / FUN_005f5060: a container's children sit in an AVL
    // tree by key; A0 fleet3/05, 10 list a joined older ship first.
    #[test]
    fn a_joined_ship_takes_its_place_by_number_in_the_fleet() {
        let mut setup = setup();
        let (here, mut transport) = (setup.here, TroopTransportState::default());
        let older = fleet(&mut setup, here, &[10, 20], true);
        let newer = fleet(&mut setup, here, &[30], true);
        setup.world.number_ships();
        let chosen = roster(&setup.world, older).unwrap();
        let outcome = join_fleet(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            &FleetMover::Ships {
                fleet: older,
                ships: vec![0],
                roster: chosen,
            },
            newer,
            true,
        );
        assert_eq!(outcome, Ok(FleetOrderOutcome::Joined(newer)));
        assert_eq!(hulls(&setup.world, newer), [10, 30]);
        // The rest of the older fleet merges in by number too.
        let outcome = join_fleet(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            &FleetMover::Fleet(older),
            newer,
            true,
        );
        assert_eq!(outcome, Ok(FleetOrderOutcome::Joined(newer)));
        assert_eq!(hulls(&setup.world, newer), [10, 20, 30]);
    }

    // A character's container is its ship (FUN_00500b40), so the
    // characters aboard the moved ships go with them and the others stay.
    #[test]
    fn moved_ships_take_the_characters_aboard_them() {
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let target = fleet(&mut setup, here, &[40], true);
        setup.world.number_ships();
        let ids = setup.world.fleets[mover]
            .capital_ships
            .iter()
            .map(|ship| ship.id)
            .collect::<Vec<_>>();
        let characters = ids
            .iter()
            .map(|&ship| {
                let key = setup.world.characters.insert(Character {
                    is_alliance: true,
                    current_fleet: Some(mover),
                    current_system: Some(here),
                    ship: Some(ship),
                    ..Default::default()
                });
                setup.world.fleets[mover].characters.push(key);
                key
            })
            .collect::<Vec<_>>();
        let mut transport = TroopTransportState::default();
        let chosen = roster(&setup.world, mover).unwrap();
        let outcome = join_fleet(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            &FleetMover::Ships {
                fleet: mover,
                ships: vec![0],
                roster: chosen,
            },
            target,
            true,
        );
        assert_eq!(outcome, Ok(FleetOrderOutcome::Joined(target)));
        assert_eq!(setup.world.fleets[target].characters, [characters[0]]);
        assert_eq!(setup.world.fleets[mover].characters, [characters[1]]);
        assert_eq!(
            setup.world.characters[characters[0]].current_fleet,
            Some(target)
        );
        assert_eq!(setup.world.characters[characters[0]].ship, Some(ids[0]));
    }

    // A merge keeps each squadron on its ship: entries of one class on
    // different ships stay apart, those on the same ship merge.
    #[test]
    fn a_merge_keeps_each_squadron_on_its_ship() {
        let mut setup = setup();
        let here = setup.here;
        let from = fleet(&mut setup, here, &[10], true);
        let to = fleet(&mut setup, here, &[20], true);
        let class = crate::ids::FighterKey::default();
        setup.world.fleets[from].fighters = vec![
            FighterEntry {
                class,
                count: 1,
                carrier: Some(1),
                damage: None,
                ids: Vec::new(),
            },
            FighterEntry {
                class,
                count: 2,
                carrier: Some(2),
                damage: None,
                ids: Vec::new(),
            },
        ];
        setup.world.fleets[to].fighters = vec![FighterEntry {
            class,
            count: 3,
            carrier: Some(2),
            damage: None,
            ids: Vec::new(),
        }];
        let mut transport = TroopTransportState::default();
        merge_fleet_into(&mut setup.world, &mut transport, from, to);
        assert_eq!(
            setup.world.fleets[to]
                .fighters
                .iter()
                .map(|entry| (entry.carrier, entry.count))
                .collect::<Vec<_>>(),
            [(Some(2), 5), (Some(1), 1)]
        );
    }

    // FUN_004fe630: a fleet whose last ship leaves disbands, so moving every
    // ship moves the fleet's contents with them.
    #[test]
    fn moving_every_ship_of_a_fleet_onto_another_disbands_it() {
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let target = fleet(&mut setup, here, &[40], true);
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, mover);

        let chosen = roster(&setup.world, mover).unwrap();
        join_fleet(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            &FleetMover::Ships {
                fleet: mover,
                ships: vec![0, 1],
                roster: chosen,
            },
            target,
            true,
        )
        .unwrap();

        assert!(!setup.world.fleets.contains_key(mover));
        assert_eq!(hulls(&setup.world, target), [40, 10, 20]);
        assert_eq!(transport.cargo(target), [troop]);
    }

    // FUN_00553aa0: a move into the mover's own fleet is refused 0x26.
    #[test]
    fn a_fleet_or_its_ships_cannot_move_into_that_fleet() {
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let mut transport = TroopTransportState::default();
        let mut movement = MovementState::new();

        let chosen = roster(&setup.world, mover).unwrap();
        for selection in [
            FleetMover::Fleet(mover),
            FleetMover::Ships {
                fleet: mover,
                ships: vec![1],
                roster: chosen,
            },
        ] {
            assert_eq!(
                join_fleet(
                    &mut setup.world,
                    &mut movement,
                    &mut transport,
                    &selection,
                    mover,
                    true
                ),
                Err(FleetOrderError::IntoItself)
            );
        }
        assert_eq!(hulls(&setup.world, mover), [10, 20]);
    }

    // FUN_004fe0d0 → FUN_00553410: another side's fleet, or one en route,
    // refuses the movers.
    #[test]
    fn another_sides_fleet_or_one_in_hyperspace_refuses_a_join() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let mover = fleet(&mut setup, here, &[10], true);
        let enemy = fleet(&mut setup, here, &[20], false);
        let leaving = fleet(&mut setup, here, &[30], true);
        let mut movement = MovementState::new();
        assert!(crate::movement::begin_fleet_transit(
            &mut movement,
            &mut setup.world,
            leaving,
            there,
            5
        ));
        let mut transport = TroopTransportState::default();
        let mut join = |world: &mut GameWorld, target| {
            join_fleet(
                world,
                &mut movement,
                &mut transport,
                &FleetMover::Fleet(mover),
                target,
                true,
            )
        };

        assert_eq!(
            join(&mut setup.world, enemy),
            Err(FleetOrderError::OtherSideDestination)
        );
        assert_eq!(
            join(&mut setup.world, leaving),
            Err(FleetOrderError::DestinationInTransit)
        );
        assert_eq!(hulls(&setup.world, mover), [10]);
    }

    // Manual p. 121: a fleet in hyperspace cannot receive orders.
    #[test]
    fn a_fleet_in_hyperspace_takes_no_join_or_create_fleet_order() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let target = fleet(&mut setup, there, &[30], true);
        let mut movement = MovementState::new();
        assert!(crate::movement::begin_fleet_transit(
            &mut movement,
            &mut setup.world,
            mover,
            there,
            5
        ));
        let mut transport = TroopTransportState::default();

        assert_eq!(
            join_fleet(
                &mut setup.world,
                &mut movement,
                &mut transport,
                &FleetMover::Fleet(mover),
                target,
                true
            ),
            Err(FleetOrderError::InTransit)
        );
        let chosen = roster(&setup.world, mover).unwrap();
        assert_eq!(
            create_fleet(
                &mut setup.world,
                &movement,
                &mut transport,
                mover,
                &[0],
                chosen,
                true
            ),
            Err(FleetOrderError::InTransit)
        );
    }

    #[test]
    fn another_sides_fleet_takes_no_join_or_create_fleet_order() {
        // FUN_004f9860: the order's side.
        let mut setup = setup();
        let here = setup.here;
        let mover = fleet(&mut setup, here, &[10, 20], false);
        let target = fleet(&mut setup, here, &[30], false);
        let mut transport = TroopTransportState::default();

        assert_eq!(
            join_fleet(
                &mut setup.world,
                &mut MovementState::new(),
                &mut transport,
                &FleetMover::Fleet(mover),
                target,
                true
            ),
            Err(FleetOrderError::WrongFaction)
        );
        let chosen = roster(&setup.world, mover).unwrap();
        assert_eq!(
            create_fleet(
                &mut setup.world,
                &MovementState::new(),
                &mut transport,
                mover,
                &[0],
                chosen,
                true
            ),
            Err(FleetOrderError::WrongFaction)
        );
    }

    // FUN_00556390 across systems: the movers travel, and (port) join the
    // target when they arrive.
    #[test]
    fn a_fleet_moved_onto_a_fleet_elsewhere_departs_marked_to_join_it() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let mover = fleet(&mut setup, here, &[10], true);
        let target = fleet(&mut setup, there, &[30], true);
        let mut movement = MovementState::new();

        let outcome = join_fleet(
            &mut setup.world,
            &mut movement,
            &mut TroopTransportState::default(),
            &FleetMover::Fleet(mover),
            target,
            true,
        );

        assert_eq!(outcome, Ok(FleetOrderOutcome::Departed(mover)));
        let order = movement.get(mover).unwrap();
        assert_eq!((order.destination, order.join), (there, Some(target)));
        assert_eq!(hulls(&setup.world, target), [30]);
    }

    #[test]
    fn ships_moved_onto_a_fleet_elsewhere_split_off_and_depart_alone() {
        // FUN_004ffc90 routes each ship; port: the ships leave as one fleet.
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let mover = fleet(&mut setup, here, &[10, 20], true);
        let target = fleet(&mut setup, there, &[30], true);
        let mut movement = MovementState::new();
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, mover);

        let chosen = roster(&setup.world, mover).unwrap();
        let outcome = join_fleet(
            &mut setup.world,
            &mut movement,
            &mut transport,
            &FleetMover::Ships {
                fleet: mover,
                ships: vec![1],
                roster: chosen,
            },
            target,
            true,
        );

        let Ok(FleetOrderOutcome::Departed(departing)) = outcome else {
            panic!("the ship departs: {outcome:?}");
        };
        assert_ne!(departing, mover);
        assert_eq!(hulls(&setup.world, mover), [10]);
        assert_eq!(hulls(&setup.world, departing), [20]);
        assert_eq!(movement.get(departing).unwrap().join, Some(target));
        assert!(!movement.is_in_transit(mover));
        assert_eq!(transport.cargo(mover), [troop]);
        assert!(setup.world.systems[here].fleets.contains(&mover));
        assert!(!setup.world.systems[here].fleets.contains(&departing));
    }

    /// Give `fleet`'s ship at `index` a class of `troop_capacity` (and the
    /// Death Star's record id when `death_star`).
    fn reclass(
        setup: &mut Setup,
        fleet: FleetKey,
        index: usize,
        troop_capacity: u32,
        death_star: bool,
    ) {
        let class = setup.world.capital_ship_classes.insert(CapitalShipClass {
            dat_id: DatId::new(if death_star {
                crate::world::DEATH_STAR_CLASS_ID
            } else {
                0x2000_0000 + troop_capacity
            }),
            is_alliance: setup.world.fleets[fleet].is_alliance,
            hull: 100,
            hyperdrive: 80,
            troop_capacity,
            ..CapitalShipClass::default()
        });
        setup.world.fleets[fleet].capital_ships[index].class = class;
    }

    // port: the fleet's cargo rides the ships; the excess the staying ships
    // cannot hold would be lost (destroy_untransportable_cargo), so it goes
    // with the ships that leave, the last in key order first.
    #[test]
    fn a_split_hands_the_regiments_the_staying_ships_cannot_carry_to_the_ships_that_leave() {
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20, 30], true);
        reclass(&mut setup, source, 0, 0, false);
        let mut transport = TroopTransportState::default();
        let mut troops: Vec<_> = (0..4)
            .map(|_| {
                let troop = setup.world.troops.insert(TroopUnit {
                    class_dat_id: DatId::new(0x1000_0001),
                    is_alliance: true,
                    regiment_strength: 100,
                });
                setup.world.systems[here].ground_units.push(troop);
                troop
            })
            .collect();
        troops.sort_unstable();
        // Loaded by order where the fleet orbits.
        transport.embark(&mut setup.world, source, &troops).unwrap();
        let chosen = roster(&setup.world, source).unwrap();

        let created = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut transport,
            source,
            &[1, 2],
            chosen,
            true,
        )
        .unwrap();

        assert_eq!(hulls(&setup.world, source), [10]);
        assert!(transport.cargo(source).is_empty());
        assert_eq!(transport.cargo(created), troops.as_slice());
        // FUN_00508660: the new fleet joins its system.
        assert_eq!(
            setup.world.systems[here].last_arrival,
            Some(crate::dat::Faction::Alliance)
        );
        assert!(transport
            .destroy_untransportable_cargo(&mut setup.world)
            .is_empty());
    }

    #[test]
    fn a_split_keeps_what_the_staying_ships_can_carry_counting_regiments_on_their_way() {
        // port: as above; a regiment travelling to board keeps its room
        // (incoming_count, FUN_00556390).
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut transport = TroopTransportState::default();
        let mut aboard: Vec<_> = (0..3)
            .map(|_| embark(&mut setup, &mut transport, source))
            .collect();
        aboard.sort_unstable();
        setup.world.systems[there].control = ControlKind::Controlled(crate::dat::Faction::Alliance);
        let walker = setup.world.troops.insert(TroopUnit {
            class_dat_id: DatId::new(0x1000_0001),
            is_alliance: true,
            regiment_strength: 100,
        });
        setup.world.systems[there].ground_units.push(walker);
        transport
            .move_regiment(
                &mut setup.world,
                &MovementState::new(),
                &std::collections::HashSet::new(),
                walker,
                crate::troop_transport::RegimentTarget::Fleet(source),
                0,
            )
            .unwrap();
        assert_eq!(transport.incoming_count(source), 1);
        let chosen = roster(&setup.world, source).unwrap();

        let created = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut transport,
            source,
            &[1],
            chosen,
            true,
        )
        .unwrap();

        // Room 2 for the staying ship, one held for the walker.
        assert_eq!(transport.cargo(source), &aboard[..1]);
        assert_eq!(transport.cargo(created), &aboard[1..]);
    }

    // FUN_005073d0 refuses a destroyed destination; port: the undone split
    // gives the cargo it took back.
    #[test]
    fn a_refused_departure_gives_back_the_regiments_its_ships_took() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20], true);
        reclass(&mut setup, source, 0, 0, false);
        let mut transport = TroopTransportState::default();
        let mut troops: Vec<_> = (0..2)
            .map(|_| embark(&mut setup, &mut transport, source))
            .collect();
        troops.sort_unstable();
        setup.world.systems[there].is_destroyed = true;
        let fleets_before = setup.world.fleets.len();
        let chosen = roster(&setup.world, source).unwrap();

        let outcome = move_ships_to_system(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            source,
            &[1],
            chosen,
            there,
            true,
        );

        assert!(
            matches!(outcome, Err(FleetOrderError::Dispatch(_))),
            "{outcome:?}"
        );
        assert_eq!(setup.world.fleets.len(), fleets_before);
        assert_eq!(hulls(&setup.world, source), [10, 20]);
        assert_eq!(transport.cargo(source), troops.as_slice());
        assert_eq!(transport.fleet_keys(), [source]);

        // A Death Star among the refused ships keeps its flag on the fleet.
        reclass(&mut setup, source, 1, 2, true);
        setup.world.fleets[source].has_death_star = true;
        let chosen = roster(&setup.world, source).unwrap();
        let refused = move_ships_to_system(
            &mut setup.world,
            &mut MovementState::new(),
            &mut transport,
            source,
            &[1],
            chosen,
            there,
            true,
        );
        assert!(refused.is_err());
        assert!(setup.world.fleets[source].has_death_star);
    }

    // port: the Death Star is one of the fleet's capital ships when its
    // class is (CapitalShipClass::is_death_star); its flag follows it.
    #[test]
    fn a_death_star_ship_split_off_takes_the_death_star_flag_with_it() {
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20], true);
        reclass(&mut setup, source, 1, 0, true);
        setup.world.fleets[source].has_death_star = true;
        let mut transport = TroopTransportState::default();
        let chosen = roster(&setup.world, source).unwrap();

        let created = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut transport,
            source,
            &[1],
            chosen,
            true,
        )
        .unwrap();

        assert!(!setup.world.fleets[source].has_death_star);
        assert!(setup.world.fleets[created].has_death_star);

        // Its escort split off leaves the flag where the Death Star is.
        let escort = fleet(&mut setup, here, &[30], true);
        let ship = setup.world.fleets[escort].capital_ships[0].clone();
        setup.world.fleets[created].capital_ships.push(ship);
        let chosen = roster(&setup.world, created).unwrap();
        let other = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut transport,
            created,
            &[1],
            chosen,
            true,
        )
        .unwrap();
        assert!(setup.world.fleets[created].has_death_star);
        assert!(!setup.world.fleets[other].has_death_star);
    }

    // port: an order keeps the indices it was chosen with; a ship lost or
    // gained since would make them name other ships.
    #[test]
    fn a_ship_order_whose_fleet_changed_since_it_was_chosen_is_refused() {
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20, 30], true);
        let target = fleet(&mut setup, here, &[40], true);
        let chosen = roster(&setup.world, source).unwrap();
        setup.world.fleets[source].capital_ships.remove(0);
        let mut transport = TroopTransportState::default();
        let mut movement = MovementState::new();
        let mover = FleetMover::Ships {
            fleet: source,
            ships: vec![1],
            roster: chosen,
        };

        assert_eq!(
            join_fleet(
                &mut setup.world,
                &mut movement,
                &mut transport,
                &mover,
                target,
                true
            ),
            Err(FleetOrderError::ShipsChanged)
        );
        assert_eq!(
            create_fleet(
                &mut setup.world,
                &movement,
                &mut transport,
                source,
                &[1],
                chosen,
                true
            ),
            Err(FleetOrderError::ShipsChanged)
        );
        assert_eq!(
            move_ships_to_system(
                &mut setup.world,
                &mut movement,
                &mut transport,
                source,
                &[1],
                chosen,
                here,
                true
            ),
            Err(FleetOrderError::ShipsChanged)
        );
        assert_eq!(hulls(&setup.world, source), [20, 30]);

        // A ship destroyed in place keeps the roster but cannot move.
        setup.world.fleets[source].capital_ships[1].alive = false;
        let chosen = roster(&setup.world, source).unwrap();
        assert_eq!(
            create_fleet(
                &mut setup.world,
                &movement,
                &mut transport,
                source,
                &[1],
                chosen,
                true
            ),
            Err(FleetOrderError::MissingShip)
        );
    }

    #[test]
    fn validating_a_join_reports_its_refusal_or_destination_and_changes_nothing() {
        // FUN_00553aa0, FUN_00553410, FUN_005073d0 as join_fleet.
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20], true);
        let beside = fleet(&mut setup, here, &[30], true);
        let away = fleet(&mut setup, there, &[40], true);
        let movement = MovementState::new();
        let chosen = roster(&setup.world, source).unwrap();
        let ship = FleetMover::Ships {
            fleet: source,
            ships: vec![1],
            roster: chosen,
        };
        let before = setup.world.clone();

        let check = |world: &GameWorld, mover: &FleetMover, target| {
            validate_join(world, &movement, mover, target, true)
        };
        assert_eq!(
            check(&setup.world, &FleetMover::Fleet(source), beside),
            Ok(here)
        );
        assert_eq!(check(&setup.world, &ship, away), Ok(there));
        assert_eq!(
            check(&setup.world, &FleetMover::Fleet(source), source),
            Err(FleetOrderError::IntoItself)
        );
        setup.world.systems[there].is_destroyed = true;
        for mover in [FleetMover::Fleet(source), ship.clone()] {
            assert_eq!(
                check(&setup.world, &mover, away),
                Err(FleetOrderError::Dispatch(
                    FleetDispatchError::DestinationDestroyed
                )),
                "{mover:?}"
            );
        }
        setup.world.systems[there].is_destroyed = false;
        assert_eq!(setup.world.fleets.len(), before.fleets.len());
        assert_eq!(
            setup.world.systems[here].fleets,
            before.systems[here].fleets
        );
        assert_eq!(hulls(&setup.world, source), [10, 20]);
    }

    // FUN_00487cc0: Move asks only when leaving a blockaded system of the
    // fleet's side; Confirmed Move always asks.
    #[test]
    fn a_join_asks_first_when_confirmed_or_leaving_a_blockaded_system() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        setup.world.systems[here].control = ControlKind::Controlled(crate::dat::Faction::Alliance);
        let mover = fleet(&mut setup, here, &[10], true);
        let beside = fleet(&mut setup, here, &[20], true);
        let away = fleet(&mut setup, there, &[30], true);
        let open = HashSet::new();
        let blockaded = HashSet::from([here]);
        let asks = |blockaded: &HashSet<SystemKey>, target, confirmed| {
            join_confirms(&setup.world, blockaded, mover, target, confirmed)
        };

        assert!(!asks(&open, away, false));
        assert!(asks(&blockaded, away, false));
        assert!(!asks(&blockaded, beside, false));
        assert!(asks(&open, beside, true));
        assert!(!asks(&blockaded, FleetKey::default(), false));
    }

    // FUN_005073d0: a destroyed destination refuses (0x22); the refused
    // split is undone.
    #[test]
    fn ships_whose_departure_is_refused_stay_where_they_were() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let mover = fleet(&mut setup, here, &[10, 20, 30], true);
        setup.world.systems[there].is_destroyed = true;
        let fleets_before = setup.world.fleets.len();
        let mut movement = MovementState::new();

        let chosen = roster(&setup.world, mover).unwrap();
        let outcome = move_ships_to_system(
            &mut setup.world,
            &mut movement,
            &mut TroopTransportState::default(),
            mover,
            &[1],
            chosen,
            there,
            true,
        );

        assert_eq!(
            outcome,
            Err(FleetOrderError::Dispatch(
                FleetDispatchError::DestinationDestroyed
            ))
        );
        assert_eq!(hulls(&setup.world, mover), [10, 20, 30]);
        assert_eq!(setup.world.fleets.len(), fleets_before);
        assert_eq!(setup.world.systems[here].fleets, [mover]);
        assert!(movement.is_empty());
    }

    // FUN_00552300 -> FUN_005097d0: a ship's Move to its own system goes
    // into the side's bit-1 spare there, which stays the spare once it holds
    // ships (FUN_0050bc60 clears the bit only from a destroyed one). A0
    // 2026-11-13-drag/05-06 make Fleet 4 of the first such move; 22-23 move
    // a ship of that spare (Fleet 6) to its own system, and nothing happens.
    #[test]
    fn a_ships_move_to_its_own_system_fills_the_spare_which_keeps_its_own_ships() {
        let mut setup = setup();
        let here = setup.here;
        let first = fleet(&mut setup, here, &[10, 20], true);
        let second = fleet(&mut setup, here, &[30, 40], true);
        let mut transport = TroopTransportState::default();
        let mut move_here = |world: &mut GameWorld, fleet, ships: &[usize]| {
            let chosen = roster(world, fleet).unwrap();
            move_ships_to_system(
                world,
                &mut MovementState::new(),
                &mut transport,
                fleet,
                ships,
                chosen,
                here,
                true,
            )
        };

        // No spare yet: the ship forms one.
        let created = match move_here(&mut setup.world, first, &[1]) {
            Ok(FleetOrderOutcome::Created(created)) => created,
            other => panic!("{other:?}"),
        };
        assert_eq!(setup.world.ship_spare(here, true), Some(created));
        assert_eq!(hulls(&setup.world, created), [20]);

        // The next ship there joins that spare.
        assert_eq!(
            move_here(&mut setup.world, second, &[0]),
            Ok(FleetOrderOutcome::Joined(created))
        );
        assert_eq!(hulls(&setup.world, created), [20, 30]);
        assert_eq!(hulls(&setup.world, second), [40]);

        // A ship of the spare itself stays where it is.
        let fleets = setup.world.fleets.len();
        assert_eq!(
            move_here(&mut setup.world, created, &[0]),
            Ok(FleetOrderOutcome::Joined(created))
        );
        assert_eq!(hulls(&setup.world, created), [20, 30]);
        assert_eq!(setup.world.fleets.len(), fleets);
        assert_eq!(setup.world.ship_spare(here, true), Some(created));
    }

    // FUN_00580b00 → FUN_00509b40: Create Fleet puts the selected ships in a
    // new fleet of their side in their system.
    #[test]
    fn create_fleet_puts_the_selected_ships_in_a_new_fleet_in_their_system() {
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20, 30], true);
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, source);

        let chosen = roster(&setup.world, source).unwrap();
        let created = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut transport,
            source,
            &[0, 2],
            chosen,
            true,
        )
        .unwrap();

        let world = &setup.world;
        assert_ne!(created, source);
        assert_eq!(hulls(world, source), [20]);
        assert_eq!(hulls(world, created), [10, 30]);
        assert_eq!(world.fleets[created].location, here);
        assert!(world.fleets[created].is_alliance);
        let mut expected = vec![source, created];
        expected.sort_unstable();
        assert_eq!(world.systems[here].fleets, expected);
        assert_eq!(transport.cargo(source), [troop]);
    }

    #[test]
    fn a_ship_keeps_its_id_in_the_fleet_it_leaves_for() {
        // port: the AI's per-ship records follow a ship by its id
        // (GameWorld::number_ships).
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20, 30], true);
        setup.world.number_ships();
        let before: Vec<u64> = setup.world.fleets[source]
            .capital_ships
            .iter()
            .map(|s| s.id)
            .collect();
        let chosen = roster(&setup.world, source).unwrap();
        let created = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut TroopTransportState::default(),
            source,
            &[0, 2],
            chosen,
            true,
        )
        .unwrap();
        let ids = |f: FleetKey| -> Vec<u64> {
            setup.world.fleets[f]
                .capital_ships
                .iter()
                .map(|s| s.id)
                .collect()
        };
        assert_eq!(ids(created), vec![before[0], before[2]]);
        assert_eq!(ids(source), vec![before[1]]);
    }

    #[test]
    fn the_create_fleet_check_refuses_what_create_fleet_refuses() {
        // check_create_fleet is create_fleet's validation without its
        // effect.
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20], true);
        let chosen = roster(&setup.world, source).unwrap();
        let movement = MovementState::new();
        let check = |ships: &[usize], roster: u64, side: bool| {
            check_create_fleet(&setup.world, &movement, source, ships, roster, side)
        };
        assert_eq!(check(&[1], chosen, true), Ok(()));
        assert_eq!(
            check(&[1], chosen, false),
            Err(FleetOrderError::WrongFaction)
        );
        assert!(check(&[2], chosen, true).is_err());
        assert!(check(&[], chosen, true).is_err());
        assert_eq!(
            check(&[1], chosen ^ 1, true),
            Err(FleetOrderError::ShipsChanged)
        );
        assert_eq!(setup.world.fleets[source].capital_ships.len(), 2);
    }

    // FUN_004fe630: when every ship leaves, the old fleet disbands and its
    // contents go with the ships.
    #[test]
    fn create_fleet_of_every_ship_replaces_the_fleet_and_keeps_its_contents() {
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, source);

        let chosen = roster(&setup.world, source).unwrap();
        let created = create_fleet(
            &mut setup.world,
            &MovementState::new(),
            &mut transport,
            source,
            &[1, 0],
            chosen,
            true,
        )
        .unwrap();

        assert!(!setup.world.fleets.contains_key(source));
        assert_eq!(hulls(&setup.world, created), [10, 20]);
        assert_eq!(setup.world.systems[here].fleets, [created]);
        assert_eq!(transport.cargo(created), [troop]);
    }

    #[test]
    fn create_fleet_refuses_a_selection_that_names_no_ship_of_the_fleet() {
        // port: the selection's own check.
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut transport = TroopTransportState::default();

        let chosen = roster(&setup.world, source).unwrap();
        for ships in [&[][..], &[2], &[0, 0]] {
            assert_eq!(
                create_fleet(
                    &mut setup.world,
                    &MovementState::new(),
                    &mut transport,
                    source,
                    ships,
                    chosen,
                    true
                ),
                Err(FleetOrderError::MissingShip),
                "{ships:?}"
            );
        }
        assert_eq!(setup.world.fleets.len(), 1);
    }

    // FUN_00507750: a system holds no capital ships, so a ship's move to
    // another system departs as a fleet of its own (FUN_005097d0).
    #[test]
    fn a_ships_move_to_another_system_departs_as_a_fleet_of_its_own() {
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut movement = MovementState::new();

        let chosen = roster(&setup.world, source).unwrap();
        let outcome = move_ships_to_system(
            &mut setup.world,
            &mut movement,
            &mut TroopTransportState::default(),
            source,
            &[0],
            chosen,
            there,
            true,
        );

        let Ok(FleetOrderOutcome::Departed(departing)) = outcome else {
            panic!("the ship departs: {outcome:?}");
        };
        assert_eq!(hulls(&setup.world, departing), [10]);
        assert_eq!(hulls(&setup.world, source), [20]);
        let order = movement.get(departing).unwrap();
        assert_eq!((order.destination, order.join), (there, None));
    }

    /// Run `movement` until its orders arrive, applying each arrival.
    fn arrive_all(world: &mut GameWorld, movement: &mut MovementState) {
        let mut transport = TroopTransportState::default();
        for tick in 1..=1000 {
            let events = [crate::tick::TickEvent { tick }];
            for arrival in crate::movement::MovementSystem::advance(movement, &events) {
                crate::movement::apply_fleet_arrival(world, movement, &mut transport, &arrival);
            }
            if movement.is_empty() {
                return;
            }
        }
        panic!("the orders never arrive");
    }

    fn move_into_spare(
        world: &mut GameWorld,
        movement: &mut MovementState,
        fleet: FleetKey,
        ships: &[usize],
        to: SystemKey,
    ) -> Result<FleetOrderOutcome, FleetOrderError> {
        let chosen = roster(world, fleet).unwrap();
        move_ships_into_spare(
            world,
            movement,
            &mut TroopTransportState::default(),
            fleet,
            ships,
            chosen,
            to,
            true,
        )
    }

    #[test]
    fn ships_moved_on_their_own_join_the_side_s_spare_where_they_arrive() {
        // FUN_00552300: a capital ship's Move 0x201 to a system lands in
        // the side's bit-1 spare there (FUN_005097d0), which keeps taking
        // the ships moved to it (FUN_0050bc60 leaves a spare holding ships
        // its bit).
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let spare = fleet(&mut setup, there, &[50], true);
        setup.world.set_ship_spare(there, true, spare);
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut movement = MovementState::new();

        let outcome = move_into_spare(&mut setup.world, &mut movement, source, &[0], there);
        let Ok(FleetOrderOutcome::Departed(departing)) = outcome else {
            panic!("the ship departs: {outcome:?}");
        };
        assert_eq!(movement.get(departing).unwrap().join, Some(departing));
        arrive_all(&mut setup.world, &mut movement);

        assert_eq!(hulls(&setup.world, spare), [50, 10]);
        assert!(!setup.world.fleets.contains_key(departing));
        assert_eq!(hulls(&setup.world, source), [20]);
        assert_eq!(setup.world.ship_spare(there, true), Some(spare));
    }

    #[test]
    fn ships_moved_on_their_own_where_no_spare_is_become_the_spare_the_next_ones_join() {
        // FUN_00552300 -> FUN_005097d0: with no spare holding ships the
        // first ships make the system's spare (the port has no empty
        // spare); the next ships moved there join them.
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20, 30], true);
        let mut movement = MovementState::new();

        let Ok(FleetOrderOutcome::Departed(first)) =
            move_into_spare(&mut setup.world, &mut movement, source, &[0], there)
        else {
            panic!("the first ship departs");
        };
        arrive_all(&mut setup.world, &mut movement);
        assert_eq!(setup.world.ship_spare(there, true), Some(first));

        // Every ship left: they leave as a new fleet and the emptied one
        // disbands (FUN_004fe630; fleet-join-split.md "A Create Fleet of
        // every ship in a fleet empties it, so it disbands").
        let Ok(FleetOrderOutcome::Departed(second)) =
            move_into_spare(&mut setup.world, &mut movement, source, &[0, 1], there)
        else {
            panic!("the other ships depart");
        };
        assert_ne!(second, source);
        assert!(!setup.world.fleets.contains_key(source));
        arrive_all(&mut setup.world, &mut movement);
        assert_eq!(hulls(&setup.world, first), [10, 20, 30]);
        assert!(!setup.world.fleets.contains_key(source));
        let fleets_there = setup.world.systems[there].fleets.clone();
        assert_eq!(fleets_there, [first]);
    }

    #[test]
    fn a_fleet_moved_as_a_fleet_stays_apart_from_the_spare_where_it_arrives() {
        // The fleet as the Move's object (FUN_004b0f90, FUN_004c94c0
        // +0x54) goes into the system itself (FUN_00556390), not into the
        // spare.
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let spare = fleet(&mut setup, there, &[50], true);
        setup.world.set_ship_spare(there, true, spare);
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut movement = MovementState::new();
        let chosen = roster(&setup.world, source).unwrap();
        move_ships_to_system(
            &mut setup.world,
            &mut movement,
            &mut TroopTransportState::default(),
            source,
            &[0, 1],
            chosen,
            there,
            true,
        )
        .unwrap();
        arrive_all(&mut setup.world, &mut movement);
        assert_eq!(hulls(&setup.world, spare), [50]);
        assert_eq!(hulls(&setup.world, source), [10, 20]);
        assert_eq!(setup.world.ship_spare(there, true), Some(spare));
    }

    #[test]
    fn a_ships_move_to_its_own_system_makes_it_a_fleet_there() {
        // FUN_00507750 refuses the ship; the side's spare takes it.
        let mut setup = setup();
        let here = setup.here;
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut movement = MovementState::new();

        let chosen = roster(&setup.world, source).unwrap();
        let outcome = move_ships_to_system(
            &mut setup.world,
            &mut movement,
            &mut TroopTransportState::default(),
            source,
            &[1],
            chosen,
            here,
            true,
        );

        let Ok(FleetOrderOutcome::Created(created)) = outcome else {
            panic!("the ship forms a fleet: {outcome:?}");
        };
        assert_eq!(hulls(&setup.world, created), [20]);
        assert!(movement.is_empty());
    }

    #[test]
    fn create_fleet_of_every_ship_for_elsewhere_leaves_as_a_new_fleet_and_the_old_disbands() {
        // fleet-join-split.md: Create Fleet (0x270) moves the ships into
        // the side's spare (FUN_00509b40), a new fleet, and "a Create Fleet
        // of every ship in a fleet empties it, so it disbands"
        // (FUN_004fe630). The AI's Create Fleet with a destination
        // (FUN_004782a0 -> FUN_00479220) takes that path.
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20], true);
        let mut movement = MovementState::new();
        let mut transport = TroopTransportState::default();
        let troop = embark(&mut setup, &mut transport, source);
        let chosen = roster(&setup.world, source).unwrap();

        let outcome = create_fleet_for(
            &mut setup.world,
            &mut movement,
            &mut transport,
            source,
            &[0, 1],
            chosen,
            there,
            true,
        );

        let Ok(FleetOrderOutcome::Departed(departing)) = outcome else {
            panic!("the ships depart: {outcome:?}");
        };
        assert_ne!(departing, source);
        assert!(!setup.world.fleets.contains_key(source));
        assert_eq!(setup.world.systems[here].fleets, Vec::<FleetKey>::new());
        assert_eq!(hulls(&setup.world, departing), [10, 20]);
        assert_eq!(transport.cargo(departing), [troop]);
        assert!(movement.get(departing).is_some());
    }

    #[test]
    fn create_fleet_of_every_ship_for_a_refused_destination_changes_nothing() {
        // FUN_005073d0: a destroyed destination refuses (0x22); the fleet
        // keeps its ships and stays.
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let source = fleet(&mut setup, here, &[10, 20], true);
        setup.world.systems[there].is_destroyed = true;
        let mut movement = MovementState::new();
        let chosen = roster(&setup.world, source).unwrap();

        let outcome = create_fleet_for(
            &mut setup.world,
            &mut movement,
            &mut TroopTransportState::default(),
            source,
            &[0, 1],
            chosen,
            there,
            true,
        );

        assert_eq!(
            outcome,
            Err(FleetOrderError::Dispatch(
                FleetDispatchError::DestinationDestroyed
            ))
        );
        assert_eq!(setup.world.systems[here].fleets, [source]);
        assert_eq!(hulls(&setup.world, source), [10, 20]);
        assert!(movement.is_empty());
    }

    #[test]
    fn a_fleet_moved_whole_to_a_fleet_elsewhere_reports_a_refused_departure() {
        // FUN_005073d0: a destroyed destination refuses (0x22).
        let mut setup = setup();
        let (here, there) = (setup.here, setup.there);
        let mover = fleet(&mut setup, here, &[10], true);
        let target = fleet(&mut setup, there, &[30], true);
        setup.world.systems[there].is_destroyed = true;
        let mut movement = MovementState::new();

        assert_eq!(
            join_fleet(
                &mut setup.world,
                &mut movement,
                &mut TroopTransportState::default(),
                &FleetMover::Fleet(mover),
                target,
                true
            ),
            Err(FleetOrderError::Dispatch(
                FleetDispatchError::DestinationDestroyed
            ))
        );
        assert!(movement.is_empty());
        assert_eq!(setup.world.systems[here].fleets, [mover]);
    }

    #[test]
    fn each_refusal_reads_as_a_message_line() {
        // port: the message log's wording.
        assert_eq!(
            FleetOrderError::IntoItself.to_string(),
            "a fleet cannot move into itself"
        );
        assert_eq!(
            FleetOrderError::OtherSideDestination.to_string(),
            "the destination belongs to another side"
        );
        assert_eq!(
            FleetOrderError::DestinationInTransit.to_string(),
            "the destination fleet is in hyperspace"
        );
        assert_eq!(
            FleetOrderError::InTransit.to_string(),
            "fleet is in hyperspace"
        );
        assert_eq!(
            FleetOrderError::MissingShip.to_string(),
            "the ship is no longer in the fleet"
        );
        assert_eq!(
            FleetOrderError::Dispatch(FleetDispatchError::NoHyperdrive).to_string(),
            "fleet has no capital ship to carry it through hyperspace"
        );
    }
}
