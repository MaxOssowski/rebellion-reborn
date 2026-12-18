//! Fleet cargo for troop regiments.
//!
//! The original game associates a regiment in transit with a capital-ship
//! transport and limits carried regiments by the ships' `troop_capacity`.
//! Surface garrisons remain in `System::ground_units`; embarked regiments live
//! only in this state until they are landed or their transport is destroyed.
//!
//! A regiment also moves by order (`0x201`): within its system it changes
//! container at once, and to another system it travels on its own at the
//! default speed (`ghidra/notes/regiment-unload.md`).

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::dat::Faction;
use crate::ids::{FleetKey, SystemKey, TroopKey};
use crate::movement::{default_speed, transit_ticks_between, MovementState};
use crate::world::{ControlKind, GameWorld};

/// Persistent regiment cargo keyed by its carrying fleet.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TroopTransportState {
    #[serde(
        serialize_with = "crate::serde_ordered::serialize_hash_map",
        deserialize_with = "crate::serde_ordered::deserialize_hash_map"
    )]
    cargo: HashMap<FleetKey, Vec<TroopKey>>,
    /// Regiments travelling on their own, in departure order.
    transit: Vec<RegimentTransit>,
    /// Squadrons travelling on their own ([`crate::squadrons`]).
    #[serde(default)]
    pub squadrons: crate::squadrons::SquadronTransits,
    /// The Alliance headquarters on its way to a new system
    /// ([`crate::headquarters_move`]; save v112).
    #[serde(default)]
    pub headquarters: Option<crate::headquarters_move::HeadquartersTransit>,
}

/// Where a regiment's Move is released: the drop window's `+0x70` object
/// (`ghidra/notes/regiment-unload.md`, "The order").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegimentTarget {
    System(SystemKey),
    Fleet(FleetKey),
}

/// The container a regiment enters: the leg `FUN_00552300` picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegimentLeg {
    /// A planet's surface.
    Surface(SystemKey),
    /// A fleet's cargo.
    Fleet(FleetKey),
}

/// A regiment travelling to another system (`FUN_00556430`: the in-transit
/// bit, the destination at `+0x3c` and the arrival day at `+0x44`).
///
/// The original moves the regiment into its new container at once and marks
/// it en route. hyp: as for deliveries (`delivery.rs`), the port holds it
/// here and places it on arrival, so no walk of the destination sees it
/// early.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegimentTransit {
    pub troop: TroopKey,
    /// The system it left.
    pub origin: SystemKey,
    /// Where it goes.
    pub leg: RegimentLeg,
    /// The game-day it arrives.
    pub arrival_tick: u64,
}

/// What a regiment's Move did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegimentMove {
    /// The regiment entered its new container at once (same system).
    Placed(RegimentLeg),
    /// The regiment left for another system.
    Departed(RegimentTransit),
    /// The leg is the container the regiment is already in, which
    /// `FUN_004f6fd0` leaves unchanged.
    Unchanged,
}

/// Regiments whose transit ended on one advance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegimentArrivals {
    /// Regiments placed in their destination.
    pub arrived: Vec<RegimentTransit>,
    /// Regiments whose destination no longer exists, lost on arrival
    /// (`GameObjDestroyedOnArrivalNotif`, `FUN_004fc080`).
    pub lost: Vec<RegimentTransit>,
}

/// Where a regiment is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegimentPlace {
    Surface(SystemKey),
    Cargo(FleetKey),
}

/// Why a requested troop transfer could not be applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TroopTransportError {
    MissingFleet,
    MissingSystem,
    NoTroops,
    MissingTroop,
    WrongFaction,
    TroopNotAtFleetSystem,
    AlreadyEmbarked,
    CapacityExceeded {
        capacity: u32,
        requested: u32,
    },
    FleetNotAtDestination,
    /// The destination belongs to another side (`FUN_0053d430` `1`/`0x28`;
    /// `FUN_00553410` `1`/`0x24`).
    OtherSideDestination,
    /// The destination planet is destroyed (`FUN_005073d0`, `1`/`0x22`).
    DestinationDestroyed,
    /// The destination planet is blockaded (`FUN_005073d0`, `0x90`/4).
    DestinationBlockaded,
    /// The destination fleet is in hyperspace (`FUN_00553410`, `1`/`0x21`).
    DestinationInTransit,
    /// The regiment is en route: travelling, or aboard a fleet in hyperspace
    /// (`FUN_00504350` → `FUN_004f9860`, `1`/`1`).
    RegimentEnRoute,
}

impl fmt::Display for TroopTransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFleet => formatter.write_str("fleet no longer exists"),
            Self::MissingSystem => formatter.write_str("fleet system no longer exists"),
            Self::NoTroops => formatter.write_str("no troop regiments were selected"),
            Self::MissingTroop => formatter.write_str("troop regiment no longer exists"),
            Self::WrongFaction => {
                formatter.write_str("troop regiment and fleet belong to different factions")
            }
            Self::TroopNotAtFleetSystem => {
                formatter.write_str("troop regiment is not stationed with the fleet")
            }
            Self::AlreadyEmbarked => formatter.write_str("troop regiment is already embarked"),
            Self::CapacityExceeded {
                capacity,
                requested,
            } => write!(
                formatter,
                "troop capacity exceeded: capacity {capacity}, requested {requested}"
            ),
            Self::FleetNotAtDestination => {
                formatter.write_str("fleet is not orbiting the landing system")
            }
            Self::OtherSideDestination => {
                formatter.write_str("the destination belongs to another side")
            }
            Self::DestinationDestroyed => formatter.write_str("the destination is destroyed"),
            Self::DestinationBlockaded => formatter.write_str("the destination is blockaded"),
            Self::DestinationInTransit => {
                formatter.write_str("the destination fleet is in hyperspace")
            }
            Self::RegimentEnRoute => formatter.write_str("the regiment is en route"),
        }
    }
}

