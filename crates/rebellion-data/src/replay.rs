//! Versioned, platform-neutral replay artifacts.
//!
//! A replay identifies the exact simulation `.DAT` inputs, then records state-changing commands in one total order.
//! Native and WASM runners can therefore reject incompatible inputs before
//! comparing versioned save-state fingerprints at declared checkpoints.

use std::collections::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use anyhow::{bail, Context};
use rand::Rng;
use rebellion_core::ai::{AIState, AiFaction};
use rebellion_core::fog::FogState;
use rebellion_core::tick::{GameSpeed, TickEvent};
use rebellion_core::victory::VictorySystem;
use rebellion_core::world::GameWorld;
use serde::{Deserialize, Serialize};

use crate::save::{compute_state_fingerprint, SaveState, StateFingerprint};
use crate::simulation::{run_simulation_tick, SimulationStates};

/// Current JSON replay envelope version. Version 2 drops the tuning
/// configuration's fingerprint with the configuration itself.
pub const REPLAY_FORMAT_VERSION: u16 = 2;
/// Current canonical simulation-input manifest version.
pub const DATA_MANIFEST_VERSION: u16 = 1;
/// Random values reserved for every simulation tick in replay format v1.
pub const REPLAY_ROLLS_PER_TICK: u16 = 1024;
/// Defensive limit for one `advance_ticks` command.
pub const MAX_ADVANCE_TICKS_PER_COMMAND: u64 = 1_000_000;

const FINGERPRINT_ALGORITHM: &str = "fnv1a64";
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// JSON-safe representation of a versioned 64-bit fingerprint.
///
/// The hexadecimal string avoids the precision loss that JavaScript numbers
/// can introduce above `2^53`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentFingerprint {
    pub algorithm: String,
    pub version: u16,
    pub value: String,
}

impl ContentFingerprint {
    fn fnv1a(version: u16, value: u64) -> Self {
        Self {
            algorithm: FINGERPRINT_ALGORITHM.to_string(),
            version,
            value: format!("{value:016x}"),
        }
    }

    fn validate(&self, expected_version: u16, label: &str) -> anyhow::Result<()> {
        if self.algorithm != FINGERPRINT_ALGORITHM {
            bail!(
                "unsupported {label} fingerprint algorithm {:?}",
                self.algorithm
            );
        }
        if self.version != expected_version {
            bail!(
                "unsupported {label} fingerprint version {} (expected {})",
                self.version,
                expected_version
            );
        }
        if self.value.len() != 16
            || !self
                .value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            bail!("invalid {label} fingerprint value {:?}", self.value);
        }
        Ok(())
    }
}

/// Fingerprint and size of one canonical simulation input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataInputFingerprint {
    pub name: String,
    pub byte_length: u64,
    pub fingerprint: ContentFingerprint,
}

/// Canonical identity of every `.DAT` byte consumed by the simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationDataManifest {
    pub format_version: u16,
    pub total_bytes: u64,
    pub aggregate_fingerprint: ContentFingerprint,
    pub inputs: Vec<DataInputFingerprint>,
}

impl SimulationDataManifest {
    /// Reject unsupported, malformed, incomplete, or ambiguously ordered data.
    ///
    /// # Errors
    /// Returns an error if the manifest violates its schema, identity, ordering,
    /// or checkpoint consistency requirements.
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.format_version != DATA_MANIFEST_VERSION {
            bail!(
                "unsupported data-manifest version {} (expected {})",
                self.format_version,
                DATA_MANIFEST_VERSION
            );
        }
        if self.inputs.is_empty() {
            bail!("simulation data manifest contains no inputs");
        }
        self.aggregate_fingerprint
            .validate(DATA_MANIFEST_VERSION, "aggregate data")?;

        let mut previous_name: Option<&str> = None;
        let mut observed_total = 0_u64;
        for input in &self.inputs {
            validate_data_name(&input.name)?;
            if previous_name.is_some_and(|previous| previous >= input.name.as_str()) {
                bail!(
                    "simulation data inputs are not in unique canonical order at {}",
                    input.name
                );
            }
            previous_name = Some(&input.name);
            observed_total = observed_total
                .checked_add(input.byte_length)
                .context("simulation data byte count overflow")?;
            input
                .fingerprint
                .validate(DATA_MANIFEST_VERSION, &format!("data input {}", input.name))?;
        }
        if observed_total != self.total_bytes {
            bail!(
                "simulation data byte count mismatch: manifest {}, inputs {}",
                self.total_bytes,
                observed_total
            );
        }
        let observed_aggregate = aggregate_data_fingerprint(&self.inputs)?;
        if observed_aggregate != self.aggregate_fingerprint {
            bail!(
                "simulation data aggregate mismatch: manifest {}, inputs {}",
                self.aggregate_fingerprint.value,
                observed_aggregate.value
            );
        }
        Ok(())
    }
}

/// Identity responsible for a replayed command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayActor {
    Engine,
    Alliance,
    Empire,
}

/// State-changing commands supported by replay format v1.
///
/// These are the current headless/control commands. Gameplay orders will join
/// this enum when the app and playtest runner move behind one command boundary;
/// changes to existing command semantics require a replay format bump.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReplayCommand {
    AdvanceTicks {
        count: u64,
    },
    SetSpeed {
        speed: GameSpeed,
    },
    ToggleDualAi,
    RevealAllSystems,
    ForceVictoryCheck,
    /// A player's order, issued by the side's actor
    /// ([`crate::player_command`]).
    Player {
        command: crate::player_command::PlayerCommand,
    },
    /// The player's answer to the battle the day's close took at `system`
    /// for them: Simulate Results, or Retreat when `retreat`
    /// ([`crate::player_battle`]).
    PlayerBattle {
        system: rebellion_core::ids::DatId,
        retreat: bool,
    },
    /// The outcome of the battle the day's start took at `system`, which the
    /// player commanded (Take Command, [`crate::player_battle`]).
    PlayerTacticalBattle {
        system: rebellion_core::ids::DatId,
        outcome: crate::player_battle::TacticalOutcome,
    },
}

impl ReplayCommand {
    fn validate(&self, actor: ReplayActor) -> anyhow::Result<()> {
        if let Self::AdvanceTicks { count: 0 } = self {
            bail!("advance_ticks command count must be greater than zero");
        }
        if let Self::AdvanceTicks { count } = self {
            if *count > MAX_ADVANCE_TICKS_PER_COMMAND {
                bail!(
                    "advance_ticks command count {count} exceeds the format-v1 limit {MAX_ADVANCE_TICKS_PER_COMMAND}"
                );
            }
        }
        if matches!(
            self,
            Self::AdvanceTicks { .. }
                | Self::ToggleDualAi
                | Self::RevealAllSystems
                | Self::ForceVictoryCheck
        ) && actor != ReplayActor::Engine
        {
            bail!("engine control command cannot be issued by {actor:?}");
        }
        if matches!(
            self,
            Self::Player { .. } | Self::PlayerBattle { .. } | Self::PlayerTacticalBattle { .. }
        ) && actor == ReplayActor::Engine
        {
            bail!("a player order needs a side, not the engine");
        }
        Ok(())
    }
}

/// One command at a precise position in the replay's total order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayCommandRecord {
    /// Simulation tick immediately before the command is applied.
    pub tick: u64,
    /// Zero-based, gap-free global command sequence.
    pub sequence: u64,
    pub actor: ReplayActor,
    pub command: ReplayCommand,
}

/// Expected state after a declared prefix of the command stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayCheckpoint {
    pub tick: u64,
    /// Number of commands already applied at this checkpoint.
    pub command_count: u64,
    /// Display form emitted by `StateFingerprint`, such as `v1:0123abcd...`.
    pub state_fingerprint: String,
}

/// Complete replay identity and ordered command/checkpoint stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayManifest {
    pub format: String,
    pub format_version: u16,
    pub engine_version: String,
    pub seed: u64,
    pub rng: String,
    pub rolls_per_tick: u16,
    pub data: SimulationDataManifest,
    pub initial_state_fingerprint: String,
    pub commands: Vec<ReplayCommandRecord>,
    pub checkpoints: Vec<ReplayCheckpoint>,
}

impl ReplayManifest {
    ///
    /// # Errors
    /// Returns an error if initial manifest validation fails.
    pub fn new(
        engine_version: impl Into<String>,
        seed: u64,
        data: SimulationDataManifest,
        initial_state_fingerprint: StateFingerprint,
    ) -> anyhow::Result<Self> {
        let manifest = Self {
            format: "open-rebellion-replay".to_string(),
            format_version: REPLAY_FORMAT_VERSION,
            engine_version: engine_version.into(),
            seed,
            rng: "xoshiro256++/0.6".to_string(),
            rolls_per_tick: REPLAY_ROLLS_PER_TICK,
            data,
            initial_state_fingerprint: initial_state_fingerprint.to_string(),
            commands: Vec::new(),
            checkpoints: Vec::new(),
        };
        manifest.validate()?;
        Ok(manifest)
    }

    /// Append a command while assigning the only valid next sequence number.
    ///
    /// # Errors
    /// Returns an error for a tick before the replay start, invalid actor permissions,
    /// or a command that violates the required ordering.
    pub fn record_command(
        &mut self,
        tick: u64,
        actor: ReplayActor,
        command: ReplayCommand,
    ) -> anyhow::Result<u64> {
        if self
            .commands
            .last()
            .is_some_and(|previous| tick < previous.tick)
        {
            bail!("command tick {tick} precedes the previous command");
        }
        command.validate(actor)?;
        let sequence = u64::try_from(self.commands.len()).context("too many replay commands")?;
        self.commands.push(ReplayCommandRecord {
            tick,
            sequence,
            actor,
            command,
        });
        Ok(sequence)
    }

