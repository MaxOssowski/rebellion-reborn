use super::*;
use crate::dat::{ExplorationStatus, SectorGroup};
use crate::troop_transport::RegimentTransit;
use crate::world::{ControlKind, Fleet, Sector, System, TroopUnit};

/// An Imperial regiment class (TROOPSD family 0x10). port: test data.
const ARMY: DatId = DatId(0x1000_0002);

struct Setup {
    world: GameWorld,
    transport: TroopTransportState,
    movement: MovementState,
    coruscant: SystemKey,
    chandrila: SystemKey,
    regiment: TroopKey,
}

/// port: a test system with SYSTEMSD's family 0x90 id.
fn system(world: &mut GameWorld, id: u32, name: &str, control: ControlKind) -> SystemKey {
    let sector = world.sectors.keys().next().unwrap_or_else(|| {
        world.sectors.insert(Sector {
            dat_id: DatId::new(0x9200_0000),
            name: "Sector".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: vec![],
        })
    });
    world.systems.insert(System {
        dat_id: DatId::new(0x9000_0000 | id),
        name: name.into(),
        sector,
        exploration_status: ExplorationStatus::Explored,
        popularity_alliance: 0.5,
        popularity_empire: 0.5,
        is_populated: true,
        control,
        ..Default::default()
    })
}

/// Chandrila (Imperial) with an Imperial regiment on its surface, and
/// Coruscant (Imperial). port: test data.
fn setup() -> Setup {
    let mut world = GameWorld::default();
    let empire = ControlKind::Controlled(Faction::Empire);
    let coruscant = system(&mut world, 1, "Coruscant", empire);
    let chandrila = system(&mut world, 2, "Chandrila", empire);
    let regiment = world.troops.insert(TroopUnit {
        class_dat_id: ARMY,
        is_alliance: false,
        regiment_strength: 5,
    });
    world.systems[chandrila].ground_units.push(regiment);
    Setup {
        world,
        transport: TroopTransportState::new(),
        movement: MovementState::new(),
        coruscant,
        chandrila,
        regiment,
    }
}

fn fleet(world: &mut GameWorld, at: SystemKey, is_alliance: bool) -> crate::ids::FleetKey {
    world.fleets.insert(Fleet {
        location: at,
        is_alliance,
        ..Default::default()
    })
}

fn step(setup: &mut Setup) {
    advance(&mut setup.world, &setup.transport, &setup.movement);
}

fn alliance_view(setup: &Setup) -> Option<RegimentView> {
    let id = setup.world.object_views.regiment_id(setup.regiment)?;
    match setup.world.object_views.view(Faction::Alliance, id)? {
        ObjectView::Regiment(view) => Some(view.clone()),
    }
}

/// Takes the regiment off `from`'s surface onto the road to `to`.
fn send_to(setup: &mut Setup, from: SystemKey, to: SystemKey, arrival: u64) {
    let regiment = setup.regiment;
    setup.world.systems[from]
        .ground_units
        .retain(|key| *key != regiment);
    setup.transport.push_transit(RegimentTransit {
        troop: regiment,
        origin: from,
        leg: RegimentLeg::Surface(to),
        arrival_tick: arrival,
    });
}

/// The regiment lands on `at`.
fn land(setup: &mut Setup, at: SystemKey) {
    let regiment = setup.regiment;
    assert!(setup.transport.forget_transit(regiment));
    setup.world.systems[at].ground_units.push(regiment);
}

#[test]
fn a_queued_push_is_taken_by_the_days_step() {
    // Espionage's success queues Event319_Handle level 10 (FUN_00573610);
    // the day's step copies the system's regiments for the side.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, chandrila);
    step(&mut setup);
    assert!(!alliance_view(&setup).unwrap().live);
    assert!(setup.world.object_views.pushes.is_empty());
}

#[test]
fn a_gone_regiments_id_names_no_live_regiment() {
    let mut setup = setup();
    step(&mut setup);
    let id = setup
        .world
        .object_views
        .regiment_id(setup.regiment)
        .unwrap();
    setup.world.troops.remove(setup.regiment);
    assert_eq!(
        setup.world.object_views.regiment_key(&setup.world, id),
        None
    );
    assert_eq!(
        setup
            .world
            .object_views
            .regiment_key(&setup.world, DatId::new(0x1000_0099)),
        None
    );
}

#[test]
fn a_regiment_gets_an_id_of_its_class_family_and_keeps_it() {
    let mut setup = setup();
    step(&mut setup);
    let id = setup
        .world
        .object_views
        .regiment_id(setup.regiment)
        .unwrap();
    assert_eq!(id, DatId::new(0x1000_0001));
    step(&mut setup);
    assert_eq!(
        setup.world.object_views.regiment_id(setup.regiment),
        Some(id)
    );
    assert_eq!(
        setup.world.object_views.regiment_key(&setup.world, id),
        Some(setup.regiment)
    );
    let second = setup.world.troops.insert(TroopUnit {
        class_dat_id: DatId(0x1100_0001),
        is_alliance: true,
        regiment_strength: 1,
    });
    step(&mut setup);
    assert_eq!(
        setup.world.object_views.regiment_id(second),
        Some(DatId::new(0x1100_0002))
    );
    setup.world.troops.remove(second);
    step(&mut setup);
    assert_eq!(setup.world.object_views.regiment_ids.len(), 1);
}

#[test]
fn a_side_holds_no_view_of_an_object_it_never_saw() {
    // FUN_004f9a60: no seen bit, so the copy never goes live.
    let mut setup = setup();
    step(&mut setup);
    assert_eq!(alliance_view(&setup), None);
    assert!(setup.world.object_views.empire.is_empty());
}

#[test]
fn a_fleet_in_the_system_makes_the_sides_view_live() {
    // FUN_0050ac80: the Alliance's seen bit with an Alliance fleet in
    // Chandrila; FUN_004f7bf0: the regiment takes it.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    let view = alliance_view(&setup).unwrap();
    assert!(view.live);
    assert_eq!(view.place, ViewPlace::Surface(DatId::new(0x9000_0002)));
    assert_eq!(view.arrival, None);
    assert_eq!(view.strength, 5);
    assert_eq!(view.class, ARMY);
    assert!(!view.is_alliance);
}

#[test]
fn the_other_sides_fleet_does_not_see_for_the_side() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    fleet(&mut setup.world, chandrila, false);
    step(&mut setup);
    assert_eq!(alliance_view(&setup), None);
}

#[test]
fn holding_the_system_sees_it_without_a_fleet() {
    // FUN_0050ac80: the system's own side bits.
    let mut setup = setup();
    setup.world.systems[setup.chandrila].control = ControlKind::Controlled(Faction::Alliance);
    step(&mut setup);
    assert!(alliance_view(&setup).unwrap().live);
}

#[test]
fn a_fleet_in_hyperspace_does_not_see_the_system_it_left() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let moving = fleet(&mut setup.world, chandrila, true);
    assert!(setup.movement.order(moving, chandrila, coruscant, 10));
    step(&mut setup);
    assert_eq!(alliance_view(&setup), None);
}

#[test]
fn a_regiment_leaving_a_seen_system_freezes_en_route_with_its_eta() {
    // A0 OBJ-02-C010 (18-chandrila-army-regiment-status-enroute-eta-
    // day171-on-day576-stale, 6a1269a1765f7c9b): the copy reads "Enroute,
    // ETA Destination Day 171" long after. FUN_004f9a60: en route
    // (+0x50 bit 4) freezes the copy.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let watcher = fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    assert!(alliance_view(&setup).unwrap().live);
    send_to(&mut setup, chandrila, coruscant, 171);
    step(&mut setup);
    let frozen = alliance_view(&setup).unwrap();
    assert!(!frozen.live);
    assert_eq!(frozen.arrival, Some(171));
    // An object in hyperspace is in its destination (FUN_00556390).
    assert_eq!(frozen.place, ViewPlace::Surface(DatId::new(0x9000_0001)));
    // It lands on Coruscant, which no Alliance fleet sees: the view stays
    // en route.
    setup.world.fleets.remove(watcher);
    land(&mut setup, coruscant);
    step(&mut setup);
    step(&mut setup);
    assert_eq!(alliance_view(&setup), Some(frozen));
}

#[test]
fn a_frozen_view_goes_live_again_in_full_when_the_side_sees_it() {
    // FUN_004f9a60: frozen (2) to live (1) rebuilds the copy (vtable
    // +0x24, FUN_004f8340).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let watcher = fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    send_to(&mut setup, chandrila, coruscant, 171);
    step(&mut setup);
    land(&mut setup, coruscant);
    let regiment = setup.regiment;
    setup.world.troops[regiment].regiment_strength = 2;
    step(&mut setup);
    assert!(!alliance_view(&setup).unwrap().live);
    setup.world.fleets[watcher].location = coruscant;
    step(&mut setup);
    let view = alliance_view(&setup).unwrap();
    assert!(view.live);
    assert_eq!(view.arrival, None);
    assert_eq!(view.strength, 2);
    assert_eq!(view.place, ViewPlace::Surface(DatId::new(0x9000_0001)));
}

#[test]
fn a_fleet_leaving_freezes_the_view_as_it_stood() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let watcher = fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    setup.world.fleets.remove(watcher);
    step(&mut setup);
    setup.world.troops[setup.regiment].regiment_strength = 1;
    step(&mut setup);
    let view = alliance_view(&setup).unwrap();
    assert!(!view.live);
    assert_eq!(view.strength, 5);
}

#[test]
fn a_live_view_follows_each_change() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    setup.world.troops[setup.regiment].regiment_strength = 3;
    step(&mut setup);
    assert_eq!(alliance_view(&setup).unwrap().strength, 3);
}

#[test]
fn a_regiment_destroyed_in_sight_drops_its_view_and_one_out_of_sight_stays() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let regiment = setup.regiment;
    let watcher = fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    let id = setup.world.object_views.regiment_id(regiment).unwrap();
    // Out of sight: the frozen copy stays (hyp).
    let mut out_of_sight = setup.world.clone();
    out_of_sight.fleets.remove(watcher);
    advance(&mut out_of_sight, &setup.transport, &setup.movement);
    out_of_sight.troops.remove(regiment);
    out_of_sight.systems[chandrila].ground_units.clear();
    advance(&mut out_of_sight, &setup.transport, &setup.movement);
    assert!(out_of_sight
        .object_views
        .view(Faction::Alliance, id)
        .is_some());
    // In sight: dropped.
    setup.world.troops.remove(regiment);
    setup.world.systems[chandrila].ground_units.clear();
    step(&mut setup);
    assert!(setup
        .world
        .object_views
        .view(Faction::Alliance, id)
        .is_none());
}

#[test]
fn the_own_sides_objects_get_no_view() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    assert!(setup.world.object_views.empire.is_empty());
    assert_eq!(setup.world.object_views.alliance.len(), 1);
}

#[test]
fn an_intelligence_push_copies_the_systems_regiments_frozen() {
    // Event319_Handle (FUN_0050d5a0) level 10 for Espionage
    // (FUN_00573610), level 8 for Reconnaissance (FUN_0056bee0).
    let mut setup = setup();
    number_regiments(&mut setup.world);
    let updates = push_system(
        &setup.world,
        &setup.transport,
        &setup.movement,
        Faction::Alliance,
        setup.chandrila,
    );
    apply(&mut setup.world, &updates);
    let view = alliance_view(&setup).unwrap();
    assert!(!view.live);
    assert_eq!(view.strength, 5);
    assert!(push_system(
        &setup.world,
        &setup.transport,
        &setup.movement,
        Faction::Alliance,
        setup.coruscant,
    )
    .is_empty());
    // A frozen copy from a push does not follow the regiment.
    setup.world.troops[setup.regiment].regiment_strength = 1;
    step(&mut setup);
    assert_eq!(alliance_view(&setup), Some(view));
}

#[test]
fn seeding_copies_the_regiments_of_systems_in_the_sides_fog() {
    let mut setup = setup();
    let mut fog_alliance = FogState::new(Faction::Alliance);
    let fog_empire = FogState::new(Faction::Empire);
    seed_from_fog(
        &mut setup.world,
        &setup.transport,
        &setup.movement,
        [&fog_alliance, &fog_empire],
    );
    assert_eq!(alliance_view(&setup), None);
    fog_alliance.reveal(setup.chandrila);
    seed_from_fog(
        &mut setup.world,
        &setup.transport,
        &setup.movement,
        [&fog_alliance, &fog_empire],
    );
    let view = alliance_view(&setup).unwrap();
    assert!(!view.live);
    assert_eq!(view.strength, 5);
}

#[test]
fn seeding_copies_a_seen_systems_regiments_live() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    fleet(&mut setup.world, chandrila, true);
    let fog_alliance = FogState::new(Faction::Alliance);
    let fog_empire = FogState::new(Faction::Empire);
    seed_from_fog(
        &mut setup.world,
        &setup.transport,
        &setup.movement,
        [&fog_alliance, &fog_empire],
    );
    assert!(alliance_view(&setup).unwrap().live);
}

#[test]
fn a_regiment_in_a_fleets_cargo_is_placed_in_the_fleets_system() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let regiment = setup.regiment;
    let carrier = fleet(&mut setup.world, chandrila, false);
    setup.world.systems[chandrila].ground_units.clear();
    setup.transport.push_cargo(carrier, regiment);
    fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    let view = alliance_view(&setup).unwrap();
    assert!(view.live);
    assert_eq!(
        view.place,
        ViewPlace::Fleet {
            system: DatId::new(0x9000_0002),
            fleet_name: setup
                .world
                .fleet_name(carrier)
                .unwrap_or_default()
                .to_owned(),
        }
    );
}

/// port: a KDY-150 (DEFFACSD family 0x22) on `at`, the Empire's.
fn battery(world: &mut GameWorld, at: SystemKey) -> crate::ids::DefenseFacilityKey {
    let key = world
        .defense_facilities
        .insert(crate::world::DefenseFacilityInstance {
            class_dat_id: DatId::new(0x2200_0001),
            side: Faction::Empire,
        });
    world.systems[at].defense_facilities.push(key);
    key
}

fn alliance_system_view(setup: &Setup) -> Option<SystemView> {
    let id = setup.world.systems[setup.chandrila].dat_id;
    setup
        .world
        .object_views
        .system(Faction::Alliance, id)
        .cloned()
}

#[test]
fn a_seen_system_is_copied_live_with_its_facilities_and_fields() {
    // FUN_0050ac80: the Alliance fleet sets the seen bit; FUN_004f7bf0: the
    // system's facilities take it.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    battery(&mut setup.world, chandrila);
    setup.world.systems[chandrila].total_energy = 7;
    step(&mut setup);
    assert_eq!(alliance_system_view(&setup), None);
    fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert!(view.live);
    assert_eq!(view.total_energy, 7);
    assert_eq!(view.control, ControlKind::Controlled(Faction::Empire));
    assert_eq!(
        view.defense_facilities,
        [FacilityView {
            class: DatId::new(0x2200_0001),
            side: Faction::Empire,
            is_mine: false,
        }]
    );
}

#[test]
fn an_unseen_system_keeps_its_copy_as_it_was() {
    // FUN_004f9a60: the seen bit gone, the copy freezes (FUN_005404d0).
    // A Rim system: a core system's side syncs into a frozen copy too
    // (a_core_systems_side_and_support_reach_a_frozen_copy).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    to_rim(&mut setup.world, chandrila);
    let watcher = fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    setup.world.fleets.remove(watcher);
    step(&mut setup);
    battery(&mut setup.world, chandrila);
    setup.world.systems[chandrila].control = ControlKind::Uncontrolled;
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert!(!view.live);
    assert!(view.defense_facilities.is_empty());
    assert_eq!(view.control, ControlKind::Controlled(Faction::Empire));
    // Seen again, it is rebuilt.
    fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert!(view.live);
    assert_eq!(view.defense_facilities.len(), 1);
    assert_eq!(view.control, ControlKind::Uncontrolled);
}

