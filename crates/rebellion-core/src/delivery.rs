//! En-route delivery of manufactured objects (F-030).
//!
//! A product whose destination differs from its manufacturing facility starts
//! travelling when it completes (`FUN_0052bee0` sets en route active) and
//! reaches its destination after the per-object transit time
//! (`FUN_00514a60` -> `FUN_00556430` -> `FUN_0055d8c0`). Event `0x387` ends the
//! trip (`FUN_004fb520`). See `ghidra/notes/build-delivery.md`.
//!
//! The original keeps the travelling object in its destination container,
//! marked en route and so not usable (`0x004f7b80`). hyp: the port holds it
//! here instead and places it on arrival, so every walk of the destination
//! skips it, not only the usable-mode walks (the disaster `FUN_00511930` and
//! the incident pick); recovered by tracing which walks use modes 3 and 4.

use serde::{Deserialize, Serialize};

use crate::ids::SystemKey;
use crate::manufacturing::{BuildableKind, CompletionEvent, Departure};
use crate::movement::{capital_ship_speed, default_speed, fighter_speed, transit_ticks_between};
use crate::tick::TickEvent;
use crate::world::GameWorld;

/// One manufactured object travelling to its destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    /// The manufacturing system it left.
    pub origin: SystemKey,
    /// Where it goes (`DestinationLocationAtDeparture`, object `+0x3c`).
    pub destination: SystemKey,
    /// The game-day it arrives (`DestinationCount`, object `+0x44`).
    pub arrival_tick: u64,
    /// What was built.
    pub kind: BuildableKind,
    /// The side it belongs to: its building system's holder at departure
    /// (save v100).
    pub side: crate::dat::Faction,
    /// The name its order gave it (`crate::manufacturing::QueueItem::name`,
    /// save v116).
    #[serde(default)]
    pub name: Option<String>,
}

impl Delivery {
    /// Whether this trip is a reroute (`+0x42`, the destination-change
    /// count, not 0): `GameObj_vtf4` (`FUN_004faf50`) raises the count
    /// when an object changes container while EnrouteActive, and the
    /// arrival clears it (`FUN_004fb760`). A reroute starts from the
    /// destroyed system it was bound for ([`DeliveryState::advance`]); a
    /// first trip starts from its yard, or, for a product whose system
    /// was destroyed under it, from that system itself
    /// ([`crate::products::arrive`]).
    ///
    /// port: the count is not saved; it is read back from the trip. A
    /// first trip whose yard is destroyed while it travels reads as a
    /// reroute.
    #[must_use]
    pub fn was_rerouted(&self, world: &GameWorld) -> bool {
        self.origin != self.destination
            && world
                .systems
                .get(self.origin)
                .is_none_or(|system| system.is_destroyed)
    }
}

/// Objects travelling from their facility to their destination.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryState {
    en_route: Vec<Delivery>,
}

/// What one advance produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeliveryAdvance {
    /// Deliveries that arrived, as completions at their destination.
    pub arrivals: Vec<CompletionEvent>,
    /// Deliveries already rerouted once whose destination is gone again
    /// and that found no other place of their side
    /// (`GameObjDestroyedOnArrivalNotif`, event `0x303`, `FUN_004fc080`).
    /// The original raises the notification but shows no message for it:
    /// the `0x303` UI record (class `0x00659778`) has `ret 4` at slot
    /// `+0x1c` (`0x005ae1e0`), the slot `FUN_004974f0` calls to feed a
    /// message class, so Facility Lost (`FUN_00497690`) is never built.
    pub lost: Vec<Delivery>,
    /// Deliveries on their first trip whose destination is gone and that
    /// found no other place of their side: destroyed with reason 2
    /// (`FUN_00515480`, slot `+0xac`) and no `0x303`, since their
    /// destination-change count (`+0x42`) is 0 (`FUN_004fc080`).
    pub scrapped: Vec<Delivery>,
    /// Deliveries that found their destination destroyed and set out again
    /// for the nearest place of their side (Autorouting).
    pub rerouted: Vec<Delivery>,
}

