//! Units that are one faction's each (the design owner, 2026-12-28): the Garrison Corps'
//! Mallet (`balance::t2_land_roles`), the Survey Directorate's Sextant (`[exact_anti_air]`) and the
//! Breakers' Union's Adze (`[strafer]`), which flies in the Heavy Gunship's place; and the Directorate's
//! Plumb (`[dive_bomber]`, 2026-12-29), in the Fighter-Bomber's.

use std::sync::Arc;

use sim_balance::balance::{cost_at, derive_plumb, derive_sextant, mirrored_on, Field, Side, Tactics};
use sim_core::sim::blueprints::{Blueprint, BlueprintDb};
use sim_core::sim::grounds::Ground;

fn unit<'a>(db: &'a BlueprintDb, key: &str) -> &'a Blueprint {
    db.get(db.id(key))
}

/// `first`'s score against an equal cost of `second`, `materiel` a side, on land.
fn equal_cost(db: &Arc<BlueprintDb>, first: &str, second: &str, tier: u8, materiel: f64) -> f64 {
    let side = |key: &str| Side { unit: db.id(key), count: (materiel / cost_at(unit(db, key), tier)).round() as u32, tactics: Tactics::AttackMove };
    mirrored_on(db, Field::new(Ground::Land, tier), &[side(first)], &[side(second)], 1.0).score
}

#[test]
fn each_is_one_factions_and_its_factories_build_it() {
    let db = BlueprintDb::standard();
    for (key, faction, builders) in [
        ("t2_mallet", "garrison", &["land_factory_t2", "land_factory_t2_support", "land_factory_t3", "land_factory_t3_support"][..]),
        ("t3_sextant", "directorate", &["land_factory_t3", "land_factory_t3_support"]),
        ("t2_plumb", "directorate", &["air_factory_t2", "air_factory_t2_support", "air_factory_t3", "air_factory_t3_support"]),
        ("t3_adze", "breakers", &["air_factory_t3", "air_factory_t3_support"]),
    ] {
        let its = unit(&db, key);
        for entry in db.factions() {
            assert_eq!(its.fielded_by(entry.id), entry.key == faction, "{} and {key}", entry.key);
        }
        let owner = db.find_faction(faction).expect("its faction");
        for builder in builders {
            assert!(db.builds_for(db.id(builder), owner).any(|made| made == its.id), "their {builder} builds {key}");
        }
    }
    for entry in db.factions() {
        assert_ne!(unit(&db, "t2_plumb").fielded_by(entry.id), unit(&db, "t2_fighter_bomber").fielded_by(entry.id), "{} has one T2 bomber", entry.key);
        assert_ne!(unit(&db, "t3_adze").fielded_by(entry.id), unit(&db, "t3_heavy_gunship").fielded_by(entry.id), "{} has one heavy attack plane", entry.key);
    }
}

#[test]
fn the_mallet_breaks_heavy_tanks_and_is_wasted_on_light_ones() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str| equal_cost(&db, "t2_mallet", key, 2, 1_800.0);
    let (heavy, light) = (against("t2_heavy_tank"), against("t1_light_walker"));
    assert!(heavy > 0.3, "Heavy Tanks: {heavy:+.2}");
    assert!(light < -0.3, "Light Walkers in numbers: {light:+.2}");
}

#[test]
fn the_sextant_is_what_its_rule_derives() {
    let db = BlueprintDb::standard();
    let derived = derive_sextant(&db);
    let numbers = |unit: &Blueprint| {
        let gun = unit.weapon.expect("its gun");
        (unit.mass, unit.energy, unit.build_time, unit.health, unit.speed, gun.range, gun.reload_ticks, gun.damage)
    };
    assert_eq!(numbers(unit(&db, "t3_sextant")), numbers(unit(&derived, "t3_sextant")), "run --balance-derive swaps and copy its numbers");
}

#[test]
fn the_sextant_is_for_big_aircraft_and_the_flak_for_swarms() {
    let db = Arc::new(BlueprintDb::standard());
    let over_flak = |target: &str| equal_cost(&db, "t3_sextant", target, 3, 4_000.0) - equal_cost(&db, "t2_mobile_flak", target, 3, 4_000.0);
    let (big, swarm) = (over_flak("t3_strategic_bomber"), over_flak("t2_gunship"));
    assert!(big > 0.1, "it is the better buy against Strategic Bombers: {big:+.2}");
    assert!(swarm < -0.1, "and the worse against Gunships: {swarm:+.2}");
}

/// Solving its damage takes minutes, so what [strafer] sets outright is checked here, and that it is
/// about as good a buy as the Heavy Gunship by the fights between factions (factions_test.rs), whose
/// T3 combined arms fly the one against the other.
#[test]
fn the_adze_strafes_for_the_heavy_gunships_cost_with_a_quarter_of_its_health() {
    let db = BlueprintDb::standard();
    let (adze, gunship, bomber) = (unit(&db, "t3_adze"), unit(&db, "t3_heavy_gunship"), unit(&db, "t3_strategic_bomber"));
    assert_eq!((adze.mass, adze.energy, adze.build_time), (gunship.mass, gunship.energy, gunship.build_time));
    assert_eq!(adze.health.to_num::<f64>(), (gunship.health.to_num::<f64>() * 0.25).round());
    assert_eq!(adze.speed, (gunship.speed + bomber.speed) / 2);
    let (rails, gun) = (adze.weapon.expect("rails"), gunship.weapon.expect("a gun"));
    assert_eq!(rails.range, gun.range);
    assert_eq!(adze.extra_weapons, gunship.extra_weapons);
    let flight = adze.flight.expect("it flies");
    assert!(!flight.hovers && gunship.flight.expect("it flies").hovers, "it makes passes where the gunship hovers");
}

#[test]
fn the_plumb_is_what_its_rule_derives() {
    let db = BlueprintDb::standard();
    let derived = derive_plumb(&db);
    let numbers = |unit: &Blueprint| (unit.mass, unit.energy, unit.build_time, unit.health, unit.speed, unit.vision, unit.radar, unit.flight, unit.weapon);
    assert_eq!(numbers(unit(&db, "t2_plumb")), numbers(unit(&derived, "t2_plumb")), "run --balance-derive swaps and copy its numbers");
    assert!(unit(&db, "t2_plumb").extra_weapons.is_empty(), "no guns");
}

/// One bomb for one target: as quick as the Fighter-Bomber through a few Heavy Tanks, and slower
/// through a crowd of light ones, which its bomb takes one at a time.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_plumb_is_for_single_targets_and_the_fighter_bomber_for_crowds() {
    let db = Arc::new(BlueprintDb::standard());
    let seconds = |bomber: &str, target: &str, count: u32| {
        let side = |key: &str, count: u32| Side { unit: db.id(key), count, tactics: Tactics::AttackMove };
        mirrored_on(&db, Field::new(Ground::Land, 2), &[side(bomber, 6)], &[side(target, count)], 1.0).seconds
    };
    let over = |target: &str, count: u32| seconds("t2_plumb", target, count) / seconds("t2_fighter_bomber", target, count);
    let (tough, crowd) = (over("t2_heavy_tank", 8), over("t1_medium_tank", 20));
    assert!(tough < 1.15, "eight Heavy Tanks take it {tough:.2} times as long");
    assert!(crowd > 1.5, "twenty Medium Tanks take it {crowd:.2} times as long");
}