/// Moves `system` into a Rim sector of its own. port: test data.
fn to_rim(world: &mut GameWorld, system: SystemKey) {
    let sector = world.sectors.insert(Sector {
        dat_id: DatId::new(0x9200_0001),
        name: "Rim".into(),
        group: SectorGroup::RimOuter,
        x: 0,
        y: 0,
        systems: vec![system],
    });
    world.systems[system].sector = sector;
}

#[test]
fn a_core_systems_side_and_support_reach_a_frozen_copy() {
    // CoreSystem_OnSideChanged (FUN_00567040) and CoreSystem_OnSupportChanged
    // (FUN_00567110) sync the owner, the control kind and the support into
    // both sides' copies with state 3, which ShouldSyncObjectCopy
    // (FUN_005404d0) passes on a frozen copy. Manual, Sector window: who
    // controls core systems and their popular support "are always up to
    // date". The copy stays frozen and keeps its other fields; a Rim
    // system (RimSystem overrides neither) keeps all of them.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let watcher = fleet(&mut setup.world, chandrila, true);
    step(&mut setup);
    setup.world.fleets.remove(watcher);
    step(&mut setup);
    battery(&mut setup.world, chandrila);
    setup.world.systems[chandrila].total_energy = 9;
    setup.world.systems[chandrila].control = ControlKind::Uncontrolled;
    setup.world.systems[chandrila].popularity_alliance = 0.8;
    setup.world.systems[chandrila].popularity_empire = 0.2;
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert!(!view.live);
    assert_eq!(view.control, ControlKind::Uncontrolled);
    assert!((view.popularity_alliance - 0.8).abs() < f32::EPSILON);
    assert!((view.popularity_empire - 0.2).abs() < f32::EPSILON);
    assert!(view.defense_facilities.is_empty());
    assert_eq!(view.total_energy, 0);
    // The same change in a Rim system stays out of the copy.
    to_rim(&mut setup.world, chandrila);
    setup.world.systems[chandrila].control = ControlKind::Controlled(Faction::Empire);
    setup.world.systems[chandrila].popularity_alliance = 0.9;
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert_eq!(view.control, ControlKind::Uncontrolled);
    assert!((view.popularity_alliance - 0.8).abs() < f32::EPSILON);
}

#[test]
fn a_push_copies_the_system_frozen() {
    // Event319_Handle (FUN_0050d5a0) levels 8 and 10 copy the whole system.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    battery(&mut setup.world, chandrila);
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, chandrila);
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert!(!view.live);
    assert_eq!(view.defense_facilities.len(), 1);
}

#[test]
fn a_system_copy_holds_its_squadrons_special_forces_and_characters() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            ..Default::default()
        });
    setup.world.systems[chandrila]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 3,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    let force = setup
        .world
        .special_forces
        .insert(crate::world::SpecialForceUnit {
            class_dat_id: DatId::new(0x3c00_0002),
            is_alliance: false,
            skills: [0; 8],
            on_mission: false,
            on_hidden_mission: false,
        });
    setup.world.systems[chandrila].special_forces.push(force);
    let vader = DatId::new(0x3000_0001);
    setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let watcher = fleet(&mut setup.world, chandrila, true);
    // A killed character is not copied.
    setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0002),
        current_system: Some(chandrila),
        is_killed: true,
        ..Default::default()
    });
    // Nor one aboard a fleet there: it is in the fleet's container, not
    // the system's (FUN_004f7640).
    setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0003),
        current_system: Some(chandrila),
        current_fleet: Some(watcher),
        ..Default::default()
    });
    step(&mut setup);
    let view = alliance_system_view(&setup).unwrap();
    assert_eq!(view.fighters, [(DatId::new(0x1c00_0005), 3)]);
    assert_eq!(view.special_forces, [(DatId::new(0x3c00_0002), false)]);
    assert_eq!(view.characters, [vader]);
}

#[test]
fn seeding_copies_each_system_in_the_sides_fog() {
    let mut setup = setup();
    let mut fog_alliance = FogState::new(Faction::Alliance);
    fog_alliance.reveal(setup.chandrila);
    let fog_empire = FogState::new(Faction::Empire);
    seed_systems_from_fog(
        &mut setup.world,
        &setup.movement,
        [&fog_alliance, &fog_empire],
    );
    assert!(!alliance_system_view(&setup).unwrap().live);
    let coruscant = setup.world.systems[setup.coruscant].dat_id;
    assert!(setup
        .world
        .object_views
        .system(Faction::Alliance, coruscant)
        .is_none());
    // The Empire holds both: they are live in its copies.
    let empire = &setup.world.object_views.empire_systems;
    assert_eq!(empire.len(), 2);
    assert!(empire.values().all(|view| view.live));
}

fn day(setup: &mut Setup, missions: &crate::missions::MissionState) {
    crate::squadrons::number_squadrons(&mut setup.world, &mut setup.transport.squadrons);
    advance_extras(
        &mut setup.world,
        &setup.movement,
        missions,
        &setup.transport,
    );
    step(setup);
}

fn alliance_extras(setup: &Setup, at: SystemKey) -> Option<SystemExtras> {
    let id = setup.world.systems[at].dat_id;
    setup
        .world
        .object_views
        .system_extras(Faction::Alliance, id)
        .cloned()
}

#[test]
fn a_seen_systems_fleets_are_copied_and_stay_when_the_side_looks_away() {
    // FUN_004f9a60: an Imperial fleet in Chandrila copied while the
    // Alliance's fleet there sets the seen bit (FUN_0050ac80), then frozen:
    // it stays listed after it leaves.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let imperial = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    let watcher = setup.world.insert_fleet(Fleet {
        location: chandrila,
        is_alliance: true,
        ..Default::default()
    });
    day(&mut setup, &missions);
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert!(extras.live);
    let serials: Vec<u64> = extras.fleets.iter().map(|fleet| fleet.serial).collect();
    assert_eq!(
        serials,
        [
            setup.world.fleet_serial(imperial),
            setup.world.fleet_serial(watcher)
        ]
    );
    assert!(!extras.fleets[0].is_alliance);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.fleets.remove(imperial);
    day(&mut setup, &missions);
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert!(!extras.live);
    assert_eq!(extras.fleets.len(), 1);
    assert!(!extras.fleets[0].is_alliance);
}

#[test]
fn a_seen_systems_missions_are_copied_by_id_and_side() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut missions = crate::missions::MissionState::new();
    let agent = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0009),
        is_empire: true,
        current_system: Some(setup.coruscant),
        ..Default::default()
    });
    missions.dispatch(crate::missions::MissionRequest::single(
        crate::missions::MissionKind::Diplomacy,
        crate::missions::MissionFaction::Empire,
        agent,
        chandrila,
        None,
        0,
    ));
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert_eq!(extras.missions.len(), 1);
    assert_eq!(extras.missions[0].1, 2);
}

#[test]
fn a_squadron_seen_leaving_for_an_unseen_system_is_copied_there_en_route() {
    // FUN_00556390 puts it in its destination at once, in hyperspace;
    // FUN_004f9a60 freezes the copy there (+0x50 bit 4), as A0 OBJ-02-C010's
    // regiment.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            is_alliance: false,
            ..Default::default()
        });
    fleet(&mut setup.world, chandrila, true);
    setup
        .transport
        .squadrons
        .push_transit_for_test(crate::squadrons::SquadronTransit {
            class: tie,
            count: 2,
            origin: chandrila,
            to: crate::squadrons::SquadronPlace::Planet(coruscant),
            arrival_tick: 171,
            lost: Vec::new(),
            ids: Vec::new(),
            ship: None,
        });
    day(&mut setup, &missions);
    let extras = alliance_extras(&setup, coruscant).unwrap();
    assert!(!extras.live);
    assert_eq!(
        extras.travellers,
        [TravellerCopy::Squadron {
            class: DatId::new(0x1c00_0005),
            is_alliance: false,
            count: 2,
            arrival: 171,
        }]
    );
    assert_eq!(extras.travellers[0].arrival(), 171);
    // Seen live, the destination's copy is rebuilt without it.
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert!(alliance_extras(&setup, coruscant)
        .unwrap()
        .travellers
        .is_empty());
}

#[test]
fn a_character_seen_the_day_before_and_now_on_its_way_is_copied_en_route() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut missions = crate::missions::MissionState::new();
    let vader = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        is_empire: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    // He leaves for unseen Coruscant.
    setup.world.characters[key].current_system = None;
    missions.push_transit(crate::missions::MemberTransit {
        member: crate::missions::MissionMember::Character(key),
        mission_id: 0,
        to: coruscant,
        arrival: 40,
        abode: None,
    });
    day(&mut setup, &missions);
    assert_eq!(
        alliance_extras(&setup, coruscant).unwrap().travellers,
        [TravellerCopy::Character {
            id: vader,
            arrival: 40
        }]
    );
    // An Alliance character is the Alliance's own.
    assert!(setup
        .world
        .object_views
        .empire_extras
        .values()
        .all(|e| e.travellers.is_empty()));
}

#[test]
fn a_character_seen_leaving_for_an_unseen_system_is_copied_en_route_there() {
    // FUN_00556390 makes the destination the traveller's container and
    // FUN_004f9a60 freezes the side's copy with +0x50 bit 4 (en route), so
    // FUN_00465bb0 reads "Name - Destination ( Enroute ) " (0x8744).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut missions = crate::missions::MissionState::new();
    let vader = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        is_empire: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    assert_eq!(
        setup
            .world
            .object_views
            .character_state(Faction::Alliance, vader),
        CharacterCopyState::default()
    );
    setup.world.characters[key].current_system = None;
    missions.push_transit(crate::missions::MemberTransit {
        member: crate::missions::MissionMember::Character(key),
        mission_id: 0,
        to: coruscant,
        arrival: 40,
        abode: None,
    });
    day(&mut setup, &missions);
    let views = &setup.world.object_views;
    assert_eq!(
        views.character(Faction::Alliance, vader),
        Some(&CharacterCopy {
            system: Some(setup.world.systems[coruscant].dat_id),
            ship: None,
        })
    );
    assert_eq!(
        views.character_state(Faction::Alliance, vader),
        CharacterCopyState {
            on_mission: false,
            hidden_mission: false,
            enroute: true,
        }
    );
    // The next days keep it so; once he is seen at Coruscant, the copy is
    // live there with no state.
    day(&mut setup, &missions);
    assert!(
        setup
            .world
            .object_views
            .character_state(Faction::Alliance, vader)
            .enroute
    );
    missions = crate::missions::MissionState::new();
    setup.world.characters[key].current_system = Some(coruscant);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(
        setup
            .world
            .object_views
            .character_state(Faction::Alliance, vader),
        CharacterCopyState::default()
    );
    assert_eq!(
        setup
            .world
            .object_views
            .character(Faction::Alliance, vader)
            .and_then(|copy| copy.system),
        Some(setup.world.systems[coruscant].dat_id)
    );
}

#[test]
fn a_character_copied_on_a_mission_keeps_its_mission_bits_until_seen_again() {
    // FUN_00465bb0: the copy's mission key (+0x68, FUN_0042d170) names a
    // mission, so its row reads "( On Mission )" (0x8745); FUN_00429440
    // opens the Missions window unless the mission is hidden
    // (FUN_00520b70).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let piett = DatId::new(0x3000_0002);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: piett,
        is_empire: true,
        current_system: Some(chandrila),
        on_mission: true,
        on_hidden_mission: true,
        ..Default::default()
    });
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let state = |setup: &Setup| {
        setup
            .world
            .object_views
            .character_state(Faction::Alliance, piett)
    };
    assert_eq!(
        state(&setup),
        CharacterCopyState {
            on_mission: true,
            hidden_mission: true,
            enroute: false,
        }
    );
    // Out of sight the mission ends: the frozen copy keeps it.
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.characters[key].on_mission = false;
    setup.world.characters[key].on_hidden_mission = false;
    day(&mut setup, &missions);
    assert!(state(&setup).on_mission);
    // A captive's copy reads no mission (+0xac bit 0 comes first).
    fleet(&mut setup.world, chandrila, true);
    setup.world.characters[key].on_mission = true;
    setup.world.characters[key].is_captive = true;
    day(&mut setup, &missions);
    assert!(!state(&setup).on_mission);
    // Seen again free, the copy follows.
    setup.world.characters[key].on_mission = false;
    setup.world.characters[key].is_captive = false;
    day(&mut setup, &missions);
    assert_eq!(state(&setup), CharacterCopyState::default());
    // A stale hidden flag off a mission hides nothing.
    setup.world.characters[key].on_hidden_mission = true;
    day(&mut setup, &missions);
    assert_eq!(state(&setup), CharacterCopyState::default());
}

#[test]
fn a_characters_copy_keeps_the_command_word_it_held_when_it_froze() {
    // FUN_004ee350 sets the master's +0x96 and syncs each copy through
    // FUN_004f04f0, which writes only while FUN_005404d0 holds: a frozen
    // copy keeps its old command word for FUN_00465bb0.
    use crate::character_command::CommandKind;
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut missions = crate::missions::MissionState::new();
    let brandei = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: brandei,
        is_empire: true,
        current_system: Some(chandrila),
        command: CommandKind::General,
        ..Default::default()
    });
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let command = |setup: &Setup| {
        setup
            .world
            .object_views
            .character_command(Faction::Alliance, brandei)
    };
    assert_eq!(command(&setup), CommandKind::General);
    // Live, the copy follows a change.
    setup.world.characters[key].command = CommandKind::Admiral;
    day(&mut setup, &missions);
    assert_eq!(command(&setup), CommandKind::Admiral);
    // Frozen, it keeps the word.
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.characters[key].command = CommandKind::None;
    day(&mut setup, &missions);
    assert_eq!(command(&setup), CommandKind::Admiral);
    // Seen again with none, the copy has none.
    let _watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    assert_eq!(command(&setup), CommandKind::None);
    // A traveller seen leaving takes its word with it, en route.
    setup.world.characters[key].command = CommandKind::Commander;
    day(&mut setup, &missions);
    setup.world.characters[key].current_system = None;
    setup.world.characters[key].command = CommandKind::Commander;
    missions.push_transit(crate::missions::MemberTransit {
        member: crate::missions::MissionMember::Character(key),
        mission_id: 0,
        to: coruscant,
        arrival: 40,
        abode: None,
    });
    day(&mut setup, &missions);
    assert_eq!(command(&setup), CommandKind::Commander);
}

#[test]
fn a_copy_left_in_no_place_drops_its_command_word() {
    use crate::character_command::CommandKind;
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let griff = DatId::new(0x3000_0002);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: griff,
        is_empire: true,
        current_system: Some(chandrila),
        command: CommandKind::Admiral,
        ..Default::default()
    });
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.characters[key].current_system = Some(coruscant);
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let views = &setup.world.object_views;
    assert_eq!(
        views.character(Faction::Alliance, griff),
        Some(&CharacterCopy::default())
    );
    assert_eq!(
        views.character_command(Faction::Alliance, griff),
        CommandKind::None
    );
}

#[test]
fn seeding_extras_copies_each_system_in_the_sides_fog() {
    let mut setup = setup();
    let mut fog_alliance = FogState::new(Faction::Alliance);
    fog_alliance.reveal(setup.chandrila);
    let fog_empire = FogState::new(Faction::Empire);
    let missions = crate::missions::MissionState::new();
    seed_extras_from_fog(
        &mut setup.world,
        &setup.movement,
        &missions,
        [&fog_alliance, &fog_empire],
    );
    assert!(!alliance_extras(&setup, setup.chandrila).unwrap().live);
    assert!(alliance_extras(&setup, setup.coruscant).is_none());
    assert_eq!(setup.world.object_views.empire_extras.len(), 2);
}

#[test]
fn a_fleet_in_hyperspace_is_not_in_its_systems_copy() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let moving = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    assert!(setup.movement.order(moving, chandrila, coruscant, 10));
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert!(extras.fleets.iter().all(|copy| copy.is_alliance));
}

