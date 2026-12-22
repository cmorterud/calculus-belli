//! The Breakers' Union's Courser, its own T4 unit (the design owner, 2026-12-22): a fast hovering
//! raider with lasers, that crosses land and water. The Breakers field it in the Rampart's place.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored, one, Side};
use sim_core::sim::blueprints::{BlueprintDb, WeaponKind};
use sim_core::sim::components::MoveClass;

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
    assert_eq!(courser.weapon.expect("armed").kind, WeaponKind::Laser);
    assert_eq!(courser.build_power, 0, "it is a raider, not an engineer");
    let line = db.get(db.id("t3_heavy_walker"));
    let reach = |unit: &sim_core::sim::blueprints::Blueprint| unit.weapon.expect("armed").range;
    assert!(courser.speed > line.speed && reach(courser) > reach(line), "it outruns and outreaches the T3 line");
}

/// At equal cost, at what energy is worth at T4, it breaks a line of the heaviest turrets, and what flies over its lasers beats it.
#[test]
fn it_breaks_point_defenses_and_heavy_gunships_break_it() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str| {
        let enemy = one(&db, key);
        let count = (cost_at(db.get(db.id("courser")), 4) / cost_at(db.get(enemy.unit), 4)).round() as u32;
        let result = mirrored(&db, one(&db, "courser"), Side { count, ..enemy }, 1.0);
        println!("against {count} {key}: {:+.2} in {:.0} s", result.score, result.seconds);
        result.score
    };
    assert!(against("t3_heavy_point_defense") > 0.0);
    assert!(against("t3_heavy_gunship") < -0.40);
    assert!(against("t3_heavy_walker") > 0.0);
}
