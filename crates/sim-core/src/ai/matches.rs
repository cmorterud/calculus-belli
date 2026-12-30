//! Whole matches played by AIs, and played again from their commands.

use super::*;

/// One tick's commands, for replaying a match without its AI.
pub type CommandLog = Vec<Vec<SimCommand>>;

/// Advances an AI-vs-AI world one tick and returns the commands issued. The single code
/// path behind matches, the windowed test mode, and headless runs.
/// One tick of a match every player of which is an AI: each decides from the same world, in
/// order, and the tick plays all their orders.
pub fn advance_ai_vs_ai(world: &mut SimWorld, brains: &mut [AiBrain]) -> Vec<SimCommand> {
    let commands: Vec<SimCommand> = ai_commands(world, brains).into_iter().map(|given| given.command).collect();
    world.advance_tick(&commands);
    commands
}

/// What every brain orders this tick, in brain order, each with the player it plays: the
/// commands `advance_ai_vs_ai` applies, as a replay records them.
pub fn ai_commands(world: &SimWorld, brains: &mut [AiBrain]) -> Vec<crate::sim::commands::PlayerCommand> {
    let mut commands = Vec::new();
    for brain in brains.iter_mut() {
        let player = brain.player;
        commands.extend(brain.think(world).into_iter().map(|command| crate::sim::commands::PlayerCommand { player, command }));
    }
    commands
}

/// The outcome of an AI-vs-AI match.
pub struct MatchRecord {
    pub seed: u64,
    pub ticks: u32,
    pub result: Option<MatchResult>,
    pub checksums: Vec<u64>,
    pub log: CommandLog,
    pub units_built_peak: usize,
}

pub const CHECKSUM_INTERVAL: u32 = 100;

/// Plays a full AI-vs-AI skirmish, calling `observe` after each tick.
pub fn play_match(seed: u64, max_ticks: u32, observe: impl FnMut(&SimWorld)) -> MatchRecord {
    play_match_on(&MapSource::Skirmish, seed, max_ticks, observe)
}

/// Plays a full AI-vs-AI match on a map, calling `observe` after each tick.
pub fn play_match_on(map: &MapSource, seed: u64, max_ticks: u32, observe: impl FnMut(&SimWorld)) -> MatchRecord {
    play_match_with(map, seed, max_ticks, [Strategy::balanced(); 2], observe)
}

/// `play_match_on`, with Blue and Red each playing a strategy, both at Normal.
pub fn play_match_with(map: &MapSource, seed: u64, max_ticks: u32, strategies: [&'static Strategy; 2], observe: impl FnMut(&SimWorld)) -> MatchRecord {
    play_match_as(map, seed, max_ticks, [Difficulty::Normal; 2], strategies, [FactionId::GARRISON; 2], observe)
}

/// `play_match_with`, with Blue's and Red's players each at a difficulty and of a faction, as the
/// soak plays them.
pub fn play_match_as(map: &MapSource, seed: u64, max_ticks: u32, difficulties: [Difficulty; 2], strategies: [&'static Strategy; 2], factions: [FactionId; 2], mut observe: impl FnMut(&SimWorld)) -> MatchRecord {
    let mut world = map.scenario(seed).with_team_factions(factions).world;
    // An AI for every player, each playing its team's strategy.
    let mut brains: Vec<AiBrain> = (0..world.players.len())
        .map(|player| {
            let team = world.players[player].index();
            AiBrain::for_player(&world, PlayerId(player as u8), seed, difficulties[team], strategies[team])
        })
        .collect();
    let mut record = MatchRecord { seed, ticks: 0, result: None, checksums: Vec::new(), log: Vec::new(), units_built_peak: 0 };
    while world.current_tick < max_ticks && world.match_result.is_none() {
        let commands = advance_ai_vs_ai(&mut world, &mut brains);
        record.log.push(commands);
        record.units_built_peak = record.units_built_peak.max(world.units.len());
        if world.current_tick.is_multiple_of(CHECKSUM_INTERVAL) {
            record.checksums.push(world.compute_checksum());
        }
        observe(&world);
    }
    record.ticks = world.current_tick;
    record.result = world.match_result;
    record.checksums.push(world.compute_checksum());
    record
}

/// A team match, `per_team` AI players a side, all at Normal and Balanced, as the soak plays it.
/// None if the map has no starts for that many.
pub fn play_team_match(map: &MapSource, seed: u64, per_team: usize, max_ticks: u32, mut observe: impl FnMut(&SimWorld)) -> Option<MatchRecord> {
    let mut world = map.scenario_teams(seed, per_team)?.world;
    let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
    let mut record = MatchRecord { seed, ticks: 0, result: None, checksums: Vec::new(), log: Vec::new(), units_built_peak: 0 };
    while world.current_tick < max_ticks && world.match_result.is_none() {
        let commands = advance_ai_vs_ai(&mut world, &mut brains);
        record.log.push(commands);
        record.units_built_peak = record.units_built_peak.max(world.units.len());
        if world.current_tick.is_multiple_of(CHECKSUM_INTERVAL) {
            record.checksums.push(world.compute_checksum());
        }
        observe(&world);
    }
    record.ticks = world.current_tick;
    record.result = world.match_result;
    record.checksums.push(world.compute_checksum());
    Some(record)
}

/// Replays a recorded team match with no AI and returns its checksums.
pub fn replay_team_match(map: &MapSource, seed: u64, per_team: usize, log: &CommandLog) -> Option<Vec<u64>> {
    let mut world = map.scenario_teams(seed, per_team)?.world;
    let mut checksums = Vec::new();
    for commands in log {
        world.advance_tick(commands);
        if world.current_tick.is_multiple_of(CHECKSUM_INTERVAL) {
            checksums.push(world.compute_checksum());
        }
    }
    checksums.push(world.compute_checksum());
    Some(checksums)
}

/// Replays a recorded match with no AI and returns its checksums, which must match the original's.
pub fn replay_match(seed: u64, log: &CommandLog) -> Vec<u64> {
    replay_match_on(&MapSource::Skirmish, seed, log)
}

/// Replays a recorded match on a map with no AI, and returns its checksums.
pub fn replay_match_on(map: &MapSource, seed: u64, log: &CommandLog) -> Vec<u64> {
    replay_match_as(map, seed, [FactionId::GARRISON; 2], log)
}

/// `replay_match_on`, for a match played by `play_match_as` with these factions.
pub fn replay_match_as(map: &MapSource, seed: u64, factions: [FactionId; 2], log: &CommandLog) -> Vec<u64> {
    let mut world = map.scenario(seed).with_team_factions(factions).world;
    let mut checksums = Vec::new();
    for commands in log {
        world.advance_tick(commands);
        if world.current_tick.is_multiple_of(CHECKSUM_INTERVAL) {
            checksums.push(world.compute_checksum());
        }
    }
    checksums.push(world.compute_checksum());
    checksums
}
