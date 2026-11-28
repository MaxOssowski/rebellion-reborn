//! The app's session as a replay: the state it started from and the
//! player's commands, each with its day and its place in the day
//! (`docs/plans/2026-11-24-player-orders-in-replay.md`, stage 2).
//!
//! The app gives an order in its frame step, between the day's AI passes
//! (sub-ticks), or between days; a speed change sets how many passes the
//! next day has. [`SessionLog::replay`] runs the same days with the app's
//! spread passes and puts each command back at its place, so the result
//! can be compared with the app's own state.
//!
//! port: the session log is the port's own tool; nothing in the original
//! keeps one.

use serde::{Deserialize, Serialize};

use crate::player_command::{CommandIdError, PlayerCommand};
use crate::replay::{CampaignDayRunner, ReplayActor, ReplayCommand};
use crate::save::SaveState;

/// Where in the game's time a command was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OrderMoment {
    /// After the day closed, before the next begins.
    BetweenDays,
    /// During an open day, after this many of its AI passes.
    InDay { passes_done: u32 },
}

/// One recorded command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionEntry {
    pub tick: u64,
    pub moment: OrderMoment,
    pub actor: ReplayActor,
    pub command: ReplayCommand,
}

/// The session since the last new game or load.
#[derive(Debug, Clone, Default)]
pub struct SessionLog {
    start: Option<SaveState>,
    entries: Vec<SessionEntry>,
    unrecorded: u32,
    /// Days the app began together (a frame whose clock completed more
    /// than one, such as a background tab's long frame): the first and how
    /// many.
    together: Vec<(u64, u64)>,
}

impl SessionLog {
    /// Start over from `start` (a new game or a loaded save, between days).
    pub fn restart(&mut self, start: SaveState) {
        self.start = Some(start);
        self.entries.clear();
        self.unrecorded = 0;
        self.together.clear();
    }

    /// Note that the app began `count` days from `first` together.
    pub fn record_days_together(&mut self, first: u64, count: u64) {
        if self.start.is_some() && count > 1 {
            self.together.push((first, count));
        }
    }

    /// Forget the session until the next [`Self::restart`]: orders given
    /// meanwhile are not kept.
    pub fn clear(&mut self) {
        self.start = None;
        self.entries.clear();
        self.unrecorded = 0;
        self.together.clear();
    }

    /// Count an order the log cannot keep (one the replay has no command
    /// for yet, such as a bombardment or an assault).
    pub fn mark_unrecorded(&mut self) {
        if self.start.is_some() {
            self.unrecorded += 1;
        }
    }

    /// Record a player's order, or count it as unrecorded when one of its
    /// objects had no stable id.
    pub fn record_order(
        &mut self,
        tick: u64,
        moment: OrderMoment,
        is_alliance: bool,
        command: Result<PlayerCommand, CommandIdError>,
    ) {
        if self.start.is_none() {
            return;
        }
        match command {
            Ok(command) => self.entries.push(SessionEntry {
                tick,
                moment,
                actor: side(is_alliance),
                command: ReplayCommand::Player { command },
            }),
            Err(_) => self.unrecorded += 1,
        }
    }

    /// Record a game-speed change by the player.
    pub fn record_speed(
        &mut self,
        tick: u64,
        moment: OrderMoment,
        is_alliance: bool,
        speed: rebellion_core::tick::GameSpeed,
    ) {
        if self.start.is_none() {
            return;
        }
        self.entries.push(SessionEntry {
            tick,
            moment,
            actor: side(is_alliance),
            command: ReplayCommand::SetSpeed { speed },
        });
    }

    #[must_use]
    pub fn entries(&self) -> &[SessionEntry] {
        &self.entries
    }

    /// Orders given whose objects had no stable id, so the log misses them.
    #[must_use]
    pub fn unrecorded(&self) -> u32 {
        self.unrecorded
    }

    #[must_use]
    pub fn has_start(&self) -> bool {
        self.start.is_some()
    }

