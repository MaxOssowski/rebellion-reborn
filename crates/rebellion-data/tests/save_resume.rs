//! A campaign saved and loaded along the way plays on as the one that was
//! not: the save keeps every state the simulation reads.

use std::path::PathBuf;

use rebellion_core::dat::Faction;
use rebellion_core::ids::DatId;
use rebellion_core::manufacturing::ProductionArea;
use rebellion_core::missions::MissionKind;
use rebellion_core::tick::GameSpeed;
use rebellion_core::world::ControlKind;
use rebellion_data::player_command::{BuildId, MemberId, PlaceId, PlayerCommand};
use rebellion_data::replay::{AiPassSchedule, CampaignDayRunner, ReplayActor, ReplayCommand};
use rebellion_data::replay_fixture::{campaign_initial_state, campaign_seed_options};
use rebellion_data::save::{load_slot, save_slot};

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates directory")
        .parent()
        .expect("repository root")
        .join("data/base")
}

fn dual_ai(seed: u64) -> CampaignDayRunner {
    let world =
        rebellion_data::load_game_data_with_options(&data_dir(), &campaign_seed_options(seed))
            .expect("load original campaign data");
    let mut runner =
        CampaignDayRunner::new(campaign_initial_state(world, seed).expect("campaign state"));
    runner
        .apply(&ReplayCommand::SetSpeed {
            speed: GameSpeed::Medium,
        })
        .expect("speed");
    runner.apply(&ReplayCommand::ToggleDualAi).expect("dual AI");
    runner
}

#[test]
#[ignore = "requires original data/base DAT files"]
fn a_dual_ai_campaign_reloaded_every_50_days_ends_as_one_never_reloaded() {
    const DAYS: u64 = 400;
    const EVERY: u64 = 50;
    // port: rebellion_core::slot_order. Before it, seed 1 differed on day
    // 100: a defense built after the first load took another key.
    for seed in [1, 2] {
        let mut straight = dual_ai(seed);
        let mut reloaded = dual_ai(seed);
        let saves = tempfile::tempdir().expect("temporary save directory");
        for day in 1..=DAYS {
            straight.run_day(AiPassSchedule::Burst);
            reloaded.run_day(AiPassSchedule::Burst);
            if day % EVERY == 0 {
                let a = straight.fingerprint().expect("fingerprint");
                let b = reloaded.fingerprint().expect("fingerprint");
                assert_eq!(a, b, "seed {seed}: states differ on day {day}");
                save_slot(saves.path(), 0, "resume", &reloaded.state(), &[]).expect("save");
                let (_, state) = load_slot(saves.path(), 0).expect("load");
                reloaded = CampaignDayRunner::new(state);
            }
        }
    }
}

#[test]
#[ignore = "requires original data/base DAT files; about 5 minutes in release"]
fn five_dual_ai_campaigns_of_5000_days_repeat_and_resume_alike() {
    // F-011: three runners per seed in one process, each with its own hash
    // keys; the third is saved and loaded every 250 days. All three reach
    // the same fingerprint at every checkpoint.
    const DAYS: u64 = 5000;
    const EVERY: u64 = 250;
    let seeds = [1, 2, 3, 4, 5].map(|seed| {
        std::thread::spawn(move || {
            let mut first = dual_ai(seed);
            let mut again = dual_ai(seed);
            let mut resumed = dual_ai(seed);
            let saves = tempfile::tempdir().expect("temporary save directory");
            for day in 1..=DAYS {
                for runner in [&mut first, &mut again, &mut resumed] {
                    runner.run_day(AiPassSchedule::Burst);
                }
                if day % EVERY == 0 {
                    let a = first.fingerprint().expect("fingerprint");
                    assert_eq!(
                        a,
                        again.fingerprint().expect("fingerprint"),
                        "seed {seed}: a repeat differs on day {day}"
                    );
                    assert_eq!(
                        a,
                        resumed.fingerprint().expect("fingerprint"),
                        "seed {seed}: a resumed game differs on day {day}"
                    );
                    save_slot(saves.path(), 0, "resume", &resumed.state(), &[]).expect("save");
                    let (_, state) = load_slot(saves.path(), 0).expect("load");
                    resumed = CampaignDayRunner::new(state);
                }
            }
        })
    });
    for seed in seeds {
        seed.join().expect("campaign thread");
    }
}