#[test]
fn only_a_unit_seen_the_day_before_is_copied_leaving_and_only_for_an_unseen_place() {
    // port: a member's transit names no origin, so the side must have held
    // it in a live copy the day before; an abode or a seen destination
    // takes no traveller copy.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut missions = crate::missions::MissionState::new();
    let seen = setup
        .world
        .special_forces
        .insert(crate::world::SpecialForceUnit {
            class_dat_id: DatId::new(0x3c00_0007),
            is_alliance: false,
            skills: [0; 8],
            on_mission: false,
            on_hidden_mission: false,
        });
    setup.world.systems[chandrila].special_forces.push(seen);
    let unseen = setup
        .world
        .special_forces
        .insert(crate::world::SpecialForceUnit {
            class_dat_id: DatId::new(0x3c00_0006),
            is_alliance: false,
            skills: [0; 8],
            on_mission: false,
            on_hidden_mission: false,
        });
    let stranger = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0005),
        is_empire: true,
        ..Default::default()
    });
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.systems[chandrila].special_forces.clear();
    for member in [
        crate::missions::MissionMember::SpecialForce(seen),
        crate::missions::MissionMember::SpecialForce(unseen),
        crate::missions::MissionMember::Character(stranger),
    ] {
        missions.push_transit(crate::missions::MemberTransit {
            member,
            mission_id: 0,
            to: coruscant,
            arrival: 50,
            abode: None,
        });
    }
    day(&mut setup, &missions);
    assert_eq!(
        alliance_extras(&setup, coruscant).unwrap().travellers,
        [TravellerCopy::SpecialForce {
            class: DatId::new(0x3c00_0007),
            is_alliance: false,
            arrival: 50,
        }]
    );
    // To a seen destination: no copy (the live system shows it).
    let mut setup = self::setup();
    let chandrila = setup.chandrila;
    let vader = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0001),
        is_empire: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let mut missions = crate::missions::MissionState::new();
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.characters[vader].current_system = None;
    missions.push_transit(crate::missions::MemberTransit {
        member: crate::missions::MissionMember::Character(vader),
        mission_id: 0,
        to: chandrila,
        arrival: 50,
        abode: None,
    });
    day(&mut setup, &missions);
    assert!(alliance_extras(&setup, chandrila)
        .unwrap()
        .travellers
        .is_empty());
}

#[test]
fn a_bombardment_pushes_the_system_into_both_sides_copies() {
    // Event319_Fire (FUN_005650f0): Event319_Handle level 11 for sides 1
    // and 2 after a bombardment.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    crate::bombardment::apply(
        &mut setup.world,
        &crate::bombardment::BombardRequest {
            system: chandrila,
            side: Faction::Alliance,
            kind: 0,
            fleets: Vec::new(),
            alliance_hq: None,
        },
        &crate::bombardment::BombardmentOutcome::default(),
    );
    assert_eq!(
        setup.world.object_views.partial_pushes,
        [
            (Faction::Alliance, chandrila, PushLevel::Bombardment),
            (Faction::Empire, chandrila, PushLevel::Bombardment)
        ]
    );
}

#[test]
fn a_push_copies_the_systems_fleets_and_missions_frozen() {
    // Event319_Handle copies the system's children (fleets 0x08..0x0f).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, chandrila);
    day(&mut setup, &missions);
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert!(!extras.live);
    assert_eq!(extras.fleets.len(), 1);
    assert!(setup
        .world
        .object_views
        .empire_extras
        .values()
        .all(|value| value.live));
}

fn alliance_details(setup: &Setup, at: SystemKey) -> Option<SystemDetails> {
    let id = setup.world.systems[at].dat_id;
    setup
        .world
        .object_views
        .system_details(Faction::Alliance, id)
        .cloned()
}

#[test]
fn a_frozen_copy_keeps_a_fleet_as_seen_after_it_has_moved_and_died() {
    // FUN_004f9a60 froze the Alliance's copy; GameObj_SetReadyForDelete
    // (FUN_004f82d0 -> FUN_004f6c70) waits for the destroyed bit on every
    // copy, so the side keeps its copy until it sees the system again.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let class = setup
        .world
        .capital_ship_classes
        .insert(crate::world::CapitalShipClass {
            dat_id: DatId::new(0x1400_0003),
            hull: 50,
            ..Default::default()
        });
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            ..Default::default()
        });
    let vader = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0001),
        is_empire: true,
        ..Default::default()
    });
    let mut ship = crate::world::ShipInstance::new(class, 40, true);
    ship.name = Some("Victory Destroyer 1".into());
    let imperial = setup.world.insert_fleet(Fleet {
        location: chandrila,
        capital_ships: vec![ship],
        fighters: vec![crate::world::FighterEntry {
            class: tie,
            count: 3,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        }],
        characters: vec![vader],
        ..Default::default()
    });
    let regiment = setup.regiment;
    setup.world.systems[chandrila].ground_units.clear();
    setup.transport.push_cargo(imperial, regiment);
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let seen = alliance_details(&setup, chandrila).unwrap();
    let copy = seen
        .fleets
        .iter()
        .find(|fleet| !fleet.is_alliance)
        .unwrap()
        .clone();
    assert_eq!(copy.name, setup.world.fleet_name(imperial).unwrap());
    assert_eq!(
        copy.ships,
        [ShipCopy {
            class: DatId::new(0x1400_0003),
            name: Some("Victory Destroyer 1".into()),
            hull: 40,
        }]
    );
    assert_eq!(copy.fighters, [(DatId::new(0x1c00_0005), 3)]);
    assert_eq!(copy.troops, [ARMY]);
    assert_eq!(copy.characters, [DatId::new(0x3000_0001)]);
    // The watcher leaves; the fleet moves on, then dies.
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.fleets[imperial].location = coruscant;
    day(&mut setup, &missions);
    setup.world.fleets.remove(imperial);
    day(&mut setup, &missions);
    let frozen = alliance_details(&setup, chandrila).unwrap();
    assert_eq!(
        frozen
            .fleets
            .iter()
            .filter(|fleet| !fleet.is_alliance)
            .cloned()
            .collect::<Vec<_>>(),
        [copy]
    );
    // Seen again, the copy is rebuilt without it.
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    assert!(alliance_details(&setup, chandrila)
        .unwrap()
        .fleets
        .iter()
        .all(|fleet| fleet.is_alliance));
}

#[test]
fn a_characters_copy_keeps_its_ship_until_its_system_copy_goes_live_without_it() {
    // FUN_00465bb0 names the container of the side's copy of a character
    // (a ship or a system), else 0x1895 "Location Unknown". A0
    // 2026-11-14-stale-views second run: 1x-personnelfinder-empire-d85
    // (d57ed845) "Darth Vader - Imperial Star Destroyer 3"; d91 (1b8818d8)
    // "Darth Vader - Location Unknown".
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let class = setup
        .world
        .capital_ship_classes
        .insert(crate::world::CapitalShipClass {
            dat_id: DatId::new(0x1400_0001),
            name: "Imperial Star Destroyer".into(),
            ..Default::default()
        });
    let mut first = crate::world::ShipInstance::new(class, 40, true);
    first.id = 2;
    let mut ship = crate::world::ShipInstance::new(class, 40, true);
    ship.id = 3;
    ship.name = Some("Imperial Star Destroyer 3".into());
    let imperial = setup.world.insert_fleet(Fleet {
        location: chandrila,
        capital_ships: vec![first, ship],
        ..Default::default()
    });
    let vader_id = DatId::new(0x3000_0001);
    let vader = setup.world.characters.insert(crate::world::Character {
        dat_id: vader_id,
        is_empire: true,
        current_fleet: Some(imperial),
        ship: Some(3),
        ..Default::default()
    });
    setup.world.fleets[imperial].characters.push(vader);
    let piett_id = DatId::new(0x3000_0002);
    setup.world.characters.insert(crate::world::Character {
        dat_id: piett_id,
        is_empire: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    // The Alliance's own character there takes no copy.
    let mon_id = DatId::new(0x3000_0003);
    setup.world.characters.insert(crate::world::Character {
        dat_id: mon_id,
        is_alliance: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let chandrila_id = setup.world.systems[chandrila].dat_id;
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let copy = |setup: &Setup, id| {
        setup
            .world
            .object_views
            .character(Faction::Alliance, id)
            .cloned()
    };
    let aboard = CharacterCopy {
        system: Some(chandrila_id),
        ship: Some("Imperial Star Destroyer 3".into()),
    };
    assert_eq!(copy(&setup, vader_id), Some(aboard.clone()));
    assert_eq!(
        copy(&setup, piett_id),
        Some(CharacterCopy {
            system: Some(chandrila_id),
            ship: None,
        })
    );
    assert_eq!(copy(&setup, mon_id), None);
    // A character landing on a live system with its fleets unchanged is
    // copied the same day.
    let needa_id = DatId::new(0x3000_0004);
    setup.world.characters.insert(crate::world::Character {
        dat_id: needa_id,
        is_empire: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    day(&mut setup, &missions);
    assert_eq!(
        copy(&setup, needa_id).and_then(|copy| copy.system),
        Some(chandrila_id)
    );
    // The Empire holds Chandrila, so it copies the Alliance's character.
    assert_eq!(
        setup.world.object_views.character(Faction::Empire, mon_id),
        Some(&CharacterCopy {
            system: Some(chandrila_id),
            ship: None,
        })
    );
    // The watcher leaves; the fleet moves on out of sight: the copy stays.
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.fleets[imperial].location = coruscant;
    day(&mut setup, &missions);
    assert_eq!(copy(&setup, vader_id), Some(aboard));
    // Seen again without the fleet: the copy is in no place.
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    assert_eq!(copy(&setup, vader_id), Some(CharacterCopy::default()));
    assert!(copy(&setup, piett_id).unwrap().system.is_some());
    // An unseated character aboard names its fleet; seen at Coruscant now.
    setup.world.fleets[watcher].location = coruscant;
    setup.world.characters[vader].ship = None;
    day(&mut setup, &missions);
    assert_eq!(
        copy(&setup, vader_id),
        Some(CharacterCopy {
            system: Some(setup.world.systems[coruscant].dat_id),
            ship: setup.world.fleet_name(imperial).map(str::to_owned),
        })
    );
}

#[test]
fn seeding_character_copies_takes_the_characters_the_system_and_fleet_copies_hold() {
    // The v120 migration: an older copy kept no seat, so a character aboard
    // is named by its copied fleet.
    let mut world = GameWorld::default();
    let empire = ControlKind::Controlled(Faction::Empire);
    let yaga = system(&mut world, 1, "Yaga Minor", empire);
    let id = world.systems[yaga].dat_id;
    let mut view = SystemView::of(&world, &world.systems[yaga], false);
    view.characters = vec![DatId::new(0x3000_0002)];
    world.object_views.alliance_systems.insert(id, view);
    let fleet = |is_alliance: bool, name: &str, character: u32| FleetDetail {
        serial: 1,
        name: name.into(),
        is_alliance,
        ships: vec![],
        fighters: vec![],
        troops: vec![],
        characters: vec![DatId::new(character)],
    };
    world.object_views.alliance_details.insert(
        id,
        SystemDetails {
            fleets: vec![
                fleet(false, "Fleet 2", 0x3000_0001),
                fleet(true, "Fleet 3", 0x3000_0003),
            ],
            ..Default::default()
        },
    );
    seed_characters_from_copies(&mut world);
    let views = &world.object_views;
    assert_eq!(
        views.character(Faction::Alliance, DatId::new(0x3000_0001)),
        Some(&CharacterCopy {
            system: Some(id),
            ship: Some("Fleet 2".into()),
        })
    );
    assert_eq!(
        views.character(Faction::Alliance, DatId::new(0x3000_0002)),
        Some(&CharacterCopy {
            system: Some(id),
            ship: None,
        })
    );
    assert_eq!(
        views.character(Faction::Alliance, DatId::new(0x3000_0003)),
        None
    );
    assert!(views.empire_characters.is_empty());
}

#[test]
fn a_seen_systems_missions_are_copied_with_their_members() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut missions = crate::missions::MissionState::new();
    let agent = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0009),
        is_empire: true,
        ..Default::default()
    });
    let decoy = setup
        .world
        .special_forces
        .insert(crate::world::SpecialForceUnit {
            class_dat_id: DatId::new(0x3c00_0006),
            is_alliance: false,
            skills: [0; 8],
            on_mission: true,
            on_hidden_mission: false,
        });
    missions.dispatch(crate::missions::MissionRequest {
        kind: crate::missions::MissionKind::Sabotage,
        faction: crate::missions::MissionFaction::Empire,
        team: vec![crate::missions::MissionMember::Character(agent)],
        decoys: vec![crate::missions::MissionMember::SpecialForce(decoy)],
        target_system: chandrila,
        target_character: None,
        target_object: None,
        tick: 0,
    });
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let details = alliance_details(&setup, chandrila).unwrap();
    let [mission] = &details.missions[..] else {
        panic!("{details:?}");
    };
    assert_eq!(mission.side, 2);
    assert_eq!(mission.kind, crate::missions::MissionKind::Sabotage);
    assert_eq!(
        mission.team,
        [MemberCopy::Character(DatId::new(0x3000_0009))]
    );
    assert_eq!(
        mission.decoys,
        [MemberCopy::SpecialForce(DatId::new(0x3c00_0006))]
    );
}

#[test]
fn seeding_details_copies_each_system_in_the_sides_fog() {
    let mut setup = setup();
    let mut fog_alliance = FogState::new(Faction::Alliance);
    fog_alliance.reveal(setup.chandrila);
    let fog_empire = FogState::new(Faction::Empire);
    let missions = crate::missions::MissionState::new();
    // An Imperial character on Chandrila, which the Alliance's fog shows
    // but it does not see.
    let piett = DatId::new(0x3000_0002);
    let chandrila = setup.chandrila;
    setup.world.characters.insert(crate::world::Character {
        dat_id: piett,
        is_empire: true,
        current_system: Some(chandrila),
        ..Default::default()
    });
    seed_details_from_fog(
        &mut setup.world,
        &setup.movement,
        &missions,
        &setup.transport,
        [&fog_alliance, &fog_empire],
    );
    assert_eq!(
        setup
            .world
            .object_views
            .character(Faction::Alliance, piett)
            .and_then(|copy| copy.system),
        Some(setup.world.systems[chandrila].dat_id)
    );
    assert!(alliance_details(&setup, setup.chandrila).is_some());
    assert!(alliance_details(&setup, setup.coruscant).is_none());
    assert_eq!(setup.world.object_views.empire_details.len(), 2);
}

#[test]
fn a_fleet_made_in_a_frozen_system_shows_there_with_nothing_in_it() {
    // A0 2026-11-14-stale-views/04-kothlis-battle-alert-d371 (no Imperial
    // fleet at Kothlis while the Alliance saw it), 05-sector-after-d374
    // and 06-kothlis-fleet16-d374-montage (Imperial Fleet 16 there after,
    // all four tabs empty), 08-fleetfinder-empire-d375 (listed): a new
    // object takes frozen side copies at once (FUN_0053f760); its ships,
    // unfinished then, never sync (FUN_005404d0).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    // One that predates the copy, elsewhere, stays out of it.
    setup.world.insert_fleet(Fleet {
        location: coruscant,
        ..Default::default()
    });
    let class = setup
        .world
        .capital_ship_classes
        .insert(crate::world::CapitalShipClass {
            dat_id: DatId::new(0x1400_0003),
            ..Default::default()
        });
    let made = setup.world.insert_fleet(Fleet {
        location: chandrila,
        capital_ships: vec![crate::world::ShipInstance::new(class, 10, true)],
        ..Default::default()
    });
    // A new one that has already left is in hyperspace: not copied.
    let gone = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    assert!(setup.movement.order(gone, chandrila, coruscant, 10));
    day(&mut setup, &missions);
    let copy = alliance_details(&setup, chandrila).unwrap();
    let imperial: Vec<&FleetDetail> = copy
        .fleets
        .iter()
        .filter(|fleet| !fleet.is_alliance)
        .collect();
    assert_eq!(imperial.len(), 1);
    assert_eq!(imperial[0].serial, setup.world.fleet_serial(made));
    assert_eq!(imperial[0].name, setup.world.fleet_name(made).unwrap());
    assert!(imperial[0].ships.is_empty());
    // Once only.
    day(&mut setup, &missions);
    assert_eq!(
        alliance_details(&setup, chandrila)
            .unwrap()
            .fleets
            .iter()
            .filter(|fleet| !fleet.is_alliance)
            .count(),
        1
    );
}

#[test]
fn a_fleet_in_hyperspace_is_not_in_its_systems_full_copy() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let moving = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    assert!(setup.movement.order(moving, chandrila, coruscant, 10));
    let missions = crate::missions::MissionState::new();
    let details = SystemDetails::of(
        &setup.world,
        &setup.movement,
        &missions,
        &setup.transport,
        chandrila,
    );
    assert!(details.fleets.is_empty());
    assert_eq!(details.last_serial, setup.world.fleet_serial(moving));
}

/// Jabba's Palace (family 0x98) with Luke held in it. port: test data.
fn palace_with_captive(setup: &mut Setup) -> (crate::ids::AbodeKey, crate::ids::CharacterKey) {
    let palace = setup.world.abodes.insert(crate::world::Abode {
        dat_id: DatId::new(0x9800_0003),
        name: "Jabba's Palace".into(),
        side: Faction::Empire,
        special_forces: Vec::new(),
    });
    let luke = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0010),
        name: "Luke Skywalker".into(),
        is_alliance: true,
        is_captive: true,
        current_abode: Some(palace),
        ..Default::default()
    });
    (palace, luke)
}