    /// Append a checkpoint after `command_count` commands have been applied.
    ///
    /// # Errors
    /// Returns an error for an invalid checkpoint position or ordering.
    pub fn record_checkpoint(
        &mut self,
        tick: u64,
        command_count: u64,
        state_fingerprint: StateFingerprint,
    ) -> anyhow::Result<()> {
        if command_count > self.commands.len() as u64 {
            bail!(
                "checkpoint references {} commands but stream contains {}",
                command_count,
                self.commands.len()
            );
        }
        let checkpoint = ReplayCheckpoint {
            tick,
            command_count,
            state_fingerprint: state_fingerprint.to_string(),
        };
        if self.checkpoints.last().is_some_and(|previous| {
            checkpoint.tick < previous.tick || checkpoint.command_count <= previous.command_count
        }) {
            bail!("checkpoint ticks must be monotonic and command counts strictly increasing");
        }
        validate_state_fingerprint(&checkpoint.state_fingerprint)?;
        self.checkpoints.push(checkpoint);
        Ok(())
    }

    /// Validate the full replay before execution or comparison.
    ///
    /// # Errors
    /// Returns an error if the manifest violates its schema, identity, ordering,
    /// or checkpoint consistency requirements.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Checkpoint counts are validated against the command list before indexing."
    )]
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.format != "open-rebellion-replay" {
            bail!("unsupported replay format {:?}", self.format);
        }
        if self.format_version != REPLAY_FORMAT_VERSION {
            bail!(
                "unsupported replay format version {} (expected {})",
                self.format_version,
                REPLAY_FORMAT_VERSION
            );
        }
        if self.engine_version.trim().is_empty() {
            bail!("replay engine version is empty");
        }
        if self.rng != "xoshiro256++/0.6" {
            bail!("unsupported replay RNG {:?}", self.rng);
        }
        if self.rolls_per_tick != REPLAY_ROLLS_PER_TICK {
            bail!(
                "unsupported replay roll budget {} (expected {})",
                self.rolls_per_tick,
                REPLAY_ROLLS_PER_TICK
            );
        }
        self.data.validate()?;
        validate_state_fingerprint(&self.initial_state_fingerprint)?;

        let mut previous_tick = 0_u64;
        for (index, record) in self.commands.iter().enumerate() {
            let expected_sequence = index as u64;
            if record.sequence != expected_sequence {
                bail!(
                    "replay command sequence is not gap-free: expected {}, found {}",
                    expected_sequence,
                    record.sequence
                );
            }
            if index > 0 && record.tick < previous_tick {
                bail!("replay command ticks are not monotonic at sequence {index}");
            }
            record.command.validate(record.actor)?;
            previous_tick = record.tick;
        }

        let mut previous_position: Option<(u64, u64)> = None;
        for checkpoint in &self.checkpoints {
            if checkpoint.command_count > self.commands.len() as u64 {
                bail!(
                    "checkpoint references {} commands but stream contains {}",
                    checkpoint.command_count,
                    self.commands.len()
                );
            }
            let position = (checkpoint.tick, checkpoint.command_count);
            if previous_position
                .is_some_and(|previous| position.0 < previous.0 || position.1 <= previous.1)
            {
                bail!("checkpoint ticks must be monotonic and command counts strictly increasing");
            }
            if checkpoint.command_count > 0 {
                let command = &self.commands[checkpoint.command_count as usize - 1];
                if checkpoint.tick < command.tick {
                    bail!(
                        "checkpoint tick {} precedes applied command {} at tick {}",
                        checkpoint.tick,
                        command.sequence,
                        command.tick
                    );
                }
            }
            validate_state_fingerprint(&checkpoint.state_fingerprint)?;
            previous_position = Some(position);
        }
        Ok(())
    }

    /// Serialize a validated replay using stable struct field ordering.
    ///
    /// # Errors
    /// Returns an error if manifest validation or JSON serialization fails.
    pub fn to_json_pretty(&self) -> anyhow::Result<Vec<u8>> {
        self.validate()?;
        serde_json::to_vec_pretty(self).context("serializing replay manifest")
    }

    /// Decode and validate a replay before it reaches an executor.
    ///
    /// # Errors
    /// Returns an error if JSON parsing or manifest validation fails.
    pub fn from_json(bytes: &[u8]) -> anyhow::Result<Self> {
        let manifest: Self =
            serde_json::from_slice(bytes).context("decoding replay manifest JSON")?;
        manifest.validate()?;
        Ok(manifest)
    }
}

/// Runtime identity supplied independently of the replay artifact.
///
/// Keeping these values outside the JSON prevents an artifact from validating
/// itself when the caller loaded a different engine or simulation data set.
#[derive(Debug, Clone, Copy)]
pub struct ReplayEnvironment<'a> {
    pub engine_version: &'a str,
    pub seed: u64,
    pub data: &'a SimulationDataManifest,
}

/// Result of executing a complete replay stream.
#[derive(Debug)]
pub struct ReplayExecutionResult {
    pub final_state: SaveState,
    pub observed_checkpoints: Vec<ReplayCheckpoint>,
}

/// Artifact and final state produced by a recording pass.
#[derive(Debug)]
pub struct ReplayRecording {
    pub manifest: ReplayManifest,
    pub execution: ReplayExecutionResult,
}

/// A day's driver for [`drive_days`]: the world, the states, the day's
/// tick events and rolls.
pub type DayDriver<'a> =
    dyn FnMut(&mut GameWorld, &mut SimulationStates, &[TickEvent], &[f64]) + 'a;

/// Run `days` days of `initial` at `speed`, with the dual AI when `dual_ai`,
/// drawing each day's rolls from the state's generator as the replay runner
/// and the headless playtest do, and letting `driver` run each day.
/// Returns the final state's fingerprint. A runner that drives its day
/// differently (the interactive app's spread passes and presentation)
/// compares its fingerprint with [`run_simulation_tick`]'s (F-012).
///
/// # Errors
/// Returns an error when the final state cannot be fingerprinted.
pub fn drive_days(
    initial: SaveState,
    speed: GameSpeed,
    dual_ai: bool,
    days: u64,
    driver: &mut DayDriver<'_>,
) -> anyhow::Result<StateFingerprint> {
    let mut runner = CampaignDayRunner::new(initial);
    runner.apply(&ReplayCommand::SetSpeed { speed })?;
    if dual_ai {
        runner.apply(&ReplayCommand::ToggleDualAi)?;
    }
    for _ in 0..days {
        runner.run_day_with(driver);
    }
    runner.fingerprint()
}

/// Apply commands to a state and record a fingerprint after each command.
///
/// Command ticks and sequence numbers come from the runtime, not the caller.
/// This makes the resulting artifact suitable for strict playback.
///
/// # Errors
/// Returns an error if the initial environment, command execution, state
/// fingerprinting, or recording validation fails.
pub fn record_replay<I>(
    environment: ReplayEnvironment<'_>,
    initial_state: SaveState,
    commands: I,
) -> anyhow::Result<ReplayRecording>
where
    I: IntoIterator<Item = (ReplayActor, ReplayCommand)>,
{
    environment.data.validate()?;
    if environment.engine_version.trim().is_empty() {
        bail!("replay engine version is empty");
    }

    let initial_fingerprint = compute_state_fingerprint(&initial_state)?;
    let mut manifest = ReplayManifest::new(
        environment.engine_version,
        environment.seed,
        environment.data.clone(),
        initial_fingerprint,
    )?;
    let mut runtime = ReplayRuntime::from_save_state(initial_state);
    let mut observed_checkpoints = Vec::new();

    for (actor, command) in commands {
        let tick = runtime.current_tick();
        manifest.record_command(tick, actor, command.clone())?;
        runtime.apply_command(actor, &command)?;

        let command_count = manifest.commands.len() as u64;
        let fingerprint = compute_state_fingerprint(&runtime.snapshot())?;
        let checkpoint = ReplayCheckpoint {
            tick: runtime.current_tick(),
            command_count,
            state_fingerprint: fingerprint.to_string(),
        };
        manifest.record_checkpoint(checkpoint.tick, checkpoint.command_count, fingerprint)?;
        observed_checkpoints.push(checkpoint);
    }

    manifest.validate()?;
    Ok(ReplayRecording {
        manifest,
        execution: ReplayExecutionResult {
            final_state: runtime.snapshot(),
            observed_checkpoints,
        },
    })
}

/// Execute a validated replay and fail at the first incompatible input,
/// command position, or state checkpoint.
///
/// # Errors
/// Returns an error if environment validation, command execution, or a
/// state checkpoint comparison fails.
pub fn execute_replay(
    environment: ReplayEnvironment<'_>,
    manifest: &ReplayManifest,
    initial_state: SaveState,
) -> anyhow::Result<ReplayExecutionResult> {
    execute_replay_observed(environment, manifest, initial_state, |_| {})
}