#[test]
#[ignore = "requires original data/base DAT files"]
fn a_day_saved_between_its_ai_passes_ends_as_one_never_saved() {
    // The app runs a day's AI passes one a sub-tick (FUN_0041dff0 phase 8),
    // so a save can fall within the day (SaveState::ai_day, v132): it keeps
    // the day's rolls and what it queued for its end: its missions' pushes
    // and its side changes (SaveState::day_queues, v150). Seed 1 lost a
    // push on day 14 before v150, and seed 2 a side change on day 61.
    const DAYS: u64 = 100;
    for seed in [1, 2] {
        let mut straight = dual_ai(seed);
        let mut reloaded = dual_ai(seed);
        let saves = tempfile::tempdir().expect("temporary save directory");
        for day in 1..=DAYS {
            straight.run_day_with_orders(&[], None).expect("day");
            let stop = u32::try_from(day % 9).expect("small");
            reloaded.run_day_with_orders(&[], Some(stop)).expect("day");
            save_slot(saves.path(), 0, "mid-day", &reloaded.state(), &[]).expect("save");
            let (_, state) = load_slot(saves.path(), 0).expect("load");
            reloaded = CampaignDayRunner::new(state);
            reloaded.finish_day();
            assert_eq!(
                straight.fingerprint().expect("fingerprint"),
                reloaded.fingerprint().expect("fingerprint"),
                "seed {seed}: states differ on day {day}, saved after {stop} passes"
            );
        }
    }
}

fn one_side_played(seed: u64) -> CampaignDayRunner {
    let world =
        rebellion_data::load_game_data_with_options(&data_dir(), &campaign_seed_options(seed))
            .expect("load original campaign data");
    let mut runner =
        CampaignDayRunner::new(campaign_initial_state(world, seed).expect("campaign state"));
    runner
        .apply(&ReplayCommand::SetSpeed {
            speed: GameSpeed::Medium,
        })
        .expect("speed");
    runner
}

/// A small fixed-seed generator for the player's choices.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n.max(1)
    }
    fn pick<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() {
            None
        } else {
            Some(v[self.next(v.len() as u64) as usize].clone())
        }
    }
}

