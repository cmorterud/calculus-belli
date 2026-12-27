//! The Survey Directorate's Isobath, its T4 unit on land (the design owner's pick, 2026-12-27): a
//! tripod with three lasers, as fast as the T3 line, that walks under the sea unseen.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored, one, Side};
use sim_core::sim::blueprints::{BlueprintDb, WeaponKind};
use sim_core::sim::components::MoveClass;

#[test]
fn only_the_directorate_fields_the_isobath() {
    let db = BlueprintDb::standard();
    let isobath = db.get(db.id("isobath"));
    for faction in db.factions() {
        assert_eq!(isobath.fielded_by(faction.id), faction.key == "directorate", "{}", faction.key);
    }
    let owner = db.find_faction("directorate").expect("a faction");
    for builder in ["command_rig", "t3_engineer"] {
        assert!(db.builds_for(db.id(builder), owner).any(|made| made == isobath.id), "their {builder} raises it");
    }
    assert_eq!(isobath.movement, MoveClass::Seabed);
    let lasers = isobath.weapon.iter().chain(&isobath.extra_weapons).filter(|weapon| weapon.kind == WeaponKind::Laser).count();
    assert_eq!(lasers, 3);
    assert_eq!(isobath.speed, db.get(db.id("t3_heavy_walker")).speed, "it keeps pace with the T3 line");
}

/// At equal cost, at what energy is worth at T4.
#[test]
fn it_beats_the_t3_line_and_strategic_bombers_beat_it() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str| {
        let enemy = one(&db, key);
        let count = (cost_at(db.get(db.id("isobath")), 4) / cost_at(db.get(enemy.unit), 4)).round() as u32;
        let result = mirrored(&db, one(&db, "isobath"), Side { count, ..enemy }, 1.0);
        println!("against {count} {key}: {:+.2} in {:.0} s", result.score, result.seconds);
        result.score
    };
    assert!(against("t3_heavy_walker") > 0.2);
    assert!(against("t3_strategic_bomber") < -0.4);
    println!("{:+.2}", against("t3_heavy_gunship"));
}