/// Execute a replay while reporting each actual checkpoint before comparison.
///
/// The observer preserves the checkpoint that caused a failure, which lets a
/// native or browser gate explain the first divergent prefix without changing
/// strict fail-fast execution semantics.
///
/// # Errors
/// Returns an error if environment validation, command execution, or a
/// state checkpoint comparison fails.
pub fn execute_replay_observed<F>(
    environment: ReplayEnvironment<'_>,
    manifest: &ReplayManifest,
    initial_state: SaveState,
    mut observe: F,
) -> anyhow::Result<ReplayExecutionResult>
where
    F: FnMut(&ReplayCheckpoint),
{
    validate_execution_environment(environment, manifest, &initial_state)?;

    let mut runtime = ReplayRuntime::from_save_state(initial_state);
    let mut checkpoint_index = 0_usize;
    let mut observed_checkpoints = Vec::with_capacity(manifest.checkpoints.len());
    verify_checkpoints_at_prefix(
        manifest,
        &runtime,
        0,
        &mut checkpoint_index,
        &mut observed_checkpoints,
        &mut observe,
    )?;

    for (index, record) in manifest.commands.iter().enumerate() {
        if record.tick != runtime.current_tick() {
            bail!(
                "replay command {} tick mismatch: artifact {}, runtime {}",
                record.sequence,
                record.tick,
                runtime.current_tick()
            );
        }
        runtime.apply_command(record.actor, &record.command)?;
        verify_checkpoints_at_prefix(
            manifest,
            &runtime,
            (index + 1) as u64,
            &mut checkpoint_index,
            &mut observed_checkpoints,
            &mut observe,
        )?;
    }

    if checkpoint_index != manifest.checkpoints.len() {
        bail!(
            "replay ended before checkpoint {} after {} commands",
            checkpoint_index,
            manifest.commands.len()
        );
    }

    Ok(ReplayExecutionResult {
        final_state: runtime.snapshot(),
        observed_checkpoints,
    })
}

fn validate_execution_environment(
    environment: ReplayEnvironment<'_>,
    manifest: &ReplayManifest,
    initial_state: &SaveState,
) -> anyhow::Result<()> {
    manifest.validate()?;
    environment.data.validate()?;
    if manifest.engine_version != environment.engine_version {
        bail!(
            "replay engine version mismatch: artifact {:?}, runtime {:?}",
            manifest.engine_version,
            environment.engine_version
        );
    }
    if manifest.seed != environment.seed {
        bail!(
            "replay seed mismatch: artifact {}, runtime {}",
            manifest.seed,
            environment.seed
        );
    }
    if manifest.data != *environment.data {
        bail!(
            "replay simulation data mismatch: artifact {}, runtime {}",
            manifest.data.aggregate_fingerprint.value,
            environment.data.aggregate_fingerprint.value
        );
    }

    let state_fingerprint = compute_state_fingerprint(initial_state)?;
    if manifest.initial_state_fingerprint != state_fingerprint.to_string() {
        bail!(
            "replay initial-state mismatch: artifact {}, runtime {}",
            manifest.initial_state_fingerprint,
            state_fingerprint
        );
    }
    Ok(())
}

fn verify_checkpoints_at_prefix<F>(
    manifest: &ReplayManifest,
    runtime: &ReplayRuntime,
    command_count: u64,
    checkpoint_index: &mut usize,
    observed: &mut Vec<ReplayCheckpoint>,
    observe: &mut F,
) -> anyhow::Result<()>
where
    F: FnMut(&ReplayCheckpoint),
{
    let Some(checkpoint) = manifest.checkpoints.get(*checkpoint_index) else {
        return Ok(());
    };
    if checkpoint.command_count < command_count {
        bail!(
            "replay skipped checkpoint {} after {} commands",
            *checkpoint_index,
            checkpoint.command_count
        );
    }
    if checkpoint.command_count != command_count {
        return Ok(());
    }
    let actual = ReplayCheckpoint {
        tick: runtime.current_tick(),
        command_count,
        state_fingerprint: compute_state_fingerprint(&runtime.snapshot())?.to_string(),
    };
    observe(&actual);

    if checkpoint.tick != actual.tick {
        bail!(
            "replay checkpoint {} tick mismatch after {} commands: artifact {}, runtime {}",
            *checkpoint_index,
            command_count,
            checkpoint.tick,
            actual.tick
        );
    }

    if checkpoint.state_fingerprint != actual.state_fingerprint {
        bail!(
            "replay checkpoint {} state mismatch at tick {} after {} commands: artifact {}, runtime {}",
            *checkpoint_index,
            checkpoint.tick,
            command_count,
            checkpoint.state_fingerprint,
            actual.state_fingerprint
        );
    }
    observed.push(actual);
    *checkpoint_index += 1;
    Ok(())
}

/// How a day's AI passes run (`rebellion_core::ai_schedule`): all at once,
/// as the headless runner and replays do, or one per sub-tick with the day's
/// end after the last, as the interactive app does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiPassSchedule {
    Burst,
    Spread,
}

/// What one day of a [`CampaignDayRunner`] did.
#[derive(Debug, Clone)]
pub struct CampaignDay {
    pub tick: u64,
    /// Orders both AIs gave during the day.
    pub ai_orders: u32,
    /// The day's event records, in emission order.
    pub events: Vec<rebellion_core::game_events::GameEventRecord>,
}

/// The replay's side of the app's `take_battle`: it takes the battles the
/// app took, by day and system, as the app does (the first fleet of each
/// side, the system's combat cooldown, the sorties kept for the answer).
/// It also advances the other side's fog as the app's presentation does
/// (`AppDayPresentation`, `DayStep::FogAdvanced`).
/// port: the session replay's own presentation.
struct BattleTaker<'a> {
    take: &'a [(u64, rebellion_core::ids::DatId)],
    pending: &'a mut Option<crate::player_battle::PendingBattle>,
    other_fog: &'a mut FogState,
}

impl crate::simulation::DayPresentation for BattleTaker<'_> {
    // port: the fog only records where each side's fleets have stood
    // (ghidra/notes/fog-of-war.md); the day's step advances the player's.
    fn step(
        &mut self,
        world: &GameWorld,
        states: &SimulationStates,
        step: &crate::simulation::DayStep<'_>,
        phase: crate::simulation::StepPhase,
    ) {
        if matches!(
            (step, phase),
            (
                crate::simulation::DayStep::FogAdvanced,
                crate::simulation::StepPhase::After
            )
        ) {
            rebellion_core::fog::FogSystem::advance(self.other_fog, world, &states.movement);
        }
    }

    fn take_battle(
        &mut self,
        world: &mut GameWorld,
        states: &mut SimulationStates,
        system: rebellion_core::ids::SystemKey,
        sorties: &[rebellion_core::squadrons::Sortie],
        seed: u32,
    ) -> bool {
        let tick = states.clock.tick;
        let Some(value) = world.systems.get(system) else {
            return false;
        };
        if !self.take.contains(&(tick, value.dat_id)) {
            return false;
        }
        let first_fleet = |alliance: bool| {
            value.fleets.iter().copied().find(|&key| {
                world
                    .fleets
                    .get(key)
                    .is_some_and(|fleet| fleet.is_alliance == alliance)
            })
        };
        let (Some(attacker_fleet), Some(defender_fleet)) = (first_fleet(true), first_fleet(false))
        else {
            return false;
        };
        states.combat_cooldowns.insert(system, tick);
        *self.pending = Some(crate::player_battle::PendingBattle {
            system,
            attacker_fleet,
            defender_fleet,
            start_tick: tick,
            sorties: sorties.to_vec(),
            seed,
        });
        true
    }
}

/// A replay runtime advanced one day at a time outside a replay artifact.
///
/// Each day draws the replay's fixed roll budget, so a day run here equals
/// an `AdvanceTicks { count: 1 }` command when the schedule is
/// [`AiPassSchedule::Burst`].
pub struct CampaignDayRunner {
    runtime: ReplayRuntime,
}

impl CampaignDayRunner {
    #[must_use]
    pub fn new(state: SaveState) -> Self {
        Self {
            runtime: ReplayRuntime::from_save_state(state),
        }
    }

    /// Apply one replay command (advances run in bursts).
    ///
    /// # Errors
    /// Returns an error if the command cannot apply, as a replay would.
    pub fn apply(&mut self, command: &ReplayCommand) -> anyhow::Result<()> {
        self.runtime.apply_command(ReplayActor::Engine, command)
    }

    /// Apply one replay command issued by `actor` (a player's order names
    /// its side).
    ///
    /// # Errors
    /// Returns an error if the command cannot apply, as a replay would.
    pub fn apply_as(&mut self, actor: ReplayActor, command: &ReplayCommand) -> anyhow::Result<()> {
        command.validate(actor)?;
        self.runtime.apply_command(actor, command)
    }

    /// Take the battles `battles` names (day, system) for the player at the
    /// day's start (the combat step of `day_head`), as the app took them, to wait for a
    /// [`ReplayCommand::PlayerBattle`].
    pub fn take_battles(&mut self, battles: &[(u64, rebellion_core::ids::DatId)]) {
        self.runtime.battles_to_take = battles.to_vec();
    }

    /// Run the next day through `driver`, with the day's tick and the rolls
    /// the replay runner draws for it ([`drive_days`]).
    pub fn run_day_with(&mut self, driver: &mut DayDriver<'_>) {
        let (tick, rolls) = self.runtime.next_day();
        let runtime = &mut self.runtime;
        driver(
            &mut runtime.world,
            &mut runtime.states,
            &[TickEvent { tick }],
            &rolls,
        );
    }

    /// Run the next day with the app's spread AI passes, applying each
    /// `(passes_done, actor, command)` once that many of the day's passes
    /// have run (0: right after the day begins), as the app's frame step
    /// gives an order between sub-ticks. With `stop_after`, the day stops
    /// open after that many passes, as a paused app holds it (read the
    /// state then; run no further day); otherwise it closes.
    ///
    /// # Errors
    /// The first command that does not apply.
    pub fn run_day_with_orders(
        &mut self,
        orders: &[(u32, ReplayActor, ReplayCommand)],
        stop_after: Option<u32>,
    ) -> anyhow::Result<()> {
        self.run_days_with_orders(1, orders, stop_after)
    }

