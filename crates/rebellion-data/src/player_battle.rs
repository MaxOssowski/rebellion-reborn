//! The player's answer to a battle the app took (the Battle Alert's
//! Simulate Results, 0x65, or Retreat, 0x67): the abstract battle and its
//! aftermath, shared by the app and the session replay
//! (`docs/plans/2026-11-24-player-orders-in-replay.md`, stage 5).

use rand::Rng;
use rebellion_core::ai::AIState;
use rebellion_core::blockade::{BlockadeState, BlockadeSystem};
use rebellion_core::combat::{CombatSide, SpaceCombatResult};
use rebellion_core::dat::Faction;
use rebellion_core::ids::{FleetKey, SystemKey};
use rebellion_core::movement::MovementState;
use rebellion_core::squadrons::{self, Sortie};
use rebellion_core::troop_transport::TroopTransportState;
use rebellion_core::world::GameWorld;

/// A battle the app took for the player, waiting for the answer.
#[derive(Debug, Clone)]
pub struct PendingBattle {
    pub system: SystemKey,
    pub attacker_fleet: FleetKey,
    pub defender_fleet: FleetKey,
    /// The day the battle began.
    pub start_tick: u64,
    /// The planet squadrons that took off for it (`squadrons::scramble`).
    pub sorties: Vec<Sortie>,
}

/// The states the answer changes or reads.
pub struct BattleStates<'a> {
    pub ai: &'a AIState,
    pub ai2: Option<&'a AIState>,
    pub movement: &'a mut MovementState,
    pub troop_transport: &'a mut TroopTransportState,
    pub blockade: &'a mut BlockadeState,
    /// The day of the answer.
    pub tick: u64,
}

/// The side that won, from the battle's winner and its attacker's side
/// (FUN_00517270 -> FUN_00560d00 credit the winner).
#[must_use]
pub fn battle_winner(winner: CombatSide, attacker_is_alliance: Option<bool>) -> Option<Faction> {
    let attacker = attacker_is_alliance?;
    match winner {
        CombatSide::Attacker => Some(Faction::of_alliance(attacker)),
        CombatSide::Defender => Some(Faction::of_alliance(!attacker)),
        CombatSide::Draw => None,
    }
}

/// Resolve the taken battle as the abstract battle (FUN_004362b0 answer
/// 1, state 8): 256 rolls from `rng` (the save's `sim_rng`), the AI side's
/// retreat order (FUN_00485d50) and the player's, every fleet of both
/// sides (FUN_0040c780), the losses, the sorties' return, the winner's
/// loyalty shift, the loser's withdrawal (FUN_00516ef0) and the blockade's
/// change (FUN_0050a0b0 -> FUN_00510b80).
pub fn resolve_player_battle(
    world: &mut GameWorld,
    states: BattleStates<'_>,
    battle: &PendingBattle,
    player_is_alliance: bool,
    player_retreats: bool,
    rng: &mut impl Rng,
) -> SpaceCombatResult {
    let battle_before = rebellion_core::loyalty::battle_watch(world, battle.system);
    let attacker_is_alliance = world
        .fleets
        .get(battle.attacker_fleet)
        .map(|fleet| fleet.is_alliance);
    let combat_rolls: Vec<f64> = (0..256).map(|_| rng.gen::<f64>()).collect();
    let ais: Vec<&AIState> = std::iter::once(states.ai).chain(states.ai2).collect();
    let mut retreat_allowed = rebellion_core::ai_strategy::retreat_orders(
        &ais,
        world,
        states.movement,
        states.troop_transport,
        battle.system,
    );
    retreat_allowed[usize::from(!player_is_alliance)] = player_retreats;
    let (space_result, _) = rebellion_core::abstract_battle::resolve_space_battle(
        world,
        battle.system,
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, battle.attacker_fleet),
        &rebellion_core::abstract_battle::side_fleets(world, battle.system, battle.defender_fleet),
        rebellion_core::abstract_battle::abstract_seed(&combat_rolls),
        battle.start_tick,
        retreat_allowed,
    );
    // The abstract battle's seed takes the first roll; the lost ships'
    // passengers draw their injuries from the rest.
    crate::integrator::apply_space_combat_result_inner(
        &space_result,
        world,
        combat_rolls.get(1..).unwrap_or_default(),
    );
    squadrons::recover(world, &battle.sorties);
    let winner = battle_winner(space_result.winner, attacker_is_alliance);
    rebellion_core::loyalty::settle_battle(world, battle_before, battle.system, winner);
    let withdrawals = rebellion_core::abstract_battle::withdraw_loser(
        world,
        states.movement,
        &mut states.troop_transport.squadrons,
        battle.system,
        winner,
        states.tick,
    );
    BlockadeSystem::after_withdrawal(states.blockade, world, battle.system, &withdrawals);
    states.troop_transport.destroy_untransportable_cargo(world);
    space_result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winner_is_the_attacker_s_side_or_the_other_and_no_one_in_a_draw() {
        // FUN_00517270: the attacker's side wins on Attacker.
        assert_eq!(
            battle_winner(CombatSide::Attacker, Some(true)),
            Some(Faction::Alliance)
        );
        assert_eq!(
            battle_winner(CombatSide::Attacker, Some(false)),
            Some(Faction::Empire)
        );
        assert_eq!(
            battle_winner(CombatSide::Defender, Some(true)),
            Some(Faction::Empire)
        );
        assert_eq!(
            battle_winner(CombatSide::Defender, Some(false)),
            Some(Faction::Alliance)
        );
        assert_eq!(battle_winner(CombatSide::Draw, Some(true)), None);
        assert_eq!(battle_winner(CombatSide::Attacker, None), None);
    }
}