impl TroopTransportState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Troops currently carried by `fleet`, in stable key order.
    pub fn cargo(&self, fleet: FleetKey) -> &[TroopKey] {
        self.cargo.get(&fleet).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn carried_count(&self, fleet: FleetKey) -> usize {
        self.cargo(fleet).len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cargo.is_empty()
    }

    #[must_use]
    pub fn is_embarked(&self, troop: TroopKey) -> bool {
        self.cargo.values().any(|cargo| cargo.contains(&troop))
    }

    /// Whether a regiment's pop-up menu enables Move: a regiment of the
    /// player's side on a planet's surface. The move command's object check
    /// (`FUN_00578c00` → slot `+0x6c`, `FUN_00504350`) is `FUN_004f9860`;
    /// hyp: its side and en-route rules, the rest untraced for a regiment.
    /// port: an embarked regiment's pop-up Move stays disabled; it moves
    /// only by a drag out of the Fleet window's Troops tab.
    #[must_use]
    pub fn regiment_move_enabled(
        &self,
        world: &GameWorld,
        troop: TroopKey,
        expected_is_alliance: bool,
    ) -> bool {
        world
            .troops
            .get(troop)
            .is_some_and(|value| value.is_alliance == expected_is_alliance)
            && !self.is_embarked(troop)
            && regiment_system(world, troop).is_some()
    }

    /// Whether a regiment or squadron of the side `alliance` is on its way
    /// to `system`'s planet. The original moves a travelling object into
    /// its target's container at once with its en-route bit (`+0x50` bit
    /// 4), and the defenses icon's walks (`FUN_00504c40`, `FUN_005039d0`,
    /// mode 3, existing) keep it, so its Move and Scrap teams hold it and
    /// its own move and scrap commands refuse. A0
    /// `2026-11-11-icon-menu-topic/30`: Umgul's icon has Move and Scrap grey
    /// while a TIE squadron flies in, white again after it lands (`33`).
    #[must_use]
    pub fn surface_arrival_pending(
        &self,
        world: &GameWorld,
        system: SystemKey,
        alliance: bool,
    ) -> bool {
        let regiment = self.transit.iter().any(|transit| {
            transit.leg == RegimentLeg::Surface(system)
                && world
                    .troops
                    .get(transit.troop)
                    .is_some_and(|troop| troop.is_alliance == alliance)
        });
        regiment
            || self.squadrons.transits().iter().any(|transit| {
                transit.to == crate::squadrons::SquadronPlace::Planet(system)
                    && crate::squadrons::is_alliance(world, transit.class) == Some(alliance)
            })
    }

    /// Regiments travelling on their own, in departure order.
    #[must_use]
    pub fn transits(&self) -> &[RegimentTransit] {
        &self.transit
    }

    /// Puts a regiment already off its planet on the road, as a Move would
    /// (tests and fixtures).
    #[doc(hidden)]
    pub fn push_transit(&mut self, transit: RegimentTransit) {
        self.transit.push(transit);
    }

    /// A new game's state: the regiments the seeding created aboard
    /// ([`GameWorld::seeded_cargo`]) go into their fleets' cargo, and the
    /// world's list empties.
    #[must_use]
    pub fn take_seeded_cargo(world: &mut GameWorld) -> Self {
        let mut state = Self::default();
        for (fleet, troop) in std::mem::take(&mut world.seeded_cargo) {
            state.push_cargo(fleet, troop);
        }
        state
    }

    /// Puts a regiment already off its planet into `fleet`'s cargo (tests
    /// and fixtures).
    #[doc(hidden)]
    pub fn push_cargo(&mut self, fleet: FleetKey, troop: TroopKey) {
        self.cargo.entry(fleet).or_default().push(troop);
    }

    /// Regiments travelling to board `fleet`. Each already holds its room,
    /// as the original's regiment sits in the ship's container while en
    /// route.
    #[must_use]
    pub fn incoming_count(&self, fleet: FleetKey) -> usize {
        self.transit
            .iter()
            .filter(|transit| transit.leg == RegimentLeg::Fleet(fleet))
            .count()
    }

    /// Carry out a regiment's Move (`0x201`) released on `target`.
    ///
    /// The checks run in the original's order (`ghidra/notes/regiment-unload.md`):
    /// the regiment must not be en route (`FUN_004f9860`); the group check
    /// refuses another side's destination unless it is an existing,
    /// unpopulated system (`FUN_0053d430`); then the leg builder picks the
    /// container (`FUN_00552300`). A planet takes the regiment when it is the
    /// regiment's side's, not destroyed and not blockaded (`FUN_005073d0`).
    /// Otherwise the first fleet of the side there with room takes it
    /// (`FUN_005097d0`, then every fleet). A fleet takes it when it is of the
    /// side, not in hyperspace and has room (`FUN_00500ac0`, `FUN_00500b40`).
    /// The command's own side check (`FUN_00555920` `0x28`) always passes on
    /// such a leg.
    ///
    /// Within one system the regiment changes container at once
    /// (`FUN_00556390`). Across systems it travels at the default speed, the
    /// GNPRTB 1 rate of `FUN_004f63f0`. A regiment that boards a fleet stays
    /// aboard until a Move lands it.
    ///
    /// A neutral planet (side bits `0xc0`), explored (`+0x88` bit 2) and
    /// unpopulated (`+0x88` bit 1 clear), takes a regiment too
    /// (`FUN_005073d0`), unless it is blockaded.
    ///
    /// port: the leg builder's first pick, a fleet with `+0x58` bit 1, is
    /// skipped (who sets that bit is untraced).
    ///
    /// # Errors
    /// Returns the refusal, and then nothing changes.
    pub fn move_regiment(
        &mut self,
        world: &mut GameWorld,
        movement: &MovementState,
        blockaded: &HashSet<SystemKey>,
        troop: TroopKey,
        target: RegimentTarget,
        tick: u64,
    ) -> Result<RegimentMove, TroopTransportError> {
        let (place, origin, leg) = self.plan_move(world, movement, blockaded, troop, target)?;
        if let (RegimentPlace::Cargo(current), RegimentLeg::Fleet(fleet)) = (place, leg) {
            if current == fleet {
                return Ok(RegimentMove::Unchanged);
            }
        }
        self.execute(world, troop, place, origin, leg, tick)
    }

    /// The checks of [`Self::move_regiment`] without carrying it out: the
    /// move command's validation (slot `+0x1c`, `FUN_00578d00`) that an AI
    /// order passes before it is given.
    ///
    /// # Errors
    /// Returns the refusal [`Self::move_regiment`] would give.
    pub fn check_move_regiment(
        &self,
        world: &GameWorld,
        movement: &MovementState,
        blockaded: &HashSet<SystemKey>,
        troop: TroopKey,
        target: RegimentTarget,
    ) -> Result<(), TroopTransportError> {
        self.plan_move(world, movement, blockaded, troop, target)
            .map(|_| ())
    }

    /// The days [`Self::move_regiment`] would take the regiment to
    /// `target`: none within its own system. The Confirmed Move's line
    /// (`FUN_0053c2e0`).
    ///
    /// # Errors
    /// Returns the refusal [`Self::move_regiment`] would give.
    pub fn move_days(
        &self,
        world: &GameWorld,
        movement: &MovementState,
        blockaded: &HashSet<SystemKey>,
        troop: TroopKey,
        target: RegimentTarget,
    ) -> Result<u32, TroopTransportError> {
        let (_, origin, leg) = self.plan_move(world, movement, blockaded, troop, target)?;
        let destination = leg_system(world, leg)?;
        Ok(if destination == origin {
            0
        } else {
            regiment_transit_ticks(world, origin, destination)
        })
    }

    fn plan_move(
        &self,
        world: &GameWorld,
        movement: &MovementState,
        blockaded: &HashSet<SystemKey>,
        troop: TroopKey,
        target: RegimentTarget,
    ) -> Result<(RegimentPlace, SystemKey, RegimentLeg), TroopTransportError> {
        let is_alliance = world
            .troops
            .get(troop)
            .ok_or(TroopTransportError::MissingTroop)?
            .is_alliance;
        let place = self.regiment_place(world, troop)?;
        let origin = match place {
            RegimentPlace::Surface(system) => system,
            RegimentPlace::Cargo(fleet) => {
                if movement.is_in_transit(fleet) {
                    return Err(TroopTransportError::RegimentEnRoute);
                }
                world
                    .fleets
                    .get(fleet)
                    .ok_or(TroopTransportError::MissingFleet)?
                    .location
            }
        };
        Self::check_group(world, is_alliance, target)?;
        let leg = self.choose_leg(world, movement, blockaded, is_alliance, target)?;
        Ok((place, origin, leg))
    }

    /// Advance travelling regiments to `now`: each whose day has come enters
    /// its destination, or is lost when the destination is gone or the
    /// planet destroyed (`FUN_004fc080`).
    pub fn advance_transit(&mut self, world: &mut GameWorld, now: u64) -> RegimentArrivals {
        let mut result = RegimentArrivals::default();
        let mut remaining = Vec::with_capacity(self.transit.len());
        for transit in std::mem::take(&mut self.transit) {
            if transit.arrival_tick > now {
                remaining.push(transit);
                continue;
            }
            let entered = match transit.leg {
                RegimentLeg::Surface(system) => match world.systems.get_mut(system) {
                    Some(value) if !value.is_destroyed => {
                        insert_sorted(&mut value.ground_units, transit.troop);
                        true
                    }
                    _ => false,
                },
                RegimentLeg::Fleet(fleet) if world.fleets.contains_key(fleet) => {
                    self.board(fleet, transit.troop);
                    true
                }
                RegimentLeg::Fleet(_) => false,
            };
            if entered {
                result.arrived.push(transit);
            } else {
                world.troops.remove(transit.troop);
                result.lost.push(transit);
            }
        }
        self.transit = remaining;
        result
    }

    /// A change of `system`'s holder to `holder` for the regiments on their
    /// way to its planet. The original holds such a regiment in the planet
    /// already, en route; `FUN_004fae40` walks the system in mode 3 and
    /// calls slot `+0xb0` on each object, the regiment's `FUN_004f8680`
    /// (vtable `0x0065e438`), which sets an EnrouteActive one Autorouting
    /// (`FUN_004f78e0(1)`). The `0x307` handler's search (`FUN_005545e0`)
    /// keeps one of the holder's side and sends another side's to the
    /// nearest unblockaded system of its side, the only planet the move
    /// validator (`FUN_005073d0`) lets it enter ([`crate::squadrons::planet_place`]);
    /// with none, slot `+0xac(2)` destroys it. Returns the regiments sent
    /// on (in `arrived`, with their new leg) and those destroyed (`lost`).
    ///
    /// port: its new arrival day is the old one plus the trip from
    /// `system` to the new place, as for a squadron
    /// ([`crate::squadrons::SquadronTransits::autoroute_side_change`]).
    pub fn autoroute_side_change(
        &mut self,
        world: &mut GameWorld,
        system: SystemKey,
        holder: crate::dat::Faction,
    ) -> RegimentArrivals {
        let mut result = RegimentArrivals::default();
        let Some(origin) = world
            .systems
            .get(system)
            .map(|value| (i64::from(value.x), i64::from(value.y)))
        else {
            return result;
        };
        let mut kept = Vec::with_capacity(self.transit.len());
        for mut transit in std::mem::take(&mut self.transit) {
            let alliance = match world.troops.get(transit.troop) {
                Some(unit)
                    if transit.leg == RegimentLeg::Surface(system)
                        && crate::dat::Faction::of_alliance(unit.is_alliance) != holder =>
                {
                    unit.is_alliance
                }
                _ => {
                    kept.push(transit);
                    continue;
                }
            };
            match crate::squadrons::planet_place(world, alliance, origin) {
                Some(place) => {
                    transit.arrival_tick += u64::from(regiment_transit_ticks(world, system, place));
                    transit.leg = RegimentLeg::Surface(place);
                    result.arrived.push(transit.clone());
                    kept.push(transit);
                }
                None => {
                    world.troops.remove(transit.troop);
                    result.lost.push(transit);
                }
            }
        }
        self.transit = kept;
        result
    }

    fn regiment_place(
        &self,
        world: &GameWorld,
        troop: TroopKey,
    ) -> Result<RegimentPlace, TroopTransportError> {
        if self.transit.iter().any(|transit| transit.troop == troop) {
            return Err(TroopTransportError::RegimentEnRoute);
        }
        if let Some((&fleet, _)) = self.cargo.iter().find(|(_, cargo)| cargo.contains(&troop)) {
            return Ok(RegimentPlace::Cargo(fleet));
        }
        regiment_system(world, troop)
            .map(RegimentPlace::Surface)
            .ok_or(TroopTransportError::MissingTroop)
    }

    /// `FUN_0053d430`'s side test for an all-regiment group.
    fn check_group(
        world: &GameWorld,
        is_alliance: bool,
        target: RegimentTarget,
    ) -> Result<(), TroopTransportError> {
        match target {
            RegimentTarget::System(system) => {
                let value = world
                    .systems
                    .get(system)
                    .ok_or(TroopTransportError::MissingSystem)?;
                let unpopulated = !value.is_destroyed && !value.is_populated;
                if value.control.is_controlled_by(side(is_alliance)) || unpopulated {
                    Ok(())
                } else {
                    Err(TroopTransportError::OtherSideDestination)
                }
            }
            RegimentTarget::Fleet(fleet) => {
                let value = world
                    .fleets
                    .get(fleet)
                    .ok_or(TroopTransportError::MissingFleet)?;
                if value.is_alliance == is_alliance {
                    Ok(())
                } else {
                    Err(TroopTransportError::WrongFaction)
                }
            }
        }
    }

    /// `FUN_00552300`: the container the regiment enters.
    fn choose_leg(
        &self,
        world: &GameWorld,
        movement: &MovementState,
        blockaded: &HashSet<SystemKey>,
        is_alliance: bool,
        target: RegimentTarget,
    ) -> Result<RegimentLeg, TroopTransportError> {
        match target {
            RegimentTarget::Fleet(fleet) => {
                self.accept_fleet(world, movement, is_alliance, fleet)?;
                Ok(RegimentLeg::Fleet(fleet))
            }
            RegimentTarget::System(system) => {
                let refusal = match Self::accept_planet(world, blockaded, is_alliance, system) {
                    Ok(()) => return Ok(RegimentLeg::Surface(system)),
                    Err(error) => error,
                };
                world.systems[system]
                    .fleets
                    .iter()
                    .copied()
                    .find(|&fleet| {
                        self.accept_fleet(world, movement, is_alliance, fleet)
                            .is_ok()
                    })
                    .map(RegimentLeg::Fleet)
                    .ok_or(refusal)
            }
        }
    }

    /// `FUN_005073d0` for a `0x204` regiment: room is unlimited
    /// (`FUN_00507750`).
    fn accept_planet(
        world: &GameWorld,
        blockaded: &HashSet<SystemKey>,
        is_alliance: bool,
        system: SystemKey,
    ) -> Result<(), TroopTransportError> {
        let value = world
            .systems
            .get(system)
            .ok_or(TroopTransportError::MissingSystem)?;
        // FUN_005073d0 lifts FUN_00553410's refusal for a regiment when the
        // system is explored (+0x88 & 2), unpopulated (+0x88 & 1 clear) and
        // neutral (+0x24 & 0xc0 == 0xc0).
        //
        // hyp: the explored bit is the moving side's copy's
        // (object_views::side_explored), which a fleet's arrival or a
        // Reconnaissance sets (fog-of-war.md). The port's shared
        // exploration_status stands for the master, whose bit the original
        // sets at setup only (System_SetExplored); read as the port's shared
        // field, a Rim system stays unexplored for good and the AI's
        // landings there (FUN_004b1440) fall back on the regiment's own
        // fleet day after day (ai-mission-planning.md, "Repeated orders").
        let open_neutral = crate::object_views::side_explored(world, side(is_alliance), system)
            && !value.is_populated
            && matches!(
                value.control,
                ControlKind::Uncontrolled | ControlKind::Controlled(Faction::Neutral)
            );
        if value.is_destroyed {
            Err(TroopTransportError::DestinationDestroyed)
        } else if !value.control.is_controlled_by(side(is_alliance)) && !open_neutral {
            Err(TroopTransportError::OtherSideDestination)
        } else if blockaded.contains(&system) {
            Err(TroopTransportError::DestinationBlockaded)
        } else {
            Ok(())
        }
    }

    /// `FUN_00500ac0` and `FUN_00500b40`: a fleet of the side, not in
    /// hyperspace, with room for one more regiment besides those aboard and
    /// those on their way. The room counts every regiment aboard, so a
    /// regiment's own full fleet has none.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Regiment counts are far below u32::MAX."
    )]
    fn accept_fleet(
        &self,
        world: &GameWorld,
        movement: &MovementState,
        is_alliance: bool,
        fleet: FleetKey,
    ) -> Result<(), TroopTransportError> {
        let value = world
            .fleets
            .get(fleet)
            .ok_or(TroopTransportError::MissingFleet)?;
        if value.is_alliance != is_alliance {
            return Err(TroopTransportError::WrongFaction);
        }
        if movement.is_in_transit(fleet) {
            return Err(TroopTransportError::DestinationInTransit);
        }
        let capacity =
            Self::fleet_capacity(world, fleet).ok_or(TroopTransportError::MissingFleet)?;
        let requested = (self.carried_count(fleet) + self.incoming_count(fleet) + 1) as u32;
        if requested > capacity {
            return Err(TroopTransportError::CapacityExceeded {
                capacity,
                requested,
            });
        }
        Ok(())
    }

    /// `FUN_00556390`: take the regiment out of its container, then place it
    /// at once within its system or start its transit.
    fn execute(
        &mut self,
        world: &mut GameWorld,
        troop: TroopKey,
        place: RegimentPlace,
        origin: SystemKey,
        leg: RegimentLeg,
        tick: u64,
    ) -> Result<RegimentMove, TroopTransportError> {
        let destination = leg_system(world, leg)?;
        match place {
            RegimentPlace::Surface(system) => {
                if let Some(value) = world.systems.get_mut(system) {
                    value.ground_units.retain(|&key| key != troop);
                }
            }
            RegimentPlace::Cargo(fleet) => {
                if let Some(cargo) = self.cargo.get_mut(&fleet) {
                    cargo.retain(|&key| key != troop);
                }
                self.forget_if_empty(fleet);
            }
        }
        if destination == origin {
            match leg {
                RegimentLeg::Surface(system) => {
                    insert_sorted(&mut world.systems[system].ground_units, troop);
                }
                RegimentLeg::Fleet(fleet) => self.board(fleet, troop),
            }
            return Ok(RegimentMove::Placed(leg));
        }
        let ticks = regiment_transit_ticks(world, origin, destination);
        let transit = RegimentTransit {
            troop,
            origin,
            leg,
            arrival_tick: tick + u64::from(ticks),
        };
        self.transit.push(transit.clone());
        Ok(RegimentMove::Departed(transit))
    }

    /// Put `troop` aboard `fleet`.
    fn board(&mut self, fleet: FleetKey, troop: TroopKey) {
        insert_sorted(self.cargo.entry(fleet).or_default(), troop);
    }

    fn forget_if_empty(&mut self, fleet: FleetKey) {
        if self.cargo.get(&fleet).is_some_and(Vec::is_empty) {
            self.cargo.remove(&fleet);
        }
    }

    /// Fleet identities currently carrying at least one regiment.
    #[must_use]
    pub fn fleet_keys(&self) -> Vec<FleetKey> {
        let mut fleets: Vec<_> = self.cargo.keys().copied().collect();
        fleets.sort_unstable();
        fleets
    }

    /// Sum the troop capacity of every living capital ship in `fleet`.
    pub fn fleet_capacity(world: &GameWorld, fleet: FleetKey) -> Option<u32> {
        let fleet = world.fleets.get(fleet)?;
        Some(
            fleet
                .capital_ships
                .iter()
                .filter(|ship| ship.alive)
                .filter_map(|ship| world.capital_ship_classes.get(ship.class))
                .map(|class| class.troop_capacity)
                .fold(0_u32, u32::saturating_add),
        )
    }

    /// Move surface regiments into a fleet after validating the whole request.
    ///
    /// Validation is atomic: no regiment leaves the surface when any requested
    /// key is invalid, duplicated, already carried, off-system, wrong-faction,
    /// or above the living ships' capacity.
    ///
    /// # Errors
    /// Returns a transport error for an empty selection, missing entities, duplicate
    /// or already embarked troops, faction/location mismatches, or insufficient capacity.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Retain the existing simulation rounding, saturation and fixed-width arithmetic semantics."
    )]
    pub fn embark(
        &mut self,
        world: &mut GameWorld,
        fleet: FleetKey,
        troops: &[TroopKey],
    ) -> Result<(), TroopTransportError> {
        if troops.is_empty() {
            return Err(TroopTransportError::NoTroops);
        }

        let fleet_value = world
            .fleets
            .get(fleet)
            .ok_or(TroopTransportError::MissingFleet)?;
        let system_key = fleet_value.location;
        let fleet_is_alliance = fleet_value.is_alliance;
        let system = world
            .systems
            .get(system_key)
            .ok_or(TroopTransportError::MissingSystem)?;

        let mut requested_keys = HashSet::new();
        for &troop in troops {
            if !requested_keys.insert(troop) || self.is_embarked(troop) {
                return Err(TroopTransportError::AlreadyEmbarked);
            }
            let value = world
                .troops
                .get(troop)
                .ok_or(TroopTransportError::MissingTroop)?;
            if value.is_alliance != fleet_is_alliance {
                return Err(TroopTransportError::WrongFaction);
            }
            if !system.ground_units.contains(&troop) {
                return Err(TroopTransportError::TroopNotAtFleetSystem);
            }
        }

        let capacity =
            Self::fleet_capacity(world, fleet).ok_or(TroopTransportError::MissingFleet)?;
        let requested = self.carried_count(fleet).saturating_add(troops.len()) as u32;
        if requested > capacity {
            return Err(TroopTransportError::CapacityExceeded {
                capacity,
                requested,
            });
        }

        if let Some(system) = world.systems.get_mut(system_key) {
            system
                .ground_units
                .retain(|troop| !requested_keys.contains(troop));
        }
        let cargo = self.cargo.entry(fleet).or_default();
        cargo.extend(troops.iter().copied());
        cargo.sort_unstable();
        cargo.dedup();
        Ok(())
    }

    /// Land every carried regiment at the fleet's current system.
    ///
    /// # Errors
    /// Returns a transport error if the fleet or destination is missing,
    /// or the fleet is not at the destination.
    pub fn disembark_all(
        &mut self,
        world: &mut GameWorld,
        fleet: FleetKey,
        destination: SystemKey,
    ) -> Result<Vec<TroopKey>, TroopTransportError> {
        let value = world
            .fleets
            .get(fleet)
            .ok_or(TroopTransportError::MissingFleet)?;
        if value.location != destination {
            return Err(TroopTransportError::FleetNotAtDestination);
        }
        let system = world
            .systems
            .get_mut(destination)
            .ok_or(TroopTransportError::MissingSystem)?;

        let mut landed = self.cargo.remove(&fleet).unwrap_or_default();
        landed.retain(|troop| world.troops.contains_key(*troop));
        landed.sort_unstable();
        landed.dedup();
        system.ground_units.extend(landed.iter().copied());
        system.ground_units.sort_unstable();
        system.ground_units.dedup();
        Ok(landed)
    }

    /// Return a selected set of cargo to the fleet's current system.
    ///
    /// This is primarily the atomic rollback path for a player departure that
    /// becomes invalid after embarkation. Cargo not named in `troops` remains
    /// aboard.
    ///
    /// # Errors
    /// Returns a transport error if the fleet or destination is missing,
    /// or the fleet is not at the destination.
    pub fn disembark_selected(
        &mut self,
        world: &mut GameWorld,
        fleet: FleetKey,
        destination: SystemKey,
        troops: &[TroopKey],
    ) -> Result<Vec<TroopKey>, TroopTransportError> {
        let value = world
            .fleets
            .get(fleet)
            .ok_or(TroopTransportError::MissingFleet)?;
        if value.location != destination {
            return Err(TroopTransportError::FleetNotAtDestination);
        }
        let system = world
            .systems
            .get_mut(destination)
            .ok_or(TroopTransportError::MissingSystem)?;
        let requested: HashSet<_> = troops.iter().copied().collect();
        let mut landed = Vec::new();
        if let Some(cargo) = self.cargo.get_mut(&fleet) {
            cargo.retain(|troop| {
                if requested.contains(troop) {
                    landed.push(*troop);
                    false
                } else {
                    true
                }
            });
        }
        self.forget_if_empty(fleet);
        landed.retain(|troop| world.troops.contains_key(*troop));
        landed.sort_unstable();
        landed.dedup();
        system.ground_units.extend(landed.iter().copied());
        system.ground_units.sort_unstable();
        system.ground_units.dedup();
        Ok(landed)
    }

    /// Preserve cargo identity when compatible fleet records consolidate.
    pub fn transfer_fleet(&mut self, from: FleetKey, to: FleetKey) {
        if from == to {
            return;
        }
        for transit in &mut self.transit {
            if transit.leg == RegimentLeg::Fleet(from) {
                transit.leg = RegimentLeg::Fleet(to);
            }
        }
        let Some(mut moved) = self.cargo.remove(&from) else {
            return;
        };
        let cargo = self.cargo.entry(to).or_default();
        cargo.append(&mut moved);
        cargo.sort_unstable();
        cargo.dedup();
    }

    /// Move `troops`, regiments aboard `from`, aboard `to`.
    pub fn transfer_some(&mut self, from: FleetKey, to: FleetKey, troops: &[TroopKey]) {
        let Some(cargo) = self.cargo.get_mut(&from) else {
            return;
        };
        let moved: Vec<TroopKey> = cargo
            .iter()
            .copied()
            .filter(|troop| troops.contains(troop))
            .collect();
        if moved.is_empty() {
            return;
        }
        cargo.retain(|troop| !moved.contains(troop));
        for troop in moved {
            insert_sorted(self.cargo.entry(to).or_default(), troop);
        }
        self.forget_if_empty(from);
    }

    /// Destroy every regiment aboard a fleet that has been destroyed.
    ///
    /// A regiment on its way to board the fleet dies with it: the original
    /// has already put it in the ship's container (`FUN_00556390`).
    pub fn destroy_fleet_cargo(&mut self, world: &mut GameWorld, fleet: FleetKey) -> Vec<TroopKey> {
        let mut cargo = self.cargo.remove(&fleet).unwrap_or_default();
        self.transit.retain(|transit| {
            let bound = transit.leg == RegimentLeg::Fleet(fleet);
            if bound {
                cargo.push(transit.troop);
            }
            !bound
        });
        for troop in &cargo {
            world.troops.remove(*troop);
        }
        cargo
    }

    /// Drop `troop`'s journey, when it is destroyed on the way. Returns
    /// whether it was travelling.
    pub fn forget_transit(&mut self, troop: TroopKey) -> bool {
        let before = self.transit.len();
        self.transit.retain(|transit| transit.troop != troop);
        self.transit.len() != before
    }

    /// Destroy a regiment on its own journey, removing the journey and the
    /// regiment (`FUN_00504400` on a regiment running a blockade). Returns
    /// whether it was travelling.
    pub fn destroy_travelling(&mut self, world: &mut GameWorld, troop: TroopKey) -> bool {
        let found = self.forget_transit(troop);
        if found {
            world.troops.remove(troop);
        }
        found
    }

    /// Take `troop` out of its fleet's cargo without destroying it.
    #[cfg(test)]
    pub(crate) fn forget_cargo(&mut self, troop: TroopKey) -> bool {
        let mut found = false;
        for cargo in self.cargo.values_mut() {
            let before = cargo.len();
            cargo.retain(|&key| key != troop);
            found |= cargo.len() != before;
        }
        found
    }

    /// The fleet carrying `troop`, if any.
    #[must_use]
    pub fn carrier(&self, troop: TroopKey) -> Option<FleetKey> {
        self.cargo
            .iter()
            .find(|(_, cargo)| cargo.contains(&troop))
            .map(|(&fleet, _)| fleet)
    }

    /// Destroy one embarked regiment, removing it from its fleet's cargo and
    /// from the arena. Returns `false` if it was not aboard any fleet.
    pub fn destroy_embarked(&mut self, world: &mut GameWorld, troop: TroopKey) -> bool {
        let mut found = false;
        for cargo in self.cargo.values_mut() {
            let before = cargo.len();
            cargo.retain(|&key| key != troop);
            found |= cargo.len() != before;
        }
        if found {
            world.troops.remove(troop);
        }
        found
    }

    /// Remove regiments that no longer have living transport capacity.
    ///
    /// A fleet may survive because an escort remains after every transport is
    /// destroyed. Cargo is kept in stable key order up to the surviving
    /// capacity; the deterministic excess is lost with the transport hulls.
    pub fn destroy_untransportable_cargo(
        &mut self,
        world: &mut GameWorld,
    ) -> Vec<(FleetKey, Vec<TroopKey>)> {
        let mut destroyed = Vec::new();
        for fleet in self.fleet_keys() {
            let capacity = Self::fleet_capacity(world, fleet).map(|value| value as usize);
            let lost = match capacity {
                None => self.cargo.remove(&fleet).unwrap_or_default(),
                Some(capacity) => {
                    let cargo = self.cargo.entry(fleet).or_default();
                    if cargo.len() <= capacity {
                        continue;
                    }
                    cargo.split_off(capacity)
                }
            };
            for troop in &lost {
                world.troops.remove(*troop);
            }
            self.forget_if_empty(fleet);
            destroyed.push((fleet, lost));
        }
        destroyed
    }
}