    /// [`Self::run_day_with_orders`] for `count` days begun together, as
    /// the app begins the days one frame's clock completed: the clock moves
    /// `count` days, the frame draws one set of rolls, and one day's
    /// passes follow (`AiDay::days` closes them all).
    ///
    /// # Errors
    /// The first command that does not apply.
    pub fn run_days_with_orders(
        &mut self,
        count: u64,
        orders: &[(u32, ReplayActor, ReplayCommand)],
        stop_after: Option<u32>,
    ) -> anyhow::Result<()> {
        let (first, rolls) = self.runtime.next_day();
        let tick = first + count.max(1) - 1;
        self.runtime.states.clock.tick = tick;
        let tick_events: Vec<TickEvent> = (first..=tick).map(|tick| TickEvent { tick }).collect();
        let mut integrator = crate::integrator::PerceptionIntegrator::new(tick, tick);
        let mut taker = BattleTaker {
            take: &self.runtime.battles_to_take,
            pending: &mut self.runtime.pending_battle,
            other_fog: &mut self.runtime.inactive_fog,
        };
        crate::simulation::begin_simulation_day_with(
            &mut self.runtime.world,
            &mut self.runtime.states,
            &tick_events,
            &rolls,
            &mut integrator,
            &mut taker,
        );
        let passes = self.runtime.states.ai_day.passes;
        for upto in 0..=passes {
            if upto > 0 {
                crate::simulation::run_ai_passes(
                    &mut self.runtime.world,
                    &mut self.runtime.states,
                    &mut integrator,
                    &mut crate::simulation::NoPresentation,
                    upto,
                );
            }
            for (_, actor, command) in orders.iter().filter(|(done, _, _)| *done == upto) {
                command.validate(*actor)?;
                self.runtime.apply_command(*actor, command)?;
            }
            if stop_after == Some(upto) {
                // Left open: read the state, or save it and finish the day
                // after a load (Self::finish_day).
                self.runtime.open_rolls = rolls;
                return Ok(());
            }
        }
        let cursor = self.runtime.states.ai_day.roll_cursor as usize;
        crate::simulation::close_simulation_day(
            &mut self.runtime.world,
            &mut self.runtime.states,
            &mut crate::simulation::SliceRolls::at(&rolls, cursor),
            &mut integrator,
            &mut crate::simulation::NoPresentation,
        );
        Ok(())
    }

    /// Finish a day left open ([`Self::run_day_with_orders`] with a stop,
    /// or a save made within a day and loaded): its remaining AI passes,
    /// then its end on the day's rolls, as the app resumes a loaded mid-day
    /// save (`SaveState::ai_day`, v132). Does nothing for a closed day.
    pub fn finish_day(&mut self) {
        let runtime = &mut self.runtime;
        let ai_day = runtime.states.ai_day;
        let mut integrator = crate::integrator::PerceptionIntegrator::new(ai_day.day, ai_day.day);
        if ai_day.done < ai_day.passes {
            crate::simulation::run_ai_passes(
                &mut runtime.world,
                &mut runtime.states,
                &mut integrator,
                &mut crate::simulation::NoPresentation,
                ai_day.passes,
            );
        }
        if runtime.states.ai_day.owes_close() {
            let cursor = runtime.states.ai_day.roll_cursor as usize;
            crate::simulation::close_simulation_day(
                &mut runtime.world,
                &mut runtime.states,
                &mut crate::simulation::SliceRolls::at(&runtime.open_rolls, cursor),
                &mut integrator,
                &mut crate::simulation::NoPresentation,
            );
        }
        runtime.open_rolls.clear();
    }

    /// Run the next day with its AI passes on `schedule`.
    pub fn run_day(&mut self, schedule: AiPassSchedule) -> CampaignDay {
        let (tick, rolls) = self.runtime.next_day();
        let runtime = &mut self.runtime;
        let tick_events = [TickEvent { tick }];
        let events = match schedule {
            AiPassSchedule::Burst => run_simulation_tick(
                &mut runtime.world,
                &mut runtime.states,
                &tick_events,
                &rolls,
                tick,
            ),
            AiPassSchedule::Spread => {
                let mut integrator = crate::integrator::PerceptionIntegrator::new(tick, tick);
                crate::simulation::begin_simulation_day(
                    &mut runtime.world,
                    &mut runtime.states,
                    &tick_events,
                    &rolls,
                    &mut integrator,
                );
                let passes = runtime.states.ai_day.passes;
                for upto in 1..=passes {
                    crate::simulation::run_ai_passes(
                        &mut runtime.world,
                        &mut runtime.states,
                        &mut integrator,
                        &mut crate::simulation::NoPresentation,
                        upto,
                    );
                    debug_assert_eq!(runtime.states.ai_day.done, upto);
                }
                let cursor = runtime.states.ai_day.roll_cursor as usize;
                crate::simulation::close_simulation_day(
                    &mut runtime.world,
                    &mut runtime.states,
                    &mut crate::simulation::SliceRolls::at(&rolls, cursor),
                    &mut integrator,
                    &mut crate::simulation::NoPresentation,
                );
                integrator.finish()
            }
        };
        let ai_orders = runtime.states.ai.orders_today
            + runtime.states.ai2.as_ref().map_or(0, |ai| ai.orders_today);
        CampaignDay {
            tick,
            ai_orders,
            events,
        }
    }

    /// The day's AI schedule (passes due and done).
    #[must_use]
    pub fn ai_day(&self) -> rebellion_core::ai_schedule::AiDay {
        self.runtime.states.ai_day
    }

    #[must_use]
    pub fn world(&self) -> &GameWorld {
        &self.runtime.world
    }

    /// The simulation tick (day) reached.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.runtime.current_tick()
    }

    /// The side's fog the player does not play, which the app's day
    /// presentation advances (`DayStep::FogAdvanced`).
    pub fn other_fog_mut(&mut self) -> &mut FogState {
        &mut self.runtime.inactive_fog
    }

    /// The galaxy and the simulation states, for fixtures and tests that
    /// change the live runtime as the app does.
    pub fn parts_mut(&mut self) -> (&mut GameWorld, &mut SimulationStates) {
        (&mut self.runtime.world, &mut self.runtime.states)
    }

    /// The battle a day's start took and no answer has resolved yet.
    #[must_use]
    pub fn pending_battle(&self) -> Option<&crate::player_battle::PendingBattle> {
        self.runtime.pending_battle.as_ref()
    }

    /// [`Self::parts_mut`] with the save's `sim_rng`, which the app's
    /// answers outside the day draw from (a battle's Simulate Results).
    pub fn parts_with_rng_mut(
        &mut self,
    ) -> (
        &mut GameWorld,
        &mut SimulationStates,
        &mut rand_xoshiro::Xoshiro256PlusPlus,
    ) {
        (
            &mut self.runtime.world,
            &mut self.runtime.states,
            &mut self.runtime.sim_rng,
        )
    }

    /// The whole state reached, as a save holds it.
    #[must_use]
    pub fn state(&self) -> SaveState {
        self.runtime.snapshot()
    }

    /// The galaxy, for fixtures that stage a situation before a day.
    pub fn world_mut(&mut self) -> &mut GameWorld {
        &mut self.runtime.world
    }

    /// The canonical save-state fingerprint of the current state.
    ///
    /// # Errors
    /// Returns an error if the state cannot be encoded.
    pub fn fingerprint(&self) -> anyhow::Result<StateFingerprint> {
        compute_state_fingerprint(&self.runtime.snapshot())
    }
}

struct ReplayRuntime {
    world: GameWorld,
    states: SimulationStates,
    inactive_fog: FogState,
    player_is_alliance: bool,
    sim_rng: rand_xoshiro::Xoshiro256PlusPlus,
    player_agent: rebellion_core::agent_automation::PlayerAgent,
    /// The battles a day's start takes for the player: the day and the
    /// system, as the app took them (a session's [`ReplayCommand::PlayerBattle`]).
    battles_to_take: Vec<(u64, rebellion_core::ids::DatId)>,
    /// The battle taken and not yet answered.
    pending_battle: Option<crate::player_battle::PendingBattle>,
    /// The rolls of a day left open ([`CampaignDayRunner::run_day_with_orders`]
    /// with a stop), which its end draws on; a save carries them
    /// (`SaveState::day_rolls`, v132), as the app's do.
    open_rolls: Vec<f64>,
}

