//! What each T4 land unit did in a match, for `roster_trial --t4`: how long it stood idle, walked
//! and fought, who was round it, what its hits took off what they struck, and what took its health.
//!
//! A unit's veterancy, which the `unit` lines give, flatters great shots: a hit counts there for up
//! to the target's whole health, however little it had left, and what a unit dealt before it fell
//! counts for nobody once its target falls later. Here a hit is worth the share of the target's
//! health that it took, times what the target cost.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use sim_core::sim::blueprints::{Blueprint, UnitClass};
use sim_core::sim::components::{Blueprinted, Combat, Construction, Health, MoveClass, Order, OrderKind, Position, UnitStats, Veterancy};
use sim_core::sim::world::SimWorld;

/// How often it looks round each T4 unit, in ticks.
const LOOK_TICKS: u32 = 10;
/// Whoever stands within this of it is in its fight.
const ROUND_IT: f64 = 1_000.0;

/// The kinds of thing a T4 unit strikes, in the order they are printed.
const KINDS: [&str; 7] = ["army", "t4", "defense", "structure", "commander", "navy", "air"];

fn kind_of(unit: &Blueprint) -> usize {
    match unit.class {
        UnitClass::Commander | UnitClass::FieldRig => 4,
        UnitClass::Air => 6,
        UnitClass::Defense => 2,
        UnitClass::Factory | UnitClass::Silo | UnitClass::Economy | UnitClass::Ammo => 3,
        _ if matches!(unit.move_class(), MoveClass::Naval | MoveClass::Submarine) => 5,
        _ if unit.tier == 4 => 1,
        _ => 0,
    }
}

#[derive(Default)]
struct Giant {
    side: usize,
    key: String,
    born: u32,
    last: u32,
    died: bool,
    idle: u32,
    in_reach: u32,
    fighting: u32,
    shots: u32,
    credited: i64,
    dealt: [f64; 7],
    /// How many things on the ground or afloat its hits struck, and the health those took.
    hits: u32,
    health_taken: f64,
    /// The share of its whole health each kind of unit took.
    taken: BTreeMap<String, f64>,
    /// The mass of each side's army and defenses round it, summed over the looks it was fighting in.
    round_it: [f64; 2],
    /// And when it first fought.
    first: [f64; 2],
    health: f64,
    ready: u32,
    fought_at: Option<u32>,
}

#[derive(Default)]
pub struct Record {
    giants: BTreeMap<u32, Giant>,
    /// What the hits of every kind of unit took, by side and key.
    pub dealt: BTreeMap<(usize, String), f64>,
    /// Who each unit is, kept once it is gone, as its shells fly on.
    known: BTreeMap<u32, (usize, String)>,
}

fn within(a: [f64; 2], b: [f64; 2], range: f64) -> bool {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) <= range * range
}