#[test]
fn an_own_captive_keeps_the_copy_it_froze_with_in_the_palace_until_the_side_sees_it() {
    // A0 2026-11-18-edited-saves-7 b-19 (e4f53d49b065): on day 31 the
    // Alliance's Finder reads "Luke Skywalker - Jabba's Palace" though
    // Jabba delivered him to Vader on day 22; the day-34 save holds the
    // Alliance's copy of Luke among its copy of the palace's children.
    // Character_SetCaptured (FUN_004ee800) syncs the copies, then
    // FUN_004eec60 gives the captive its captor's side, so the Alliance's
    // copy is live only where the Alliance sees him (FUN_004f9a60).
    let mut setup = setup();
    let coruscant = setup.coruscant;
    let (_, luke) = palace_with_captive(&mut setup);
    let id = setup.world.characters[luke].dat_id;
    let in_palace = CharacterCopy {
        system: None,
        ship: Some("Jabba's Palace".into()),
    };
    let copy = |setup: &Setup| {
        setup
            .world
            .object_views
            .character(Faction::Alliance, id)
            .cloned()
    };
    let mut missions = crate::missions::MissionState::new();
    day(&mut setup, &missions);
    assert_eq!(copy(&setup), Some(in_palace.clone()));
    // The Pickup takes him to Coruscant, which the Alliance does not see.
    setup.world.characters[luke].current_abode = None;
    missions.push_escapee(crate::missions::EscapeeTransit {
        character: luke,
        to: coruscant,
        arrival: 2,
        abode: None,
        ship: None,
    });
    day(&mut setup, &missions);
    assert_eq!(copy(&setup), Some(in_palace.clone()));
    let missions = crate::missions::MissionState::new();
    setup.world.characters[luke].current_system = Some(coruscant);
    day(&mut setup, &missions);
    assert_eq!(copy(&setup), Some(in_palace));
    // An Alliance fleet at Coruscant sees him there.
    let watcher = fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    let at_coruscant = CharacterCopy {
        system: Some(setup.world.systems[coruscant].dat_id),
        ship: None,
    };
    assert_eq!(copy(&setup), Some(at_coruscant.clone()));
    // The fleet leaves and he is moved on: the copy stays at Coruscant.
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    setup.world.characters[luke].current_system = Some(setup.chandrila);
    day(&mut setup, &missions);
    assert_eq!(copy(&setup), Some(at_coruscant));
    // Freed, he is the Alliance's own again and read live: no copy.
    setup.world.characters[luke].is_captive = false;
    day(&mut setup, &missions);
    assert_eq!(copy(&setup), None);
}

#[test]
fn an_own_captive_taken_out_of_sight_is_copied_where_it_stands_with_no_state() {
    // The copy is live up to the capture (the side owns the character), so
    // it holds the captive where it was taken (A0 personnel-captured/
    // finder-day628: "Jan Dodonna - Punisher ( Captured )"). A trip's
    // destination is its container from the start (FUN_00556390).
    use crate::character_command::CommandKind;
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let dodonna = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0011),
        is_alliance: true,
        is_captive: true,
        current_system: Some(chandrila),
        command: CommandKind::General,
        ..Default::default()
    });
    let id = setup.world.characters[dodonna].dat_id;
    setup
        .world
        .object_views
        .alliance_character_commands
        .insert(id, CommandKind::General);
    day(&mut setup, &missions);
    let copy = |setup: &Setup| {
        setup
            .world
            .object_views
            .character(Faction::Alliance, id)
            .cloned()
    };
    assert_eq!(
        copy(&setup),
        Some(CharacterCopy {
            system: Some(setup.world.systems[chandrila].dat_id),
            ship: None,
        })
    );
    assert_eq!(
        setup
            .world
            .object_views
            .character_command(Faction::Alliance, id),
        CommandKind::None
    );
    // Seen while he travels on: his copy stays where it froze.
    let mut missions = crate::missions::MissionState::new();
    setup.world.characters[dodonna].current_system = None;
    missions.push_transit(crate::missions::MemberTransit {
        member: crate::missions::MissionMember::Character(dodonna),
        mission_id: 0,
        to: coruscant,
        arrival: 9,
        abode: None,
    });
    day(&mut setup, &missions);
    assert_eq!(
        copy(&setup).unwrap().system,
        Some(setup.world.systems[chandrila].dat_id)
    );
    // One the side sees leave takes its destination.
    let watcher = fleet(&mut setup.world, chandrila, true);
    setup.world.characters[dodonna].current_system = Some(chandrila);
    let none = crate::missions::MissionState::new();
    day(&mut setup, &none);
    setup.world.characters[dodonna].current_system = None;
    day(&mut setup, &missions);
    assert_eq!(
        copy(&setup).unwrap().system,
        Some(setup.world.systems[coruscant].dat_id)
    );
    // Seen again where he stands, the copy follows him there.
    setup.world.characters[dodonna].current_system = Some(chandrila);
    day(&mut setup, &none);
    assert_eq!(
        copy(&setup).unwrap().system,
        Some(setup.world.systems[chandrila].dat_id)
    );
    setup.world.fleets.remove(watcher);
}

#[test]
fn an_own_captive_in_hyperspace_or_on_a_trip_is_copied_only_by_its_own_trip() {
    // FUN_00556390 makes a trip's destination the traveller's container;
    // a fleet in hyperspace gives its passengers no place the port copies.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let (_, luke) = palace_with_captive(&mut setup);
    let id = setup.world.characters[luke].dat_id;
    setup.world.characters[luke].current_abode = None;
    let moving = fleet(&mut setup.world, chandrila, false);
    setup.world.fleets[moving].characters.push(luke);
    setup.world.characters[luke].current_fleet = Some(moving);
    assert!(setup.movement.order(moving, chandrila, coruscant, 10));
    let mut missions = crate::missions::MissionState::new();
    day(&mut setup, &missions);
    assert_eq!(
        setup.world.object_views.character(Faction::Alliance, id),
        None
    );
    // On foot: another escapee's trip is not his.
    setup.world.characters[luke].current_fleet = None;
    let other = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0012),
        is_alliance: true,
        ..Default::default()
    });
    for (character, to) in [(other, chandrila), (luke, coruscant)] {
        missions.push_escapee(crate::missions::EscapeeTransit {
            character,
            to,
            arrival: 9,
            abode: None,
            ship: None,
        });
    }
    day(&mut setup, &missions);
    assert_eq!(
        setup.world.object_views.character(Faction::Alliance, id),
        Some(&CharacterCopy {
            system: Some(setup.world.systems[coruscant].dat_id),
            ship: None,
        })
    );
}

/// A Rim system (SYSTEMSD family 0x92) held by `control`. port: test data.
/// port: a test system with SYSTEMSD's family 0x92 id, in a Rim sector.
fn rim_system(world: &mut GameWorld, id: u32, name: &str, control: ControlKind) -> SystemKey {
    let key = system(world, id, name, control);
    let sector = world.sectors.insert(Sector {
        dat_id: DatId::new(0x9200_0000 | id),
        name: "Rim".into(),
        group: SectorGroup::RimOuter,
        x: 0,
        y: 0,
        systems: vec![key],
    });
    world.systems[key].dat_id = DatId::new(0x9200_0000 | id);
    world.systems[key].sector = sector;
    key
}

#[test]
fn a_new_game_gives_each_side_a_full_copy_of_every_core_system_and_a_bare_one_of_each_rim_system() {
    // FUN_0051b990 (ghidra/notes/fog-of-war.md): core systems (0x90..0x91)
    // take mode 1 with their facilities (0x20..0x2f, FUN_00539ac0), Rim
    // systems mode 2 only (FUN_0050c8a0); no setup range holds squadrons.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            ..Default::default()
        });
    setup.world.systems[chandrila]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 3,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    let yard =
        setup
            .world
            .manufacturing_facilities
            .insert(crate::world::ManufacturingFacilityInstance {
                class_dat_id: DatId::new(0x2800_0001),
                side: Faction::Empire,
                is_shipyard: true,
            });
    setup.world.systems[chandrila]
        .manufacturing_facilities
        .push(yard);
    let empire = ControlKind::Controlled(Faction::Empire);
    let rim = rim_system(&mut setup.world, 3, "Kessel", empire);

    super::setup(&mut setup.world);

    let views = &setup.world.object_views;
    let core = views
        .system(Faction::Alliance, setup.world.systems[chandrila].dat_id)
        .unwrap();
    assert!(!core.live);
    assert_eq!(core.control, empire);
    assert_eq!(core.manufacturing_facilities.len(), 1);
    assert!(core.fighters.is_empty());
    assert!(side_explored(&setup.world, Faction::Alliance, chandrila));
    let bare = views
        .system(Faction::Alliance, setup.world.systems[rim].dat_id)
        .unwrap();
    assert_eq!(bare, &SystemView::bare());
    assert!(!side_explored(&setup.world, Faction::Alliance, rim));
    // The Empire holds Kessel: its own system is explored to it.
    assert!(side_explored(&setup.world, Faction::Empire, rim));
}

#[test]
fn the_empire_starts_with_a_push_of_yavin() {
    // FUN_0051b990 at 0x51bba6: Event319_Handle(10, 2) on 0x92000121.
    let mut setup = setup();
    let alliance = ControlKind::Controlled(Faction::Alliance);
    let yavin = rim_system(&mut setup.world, 0x121, "Yavin", alliance);
    super::setup(&mut setup.world);
    assert_eq!(setup.world.object_views.pushes, [(Faction::Empire, yavin)]);
    step(&mut setup);
    let id = setup.world.systems[yavin].dat_id;
    let copy = setup
        .world
        .object_views
        .system(Faction::Empire, id)
        .unwrap();
    assert_eq!(copy.control, alliance);
    assert!(side_explored(&setup.world, Faction::Empire, yavin));
}

#[test]
fn a_rim_system_stays_explored_with_its_last_seen_side_after_the_fleet_leaves() {
    // FUN_0050ac80 makes the copy live while the fleet stands there
    // (FUN_004f9a60 rebuilds it, explored included); it freezes with the
    // values it had when the fleet left (ghidra/notes/fog-of-war.md).
    let mut setup = setup();
    let rim = rim_system(&mut setup.world, 3, "Kessel", ControlKind::Uncontrolled);
    super::setup(&mut setup.world);
    assert!(!side_explored(&setup.world, Faction::Alliance, rim));
    let scout = fleet(&mut setup.world, rim, true);
    step(&mut setup);
    assert!(side_explored(&setup.world, Faction::Alliance, rim));
    setup.world.fleets.remove(scout);
    setup.world.systems[rim].fleets.clear();
    step(&mut setup);
    setup.world.systems[rim].control = ControlKind::Controlled(Faction::Empire);
    step(&mut setup);
    let id = setup.world.systems[rim].dat_id;
    let copy = setup
        .world
        .object_views
        .system(Faction::Alliance, id)
        .unwrap();
    assert!(!copy.live);
    assert_eq!(copy.control, ControlKind::Uncontrolled);
    assert!(side_explored(&setup.world, Faction::Alliance, rim));
}

#[test]
fn a_push_explores_the_system_for_its_side_only() {
    // Event319_Handle syncs explored into the pushed side's copy
    // (System_SyncExplored FUN_0050fc80); the other side's copy is
    // untouched (ghidra/notes/fog-of-war.md).
    let mut setup = setup();
    let rim = rim_system(&mut setup.world, 3, "Kessel", ControlKind::Uncontrolled);
    super::setup(&mut setup.world);
    setup.world.object_views.queue_push(Faction::Alliance, rim);
    step(&mut setup);
    assert!(side_explored(&setup.world, Faction::Alliance, rim));
    assert!(!side_explored(&setup.world, Faction::Empire, rim));
}

#[test]
fn a_copy_taken_of_a_destroyed_system_holds_its_destroyed_bit() {
    // FUN_0045bbb0 reads +0x50 bit 3 of the viewer's copy: the side that
    // sees the system destroyed holds the bit; the other keeps its setup
    // copy (ghidra/notes/fog-of-war.md).
    let mut setup = setup();
    let rim = rim_system(&mut setup.world, 3, "Alderaan", ControlKind::Uncontrolled);
    super::setup(&mut setup.world);
    fleet(&mut setup.world, rim, true);
    setup.world.systems[rim].is_destroyed = true;
    step(&mut setup);
    assert!(side_destroyed(&setup.world, Faction::Alliance, rim));
    assert!(!side_destroyed(&setup.world, Faction::Empire, rim));
    // A side's own system shows itself, whatever its old copy held.
    setup.world.systems[rim].control = ControlKind::Controlled(Faction::Empire);
    assert!(side_destroyed(&setup.world, Faction::Empire, rim));
    // With no bits, a system shows its own.
    let mut bare = self::setup();
    bare.world.systems[bare.chandrila].is_destroyed = true;
    assert!(side_destroyed(
        &bare.world,
        Faction::Alliance,
        bare.chandrila
    ));
    assert!(!side_destroyed(
        &bare.world,
        Faction::Alliance,
        bare.coruscant
    ));
}

#[test]
fn explored_without_bits_follows_the_system() {
    // port: a world with no setup copies (a test, a fixture) and a v126
    // save's copies, which carry no bits, read the system's own
    // exploration, as the port showed it before the copies held the bit
    // (ghidra/notes/fog-of-war.md).
    let mut setup = setup();
    let rim = rim_system(&mut setup.world, 3, "Kessel", ControlKind::Uncontrolled);
    setup.world.systems[rim].exploration_status = ExplorationStatus::Unexplored;
    assert!(!side_explored(&setup.world, Faction::Alliance, rim));
    assert!(side_explored(
        &setup.world,
        Faction::Alliance,
        setup.chandrila
    ));
    let id = setup.world.systems[rim].dat_id;
    setup
        .world
        .object_views
        .alliance_systems
        .insert(id, SystemView::bare());
    assert!(!side_explored(&setup.world, Faction::Alliance, rim));
    setup.world.systems[rim].exploration_status = ExplorationStatus::Explored;
    assert!(side_explored(&setup.world, Faction::Alliance, rim));
    setup.world.systems[rim].exploration_status = ExplorationStatus::Unexplored;
    // The debug mode shows the system's own bit; a side's own system is
    // explored to it.
    setup.world.object_views.see_everything = true;
    assert!(!shown_explored(&setup.world, Faction::Alliance, rim));
    setup.world.object_views.see_everything = false;
    setup.world.systems[rim].control = ControlKind::Controlled(Faction::Empire);
    assert!(side_explored(&setup.world, Faction::Empire, rim));
}

