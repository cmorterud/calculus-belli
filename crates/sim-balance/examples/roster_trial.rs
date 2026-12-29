//! Plays the AI for one faction against the AI for another on every map, and says who won, what
//! each side built, and what each kind of unit paid for:
//!
//!     cargo run --release -p sim-balance --example roster_trial -- --seeds 1-4 > trial.tsv
//!     python3 scripts/roster_trial.py trial.tsv
//!
//! Options: `--maps a,b` (every bundled map), `--pairs garrison:breakers,...` (every pair),
//! `--seeds 1-4`, `--difficulties normal,normal`, `--threads n`, `--replay` (play each again from
//! its orders as well). Each side is one faction, as on most maps two factions swapped between
//! the sides play the same match over.
//!
//! A line that starts with `match` holds: map, seed, the two factions, the winner (0, 1, draw, or
//! none), ticks, the mass each spent, and any rule broken. One that starts with `unit` holds: map,
//! seed, side, faction, unit, how many were built, how many were lost, and the mass of the enemies
//! they destroyed, each destroyer credited with its share of the damage.
#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use sim_balance::soak::match_tick_limit;
use sim_core::ai::{play_match_as, replay_match_as, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::invariants::Invariants;
use sim_core::sim::blueprints::BlueprintDb;
use sim_core::sim::components::{Blueprinted, Construction, Team, UnitStats, Veterancy};
use sim_core::sim::maps::{bundled, BUNDLED};
use sim_core::sim::scenario::MapSource;
use sim_core::sim::world::{MatchResult, SimWorld};

/// What one side's units of one kind came to.
#[derive(Default)]
struct Record {
    built: u32,
    lost: u32,
    destroyed: i64,
}

/// A unit as last seen: its side, its kind, and the mass it had destroyed.
type Seen = (usize, String, i64);

#[derive(Default)]
struct Tally {
    alive: BTreeMap<u32, Seen>,
    records: BTreeMap<(usize, String), Record>,
    spent: [i64; 2],
}

impl Tally {
    /// Each finished unit on the map, looked at every tenth tick.
    fn look(&mut self, world: &SimWorld) {
        let mut now = BTreeMap::new();
        for &(id, entity) in &world.units {
            if world.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let (Ok(stats), Ok(unit)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity)) else { continue };
            // The data's unit, for a faction's copy.
            let blueprint = world.blueprints.get(world.blueprints.base(unit.0));
            let destroyed = world.ecs.get::<&Veterancy>(entity).map_or(0, |veterancy| veterancy.experience.to_num::<i64>());
            let side = stats.team.index();
            if self.alive.get(&id.0).is_none_or(|(_, key, _)| *key != blueprint.key) {
                self.records.entry((side, blueprint.key.clone())).or_default().built += 1;
                self.spent[side] += blueprint.mass.to_num::<i64>();
            }
            now.insert(id.0, (side, blueprint.key.clone(), destroyed));
        }
        for (id, (side, key, destroyed)) in std::mem::replace(&mut self.alive, now) {
            if self.alive.get(&id).is_none_or(|(_, after, _)| *after != key) {
                let record = self.records.entry((side, key)).or_default();
                record.lost += u32::from(!self.alive.contains_key(&id));
                record.destroyed += destroyed;
            }
        }
    }

    fn finish(mut self) -> (BTreeMap<(usize, String), Record>, [i64; 2]) {
        for (_, (side, key, destroyed)) in std::mem::take(&mut self.alive) {
            self.records.entry((side, key)).or_default().destroyed += destroyed;
        }
        (self.records, self.spent)
    }
}

fn main() {
    let mut maps: Vec<String> = BUNDLED.iter().map(ToString::to_string).collect();
    let mut pairs: Vec<[String; 2]> = [["garrison", "breakers"], ["garrison", "directorate"], ["breakers", "directorate"]].map(|pair| pair.map(String::from)).to_vec();
    let (mut first, mut last) = (1_u64, 2_u64);
    let mut difficulties = [Difficulty::Normal; 2];
    let mut threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut replay = false;
    let two = |text: &str, between: char| -> [String; 2] {
        let (a, b) = text.split_once(between).unwrap_or((text, text));
        [a.to_string(), b.to_string()]
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(flag) = arguments.next() {
        if flag == "--replay" {
            replay = true;
            continue;
        }
        let value = arguments.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--maps" => maps = value.split(',').map(String::from).collect(),
            "--pairs" => pairs = value.split(',').map(|pair| two(pair, ':')).collect(),
            "--seeds" => [first, last] = two(&value, '-').map(|seed| seed.parse().expect("a seed")),
            "--difficulties" => difficulties = two(&value, ',').map(|name| Difficulty::from_name(&name).expect("a difficulty")),
            "--threads" => threads = value.parse().expect("a number"),
            _ => panic!("no such option: {flag}"),
        }
    }
    let db = BlueprintDb::standard();
    let sources: Vec<(String, MapSource)> = maps.iter().map(|name| (name.clone(), MapSource::Map(Arc::new(bundled(name).unwrap_or_else(|| panic!("no map {name}")))))).collect();
    let mut matches = Vec::new();
    for seed in first..=last {
        for source in &sources {
            matches.extend(pairs.iter().map(|pair| (seed, source, pair)));
        }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                while let Some(&(seed, (name, map), pair)) = matches.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let factions = [&pair[0], &pair[1]].map(|key| db.find_faction(key).unwrap_or_else(|| panic!("no faction {key}")));
                    let (mut tally, mut rules) = (Tally::default(), Invariants::new());
                    let record = play_match_as(map, seed, match_tick_limit(1, map.map_units()), difficulties, [Strategy::balanced(); 2], factions, |world| {
                        if world.current_tick.is_multiple_of(10) || world.match_result.is_some() {
                            tally.look(world);
                        }
                        rules.check(world);
                    });
                    let mut broken: Vec<String> = rules.violations.iter().take(3).map(ToString::to_string).collect();
                    if replay && replay_match_as(map, seed, factions, &record.log) != record.checksums {
                        broken.push("the replay differs".to_string());
                    }
                    let winner = match record.result {
                        Some(MatchResult::Winner(team)) => if team == Team::Blue { "0" } else { "1" },
                        Some(MatchResult::Draw) => "draw",
                        None => "none",
                    };
                    let (records, spent) = tally.finish();
                    let mut lines = format!("match\t{name}\t{seed}\t{}\t{}\t{winner}\t{}\t{}\t{}\t{}\n", pair[0], pair[1], record.ticks, spent[0], spent[1], broken.join("; "));
                    for ((side, key), unit) in records {
                        lines += &format!("unit\t{name}\t{seed}\t{side}\t{}\t{key}\t{}\t{}\t{}\n", pair[side], unit.built, unit.lost, unit.destroyed);
                    }
                    let mut out = std::io::stdout().lock();
                    out.write_all(lines.as_bytes()).and_then(|()| out.flush()).expect("stdout takes the results");
                }
            });
        }
    });
}