/// Speed of a product while it travels (object slot `+0x34`): a capital
/// ship or fighter squadron uses its class ratings (`FUN_00500820`,
/// `FUN_00502f80`); regiments and facilities use the GNPRTB 1 default
/// (`FUN_004f63f0`).
fn product_speed(world: &GameWorld, kind: BuildableKind) -> i64 {
    match kind {
        BuildableKind::CapitalShip(class) => world.capital_ship_classes.get(class).map_or_else(
            || default_speed(world),
            |class| capital_ship_speed(world, class),
        ),
        BuildableKind::Fighter(class) => world
            .fighter_classes
            .get(class)
            .map_or_else(|| default_speed(world), |class| fighter_speed(world, class)),
        _ => default_speed(world),
    }
}

/// Days a product of `kind` takes from `origin` to `destination`
/// (`FUN_00555b30`: none unless both are systems and differ). Build Selection
/// shows it as the best time to deployment (`FUN_00555f90`).
#[must_use]
pub fn transit_days(
    world: &GameWorld,
    kind: BuildableKind,
    origin: SystemKey,
    destination: SystemKey,
) -> u32 {
    if origin == destination {
        return 0;
    }
    let position = |key: SystemKey| world.systems.get(key).map_or((0, 0), |s| (s.x, s.y));
    transit_ticks_between(
        world,
        position(origin),
        position(destination),
        product_speed(world, kind),
    )
}

