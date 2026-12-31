//! Plays a whole team match between AIs and says what its ticks cost, by the clock:
//!
//!     cargo run --release -p sim-core --example match_cost -- [<map>] [<a side>] [<seed>] [<csv>] [<saves>]
//!
//! Saltreach, 6 a side, seed 2 unless given. Prints the usual, the slow and the slowest ticks, and
//! what the AIs' thinking, the simulation and one player's snapshot were of each. With <csv>, each
//! tick goes there. With <saves>, a folder, the match is saved there every minute of play.

#![allow(clippy::disallowed_types)] // it times the simulation from outside

use std::fmt::Write as _;
use std::time::Instant;

use sim_core::ai::{ai_commands, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::replay::MapRef;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::PlayerId;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let given = |at: usize| args.get(at).filter(|given| !given.is_empty());
    let map = given(0).map_or("saltreach", String::as_str);
    let per_team = given(1).map_or(6, |given| given.parse().expect("players a side"));
    let seed = given(2).map_or(2, |given| given.parse().expect("a seed"));
    let mut world = MapRef::Bundled { name: map.into() }.resolve_at(per_team, &[]).expect("a map with that many starts").scenario(seed).world;
    let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
    let ms = |since: Instant| since.elapsed().as_secs_f64() * 1000.0;
    let mut csv = String::from("tick,units,shots,ai,sim,snapshot\n");
    let mut ticks: Vec<[f64; 4]> = Vec::new();
    let mut most_units = 0;
    while world.match_result.is_none() && world.current_tick < 60_000 {
        let began = Instant::now();
        let commands: Vec<SimCommand> = ai_commands(&world, &mut brains).into_iter().map(|given| given.command).collect();
        let ai = ms(began);
        let began = Instant::now();
        world.advance_tick(&commands);
        let sim = ms(began);
        let began = Instant::now();
        let seen = world.snapshot_for_player(PlayerId(0));
        let snapshot = ms(began);
        drop(seen);
        ticks.push([ai + sim + snapshot, ai, sim, snapshot]);
        most_units = most_units.max(world.units.len());
        writeln!(csv, "{},{},{},{ai:.2},{sim:.2},{snapshot:.2}", world.current_tick, world.units.len(), world.projectiles.len()).expect("writes to memory");
        if let Some(folder) = given(4).filter(|_| world.current_tick.is_multiple_of(600)) {
            let saved = sim_core::save::to_bytes(&world, &brains, None, &[]).expect("saves");
            std::fs::write(format!("{folder}/{:05}.save", world.current_tick), saved).expect("the folder takes files");
        }
    }
    if let Some(path) = given(3) {
        std::fs::write(path, csv).expect("the file can be written");
    }
    println!("{map} {per_team}v{per_team} seed {seed}: {} ticks, {most_units} units at most, checksum {:016x}", ticks.len(), world.compute_checksum());
    println!("| ms a tick | Whole | AI | Simulation | Snapshot |\n| --- | ---: | ---: | ---: | ---: |");
    for (name, share) in [("Median", 0.5), ("95th of 100", 0.95), ("99th of 100", 0.99), ("999th of 1,000", 0.999), ("Slowest", 1.0)] {
        let at = |part: usize| {
            let mut costs: Vec<f64> = ticks.iter().map(|tick| tick[part]).collect();
            costs.sort_by(f64::total_cmp);
            costs[((costs.len() - 1) as f64 * share) as usize]
        };
        println!("| {name} | {:.1} | {:.1} | {:.1} | {:.1} |", at(0), at(1), at(2), at(3));
    }
}
