//! Plays the AI for one faction against the AI for another on every map, and says who won, what
//! each side built, and what each kind of unit paid for:
//!
//!     cargo run --release -p sim-balance --example roster_trial -- --seeds 1-4 > trial.tsv
//!     python3 scripts/roster_trial.py trial.tsv
//!
//! Options: `--maps a,b` (every bundled map; also generated ones, `generated:<kind>:<km>:<water>`, each
//! seed another map of that kind, as on one map the matches of every seed are much alike), `--pairs garrison:breakers,...` (every pair),
//! `--seeds 1-4`, `--difficulties normal,normal`, `--threads n`, `--replay` (play each again from
//! its orders as well), `--t4` (what each T4 unit did), `--set rampart.health=30000` (any
//! number of a unit's, for trying it out), `--spec rampart.weapons.0.blast=40` (anything in its entry in
//! data/experimentals.toml, with every stat derived again) `--tempo breakers=1000` (a faction's tempo in data/factions.toml) and `--without rampart` (nothing builds it),
//! each as often as wanted. Each side is one faction, as on most maps two factions swapped between the sides play
//! the same match over.
//!
//! A line that starts with `match` holds: map, seed, the two factions, the winner (0, 1, draw, or
//! none), ticks, the mass each spent, and any rule broken. One that starts with `unit` holds: map,
//! seed, side, faction, unit, how many were built, how many were lost, and the mass of the enemies
//! they destroyed, each destroyer credited with its share of the damage. With `--t4` a fourth number
//! follows, the mass their hits took, and a `t4` line for each T4 unit, whose fields the
//! `t4_fields` line names (`trial/t4_record.rs`); `scripts/t4_record.py` adds them up.
#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use sim_balance::experimentals;
use sim_balance::soak::match_tick_limit;
use sim_core::ai::{advance_ai_vs_ai, play_match_as, replay_match_as, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::invariants::Invariants;
use sim_core::sim::blueprints::{BlueprintDb, FACTION_DATA, STANDARD_DATA};
use sim_core::sim::components::{Blueprinted, Construction, PlayerId, Team, UnitStats, Veterancy};
use sim_core::sim::maps::{bundled, generate, Choices, MapSettings, BUNDLED};
use sim_core::sim::scenario::MapSource;
use sim_core::sim::world::{MatchResult, SimWorld};

#[path = "trial/t4_record.rs"]
mod t4_record;

/// Makes each change, `id.field=value`, to one of `items`; a field of a field, or a place in a list,
/// after another point.
fn change(items: &mut [toml::Value], changes: &[String]) {
    for change in changes {
        let (path, value) = change.split_once('=').unwrap_or_else(|| panic!("id.field=value, not {change}"));
        let (id, fields) = path.split_once('.').expect("id.field");
        let value: toml::Table = format!("value = {value}").parse().unwrap_or_else(|error| panic!("{change}: {error}"));
        let mut at = items.iter_mut().find(|item| item["id"].as_str() == Some(id)).unwrap_or_else(|| panic!("no {id}"));
        for field in fields.split('.') {
            at = match field.parse::<usize>() {
                Ok(index) => &mut at[index],
                Err(_) => at.as_table_mut().expect("a table").entry(field).or_insert(toml::Value::Boolean(false)),
            };
        }
        *at = value["value"].clone();
    }
}

/// The units with some T4 entries changed (`specs`) and derived again, then some numbers (`set`), and
/// with some that nothing builds.
fn changed_data(specs: &[String], set: &[String], without: &[String], tempos: &[String]) -> BlueprintDb {
    let mut units = STANDARD_DATA.to_string();
    let mut entries: toml::Table = experimentals::EXPERIMENTALS.parse().expect("data/experimentals.toml is valid");
    change(entries["experimental"].as_array_mut().expect("T4 units"), specs);
    for spec in experimentals::parse(&toml::to_string(&entries).expect("it was read")).expect("the changed T4 units are valid").experimental {
        if specs.iter().any(|change| change.split('.').next() == Some(&spec.id)) {
            let made = experimentals::derive(STANDARD_DATA, &spec).unwrap_or_else(|error| panic!("{}: {error}", spec.id));
            eprintln!("{}: strength {:.3}, {:+.2} against {}\n{}", spec.id, made.strength, -made.answer_score, spec.answer, made.block);
            units = experimentals::with_block(&units, &spec.id, &made.block);
        }
    }
    let mut data: toml::Table = units.parse().expect("the units are valid");
    let units = data["unit"].as_array_mut().expect("units");
    change(units, set);
    for unit in units.iter_mut() {
        if let Some(builds) = unit.get_mut("builds").and_then(toml::Value::as_array_mut) {
            builds.retain(|made| !without.iter().any(|unit| made.as_str() == Some(unit)));
        }
    }
    let mut factions: toml::Table = FACTION_DATA.parse().expect("data/factions.toml is valid");
    for tempo in tempos {
        let (id, permille) = tempo.split_once('=').expect("faction=permille");
        let faction = factions["faction"].as_array_mut().expect("factions").iter_mut().find(|faction| faction["id"].as_str() == Some(id)).unwrap_or_else(|| panic!("no faction {id}"));
        faction["tempo_permille"] = toml::Value::Integer(permille.parse().expect("a number"));
    }
    let factions = toml::to_string(&factions).expect("it was read");
    BlueprintDb::parse(&toml::to_string(&data).expect("it was read")).and_then(|db| db.with_factions(&factions)).expect("the changed units are valid")
}

/// A map by name: one that comes with the game, or `generated:<kind>:<km>:<water>`, made from the
/// match's seed.
fn map_of(name: &str, seed: u64) -> MapSource {
    let map = match name.split(':').collect::<Vec<_>>()[..] {
        ["generated", kind, km, water] => {
            let choices = Choices { kind: kind.into(), size_km: Some(km.parse().expect("a size in km")), water: Some(water.into()), seed: Some(seed), ..Choices::default() };
            generate(&MapSettings::chosen(&choices).unwrap_or_else(|error| panic!("{name}: {error}")))
        }
        _ => bundled(name).unwrap_or_else(|| panic!("no map {name}")),
    };
    MapSource::Map(Arc::new(map))
}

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
    let (mut replay, mut t4) = (false, false);
    let (mut specs, mut set, mut without, mut tempos) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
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
        if flag == "--t4" {
            t4 = true;
            continue;
        }
        let value = arguments.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--maps" => maps = value.split(',').map(String::from).collect(),
            "--pairs" => pairs = value.split(',').map(|pair| two(pair, ':')).collect(),
            "--seeds" => [first, last] = two(&value, '-').map(|seed| seed.parse().expect("a seed")),
            "--difficulties" => difficulties = two(&value, ',').map(|name| Difficulty::from_name(&name).expect("a difficulty")),
            "--spec" => specs.push(value),
            "--set" => set.push(value),
            "--without" => without.push(value),
            "--tempo" => tempos.push(value),
            "--threads" => threads = value.parse().expect("a number"),
            _ => panic!("no such option: {flag}"),
        }
    }
    let changed = !specs.is_empty() || !set.is_empty() || !without.is_empty() || !tempos.is_empty();
    assert!(!(replay && changed), "--replay plays with the standard units");
    let db = Arc::new(if changed { changed_data(&specs, &set, &without, &tempos) } else { BlueprintDb::standard() });
    if t4 {
        print!("{}", t4_record::Record::header());
    }
    let mut matches = Vec::new();
    for seed in first..=last {
        for name in &maps {
            matches.extend(pairs.iter().map(|pair| (seed, name, pair)));
        }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                while let Some(&(seed, name, pair)) = matches.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let map = &map_of(name, seed);
                    let factions = [&pair[0], &pair[1]].map(|key| db.find_faction(key).unwrap_or_else(|| panic!("no faction {key}")));
                    let (mut tally, mut rules) = (Tally::default(), Invariants::new());
                    let limit = match_tick_limit(1, map.map_units());
                    let mut giants = t4.then(t4_record::Record::default);
                    let mut observe = |world: &SimWorld| {
                        if world.current_tick.is_multiple_of(10) || world.match_result.is_some() {
                            tally.look(world);
                        }
                        if let Some(giants) = &mut giants {
                            giants.look(world);
                        }
                        rules.check(world);
                    };
                    let (ticks, result, played) = if t4 || changed {
                        let mut world = map.scenario(seed).with_team_factions(factions).world;
                        world.blueprints = Arc::clone(&db);
                        if t4 {
                            world.log_hits();
                        }
                        let mut brains: Vec<AiBrain> = (0..2).map(|side| AiBrain::for_player(&world, PlayerId(side), seed, difficulties[usize::from(side)], Strategy::balanced())).collect();
                        while world.current_tick < limit && world.match_result.is_none() {
                            advance_ai_vs_ai(&mut world, &mut brains);
                            observe(&world);
                        }
                        (world.current_tick, world.match_result, None)
                    } else {
                        let record = play_match_as(map, seed, limit, difficulties, [Strategy::balanced(); 2], factions, observe);
                        (record.ticks, record.result, Some(record))
                    };
                    let mut broken: Vec<String> = rules.violations.iter().take(3).map(ToString::to_string).collect();
                    if let Some(record) = played.filter(|_| replay) {
                        if replay_match_as(map, seed, factions, &record.log) != record.checksums {
                            broken.push("the replay differs".to_string());
                        }
                    }
                    let winner = match result {
                        Some(MatchResult::Winner(team)) => if team == Team::Blue { "0" } else { "1" },
                        Some(MatchResult::Draw) => "draw",
                        None => "none",
                    };
                    let (records, spent) = tally.finish();
                    let mut lines = format!("match\t{name}\t{seed}\t{}\t{}\t{winner}\t{ticks}\t{}\t{}\t{}\n", pair[0], pair[1], spent[0], spent[1], broken.join("; "));
                    for ((side, key), unit) in records {
                        let took = giants.as_ref().map_or(String::new(), |giants| format!("\t{:.0}", giants.dealt.get(&(side, key.clone())).copied().unwrap_or(0.0)));
                        lines += &format!("unit\t{name}\t{seed}\t{side}\t{}\t{key}\t{}\t{}\t{}{took}\n", pair[side], unit.built, unit.lost, unit.destroyed);
                    }
                    if let Some(giants) = &giants {
                        lines += &giants.lines(name, seed, pair, ticks);
                    }
                    let mut out = std::io::stdout().lock();
                    out.write_all(lines.as_bytes()).and_then(|()| out.flush()).expect("stdout takes the results");
                }
            });
        }
    });
}