impl ReplayRuntime {
    fn from_save_state(state: SaveState) -> Self {
        let SaveState {
            world,
            clock,
            manufacturing,
            missions,
            events,
            ai,
            movement,
            fog_alliance,
            fog_empire,
            player_is_alliance,
            blockade,
            uprising,
            research,
            victory,
            economy,
            sim_rng,
            ai2,
            repair,
            production,
            autoscrap,
            informant,
            healing,
            force_discovery,
            dagobah,
            final_battle,
            jabba,
            seat_of_power,
            combat_cooldowns,
            campaign_config,
            troop_transport,
            deliveries,
            player_agent,
            object_views,
            products,
            squadron_damage,
            system_copy_bits,
            ai_command_planners,
            ai_sector_links,
            system_copy_uprisings,
            ai_day,
            day_rolls,
            research_planner_bits,
            ai_module_a,
            ai_module9,
            production_fleets,
            escape_requests,
            ai_ship_names,
            slot_order,
            force_copies,
            message_log: _,
            squadron_ids,
            squadron_copies,
            squadron_carriers,
            day_queues,
            lost_products,
            mission_origin_ships,
        } = state;
        let (mut ai, mut ai2) = (ai, ai2);
        ai.module_c = ai_command_planners.0;
        if let (Some(ai2), Some(second)) = (ai2.as_mut(), ai_command_planners.1) {
            ai2.module_c = second;
        }
        crate::save::restore_sector_links(&mut ai, ai2.as_mut(), &ai_sector_links);
        crate::save::restore_research_bits(&mut ai, ai2.as_mut(), &research_planner_bits);
        crate::save::restore_module_a(&mut ai, ai2.as_mut(), &ai_module_a);
        crate::save::restore_module9(&mut ai, ai2.as_mut(), &ai_module9);
        let mut world = world;
        crate::save::restore_ship_names(&mut world, &mut ai, ai2.as_mut(), &ai_ship_names);
        crate::save::restore_slot_order(&mut world, &slot_order);
        world.object_views = object_views;
        world.object_views.system_bits = system_copy_bits;
        world.object_views.system_uprisings = system_copy_uprisings;
        world.object_views.force_copies = force_copies;
        world.object_views.squadron_copies = squadron_copies;
        world.products = products;
        let mut manufacturing = manufacturing;
        crate::save::restore_production_fleets(
            &mut manufacturing,
            &mut world.products,
            &production_fleets,
        );
        let mut missions = missions;
        missions.restore_escape_requests(escape_requests);
        missions.restore_origin_ships(&mission_origin_ships);
        let mut troop_transport = troop_transport;
        rebellion_core::squadrons::restore_damaged_squadrons(
            &mut world,
            &mut troop_transport.squadrons,
            &squadron_damage,
        );
        rebellion_core::squadrons::restore_squadron_ids(
            &mut world,
            &mut troop_transport.squadrons,
            &squadron_ids,
        );
        rebellion_core::squadrons::restore_squadron_carriers(
            &mut world,
            &mut troop_transport.squadrons,
            &squadron_carriers,
        );
        crate::save::restore_day_queues(&mut world, &day_queues);
        world.products.restore_lost(&lost_products);
        let (fog, inactive_fog) = if player_is_alliance {
            (fog_alliance, fog_empire)
        } else {
            (fog_empire, fog_alliance)
        };
        Self {
            world,
            states: SimulationStates {
                clock,
                manufacturing,
                missions,
                events,
                ai,
                ai2,
                movement,
                fog,
                blockade,
                uprising,
                research,
                victory,
                economy,
                repair,
                production,
                autoscrap,
                informant,
                healing,
                force_discovery,
                dagobah,
                final_battle,
                jabba,
                seat_of_power,
                troop_transport,
                deliveries,
                combat_cooldowns,
                campaign_config,
                ai_day,
            },
            inactive_fog,
            player_is_alliance,
            sim_rng,
            player_agent,
            battles_to_take: Vec::new(),
            pending_battle: None,
            open_rolls: day_rolls,
        }
    }

    /// Advance the clock one day and draw that day's fixed roll budget.
    fn next_day(&mut self) -> (u64, Vec<f64>) {
        self.open_rolls.clear();
        let tick = self.states.clock.tick + 1;
        self.states.clock.tick = tick;
        let rolls = (0..usize::from(REPLAY_ROLLS_PER_TICK))
            .map(|_| self.sim_rng.gen::<f64>())
            .collect::<Vec<_>>();
        (tick, rolls)
    }

    fn current_tick(&self) -> u64 {
        self.states.clock.tick
    }

    /// The battle the day's start took at `system`, waiting for the
    /// player's answer.
    fn take_pending_battle(
        &mut self,
        system: rebellion_core::ids::DatId,
    ) -> anyhow::Result<crate::player_battle::PendingBattle> {
        self.pending_battle
            .take()
            .filter(|battle| {
                self.world
                    .systems
                    .get(battle.system)
                    .is_some_and(|value| value.dat_id == system)
            })
            .with_context(|| format!("no battle waits at system {system:?}"))
    }

    fn apply_command(&mut self, actor: ReplayActor, command: &ReplayCommand) -> anyhow::Result<()> {
        match command {
            ReplayCommand::Player { command } => {
                crate::player_command::apply(
                    &mut self.world,
                    crate::player_command::CommandStates {
                        movement: &mut self.states.movement,
                        troop_transport: &mut self.states.troop_transport,
                        blockade: &mut self.states.blockade,
                        victory: &mut self.states.victory,
                        manufacturing: &mut self.states.manufacturing,
                        missions: &mut self.states.missions,
                        uprisings: &self.states.uprising,
                        research: &self.states.research,
                        tick: self.states.clock.tick,
                    },
                    actor == ReplayActor::Alliance,
                    command,
                )?;
            }
            ReplayCommand::AdvanceTicks { count } => {
                for _ in 0..*count {
                    let tick = self
                        .states
                        .clock
                        .tick
                        .checked_add(1)
                        .context("replay tick overflow")?;
                    self.states.clock.tick = tick;
                    let tick_events = [TickEvent { tick }];
                    let rolls = (0..usize::from(REPLAY_ROLLS_PER_TICK))
                        .map(|_| self.sim_rng.gen::<f64>())
                        .collect::<Vec<_>>();
                    let _ = run_simulation_tick(
                        &mut self.world,
                        &mut self.states,
                        &tick_events,
                        &rolls,
                        tick,
                    );
                }
            }
            ReplayCommand::PlayerBattle { system, retreat } => {
                let battle = self.take_pending_battle(*system)?;
                crate::player_battle::resolve_player_battle(
                    &mut self.world,
                    crate::player_battle::BattleStates {
                        ai: &self.states.ai,
                        ai2: self.states.ai2.as_ref(),
                        movement: &mut self.states.movement,
                        troop_transport: &mut self.states.troop_transport,
                        blockade: &mut self.states.blockade,
                        tick: self.states.clock.tick,
                    },
                    &battle,
                    actor == ReplayActor::Alliance,
                    *retreat,
                );
            }
            ReplayCommand::PlayerTacticalBattle { system, outcome } => {
                let battle = self.take_pending_battle(*system)?;
                let outcome = outcome
                    .by_key(&self.world, &battle.sorties)
                    .with_context(|| format!("a fleet of the battle at {system:?} is gone"))?;
                crate::player_battle::apply_tactical_outcome(
                    &mut self.world,
                    crate::player_battle::BattleStates {
                        ai: &self.states.ai,
                        ai2: self.states.ai2.as_ref(),
                        movement: &mut self.states.movement,
                        troop_transport: &mut self.states.troop_transport,
                        blockade: &mut self.states.blockade,
                        tick: self.states.clock.tick,
                    },
                    &battle,
                    &outcome,
                    actor == ReplayActor::Alliance,
                );
            }
            ReplayCommand::SetSpeed { speed } => self.states.clock.set_speed(*speed),
            ReplayCommand::ToggleDualAi => {
                self.states.ai2 = if self.states.ai2.is_some() {
                    None
                } else {
                    let faction = match self.states.ai.faction {
                        Some(AiFaction::Empire) => AiFaction::Alliance,
                        _ => AiFaction::Empire,
                    };
                    Some(AIState::new(faction))
                };
            }
            ReplayCommand::RevealAllSystems => {
                let systems = self.world.systems.keys().collect::<Vec<_>>();
                for system in systems {
                    self.states.fog.reveal(system);
                    self.inactive_fog.reveal(system);
                }
            }
            ReplayCommand::ForceVictoryCheck => {
                let tick_events = [TickEvent {
                    tick: self.current_tick(),
                }];
                if VictorySystem::check(
                    &self.states.victory,
                    &self.world,
                    &tick_events,
                    self.states.campaign_config.victory_conditions,
                )
                .is_some()
                {
                    self.states.victory.resolved = true;
                }
            }
        }
        Ok(())
    }

    fn snapshot(&self) -> SaveState {
        let (fog_alliance, fog_empire) = if self.player_is_alliance {
            (self.states.fog.clone(), self.inactive_fog.clone())
        } else {
            (self.inactive_fog.clone(), self.states.fog.clone())
        };
        SaveState {
            world: self.world.clone(),
            clock: self.states.clock.clone(),
            manufacturing: self.states.manufacturing.clone(),
            missions: self.states.missions.clone(),
            events: self.states.events.clone(),
            ai: self.states.ai.clone(),
            movement: self.states.movement.clone(),
            fog_alliance,
            fog_empire,
            player_is_alliance: self.player_is_alliance,
            blockade: self.states.blockade.clone(),
            uprising: self.states.uprising.clone(),
            research: self.states.research.clone(),
            victory: self.states.victory.clone(),
            economy: self.states.economy.clone(),
            sim_rng: self.sim_rng.clone(),
            ai2: self.states.ai2.clone(),
            repair: self.states.repair.clone(),
            production: self.states.production.clone(),
            autoscrap: self.states.autoscrap.clone(),
            informant: self.states.informant.clone(),
            healing: self.states.healing.clone(),
            force_discovery: self.states.force_discovery.clone(),
            dagobah: self.states.dagobah.clone(),
            final_battle: self.states.final_battle,
            jabba: self.states.jabba,
            seat_of_power: self.states.seat_of_power,
            combat_cooldowns: self.states.combat_cooldowns.clone(),
            campaign_config: self.states.campaign_config,
            troop_transport: self.states.troop_transport.clone(),
            deliveries: self.states.deliveries.clone(),
            player_agent: self.player_agent.clone(),
            object_views: self.world.object_views.clone(),
            products: self.world.products.clone(),
            squadron_damage: rebellion_core::squadrons::damaged_squadrons(
                &self.world,
                &self.states.troop_transport.squadrons,
            ),
            system_copy_bits: self.world.object_views.system_bits.clone(),
            system_copy_uprisings: self.world.object_views.system_uprisings.clone(),
            ai_day: self.states.ai_day,
            day_rolls: self.open_rolls.clone(),
            research_planner_bits: crate::save::research_bits(
                &self.states.ai,
                self.states.ai2.as_ref(),
            ),
            ai_module_a: crate::save::module_a(&self.states.ai, self.states.ai2.as_ref()),
            ai_module9: crate::save::module9(&self.states.ai, self.states.ai2.as_ref()),
            production_fleets: crate::save::production_fleets(
                &self.states.manufacturing,
                &self.world.products,
            ),
            escape_requests: self.states.missions.escape_requests().to_vec(),
            ai_ship_names: crate::save::ship_names(
                &self.world,
                &self.states.ai,
                self.states.ai2.as_ref(),
            ),
            slot_order: rebellion_core::slot_order::SlotOrder::of(&self.world),
            force_copies: self.world.object_views.force_copies.clone(),
            message_log: String::new(),
            squadron_ids: rebellion_core::squadrons::squadron_ids(
                &self.world,
                &self.states.troop_transport.squadrons,
            ),
            squadron_copies: self.world.object_views.squadron_copies.clone(),
            squadron_carriers: rebellion_core::squadrons::squadron_carriers(
                &self.states.troop_transport.squadrons,
            ),
            day_queues: crate::save::day_queues(&self.world),
            lost_products: self.world.products.lost().to_vec(),
            mission_origin_ships: self.states.missions.origin_ships(),
            ai_command_planners: crate::save::command_planners(
                &self.states.ai,
                self.states.ai2.as_ref(),
            ),
            ai_sector_links: crate::save::sector_links(&self.states.ai, self.states.ai2.as_ref()),
        }
    }
}

