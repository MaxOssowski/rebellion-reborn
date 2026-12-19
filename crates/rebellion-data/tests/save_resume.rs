//! A campaign saved and loaded along the way plays on as the one that was
//! not: the save keeps every state the simulation reads.

use std::path::PathBuf;

use rebellion_core::tick::GameSpeed;
use rebellion_data::replay::{AiPassSchedule, CampaignDayRunner, ReplayCommand};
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