impl DeliveryState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Objects still travelling, in departure order.
    #[must_use]
    pub fn en_route(&self) -> &[Delivery] {
        &self.en_route
    }

    /// A regiment, fighter squadron or special force of `side` on its way to
    /// `system`. The original keeps it in the destination's container, en
    /// route (`FUN_005150c0` -> `FUN_00556430`, `ghidra/notes/build-delivery.md`),
    /// so the defenses icon's walks (mode 3, `FUN_00504c40` regiments,
    /// `FUN_005039d0` squadrons) hold it, and its own move and scrap
    /// commands refuse it while it travels.
    #[must_use]
    pub fn surface_arrival_pending(&self, system: SystemKey, side: crate::dat::Faction) -> bool {
        self.en_route.iter().any(|delivery| {
            delivery.destination == system
                && delivery.side == side
                && matches!(
                    delivery.kind,
                    BuildableKind::Troop(_)
                        | BuildableKind::Fighter(_)
                        | BuildableKind::SpecialForce(_)
                )
        })
    }

    /// Start each departure on its trip; the arrival day is the completion
    /// day plus the transit time from the facility's system to the
    /// destination (`FUN_00556430`: `+0x44 = clock + ticks`).
    pub fn depart(&mut self, world: &GameWorld, departures: &[Departure]) {
        for departure in departures {
            let position = |key: SystemKey| world.systems.get(key).map_or((0, 0), |s| (s.x, s.y));
            let ticks = transit_ticks_between(
                world,
                position(departure.origin),
                position(departure.destination),
                product_speed(world, departure.kind),
            );
            let side = world
                .systems
                .get(departure.origin)
                .and_then(crate::uprising::holder)
                .unwrap_or(crate::dat::Faction::Neutral);
            self.en_route.push(Delivery {
                origin: departure.origin,
                destination: departure.destination,
                arrival_tick: departure.tick + u64::from(ticks),
                kind: departure.kind,
                side,
                name: departure.name.clone(),
            });
        }
    }

    /// Deliver every object whose arrival day has come.
    ///
    /// An object en route is already a child of its destination. When that
    /// system is destroyed, its destroyed hook (`FUN_004fb520`) calls slot
    /// `+0xb4` (`FUN_004f8710`) on it: completed but EnrouteActive, it is
    /// not destroyed but set Autorouting, and the autoroute search
    /// (`FUN_005545e0`, [`crate::missions::nearest_place`]) finds the
    /// nearest place of its side. With no such place it is lost.
    ///
    /// port: the new trip starts from the destroyed system on the arrival
    /// day, not on the day of the destruction.
    pub fn advance(&mut self, world: &GameWorld, tick_events: &[TickEvent]) -> DeliveryAdvance {
        let Some(now) = tick_events.last().map(|event| event.tick) else {
            return DeliveryAdvance::default();
        };
        let mut result = DeliveryAdvance::default();
        let mut remaining = Vec::with_capacity(self.en_route.len());
        for delivery in std::mem::take(&mut self.en_route) {
            if delivery.arrival_tick > now {
                remaining.push(delivery);
            } else if world
                .systems
                .get(delivery.destination)
                .is_none_or(|s| s.is_destroyed)
            {
                reroute(world, delivery, now, &mut result, &mut remaining);
            } else {
                result.arrivals.push(CompletionEvent {
                    system: delivery.destination,
                    tick: delivery.arrival_tick,
                    kind: delivery.kind,
                    name: delivery.name,
                    fleet: None,
                });
            }
        }
        self.en_route = remaining;
        result
    }

    /// A change of `system`'s holder to `holder` for the objects on their
    /// way there. `FUN_004fae40` walks the system in mode 3, those en route
    /// included, and calls slot `+0xb0` on each: `FUN_004f8680` sets an
    /// EnrouteActive object Autorouting (`FUN_004f78e0(1)`), and the
    /// autoroute search (`FUN_005545e0`, [`crate::missions::nearest_place`])
    /// keeps one of the holder's side where it goes (its first step,
    /// `FUN_00554740`, accepts its own container) and sends another side's
    /// to the nearest place of its side; with no such place it is lost, as
    /// at a destroyed destination ([`Self::advance`]).
    ///
    /// port: the new trip starts from `system` on the old arrival day, as a
    /// squadron's does ([`crate::squadrons::SquadronTransits::autoroute_side_change`]).
    pub fn autoroute_side_change(
        &mut self,
        world: &GameWorld,
        system: SystemKey,
        holder: crate::dat::Faction,
    ) -> DeliveryAdvance {
        let mut result = DeliveryAdvance::default();
        let mut remaining = Vec::with_capacity(self.en_route.len());
        for delivery in std::mem::take(&mut self.en_route) {
            if delivery.destination == system && delivery.side != holder {
                let day = delivery.arrival_tick;
                reroute(world, delivery, day, &mut result, &mut remaining);
            } else {
                remaining.push(delivery);
            }
        }
        self.en_route = remaining;
        result
    }
}

