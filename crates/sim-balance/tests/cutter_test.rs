//! The Breakers' Union's Cutter, its raider at sea (`[sea_raider]` in data/balance_targets.toml, the
//! design owner's pick, 2026-12-22): a fast ship with a gun and nothing else, in the place of the
//! Escort Corvette it does without. It stands to the Destroyer as the Light Walker does to the
//! Medium Tank, and the Destroyer beats it at equal cost as the tank does the walker.

use std::sync::Arc;

use sim_balance::balance::{cost_at, cutters_against_line_ships, derive_cutter, mirrored_on, one, Field, Side};
use sim_core::sim::blueprints::{Blueprint, BlueprintDb};
use sim_core::sim::grounds::Ground;

fn unit<'a>(db: &'a BlueprintDb, key: &str) -> &'a Blueprint {
    db.get(db.id(key))
}

/// The score of this many Cutters against so many of `other`, on open water.
fn fight(db: &Arc<BlueprintDb>, cutters: u32, count: u32, other: &str) -> f64 {
    let (ours, theirs) = (Side { count: cutters, ..one(db, "t2_cutter") }, Side { count, ..one(db, other) });
    mirrored_on(db, Field::new(Ground::Water, 2), &[ours], &[theirs], 1.0).score
}

#[test]
fn only_the_breakers_field_it_and_it_has_a_gun_and_nothing_else() {
    let db = BlueprintDb::standard();
    let breakers = db.find_faction("breakers").expect("the Breakers' Union");
    let cutter = unit(&db, "t2_cutter");
    for faction in db.factions() {
        assert_eq!(cutter.fielded_by(faction.id), faction.id == breakers, "{} and the Cutter", faction.key);
    }
    for factory in ["naval_factory_t2", "naval_factory_t2_support", "naval_factory_t3", "naval_factory_t3_support"] {
        assert!(db.builds_for(db.id(factory), breakers).any(|made| made == cutter.id), "the Breakers' {factory} builds it");
    }
    // The design owner, 2026-12-22: no ship that is essentially an engineer.
    assert_eq!(cutter.build_power, 0, "it has no build power");
    assert!(cutter.extra_weapons.is_empty() && cutter.shield.is_none(), "one gun, and no dome");
}

#[test]
fn it_is_what_its_rule_derives() {
    let db = BlueprintDb::standard();
    let (derived, _) = derive_cutter(&db);
    let (its, wanted) = (unit(&db, "t2_cutter"), unit(&derived, "t2_cutter"));
    let numbers = |unit: &Blueprint| {
        let gun = unit.weapon.expect("a gun");
        (unit.mass, unit.energy, unit.build_time, unit.health, unit.speed, gun.range, gun.reload_ticks, gun.damage)
    };
    assert_eq!(numbers(its), numbers(wanted), "run --balance-derive counters and copy its numbers");
}

#[test]
fn destroyers_beat_it_and_it_beats_cruisers() {
    let db = Arc::new(BlueprintDb::standard());
    // `[counters]`: a designed winner keeps between these shares of its fleet at equal cost.
    let kept = -cutters_against_line_ships(&db);
    assert!((0.40..=0.70).contains(&kept), "Destroyers keep {kept:.2} of their fleet against an equal cost of Cutters");
    let equal = |other: &str| (10.0 * cost_at(unit(&db, "t2_cutter"), 2) / cost_at(unit(&db, other), 2)).round() as u32;
    let cruisers = fight(&db, 10, equal("t2_cruiser"), "t2_cruiser");
    assert!(cruisers >= 0.40, "it keeps {cruisers:.2} of its fleet against an equal cost of Cruisers");
    // What it cannot fire at beats it: submarines, under the water.
    let submarines = fight(&db, 10, equal("t1_attack_sub"), "t1_attack_sub");
    assert!(submarines <= -0.90, "Attack Submarines against an equal cost of it: {submarines:+.2}");
    // A pair sinks a cruiser left alone.
    assert!(fight(&db, 2, 1, "t2_cruiser") >= 0.40, "two of them against a cruiser alone");
}
