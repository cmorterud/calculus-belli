//! The Garrison Corps' Bulwark, its T3 mobile shield (the design owner, 2026-12-12): the Mobile
//! Shield Generator's rules a tier up. Its dome holds off one Heavy Walker as long as the Mobile
//! Shield Generator's holds off one Heavy Tank (the design owner's pick, 2026-12-19), keeps the T2
//! dome's shares, and costs the strength it adds to the T3 land army.

use sim_balance::balance::damage_per_second;
use sim_balance::price_list;
use sim_core::sim::blueprints::{Blueprint, BlueprintDb};

fn unit<'a>(db: &'a BlueprintDb, key: &str) -> &'a Blueprint {
    db.get(db.id(key))
}

fn assert_near(what: &str, got: f64, want: f64, tolerance: f64) {
    assert!((got / want - 1.0).abs() <= tolerance, "{what}: {got:.3}, want {want:.3} within {:.1}%", tolerance * 100.0);
}

#[test]
fn only_the_garrison_fields_it_from_its_t3_land_factory() {
    let db = BlueprintDb::standard();
    let garrison = db.find_faction("garrison").expect("the Garrison Corps");
    let bulwark = unit(&db, "t3_bulwark");
    for faction in db.factions() {
        assert_eq!(bulwark.fielded_by(faction.id), faction.id == garrison, "{} and the Bulwark", faction.key);
        assert!(unit(&db, "t2_mobile_shield").fielded_by(faction.id), "{} keeps the Mobile Shield Generator", faction.key);
    }
    for factory in ["land_factory_t3", "land_factory_t3_support"] {
        assert!(db.builds_for(db.id(factory), garrison).any(|made| made == bulwark.id), "the Garrison's {factory} builds it");
    }
}

#[test]
fn its_dome_holds_a_heavy_walker_as_long_as_the_t2_dome_holds_a_heavy_tank() {
    let db = BlueprintDb::standard();
    let (bulwark, small) = (unit(&db, "t3_bulwark"), unit(&db, "t2_mobile_shield"));
    let (dome, small_dome) = (bulwark.shield.expect("a dome"), small.shield.expect("a dome"));
    let seconds = |health: f64, by: &str| health / damage_per_second(&unit(&db, by).weapon.expect("a gun"));
    let held = seconds(dome.health.to_num(), "t3_heavy_walker");
    let small_held = seconds(small_dome.health.to_num(), "t2_heavy_tank");
    assert!((held - small_held).abs() < 0.5, "it holds a Heavy Walker {held:.1} s, the T2 dome a Heavy Tank {small_held:.1} s");
    assert!((30.0..40.0).contains(&held), "about 35 seconds, not {held:.1}");
    let share = |shield: sim_core::sim::blueprints::ShieldDef| shield.regen_per_tick.to_num::<f64>() / shield.health.to_num::<f64>();
    assert_near("its regeneration's share of its health", share(dome), share(small_dome), 0.01);
    let upkeep = |shield: sim_core::sim::blueprints::ShieldDef| shield.upkeep.to_num::<f64>() / shield.regen_per_tick.to_num::<f64>();
    assert_near("its upkeep a point regenerated", upkeep(dome), upkeep(small_dome), 0.01);
    let reach = |unit: &Blueprint| unit.shield.expect("a dome").radius.to_num::<f64>() / unit.radius.to_num::<f64>();
    assert_near("its reach over its radius", reach(bulwark), reach(small), 0.01);
    assert_eq!(dome.recharge_ticks, small_dome.recharge_ticks);
}

#[test]
fn it_costs_the_strength_its_dome_adds_to_the_t3_land_army() {
    let db = BlueprintDb::standard();
    let pricing = price_list::shield_price(&db, "t3_bulwark").expect("the list prices its dome");
    assert_eq!(pricing.group, "t3_land_army");
    assert!(pricing.drift().abs() < 0.01, "it costs {:.1}, its dome adds {:.1}", pricing.actual, pricing.list);
}
