//! T4 artillery, one a faction (`[game_enders]` in data/balance_targets.toml, the design owner,
//! 2026-12-30): it costs more than the Heavy Artillery Installation, reaches across the largest
//! map, breaks a shielded T3 base alone in minutes, and can be destroyed.

use std::sync::Arc;

use sim_balance::balance::artillery_arc;
use sim_core::math::fp::fp_int;
use sim_core::sim::blueprints::{Blueprint, BlueprintDb, Res, WeaponDef, TICKS_PER_SECOND};
use sim_core::sim::components::{SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::grounds::Ground;

fn targets() -> toml::Table {
    sim_balance::balance::TARGETS.parse().expect("data/balance_targets.toml is valid")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

/// Each faction's key with its piece's.
fn pieces() -> Vec<(String, String)> {
    targets()["game_enders"]["units"].as_table().expect("[game_enders] units").iter().map(|(faction, unit)| (faction.clone(), unit.as_str().expect("a unit").to_string())).collect()
}

fn gun(unit: &Blueprint) -> WeaponDef {
    unit.weapon.expect("it has a gun")
}

#[test]
fn each_faction_builds_its_own() {
    let db = BlueprintDb::standard();
    assert_eq!(pieces().len(), db.factions().len(), "one for every faction");
    assert_eq!(db.iter().filter(|unit| unit.is_game_ender()).count(), pieces().len(), "and no other T4 structure");
    for (owner, key) in pieces() {
        let unit = db.get(db.id(&key));
        assert!(unit.is_game_ender() && unit.has_powered_gun(), "{key}");
        for faction in db.factions() {
            assert_eq!(unit.fielded_by(faction.id), faction.key == owner, "{} and {key}", faction.key);
        }
        let owner = db.find_faction(&owner).expect("a faction");
        for builder in ["command_rig", "t3_engineer"] {
            assert!(db.builds_for(db.id(builder), owner).any(|made| made == unit.id), "their {builder} builds {key}");
        }
    }
}

#[test]
fn it_is_the_heavy_artillery_installation_outdone() {
    let db = BlueprintDb::standard();
    let table = targets();
    let wanted = &table["game_enders"];
    let installation = db.get(db.id("t3_artillery"));
    let power = db.get(db.id("power_generator_t3")).energy_income.to_num::<f64>() * number(&wanted["power_generators"]);
    let reach = number(&wanted["map_side"]) * std::f64::consts::SQRT_2;
    let bomb = gun(db.get(db.id("t3_strategic_bomber"))).damage.to_num::<f64>();
    let bombs = number(&wanted["strategic_bombs"]);
    let warhead = gun(db.get(db.id("strategic_missile_launcher")));
    let commander = db.get(db.id("command_rig")).health.to_num::<f64>();
    let factory = db.iter().filter(|unit| unit.is_factory() && unit.tier == 3 && !unit.on_water).map(|unit| unit.health.to_num::<f64>()).fold(0.0, f64::max);
    for (_, key) in pieces() {
        let unit = db.get(db.id(&key));
        let weapon = gun(unit);
        let mass = unit.mass.to_num::<f64>();
        assert_eq!(mass, number(&wanted["materiel"]), "{key}'s materiel");
        assert!(unit.mass > installation.mass && weapon.range > gun(installation).range);
        for (what, own, theirs) in [("energy", unit.energy, installation.energy), ("build time", unit.build_time, installation.build_time)] {
            let share = own.to_num::<f64>() / mass / (theirs.to_num::<f64>() / installation.mass.to_num::<f64>());
            assert!((share - 1.0).abs() < 0.001, "{key}'s {what} is {share:.4} of the installation's, a materiel");
        }
        assert!((unit.upkeep.to_num::<f64>() / power - 1.0).abs() < 0.001, "{key} runs on {} a tick, not {power}", unit.upkeep);
        let range = weapon.range.to_num::<f64>();
        assert!((reach..reach * 1.005).contains(&range), "{key} reaches {range}, corner to corner is {reach:.0}");
        assert_eq!(weapon.min_range, gun(installation).min_range);
        assert_eq!(weapon.arc_permille, artillery_arc(&key), "{key}'s arc");
        let health = unit.health.to_num::<f64>();
        assert!((health - bomb * (bombs - 0.5)).abs() <= 0.5, "{key}'s {health} is the middle of what {bombs} bombs of {bomb} destroy");
        assert!(warhead.inner_damage.to_num::<f64>() > health, "a strategic missile destroys {key}");
    }
    for key in wanted["spares_commander"].as_array().expect("a list").iter().map(|key| key.as_str().expect("a unit")) {
        let weapon = gun(db.get(db.id(key)));
        // Every shell of the inner ring reaches what it closes on.
        let inner = weapon.rings.iter().last();
        assert!(inner.is_none_or(|ring| ring.radius <= weapon.splash_radius));
        let hit = weapon.damage.to_num::<f64>() * f64::from(inner.map_or(1, |ring| ring.shells));
        assert!(hit >= factory && hit < commander, "{key} hits for {hit}: a T3 factory has {factory}, a commander {commander}");
        assert!((hit - (factory + commander) / 2.0).abs() < 10.0, "{key} hits for {hit}, not halfway from {factory} to {commander}");
    }
}

/// Minutes for one piece to destroy every structure of the test base, under its shields, with
/// nobody repairing it.
fn minutes_to_clear_the_base(key: &str, seed: u64) -> f64 {
    let scenarios: toml::Table = include_str!("../../../data/scenarios.toml").parse().expect("valid scenarios");
    let scenario = scenarios["scenario"].as_array().expect("a list").iter().find(|scenario| scenario["id"].as_str() == Some("t3_artillery_installations_against_a_base")).expect("the test base");
    let standard = BlueprintDb::standard();
    // On a small map, so with a short least range: the time is the shells' and not the flight's.
    let db = Arc::new(standard.with_unit(standard.id(key), |unit| unit.weapon.as_mut().expect("a gun").min_range = fp_int(300)));
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = Ground::Land.world(config, seed);
    world.blueprints = Arc::clone(&db);
    for economy in &mut world.economies {
        for value in [&mut economy.base_energy_capacity, &mut economy.energy_capacity, &mut economy.energy] {
            *value = Res::from_num(100_000_000);
        }
    }
    let base: Vec<SimId> = scenario["red"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|unit| {
            let cell = unit.get("cell")?.as_array().expect("a cell");
            let at = |index: usize| cell[index].as_integer().expect("a cell") as u32;
            Some(world.spawn_finished_structure(db.id(unit["unit"].as_str().expect("a unit")), Team::Red, at(0), at(1)).expect("room"))
        })
        .collect();
    assert!(base.len() > 20, "a whole base");
    world.spawn_finished_structure(db.id(key), Team::Blue, 14, 104).expect("room");
    for tick in 0..6_000_u32 {
        world.advance_tick(&[]);
        if tick % 10 == 0 && base.iter().all(|&id| world.unit_entity(id).is_none()) {
            return f64::from(tick) / (60 * TICKS_PER_SECOND) as f64;
        }
    }
    f64::INFINITY
}

#[test]
fn each_breaks_a_shielded_base_alone() {
    let table = targets();
    let window: Vec<f64> = table["game_enders"]["clears_base_minutes"].as_array().expect("a window").iter().map(number).collect();
    std::thread::scope(|scope| {
        for (_, key) in pieces() {
            let window = &window;
            scope.spawn(move || {
                let mut minutes: Vec<f64> = (1..=3).map(|seed| minutes_to_clear_the_base(&key, seed)).collect();
                minutes.sort_by(f64::total_cmp);
                println!("{key}: {minutes:.1?} minutes");
                assert!((window[0]..=window[1]).contains(&minutes[1]), "{key} takes {minutes:.1?} minutes, not {window:?}");
            });
        }
    });
}