fn side(is_alliance: bool) -> Faction {
    if is_alliance {
        Faction::Alliance
    } else {
        Faction::Empire
    }
}

/// The system a regiment's leg ends in.
fn leg_system(world: &GameWorld, leg: RegimentLeg) -> Result<SystemKey, TroopTransportError> {
    match leg {
        RegimentLeg::Surface(system) => Ok(system),
        RegimentLeg::Fleet(fleet) => world
            .fleets
            .get(fleet)
            .map(|value| value.location)
            .ok_or(TroopTransportError::MissingFleet),
    }
}

/// A regiment travels between systems at the default speed.
fn regiment_transit_ticks(world: &GameWorld, origin: SystemKey, destination: SystemKey) -> u32 {
    let position = |key: SystemKey| world.systems.get(key).map_or((0, 0), |s| (s.x, s.y));
    transit_ticks_between(
        world,
        position(origin),
        position(destination),
        default_speed(world),
    )
}

fn insert_sorted(keys: &mut Vec<TroopKey>, troop: TroopKey) {
    keys.push(troop);
    keys.sort_unstable();
    keys.dedup();
}

/// The system whose surface holds `troop`.
#[must_use]
pub fn regiment_system(world: &GameWorld, troop: TroopKey) -> Option<SystemKey> {
    world
        .systems
        .iter()
        .find(|(_, system)| system.ground_units.contains(&troop))
        .map(|(key, _)| key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dat::Faction;
    use crate::dat::{ExplorationStatus, SectorGroup};
    use crate::ids::DatId;
    use crate::world::{
        CapitalShipClass, ControlKind, Fleet, Sector, ShipInstance, System, TroopUnit,
    };

    fn fixture(capacity: u32) -> (GameWorld, SystemKey, SystemKey, FleetKey, Vec<TroopKey>) {
        let mut world = GameWorld::default();
        let sector = world.sectors.insert(Sector {
            dat_id: DatId::new(1),
            name: "Test".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: vec![],
        });
        let make_system = |name: &str| System {
            dat_id: DatId::new(2),
            name: name.into(),
            sector,
            exploration_status: ExplorationStatus::Explored,
            popularity_alliance: 0.5,
            popularity_empire: 0.5,
            is_populated: true,
            ..Default::default()
        };
        let origin = world.systems.insert(make_system("Origin"));
        let destination = world.systems.insert(make_system("Destination"));
        let ship_class = world.capital_ship_classes.insert(CapitalShipClass {
            name: "Transport".into(),
            is_alliance: true,
            troop_capacity: capacity,
            hull: 100,
            ..CapitalShipClass::default()
        });
        let fleet = world.fleets.insert(Fleet {
            location: origin,
            capital_ships: vec![ShipInstance::new(ship_class, 100, true)],
            is_alliance: true,
            ..Default::default()
        });
        world.systems[origin].fleets.push(fleet);

        let troops: Vec<_> = (0..3)
            .map(|index| {
                world.troops.insert(TroopUnit {
                    class_dat_id: DatId::new(0x1000_0001 + index),
                    is_alliance: true,
                    regiment_strength: 100,
                })
            })
            .collect();
        world.systems[origin]
            .ground_units
            .extend(troops.iter().copied());
        (world, origin, destination, fleet, troops)
    }

    #[test]
    fn a_new_games_state_takes_the_regiments_seeded_aboard() {
        // FUN_0051bf30 creates a seeded group's regiments in its capital
        // ship; the world holds them until the campaign's cargo does.
        let (mut world, origin, _, fleet, troops) = fixture(2);
        world.systems[origin]
            .ground_units
            .retain(|troop| *troop != troops[0]);
        world.seeded_cargo.push((fleet, troops[0]));
        let state = TroopTransportState::take_seeded_cargo(&mut world);
        assert_eq!(state.cargo(fleet), &[troops[0]]);
        assert_eq!(state.carrier(troops[0]), Some(fleet));
        assert!(world.seeded_cargo.is_empty());
        assert!(TroopTransportState::take_seeded_cargo(&mut world).is_empty());
    }

    #[test]
    fn embark_honors_capacity_and_is_atomic() {
        let (mut world, origin, _, fleet, troops) = fixture(2);
        let mut state = TroopTransportState::new();

        assert_eq!(
            state.embark(&mut world, fleet, &troops),
            Err(TroopTransportError::CapacityExceeded {
                capacity: 2,
                requested: 3,
            })
        );
        assert_eq!(world.systems[origin].ground_units.len(), 3);
        assert!(state.cargo(fleet).is_empty());

        state.embark(&mut world, fleet, &troops[..2]).unwrap();
        assert_eq!(state.cargo(fleet), &troops[..2]);
        assert_eq!(world.systems[origin].ground_units, vec![troops[2]]);
    }

    #[test]
    fn wrong_faction_rejection_leaves_surface_unchanged() {
        let (mut world, origin, _, fleet, troops) = fixture(2);
        world.troops[troops[1]].is_alliance = false;
        let mut state = TroopTransportState::new();

        assert_eq!(
            state.embark(&mut world, fleet, &troops[..2]),
            Err(TroopTransportError::WrongFaction)
        );
        assert_eq!(world.systems[origin].ground_units.len(), 3);
        assert!(state.cargo(fleet).is_empty());
    }

    #[test]
    fn disembark_moves_only_live_cargo_to_destination() {
        let (mut world, _, destination, fleet, troops) = fixture(3);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops).unwrap();
        world.fleets[fleet].location = destination;
        world.troops.remove(troops[1]);

        let landed = state.disembark_all(&mut world, fleet, destination).unwrap();
        assert_eq!(landed, vec![troops[0], troops[2]]);
        assert_eq!(world.systems[destination].ground_units, landed);
        assert!(state.cargo(fleet).is_empty());
    }

    #[test]
    fn selected_disembark_rolls_back_only_the_requested_regiments() {
        let (mut world, origin, _, fleet, troops) = fixture(3);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops).unwrap();

        let landed = state
            .disembark_selected(&mut world, fleet, origin, &troops[..2])
            .unwrap();

        assert_eq!(landed, troops[..2]);
        assert_eq!(state.cargo(fleet), &troops[2..]);
        assert_eq!(world.systems[origin].ground_units, troops[..2]);
    }

    #[test]
    fn cargo_transfers_when_fleet_identity_is_consolidated() {
        let (mut world, origin, _, first, troops) = fixture(3);
        let second = world.fleets.insert(Fleet {
            location: origin,
            is_alliance: true,
            ..Default::default()
        });
        let mut state = TroopTransportState::new();
        state.embark(&mut world, first, &troops[..2]).unwrap();

        state.transfer_fleet(first, second);
        assert!(state.cargo(first).is_empty());
        assert_eq!(state.cargo(second), &troops[..2]);
    }

    #[test]
    fn destroyed_transport_removes_its_embarked_regiments() {
        let (mut world, _, _, fleet, troops) = fixture(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..2]).unwrap();

        assert_eq!(
            state.destroy_fleet_cargo(&mut world, fleet),
            troops[..2].to_vec()
        );
        assert!(!world.troops.contains_key(troops[0]));
        assert!(!world.troops.contains_key(troops[1]));
        assert!(world.troops.contains_key(troops[2]));
    }

    #[test]
    fn orphaned_cargo_is_destroyed_after_fleet_removal() {
        let (mut world, _, _, fleet, troops) = fixture(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..2]).unwrap();
        world.fleets.remove(fleet);

        let destroyed = state.destroy_untransportable_cargo(&mut world);

        assert_eq!(destroyed, vec![(fleet, troops[..2].to_vec())]);
        assert!(state.is_empty());
        assert!(!world.troops.contains_key(troops[0]));
        assert!(!world.troops.contains_key(troops[1]));
        assert!(world.troops.contains_key(troops[2]));
    }

    #[test]
    fn cargo_above_surviving_transport_capacity_is_destroyed() {
        let (mut world, _, _, fleet, troops) = fixture(3);
        let transport_class = world.fleets[fleet].capital_ships[0].class;
        let survivor_class = world.capital_ship_classes.insert(CapitalShipClass {
            name: "Surviving Transport".into(),
            is_alliance: true,
            troop_capacity: 1,
            hull: 100,
            ..CapitalShipClass::default()
        });
        world.fleets[fleet]
            .capital_ships
            .push(ShipInstance::new(survivor_class, 100, true));
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops).unwrap();
        world.fleets[fleet]
            .capital_ships
            .iter_mut()
            .find(|ship| ship.class == transport_class)
            .unwrap()
            .alive = false;

        let destroyed = state.destroy_untransportable_cargo(&mut world);

        assert_eq!(state.cargo(fleet), &troops[..1]);
        assert_eq!(destroyed, vec![(fleet, troops[1..].to_vec())]);
        assert!(world.troops.contains_key(troops[0]));
        assert!(!world.troops.contains_key(troops[1]));
        assert!(!world.troops.contains_key(troops[2]));
    }

    #[test]
    fn cargo_json_order_is_deterministic() {
        let (mut world, origin, _, first, troops) = fixture(3);
        let ship_class = world.fleets[first].capital_ships[0].class;
        let second = world.fleets.insert(Fleet {
            location: origin,
            capital_ships: vec![ShipInstance::new(ship_class, 100, true)],
            is_alliance: true,
            ..Default::default()
        });
        let mut state = TroopTransportState::new();
        state.embark(&mut world, second, &troops[..1]).unwrap();
        state.embark(&mut world, first, &troops[1..]).unwrap();

        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, serde_json::to_string(&state).unwrap());
        let decoded: TroopTransportState = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.cargo(first), state.cargo(first));
        assert_eq!(decoded.cargo(second), state.cargo(second));
    }
    // An embarked regiment leaves the planet for the fleet's cargo.
    #[test]
    fn an_embarked_regiment_leaves_the_planet_for_the_fleet() {
        let (mut world, origin, _, fleet, troops) = fixture(2);
        let mut state = TroopTransportState::new();

        state.embark(&mut world, fleet, &troops[..1]).unwrap();

        assert_eq!(state.cargo(fleet), &troops[..1]);
        assert_eq!(world.systems[origin].ground_units, troops[1..]);
        assert_eq!(state.carried_count(fleet), 1);
    }

    // A fleet unloaded of its last regiment carries nothing, and the state
    // keeps no empty cargo for it.
    #[test]
    fn unloading_the_last_regiment_leaves_no_cargo_behind() {
        let (mut world, origin, _, fleet, troops) = fixture(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        assert!(!state.is_empty());

        state
            .disembark_selected(&mut world, fleet, origin, &troops[..1])
            .unwrap();

        assert!(state.cargo(fleet).is_empty());
        assert!(state.is_empty());
    }

    // FUN_00500b40: the room is the capacity minus the regiments aboard.
    #[test]
    fn a_full_fleet_refuses_a_regiment_and_nothing_moves() {
        let (mut world, origin, _, fleet, troops) = fixture(1);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();

        assert_eq!(
            state.embark(&mut world, fleet, &troops[1..2]),
            Err(TroopTransportError::CapacityExceeded {
                capacity: 1,
                requested: 2,
            })
        );
        assert_eq!(state.cargo(fleet), &troops[..1]);
        assert_eq!(world.systems[origin].ground_units, troops[1..]);
    }

    // embark (the AI's and the departure's path) loads only from the
    // fleet's own system; an order from elsewhere travels (move_regiment).
    #[test]
    fn a_regiment_in_another_system_cannot_be_loaded_directly() {
        let (mut world, origin, destination, fleet, troops) = fixture(2);
        world.systems[origin]
            .ground_units
            .retain(|&key| key != troops[0]);
        world.systems[destination].ground_units.push(troops[0]);
        let mut state = TroopTransportState::new();

        assert_eq!(
            state.embark(&mut world, fleet, &troops[..1]),
            Err(TroopTransportError::TroopNotAtFleetSystem)
        );
        assert!(state.cargo(fleet).is_empty());
    }

    #[test]
    fn a_fleet_absorbed_into_another_passes_on_its_cargo() {
        let (mut world, origin, _, first, troops) = fixture(3);
        let second = world.fleets.insert(Fleet {
            location: origin,
            is_alliance: true,
            ..Default::default()
        });
        let mut state = TroopTransportState::new();
        state.embark(&mut world, first, &troops[..1]).unwrap();

        state.transfer_fleet(first, second);

        assert!(state.cargo(first).is_empty());
        assert_eq!(state.cargo(second), &troops[..1]);
    }

    #[test]
    fn a_regiments_move_is_enabled_for_its_side_on_the_surface() {
        let (mut world, _, _, fleet, troops) = fixture(1);
        let mut state = TroopTransportState::new();

        assert!(state.regiment_move_enabled(&world, troops[0], true));
        assert!(!state.regiment_move_enabled(&world, troops[0], false));
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        assert!(!state.regiment_move_enabled(&world, troops[0], true));
    }

    /// Both systems held by the Alliance, the destination 100 units away:
    /// `(100 / GNPRTB 5120) * 100 / 100` = 20 days at the default speed.
    fn alliance_world(capacity: u32) -> (GameWorld, SystemKey, SystemKey, FleetKey, Vec<TroopKey>) {
        let (mut world, origin, destination, fleet, troops) = fixture(capacity);
        for system in [origin, destination] {
            world.systems[system].control = ControlKind::Controlled(Faction::Alliance);
        }
        world.systems[destination].x = 100;
        (world, origin, destination, fleet, troops)
    }

    fn add_fleet(world: &mut GameWorld, system: SystemKey, capacity: u32) -> FleetKey {
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            name: "Carrier".into(),
            is_alliance: true,
            troop_capacity: capacity,
            hull: 100,
            ..CapitalShipClass::default()
        });
        let fleet = world.fleets.insert(Fleet {
            location: system,
            capital_ships: vec![ShipInstance::new(class, 100, true)],
            is_alliance: true,
            ..Default::default()
        });
        world.systems[system].fleets.push(fleet);
        fleet
    }

    fn move_to(
        state: &mut TroopTransportState,
        world: &mut GameWorld,
        troop: TroopKey,
        target: RegimentTarget,
    ) -> Result<RegimentMove, TroopTransportError> {
        state.move_regiment(
            world,
            &MovementState::new(),
            &HashSet::new(),
            troop,
            target,
            10,
        )
    }

    // FUN_00504c40 and FUN_005039d0 (mode 3) keep an object that travels,
    // as it is already in its target's container: A0
    // 2026-11-11-icon-menu-topic/30 and 33 (Umgul, a TIE squadron in flight).
    #[test]
    fn a_regiment_or_squadron_flying_to_a_planet_is_pending_there_for_its_side_only() {
        let (mut world, origin, destination, _, troops) = alliance_world(2);
        let mut state = TroopTransportState::new();
        assert!(!state.surface_arrival_pending(&world, destination, true));

        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();
        assert!(state.surface_arrival_pending(&world, destination, true));
        assert!(!state.surface_arrival_pending(&world, destination, false));
        assert!(!state.surface_arrival_pending(&world, origin, true));
        state.advance_transit(&mut world, 30);
        assert!(!state.surface_arrival_pending(&world, destination, true));

        let x_wing = world.fighter_classes.insert(crate::world::FighterClass {
            name: "X-wing".into(),
            is_alliance: true,
            ..crate::world::FighterClass::default()
        });
        crate::squadrons::add(&mut world.systems[origin].fighters, x_wing, 1);
        state
            .squadrons
            .move_squadrons(
                &mut world,
                true,
                x_wing,
                1,
                crate::squadrons::SquadronPlace::Planet(origin),
                crate::squadrons::SquadronPlace::Planet(destination),
                40,
            )
            .unwrap();
        assert!(state.surface_arrival_pending(&world, destination, true));
        assert!(!state.surface_arrival_pending(&world, destination, false));
    }

    // FUN_00556390: within one system the in-transit bit is written clear
    // and the regiment changes container at once.
    #[test]
    fn a_regiment_unloaded_in_orbit_lands_on_its_sides_planet_at_once() {
        let (mut world, origin, _, fleet, troops) = alliance_world(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        );

        assert_eq!(
            moved,
            Ok(RegimentMove::Placed(RegimentLeg::Surface(origin)))
        );
        assert!(world.systems[origin].ground_units.contains(&troops[0]));
        assert!(state.cargo(fleet).is_empty());
        assert!(state.transits().is_empty());
    }

    // FUN_00556390: each command moves only its own object.
    #[test]
    fn unloading_one_regiment_leaves_the_rest_aboard() {
        let (mut world, origin, _, fleet, troops) = alliance_world(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..2]).unwrap();

        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        )
        .unwrap();

        assert_eq!(state.cargo(fleet), &troops[1..2]);
    }

    // FUN_0053d430: 1/0x28 for another side's destination unless it is an
    // existing, unpopulated system.
    #[test]
    fn a_populated_planet_of_another_side_refuses_a_regiment() {
        let (mut world, origin, _, fleet, troops) = alliance_world(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        world.systems[origin].control = ControlKind::Controlled(Faction::Empire);

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        );

        assert_eq!(moved, Err(TroopTransportError::OtherSideDestination));
        assert_eq!(state.cargo(fleet), &troops[..1]);
        assert!(!world.systems[origin].ground_units.contains(&troops[0]));
    }

    // FUN_0053d430 passes an unpopulated system; FUN_005073d0 then refuses
    // the planet (FUN_00553410, 1/0x24) and FUN_00552300 tries each fleet
    // of the side there. FUN_00500b40 counts every regiment aboard, the
    // mover too, so its own full fleet has no room.
    #[test]
    fn an_unpopulated_planet_of_another_side_sends_a_regiment_aboard_a_fleet_with_room() {
        let (mut world, origin, _, full, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, full, &troops[..1]).unwrap();
        let roomy = add_fleet(&mut world, origin, 2);
        world.systems[origin].control = ControlKind::Controlled(Faction::Empire);
        world.systems[origin].is_populated = false;

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        );

        assert_eq!(moved, Ok(RegimentMove::Placed(RegimentLeg::Fleet(roomy))));
        assert!(state.cargo(full).is_empty());
        assert_eq!(state.cargo(roomy), &troops[..1]);
    }

    // FUN_005073d0 lifts FUN_00553410's refusal for a regiment (0x204,
    // 0x10..0x14) at a system that is explored (+0x88 & 2), unpopulated
    // (+0x88 & 1 clear) and neutral (+0x24 & 0xc0 == 0xc0); the blockade's
    // 0x90/4 still stands.
    #[test]
    fn a_regiment_lands_on_an_explored_unpopulated_neutral_planet() {
        let neutral = |world: &mut GameWorld, origin: SystemKey| {
            let s = &mut world.systems[origin];
            (s.control, s.is_populated) = (ControlKind::Uncontrolled, false);
        };
        let (mut world, origin, _, fleet, troops) = alliance_world(1);
        neutral(&mut world, origin);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        );
        assert_eq!(
            moved,
            Ok(RegimentMove::Placed(RegimentLeg::Surface(origin)))
        );
        assert!(world.systems[origin].ground_units.contains(&troops[0]));

        // Controlled(Neutral) is neutral too.
        let (mut world, origin, _, fleet, troops) = alliance_world(1);
        neutral(&mut world, origin);
        world.systems[origin].control = ControlKind::Controlled(Faction::Neutral);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        );
        assert_eq!(
            moved,
            Ok(RegimentMove::Placed(RegimentLeg::Surface(origin)))
        );

        // Not when unexplored, populated or blockaded.
        let edits: [fn(&mut System); 2] = [
            |s| s.exploration_status = ExplorationStatus::Unexplored,
            |s| s.is_populated = true,
        ];
        for edit in edits {
            let (mut world, origin, _, fleet, troops) = alliance_world(1);
            neutral(&mut world, origin);
            edit(&mut world.systems[origin]);
            let mut state = TroopTransportState::new();
            state.embark(&mut world, fleet, &troops[..1]).unwrap();
            let moved = move_to(
                &mut state,
                &mut world,
                troops[0],
                RegimentTarget::System(origin),
            );
            assert_eq!(moved, Err(TroopTransportError::OtherSideDestination));
        }
        let (mut world, origin, _, fleet, troops) = alliance_world(1);
        neutral(&mut world, origin);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        let moved = state.move_regiment(
            &mut world,
            &MovementState::new(),
            &HashSet::from([origin]),
            troops[0],
            RegimentTarget::System(origin),
            10,
        );
        assert_eq!(moved, Err(TroopTransportError::DestinationBlockaded));
    }

    // FUN_005073d0 reads the explored bit (+0x88 & 2) for the open neutral
    // planet; the side's copy carries it (System_SyncExplored FUN_0050fc80,
    // fog-of-war.md), so a Rim system the side has seen takes the landing
    // though the shared status still says unexplored. Else the regiment
    // stays in its fleet and the AI's landing (FUN_004b1440) repeats.
    #[test]
    fn a_regiment_lands_where_its_side_s_copy_is_explored() {
        let setup = |explored: bool| {
            let (mut world, origin, _, fleet, troops) = alliance_world(2);
            let s = &mut world.systems[origin];
            (s.control, s.is_populated) = (ControlKind::Uncontrolled, false);
            s.exploration_status = ExplorationStatus::Unexplored;
            let id = s.dat_id;
            world.object_views.system_bits.alliance.insert(
                id,
                crate::object_views::SystemCopyBits {
                    explored,
                    destroyed: false,
                },
            );
            let mut state = TroopTransportState::new();
            state.embark(&mut world, fleet, &troops[..1]).unwrap();
            let moved = move_to(
                &mut state,
                &mut world,
                troops[0],
                RegimentTarget::System(origin),
            );
            (moved, origin)
        };
        let (moved, origin) = setup(true);
        assert_eq!(
            moved,
            Ok(RegimentMove::Placed(RegimentLeg::Surface(origin)))
        );
        // The side's copy unexplored: the planet refuses, and the regiment's
        // own fleet, with room, keeps it.
        let (moved, _) = setup(false);
        assert_eq!(moved, Ok(RegimentMove::Unchanged));
    }

    // FUN_005073d0: 0x90/4 for a blockaded planet, which a regiment keeps
    // when no fleet of its side there has room.
    #[test]
    fn a_blockaded_planet_refuses_a_regiment_with_no_room_aboard() {
        let (mut world, origin, _, fleet, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        let blockaded = HashSet::from([origin]);

        let moved = state.move_regiment(
            &mut world,
            &MovementState::new(),
            &blockaded,
            troops[0],
            RegimentTarget::System(origin),
            10,
        );

        assert_eq!(moved, Err(TroopTransportError::DestinationBlockaded));
        assert_eq!(state.cargo(fleet), &troops[..1]);
    }

    // FUN_004f63f0: a regiment's speed is GNPRTB 1 (100), so FUN_00555920
    // never refuses it 1/0x18; FUN_00556430 times the trip with
    // FUN_0055d8c0.
    #[test]
    fn a_regiment_travels_to_another_planet_of_its_side_at_the_default_speed() {
        let (mut world, origin, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        );

        let transit = RegimentTransit {
            troop: troops[0],
            origin,
            leg: RegimentLeg::Surface(destination),
            arrival_tick: 30,
        };
        assert_eq!(moved, Ok(RegimentMove::Departed(transit.clone())));
        assert_eq!(state.transits(), std::slice::from_ref(&transit));
        assert_eq!(regiment_system(&world, troops[0]), None);
        assert!(state.advance_transit(&mut world, 29).arrived.is_empty());
        assert_eq!(state.advance_transit(&mut world, 30).arrived, vec![transit]);
        assert!(world.systems[destination].ground_units.contains(&troops[0]));
        assert!(state.transits().is_empty());
    }

    // FUN_0053c2e0: the Confirmed Move's line gives the days the move
    // itself would take. port: none within the regiment's own system, as
    // the move places it at once.
    #[test]
    fn a_regiments_move_days_are_the_trips_and_nothing_moves() {
        let (mut world, origin, destination, fleet, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        let blockaded = HashSet::new();
        let days = |state: &TroopTransportState, world: &GameWorld, target| {
            state.move_days(world, &MovementState::new(), &blockaded, troops[0], target)
        };

        // alliance_world: 20 days to the destination.
        assert_eq!(
            days(&state, &world, RegimentTarget::System(destination)),
            Ok(20)
        );
        assert_eq!(days(&state, &world, RegimentTarget::Fleet(fleet)), Ok(0));
        assert_eq!(days(&state, &world, RegimentTarget::System(origin)), Ok(0));
        assert!(state.transits().is_empty());
        assert!(world.systems[origin].ground_units.contains(&troops[0]));

        world.systems[destination].control = ControlKind::Controlled(Faction::Empire);
        world.systems[destination].is_populated = true;
        assert_eq!(
            days(&state, &world, RegimentTarget::System(destination)),
            Err(TroopTransportError::OtherSideDestination)
        );
        world.systems[destination].control = ControlKind::Controlled(Faction::Alliance);
        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        );
        // move_to gives the order on day 10.
        assert!(matches!(
            moved,
            Ok(RegimentMove::Departed(RegimentTransit {
                arrival_tick: 30,
                ..
            }))
        ));
    }

    // An autoscrapped regiment (FUN_004f8850) leaves its journey and its
    // fleet with it.
    #[test]
    fn a_regiment_destroyed_on_its_way_never_arrives() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();
        assert!(state.forget_transit(troops[0]));
        assert!(!state.forget_transit(troops[0]));
        world.troops.remove(troops[0]);
        assert_eq!(state.advance_transit(&mut world, 30).arrived, vec![]);
        assert_eq!(world.systems[destination].ground_units, vec![]);
    }

    #[test]
    fn the_carrier_is_the_fleet_holding_the_regiment() {
        let (mut world, _, _, fleet, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        assert_eq!(state.carrier(troops[0]), Some(fleet));
        assert_eq!(state.carrier(troops[1]), None);
    }

    // FUN_00578d00: the move command's validation runs the same checks as
    // the move and changes nothing.
    #[test]
    fn the_move_check_matches_the_move_and_changes_nothing() {
        let (mut world, origin, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        let blockaded = HashSet::new();
        let check = |state: &TroopTransportState, world: &GameWorld, target| {
            state.check_move_regiment(world, &MovementState::new(), &blockaded, troops[0], target)
        };
        assert_eq!(
            check(&state, &world, RegimentTarget::System(destination)),
            Ok(())
        );
        assert!(state.transits().is_empty());
        assert!(world.systems[origin].ground_units.contains(&troops[0]));
        world.systems[destination].control = ControlKind::Controlled(Faction::Empire);
        world.systems[destination].is_populated = true;
        assert_eq!(
            check(&state, &world, RegimentTarget::System(destination)),
            Err(TroopTransportError::OtherSideDestination)
        );
        world.systems[destination].control = ControlKind::Controlled(Faction::Alliance);
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();
        assert_eq!(
            check(&state, &world, RegimentTarget::System(origin)),
            Err(TroopTransportError::RegimentEnRoute)
        );
    }

    // FUN_004f9860: an en-route object cannot take a Move.
    #[test]
    fn a_travelling_regiment_cannot_move_again() {
        let (mut world, origin, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(origin),
        );

        assert_eq!(moved, Err(TroopTransportError::RegimentEnRoute));
    }

    // FUN_004f8240: a regiment is en route while its container is. A0
    // 2026-11-14-missions-transfer/23..26 and 31..34: a regiment dragged out
    // of an en-route Fleet 1's Troops tab onto the Defenses window stays
    // aboard, with no window or message on screen.
    #[test]
    fn a_regiment_aboard_a_fleet_in_hyperspace_cannot_move() {
        let (mut world, origin, destination, fleet, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();
        let mut movement = MovementState::new();
        movement.order(fleet, origin, destination, 5);

        let moved = state.move_regiment(
            &mut world,
            &movement,
            &HashSet::new(),
            troops[0],
            RegimentTarget::System(origin),
            10,
        );

        assert_eq!(moved, Err(TroopTransportError::RegimentEnRoute));
    }

    // FUN_00500ac0 → FUN_00553410: 1/0x21 for an en-route ship. A0
    // 2026-11-14-missions-transfer/51..67: regiments dragged or moved by
    // menu onto Fleet 1, en route to Drall, stay on the planet with nothing
    // on screen; 70..74, after its arrival, the same drag boards.
    #[test]
    fn a_fleet_in_hyperspace_refuses_a_regiment() {
        let (mut world, origin, destination, fleet, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        let mut movement = MovementState::new();
        movement.order(fleet, origin, destination, 5);

        let moved = state.move_regiment(
            &mut world,
            &movement,
            &HashSet::new(),
            troops[0],
            RegimentTarget::Fleet(fleet),
            10,
        );

        assert_eq!(moved, Err(TroopTransportError::DestinationInTransit));
        assert!(world.systems[origin].ground_units.contains(&troops[0]));
    }

    // FUN_00556390 puts the regiment in the ship's container at once, so it
    // fills the room while it travels (FUN_00500b40).
    #[test]
    fn a_regiment_bound_for_a_fleet_takes_its_room_while_it_travels() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let fleet = add_fleet(&mut world, destination, 1);
        let mut state = TroopTransportState::new();

        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(fleet),
        )
        .unwrap();
        let second = move_to(
            &mut state,
            &mut world,
            troops[1],
            RegimentTarget::Fleet(fleet),
        );

        assert_eq!(
            second,
            Err(TroopTransportError::CapacityExceeded {
                capacity: 1,
                requested: 2,
            })
        );
        assert_eq!(state.incoming_count(fleet), 1);
        state.advance_transit(&mut world, 30);
        assert_eq!(state.cargo(fleet), &troops[..1]);
    }

    // The regiment rides in the ship's container, so it ends its trip
    // aboard wherever the fleet has gone.
    #[test]
    fn a_regiment_boards_its_fleet_where_the_fleet_has_gone() {
        let (mut world, origin, destination, _, troops) = alliance_world(1);
        let fleet = add_fleet(&mut world, destination, 1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(fleet),
        )
        .unwrap();
        world.fleets[fleet].location = origin;

        state.advance_transit(&mut world, 30);

        assert_eq!(state.cargo(fleet), &troops[..1]);
    }

    // FUN_004fc080: GameObjDestroyedOnArrivalNotif.
    #[test]
    fn a_regiment_whose_planet_is_destroyed_is_lost_on_arrival() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();
        world.systems[destination].is_destroyed = true;

        let ended = state.advance_transit(&mut world, 30);

        assert_eq!(ended.lost.len(), 1);
        assert!(!world.troops.contains_key(troops[0]));
        assert!(!world.systems[destination].ground_units.contains(&troops[0]));
    }

    // FUN_004fae40 -> FUN_004f8680 (the regiment's slot +0xb0, vtable
    // 0x0065e438): a change of the destination's holder sets a regiment en
    // route there Autorouting, and the search (FUN_005545e0) sends one of
    // another side to the nearest system of its side; one of the holder's
    // side goes on (seed 1, day 955: Alliance regiments sent to Tralus
    // landed on it after the Empire took it, and stayed).
    #[test]
    fn a_regiment_bound_for_a_planet_that_changes_sides_turns_for_the_nearest_of_its_own() {
        let (mut world, origin, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();
        let before = state.transits().to_vec();

        // The holder's own side: nothing changes.
        let kept = state.autoroute_side_change(&mut world, destination, Faction::Alliance);
        assert_eq!(kept, RegimentArrivals::default());
        assert_eq!(state.transits(), before.as_slice());

        world.systems[destination].control = ControlKind::Controlled(Faction::Empire);
        let routed = state.autoroute_side_change(&mut world, destination, Faction::Empire);

        // Arriving on day 30, then 20 more days back to the origin.
        let turned = RegimentTransit {
            troop: troops[0],
            origin,
            leg: RegimentLeg::Surface(origin),
            arrival_tick: 50,
        };
        assert_eq!(routed.arrived, vec![turned.clone()]);
        assert!(routed.lost.is_empty());
        assert_eq!(state.transits(), std::slice::from_ref(&turned));
        assert!(state.advance_transit(&mut world, 30).arrived.is_empty());
        assert!(!world.systems[destination].ground_units.contains(&troops[0]));
    }

    // FUN_004f8680 -> FUN_005545e0 with no system of its side: slot
    // +0xac(2) destroys the regiment.
    #[test]
    fn a_regiment_whose_side_has_nowhere_left_is_destroyed_when_its_planet_changes_sides() {
        let (mut world, origin, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();
        for system in [origin, destination] {
            world.systems[system].control = ControlKind::Controlled(Faction::Empire);
        }

        let routed = state.autoroute_side_change(&mut world, destination, Faction::Empire);

        assert_eq!(routed.lost.len(), 1);
        assert!(routed.arrived.is_empty());
        assert!(state.transits().is_empty());
        assert!(!world.troops.contains_key(troops[0]));
    }

    // FUN_004fc080: the destination no longer exists on arrival.
    #[test]
    fn a_regiment_whose_fleet_is_gone_is_lost_on_arrival() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let fleet = add_fleet(&mut world, destination, 1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(fleet),
        )
        .unwrap();
        world.fleets.remove(fleet);

        let ended = state.advance_transit(&mut world, 30);

        assert_eq!(ended.lost.len(), 1);
        assert!(state.cargo(fleet).is_empty());
        assert!(!world.troops.contains_key(troops[0]));
    }

    // The regiment is already in the ship's container (FUN_00556390), so
    // it dies with the fleet.
    #[test]
    fn a_regiment_bound_for_a_destroyed_fleet_dies_with_it() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let fleet = add_fleet(&mut world, destination, 1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(fleet),
        )
        .unwrap();

        let destroyed = state.destroy_fleet_cargo(&mut world, fleet);

        assert_eq!(destroyed, vec![troops[0]]);
        assert!(state.transits().is_empty());
        assert!(!world.troops.contains_key(troops[0]));
    }

    #[test]
    fn a_regiment_bound_for_a_merged_fleet_boards_the_survivor() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let first = add_fleet(&mut world, destination, 1);
        let second = add_fleet(&mut world, destination, 1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(first),
        )
        .unwrap();

        state.transfer_fleet(first, second);
        state.advance_transit(&mut world, 30);

        assert_eq!(state.cargo(second), &troops[..1]);
    }

    // FUN_004f6fd0 leaves an object already in the chosen container alone.
    #[test]
    fn moving_a_regiment_onto_the_fleet_it_is_aboard_changes_nothing() {
        let (mut world, _, _, fleet, troops) = alliance_world(2);
        let mut state = TroopTransportState::new();
        state.embark(&mut world, fleet, &troops[..1]).unwrap();

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(fleet),
        );

        assert_eq!(moved, Ok(RegimentMove::Unchanged));
        assert_eq!(state.cargo(fleet), &troops[..1]);
    }

    #[test]
    fn a_regiment_boarding_from_its_planet_goes_aboard() {
        let (mut world, origin, _, fleet, troops) = alliance_world(2);
        let mut state = TroopTransportState::new();

        let moved = move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::Fleet(fleet),
        );

        assert_eq!(moved, Ok(RegimentMove::Placed(RegimentLeg::Fleet(fleet))));
        assert!(!world.systems[origin].ground_units.contains(&troops[0]));
        assert_eq!(state.cargo(fleet), &troops[..1]);
    }

    #[test]
    fn a_travelling_regiment_survives_a_save() {
        let (mut world, _, destination, _, troops) = alliance_world(1);
        let mut state = TroopTransportState::new();
        move_to(
            &mut state,
            &mut world,
            troops[0],
            RegimentTarget::System(destination),
        )
        .unwrap();

        let json = serde_json::to_string(&state).unwrap();
        let decoded: TroopTransportState = serde_json::from_str(&json).unwrap();

        assert_eq!(decoded.transits(), state.transits());
    }

    #[test]
    fn a_refused_regiment_move_reads_as_a_reason() {
        // The message log prints it after "Regiment move rejected: ".
        assert_eq!(
            TroopTransportError::OtherSideDestination.to_string(),
            "the destination belongs to another side"
        );
        assert_eq!(
            TroopTransportError::DestinationBlockaded.to_string(),
            "the destination is blockaded"
        );
    }
}