/// Hash an in-memory set of `.DAT` files identically on native and WASM.
///
/// # Errors
/// Returns an error for missing, duplicate, or unexpected simulation DAT inputs.
pub fn compute_simulation_data_manifest<I, K, V>(
    inputs: I,
) -> anyhow::Result<SimulationDataManifest>
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<[u8]>,
{
    let mut canonical_inputs = Vec::new();
    for (name, bytes) in inputs {
        let name = canonical_data_name(name.as_ref())?;
        canonical_inputs.push((name, bytes.as_ref().to_vec()));
    }
    if canonical_inputs.is_empty() {
        bail!("cannot fingerprint an empty simulation data set");
    }
    canonical_inputs.sort_by(|left, right| left.0.cmp(&right.0));

    let mut names = HashSet::with_capacity(canonical_inputs.len());
    let mut manifest_inputs = Vec::with_capacity(canonical_inputs.len());
    let mut total_bytes = 0_u64;
    for (name, bytes) in canonical_inputs {
        if !names.insert(name.clone()) {
            bail!("duplicate canonical simulation data input {name}");
        }
        let byte_length = u64::try_from(bytes.len()).context("simulation data input too large")?;
        total_bytes = total_bytes
            .checked_add(byte_length)
            .context("simulation data byte count overflow")?;
        let value = fingerprint_bytes(
            b"OPENREB-DATA-INPUT\0",
            DATA_MANIFEST_VERSION,
            &name,
            &bytes,
        );
        manifest_inputs.push(DataInputFingerprint {
            name,
            byte_length,
            fingerprint: ContentFingerprint::fnv1a(DATA_MANIFEST_VERSION, value),
        });
    }

    let aggregate_fingerprint = aggregate_data_fingerprint(&manifest_inputs)?;

    let manifest = SimulationDataManifest {
        format_version: DATA_MANIFEST_VERSION,
        total_bytes,
        aggregate_fingerprint,
        inputs: manifest_inputs,
    };
    manifest.validate()?;
    Ok(manifest)
}

fn aggregate_data_fingerprint(
    inputs: &[DataInputFingerprint],
) -> anyhow::Result<ContentFingerprint> {
    let mut aggregate = Fnv1a64::new();
    aggregate.update(b"OPENREB-DATA-MANIFEST\0");
    aggregate.update(&DATA_MANIFEST_VERSION.to_le_bytes());
    aggregate.update(&(inputs.len() as u64).to_le_bytes());
    for input in inputs {
        aggregate.update(&(input.name.len() as u64).to_le_bytes());
        aggregate.update(input.name.as_bytes());
        aggregate.update(&input.byte_length.to_le_bytes());
        let value = u64::from_str_radix(&input.fingerprint.value, 16)
            .with_context(|| format!("decoding data input fingerprint for {}", input.name))?;
        aggregate.update(&value.to_le_bytes());
    }
    Ok(ContentFingerprint::fnv1a(
        DATA_MANIFEST_VERSION,
        aggregate.finish(),
    ))
}

/// Read and fingerprint every `.DAT` file in a native game-data directory.
#[cfg(not(target_arch = "wasm32"))]
///
/// # Errors
/// Returns an error if a required simulation DAT file cannot be read
/// or the resulting manifest is invalid.
pub fn compute_simulation_data_manifest_from_dir(
    data_dir: &Path,
) -> anyhow::Result<SimulationDataManifest> {
    let mut inputs = Vec::new();
    for entry in std::fs::read_dir(data_dir)
        .with_context(|| format!("reading simulation data directory {}", data_dir.display()))?
    {
        let entry = entry.context("reading simulation data directory entry")?;
        let path = entry.path();
        if !path.is_file()
            || path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_none_or(|extension| !extension.eq_ignore_ascii_case("dat"))
        {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("simulation data filename is not valid UTF-8")?
            .to_string();
        let bytes = std::fs::read(&path)
            .with_context(|| format!("reading simulation data input {}", path.display()))?;
        inputs.push((name, bytes));
    }
    compute_simulation_data_manifest(inputs)
}

fn canonical_data_name(name: &str) -> anyhow::Result<String> {
    if name.is_empty() || !name.is_ascii() || name.contains(['/', '\\']) {
        bail!("invalid flat simulation data filename {name:?}");
    }
    let canonical = name.to_ascii_uppercase();
    validate_data_name(&canonical)?;
    Ok(canonical)
}

#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "Replay manifests require canonical uppercase DAT names for stable identity."
)]
fn validate_data_name(name: &str) -> anyhow::Result<()> {
    if name.is_empty()
        || !name.is_ascii()
        || name != name.to_ascii_uppercase()
        || name.contains(['/', '\\'])
        || !name.ends_with(".DAT")
    {
        bail!("invalid canonical simulation data filename {name:?}");
    }
    Ok(())
}

fn validate_state_fingerprint(value: &str) -> anyhow::Result<()> {
    let Some((version, digest)) = value.split_once(':') else {
        bail!("invalid state fingerprint {value:?}");
    };
    if version.len() < 2
        || !version.starts_with('v')
        || !version[1..].bytes().all(|byte| byte.is_ascii_digit())
        || digest.len() != 16
        || !digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        bail!("invalid state fingerprint {value:?}");
    }
    Ok(())
}