impl Record {
    /// Once a tick, of a world that logs its hits.
    pub fn look(&mut self, world: &SimWorld) {
        let tick = world.current_tick;
        if tick.is_multiple_of(LOOK_TICKS) {
            let new = world.units.iter().rev().take_while(|(id, _)| !self.known.contains_key(&id.0)).count();
            for &(id, entity) in &world.units[world.units.len() - new..] {
                if let (Ok(stats), Ok(unit)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity)) {
                    self.known.insert(id.0, (stats.team.index(), world.blueprints.get(world.blueprints.base(unit.0)).key.clone()));
                }
            }
        }
        for hit in world.hits() {
            let Some(unit) = hit.blueprint.map(|unit| world.blueprints.get(unit)) else { continue };
            let share = hit.taken.to_num::<f64>() / hit.of.to_num::<f64>().max(1.0);
            let mass = unit.mass.to_num::<f64>() * share;
            let by = hit.by.and_then(|by| self.known.get(&by.0).cloned());
            if let Some(giant) = self.giants.get_mut(&hit.target.0) {
                *giant.taken.entry(by.as_ref().map_or("unknown", |(_, key)| key.as_str()).to_string()).or_default() += share;
                giant.fought_at = Some(tick);
            }
            let Some((side, key)) = by else { continue };
            if side == hit.team.index() {
                continue;
            }
            *self.dealt.entry((side, key)).or_default() += mass;
            if let Some(giant) = hit.by.and_then(|by| self.giants.get_mut(&by.0)) {
                let kind = kind_of(unit);
                giant.dealt[kind] += mass;
                if kind != 6 {
                    giant.hits += 1;
                    giant.health_taken += hit.taken.to_num::<f64>();
                }
                giant.fought_at = Some(tick);
            }
        }
        let looks = tick.is_multiple_of(LOOK_TICKS);
        if looks {
            self.find(world);
        }
        for (id, giant) in &mut self.giants {
            if giant.died || giant.last + LOOK_TICKS < tick {
                continue;
            }
            let Some(entity) = world.unit_entity(sim_core::sim::components::SimId(*id)) else {
                giant.died = true;
                continue;
            };
            giant.last = tick;
            if let Ok(combat) = world.ecs.get::<&Combat>(entity) {
                giant.shots += u32::from(combat.ticks_until_ready > giant.ready);
                giant.ready = combat.ticks_until_ready;
            }
            giant.credited = world.ecs.get::<&Veterancy>(entity).map_or(0, |veterancy| veterancy.experience.to_num());
            if looks {
                if let Ok(health) = world.ecs.get::<&Health>(entity) {
                    giant.health = health.current.to_num::<f64>() / health.max.to_num::<f64>();
                }
                look_round(world, entity, giant, tick);
            }
        }
    }

    /// Each finished T4 land unit, once.
    fn find(&mut self, world: &SimWorld) {
        for &(id, entity) in &world.units {
            if self.giants.contains_key(&id.0) {
                continue;
            }
            let Some((side, key)) = self.known.get(&id.0) else { continue };
            let Ok(unit) = world.ecs.get::<&Blueprinted>(entity).map(|unit| world.blueprints.get(unit.0)) else { continue };
            if unit.tier != 4 || kind_of(unit) != 1 || world.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            self.giants.insert(id.0, Giant { side: *side, key: key.clone(), born: world.current_tick, last: world.current_tick, ..Giant::default() });
        }
    }

    /// A line for each, as `roster_trial` says at its top.
    pub fn lines(&self, name: &str, seed: u64, factions: &[String; 2], ticks: u32) -> String {
        let mut out = String::new();
        for giant in self.giants.values() {
            let _ = write!(out, "t4\t{name}\t{seed}\t{}\t{}\t{}\t{}\t{ticks}", giant.side, factions[giant.side], factions[1 - giant.side], giant.key);
            let _ = write!(out, "\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{}", giant.born, giant.last, u8::from(giant.died), giant.health, giant.idle, giant.in_reach, giant.fighting, giant.shots, giant.credited);
            let _ = write!(out, "\t{}\t{:.0}", giant.hits, giant.health_taken);
            for dealt in giant.dealt {
                let _ = write!(out, "\t{dealt:.0}");
            }
            let looks = f64::from(giant.fighting / LOOK_TICKS).max(1.0);
            let _ = write!(out, "\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t", giant.first[0], giant.first[1], giant.round_it[0] / looks, giant.round_it[1] / looks);
            let taken: Vec<String> = giant.taken.iter().map(|(key, share)| format!("{key}={share:.3}")).collect();
            let _ = writeln!(out, "{}", taken.join(","));
        }
        out
    }

    /// The names of a line's fields, for what reads them.
    pub fn header() -> String {
        let kinds: Vec<String> = KINDS.iter().map(|kind| format!("dealt_{kind}")).collect();
        format!("t4_fields\tmap\tseed\tside\tfaction\tfoe\tunit\tticks\tborn\tlast\tdied\thealth\tidle\tin_reach\tfighting\tshots\tcredited\thits\thealth_taken\t{}\tfirst_with\tfirst_against\twith\tagainst\ttaken\n", kinds.join("\t"))
    }
}

/// What it is doing, and the army and defenses of both sides round it while it fights.
fn look_round(world: &SimWorld, entity: hecs::Entity, giant: &mut Giant, tick: u32) {
    let place = |entity: hecs::Entity| world.ecs.get::<&Position>(entity).ok().map(|at| [at.0.x.to_num::<f64>(), at.0.y.to_num::<f64>()]);
    let (Some(here), Ok(combat)) = (place(entity), world.ecs.get::<&Combat>(entity)) else { return };
    let reach = combat.range.to_num::<f64>();
    let fighting = giant.fought_at.is_some_and(|at| tick - at < 50);
    if world.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Idle) {
        giant.idle += LOOK_TICKS;
    }
    let (mut round_it, mut in_reach) = ([0.0; 2], false);
    for &(_, other) in &world.units {
        let (Ok(stats), Ok(unit), Some(there)) = (world.ecs.get::<&UnitStats>(other), world.ecs.get::<&Blueprinted>(other), place(other)) else { continue };
        let unit = world.blueprints.get(unit.0);
        let kind = kind_of(unit);
        let enemy = stats.team.index() != giant.side;
        in_reach |= enemy && kind != 6 && kind != 5 && within(here, there, reach);
        if fighting && other != entity && (kind <= 2 || kind == 4) && unit.weapon.is_some() && within(here, there, ROUND_IT) {
            let share = world.ecs.get::<&Health>(other).map_or(1.0, |health| health.current.to_num::<f64>() / health.max.to_num::<f64>());
            round_it[usize::from(enemy)] += unit.mass.to_num::<f64>() * share;
        }
    }
    giant.in_reach += u32::from(in_reach) * LOOK_TICKS;
    if fighting {
        if giant.fighting == 0 {
            giant.first = round_it;
        }
        giant.fighting += LOOK_TICKS;
        giant.round_it = [giant.round_it[0] + round_it[0], giant.round_it[1] + round_it[1]];
    }
}