/// Send `delivery` from its destination to the nearest place of its side,
/// leaving on day `now`, or count it lost (a second trip) or scrapped (a
/// first) when its side has none (`FUN_005545e0`, `FUN_004fc080`).
fn reroute(
    world: &GameWorld,
    delivery: Delivery,
    now: u64,
    result: &mut DeliveryAdvance,
    remaining: &mut Vec<Delivery>,
) {
    let from = world.systems.get(delivery.destination).map(|s| (s.x, s.y));
    let place = from.and_then(|(x, y)| {
        crate::missions::nearest_place(
            world,
            delivery.side,
            (i64::from(x), i64::from(y)),
            Some(delivery.destination),
        )
        .map(|place| (place, (x, y)))
    });
    match place {
        Some((place, from)) => {
            let to = world.systems.get(place).map_or(from, |s| (s.x, s.y));
            let ticks = transit_ticks_between(world, from, to, product_speed(world, delivery.kind));
            let next = Delivery {
                origin: delivery.destination,
                destination: place,
                arrival_tick: now + u64::from(ticks),
                ..delivery
            };
            result.rerouted.push(next.clone());
            remaining.push(next);
        }
        None if delivery.was_rerouted(world) => result.lost.push(delivery),
        None => result.scrapped.push(delivery),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dat::{ExplorationStatus, SectorGroup};
    use crate::ids::DatId;
    use crate::ids::TroopKey;
    use crate::world::{CapitalShipClass, ControlKind, FighterClass, Sector, System};

    fn world_with_systems(positions: &[(u16, u16)]) -> (GameWorld, Vec<SystemKey>) {
        let mut world = GameWorld::default();
        let sector = world.sectors.insert(Sector {
            dat_id: DatId::new(0x9200_0000),
            name: "Test".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: vec![],
        });
        let keys = positions
            .iter()
            .map(|&(x, y)| {
                world.systems.insert(System {
                    dat_id: DatId::new(0x9000_0000),
                    name: format!("Sys@{x},{y}"),
                    sector,
                    x,
                    y,
                    exploration_status: ExplorationStatus::Explored,
                    popularity_alliance: 0.5,
                    popularity_empire: 0.5,
                    is_populated: true,
                    ..Default::default()
                })
            })
            .collect();
        (world, keys)
    }

    fn departure(
        origin: SystemKey,
        destination: SystemKey,
        tick: u64,
        kind: BuildableKind,
    ) -> Departure {
        Departure {
            origin,
            destination,
            tick,
            kind,
            name: None,
        }
    }

    /// A regiment of a class of its own, distinct per `keys` entry.
    fn troop(keys: &mut slotmap::SlotMap<TroopKey, ()>) -> BuildableKind {
        keys.insert(());
        BuildableKind::Troop(crate::ids::DatId::new(0x1000_0000 | keys.len() as u32))
    }

    // FUN_004f63f0: a regiment travels at the GNPRTB 1 default, 100;
    // FUN_0055d8c0: isqrt(30^2 + 40^2) = 50, 50 / 5 * 100 / 100 = 10 days.
    #[test]
    fn a_regiment_arrives_after_the_default_speed_transit() {
        let (world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[0], systems[1], 7, kind)]);
        assert_eq!(state.en_route()[0].arrival_tick, 17);

        let early = state.advance(&world, &[TickEvent { tick: 16 }]);
        assert!(early.arrivals.is_empty() && early.lost.is_empty());
        let arrived = state.advance(&world, &[TickEvent { tick: 17 }]);
        assert_eq!(
            arrived.arrivals,
            vec![CompletionEvent {
                system: systems[1],
                tick: 17,
                kind,
                name: None,
                fleet: None,
            }]
        );
        assert!(state.en_route().is_empty());
    }

    // FUN_00556430 moves the created object itself, so a ship delivered to
    // another system keeps the name its order gave it (FUN_0052a140,
    // FUN_00517760).
    #[test]
    fn a_delivered_product_arrives_with_the_name_its_order_gave_it() {
        let (world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        let named = Departure {
            name: Some("Carrack Light Cruiser 2".into()),
            ..departure(systems[0], systems[1], 7, kind)
        };
        state.depart(&world, &[named]);
        let arrived = state.advance(&world, &[TickEvent { tick: 17 }]);
        assert_eq!(
            arrived.arrivals[0].name.as_deref(),
            Some("Carrack Light Cruiser 2")
        );
    }

    // FUN_005150c0 -> FUN_00556430: a product travels inside its
    // destination's container, so the defenses icon's team (walk mode 3)
    // holds a regiment, squadron or special force on its way; a capital ship
    // joins a fleet instead. A0 2026-11-11-icon-menu-topic/30.
    #[test]
    fn a_regiment_squadron_or_special_force_on_its_way_is_pending_where_it_goes() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let regiment = troop(&mut slotmap::SlotMap::with_key());
        let ship = BuildableKind::CapitalShip(
            world
                .capital_ship_classes
                .insert(CapitalShipClass::default()),
        );
        let squadron = BuildableKind::Fighter(world.fighter_classes.insert(Default::default()));
        let special = BuildableKind::SpecialForce(crate::ids::DatId::new(0x3c00_0001));
        let delivery = |kind| Delivery {
            origin: systems[0],
            destination: systems[1],
            arrival_tick: 10,
            kind,
            side: crate::dat::Faction::Empire,
            name: None,
        };
        let mut state = DeliveryState::new();
        assert!(!state.surface_arrival_pending(systems[1], crate::dat::Faction::Empire));
        state.en_route.push(delivery(ship));
        assert!(!state.surface_arrival_pending(systems[1], crate::dat::Faction::Empire));
        for kind in [regiment, squadron, special] {
            let mut state = DeliveryState::new();
            state.en_route.push(delivery(kind));
            assert!(state.surface_arrival_pending(systems[1], crate::dat::Faction::Empire));
            assert!(!state.surface_arrival_pending(systems[1], crate::dat::Faction::Alliance));
            assert!(!state.surface_arrival_pending(systems[0], crate::dat::Faction::Empire));
        }
    }

    // FUN_00500820: a capital ship travels at its class hyperdrive.
    #[test]
    fn a_capital_ship_travels_at_its_class_hyperdrive() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let class = world.capital_ship_classes.insert(CapitalShipClass {
            hyperdrive: 60,
            ..CapitalShipClass::default()
        });
        let mut state = DeliveryState::new();
        state.depart(
            &world,
            &[departure(
                systems[0],
                systems[1],
                0,
                BuildableKind::CapitalShip(class),
            )],
        );
        // 50 / 5 * 60 / 100 = 6.
        assert_eq!(state.en_route()[0].arrival_tick, 6);
    }

    // An object en route whose destination is destroyed and that finds no
    // place of its side (FUN_005545e0) is destroyed with reason 2
    // (FUN_00515480, slot +0xac). FUN_004fc080 raises 0x303 only for a
    // destination-change count (+0x42) not 0: on a first trip it is
    // scrapped silently (ghidra/notes/facility-autoroute-on-side-change.md;
    // this test expected a loss before that trace).
    #[test]
    fn a_first_trip_to_a_destroyed_system_with_nowhere_to_go_is_scrapped_silently() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[0], systems[1], 0, kind)]);
        world.systems[systems[1]].is_destroyed = true;
        let result = state.advance(&world, &[TickEvent { tick: 10 }]);
        assert!(result.arrivals.is_empty());
        assert!(result.lost.is_empty());
        assert_eq!(result.scrapped.len(), 1);
        assert!(state.en_route().is_empty());
    }

    // A product whose system was destroyed under it sets out from there
    // (crate::products::arrive: origin and destination the same system);
    // with no place it is on its first trip, so no 0x303 (FUN_004fc080).
    #[test]
    fn a_product_stranded_in_a_destroyed_system_with_nowhere_to_go_is_scrapped_silently() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[1], systems[1], 3, kind)]);
        world.systems[systems[1]].is_destroyed = true;
        let result = state.advance(&world, &[TickEvent { tick: 10 }]);
        assert!(result.lost.is_empty());
        assert_eq!(result.scrapped.len(), 1);
    }

    // A rerouted object (GameObj_vtf4 FUN_004faf50 raised +0x42) whose new
    // destination is destroyed too and that finds no place raises 0x303,
    // GameObjDestroyedOnArrivalNotif (FUN_004fc080): Facility Lost.
    #[test]
    fn a_rerouted_delivery_whose_new_destination_falls_with_nowhere_to_go_is_lost() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40), (45, 60)]);
        world.systems[systems[2]].control = ControlKind::Controlled(crate::dat::Faction::Alliance);
        world.systems[systems[0]].control = ControlKind::Controlled(crate::dat::Faction::Alliance);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[0], systems[1], 0, kind)]);
        world.systems[systems[1]].is_destroyed = true;
        let first = state.advance(&world, &[TickEvent { tick: 10 }]);
        assert_eq!(first.rerouted.len(), 1);
        assert!(first.scrapped.is_empty() && first.lost.is_empty());
        let rerouted = &state.en_route()[0];
        assert!(rerouted.was_rerouted(&world));
        world.systems[systems[2]].is_destroyed = true;
        world.systems[systems[0]].control = ControlKind::Uncontrolled;
        let second = state.advance(&world, &[TickEvent { tick: 100 }]);
        assert!(second.scrapped.is_empty());
        assert_eq!(second.lost.len(), 1);
    }

    // FUN_004fb520 -> FUN_004f8710: a completed, en-route object of a
    // destroyed system is set Autorouting, not destroyed; the autoroute
    // search (FUN_005545e0) sends it to the nearest system of its side.
    #[test]
    fn a_delivery_to_a_destroyed_system_reroutes_to_the_nearest_place_of_its_side() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40), (45, 60), (90, 120)]);
        for &held in &[systems[0], systems[2], systems[3]] {
            world.systems[held].control = ControlKind::Controlled(crate::dat::Faction::Alliance);
        }
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[0], systems[1], 0, kind)]);
        assert_eq!(state.en_route()[0].side, crate::dat::Faction::Alliance);
        world.systems[systems[1]].is_destroyed = true;

        let result = state.advance(&world, &[TickEvent { tick: 10 }]);
        assert!(result.arrivals.is_empty() && result.lost.is_empty());
        assert_eq!(result.rerouted.len(), 1);
        // From the destroyed system to the nearest held one (25 away, 5
        // days at the default speed), not the origin 50 away.
        let next = &state.en_route()[0];
        assert_eq!((next.origin, next.destination), (systems[1], systems[2]));
        assert_eq!(next.arrival_tick, 15);

        let arrived = state.advance(&world, &[TickEvent { tick: 15 }]);
        assert_eq!(arrived.arrivals.len(), 1);
        assert_eq!(arrived.arrivals[0].system, systems[2]);
    }

    // FUN_004fae40 -> FUN_004f8680: a change of the destination's holder
    // sets each EnrouteActive object there Autorouting; the search
    // (FUN_005545e0) keeps one of the holder's side (FUN_00554740) and sends
    // another side's to the nearest place of its side (seed 1, day 955: an
    // Alliance regiment ordered for Tralus landed on it after the Empire
    // took it, and stayed there).
    #[test]
    fn a_delivery_to_a_system_that_changes_sides_reroutes_unless_it_is_the_holder_s() {
        use crate::dat::Faction;
        let (mut world, systems) =
            world_with_systems(&[(0, 0), (30, 40), (45, 60), (90, 120), (30, 0)]);
        for &held in &[systems[0], systems[1], systems[2], systems[3]] {
            world.systems[held].control = ControlKind::Controlled(Faction::Alliance);
        }
        world.systems[systems[4]].control = ControlKind::Controlled(Faction::Empire);
        let mut keys = slotmap::SlotMap::with_key();
        let (ours, theirs, elsewhere) = (troop(&mut keys), troop(&mut keys), troop(&mut keys));
        let mut state = DeliveryState::new();
        state.depart(
            &world,
            &[
                departure(systems[0], systems[1], 0, ours),
                departure(systems[4], systems[1], 0, theirs),
                departure(systems[0], systems[3], 0, elsewhere),
            ],
        );
        let before = state.en_route().to_vec();
        world.systems[systems[1]].control = ControlKind::Controlled(Faction::Empire);

        let result = state.autoroute_side_change(&world, systems[1], Faction::Empire);

        assert_eq!(result.rerouted.len(), 1);
        assert!(result.lost.is_empty() && result.scrapped.is_empty());
        let rerouted = state.en_route().iter().find(|d| d.kind == ours).unwrap();
        // From Tralus on its old arrival day (10) to the nearest Alliance
        // system, 25 away: 5 more days.
        assert_eq!(
            (rerouted.origin, rerouted.destination),
            (systems[1], systems[2])
        );
        assert_eq!(rerouted.arrival_tick, 15);
        for kind in [theirs, elsewhere] {
            let kept = state.en_route().iter().find(|d| d.kind == kind);
            assert_eq!(kept, before.iter().find(|d| d.kind == kind));
        }
    }

    // FUN_004f8680 -> FUN_005545e0 with no place of its side: slot +0xac(2)
    // destroys it; on a first trip without a 0x303 (FUN_004fc080).
    #[test]
    fn a_delivery_whose_side_has_nowhere_left_is_scrapped_when_its_destination_changes_sides() {
        use crate::dat::Faction;
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        world.systems[systems[0]].control = ControlKind::Controlled(Faction::Alliance);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[0], systems[1], 0, kind)]);
        // No system of its side, none contested, none of the other side but
        // the one that changed (FUN_005545e0's five rules).
        world.systems[systems[0]].control = ControlKind::Uncontrolled;
        world.systems[systems[1]].control = ControlKind::Controlled(Faction::Empire);

        let result = state.autoroute_side_change(&world, systems[1], Faction::Empire);

        assert_eq!(result.scrapped.len(), 1);
        assert!(result.rerouted.is_empty() && result.lost.is_empty());
        assert!(state.en_route().is_empty());
    }

    #[test]
    fn an_advance_without_ticks_delivers_nothing() {
        let (world, systems) = world_with_systems(&[(0, 0), (3, 4)]);
        let kind = troop(&mut slotmap::SlotMap::with_key());
        let mut state = DeliveryState::new();
        state.depart(&world, &[departure(systems[0], systems[1], 0, kind)]);
        assert_eq!(state.advance(&world, &[]), DeliveryAdvance::default());
        assert_eq!(state.en_route().len(), 1);
    }

    #[test]
    fn deliveries_arrive_in_departure_order_and_later_ones_keep_travelling() {
        let (world, systems) = world_with_systems(&[(0, 0), (30, 40), (300, 400)]);
        let mut keys = slotmap::SlotMap::with_key();
        let near = troop(&mut keys);
        let far = troop(&mut keys);
        let mut state = DeliveryState::new();
        state.depart(
            &world,
            &[
                departure(systems[0], systems[2], 0, far),
                departure(systems[0], systems[1], 0, near),
            ],
        );
        let result = state.advance(&world, &[TickEvent { tick: 50 }]);
        assert_eq!(result.arrivals.len(), 1);
        assert_eq!(result.arrivals[0].kind, near);
        assert_eq!(state.en_route()[0].kind, far);
        // 500 / 5 * 100 / 100 = 100.
        assert_eq!(state.en_route()[0].arrival_tick, 100);
    }

    // FUN_00502f80: a squadron travels at its FIGHTSD hyperdrive, else its
    // damaged rating, else the default.
    #[test]
    fn a_fighter_squadron_travels_at_its_class_hyperdrive_then_its_damaged_rating() {
        let (mut world, systems) = world_with_systems(&[(0, 0), (30, 40)]);
        let rated = world.fighter_classes.insert(FighterClass {
            hyperdrive: 40,
            hyperdrive_if_damaged: 90,
            ..FighterClass::default()
        });
        let damaged_only = world.fighter_classes.insert(FighterClass {
            hyperdrive_if_damaged: 70,
            ..FighterClass::default()
        });
        let unrated = world.fighter_classes.insert(FighterClass::default());
        let mut state = DeliveryState::new();
        state.depart(
            &world,
            &[
                departure(systems[0], systems[1], 0, BuildableKind::Fighter(rated)),
                departure(
                    systems[0],
                    systems[1],
                    0,
                    BuildableKind::Fighter(damaged_only),
                ),
                departure(systems[0], systems[1], 0, BuildableKind::Fighter(unrated)),
            ],
        );
        // 50 / 5 = 10 steps, scaled by 40, 70, and the default 100.
        let arrivals: Vec<u64> = state.en_route().iter().map(|d| d.arrival_tick).collect();
        assert_eq!(arrivals, vec![4, 7, 10]);
    }
}
