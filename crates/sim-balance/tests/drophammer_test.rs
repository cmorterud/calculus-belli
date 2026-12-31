//! The Garrison Corps' Drophammer, its T4 bot (the design owner's ask and pick, 2026-12-31): one
//! colossal gun whose shell bursts wide. It breaks crowds of tanks and walkers, and loses to what is
//! big enough to take the blow, and to large aircraft.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored, one, Side};
use sim_core::sim::blueprints::{BlueprintDb, Targets, UnitClass};
use sim_core::sim::components::MoveClass;

#[test]
fn only_the_garrison_fields_the_drophammer() {
    let db = BlueprintDb::standard();
    let drophammer = db.get(db.id("drophammer"));
    for faction in db.factions() {
        assert_eq!(drophammer.fielded_by(faction.id), faction.key == "garrison", "{}", faction.key);
    }
    let owner = db.find_faction("garrison").expect("a faction");
    for builder in ["command_rig", "t3_engineer"] {
        assert!(db.builds_for(db.id(builder), owner).any(|made| made == drophammer.id), "their {builder} raises it");
    }
    assert_eq!((drophammer.class, drophammer.movement), (UnitClass::Bot, MoveClass::Land), "it walks, and does not cross water");
    let gun = drophammer.weapon.expect("armed");
    assert!(gun.splash_radius > db.get(db.id("courser")).weapon.expect("armed").splash_radius, "its shell bursts wider than a Courser's");
    assert!(drophammer.extra_weapons.iter().all(|weapon| weapon.targets == Targets::Air), "one gun at the ground");
}

/// At equal cost, at what energy is worth at T4.
#[test]
fn it_breaks_crowds_and_giants_and_bombers_beat_it() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str| {
        let enemy = one(&db, key);
        let count = (cost_at(db.get(db.id("drophammer")), 4) / cost_at(db.get(enemy.unit), 4)).round().max(1.0) as u32;
        let result = mirrored(&db, one(&db, "drophammer"), Side { count, ..enemy }, 1.0);
        println!("against {count} {key}: {:+.2} in {:.0} s", result.score, result.seconds);
        result.score
    };
    for crowd in ["t2_heavy_tank", "t1_medium_tank", "t3_heavy_walker", "t3_maul"] {
        assert!(against(crowd) > 0.2, "{crowd}");
    }
    for giant in ["cleaver", "isobath", "t3_strategic_bomber", "t3_heavy_gunship"] {
        assert!(against(giant) < -0.3, "{giant}");
    }
}
