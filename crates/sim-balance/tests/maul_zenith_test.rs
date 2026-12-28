//! The Breakers' Union's Maul, its T3 tank in the Heavy Walker's place, and the Survey Directorate's
//! Zenith, its T3 missile cruiser (`[missile_cruiser]` in data/balance_targets.toml): both the
//! design owner's, 2026-12-28.

use std::sync::Arc;

use sim_balance::balance::{cost, cost_at, derive_missile_cruiser, mirrored, mirrored_on, one, siege_on, Field, Side, Tactics, T2_POSITION};
use sim_core::sim::blueprints::{Blueprint, BlueprintDb};
use sim_core::sim::grounds::Ground;

fn unit<'a>(db: &'a BlueprintDb, key: &str) -> &'a Blueprint {
    db.get(db.id(key))
}

#[test]
fn each_is_one_factions_and_its_yards_build_it() {
    let db = BlueprintDb::standard();
    for (key, faction, builders) in [("t3_maul", "breakers", ["land_factory_t3", "land_factory_t3_support"]), ("t3_zenith", "directorate", ["naval_factory_t3", "naval_factory_t3_support"])] {
        let its = unit(&db, key);
        for entry in db.factions() {
            assert_eq!(its.fielded_by(entry.id), entry.key == faction, "{} and {key}", entry.key);
        }
        let owner = db.find_faction(faction).expect("its faction");
        for builder in builders {
            assert!(db.builds_for(db.id(builder), owner).any(|made| made == its.id), "their {builder} builds {key}");
        }
    }
    // The Maul stands in for the Heavy Walker: every faction has one or the other.
    for entry in db.factions() {
        assert_ne!(unit(&db, "t3_maul").fielded_by(entry.id), unit(&db, "t3_heavy_walker").fielded_by(entry.id), "{} has one heavy line unit", entry.key);
    }
}

#[test]
fn the_maul_costs_and_moves_as_the_heavy_walker_and_hits_harder_without_a_shield() {
    let db = Arc::new(BlueprintDb::standard());
    let (maul, walker) = (unit(&db, "t3_maul"), unit(&db, "t3_heavy_walker"));
    assert_eq!((maul.mass, maul.energy, maul.build_time, maul.speed), (walker.mass, walker.energy, walker.build_time, walker.speed));
    assert!(maul.shield.is_none() && walker.shield.is_some());
    let (its, theirs) = (maul.weapon.expect("a gun"), walker.weapon.expect("a gun"));
    assert_eq!(its.range, theirs.range);
    assert!(its.damage > theirs.damage * 3, "one hard shot in place of a stream of small ones");
    // Wasted on what one shot more than kills: at equal cost it does worse against Medium Tanks.
    let count = |key: &str| (3600.0 / cost(unit(&db, key))).round() as u32;
    let side = |key: &str| Side { unit: db.id(key), count: count(key), tactics: Tactics::AttackMove };
    let against = |key: &str| mirrored(&db, side(key), side("t1_medium_tank"), 1.0).score;
    assert!(against("t3_maul") < against("t3_heavy_walker") - 0.2, "Medium Tanks in numbers hold it better than they hold Heavy Walkers");
}

#[test]
fn the_zenith_is_what_its_rule_derives() {
    let db = BlueprintDb::standard();
    let (derived, price) = derive_missile_cruiser(&db);
    let numbers = |unit: &Blueprint| {
        let missiles = unit.weapon.expect("missiles");
        (unit.mass, unit.energy, unit.build_time, unit.health, unit.speed, unit.radar, missiles.range, missiles.min_range, missiles.damage, missiles.reload_ticks, missiles.salvo.map(|salvo| (salvo.shots, salvo.ticks)))
    };
    let (its, wanted) = (unit(&db, "t3_zenith"), unit(&derived, "t3_zenith"));
    assert_eq!(numbers(its), numbers(wanted), "run --balance-derive missile-cruiser and copy its numbers");
    assert!((price / cost_at(its, 3) - 1.0).abs() < 0.01, "it costs what the list sells it for");
}

#[test]
fn the_zenith_breaks_a_shore_position_and_loses_to_ships_at_sea() {
    let db = Arc::new(BlueprintDb::standard());
    let zenith = unit(&db, "t3_zenith");
    assert!(zenith.weapon.expect("missiles").range > unit(&db, "t3_battleship").weapon.expect("guns").range, "it reaches past every gun afloat");
    let siege = siege_on(&db, Field::new(Ground::Shore, 3), &[Side { count: 1, ..one(&db, "t3_zenith") }], T2_POSITION);
    assert!(siege.broken && siege.losses == 0.0 && siege.seconds < 90.0, "one breaks a T2 position from out of reach: {:.0} s, {:.2} lost", siege.seconds, siege.losses);
    // Its missiles do not home in, so ships that move are not what they are for.
    for other in ["t3_battleship", "t3_battlecruiser", "t2_cruiser"] {
        let count = (4.0 * cost_at(zenith, 3) / cost_at(unit(&db, other), 3)).round() as u32;
        let score = mirrored_on(&db, Field::new(Ground::Water, 3), &[Side { count: 4, ..one(&db, "t3_zenith") }], &[Side { count, ..one(&db, other) }], 1.0).score;
        assert!(score < -0.2, "four against {count} {other}: {score:+.2}");
    }
}