/// A random day of a player's orders, as a player of `alliance`'s side
/// might give them; the caller keeps those that apply.
fn candidates(r: &CampaignDayRunner, alliance: bool, rng: &mut Lcg) -> Vec<PlayerCommand> {
    let w = r.world();
    let side = if alliance {
        Faction::Alliance
    } else {
        Faction::Empire
    };
    let systems: Vec<_> = w.systems.iter().collect();
    let all_ids: Vec<DatId> = systems.iter().map(|(_, s)| s.dat_id).collect();
    let own: Vec<_> = systems
        .iter()
        .filter(|(_, s)| s.control == ControlKind::Controlled(side))
        .collect();
    let own_ids: Vec<DatId> = own.iter().map(|(_, s)| s.dat_id).collect();
    let fleets: Vec<_> = w
        .fleets
        .iter()
        .filter(|(_, f)| f.is_alliance == alliance)
        .collect();
    let chars: Vec<_> = w
        .characters
        .iter()
        .filter(|(_, c)| {
            (if alliance { c.is_alliance } else { c.is_empire }) && !c.on_mission && !c.is_captive
        })
        .map(|(_, c)| c.dat_id)
        .collect();
    let mut out = Vec::new();
    for _ in 0..1 + rng.next(4) {
        let cmd = match rng.next(12) {
            0 | 1 => {
                let Some((key, _)) = rng.pick(&fleets) else {
                    continue;
                };
                // Mostly near: any system.
                let Some(destination) = rng.pick(&all_ids) else {
                    continue;
                };
                PlayerCommand::DispatchFleet {
                    fleet: w.fleet_serial(key),
                    destination,
                    troops: Vec::new(),
                }
            }
            2 => {
                let Some(system) = rng.pick(&own_ids) else {
                    continue;
                };
                let classes: Vec<DatId> = w
                    .capital_ship_classes
                    .values()
                    .filter(|c| if alliance { c.is_alliance } else { c.is_empire })
                    .map(|c| c.dat_id)
                    .collect();
                let Some(class) = rng.pick(&classes) else {
                    continue;
                };
                PlayerCommand::BuildProduction {
                    system,
                    area: ProductionArea::Shipyard,
                    kind: BuildId::CapitalShip(class),
                    count: 1,
                }
            }
            3 => {
                let Some(system) = rng.pick(&own_ids) else {
                    continue;
                };
                let mut classes: Vec<DatId> = w.troop_classes.keys().copied().collect();
                classes.sort_by_key(|c| c.0);
                let Some(class) = rng.pick(&classes) else {
                    continue;
                };
                PlayerCommand::BuildProduction {
                    system,
                    area: ProductionArea::TrainingFacility,
                    kind: BuildId::Troop(class),
                    count: 1,
                }
            }
            4 => {
                let Some(system) = rng.pick(&own_ids) else {
                    continue;
                };
                let mut classes: Vec<DatId> = w
                    .buildable_classes
                    .iter()
                    .filter(|(_, c)| if alliance { c.is_alliance } else { c.is_empire })
                    .map(|(id, _)| *id)
                    .collect();
                classes.sort_by_key(|c| c.0);
                let Some(class) = rng.pick(&classes) else {
                    continue;
                };
                let kind = match rng.next(3) {
                    0 => BuildId::DefenseFacility {
                        class,
                        is_alliance: alliance,
                    },
                    1 => BuildId::ManufacturingFacility {
                        class,
                        is_alliance: alliance,
                    },
                    _ => BuildId::ProductionFacility {
                        class,
                        is_alliance: alliance,
                    },
                };
                PlayerCommand::BuildProduction {
                    system,
                    area: ProductionArea::ConstructionYard,
                    kind,
                    count: 1,
                }
            }
            5 | 6 => {
                let Some(c) = rng.pick(&chars) else { continue };
                let kinds = [
                    MissionKind::Diplomacy,
                    MissionKind::Recruitment,
                    MissionKind::Espionage,
                    MissionKind::InciteUprising,
                    MissionKind::Sabotage,
                    MissionKind::Assassination,
                    MissionKind::Abduction,
                    MissionKind::Rescue,
                ];
                let kind = rng.pick(&kinds).unwrap();
                let Some(target) = rng.pick(&all_ids) else {
                    continue;
                };
                PlayerCommand::DispatchMission {
                    kind,
                    team: vec![MemberId::Character(c)],
                    decoys: Vec::new(),
                    target,
                    target_character: None,
                    target_object: None,
                }
            }
            7 => {
                let Some(c) = rng.pick(&chars) else { continue };
                let Some(system) = rng.pick(&own_ids) else {
                    continue;
                };
                PlayerCommand::MoveMembers {
                    members: vec![MemberId::Character(c)],
                    system,
                    fleet: None,
                }
            }
            9 | 10 => {
                // Own fleets at a system not the side's: assault or bombard.
                let at: Vec<_> = fleets
                    .iter()
                    .filter(|(_, f)| w.systems[f.location].control != ControlKind::Controlled(side))
                    .collect();
                let Some((key, f)) = rng.pick(&at) else {
                    continue;
                };
                let system = w.systems[f.location].dat_id;
                let ids = vec![w.fleet_serial(*key)];
                if rng.next(2) == 0 {
                    PlayerCommand::OrderAssault {
                        fleets: ids,
                        system,
                    }
                } else {
                    PlayerCommand::OrderBombardment {
                        fleets: ids,
                        system,
                        kind: rng.next(3) as u32,
                    }
                }
            }
            11 => {
                // Two own fleets in one system join.
                let Some((key, f)) = rng.pick(&fleets) else {
                    continue;
                };
                let Some(&other) = w.systems[f.location]
                    .fleets
                    .iter()
                    .find(|&&o| o != key && w.fleets[o].is_alliance == alliance)
                else {
                    continue;
                };
                PlayerCommand::JoinFleet {
                    mover: rebellion_data::player_command::MoverId::Fleet(w.fleet_serial(key)),
                    target: w.fleet_serial(other),
                }
            }
            _ => {
                // A regiment on an own planet moved to another own planet
                // or onto an own fleet there.
                let Some((_, s)) = rng.pick(&own) else {
                    continue;
                };
                let Some(&troop) = s.ground_units.first() else {
                    continue;
                };
                let Some(id) = w.object_views.regiment_id(troop) else {
                    continue;
                };
                let target = match s
                    .fleets
                    .iter()
                    .find(|&&f| w.fleets[f].is_alliance == alliance)
                {
                    Some(&f) if rng.next(2) == 0 => PlaceId::Fleet(w.fleet_serial(f)),
                    _ => {
                        let Some(to) = rng.pick(&own_ids) else {
                            continue;
                        };
                        PlaceId::System(to)
                    }
                };
                PlayerCommand::MoveRegiment { troop: id, target }
            }
        };
        out.push(cmd);
    }
    out
}