#[test]
fn a_seeded_copy_is_explored_as_the_system_is_unless_the_side_stands_there() {
    // port: a copy seeded from the fog (an older save, a fixture) takes the
    // system's own explored bit, or the explored bit a live copy takes when
    // the side's fleet stands there (FUN_004f9a60, FUN_0050fc80;
    // ghidra/notes/fog-of-war.md).
    let mut setup = setup();
    let far = rim_system(&mut setup.world, 3, "Ithor", ControlKind::Uncontrolled);
    let held = rim_system(&mut setup.world, 4, "Kessel", ControlKind::Uncontrolled);
    for key in [far, held] {
        setup.world.systems[key].exploration_status = ExplorationStatus::Unexplored;
    }
    fleet(&mut setup.world, held, true);
    let mut fog = FogState::new(Faction::Alliance);
    fog.reveal(far);
    fog.reveal(held);
    seed_systems_from_fog(
        &mut setup.world,
        &setup.movement,
        [&fog, &FogState::new(Faction::Empire)],
    );
    assert!(!side_explored(&setup.world, Faction::Alliance, far));
    assert!(side_explored(&setup.world, Faction::Alliance, held));
    // A copy that freezes keeps its bit; a day's step does not explore it.
    step(&mut setup);
    assert!(!side_explored(&setup.world, Faction::Alliance, far));
    assert!(side_explored(&setup.world, Faction::Alliance, held));
}

#[test]
fn a_new_game_finds_a_loaded_galaxys_core_systems_and_yavin() {
    // The loader keeps SYSTEMSD's sequence id alone (Yavin 0x121) and its
    // family only as the explored bit; every family-0x90 record lies in a
    // Core sector (SECTORSD group 1). FUN_0051b990 copies the core systems
    // in full (FUN_00566c00) and pushes Yavin (0x92000121) to the Empire.
    let mut world = GameWorld::default();
    let place = |world: &mut GameWorld, id: u32, name: &str, group, control| {
        let sector = world.sectors.insert(Sector {
            dat_id: DatId::new(id),
            name: name.into(),
            group,
            x: 0,
            y: 0,
            systems: vec![],
        });
        let key = system(world, id, name, control);
        let value = &mut world.systems[key];
        value.dat_id = DatId::new(id);
        value.sector = sector;
        value.exploration_status = if group == SectorGroup::Core {
            ExplorationStatus::Explored
        } else {
            ExplorationStatus::Unexplored
        };
        world.sectors[sector].systems.push(key);
        key
    };
    let alliance = ControlKind::Controlled(Faction::Alliance);
    let corfai = place(&mut world, 0x0f, "Corfai", SectorGroup::Core, alliance);
    let yavin = place(&mut world, 0x121, "Yavin", SectorGroup::RimOuter, alliance);
    let kabal = place(
        &mut world,
        0x40,
        "Kabal",
        SectorGroup::RimInner,
        ControlKind::Uncontrolled,
    );
    super::setup(&mut world);
    assert_eq!(world.object_views.pushes, [(Faction::Empire, yavin)]);
    advance(
        &mut world,
        &TroopTransportState::new(),
        &MovementState::new(),
    );
    let copy = |key: SystemKey| {
        world
            .object_views
            .system(Faction::Empire, world.systems[key].dat_id)
            .unwrap()
            .clone()
    };
    assert_eq!(copy(corfai).control, alliance);
    assert!(side_explored(&world, Faction::Empire, corfai));
    assert_eq!(copy(yavin).control, alliance);
    assert!(side_explored(&world, Faction::Empire, yavin));
    assert_eq!(copy(kabal), SystemView::bare());
    assert!(!side_explored(&world, Faction::Empire, kabal));
}

fn revolt(uprisings: &mut crate::uprising::UprisingState, at: SystemKey) {
    uprisings.active_uprisings.insert(
        at,
        crate::uprising::ActiveUprising {
            started_tick: 1,
            next_incident_tick: None,
            next_support_tick: None,
            side: None,
        },
    );
}

// The mode-1 sync (FUN_0050e5b0 through CoreSystem_vt24 FUN_00566d00 ->
// FUN_00566f80) copies the uprising bit (+0x88 bit 2) with the other fields;
// a frozen copy (FUN_005404d0) keeps it, and the sector window's planet
// (FUN_0045bbb0, marks 905/906) reads the viewer's copy
// (ghidra/notes/fog-of-war.md).
#[test]
fn a_frozen_copy_keeps_the_uprising_it_was_last_synced_with() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut uprisings = crate::uprising::UprisingState::default();
    revolt(&mut uprisings, chandrila);
    let watcher = fleet(&mut setup.world, chandrila, true);
    let day = |setup: &mut Setup, uprisings: &crate::uprising::UprisingState| {
        advance_with_uprisings(
            &mut setup.world,
            &setup.transport,
            &setup.movement,
            uprisings,
        );
    };
    day(&mut setup, &uprisings);
    // Live: the system's own bit.
    assert!(side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    setup.world.fleets.remove(watcher);
    day(&mut setup, &uprisings);
    // The revolt ends out of sight: the frozen copy still shows it.
    uprisings.active_uprisings.clear();
    day(&mut setup, &uprisings);
    assert!(side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    // The holder sees its own system calm.
    assert!(!side_uprising(
        &setup.world,
        Faction::Empire,
        chandrila,
        &uprisings
    ));
    // A push syncs the copy again.
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, chandrila);
    day(&mut setup, &uprisings);
    assert!(!side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    // A revolt that starts out of sight stays unseen.
    revolt(&mut uprisings, chandrila);
    day(&mut setup, &uprisings);
    assert!(!side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
}

#[test]
fn seeding_uprisings_gives_each_copy_its_systems_bit() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut uprisings = crate::uprising::UprisingState::default();
    revolt(&mut uprisings, chandrila);
    super::setup(&mut setup.world);
    seed_uprisings(&mut setup.world, &uprisings);
    assert!(side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    assert!(!side_uprising(
        &setup.world,
        Faction::Alliance,
        coruscant,
        &uprisings
    ));
}

// A live copy (FUN_004f9a60) shows the system as it is: a revolt that
// starts in sight shows at once, even before the copy's next sync.
#[test]
fn a_live_copy_shows_a_revolt_that_starts_in_sight() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut uprisings = crate::uprising::UprisingState::default();
    fleet(&mut setup.world, chandrila, true);
    advance_with_uprisings(
        &mut setup.world,
        &setup.transport,
        &setup.movement,
        &uprisings,
    );
    advance_with_uprisings(
        &mut setup.world,
        &setup.transport,
        &setup.movement,
        &uprisings,
    );
    revolt(&mut uprisings, chandrila);
    assert!(side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
}

// port: the debug "see everything" mode shows each system's own bit in
// the windows only.
#[test]
fn seeing_everything_shows_the_systems_own_uprising() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut uprisings = crate::uprising::UprisingState::default();
    super::setup(&mut setup.world);
    revolt(&mut uprisings, chandrila);
    assert!(!shown_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    setup.world.object_views.see_everything = true;
    assert!(shown_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
}

// port: the debug mode is the windows' only (owner 2026-11-29): what the
// AI and the orders read of a side's copy stays the copy's, so a session
// replay, which never has the mode, repeats the game.
#[test]
fn seeing_everything_leaves_the_sides_copies_as_the_ai_reads_them() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut uprisings = crate::uprising::UprisingState::default();
    super::setup(&mut setup.world);
    revolt(&mut uprisings, chandrila);
    let rim = rim_system(&mut setup.world, 3, "Kessel", ControlKind::Uncontrolled);
    let id = setup.world.systems[rim].dat_id;
    setup
        .world
        .object_views
        .alliance_systems
        .insert(id, SystemView::bare());
    setup
        .world
        .object_views
        .system_bits
        .alliance
        .insert(id, SystemCopyBits::default());
    setup.world.systems[rim].exploration_status = ExplorationStatus::Explored;
    setup.world.systems[rim].is_destroyed = true;
    // Without the mode the windows show the copy, as the AI reads it.
    assert!(!shown_explored(&setup.world, Faction::Alliance, rim));
    assert!(!shown_destroyed(&setup.world, Faction::Alliance, rim));
    setup.world.object_views.see_everything = true;

    assert!(shown_explored(&setup.world, Faction::Alliance, rim));
    assert!(!side_explored(&setup.world, Faction::Alliance, rim));
    assert!(shown_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    assert!(!side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    assert!(shown_destroyed(&setup.world, Faction::Alliance, rim));
    assert!(!side_destroyed(&setup.world, Faction::Alliance, rim));
}

// FUN_0051b990: a new campaign's start gives each side its setup copies.
#[test]
fn a_campaign_start_gives_each_side_a_copy_of_the_other_sides_core_systems() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let id = setup.world.systems[chandrila].dat_id;
    start(
        &mut setup.world,
        &setup.movement,
        &crate::missions::MissionState::new(),
        &setup.transport,
        &crate::uprising::UprisingState::default(),
    );
    let copy = setup
        .world
        .object_views
        .system(Faction::Alliance, id)
        .unwrap();
    assert!(!copy.live);
}

/// An Imperial special force of `class`. port: test data.
fn imperial_force(world: &mut GameWorld, class: u32) -> crate::ids::SpecialForceKey {
    world.special_forces.insert(crate::world::SpecialForceUnit {
        class_dat_id: DatId::new(class),
        is_alliance: false,
        skills: [0; 8],
        on_mission: false,
        on_hidden_mission: false,
    })
}

fn alliance_copy_of(setup: &Setup, at: SystemKey) -> SystemView {
    let id = setup.world.systems[at].dat_id;
    setup
        .world
        .object_views
        .system(Faction::Alliance, id)
        .cloned()
        .unwrap()
}

#[test]
fn a_special_force_seen_on_another_planet_leaves_the_frozen_copy_that_held_it() {
    // A side keeps one copy of an object, in one container (FUN_005844e0);
    // once the unit is seen elsewhere its copy is there, not also in the
    // frozen system copy that held it (user saves 2026-12-11, the same for
    // a character).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let spy = imperial_force(&mut setup.world, 0x3c00_0007);
    setup.world.systems[chandrila].special_forces.push(spy);
    let watcher = fleet(&mut setup.world, chandrila, true);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).special_forces,
        [(DatId::new(0x3c00_0007), false)]
    );
    // The watcher leaves: Chandrila's copy freezes holding the unit.
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    assert!(!alliance_copy_of(&setup, chandrila).live);
    assert_eq!(alliance_copy_of(&setup, chandrila).special_forces.len(), 1);
    // Unseen, it goes to Coruscant, where the Alliance sees it.
    setup.world.systems[chandrila].special_forces.clear();
    setup.world.systems[coruscant].special_forces.push(spy);
    day(&mut setup, &missions);
    assert_eq!(alliance_copy_of(&setup, coruscant).special_forces.len(), 1);
    assert!(alliance_copy_of(&setup, chandrila)
        .special_forces
        .is_empty());
}

#[test]
fn a_special_force_seen_leaving_twice_for_one_system_is_one_trip_there() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let kuat = system(
        &mut setup.world,
        3,
        "Kuat",
        ControlKind::Controlled(Faction::Empire),
    );
    let mut missions = crate::missions::MissionState::new();
    let spy = imperial_force(&mut setup.world, 0x3c00_0007);
    setup.world.systems[chandrila].special_forces.push(spy);
    fleet(&mut setup.world, chandrila, true);
    fleet(&mut setup.world, kuat, true);
    day(&mut setup, &missions);
    let trip = |arrival| crate::missions::MemberTransit {
        member: crate::missions::MissionMember::SpecialForce(spy),
        mission_id: 0,
        to: coruscant,
        arrival,
        abode: None,
    };
    // Seen leaving Chandrila for unseen Coruscant.
    setup.world.systems[chandrila].special_forces.clear();
    missions.push_transit(trip(50));
    day(&mut setup, &missions);
    // It comes back to Kuat, which the Alliance sees, then leaves again.
    missions = crate::missions::MissionState::new();
    setup.world.systems[kuat].special_forces.push(spy);
    day(&mut setup, &missions);
    setup.world.systems[kuat].special_forces.clear();
    missions.push_transit(trip(90));
    day(&mut setup, &missions);
    assert_eq!(
        alliance_extras(&setup, coruscant).unwrap().travellers,
        [TravellerCopy::SpecialForce {
            class: DatId::new(0x3c00_0007),
            is_alliance: false,
            arrival: 90,
        }]
    );
}

#[test]
fn two_special_forces_of_one_class_seen_leaving_together_are_two_trips() {
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut missions = crate::missions::MissionState::new();
    let units = [
        imperial_force(&mut setup.world, 0x3c00_0007),
        imperial_force(&mut setup.world, 0x3c00_0007),
    ];
    setup.world.systems[chandrila].special_forces.extend(units);
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.systems[chandrila].special_forces.clear();
    for unit in units {
        missions.push_transit(crate::missions::MemberTransit {
            member: crate::missions::MissionMember::SpecialForce(unit),
            mission_id: 0,
            to: coruscant,
            arrival: 50,
            abode: None,
        });
    }
    day(&mut setup, &missions);
    assert_eq!(
        alliance_extras(&setup, coruscant).unwrap().travellers.len(),
        2
    );
}

#[test]
fn a_special_force_gone_from_a_seen_planet_unseen_loses_its_copy() {
    // FUN_004f9a60: the live system copy is rebuilt without it, so the side
    // holds no copy of it there and does not see it leave later.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let mut missions = crate::missions::MissionState::new();
    let spy = imperial_force(&mut setup.world, 0x3c00_0007);
    let guard = imperial_force(&mut setup.world, 0x3c00_0006);
    setup.world.systems[chandrila]
        .special_forces
        .extend([spy, guard]);
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let copies = &setup.world.object_views.force_copies;
    assert!(copies.place(Faction::Alliance, spy).is_some());
    // It slips away with no trip the side sees; the guard stays.
    setup.world.systems[chandrila]
        .special_forces
        .retain(|unit| *unit != spy);
    day(&mut setup, &missions);
    let copies = &setup.world.object_views.force_copies;
    assert_eq!(copies.place(Faction::Alliance, spy), None);
    let here = ForcePlace::Planet(setup.world.systems[chandrila].dat_id);
    assert_eq!(copies.place(Faction::Alliance, guard), Some(here));
    missions.push_transit(crate::missions::MemberTransit {
        member: crate::missions::MissionMember::SpecialForce(spy),
        mission_id: 0,
        to: coruscant,
        arrival: 50,
        abode: None,
    });
    day(&mut setup, &missions);
    assert!(alliance_extras(&setup, coruscant).is_none_or(|extras| extras.travellers.is_empty()));
}

#[test]
fn each_special_force_takes_an_id_of_its_family_and_a_dead_ones_copy_goes() {
    // port: ids as number_regiments gives them (family byte, running number).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let first = imperial_force(&mut setup.world, 0x3c00_0007);
    let second = imperial_force(&mut setup.world, 0x3c00_0006);
    setup.world.systems[chandrila]
        .special_forces
        .extend([first, second]);
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let copies = &setup.world.object_views.force_copies;
    assert_eq!(copies.ids[&first], DatId::new(0x3c00_0001));
    assert_eq!(copies.ids[&second], DatId::new(0x3c00_0002));
    assert_eq!(copies.alliance.len(), 2);
    // Out of the side's sight, the second dies: its id and copy go with it.
    setup.world.fleets.remove(watcher);
    setup.world.special_forces.remove(second);
    setup.world.systems[chandrila]
        .special_forces
        .retain(|unit| *unit != second);
    day(&mut setup, &missions);
    let copies = &setup.world.object_views.force_copies;
    assert_eq!(copies.ids.len(), 1);
    assert_eq!(copies.alliance.len(), 1);
    assert!(copies.alliance.contains_key(&DatId::new(0x3c00_0001)));
}

