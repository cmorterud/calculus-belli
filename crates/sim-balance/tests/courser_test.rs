//! The Breakers' Union's Courser, its own T4 unit (the design owner, 2026-12-22): a fast hovering
//! raider that crosses land and water. The Breakers field it in the Rampart's place. Its four guns'
//! shells burst (2026-12-30, in place of lasers), so it beats masses of small units and loses to what
//! is big, Battleships among them.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored_on, one, Field, Side};
use sim_core::sim::blueprints::{BlueprintDb, WeaponKind};
use sim_core::sim::components::MoveClass;
use sim_core::sim::grounds::Ground;

#[test]
fn the_breakers_field_the_courser_and_only_the_garrison_the_rampart() {
    let db = BlueprintDb::standard();
    for (key, owner) in [("courser", "breakers"), ("rampart", "garrison")] {
        let unit = db.get(db.id(key));
        for faction in db.factions() {
            assert_eq!(unit.fielded_by(faction.id), faction.key == owner, "{} and {key}", faction.key);
        }
        let owner = db.find_faction(owner).expect("a faction");
        for builder in ["command_rig", "t3_engineer"] {
            assert!(db.builds_for(db.id(builder), owner).any(|made| made == unit.id), "their {builder} raises {key}");
        }
    }
    let courser = db.get(db.id("courser"));
    assert_eq!(courser.movement, MoveClass::Hover);
    let guns: Vec<_> = courser.weapon.iter().chain(&courser.extra_weapons).filter(|weapon| weapon.splash_radius > 0).collect();
    assert_eq!(guns.len(), 4, "four guns whose shells burst");
    assert!(guns.iter().all(|gun| gun.kind == WeaponKind::Shell));
    assert_eq!(courser.build_power, 0, "it is a raider, not an engineer");
    let line = db.get(db.id("t3_heavy_walker"));
    let reach = |unit: &sim_core::sim::blueprints::Blueprint| unit.weapon.expect("armed").range;
    assert!(courser.speed > line.speed && reach(courser) > reach(line), "it outruns and outreaches the T3 line");
}

/// Its score against an equal cost, at what energy is worth at T4.
fn against(db: &Arc<BlueprintDb>, ground: Ground, key: &str) -> f64 {
    let enemy = one(db, key);
    let count = (cost_at(db.get(db.id("courser")), 4) / cost_at(db.get(enemy.unit), 4)).round().max(1.0) as u32;
    let result = mirrored_on(db, Field::new(ground, 4), &[one(db, "courser")], &[Side { count, ..enemy }], 1.0);
    println!("against {count} {key}: {:+.2} in {:.0} s", result.score, result.seconds);
    result.score
}

/// It breaks a line of the heaviest turrets and masses of tanks, and what flies over its guns beats it.
#[test]
fn it_breaks_masses_and_point_defenses_and_heavy_gunships_break_it() {
    let db = Arc::new(BlueprintDb::standard());
    assert!(against(&db, Ground::Land, "t3_heavy_point_defense") > 0.0);
    assert!(against(&db, Ground::Land, "t3_heavy_gunship") < -0.40);
    assert!(against(&db, Ground::Land, "t3_heavy_walker") > 0.0);
    assert!(against(&db, Ground::Land, "t2_heavy_tank") > 0.5);
    assert!(against(&db, Ground::Land, "t1_medium_tank") > 0.5);
}

/// It crosses water, and is not the answer to ships there as well as to armies ashore (the design
/// owner, 2026-12-30): an equal cost of the T3 ships that fight in the line beats it, even
/// standing to fight rather than backing away.
#[test]
fn the_t3_ships_of_the_line_beat_it_at_sea() {
    let db = Arc::new(BlueprintDb::standard());
    for key in ["t3_battleship", "t3_battlecruiser"] {
        // Three of it, as one is not a whole number of either ship.
        let (ship, courser) = (one(&db, key), one(&db, "courser"));
        let count = (3.0 * cost_at(db.get(courser.unit), 4) / cost_at(db.get(ship.unit), 4)).round() as u32;
        let result = mirrored_on(&db, Field::new(Ground::Water, 4), &[Side { count: 3, ..courser }], &[Side { count, ..ship }], 1.0);
        println!("3 against {count} {key}: {:+.2} in {:.0} s", result.score, result.seconds);
        assert!(result.score < -0.2, "{key}: {:+.2}", result.score);
    }
}