#[test]
#[ignore = "requires original data/base DAT files"]
fn a_player_s_campaign_saved_every_day_ends_as_one_never_saved() {
    // The player's side gives random orders after a random number of the
    // day's AI passes (kept when a copy of the game applies them) and
    // answers each battle it takes; the other side is the AI. The second
    // game is saved after its orders, often within the day, and loaded.
    const DAYS: u64 = 300;
    for seed in [1, 2] {
        let mut straight = one_side_played(seed);
        let mut reloaded = one_side_played(seed);
        let alliance = straight.state().player_is_alliance;
        let actor = if alliance {
            ReplayActor::Alliance
        } else {
            ReplayActor::Empire
        };
        let saves = tempfile::tempdir().expect("temporary save directory");
        let mut rng = Lcg(seed ^ 0x7a11);
        let mut kept = 0;
        while straight.tick() < DAYS {
            let tick = straight.tick() + 1;
            let all: Vec<(u64, DatId)> = straight
                .world()
                .systems
                .values()
                .map(|s| (tick, s.dat_id))
                .collect();
            let mut probe = CampaignDayRunner::new(straight.state());
            probe.take_battles(&all);
            probe.run_day_with_orders(&[], Some(0)).expect("probe day");
            let mut orders: Vec<(u32, ReplayActor, ReplayCommand)> = Vec::new();
            let mut take = Vec::new();
            if let Some(battle) = probe.pending_battle() {
                let system = probe.world().systems[battle.system].dat_id;
                let answer = ReplayCommand::PlayerBattle {
                    system,
                    retreat: rng.next(3) == 0,
                };
                if probe.apply_as(actor, &answer).is_ok() {
                    take.push((tick, system));
                    orders.push((0, actor, answer));
                }
            }
            let at = rng.next(u64::from(probe.ai_day().passes) + 1) as u32;
            if take.is_empty() || at > 0 {
                probe = CampaignDayRunner::new(straight.state());
                probe.take_battles(&take);
                probe
                    .run_day_with_orders(&orders, Some(at))
                    .expect("probe day");
            }
            for cmd in candidates(&probe, alliance, &mut rng) {
                let command = ReplayCommand::Player { command: cmd };
                if probe.apply_as(actor, &command).is_ok() {
                    kept += 1;
                    orders.push((at, actor, command));
                }
            }
            let stop = at + rng.next(16) as u32;
            straight.take_battles(&take);
            reloaded.take_battles(&take);
            straight.run_day_with_orders(&orders, None).expect("day");
            reloaded
                .run_day_with_orders(&orders, Some(stop))
                .expect("day");
            save_slot(saves.path(), 0, "player", &reloaded.state(), &[]).expect("save");
            let (_, state) = load_slot(saves.path(), 0).expect("load");
            reloaded = CampaignDayRunner::new(state);
            reloaded.finish_day();
            assert_eq!(
                straight.fingerprint().expect("fingerprint"),
                reloaded.fingerprint().expect("fingerprint"),
                "seed {seed}: states differ on day {tick}, saved after {stop} passes"
            );
        }
        assert!(kept > 50, "seed {seed}: the player gave {kept} orders");
    }
}
