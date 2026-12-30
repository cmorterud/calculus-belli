//! The Breakers' Union's Cleaver, its T4 bot (the design owner's ask and pick, 2026-12-30): two rail
//! guns that each fire one great shot every three seconds. It kills what is big, and massed cheap
//! tanks bring it down; the Courser is its opposite.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored, one, Side};
use sim_core::sim::blueprints::{BlueprintDb, UnitClass};
use sim_core::sim::components::MoveClass;

#[test]
fn only_the_breakers_field_the_cleaver() {
    let db = BlueprintDb::standard();
    let cleaver = db.get(db.id("cleaver"));
    for faction in db.factions() {
        assert_eq!(cleaver.fielded_by(faction.id), faction.key == "breakers", "{}", faction.key);
    }
    let owner = db.find_faction("breakers").expect("a faction");
    for builder in ["command_rig", "t3_engineer"] {
        assert!(db.builds_for(db.id(builder), owner).any(|made| made == cleaver.id), "their {builder} raises it");
    }
    assert_eq!((cleaver.class, cleaver.movement), (UnitClass::Bot, MoveClass::Land), "it walks, and does not cross water");
    let line = db.get(db.id("t3_heavy_walker"));
    assert_eq!(cleaver.speed, line.speed, "it keeps pace with the T3 line");
    let gun = cleaver.weapon.expect("armed");
    assert!(gun.damage > line.health, "one shot kills a Heavy Walker");
    assert_eq!(cleaver.extra_weapons.iter().filter(|weapon| weapon.damage == gun.damage).count(), 1, "a pair of them");
}

/// At equal cost, at what energy is worth at T4.
#[test]
fn it_beats_what_is_big_and_cheap_tanks_and_bombers_beat_it() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str| {
        let enemy = one(&db, key);
        let count = (cost_at(db.get(db.id("cleaver")), 4) / cost_at(db.get(enemy.unit), 4)).round().max(1.0) as u32;
        let result = mirrored(&db, one(&db, "cleaver"), Side { count, ..enemy }, 1.0);
        println!("against {count} {key}: {:+.2} in {:.0} s", result.score, result.seconds);
        result.score
    };
    for big in ["t3_heavy_walker", "t3_siege_walker", "rampart", "courser", "isobath"] {
        assert!(against(big) > 0.2, "{big}");
    }
    for small in ["t2_heavy_tank", "t1_medium_tank", "t3_strategic_bomber", "t3_heavy_gunship"] {
        assert!(against(small) < -0.3, "{small}");
    }
}