#[test]
fn a_dead_special_forces_copy_goes_from_both_sides() {
    // port: number_special_forces drops the copies of units that are gone.
    let mut world = GameWorld::default();
    let kept = imperial_force(&mut world, 0x3c00_0007);
    let dead = imperial_force(&mut world, 0x3c00_0007);
    number_special_forces(&mut world);
    let place = ForcePlace::Planet(DatId::new(0x9000_0001));
    for side in [Faction::Alliance, Faction::Empire] {
        world.object_views.force_copies.set(side, kept, place);
        world.object_views.force_copies.set(side, dead, place);
    }
    world.special_forces.remove(dead);
    number_special_forces(&mut world);
    let copies = &world.object_views.force_copies;
    for side in [Faction::Alliance, Faction::Empire] {
        assert_eq!(copies.places(side).collect::<Vec<_>>(), [(kept, place)]);
    }
    assert_eq!(copies.alliance.len(), 1);
    assert_eq!(copies.empire.len(), 1);
}

#[test]
fn squadrons_seen_arriving_leave_the_frozen_copy_of_the_planet_they_left() {
    // A side keeps one copy of an object, in one container (FUN_005844e0;
    // FUN_00556390 moves it to the squadron's destination): squadrons that
    // left a frozen system unseen and are seen where they land are no
    // longer also in the frozen copy (the special forces' rule).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            is_alliance: false,
            ..Default::default()
        });
    setup.world.systems[chandrila]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 3,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    let watcher = fleet(&mut setup.world, chandrila, true);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 3)]
    );
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    assert!(!alliance_copy_of(&setup, chandrila).live);
    // Unseen, two of them fly to Coruscant, where the Alliance sees them land.
    let flying = setup.world.systems[chandrila].fighters[0].ids.split_off(1);
    setup.world.systems[chandrila].fighters[0].count = 1;
    setup
        .transport
        .squadrons
        .push_transit_for_test(crate::squadrons::SquadronTransit {
            class: tie,
            count: 2,
            origin: chandrila,
            to: crate::squadrons::SquadronPlace::Planet(coruscant),
            arrival_tick: 5,
            lost: Vec::new(),
            ids: flying,
            ship: None,
        });
    let (arrived, _) = setup.transport.squadrons.advance(&mut setup.world, 5);
    assert_eq!(arrived.len(), 1);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, coruscant).fighters,
        [(DatId::new(0x1c00_0005), 2)]
    );
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 1)]
    );
}

#[test]
fn squadrons_landing_where_the_side_does_not_look_keep_the_frozen_copy() {
    // port: only a landing the side sees moves its copy.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            is_alliance: false,
            ..Default::default()
        });
    setup.world.systems[chandrila]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 3,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    let flying = setup.world.systems[chandrila].fighters[0].ids.split_off(1);
    setup.world.systems[chandrila].fighters[0].count = 1;
    setup
        .transport
        .squadrons
        .push_transit_for_test(crate::squadrons::SquadronTransit {
            class: tie,
            count: 2,
            origin: chandrila,
            to: crate::squadrons::SquadronPlace::Planet(coruscant),
            arrival_tick: 5,
            lost: Vec::new(),
            ids: flying,
            ship: None,
        });
    setup.transport.squadrons.advance(&mut setup.world, 5);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 3)]
    );
}

/// An Imperial squadron class: family 0x1c, a FightSquad type (FIGHTSD.DAT).
fn imperial_tie(world: &mut GameWorld) -> crate::ids::FighterKey {
    world.fighter_classes.insert(crate::world::FighterClass {
        dat_id: DatId::new(0x1c00_0005),
        is_alliance: false,
        ..Default::default()
    })
}

fn tie_transit(
    class: crate::ids::FighterKey,
    count: u32,
    origin: SystemKey,
    to: SystemKey,
    arrival_tick: u64,
) -> crate::squadrons::SquadronTransit {
    crate::squadrons::SquadronTransit {
        class,
        count,
        origin,
        to: crate::squadrons::SquadronPlace::Planet(to),
        arrival_tick,
        lost: Vec::new(),
        ids: Vec::new(),
        ship: None,
    }
}

fn tie_travellers(setup: &Setup, at: SystemKey) -> Vec<TravellerCopy> {
    alliance_extras(setup, at)
        .map(|extras| extras.travellers)
        .unwrap_or_default()
}

#[test]
fn two_trips_of_one_class_to_one_unseen_system_are_two_squadrons() {
    // A side keeps one copy of each squadron (FightSquad, its own object;
    // FUN_005844e0), and FUN_00556390 puts each one seen leaving in its
    // destination: two squadrons on two trips arriving the same day are
    // two, not one row held once.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    fleet(&mut setup.world, chandrila, true);
    for _ in 0..2 {
        setup
            .transport
            .squadrons
            .push_transit_for_test(tie_transit(tie, 1, chandrila, coruscant, 171));
    }
    day(&mut setup, &missions);
    assert_eq!(
        tie_travellers(&setup, coruscant),
        [TravellerCopy::Squadron {
            class: DatId::new(0x1c00_0005),
            is_alliance: false,
            count: 2,
            arrival: 171,
        }]
    );
    // Seen leaving again the next day, they are not copied twice.
    day(&mut setup, &missions);
    assert_eq!(tie_travellers(&setup, coruscant).len(), 1);
    assert!(matches!(
        tie_travellers(&setup, coruscant)[0],
        TravellerCopy::Squadron { count: 2, .. }
    ));
}

#[test]
fn squadrons_seen_after_an_unseen_landing_leave_their_trip_copy() {
    // FUN_005844e0: one copy per side. Squadrons seen leaving for Coruscant
    // land there unseen, then are seen back at Chandrila: the copy of their
    // trip no longer lists them, as the special forces' (move_force_copy).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    fleet(&mut setup.world, chandrila, true);
    setup
        .transport
        .squadrons
        .push_transit_for_test(tie_transit(tie, 2, chandrila, coruscant, 5));
    day(&mut setup, &missions);
    assert_eq!(tie_travellers(&setup, coruscant).len(), 1);
    let (arrived, _) = setup.transport.squadrons.advance(&mut setup.world, 5);
    assert_eq!(arrived.len(), 1);
    let entry = setup.world.systems[coruscant].fighters.remove(0);
    assert_eq!(entry.ids.len(), 2);
    setup.world.systems[chandrila].fighters.push(entry);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 2)]
    );
    assert_eq!(tie_travellers(&setup, coruscant), []);
}

#[test]
fn squadrons_seen_on_a_planet_leave_the_frozen_copy_of_their_fleet() {
    // One copy per side (FUN_005844e0): squadrons the Alliance last saw
    // aboard an Imperial fleet at Chandrila and now sees on Coruscant's
    // planet leave the frozen copy of that fleet.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    let imperial = fleet(&mut setup.world, chandrila, false);
    setup.world.fleets[imperial]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 2,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    let watcher = fleet(&mut setup.world, chandrila, true);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    let serial = setup.world.fleet_serial(imperial);
    let fleet_copy = |setup: &Setup| {
        let id = setup.world.systems[chandrila].dat_id;
        setup
            .world
            .object_views
            .system_details(Faction::Alliance, id)
            .and_then(|details| details.fleets.iter().find(|fleet| fleet.serial == serial))
            .map(|fleet| fleet.fighters.clone())
            .unwrap()
    };
    assert_eq!(fleet_copy(&setup), [(DatId::new(0x1c00_0005), 2)]);
    let entry = setup.world.fleets[imperial].fighters.remove(0);
    setup.world.systems[coruscant].fighters.push(entry);
    day(&mut setup, &missions);
    assert_eq!(fleet_copy(&setup), []);
    assert_eq!(
        alliance_copy_of(&setup, coruscant).fighters,
        [(DatId::new(0x1c00_0005), 2)]
    );
}

#[test]
fn a_gone_squadron_s_copy_is_dropped() {
    // port: a side's copy of a squadron that no longer exists goes, as a
    // dead special force's (number_special_forces).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    setup.world.systems[chandrila]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 1,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let id = setup.world.systems[chandrila].fighters[0].ids[0];
    let place = SquadronCopyPlace::Planet(setup.world.systems[chandrila].dat_id);
    assert_eq!(
        setup
            .world
            .object_views
            .squadron_copies
            .place(Faction::Alliance, id),
        Some(place)
    );
    setup.world.systems[chandrila].fighters.clear();
    day(&mut setup, &missions);
    assert_eq!(
        setup
            .world
            .object_views
            .squadron_copies
            .place(Faction::Alliance, id),
        None
    );
}

fn planet_ties(world: &mut GameWorld, at: SystemKey, class: crate::ids::FighterKey, count: u32) {
    world.systems[at].fighters.push(crate::world::FighterEntry {
        class,
        count,
        carrier: None,
        damage: None,
        ids: Vec::new(),
    });
}

fn alliance_place(setup: &Setup, id: DatId) -> Option<SquadronCopyPlace> {
    setup
        .world
        .object_views
        .squadron_copies
        .place(Faction::Alliance, id)
}

#[test]
fn one_of_two_squadrons_seen_elsewhere_leaves_one_on_the_trip_copy() {
    // FUN_005844e0: one copy per side; one squadron leaves the trip copy,
    // the other stays on it.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    fleet(&mut setup.world, chandrila, true);
    setup
        .transport
        .squadrons
        .push_transit_for_test(tie_transit(tie, 2, chandrila, coruscant, 5));
    day(&mut setup, &missions);
    setup.transport.squadrons.advance(&mut setup.world, 5);
    let entry = &mut setup.world.systems[coruscant].fighters[0];
    let back = entry.ids.split_off(1);
    entry.count = 1;
    planet_ties(&mut setup.world, chandrila, tie, 1);
    setup.world.systems[chandrila].fighters[0].ids = back;
    day(&mut setup, &missions);
    assert_eq!(
        tie_travellers(&setup, coruscant),
        [TravellerCopy::Squadron {
            class: DatId::new(0x1c00_0005),
            is_alliance: false,
            count: 1,
            arrival: 5,
        }]
    );
}

#[test]
fn squadrons_leaving_where_or_for_where_the_side_looks_are_not_copied_leaving() {
    // FUN_00556390 copies a squadron leaving only for a side that saw it
    // leave a system and does not see its destination (+0x50 bit 4).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    // Neither end seen.
    setup
        .transport
        .squadrons
        .push_transit_for_test(tie_transit(tie, 1, chandrila, coruscant, 9));
    day(&mut setup, &missions);
    assert_eq!(tie_travellers(&setup, coruscant), []);
    // Both ends seen.
    fleet(&mut setup.world, chandrila, true);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(tie_travellers(&setup, coruscant), []);
}

#[test]
fn squadrons_that_left_on_the_last_day_a_system_was_seen_stay_in_its_last_copy_once() {
    // compute_systems: a system seen the day before takes today's state
    // once more, without the squadron that left today; that squadron seen
    // later elsewhere must not take a second one out of it (FUN_005844e0).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    planet_ties(&mut setup.world, chandrila, tie, 2);
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    let flying = setup.world.systems[chandrila].fighters[0].ids.split_off(1);
    setup.world.systems[chandrila].fighters[0].count = 1;
    let mut transit = tie_transit(tie, 1, chandrila, coruscant, 5);
    transit.ids = flying;
    setup.transport.squadrons.push_transit_for_test(transit);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 1)]
    );
    fleet(&mut setup.world, coruscant, true);
    setup.transport.squadrons.advance(&mut setup.world, 5);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 1)]
    );
}

#[test]
fn a_pushed_system_s_squadrons_take_copies_there() {
    // Event319_Handle copies the whole pushed system for its side: its
    // squadrons' copies stand there; another system's do not.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    planet_ties(&mut setup.world, coruscant, tie, 1);
    planet_ties(&mut setup.world, chandrila, tie, 1);
    setup
        .world
        .object_views
        .pushes
        .push((Faction::Empire, chandrila));
    setup
        .world
        .object_views
        .pushes
        .push((Faction::Alliance, coruscant));
    day(&mut setup, &missions);
    let pushed = setup.world.systems[coruscant].fighters[0].ids[0];
    let other = setup.world.systems[chandrila].fighters[0].ids[0];
    assert_eq!(
        alliance_place(&setup, pushed),
        Some(SquadronCopyPlace::Planet(
            setup.world.systems[coruscant].dat_id
        ))
    );
    assert_eq!(alliance_place(&setup, other), None);
}

#[test]
fn only_the_other_side_s_fleets_in_the_system_give_squadron_copies() {
    // FUN_004f9a60: a side's own objects are live, not copies; a fleet
    // elsewhere is not aboard in this system.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    let watcher = fleet(&mut setup.world, chandrila, true);
    let away = fleet(&mut setup.world, coruscant, false);
    for key in [watcher, away] {
        setup.world.fleets[key]
            .fighters
            .push(crate::world::FighterEntry {
                class: tie,
                count: 1,
                carrier: None,
                damage: None,
                ids: Vec::new(),
            });
    }
    day(&mut setup, &missions);
    for key in [watcher, away] {
        let id = setup.world.fleets[key].fighters[0].ids[0];
        assert_eq!(alliance_place(&setup, id), None);
    }
}

#[test]
fn a_squadron_lost_on_its_trip_leaves_no_copy() {
    // port: a copy of a squadron that no longer exists goes, wherever it
    // stood (number_special_forces' rule).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    fleet(&mut setup.world, chandrila, true);
    setup
        .transport
        .squadrons
        .push_transit_for_test(tie_transit(tie, 1, chandrila, coruscant, 9));
    day(&mut setup, &missions);
    let id = setup.transport.squadrons.transits()[0].ids[0];
    assert!(matches!(
        alliance_place(&setup, id),
        Some(SquadronCopyPlace::Travelling { arrival: 9, .. })
    ));
    setup.transport.squadrons = Default::default();
    day(&mut setup, &missions);
    assert_eq!(alliance_place(&setup, id), None);
}

#[test]
fn squadrons_in_a_push_taken_at_the_start_leave_its_copy_when_seen_elsewhere() {
    // A push taken at the start (the Empire's of Yavin, FUN_0051b990)
    // copies the system with its squadrons; one copy per side
    // (FUN_005844e0): seen later on Coruscant, the squadron leaves it.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    planet_ties(&mut setup.world, chandrila, tie, 1);
    setup
        .world
        .object_views
        .pushes
        .push((Faction::Alliance, chandrila));
    start(
        &mut setup.world,
        &setup.movement,
        &missions,
        &setup.transport,
        &crate::uprising::UprisingState::default(),
    );
    assert_eq!(
        alliance_copy_of(&setup, chandrila).fighters,
        [(DatId::new(0x1c00_0005), 1)]
    );
    let entry = setup.world.systems[chandrila].fighters.remove(0);
    setup.world.systems[coruscant].fighters.push(entry);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(alliance_copy_of(&setup, chandrila).fighters, []);
}

#[test]
fn special_forces_in_a_push_taken_at_the_start_leave_its_copy_when_seen_elsewhere() {
    // A push taken at the start (the Empire's of Yavin, FUN_0051b990) copies
    // the system with its special forces; one copy per side (FUN_005844e0):
    // seen later on Coruscant, the unit leaves it.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let spy = imperial_force(&mut setup.world, 0x3c00_0007);
    setup.world.systems[chandrila].special_forces.push(spy);
    setup
        .world
        .object_views
        .pushes
        .push((Faction::Alliance, chandrila));
    start(
        &mut setup.world,
        &setup.movement,
        &missions,
        &setup.transport,
        &crate::uprising::UprisingState::default(),
    );
    assert_eq!(
        alliance_copy_of(&setup, chandrila).special_forces,
        [(DatId::new(0x3c00_0007), false)]
    );
    setup.world.systems[chandrila].special_forces.clear();
    setup.world.systems[coruscant].special_forces.push(spy);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert!(alliance_copy_of(&setup, chandrila)
        .special_forces
        .is_empty());
}