    /// Run the session again up to `end_tick` and `end_moment`: every day
    /// with the app's spread passes, each command at its place.
    ///
    /// # Errors
    /// No start, or a command that does not apply.
    pub fn replay(&self, end_tick: u64, end_moment: OrderMoment) -> anyhow::Result<CampaignDayRunner> {
        let start = self
            .start
            .clone()
            .ok_or_else(|| anyhow::anyhow!("the session has no start"))?;
        let mut runner = CampaignDayRunner::new(start);
        let between = |runner: &mut CampaignDayRunner, tick: u64| -> anyhow::Result<()> {
            for entry in self
                .entries
                .iter()
                .filter(|e| e.tick == tick && e.moment == OrderMoment::BetweenDays)
            {
                runner.apply_as(entry.actor, &entry.command)?;
            }
            Ok(())
        };
        let first = runner.tick();
        between(&mut runner, first)?;
        let mut day = first + 1;
        while day <= end_tick {
            // A group the app began together, or one day.
            let count = self
                .together
                .iter()
                .find(|&&(start, _)| start == day)
                .map_or(1, |&(_, count)| count);
            let last = day + count - 1;
            let orders: Vec<(u32, ReplayActor, ReplayCommand)> = self
                .entries
                .iter()
                .filter(|e| e.tick == last)
                .filter_map(|e| match e.moment {
                    OrderMoment::InDay { passes_done } => {
                        Some((passes_done, e.actor, e.command.clone()))
                    }
                    OrderMoment::BetweenDays => None,
                })
                .collect();
            let stop = match end_moment {
                OrderMoment::InDay { passes_done } if last == end_tick => Some(passes_done),
                _ => None,
            };
            runner.run_days_with_orders(count, &orders, stop)?;
            if stop.is_none() {
                between(&mut runner, last)?;
            }
            day = last + 1;
        }
        Ok(runner)
    }
}

/// The parts of the app's state a session replay does not run, left out
/// when [`session_differences`] compares: the frame clock's position
/// (`accumulator`, and the sub-tick count only the advisor and the agent's
/// advice read), an open day's rolls (drawn from `sim_rng`, which is
/// compared), and the agent's advice and advisor schedule, which windows
/// the player opens drive (`main.rs`, "Advisor animation timer").
/// port: the session log is the port's own tool.
pub const SESSION_UNCOMPARED: [&str; 5] = [
    "/clock/accumulator",
    "/clock/sub_tick",
    "/day_rolls",
    "/player_agent/advice_list",
    "/player_agent/advisor_last_day",
];

/// Where a session's replay differs from the game, as JSON paths into
/// their save form, at most `limit` of them in field order, leaving out
/// [`SESSION_UNCOMPARED`]. Empty when the replay reaches the game's state.
///
/// # Errors
/// A state that cannot be encoded.
pub fn session_differences(
    replayed: &SaveState,
    game: &SaveState,
    limit: usize,
) -> anyhow::Result<Vec<String>> {
    let mut replayed = serde_json::to_value(replayed)?;
    let mut game = serde_json::to_value(game)?;
    for path in SESSION_UNCOMPARED {
        for value in [&mut replayed, &mut game] {
            if let Some(part) = value.pointer_mut(path) {
                *part = serde_json::Value::Null;
            }
        }
    }
    let mut found = Vec::new();
    differences(&replayed, &game, String::new(), limit, &mut found);
    Ok(found)
}

fn differences(
    a: &serde_json::Value,
    b: &serde_json::Value,
    path: String,
    limit: usize,
    found: &mut Vec<String>,
) {
    use serde_json::Value;
    if found.len() >= limit || a == b {
        return;
    }
    match (a, b) {
        (Value::Object(left), Value::Object(right)) => {
            let mut keys: Vec<&String> = left.keys().chain(right.keys()).collect();
            keys.sort();
            keys.dedup();
            for key in keys {
                let null = Value::Null;
                differences(
                    left.get(key).unwrap_or(&null),
                    right.get(key).unwrap_or(&null),
                    format!("{path}/{key}"),
                    limit,
                    found,
                );
            }
        }
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
            for (index, (x, y)) in left.iter().zip(right).enumerate() {
                differences(x, y, format!("{path}/{index}"), limit, found);
            }
        }
        _ => {
            let show = |value: &Value| {
                let text = value.to_string();
                if text.chars().count() > 60 {
                    format!("{}...", text.chars().take(60).collect::<String>())
                } else {
                    text
                }
            };
            found.push(format!("{path}: replay {} game {}", show(a), show(b)));
        }
    }
}

