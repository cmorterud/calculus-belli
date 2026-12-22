//! The Breakers' Union's Shear, its T3 raider (the design owner, 2026-12-22): a fast walker with a
//! gun and nothing else, no building, repairing or reclaiming. It stands to the Heavy Walker as the
//! Light Walker does to the Medium Tank: cheaper, quicker and shorter in reach, beaten by the line
//! in the open, and for what stands alone behind it.

use std::sync::Arc;

use sim_balance::balance::{cost, mirrored, one, t1_land_roles, t3_land_roles, Role, Side, Tactics};
use sim_core::sim::blueprints::{Blueprint, BlueprintDb};

fn unit<'a>(db: &'a BlueprintDb, key: &str) -> &'a Blueprint {
    db.get(db.id(key))
}

/// `count` of it, attack-moving.
fn some(db: &BlueprintDb, key: &str, count: u32) -> Side {
    Side { count, ..one(db, key) }
}

/// As many of it as the T3 fights are priced at (`--balance-derive t3`), handled by these tactics.
fn army(db: &BlueprintDb, key: &str, tactics: Tactics) -> Side {
    Side { count: (3_600.0 / cost(unit(db, key))).round() as u32, tactics, ..one(db, key) }
}

#[test]
fn only_the_breakers_field_it_and_it_builds_nothing() {
    let db = BlueprintDb::standard();
    let breakers = db.find_faction("breakers").expect("the Breakers' Union");
    let shear = unit(&db, "t3_shear");
    for faction in db.factions() {
        assert_eq!(shear.fielded_by(faction.id), faction.id == breakers, "{} and the Shear", faction.key);
    }
    for factory in ["land_factory_t3", "land_factory_t3_support"] {
        assert!(db.builds_for(db.id(factory), breakers).any(|made| made == shear.id), "the Breakers' {factory} builds it");
    }
    // The design owner, 2026-12-22: "just drop reclaim". Reclaiming and repairing take build power.
    assert_eq!(shear.build_power, 0, "it has no build power");
    assert!(shear.builds.is_empty(), "it builds nothing");
}

#[test]
fn it_stands_to_the_heavy_walker_as_the_light_walker_does_to_the_medium_tank() {
    let role = |roles: &[Role], name: &str| roles.iter().find(|role| role.role == name).cloned().unwrap_or_else(|| panic!("a {name} role"));
    let (t1, t3) = (t1_land_roles(), t3_land_roles());
    let (anchor, light, line, shear) = (role(&t1, "line"), role(&t1, "raider"), role(&t3, "line"), role(&t3, "raider"));
    assert_eq!((light.unit, shear.unit), ("t1_light_walker", "t3_shear"));
    for (what, of) in [("cost", (|role| role.cost) as fn(&Role) -> f64), ("time to kill", |role| role.time_to_kill), ("reach", |role| role.range), ("speed", |role| role.speed)] {
        let (its, the_light_walkers) = (of(&shear) / of(&line), of(&light) / of(&anchor));
        assert!((its / the_light_walkers - 1.0).abs() < 1e-9, "its {what} over the line's is {its:.3}, the Light Walker's {the_light_walkers:.3}");
    }
}

/// `[counters]`: a designed winner keeps between these shares of its army at equal cost.
#[test]
fn line_units_beat_it_in_the_open_and_it_beats_what_stands_alone() {
    let db = Arc::new(BlueprintDb::standard());
    let score = |a: Side, b: Side| mirrored(&db, a, b, 1.0).score;
    for line in ["t3_heavy_walker", "t2_heavy_tank"] {
        let kept = -score(army(&db, "t3_shear", Tactics::AttackMove), army(&db, line, Tactics::AttackMove));
        assert!((0.40..=0.70).contains(&kept), "{line} keeps {kept:.2} of its army against an equal cost of Shears");
    }
    for prey in ["t2_mobile_missile_launcher", "t2_mobile_flak"] {
        let kept = score(army(&db, "t3_shear", Tactics::AttackMove), army(&db, prey, Tactics::AttackMove));
        assert!(kept >= 0.40, "it keeps {kept:.2} of its army against an equal cost of {prey}");
    }
    // A raid: three of them on one of these left alone, over before help comes.
    for alone in ["t3_mobile_artillery", "t2_mobile_missile_launcher", "t3_engineer"] {
        let raid = mirrored(&db, some(&db, "t3_shear", 3), one(&db, alone), 1.0);
        assert!(raid.score >= 0.70 && raid.seconds <= 10.0, "three against {alone} alone: {:+.2} in {:.0} s", raid.score, raid.seconds);
    }
}
