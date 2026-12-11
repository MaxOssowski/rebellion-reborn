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