#[test]
fn a_special_force_that_left_on_the_last_day_a_system_was_seen_takes_no_other_unit_from_its_copy() {
    // The day a side stops seeing a system its copy takes that day's state
    // once more (compute_systems): a unit gone by then is no longer in it,
    // so when that unit is seen elsewhere the copy keeps the other unit of
    // its class it still lists (one copy per side, FUN_005844e0).
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let kuat = system(
        &mut setup.world,
        3,
        "Kuat",
        ControlKind::Controlled(Faction::Empire),
    );
    let missions = crate::missions::MissionState::new();
    let gone = imperial_force(&mut setup.world, 0x3c00_0007);
    let stays = imperial_force(&mut setup.world, 0x3c00_0007);
    setup.world.systems[chandrila]
        .special_forces
        .extend([gone, stays]);
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    assert_eq!(alliance_copy_of(&setup, chandrila).special_forces.len(), 2);
    setup.world.fleets.remove(watcher);
    setup.world.systems[chandrila]
        .special_forces
        .retain(|unit| *unit != gone);
    setup.world.systems[kuat].special_forces.push(gone);
    day(&mut setup, &missions);
    assert!(!alliance_copy_of(&setup, chandrila).live);
    assert_eq!(alliance_copy_of(&setup, chandrila).special_forces.len(), 1);
    setup.world.systems[kuat].special_forces.clear();
    setup.world.systems[coruscant].special_forces.push(gone);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).special_forces,
        [(DatId::new(0x3c00_0007), false)]
    );
}

#[test]
fn a_character_seen_in_a_new_system_leaves_the_frozen_copy_that_held_it() {
    // A side keeps one copy of each character (FUN_005844e0): the copy the
    // live system copy takes is the one the frozen copy held.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let vader = DatId::new(0x3000_0001);
    let piett = DatId::new(0x3000_0004);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    setup.world.characters.insert(crate::world::Character {
        dat_id: piett,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    assert!(!alliance_copy_of(&setup, chandrila).live);
    assert_eq!(
        alliance_copy_of(&setup, chandrila).characters,
        [vader, piett]
    );
    setup.world.characters[key].current_system = Some(coruscant);
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(alliance_copy_of(&setup, coruscant).characters, [vader]);
    assert_eq!(alliance_copy_of(&setup, chandrila).characters, [piett]);
}

#[test]
fn a_squadron_joining_a_fleet_in_a_watched_system_shows_in_its_full_copy() {
    // FUN_004f9a60 syncs every live copy each day, a fleet's squadrons
    // with it (the inherited seen bit, FUN_004f7bf0): a squadron that
    // joins a fleet the side watches is in the side's copy of that fleet
    // the next day, though the fleet list is unchanged (consistency
    // checker, seed 28 day 519: a new squadron joined Fleet 136 at
    // Palanhi).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    let imperial = fleet(&mut setup.world, chandrila, false);
    fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    let serial = setup.world.fleet_serial(imperial);
    let fleet_copy = |setup: &Setup| {
        alliance_details(setup, chandrila)
            .and_then(|details| {
                details
                    .fleets
                    .into_iter()
                    .find(|fleet| fleet.serial == serial)
            })
            .map(|fleet| fleet.fighters)
            .unwrap()
    };
    assert_eq!(fleet_copy(&setup), []);
    setup.world.fleets[imperial]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 1,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    day(&mut setup, &missions);
    assert_eq!(fleet_copy(&setup), [(DatId::new(0x1c00_0005), 1)]);
}

#[test]
fn a_reconnaissance_copies_the_systems_forces_but_not_its_people_or_missions() {
    // Event319_Handle (FUN_0050d5a0) level 8 (FUN_0056bee0) copies the
    // system's children 0x08..0x30 and 0xa0..0xb0 and the regiments and
    // squadrons aboard capital ships, not its characters (0x30..0x3c),
    // special forces (0x3c..0x40) or missions (0x40..0x7f); level 10
    // (FUN_00573610) copies all (ghidra/notes/informant-incident.md).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    battery(&mut setup.world, chandrila);
    let force = setup
        .world
        .special_forces
        .insert(crate::world::SpecialForceUnit {
            class_dat_id: DatId::new(0x3c00_0002),
            is_alliance: false,
            skills: [0; 8],
            on_mission: false,
            on_hidden_mission: false,
        });
    setup.world.systems[chandrila].special_forces.push(force);
    let vader = DatId::new(0x3000_0001);
    setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let imperial = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    let piett = DatId::new(0x3000_0004);
    let aboard = setup.world.characters.insert(crate::world::Character {
        dat_id: piett,
        current_system: Some(chandrila),
        current_fleet: Some(imperial),
        ..Default::default()
    });
    setup.world.fleets[imperial].characters.push(aboard);
    let mut missions = crate::missions::MissionState::new();
    let agent = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0009),
        is_empire: true,
        current_system: Some(setup.coruscant),
        ..Default::default()
    });
    missions.dispatch(crate::missions::MissionRequest::single(
        crate::missions::MissionKind::Diplomacy,
        crate::missions::MissionFaction::Empire,
        agent,
        chandrila,
        None,
        0,
    ));
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Recon);
    day(&mut setup, &missions);
    let view = alliance_system_view(&setup).unwrap();
    assert!(!view.live);
    assert_eq!(view.defense_facilities.len(), 1);
    assert!(view.characters.is_empty());
    assert!(view.special_forces.is_empty());
    assert!(alliance_view(&setup).is_some());
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert_eq!(extras.fleets.len(), 1);
    assert!(extras.missions.is_empty());
    let details = alliance_details(&setup, chandrila).unwrap();
    assert_eq!(details.fleets.len(), 1);
    assert!(details.fleets[0].characters.is_empty());
    assert!(details.missions.is_empty());
    let views = &setup.world.object_views;
    assert!(views.character(Faction::Alliance, vader).is_none());
    assert!(views.character(Faction::Alliance, piett).is_none());
    assert!(views.force_copies.place(Faction::Alliance, force).is_none());

    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Full);
    day(&mut setup, &missions);
    let view = alliance_system_view(&setup).unwrap();
    assert_eq!(view.characters, [vader]);
    assert_eq!(view.special_forces, [(DatId::new(0x3c00_0002), false)]);
    assert_eq!(
        alliance_extras(&setup, chandrila).unwrap().missions.len(),
        1
    );
    let details = alliance_details(&setup, chandrila).unwrap();
    assert_eq!(details.fleets[0].characters, [piett]);
    assert_eq!(details.missions.len(), 1);
    let views = &setup.world.object_views;
    assert!(views.character(Faction::Alliance, vader).is_some());
    assert!(views.character(Faction::Alliance, piett).is_some());
    assert!(views.force_copies.place(Faction::Alliance, force).is_some());
}

#[test]
fn a_reconnaissance_keeps_the_people_and_missions_a_copy_already_held() {
    // Level 8 leaves the copy's characters, special forces and missions as
    // they were (FUN_0050d5a0 syncs none of their families).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let vader = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let first = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    let second = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    let piett = DatId::new(0x3000_0004);
    let aboard = setup.world.characters.insert(crate::world::Character {
        dat_id: piett,
        current_system: Some(chandrila),
        current_fleet: Some(second),
        ..Default::default()
    });
    setup.world.fleets[second].characters.push(aboard);
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, chandrila);
    day(&mut setup, &missions);
    setup.world.characters[key].current_system = Some(setup.coruscant);
    setup.world.fleets[second].characters.clear();
    setup.world.fleets[first].characters.push(aboard);
    setup.world.characters[aboard].current_fleet = Some(first);
    // A character and squadrons the copy saw on their way in.
    let id = setup.world.systems[chandrila].dat_id;
    let coming = TravellerCopy::Character {
        id: DatId::new(0x3000_0007),
        arrival: 9,
    };
    let extras = setup
        .world
        .object_views
        .extras_mut(Faction::Alliance)
        .unwrap()
        .get_mut(&id)
        .unwrap();
    extras.travellers = vec![
        coming.clone(),
        TravellerCopy::Squadron {
            class: DatId::new(0x1c00_0005),
            is_alliance: false,
            count: 2,
            arrival: 9,
        },
    ];
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Recon);
    day(&mut setup, &missions);
    assert_eq!(alliance_system_view(&setup).unwrap().characters, [vader]);
    let details = alliance_details(&setup, chandrila).unwrap();
    assert!(details.fleets[0].characters.is_empty());
    assert_eq!(details.fleets[1].characters, [piett]);
    // The squadrons on their way in are copied anew: none now.
    assert_eq!(
        alliance_extras(&setup, chandrila).unwrap().travellers,
        [coming]
    );
}

#[test]
fn an_encounter_push_copies_the_fleets_and_their_ships_only() {
    // Event319_Handle (FUN_0050d5a0) level 6 (an encounter FUN_0055ff60,
    // the Final Battle FUN_0054b040): system children 0x08..0x10 and each
    // fleet's 1..0xff, no ship children, and of the system's own fields
    // only explored (FUN_0050fc80) and populated (FUN_0050fbf0)
    // (ghidra/notes/informant-incident.md).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    battery(&mut setup.world, chandrila);
    let vader = DatId::new(0x3000_0001);
    setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    let tie = setup
        .world
        .fighter_classes
        .insert(crate::world::FighterClass {
            dat_id: DatId::new(0x1c00_0005),
            ..Default::default()
        });
    let imperial = setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    setup.world.fleets[imperial]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 2,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    day(&mut setup, &missions);
    let view = alliance_system_view(&setup).unwrap();
    assert!(!view.live);
    assert!(view.is_populated);
    assert_eq!(view.control, ControlKind::Uncontrolled);
    assert!(view.defense_facilities.is_empty());
    assert!(view.characters.is_empty());
    assert!(alliance_view(&setup).is_none());
    assert_eq!(alliance_extras(&setup, chandrila).unwrap().fleets.len(), 1);
    let details = alliance_details(&setup, chandrila).unwrap();
    assert_eq!(details.fleets.len(), 1);
    assert!(details.fleets[0].fighters.is_empty());
    assert!(setup
        .world
        .object_views
        .character(Faction::Alliance, vader)
        .is_none());

    // A copy that held the planet keeps it as it was.
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, chandrila);
    day(&mut setup, &missions);
    setup.world.systems[chandrila].defense_facilities.clear();
    setup.world.systems[chandrila].control = ControlKind::Uncontrolled;
    setup.world.fleets[imperial].fighters.clear();
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    day(&mut setup, &missions);
    let view = alliance_system_view(&setup).unwrap();
    assert_eq!(view.defense_facilities.len(), 1);
    assert_eq!(view.control, ControlKind::Controlled(Faction::Empire));
    assert_eq!(view.characters, [vader]);
    assert!(alliance_view(&setup).is_some());
    let details = alliance_details(&setup, chandrila).unwrap();
    assert_eq!(details.fleets[0].fighters, [(DatId::new(0x1c00_0005), 2)]);
}

#[test]
fn a_bombardment_push_copies_the_planet_and_its_people_not_the_fleets() {
    // Event319_Fire (FUN_005650f0) pushes level 11: the system's own fields
    // and children 0x10..0x40 and 0xa0..0xb0, no fleet list and no mission
    // range (ghidra/notes/informant-incident.md).
    let mut setup = setup();
    let chandrila = setup.chandrila;
    battery(&mut setup.world, chandrila);
    let vader = DatId::new(0x3000_0001);
    setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    let mut missions = crate::missions::MissionState::new();
    let agent = setup.world.characters.insert(crate::world::Character {
        dat_id: DatId::new(0x3000_0009),
        is_empire: true,
        current_system: Some(setup.coruscant),
        ..Default::default()
    });
    missions.dispatch(crate::missions::MissionRequest::single(
        crate::missions::MissionKind::Diplomacy,
        crate::missions::MissionFaction::Empire,
        agent,
        chandrila,
        None,
        0,
    ));
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Bombardment);
    day(&mut setup, &missions);
    let view = alliance_system_view(&setup).unwrap();
    assert_eq!(view.control, ControlKind::Controlled(Faction::Empire));
    assert_eq!(view.defense_facilities.len(), 1);
    assert_eq!(view.characters, [vader]);
    assert!(alliance_view(&setup).is_some());
    assert!(setup
        .world
        .object_views
        .character(Faction::Alliance, vader)
        .is_some());
    let extras = alliance_extras(&setup, chandrila).unwrap();
    assert!(extras.fleets.is_empty());
    assert!(extras.missions.is_empty());
    assert!(alliance_details(&setup, chandrila).is_none());
}

#[test]
fn two_partial_pushes_on_one_day_copy_what_either_reaches() {
    // An encounter (level 6: the fleets) and a bombardment (level 11: the
    // planet) at one system on one day.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    battery(&mut setup.world, chandrila);
    setup.world.insert_fleet(Fleet {
        location: chandrila,
        ..Default::default()
    });
    let views = &mut setup.world.object_views;
    views.queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    views.queue_push_at(Faction::Alliance, chandrila, PushLevel::Bombardment);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_system_view(&setup)
            .unwrap()
            .defense_facilities
            .len(),
        1
    );
    assert_eq!(alliance_extras(&setup, chandrila).unwrap().fleets.len(), 1);
    assert_eq!(alliance_details(&setup, chandrila).unwrap().fleets.len(), 1);
}

#[test]
fn each_push_level_copies_its_families() {
    // FUN_0050d5a0's jump table at 0x50e18c: levels 6, 8, 10 and 11
    // (ghidra/notes/informant-incident.md).
    let none = PushScope::default();
    assert_eq!(
        PushLevel::Encounter.scope(),
        PushScope {
            fleets: true,
            ..none
        }
    );
    assert_eq!(
        PushLevel::Recon.scope(),
        PushScope {
            fields: true,
            planet: true,
            fleets: true,
            cargo: true,
            ..none
        }
    );
    assert_eq!(PushLevel::Full.scope(), PushScope::ALL);
    assert_eq!(
        PushLevel::Bombardment.scope(),
        PushScope {
            fields: true,
            planet: true,
            people: true,
            ..none
        }
    );
    // Two pushes on one day copy what either reaches.
    let encounter = PushLevel::Encounter.scope();
    let recon = PushLevel::Recon.scope();
    let bombardment = PushLevel::Bombardment.scope();
    assert_eq!(
        encounter.union(bombardment),
        PushScope {
            fields: true,
            planet: true,
            people: true,
            fleets: true,
            ..none
        }
    );
    assert_eq!(
        bombardment.union(recon),
        PushScope {
            fields: true,
            planet: true,
            people: true,
            fleets: true,
            cargo: true,
            ..none
        }
    );
    assert_eq!(recon.union(PushScope::ALL), PushScope::ALL);
    assert_eq!(bombardment.union(PushScope::ALL), PushScope::ALL);
}

#[test]
fn a_level_10_push_is_queued_whole() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let views = &mut setup.world.object_views;
    views.queue_push_at(Faction::Alliance, chandrila, PushLevel::Full);
    views.queue_push_at(Faction::Empire, chandrila, PushLevel::Recon);
    assert_eq!(views.pushes, [(Faction::Alliance, chandrila)]);
    assert_eq!(
        views.partial_pushes,
        [(Faction::Empire, chandrila, PushLevel::Recon)]
    );
}

#[test]
fn a_level_10_push_on_the_same_day_copies_all_of_a_partly_pushed_system() {
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    battery(&mut setup.world, chandrila);
    let views = &mut setup.world.object_views;
    views.queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    views.queue_push(Faction::Alliance, chandrila);
    day(&mut setup, &missions);
    assert_eq!(
        alliance_system_view(&setup)
            .unwrap()
            .defense_facilities
            .len(),
        1
    );
}