fn fingerprint_bytes(domain: &[u8], version: u16, name: &str, bytes: &[u8]) -> u64 {
    let mut hash = Fnv1a64::new();
    hash.update(domain);
    hash.update(&version.to_le_bytes());
    hash.update(&(name.len() as u64).to_le_bytes());
    hash.update(name.as_bytes());
    hash.update(&(bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
    hash.finish()
}

struct Fnv1a64(u64);

impl Fnv1a64 {
    fn new() -> Self {
        Self(FNV_OFFSET_BASIS)
    }

    fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_xoshiro::Xoshiro256PlusPlus;
    use rebellion_core::blockade::BlockadeState;
    use rebellion_core::dat::{ExplorationStatus, Faction, SectorGroup};
    use rebellion_core::economy::EconomyState;
    use rebellion_core::events::EventState;
    use rebellion_core::manufacturing::ManufacturingState;
    use rebellion_core::missions::MissionState;
    use rebellion_core::movement::MovementState;
    use rebellion_core::repair::RepairState;
    use rebellion_core::research::ResearchState;
    use rebellion_core::tick::GameClock;
    use rebellion_core::uprising::UprisingState;
    use rebellion_core::victory::VictoryState;
    use rebellion_core::world::{CampaignConfig, ControlKind, Sector, System};

    fn sample_data() -> SimulationDataManifest {
        compute_simulation_data_manifest([
            ("systemsD.dat", b"systems".as_slice()),
            ("CAPSHPSD.DAT", b"ships".as_slice()),
        ])
        .unwrap()
    }

    fn sample_state_fingerprint() -> StateFingerprint {
        StateFingerprint {
            version: 1,
            value: 0x0123_4567_89ab_cdef,
        }
    }

    fn sample_save_state(seed: u64) -> SaveState {
        let mut world = GameWorld::default();
        let sector = world.sectors.insert(Sector {
            dat_id: rebellion_core::ids::DatId::new(0x9200_0000),
            name: "Test Sector".into(),
            group: SectorGroup::Core,
            x: 0,
            y: 0,
            systems: Vec::new(),
        });
        let alliance_hq = world.systems.insert(System {
            last_arrival: None,
            dat_id: rebellion_core::ids::DatId::new(0x9000_0000),
            name: "Alliance HQ".into(),
            sector,
            x: 0,
            y: 0,
            exploration_status: ExplorationStatus::Explored,
            popularity_alliance: 0.75,
            popularity_empire: 0.25,
            is_populated: true,
            total_energy: 0,
            raw_materials: 0,
            fleets: Vec::new(),
            ground_units: Vec::new(),
            special_forces: Vec::new(),
            defense_facilities: Vec::new(),
            manufacturing_facilities: Vec::new(),
            production_facilities: Vec::new(),
            fighters: Vec::new(),
            is_headquarters: true,
            is_destroyed: false,
            control: ControlKind::Controlled(Faction::Alliance),
            espionage_rating: 0.0,
        });
        let empire_hq = world.systems.insert(System {
            last_arrival: None,
            dat_id: rebellion_core::ids::DatId::new(0x9000_0001),
            name: "Empire HQ".into(),
            sector,
            x: 100,
            y: 100,
            exploration_status: ExplorationStatus::Explored,
            popularity_alliance: 0.25,
            popularity_empire: 0.75,
            is_populated: true,
            total_energy: 0,
            raw_materials: 0,
            fleets: Vec::new(),
            ground_units: Vec::new(),
            special_forces: Vec::new(),
            defense_facilities: Vec::new(),
            manufacturing_facilities: Vec::new(),
            production_facilities: Vec::new(),
            fighters: Vec::new(),
            is_headquarters: true,
            is_destroyed: false,
            control: ControlKind::Controlled(Faction::Empire),
            espionage_rating: 0.0,
        });
        world.sectors[sector].systems = vec![alliance_hq, empire_hq];

        SaveState {
            world,
            clock: GameClock::default(),
            manufacturing: ManufacturingState::new(),
            missions: MissionState::new(),
            events: EventState::new(),
            ai: AIState::new(AiFaction::Empire),
            movement: MovementState::new(),
            fog_alliance: FogState::new(Faction::Alliance),
            fog_empire: FogState::new(Faction::Empire),
            player_is_alliance: true,
            blockade: BlockadeState::new(),
            uprising: UprisingState::new(),
            research: ResearchState::new(),
            victory: VictoryState::new(alliance_hq, empire_hq),
            economy: EconomyState::default(),
            sim_rng: Xoshiro256PlusPlus::seed_from_u64(seed),
            ai2: None,
            repair: RepairState::default(),
            production: rebellion_core::production_cycle::ProductionState::new(),
            autoscrap: rebellion_core::autoscrap::AutoscrapState::default(),
            informant: rebellion_core::informant::InformantState::default(),
            healing: rebellion_core::healing::HealingState::default(),
            force_discovery: rebellion_core::force_discovery::ForceDiscoveryState::default(),
            dagobah: rebellion_core::dagobah::DagobahState::default(),
            final_battle: rebellion_core::final_battle::FinalBattleState::default(),
            jabba: rebellion_core::jabba::JabbaState::default(),
            seat_of_power: rebellion_core::seat_of_power::SeatOfPowerState::default(),
            combat_cooldowns: std::collections::HashMap::new(),
            campaign_config: CampaignConfig::default(),
            troop_transport: rebellion_core::troop_transport::TroopTransportState::default(),
            deliveries: rebellion_core::delivery::DeliveryState::default(),
            player_agent: rebellion_core::agent_automation::PlayerAgent::default(),
            object_views: rebellion_core::object_views::ObjectViews::default(),
            products: rebellion_core::products::Products::default(),
            squadron_damage: Vec::new(),
            system_copy_bits: rebellion_core::object_views::SystemCopyBitsMap::default(),
            system_copy_uprisings: rebellion_core::object_views::SystemCopyUprisings::default(),
            ai_day: rebellion_core::ai_schedule::AiDay::default(),
            day_rolls: Vec::new(),
            research_planner_bits: crate::save::AiResearchBits::default(),
            ai_module_a: crate::save::AiModuleA::default(),
            ai_module9: crate::save::AiModule9::default(),
            production_fleets: crate::save::ProductionFleets::default(),
            escape_requests: Vec::new(),
            ai_ship_names: crate::save::AiShipNames::default(),
            slot_order: rebellion_core::slot_order::SlotOrder::default(),
            force_copies: rebellion_core::object_views::ForceCopies::default(),
            message_log: String::new(),
            squadron_ids: rebellion_core::squadrons::SquadronIds::default(),
            squadron_copies: rebellion_core::object_views::SquadronCopies::default(),
            squadron_carriers: Vec::new(),
            day_queues: crate::save::DayQueues::default(),
            lost_products: Vec::new(),
            mission_origin_ships: Vec::new(),
            ai_command_planners: crate::save::AiCommandPlanners::default(),
            ai_sector_links: crate::save::AiSectorLinks::default(),
        }
    }

    #[test]
    fn data_manifest_is_order_independent_and_json_safe() {
        let forward = sample_data();
        let reverse = compute_simulation_data_manifest([
            ("CAPSHPSD.DAT", b"ships".as_slice()),
            ("SYSTEMSD.DAT", b"systems".as_slice()),
        ])
        .unwrap();

        assert_eq!(forward, reverse);
        assert_eq!(forward.total_bytes, 12);
        assert_eq!(forward.inputs[0].name, "CAPSHPSD.DAT");
        assert_eq!(forward.inputs[1].name, "SYSTEMSD.DAT");
        assert_eq!(forward.aggregate_fingerprint.value.len(), 16);
        assert!(forward
            .aggregate_fingerprint
            .value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()));
    }

    #[test]
    fn data_manifest_detects_content_and_identity_changes() {
        let original = sample_data();
        let content_changed = compute_simulation_data_manifest([
            ("SYSTEMSD.DAT", b"systemz".as_slice()),
            ("CAPSHPSD.DAT", b"ships".as_slice()),
        ])
        .unwrap();
        let name_changed = compute_simulation_data_manifest([
            ("SYSTEMXD.DAT", b"systems".as_slice()),
            ("CAPSHPSD.DAT", b"ships".as_slice()),
        ])
        .unwrap();

        assert_ne!(
            original.aggregate_fingerprint,
            content_changed.aggregate_fingerprint
        );
        assert_ne!(
            original.aggregate_fingerprint,
            name_changed.aggregate_fingerprint
        );

        let mut tampered = original;
        tampered.inputs[0].byte_length += 1;
        tampered.total_bytes += 1;
        assert!(tampered
            .validate()
            .unwrap_err()
            .to_string()
            .contains("aggregate mismatch"));
    }

    #[test]
    fn data_manifest_rejects_empty_ambiguous_and_non_dat_inputs() {
        let empty: Vec<(String, Vec<u8>)> = Vec::new();
        assert!(compute_simulation_data_manifest(empty).is_err());
        assert!(compute_simulation_data_manifest([
            ("systemsD.dat", b"a".as_slice()),
            ("SYSTEMSD.DAT", b"b".as_slice()),
        ])
        .unwrap_err()
        .to_string()
        .contains("duplicate canonical"));
        assert!(compute_simulation_data_manifest([("../SYSTEMSD.DAT", b"a".as_slice())]).is_err());
        assert!(compute_simulation_data_manifest([("notes.txt", b"a".as_slice())]).is_err());
    }

    #[test]
    fn replay_round_trip_preserves_total_order_and_checkpoints() {
        let mut replay =
            ReplayManifest::new("0.1.0-test", 42, sample_data(), sample_state_fingerprint())
                .unwrap();
        assert_eq!(
            replay
                .record_command(
                    0,
                    ReplayActor::Engine,
                    ReplayCommand::AdvanceTicks { count: 10 },
                )
                .unwrap(),
            0
        );
        assert_eq!(
            replay
                .record_command(
                    10,
                    ReplayActor::Alliance,
                    ReplayCommand::SetSpeed {
                        speed: GameSpeed::Paused,
                    },
                )
                .unwrap(),
            1
        );
        replay
            .record_checkpoint(10, 2, sample_state_fingerprint())
            .unwrap();

        let json = replay.to_json_pretty().unwrap();
        let decoded = ReplayManifest::from_json(&json).unwrap();
        assert_eq!(decoded, replay);
        assert!(std::str::from_utf8(&json)
            .unwrap()
            .contains("\"state_fingerprint\": \"v1:0123456789abcdef\""));
    }

    #[test]
    fn replay_validation_rejects_version_order_and_authority_errors() {
        let base = ReplayManifest::new("0.1.0-test", 42, sample_data(), sample_state_fingerprint())
            .unwrap();

        let mut unsupported = base.clone();
        unsupported.format_version += 1;
        assert!(unsupported.validate().is_err());

        let mut bad_sequence = base.clone();
        bad_sequence.commands.push(ReplayCommandRecord {
            tick: 0,
            sequence: 2,
            actor: ReplayActor::Engine,
            command: ReplayCommand::AdvanceTicks { count: 1 },
        });
        assert!(bad_sequence
            .validate()
            .unwrap_err()
            .to_string()
            .contains("gap-free"));

        let mut bad_actor = base;
        bad_actor.commands.push(ReplayCommandRecord {
            tick: 0,
            sequence: 0,
            actor: ReplayActor::Empire,
            command: ReplayCommand::RevealAllSystems,
        });
        assert!(bad_actor
            .validate()
            .unwrap_err()
            .to_string()
            .contains("engine control"));
    }

    #[test]
    fn replay_recording_rejects_time_travel_and_invalid_checkpoints() {
        let mut replay =
            ReplayManifest::new("0.1.0-test", 42, sample_data(), sample_state_fingerprint())
                .unwrap();
        replay
            .record_command(
                10,
                ReplayActor::Engine,
                ReplayCommand::AdvanceTicks { count: 1 },
            )
            .unwrap();
        assert!(replay
            .record_command(
                9,
                ReplayActor::Engine,
                ReplayCommand::AdvanceTicks { count: 1 },
            )
            .is_err());
        assert!(replay
            .record_command(
                10,
                ReplayActor::Engine,
                ReplayCommand::AdvanceTicks { count: 0 },
            )
            .is_err());
        assert!(replay
            .record_checkpoint(10, 2, sample_state_fingerprint())
            .is_err());
    }

    #[test]
    fn recorder_and_executor_match_every_checkpoint() {
        let data = sample_data();
        let environment = ReplayEnvironment {
            engine_version: "0.1.0-test",
            seed: 42,
            data: &data,
        };
        let initial = sample_save_state(environment.seed);
        let recording = record_replay(
            environment,
            initial.clone(),
            [
                (
                    ReplayActor::Alliance,
                    ReplayCommand::SetSpeed {
                        speed: GameSpeed::Fast,
                    },
                ),
                (ReplayActor::Engine, ReplayCommand::ToggleDualAi),
                (ReplayActor::Engine, ReplayCommand::RevealAllSystems),
                (
                    ReplayActor::Engine,
                    ReplayCommand::AdvanceTicks { count: 3 },
                ),
                (ReplayActor::Engine, ReplayCommand::ForceVictoryCheck),
            ],
        )
        .unwrap();

        assert_eq!(recording.manifest.commands.len(), 5);
        assert_eq!(recording.manifest.checkpoints.len(), 5);
        assert_eq!(recording.manifest.commands[3].tick, 0);
        assert_eq!(recording.manifest.checkpoints[3].tick, 3);

        let json = recording.manifest.to_json_pretty().unwrap();
        let decoded = ReplayManifest::from_json(&json).unwrap();
        let executed = execute_replay(environment, &decoded, initial).unwrap();

        assert_eq!(
            executed.observed_checkpoints,
            recording.manifest.checkpoints
        );
        assert_eq!(
            compute_state_fingerprint(&executed.final_state).unwrap(),
            compute_state_fingerprint(&recording.execution.final_state).unwrap()
        );
        assert_eq!(executed.final_state.clock.tick, 3);
        assert!(executed.final_state.ai2.is_some());
        assert_eq!(executed.final_state.fog_alliance.len(), 2);
        assert_eq!(executed.final_state.fog_empire.len(), 2);
    }

    #[test]
    fn executor_accepts_an_initial_state_restored_from_a_save() {
        let data = sample_data();
        let environment = ReplayEnvironment {
            engine_version: "0.1.0-test",
            seed: 77,
            data: &data,
        };
        let initial = sample_save_state(environment.seed);
        let recording = record_replay(
            environment,
            initial.clone(),
            [(
                ReplayActor::Engine,
                ReplayCommand::AdvanceTicks { count: 2 },
            )],
        )
        .unwrap();

        let saves = tempfile::tempdir().unwrap();
        crate::save::save_slot(saves.path(), 0, "Replay Start", &initial, &[]).unwrap();
        let (_, restored) = crate::save::load_slot(saves.path(), 0).unwrap();
        let executed = execute_replay(environment, &recording.manifest, restored).unwrap();

        assert_eq!(
            compute_state_fingerprint(&executed.final_state).unwrap(),
            compute_state_fingerprint(&recording.execution.final_state).unwrap()
        );
    }

    #[test]
    fn executor_rejects_environment_command_and_checkpoint_mismatches() {
        let data = sample_data();
        let environment = ReplayEnvironment {
            engine_version: "0.1.0-test",
            seed: 42,
            data: &data,
        };
        let initial = sample_save_state(environment.seed);
        let recording = record_replay(
            environment,
            initial.clone(),
            [(
                ReplayActor::Engine,
                ReplayCommand::AdvanceTicks { count: 1 },
            )],
        )
        .unwrap();

        let wrong_seed = ReplayEnvironment {
            seed: 43,
            ..environment
        };
        assert!(
            execute_replay(wrong_seed, &recording.manifest, initial.clone())
                .unwrap_err()
                .to_string()
                .contains("seed mismatch")
        );

        let wrong_engine = ReplayEnvironment {
            engine_version: "0.2.0-test",
            ..environment
        };
        assert!(
            execute_replay(wrong_engine, &recording.manifest, initial.clone())
                .unwrap_err()
                .to_string()
                .contains("engine version mismatch")
        );

        let changed_data = compute_simulation_data_manifest([
            ("SYSTEMSD.DAT", b"changed".as_slice()),
            ("CAPSHPSD.DAT", b"ships".as_slice()),
        ])
        .unwrap();
        let wrong_data = ReplayEnvironment {
            data: &changed_data,
            ..environment
        };
        assert!(
            execute_replay(wrong_data, &recording.manifest, initial.clone())
                .unwrap_err()
                .to_string()
                .contains("simulation data mismatch")
        );

        let mut changed_state = initial.clone();
        changed_state.clock.set_speed(GameSpeed::Fast);
        assert!(
            execute_replay(environment, &recording.manifest, changed_state)
                .unwrap_err()
                .to_string()
                .contains("initial-state mismatch")
        );

        let mut wrong_tick = recording.manifest.clone();
        wrong_tick.commands[0].tick = 1;
        assert!(execute_replay(environment, &wrong_tick, initial.clone())
            .unwrap_err()
            .to_string()
            .contains("command 0 tick mismatch"));

        let mut wrong_checkpoint = recording.manifest;
        wrong_checkpoint.checkpoints[0].state_fingerprint = "v1:0000000000000000".into();
        assert!(execute_replay(environment, &wrong_checkpoint, initial)
            .unwrap_err()
            .to_string()
            .contains("checkpoint 0 state mismatch"));
    }

    #[test]
    fn observed_executor_retains_the_failing_actual_checkpoint() {
        let data = sample_data();
        let environment = ReplayEnvironment {
            engine_version: "0.1.0-test",
            seed: 42,
            data: &data,
        };
        let initial = sample_save_state(environment.seed);
        let recording = record_replay(
            environment,
            initial.clone(),
            [
                (ReplayActor::Engine, ReplayCommand::ToggleDualAi),
                (
                    ReplayActor::Engine,
                    ReplayCommand::AdvanceTicks { count: 1 },
                ),
            ],
        )
        .unwrap();
        let expected_actual = recording.manifest.checkpoints[1].clone();
        let mut changed = recording.manifest;
        changed.checkpoints[1].state_fingerprint = "v1:0000000000000000".into();
        let mut observed = Vec::new();

        let error = execute_replay_observed(environment, &changed, initial, |checkpoint| {
            observed.push(checkpoint.clone());
        })
        .unwrap_err();

        assert!(error.to_string().contains("checkpoint 1 state mismatch"));
        assert_eq!(observed.len(), 2);
        assert_eq!(observed[1], expected_actual);
    }

    #[test]
    fn replay_validation_rejects_decreasing_checkpoint_prefixes_and_huge_advances() {
        let mut replay =
            ReplayManifest::new("0.1.0-test", 42, sample_data(), sample_state_fingerprint())
                .unwrap();
        replay
            .record_command(0, ReplayActor::Engine, ReplayCommand::ToggleDualAi)
            .unwrap();
        replay
            .record_command(0, ReplayActor::Engine, ReplayCommand::ToggleDualAi)
            .unwrap();
        replay
            .record_checkpoint(0, 2, sample_state_fingerprint())
            .unwrap();
        assert!(replay
            .record_checkpoint(1, 1, sample_state_fingerprint())
            .unwrap_err()
            .to_string()
            .contains("command counts strictly increasing"));

        assert!(ReplayCommand::AdvanceTicks {
            count: MAX_ADVANCE_TICKS_PER_COMMAND + 1
        }
        .validate(ReplayActor::Engine)
        .unwrap_err()
        .to_string()
        .contains("format-v1 limit"));
    }

    /// Run `days` days of `runner`, each day's AI passes on `schedule`.
    /// Returns the AI orders counted.
    fn run_days(runner: &mut CampaignDayRunner, days: u64, schedule: AiPassSchedule) -> u32 {
        let mut orders = 0;
        for _ in 0..days {
            orders += runner.run_day(schedule).ai_orders;
            let ai_day = runner.ai_day();
            assert_eq!(ai_day.done, ai_day.passes);
            assert!(!ai_day.owes_close());
        }
        orders
    }

    #[test]
    #[ignore = "requires original data/base DAT files"]
    fn spreading_a_day_s_ai_passes_over_its_sub_ticks_matches_the_burst() {
        // FUN_0041dff0 runs one AI tick a sub-tick (phase 8), rate + 1 a
        // day (FUN_0051dea0); with no input between sub-ticks, the order
        // the headless runner's burst gives must be the same
        // (ghidra/notes/ai-scheduling.md, stage 3).
        let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/base");
        let world = crate::load_game_data_with_options(
            &data,
            &crate::replay_fixture::seed42_seed_options(),
        )
        .expect("load original campaign data");
        let initial = crate::replay_fixture::seed42_initial_state(world).unwrap();
        let runner = |state: SaveState| {
            let mut runner = CampaignDayRunner::new(state);
            runner
                .apply(&ReplayCommand::SetSpeed {
                    speed: GameSpeed::Medium,
                })
                .unwrap();
            runner.apply(&ReplayCommand::ToggleDualAi).unwrap();
            runner
        };
        let mut burst = runner(initial.clone());
        let mut spread = runner(initial);
        let burst_orders = run_days(&mut burst, 30, AiPassSchedule::Burst);
        let spread_orders = run_days(&mut spread, 30, AiPassSchedule::Spread);
        assert!(burst_orders > 0, "the AIs gave orders");
        assert_eq!(spread_orders, burst_orders);
        assert_eq!(spread.fingerprint().unwrap(), burst.fingerprint().unwrap());
    }
}