fn side(is_alliance: bool) -> ReplayActor {
    if is_alliance {
        ReplayActor::Alliance
    } else {
        ReplayActor::Empire
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_command::{after_order, dispatch_fleet, dispatch_fleet_command};
    use crate::simulation::{
        begin_simulation_day, close_simulation_day, run_ai_passes, NoPresentation, SliceRolls,
    };
    use rebellion_core::ids::{FleetKey, SystemKey};
    use rebellion_core::tick::GameSpeed;

    #[test]
    fn a_session_comparison_leaves_out_the_frame_clock_and_the_advice() {
        // What a live game had on day 2 at Slow (native session check,
        // 2026-11-28) that the replay does not run.
        let replayed = crate::save::tests::minimal_save_state();
        let mut game = serde_json::to_value(&replayed).unwrap();
        for (path, value) in [
            ("/clock/accumulator", serde_json::json!(0.248)),
            ("/clock/sub_tick", serde_json::json!(122)),
            ("/day_rolls", serde_json::json!([0.5, 0.25])),
            (
                "/player_agent/advice_list/flags",
                serde_json::json!(268_435_456),
            ),
            (
                "/player_agent/advisor_last_day",
                serde_json::json!([0, 0, 7]),
            ),
        ] {
            *game.pointer_mut(path).unwrap() = value;
        }
        let game: SaveState = serde_json::from_value(game).unwrap();
        assert_eq!(
            session_differences(&replayed, &game, 8).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_differences_name_an_array_element_and_shorten_long_values() {
        let found = |a: serde_json::Value, b: serde_json::Value| {
            let mut found = Vec::new();
            differences(&a, &b, String::new(), 8, &mut found);
            found
        };
        // Arrays of one length part at the element.
        assert_eq!(
            found(
                serde_json::json!({"x": [1, 2, 3]}),
                serde_json::json!({"x": [1, 5, 3]})
            ),
            vec!["/x/1: replay 2 game 5".to_string()]
        );
        // Arrays of different lengths part as a whole.
        assert_eq!(
            found(
                serde_json::json!({"x": [1]}),
                serde_json::json!({"x": [1, 2]})
            ),
            vec!["/x: replay [1] game [1,2]".to_string()]
        );
        // A value of 60 characters shows whole; one longer is cut there.
        let sixty = "a".repeat(58);
        let long = "b".repeat(59);
        assert_eq!(
            found(serde_json::json!(sixty), serde_json::json!(long)),
            vec![format!(": replay \"{sixty}\" game \"{}...", "b".repeat(59))]
        );
    }

    #[test]
    fn a_session_comparison_names_a_simulation_difference() {
        let replayed = crate::save::tests::minimal_save_state();
        let mut game = replayed.clone();
        game.clock.tick += 1;
        assert_eq!(
            session_differences(&replayed, &game, 8).unwrap(),
            vec![format!(
                "/clock/tick: replay {} game {}",
                replayed.clock.tick, game.clock.tick
            )]
        );
    }

    fn seed42() -> SaveState {
        let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/base");
        let world = crate::load_game_data_with_options(
            &data,
            &crate::replay_fixture::seed42_seed_options(),
        )
        .expect("load original campaign data");
        crate::replay_fixture::seed42_initial_state(world).unwrap()
    }

    #[test]
    #[ignore = "requires original data/base DAT files"]
    fn the_log_keeps_orders_only_with_a_start() {
        let mut log = SessionLog::default();
        assert!(!log.has_start());
        log.record_speed(0, OrderMoment::BetweenDays, true, GameSpeed::Fast);
        log.record_order(0, OrderMoment::BetweenDays, true, Err(CommandIdError::Unnamed));
        log.mark_unrecorded();
        assert!(log.entries().is_empty());
        assert_eq!(log.unrecorded(), 0);
        assert!(log.replay(0, OrderMoment::BetweenDays).is_err(), "no start");

        log.restart(seed42());
        assert!(log.has_start());
        log.record_speed(0, OrderMoment::BetweenDays, false, GameSpeed::Fast);
        log.record_order(0, OrderMoment::BetweenDays, true, Err(CommandIdError::Unnamed));
        log.mark_unrecorded();
        log.mark_unrecorded();
        assert_eq!(
            log.entries(),
            &[SessionEntry {
                tick: 0,
                moment: OrderMoment::BetweenDays,
                actor: ReplayActor::Empire,
                command: ReplayCommand::SetSpeed { speed: GameSpeed::Fast },
            }]
        );
        assert_eq!(log.unrecorded(), 3);
        log.clear();
        assert!(!log.has_start());
        assert!(log.entries().is_empty());
        assert_eq!(log.unrecorded(), 0);
    }

    /// An "app" run without presentation: spread passes, a fleet move
    /// given after `pass` passes of day `day` (or after it closed when
    /// `pass` is `None`), logged with its moment.
    fn run_with_order(initial: &SaveState, days: u64, day: u64, pass: Option<u32>) -> (u64, SessionLog) {
        let mut log = SessionLog::default();
        log.restart(initial.clone());
        log.record_speed(initial.clock.tick, OrderMoment::BetweenDays, true, GameSpeed::Medium);
        let mut fleets: Vec<FleetKey> = initial
            .world
            .fleets
            .iter()
            .filter(|(_, f)| f.is_alliance && f.ship_count() > 0)
            .map(|(k, _)| k)
            .collect();
        fleets.sort_by_key(|&f| initial.world.fleet_serial(f));
        let mut systems: Vec<(u32, SystemKey)> =
            initial.world.systems.iter().map(|(k, s)| (s.dat_id.0, k)).collect();
        systems.sort_unstable();
        let mut today = 0u64;
        let fingerprint = crate::replay::drive_days(
            initial.clone(),
            GameSpeed::Medium,
            false,
            days,
            &mut |world, sim, ticks, rolls| {
                today += 1;
                let mut order = |world: &mut rebellion_core::world::GameWorld,
                                 sim: &mut crate::simulation::SimulationStates,
                                 moment| {
                    let (fleet, to) = fleets
                        .iter()
                        .flat_map(|&f| systems.iter().map(move |&(_, s)| (f, s)))
                        .find(|&(f, s)| {
                            rebellion_core::movement::validate_fleet_dispatch(&sim.movement, world, f, s, true)
                                .is_ok()
                        })
                        .unwrap();
                    let command = dispatch_fleet_command(world, fleet, to, &[]);
                    dispatch_fleet(world, &mut sim.movement, &mut sim.troop_transport, fleet, to, &[], true)
                        .unwrap();
                    after_order(world, &sim.manufacturing, &sim.troop_transport);
                    log.record_order(sim.clock.tick, moment, true, command);
                };
                let mut integrator = crate::integrator::PerceptionIntegrator::new(ticks[0].tick, 0);
                begin_simulation_day(world, sim, ticks, rolls, &mut integrator);
                if today == day && pass == Some(0) {
                    order(world, sim, OrderMoment::InDay { passes_done: 0 });
                }
                for upto in 1..=sim.ai_day.passes {
                    run_ai_passes(world, sim, &mut integrator, &mut NoPresentation, upto);
                    if today == day && pass == Some(upto) {
                        order(world, sim, OrderMoment::InDay { passes_done: upto });
                    }
                }
                let cursor = sim.ai_day.roll_cursor as usize;
                close_simulation_day(world, sim, &mut SliceRolls::at(rolls, cursor), &mut integrator, &mut NoPresentation);
                if today == day && pass.is_none() {
                    order(world, sim, OrderMoment::BetweenDays);
                }
            },
        )
        .unwrap();
        (fingerprint.value, log)
    }

    #[test]
    #[ignore = "requires original data/base DAT files"]
    fn days_the_app_began_together_replay_together() {
        // A frame whose clock completed two days begins them at once with
        // one set of rolls (the app's frame step); the log keeps that, and
        // its replay is not two days apart.
        let initial = seed42();
        let mut log = SessionLog::default();
        log.restart(initial.clone());
        log.record_speed(0, OrderMoment::BetweenDays, true, GameSpeed::Medium);
        log.record_days_together(3, 2);
        log.record_days_together(7, 1);
        let together = log.replay(6, OrderMoment::BetweenDays).unwrap();
        assert_eq!(together.tick(), 6);

        let mut by_hand = CampaignDayRunner::new(initial.clone());
        by_hand
            .apply_as(ReplayActor::Alliance, &ReplayCommand::SetSpeed { speed: GameSpeed::Medium })
            .unwrap();
        by_hand.run_day_with_orders(&[], None).unwrap();
        by_hand.run_day_with_orders(&[], None).unwrap();
        by_hand.run_days_with_orders(2, &[], None).unwrap();
        assert_eq!(by_hand.tick(), 4);
        by_hand.run_day_with_orders(&[], None).unwrap();
        by_hand.run_day_with_orders(&[], None).unwrap();
        assert_eq!(together.fingerprint().unwrap(), by_hand.fingerprint().unwrap());

        let mut apart = SessionLog::default();
        apart.restart(initial);
        apart.record_speed(0, OrderMoment::BetweenDays, true, GameSpeed::Medium);
        let apart = apart.replay(6, OrderMoment::BetweenDays).unwrap();
        assert_ne!(together.fingerprint().unwrap(), apart.fingerprint().unwrap());
    }

    #[test]
    #[ignore = "requires original data/base DAT files"]
    fn a_replayed_session_puts_orders_at_their_moment() {
        let initial = seed42();
        let days = 6;
        for pass in [Some(0), Some(2), None] {
            let (app, log) = run_with_order(&initial, days, 2, pass);
            assert_eq!(log.entries().len(), 2);
            let replayed = log.replay(days, OrderMoment::BetweenDays).unwrap();
            assert_eq!(replayed.fingerprint().unwrap().value, app, "order at {pass:?}");
            assert_eq!(replayed.tick(), days);
        }
        // Stopped in the open last day, after its second pass.
        let (_, log) = run_with_order(&initial, days, 2, Some(2));
        let open = log.replay(days, OrderMoment::InDay { passes_done: 2 }).unwrap();
        let closed = log.replay(days, OrderMoment::BetweenDays).unwrap();
        assert_eq!(open.tick(), days);
        // Only the last day stops: the days before close as in the full run.
        let mut by_hand = log.replay(days - 1, OrderMoment::BetweenDays).unwrap();
        by_hand.run_day_with_orders(&[], Some(2)).unwrap();
        assert_eq!(open.fingerprint().unwrap(), by_hand.fingerprint().unwrap());
        assert_ne!(open.fingerprint().unwrap(), closed.fingerprint().unwrap(), "the day stays open");
    }
}
