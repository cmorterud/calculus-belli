//! The two T4 ships that were one (the design owner, 2026-12-30: "the dreadnoughts need to not be so
//! much of a mirror of each other"): the Garrison Corps' Dreadnought, whose guns fire as one blow, and
//! the Breakers' Union's Harrow, a torpedo ship.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored_on, one, Field, Side};
use sim_core::sim::blueprints::{Blueprint, BlueprintDb, Targets, WeaponDef};
use sim_core::sim::grounds::Ground;

fn weapons(unit: &Blueprint) -> impl Iterator<Item = &WeaponDef> {
    unit.weapon.iter().chain(&unit.extra_weapons)
}

#[test]
fn the_garrison_fields_the_dreadnought_and_the_breakers_the_harrow() {
    let db = BlueprintDb::standard();
    for (key, owner) in [("dreadnought", "garrison"), ("harrow", "breakers")] {
        let unit = db.get(db.id(key));
        for faction in db.factions() {
            assert_eq!(unit.fielded_by(faction.id), faction.key == owner, "{} and {key}", faction.key);
        }
        let owner = db.find_faction(owner).expect("a faction");
        for builder in ["command_rig", "t3_engineer"] {
            assert!(db.builds_for(db.id(builder), owner).any(|made| made == unit.id), "their {builder} raises {key}");
        }
    }
}

/// The Dreadnought's volley is a Battleship's, as the design owner's targets set it (a commander takes
/// two), and comes sooner. The Harrow is quicker, reaches half as far, and all it has for ships
/// reaches the same.
#[test]
fn one_fires_as_one_blow_and_the_other_closes_in_with_torpedoes() {
    let db = BlueprintDb::standard();
    let (dreadnought, harrow, battleship) = (db.get(db.id("dreadnought")), db.get(db.id("harrow")), db.get(db.id("t3_battleship")));
    let volley = |unit: &Blueprint| weapons(unit).filter(|weapon| weapon.targets == Targets::Ground).map(|weapon| weapon.damage.to_num::<f64>() * f64::from(weapon.salvo.map_or(1, |salvo| salvo.shots))).sum::<f64>();
    let (ours, theirs) = (volley(dreadnought), volley(battleship));
    assert!((theirs * 0.97..=theirs).contains(&ours), "a volley of {ours} for the Battleship's {theirs}");
    let reload = |unit: &Blueprint| unit.weapon.expect("guns").reload_ticks;
    assert!(reload(dreadnought) < reload(battleship));
    assert!(volley(dreadnought) < db.get(db.id("command_rig")).health.to_num::<f64>(), "no one volley destroys a commander");

    let torpedoes: Vec<&WeaponDef> = weapons(harrow).filter(|weapon| weapon.targets == Targets::Naval).collect();
    assert_eq!(torpedoes.iter().map(|weapon| weapon.salvo.map_or(1, |salvo| salvo.shots)).sum::<u32>(), 8, "eight tubes");
    let reach = harrow.weapon.expect("guns").range;
    assert!(torpedoes.iter().all(|weapon| weapon.range == reach), "its torpedoes bear on what its guns stop for");
    assert!(harrow.sonar > reach / 2 && harrow.speed > battleship.speed && harrow.speed > dreadnought.speed);
    assert!(reach * 3 < dreadnought.weapon.expect("guns").range * 2);
}

/// At equal cost, at what energy is worth at T4: submarines, which sink every other T4 ship, lose to
/// the Harrow, Torpedo Bombers sink it, and against the Dreadnought it comes out close.
#[test]
fn the_harrow_sinks_submarines_and_torpedo_bombers_sink_it() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str, foe: &str| {
        let enemy = one(&db, foe);
        let count = (3.0 * cost_at(db.get(db.id(key)), 4) / cost_at(db.get(enemy.unit), 4)).round() as u32;
        let result = mirrored_on(&db, Field::new(Ground::Water, 4), &[Side { count: 3, ..one(&db, key) }], &[Side { count, ..enemy }], 1.0);
        println!("3 {key} against {count} {foe}: {:+.2} in {:.0} s", result.score, result.seconds);
        result.score
    };
    assert!(against("harrow", "t1_attack_sub") > 0.10);
    assert!(against("dreadnought", "t1_attack_sub") < -0.40);
    assert!(against("harrow", "t2_torpedo_bomber") < -0.40);
    assert!(against("harrow", "dreadnought").abs() < 0.45);
}
