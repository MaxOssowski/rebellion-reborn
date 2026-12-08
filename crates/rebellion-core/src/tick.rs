//! Frame-independent game clock and tick system.
//!
//! The tick is the fundamental unit of simulation time in Rebellion Reborn.
//! One tick equals one game-day at every speed. All simulation systems
//! (manufacturing, missions, AI, events) advance in whole ticks — never
//! fractional ones — so game state is fully deterministic given the same
//! sequence of tick counts.
//!
//! # Usage
//!
//! ```
//! use rebellion_core::tick::{GameClock, GameSpeed};
//!
//! let mut clock = GameClock::new();
//! clock.set_speed(GameSpeed::Medium);
//!
//! // Each frame, pass the real elapsed seconds.
//! let events = clock.advance(1.0 / 60.0);
//! // events.len() == number of ticks that elapsed this frame.
//! ```

/// The original Game Speed menu's choices, in menu order.
///
/// `FUN_0042d190` builds Pause, Very Slow, Slow, Medium, and Fast; the
/// original has no faster setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameSpeed {
    /// Simulation frozen. No ticks advance.
    Paused,
    VerySlow,
    Slow,
    Medium,
    Fast,
}

impl GameSpeed {
    /// Every speed in original menu order.
    pub const ALL: [Self; 5] = [
        Self::Paused,
        Self::VerySlow,
        Self::Slow,
        Self::Medium,
        Self::Fast,
    ];

    /// Rate value `FUN_00487eb0` sends in game message `0x280`.
    ///
    /// Paused has no rate; the original routes it through `FUN_0041d2f0`.
    #[must_use]
    pub const fn original_rate(self) -> Option<u16> {
        match self {
            Self::Paused => None,
            Self::VerySlow => Some(600),
            Self::Slow => Some(60),
            Self::Medium => Some(12),
            Self::Fast => Some(4),
        }
    }

    /// Sub-ticks per game-day, or `None` while paused: the rate plus one.
    ///
    /// `FUN_0051dea0`, the only writer of the day `+0x10`: a sub-tick
    /// raises the in-day count `+0x20` and sets `+0x24` once it reaches
    /// the rate `+0x1c`; the next sub-tick clears both and raises the day
    /// without counting, so the rollover is a sub-tick of its own. The
    /// rate is the larger of the sides' `+0xc4`; the computer's side keeps
    /// the 1 its constructor sets (`FUN_00533300`), so in a single-player
    /// game it is the player's speed.
    #[must_use]
    pub fn sub_ticks_per_day(self) -> Option<u16> {
        self.original_rate().map(|rate| rate + 1)
    }

    /// Real seconds per game-day, or `None` while paused: one quarter
    /// second a sub-tick ([`Self::sub_ticks_per_day`]). Fast 1.25 s,
    /// Medium 3.25 s, Slow 15.25 s, Very Slow 150.25 s.
    #[must_use]
    pub fn seconds_per_day(self) -> Option<f32> {
        self.sub_ticks_per_day()
            .map(|sub_ticks| f32::from(sub_ticks) * ORIGINAL_RATE_UNIT_SECONDS)
    }

    /// Next faster running speed; Fast and Paused are unchanged.
    #[must_use]
    pub const fn faster(self) -> Self {
        match self {
            Self::VerySlow => Self::Slow,
            Self::Slow => Self::Medium,
            Self::Medium | Self::Fast => Self::Fast,
            Self::Paused => Self::Paused,
        }
    }

    /// Next slower running speed; Very Slow and Paused are unchanged.
    #[must_use]
    pub const fn slower(self) -> Self {
        match self {
            Self::Fast => Self::Medium,
            Self::Medium => Self::Slow,
            Self::Slow | Self::VerySlow => Self::VerySlow,
            Self::Paused => Self::Paused,
        }
    }
}

/// Real seconds of one scheduler sub-tick.
///
/// A sub-tick runs once more than 0.25 s have passed since the last
/// (`FUN_00415e20`: `FUN_005fbbe0`, seconds from `timeGetTime` x 0.001 or
/// the performance counter, against the float 0.25 at `0x6588f0`;
/// `FUN_0041e390` resets it), and a day has the speed's rate plus one of
/// them ([`GameSpeed::sub_ticks_per_day`], `FUN_0051dea0`). A0 (Windows 10
/// VM, 2026-10-31) took about 1.26 s a day at Fast, 3.22 s at Medium and
/// 15 s at Slow; 300 sub-ticks of the advisor took 75.15 s (2026-11-15
/// audio), so a sub-tick is about 0.251 s.
pub const ORIGINAL_RATE_UNIT_SECONDS: f32 = 0.25;