#[test]
fn an_encounter_push_leaves_the_copys_uprising_bit() {
    // Level 6 takes the explored and populated bits only (FUN_0050fc80,
    // FUN_0050fbf0), not the mode-1 sync (slot +0x24) that copies the
    // uprising bit; level 11 takes it.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let mut uprisings = crate::uprising::UprisingState::default();
    revolt(&mut uprisings, chandrila);
    let take = |setup: &mut Setup, level, uprisings: &crate::uprising::UprisingState| {
        setup
            .world
            .object_views
            .queue_push_at(Faction::Alliance, chandrila, level);
        advance_with_uprisings(
            &mut setup.world,
            &setup.transport,
            &setup.movement,
            uprisings,
        );
    };
    take(&mut setup, PushLevel::Encounter, &uprisings);
    assert!(!side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
    take(&mut setup, PushLevel::Bombardment, &uprisings);
    assert!(side_uprising(
        &setup.world,
        Faction::Alliance,
        chandrila,
        &uprisings
    ));
}

#[test]
fn a_character_a_bombardment_copies_leaves_its_older_copy() {
    // FUN_005844e0: one copy of each character per side; level 11 copies
    // the planet's characters (0x30..0x3c).
    let mut setup = setup();
    let (coruscant, chandrila) = (setup.coruscant, setup.chandrila);
    let missions = crate::missions::MissionState::new();
    let vader = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(coruscant),
        ..Default::default()
    });
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, coruscant);
    day(&mut setup, &missions);
    setup.world.characters[key].current_system = Some(chandrila);
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Bombardment);
    day(&mut setup, &missions);
    let coruscant = setup.world.systems[coruscant].dat_id;
    let views = &setup.world.object_views;
    assert!(views
        .system(Faction::Alliance, coruscant)
        .unwrap()
        .characters
        .is_empty());
    assert_eq!(alliance_system_view(&setup).unwrap().characters, [vader]);
}

/// Vader, copied by the Alliance at Coruscant, now on Chandrila's planet.
fn vader_seen_at_coruscant_now_at_chandrila(
    setup: &mut Setup,
    missions: &crate::missions::MissionState,
) -> (crate::ids::CharacterKey, DatId) {
    let (coruscant, chandrila) = (setup.coruscant, setup.chandrila);
    // port: a test id of the character family 0x30.
    let vader = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(coruscant),
        ..Default::default()
    });
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, coruscant);
    day(setup, missions);
    setup.world.characters[key].current_system = Some(chandrila);
    (key, vader)
}

#[test]
fn a_mission_end_moves_the_copy_of_its_target_character_to_where_it_stands() {
    // FUN_00592c80 (0x592ec3): the target stands in the mission's system,
    // so its copy takes its place there (slot +0x24 ->
    // GameObj_ReparentSideCopy). Level 6 alone copies no character.
    let mut setup = setup();
    let missions = crate::missions::MissionState::new();
    let (key, vader) = vader_seen_at_coruscant_now_at_chandrila(&mut setup, &missions);
    let (coruscant, chandrila) = (setup.coruscant, setup.chandrila);
    setup.world.characters[key].command = crate::character_command::CommandKind::General;
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    queue_target_sync(&mut setup.world, Faction::Alliance, key, chandrila);
    day(&mut setup, &missions);
    let (coruscant, chandrila) = (
        setup.world.systems[coruscant].dat_id,
        setup.world.systems[chandrila].dat_id,
    );
    let views = &setup.world.object_views;
    assert_eq!(
        views.character(Faction::Alliance, vader),
        Some(&CharacterCopy {
            system: Some(chandrila),
            ship: None,
        })
    );
    // It takes the character's fields (Role_SyncAllFields).
    assert_eq!(
        views.character_command(Faction::Alliance, vader),
        crate::character_command::CommandKind::General
    );
    assert_eq!(alliance_system_view(&setup).unwrap().characters, [vader]);
    assert!(views
        .system(Faction::Alliance, coruscant)
        .unwrap()
        .characters
        .is_empty());
    // The same push without the mission's sync leaves the copy where it was.
    let mut setup = self::setup();
    let (_, vader) = vader_seen_at_coruscant_now_at_chandrila(&mut setup, &missions);
    let chandrila = setup.chandrila;
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    day(&mut setup, &missions);
    assert!(alliance_system_view(&setup).unwrap().characters.is_empty());
    assert_eq!(
        setup
            .world
            .object_views
            .character(Faction::Alliance, vader)
            .and_then(|copy| copy.system),
        Some(setup.world.systems[setup.coruscant].dat_id)
    );
}

#[test]
fn a_mission_end_sends_the_copy_of_a_target_that_left_to_location_unknown() {
    // FUN_00592c80 (0x592ee4): the target is gone from the mission's
    // system but its copy is there: FUN_004f7f20 moves the copy out
    // ("Location Unknown", FUN_00465bb0's 0x1895).
    let mut setup = setup();
    let missions = crate::missions::MissionState::new();
    let (key, vader) = vader_seen_at_coruscant_now_at_chandrila(&mut setup, &missions);
    let coruscant = setup.coruscant;
    setup.world.characters[key].on_mission = true;
    queue_target_sync(&mut setup.world, Faction::Alliance, key, coruscant);
    let before = setup
        .world
        .object_views
        .character_state(Faction::Alliance, vader);
    day(&mut setup, &missions);
    let coruscant = setup.world.systems[coruscant].dat_id;
    let views = &setup.world.object_views;
    assert_eq!(
        views.character(Faction::Alliance, vader),
        Some(&CharacterCopy::default())
    );
    assert!(views
        .system(Faction::Alliance, coruscant)
        .unwrap()
        .characters
        .is_empty());
    // It keeps the fields it had.
    assert_eq!(views.character_state(Faction::Alliance, vader), before);
    // A copy elsewhere stays where it is.
    let mut setup = self::setup();
    let (key, vader) = vader_seen_at_coruscant_now_at_chandrila(&mut setup, &missions);
    let chandrila = setup.chandrila;
    setup.world.characters[key].current_system = Some(setup.coruscant);
    queue_target_sync(&mut setup.world, Faction::Alliance, key, chandrila);
    setup.world.characters[key].current_system = None;
    day(&mut setup, &missions);
    assert_eq!(
        setup
            .world
            .object_views
            .character(Faction::Alliance, vader)
            .and_then(|copy| copy.system),
        Some(setup.world.systems[setup.coruscant].dat_id)
    );
}

#[test]
fn a_mission_end_makes_no_copy_of_a_target_the_side_never_copied() {
    // FUN_00592c80 acts on the side's copy of the target (FUN_00521160);
    // with none it syncs nothing.
    let mut setup = setup();
    let missions = crate::missions::MissionState::new();
    let chandrila = setup.chandrila;
    let vader = DatId::new(0x3000_0001);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(chandrila),
        ..Default::default()
    });
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    queue_target_sync(&mut setup.world, Faction::Alliance, key, chandrila);
    day(&mut setup, &missions);
    assert_eq!(
        setup.world.object_views.character(Faction::Alliance, vader),
        None
    );
    assert!(alliance_system_view(&setup).unwrap().characters.is_empty());
}

#[test]
fn a_mission_end_puts_the_copy_of_a_target_aboard_in_its_fleets_copy() {
    // FUN_00592c80: the target's copy moves into the copy of its container
    // (GameObj_ReparentSideCopy): the fleet the level-6 push copied first.
    let mut setup = setup();
    let missions = crate::missions::MissionState::new();
    let (key, vader) = vader_seen_at_coruscant_now_at_chandrila(&mut setup, &missions);
    let chandrila = setup.chandrila;
    let ride = fleet(&mut setup.world, chandrila, false);
    setup.world.fleets[ride].characters.push(key);
    setup.world.characters[key].current_fleet = Some(ride);
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    queue_target_sync(&mut setup.world, Faction::Alliance, key, chandrila);
    day(&mut setup, &missions);
    let id = setup.world.systems[chandrila].dat_id;
    let views = &setup.world.object_views;
    let details = views.system_details(Faction::Alliance, id).unwrap();
    assert_eq!(details.fleets.len(), 1);
    assert_eq!(details.fleets[0].characters, [vader]);
    assert!(alliance_system_view(&setup).unwrap().characters.is_empty());
    assert_eq!(
        views
            .character(Faction::Alliance, vader)
            .and_then(|copy| copy.system),
        Some(id)
    );
}

/// Vader aboard an Imperial fleet at Coruscant, copied there by the
/// Alliance; he then stands on Chandrila's planet.
fn vader_seen_aboard_at_coruscant(
    setup: &mut Setup,
    missions: &crate::missions::MissionState,
) -> (crate::ids::CharacterKey, DatId, DatId) {
    let (coruscant, chandrila) = (setup.coruscant, setup.chandrila);
    // port: a test id of the character family 0x30.
    let vader = DatId::new(0x3000_0001);
    let ride = fleet(&mut setup.world, coruscant, false);
    let key = setup.world.characters.insert(crate::world::Character {
        dat_id: vader,
        current_system: Some(coruscant),
        current_fleet: Some(ride),
        ..Default::default()
    });
    setup.world.fleets[ride].characters.push(key);
    setup
        .world
        .object_views
        .queue_push(Faction::Alliance, coruscant);
    day(setup, missions);
    let id = setup.world.systems[coruscant].dat_id;
    let aboard = |setup: &Setup| {
        setup
            .world
            .object_views
            .system_details(Faction::Alliance, id)
            .map(|details| details.fleets[0].characters.clone())
    };
    assert_eq!(aboard(setup), Some(vec![vader]));
    setup.world.fleets[ride].characters.clear();
    setup.world.characters[key].current_fleet = None;
    setup.world.characters[key].current_system = Some(chandrila);
    (key, vader, id)
}

fn alliance_crew(setup: &Setup, id: DatId) -> Vec<DatId> {
    setup
        .world
        .object_views
        .system_details(Faction::Alliance, id)
        .map(|details| details.fleets[0].characters.clone())
        .unwrap_or_default()
}

#[test]
fn a_mission_end_takes_its_target_out_of_the_fleet_copy_that_held_it() {
    // FUN_00592c80: the copy is one object, moved out of the copied ship
    // that held it, whether to the target's place (slot +0x24) or to
    // "Location Unknown" (FUN_004f7f20).
    let missions = crate::missions::MissionState::new();
    let mut setup = setup();
    let (key, vader, coruscant) = vader_seen_aboard_at_coruscant(&mut setup, &missions);
    let chandrila = setup.chandrila;
    setup
        .world
        .object_views
        .queue_push_at(Faction::Alliance, chandrila, PushLevel::Encounter);
    queue_target_sync(&mut setup.world, Faction::Alliance, key, chandrila);
    day(&mut setup, &missions);
    assert!(alliance_crew(&setup, coruscant).is_empty());
    assert_eq!(alliance_system_view(&setup).unwrap().characters, [vader]);
    let mut setup = self::setup();
    let (key, vader, coruscant) = vader_seen_aboard_at_coruscant(&mut setup, &missions);
    let at = setup.coruscant;
    queue_target_sync(&mut setup.world, Faction::Alliance, key, at);
    day(&mut setup, &missions);
    assert!(alliance_crew(&setup, coruscant).is_empty());
    assert_eq!(
        setup.world.object_views.character(Faction::Alliance, vader),
        Some(&CharacterCopy::default())
    );
    // A target no longer alive (FUN_00521030 finds none) leaves its copy.
    let mut setup = self::setup();
    let (key, vader, coruscant) = vader_seen_aboard_at_coruscant(&mut setup, &missions);
    setup.world.characters[key].is_killed = true;
    let at = setup.coruscant;
    queue_target_sync(&mut setup.world, Faction::Alliance, key, at);
    day(&mut setup, &missions);
    assert_eq!(alliance_crew(&setup, coruscant), [vader]);
}

#[test]
fn a_trip_copy_goes_when_the_side_takes_its_destinations_copy_again() {
    // An object en route is a child of its destination (FUN_00556390), so
    // the copy of squadrons seen leaving stands in the destination's copy;
    // a push of its planet rebuilds that copy (partial_extras) and the copy
    // of the trip goes with it, its squadron's record too, unless the
    // squadrons are seen there.
    let mut setup = setup();
    let (chandrila, coruscant) = (setup.chandrila, setup.coruscant);
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    fleet(&mut setup.world, chandrila, true);
    setup
        .transport
        .squadrons
        .push_transit_for_test(tie_transit(tie, 2, chandrila, coruscant, 50));
    day(&mut setup, &missions);
    let ids = setup.transport.squadrons.transits()[0].ids.clone();
    assert_eq!(ids.len(), 2);
    assert!(matches!(
        alliance_place(&setup, ids[0]),
        Some(SquadronCopyPlace::Travelling { .. })
    ));
    fleet(&mut setup.world, coruscant, true);
    day(&mut setup, &missions);
    assert_eq!(tie_travellers(&setup, coruscant), []);
    for id in ids {
        assert_eq!(alliance_place(&setup, id), None);
    }
}

#[test]
fn squadron_copies_go_with_the_copy_of_their_fleet() {
    // A squadron's copy aboard is a child of its fleet's copy: when a push
    // of the fleets (PushScope fleets, not cargo) rebuilds the system's copy
    // without that fleet, the squadrons' records go with it.
    let mut setup = setup();
    let chandrila = setup.chandrila;
    let missions = crate::missions::MissionState::new();
    let tie = imperial_tie(&mut setup.world);
    let imperial = fleet(&mut setup.world, chandrila, false);
    setup.world.fleets[imperial]
        .fighters
        .push(crate::world::FighterEntry {
            class: tie,
            count: 2,
            carrier: None,
            damage: None,
            ids: Vec::new(),
        });
    let watcher = fleet(&mut setup.world, chandrila, true);
    day(&mut setup, &missions);
    setup.world.fleets.remove(watcher);
    day(&mut setup, &missions);
    let ids = setup.world.fleets[imperial].fighters[0].ids.clone();
    assert!(matches!(
        alliance_place(&setup, ids[0]),
        Some(SquadronCopyPlace::Aboard { .. })
    ));
    // port: a push of the fleets that no longer finds the fleet there.
    let id = setup.world.systems[chandrila].dat_id;
    if let Some(details) = setup.world.object_views.details_mut(Faction::Alliance) {
        details.get_mut(&id).unwrap().fleets.clear();
    }
    day(&mut setup, &missions);
    for id in ids {
        assert_eq!(alliance_place(&setup, id), None);
    }
}

#[test]
fn the_day_s_queued_pushes_go_out_and_back_by_system_id() {
    // SaveState::day_queues (v150): what the day's missions queued for its
    // end (Event319_Handle FUN_0050d5a0) is kept by system id; one whose
    // system is gone is dropped.
    let mut world = GameWorld::default();
    let system = |id: u32| System {
        dat_id: DatId::new(id),
        ..Default::default()
    };
    let first = world.systems.insert(system(0x9000_0001));
    let second = world.systems.insert(system(0x9000_0002));
    let gone = world.systems.insert(system(0x9000_0003));
    let character = DatId::new(0x0100_0007);
    world.object_views.queue_push(Faction::Empire, second);
    world.object_views.queue_push(Faction::Alliance, gone);
    world
        .object_views
        .queue_push_at(Faction::Alliance, first, PushLevel::Bombardment);
    world
        .object_views
        .target_syncs
        .push((Faction::Empire, character, second));
    let saved = queued_pushes(&world);
    assert_eq!(
        saved.full,
        vec![
            (Faction::Empire, DatId::new(0x9000_0002)),
            (Faction::Alliance, DatId::new(0x9000_0003)),
        ]
    );

    world.systems.remove(gone);
    world.object_views.pushes.clear();
    world.object_views.partial_pushes.clear();
    world.object_views.target_syncs.clear();
    restore_queued_pushes(&mut world, &saved);
    let views = &world.object_views;
    assert_eq!(views.pushes, vec![(Faction::Empire, second)]);
    assert_eq!(
        views.partial_pushes,
        vec![(Faction::Alliance, first, PushLevel::Bombardment)]
    );
    assert_eq!(
        views.target_syncs,
        vec![(Faction::Empire, character, second)]
    );
}
