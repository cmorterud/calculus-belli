//! Plays the same 51 matches every time and prints each one's checksums as one number, to show that
//! a change meant to leave the simulation alone does:
//!
//!     cargo run --release -p sim-balance --example match_checksums > before.txt
//!     # make the change
//!     cargo run --release -p sim-balance --example match_checksums | diff before.txt -
//!
//! AIs with random orders mixed in play four of the maps, and random orders alone play every
//! playtest scenario, which between them field every kind of unit (docs/fuzzing.md). About 15 s.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use sim_core::fuzz::{fuzz_match, FuzzSettings};
use sim_core::invariants::Invariants;
use sim_core::replay::MapRef;
use sim_core::sim::playtest_scenarios;

fn main() {
    let mut matches: Vec<(FuzzSettings, u64)> = Vec::new();
    for name in ["highland", "stillwater", "scattered_isles", "saddleback"] {
        for seed in 1..=2 {
            matches.push((FuzzSettings { map: MapRef::Bundled { name: name.into() }, max_ticks: 6_000, ..FuzzSettings::default() }, seed));
        }
    }
    for scenario in playtest_scenarios::all() {
        let map = MapRef::Scenario { id: scenario.id };
        matches.push((FuzzSettings { map, max_ticks: 900, orders_permille: 150, quiet_ticks: 100, ai: false, ..FuzzSettings::default() }, 1));
    }
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(vec![String::new(); matches.len()]);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some((settings, seed)) = matches.get(index) else { return };
                let line = match fuzz_match(settings, *seed, Invariants::new()) {
                    Ok(played) => {
                        let trail = played.replay.checksums.iter().fold(0u64, |trail, sum| trail.rotate_left(5) ^ sum);
                        format!("{:?} seed {seed}: {} ticks, {trail:016x}{}", settings.map, played.ticks, if played.failed() { ", FAILED" } else { "" })
                    }
                    Err(why) => format!("{:?} seed {seed}: {why}", settings.map),
                };
                lines.lock().expect("no thread panicked")[index] = line;
            });
        }
    });
    for line in lines.into_inner().expect("no thread panicked") {
        println!("{line}");
    }
}