/// A single completed game-day tick.
///
/// Currently a marker — future phases will carry a payload (manufacturing
/// completion, mission resolution, event triggers) so downstream systems
/// can process each day's outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickEvent {
    /// The tick counter value at the moment this day completed.
    pub tick: u64,
}

/// Frame-independent game clock that drives all simulation timing.
///
/// Accumulates the fraction of a game-day that elapsed real time covers at
/// the current speed. Each whole day emits a `TickEvent`; several can fire in
/// one `advance` call when `dt` is large. A speed change keeps the partial day.
///
/// # Determinism
///
/// Given the same sequence of `(speed, dt)` pairs, `advance` always
/// produces the same sequence of tick counts. The accumulator is purely
/// additive — no floating-point branching outside of the subtraction loop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameClock {
    /// Total game-days elapsed since the scenario started.
    pub tick: u64,
    /// Current simulation speed.
    pub speed: GameSpeed,
    /// Fraction of the current game-day already elapsed, in `[0, 1)`.
    accumulator: f32,
    /// Day the clock holds at after a pause, as `DAT_006b1218+0x10` does.
    /// The speed is kept, so resuming continues at it.
    stop_day: Option<u64>,
    /// Whole days a play-test command asked for and `advance` still owes.
    /// Never saved: a loaded game starts with none.
    #[serde(skip)]
    queued_days: u64,
    /// The scheduler's sub-tick count at the start of the current day
    /// (`FUN_0051dea0`: `+0xc` counts every sub-tick, and a day has the
    /// speed's rate plus one of them). [`Self::sub_tick`] adds the day's
    /// part.
    sub_tick: u64,
}

impl GameClock {
    /// Create a new clock, paused at day zero.
    #[must_use]
    pub fn new() -> Self {
        GameClock {
            tick: 0,
            speed: GameSpeed::Paused,
            accumulator: 0.0,
            stop_day: None,
            queued_days: 0,
            sub_tick: 0,
        }
    }

