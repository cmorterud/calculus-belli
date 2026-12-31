//! Plays many matches and lists units that mean to go somewhere and get nowhere.
//! stuck_units <maps,comma> <teams> <first seed> <count> <ticks> [orders permille] [detail lines per kind]
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use sim_core::fuzz::{fuzz_match_watched, FuzzSettings};
use sim_core::invariants::Invariants;
use sim_core::replay::MapRef;
use sim_core::stuck::{Stuck, StuckWatch};

/// What was found, by kind, each with its map and seed.
type Found = BTreeMap<String, Vec<(String, u64, Stuck)>>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |index: usize, or: u64| args.get(index).and_then(|arg| arg.parse().ok()).unwrap_or(or);
    let maps: Vec<&str> = args[0].split(',').collect();
    let (teams, first, count, ticks, orders, lines) = (number(1, 1) as usize, number(2, 1), number(3, 4), number(4, 12_000) as u32, number(5, 0) as u32, number(6, 2) as usize);
    let jobs: Vec<(String, u64)> = (first..first + count).flat_map(|seed| maps.iter().map(move |map| (map.to_string(), seed))).collect();
    let next = AtomicUsize::new(0);
    let all = Mutex::new(Found::new());
    let ran = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(|| loop {
                let Some((map, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else { return };
                let settings = FuzzSettings { map: MapRef::Bundled { name: map.clone() }, per_team: teams, max_ticks: ticks, orders_permille: orders, hostile_permille: 0, look_every: 0, ..FuzzSettings::default() };
                let mut watch = StuckWatch::default();
                match fuzz_match_watched(&settings, *seed, Invariants::new(), &mut |world| {
                    watch.check(world);
                }) {
                    Ok(outcome) => {
                        ran.fetch_add(outcome.ticks as usize, Ordering::Relaxed);
                        for broken in &outcome.violations {
                            println!("RULE {map} seed {seed}: {broken}");
                        }
                        if let Some((tick, why)) = &outcome.panic {
                            println!("PANIC {map} seed {seed} tick {tick}: {why}");
                        }
                    }
                    Err(why) => println!("{map} seed {seed}: {why}"),
                }
                let mut all = all.lock().unwrap();
                for stuck in watch.found {
                    all.entry(stuck.key.clone()).or_default().push((map.clone(), *seed, stuck));
                }
            });
        }
    });
    println!("{} matches, {} ticks", jobs.len(), ran.load(Ordering::Relaxed));
    for (key, found) in all.into_inner().unwrap() {
        println!("== {} x {key}", found.len());
        let step = (found.len() / lines.max(1)).max(1);
        for (map, seed, stuck) in found.iter().step_by(step).take(lines) {
            println!("   {map} seed {seed} tick {} unit {}: {}", stuck.tick, stuck.unit.0, stuck.detail);
        }
    }
}