    /// The scheduler's sub-tick count (`FUN_004fcee0`: `+0xc`), which
    /// `FUN_0051dea0` raises once a sub-tick. A day has the speed's rate
    /// plus one ([`GameSpeed::sub_ticks_per_day`]); the current day adds
    /// the part of it already run.
    ///
    /// port: a day run Paused (a play-test day) counts Fast's 5.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the day's fraction is in [0, 1), so its sub-ticks fit the rate"
    )]
    pub fn sub_tick(&self) -> u64 {
        let part = self.speed.sub_ticks_per_day().map_or(0, |sub_ticks| {
            (self.accumulator * f32::from(sub_ticks)) as u64
        });
        self.sub_tick + part
    }

    /// The part of the current day already run, in `[0, 1)`: the AI's
    /// passes run as its sub-ticks begin (`crate::ai_schedule::AiDay::due`).
    #[must_use]
    pub const fn day_part(&self) -> f32 {
        self.accumulator
    }

    /// The sub-ticks of one day at the current speed
    /// ([`GameSpeed::sub_ticks_per_day`]); a play-test day counts Fast's.
    fn sub_ticks_per_day(&self) -> u64 {
        let fast = GameSpeed::Fast.sub_ticks_per_day();
        self.speed.sub_ticks_per_day().or(fast).map_or(0, u64::from)
    }

    /// Change the simulation speed. Takes effect on the next `advance` call.
    pub fn set_speed(&mut self, speed: GameSpeed) {
        self.speed = speed;
    }

    /// Pause as `FUN_0041d2f0` does: the current day finishes, then the clock
    /// holds until [`resume`](Self::resume).
    ///
    /// The stop only ever moves later (`FUN_0041e290`), so pausing twice in
    /// one day changes nothing. Returns whether a new stop was set. A clock
    /// already at [`GameSpeed::Paused`] has no day to finish.
    pub fn pause(&mut self) -> bool {
        let stop = self.tick + 1;
        if self.speed == GameSpeed::Paused || self.stop_day.is_some_and(|day| day >= stop) {
            return false;
        }
        self.stop_day = Some(stop);
        true
    }

    /// Lift a pause (`FUN_0041e2d0`); play continues at the kept speed.
    pub fn resume(&mut self) {
        self.stop_day = None;
    }

    /// Whether a pause is pending or holding.
    #[must_use]
    pub const fn pause_requested(&self) -> bool {
        self.stop_day.is_some()
    }

    /// Whether a pause holds the clock at its stop day: `FUN_0041dff0`
    /// phase 2 (`FUN_0041e300`) waits while the sub-tick is the stop, so
    /// phases 3 to 6 do not run. A pending pause still runs its day.
    #[must_use]
    pub fn holding(&self) -> bool {
        self.stop_day.is_some_and(|day| self.tick >= day)
    }

    /// Ask for `days` more game-days regardless of speed or pause.
    ///
    /// port: the command palette's "advance N ticks" play-test commands; the
    /// original has no such control. Each later [`advance`](Self::advance)
    /// call completes one queued day, so every day runs through the same
    /// simulation step as a day of normal play (F-012).
    pub fn queue_days(&mut self, days: u64) {
        self.queued_days = self.queued_days.saturating_add(days);
    }

    /// Days [`queue_days`](Self::queue_days) asked for that have not run yet.
    /// port: play-test tooling, as `queue_days` (F-012).
    #[must_use]
    pub const fn queued_days(&self) -> u64 {
        self.queued_days
    }

    /// Advance the clock by `dt` real seconds.
    ///
    /// Returns a `Vec<TickEvent>` — one entry per game-day that completed
    /// during this frame. The vec is empty when paused or when `dt` is
    /// too small to complete a tick. Each event carries the tick number
    /// at the moment that day resolved.
    ///
    /// # Notes
    ///
    /// - `dt` should be the real elapsed frame time (e.g. `macroquad::time::get_frame_time()`).
    /// - Negative or zero `dt` is a no-op.
    /// - A queued day ([`queue_days`](Self::queue_days)) completes first, one
    ///   per call, and that call spends no real time.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "Retain the existing simulation rounding, saturation and fixed-width arithmetic semantics."
    )]
    pub fn advance(&mut self, dt: f32) -> Vec<TickEvent> {
        if self.queued_days > 0 {
            self.queued_days -= 1;
            self.tick += 1;
            self.sub_tick += self.sub_ticks_per_day();
            return vec![TickEvent { tick: self.tick }];
        }
        let Some(seconds_per_day) = self.speed.seconds_per_day() else {
            return Vec::new();
        };
        if dt <= 0.0 || self.holding() {
            return Vec::new();
        }

        self.accumulator += dt / seconds_per_day;

        // How many full days completed this frame?
        let mut ticks_elapsed = self.accumulator.floor() as u64;

        if ticks_elapsed == 0 {
            return Vec::new();
        }

        // Consume whole days from the accumulator, holding at the stop day.
        match self.stop_day {
            Some(day) if self.tick + ticks_elapsed >= day => {
                ticks_elapsed = day - self.tick;
                self.accumulator = 0.0;
            }
            _ => self.accumulator -= ticks_elapsed as f32,
        }

        let events = (0..ticks_elapsed)
            .map(|i| {
                let tick_number = self.tick + i + 1;
                TickEvent { tick: tick_number }
            })
            .collect();

        self.tick += ticks_elapsed;
        self.sub_tick += ticks_elapsed * self.sub_ticks_per_day();

        events
    }
}

impl Default for GameClock {
    fn default() -> Self {
        Self::new()
    }
}

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() < 1e-4
    }

    #[test]
    fn a_day_lasts_one_sub_tick_more_than_the_speeds_rate() {
        // FUN_0051dea0, the only writer of the day +0x10, run once each
        // 0.25 s by FUN_0041e390: a sub-tick raises the in-day count +0x20
        // and sets +0x24 once it reaches the rate +0x1c; the next sub-tick
        // clears both and raises the day without counting. So a day has
        // rate + 1 sub-ticks. A0 speed-timing (ghidra/notes/
        // game-speed-timing.md): 1.26 s Fast, 3.22 s Medium, ~15 s Slow.
        let seconds = GameSpeed::ALL.map(GameSpeed::seconds_per_day);
        assert_eq!(
            seconds,
            [None, Some(150.25), Some(15.25), Some(3.25), Some(1.25)]
        );
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Fast);
        // The rate's four sub-ticks leave the day standing.
        assert!(clock.advance(1.01).is_empty());
        assert_eq!(clock.sub_tick(), 4);
        // The fifth raises it.
        assert_eq!(clock.advance(0.25), vec![TickEvent { tick: 1 }]);
        assert_eq!(clock.sub_tick(), 5);
    }

    #[test]
    fn the_sub_tick_count_runs_at_the_speeds_rate_within_and_across_days() {
        // FUN_0051dea0: +0xc rises once a sub-tick; a day has the speed's
        // rate (side +0xc4) plus one of them: 13 Medium, 5 Fast.
        let mut clock = GameClock::new();
        assert_eq!(clock.sub_tick(), 0);
        clock.set_speed(GameSpeed::Medium);
        let half_day = GameSpeed::Medium.seconds_per_day().unwrap() / 2.0;
        assert!(clock.advance(half_day).is_empty());
        assert_eq!(clock.sub_tick(), 6);
        assert_eq!(clock.advance(half_day * 2.0).len(), 1);
        assert_eq!(clock.sub_tick(), 19);
        clock.set_speed(GameSpeed::Fast);
        let fast_day = GameSpeed::Fast.seconds_per_day().unwrap();
        assert_eq!(clock.advance(fast_day * 1.01).len(), 1);
        assert_eq!(clock.sub_tick(), 13 + 5 + 2);
        // A play-test day counts 5.
        clock.set_speed(GameSpeed::Paused);
        clock.queue_days(1);
        assert_eq!(clock.advance(0.0).len(), 1);
        assert_eq!(clock.sub_tick(), 23);
    }

    #[test]
    fn a_pause_holds_only_once_its_day_has_finished() {
        // FUN_0041e300: phase 2 waits only at the stop (FUN_0041e290).
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Medium);
        assert!(!clock.holding());
        assert!(clock.pause());
        assert!(!clock.holding());
        assert_eq!(clock.advance(3.25), vec![TickEvent { tick: 1 }]);
        assert!(clock.holding());
        clock.resume();
        assert!(!clock.holding());
    }

    #[test]
    fn pause_finishes_the_current_day_then_holds() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Medium);
        assert!(clock.advance(1.5).is_empty());
        assert!(clock.pause());
        // The half-finished day completes; the next never starts.
        assert_eq!(clock.advance(1.75), vec![TickEvent { tick: 1 }]);
        assert!(clock.advance(10.0).is_empty());
        assert_eq!(clock.tick, 1);
        assert_eq!(clock.speed, GameSpeed::Medium);

        clock.resume();
        assert!(!clock.pause_requested());
        assert!(clock.advance(3.0).is_empty());
        assert_eq!(clock.advance(0.5), vec![TickEvent { tick: 2 }]);
    }

    #[test]
    fn a_large_frame_stops_at_the_pause_day() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Fast);
        clock.pause();
        assert_eq!(clock.advance(4.0), vec![TickEvent { tick: 1 }]);
        assert_eq!(clock.tick, 1);
    }

    #[test]
    fn pausing_again_never_moves_the_stop() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Slow);
        assert!(clock.pause());
        assert!(!clock.pause());
        // A speed change keeps the stop, as `FUN_00487eb0` does.
        clock.set_speed(GameSpeed::Fast);
        assert!(clock.pause_requested());
        clock.advance(10.0);
        assert_eq!(clock.tick, 1);
    }

    #[test]
    fn a_pause_later_in_the_game_stops_one_day_ahead() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Fast);
        clock.advance(4.0);
        assert_eq!(clock.tick, 3);
        clock.pause();
        assert_eq!(clock.advance(10.0), vec![TickEvent { tick: 4 }]);
        assert_eq!(clock.tick, 4);
    }

    #[test]
    fn negative_time_neither_ticks_nor_delays_the_next_day() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Medium);
        assert!(clock.advance(-5.0).is_empty());
        assert!(clock.advance(0.0).is_empty());
        assert_eq!(clock.advance(3.25), vec![TickEvent { tick: 1 }]);
    }

    #[test]
    fn a_clock_at_paused_speed_has_nothing_to_stop() {
        let mut clock = GameClock::new();
        assert!(!clock.pause());
        assert!(!clock.pause_requested());
    }

    #[test]
    fn queued_days_run_one_per_call_even_while_paused() {
        let mut clock = GameClock::new();
        // The clock starts at Paused speed; real time alone never ticks it.
        clock.queue_days(3);
        assert_eq!(clock.tick, 0, "queueing runs no day by itself");
        assert_eq!(clock.advance(0.0), vec![TickEvent { tick: 1 }]);
        assert_eq!(clock.advance(100.0), vec![TickEvent { tick: 2 }]);
        assert_eq!(clock.queued_days(), 1);
        assert_eq!(clock.advance(-1.0), vec![TickEvent { tick: 3 }]);
        assert!(clock.advance(100.0).is_empty());
        assert_eq!(clock.tick, 3);
    }

    #[test]
    fn a_queued_day_spends_no_real_time_and_passes_a_pause() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Medium);
        assert!(clock.advance(1.5).is_empty());
        clock.pause();
        clock.queue_days(2);
        clock.queue_days(u64::MAX);
        assert_eq!(clock.queued_days(), u64::MAX, "the queue saturates");
        // Half a day was banked; the queued days leave it alone.
        assert_eq!(clock.advance(1.5), vec![TickEvent { tick: 1 }]);
        assert_eq!(clock.advance(1.5), vec![TickEvent { tick: 2 }]);
        assert_eq!(clock.tick, 2);
    }

    #[test]
    fn queued_days_are_not_saved() {
        let mut clock = GameClock::new();
        clock.queue_days(5);
        let saved = serde_json::to_string(&clock).unwrap();
        assert!(!saved.contains("queued_days"));
        let loaded: GameClock = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.queued_days(), 0);
    }

    #[test]
    fn paused_emits_no_ticks() {
        let mut clock = GameClock::new();
        // clock starts Paused
        let events = clock.advance(10.0);
        assert!(events.is_empty());
        assert_eq!(clock.tick, 0);
    }

    #[test]
    fn speeds_follow_recovered_menu_order_and_rates() {
        assert_eq!(
            GameSpeed::ALL.map(GameSpeed::original_rate),
            [None, Some(600), Some(60), Some(12), Some(4)]
        );
        let seconds = GameSpeed::ALL.map(GameSpeed::seconds_per_day);
        assert!(seconds[0].is_none());
        // Quarter-second sub-ticks (FUN_00415e20), rate + 1 a day
        // (FUN_0051dea0).
        for (actual, expected) in seconds[1..].iter().zip([150.25, 15.25, 3.25, 1.25]) {
            assert!(close(actual.unwrap(), expected));
        }
    }

    #[test]
    fn medium_speed_one_tick_per_day_length() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Medium);

        // Just under a full day — no event yet.
        let events = clock.advance(3.24);
        assert!(events.is_empty());
        assert_eq!(clock.tick, 0);

        // Push over the threshold.
        let events = clock.advance(0.02);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].tick, 1);
        assert_eq!(clock.tick, 1);
    }

    #[test]
    fn fast_speed_completes_five_days_in_six_and_a_quarter_seconds() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Fast);

        assert_eq!(clock.advance(6.24).len(), 4);
        assert_eq!(clock.advance(0.02).len(), 1);
        assert_eq!(clock.tick, 5);
    }

    #[test]
    fn very_slow_speed_needs_two_and_a_half_minutes_per_day() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::VerySlow);

        assert!(clock.advance(150.1).is_empty());
        assert_eq!(clock.advance(0.2).len(), 1);
    }

    #[test]
    fn tick_events_carry_correct_numbers() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Fast);

        // 7.51 s at 1.25 s/day = 6 days.
        let events = clock.advance(7.51);
        assert_eq!(events.len(), 6);
        for (i, event) in events.iter().enumerate() {
            assert_eq!(event.tick, (i + 1) as u64);
        }
    }

    #[test]
    fn accumulator_carries_remainder() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Slow);

        // 9 s of a 15.25 s day — no tick yet.
        assert!(clock.advance(9.0).is_empty());

        // 18 s total — one tick fires, 2.75 s remains.
        assert_eq!(clock.advance(9.0).len(), 1);
        assert_eq!(clock.tick, 1);

        // 11.75 s of the next day — no tick yet.
        assert!(clock.advance(9.0).is_empty());
        assert_eq!(clock.tick, 1);
    }

    #[test]
    fn speed_change_keeps_partial_day() {
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Slow);
        clock.advance(7.625); // half of a 15.25 s day

        clock.set_speed(GameSpeed::Fast);
        // 0.63 s at 1.25 s/day adds just over half a day.
        let events = clock.advance(0.63);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn stepping_clamps_at_running_extremes_and_leaves_pause() {
        assert_eq!(GameSpeed::VerySlow.faster(), GameSpeed::Slow);
        assert_eq!(GameSpeed::Fast.faster(), GameSpeed::Fast);
        assert_eq!(GameSpeed::Fast.slower(), GameSpeed::Medium);
        assert_eq!(GameSpeed::VerySlow.slower(), GameSpeed::VerySlow);
        assert_eq!(GameSpeed::Paused.faster(), GameSpeed::Paused);
        assert_eq!(GameSpeed::Paused.slower(), GameSpeed::Paused);
    }
}
