//! Weapons of a faction's own on a shared unit (`[own_weapons]` in data/balance_targets.toml, `own`
//! in data/units.toml, 2026-12-28): the data has what the rules give, and the Breakers' Cruiser
//! keeps to the design owner's rule. `--balance-derive own-weapons` prints them.

use std::sync::Arc;

use sim_balance::balance::{target_number, TARGETS};
use sim_balance::own_weapons::{derive_close_gunship, armed, cruisers_against_aircraft, derive_flak_cruiser, derive_laser_tanks, derive_quick_battleship, derive_ship, derive_stick_bomber, laser_tanks, laser_tanks_against_guns, ships_against_shared, SHIPS};
use sim_core::sim::blueprints::{BlueprintDb, WeaponDef, WeaponKind};

fn same(derived: &BlueprintDb, key: &str) {
    let data = BlueprintDb::standard();
    let own = |db: &BlueprintDb| db.get(db.id(key)).own.clone();
    assert_eq!(own(&data), own(derived), "{key}: copy in what `--balance-derive own-weapons` gives");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_breakers_cruisers_flak_is_what_its_rule_gives() {
    let (derived, over) = derive_flak_cruiser(&BlueprintDb::standard());
    assert!((over - 1.0).abs() < 0.05, "as strong as with missiles on the whole: {over:.3}");
    same(&derived, "t2_cruiser");
}

#[test]
fn the_breakers_battleships_guns_are_what_their_rule_gives() {
    let db = BlueprintDb::standard();
    same(&derive_quick_battleship(&db), "t3_battleship");
    let shared = db.get(db.id("t3_battleship"));
    let a_second = |weapon: &sim_core::sim::blueprints::WeaponDef| weapon.damage.to_num::<f64>() / f64::from(weapon.reload_ticks);
    let own = shared.armed_for("breakers");
    for (own, shared) in own.weapon.iter().chain(&own.extra_weapons).zip(shared.weapon.iter().chain(&shared.extra_weapons)) {
        assert!((a_second(own) / a_second(shared) - 1.0).abs() < 0.005, "the same damage a second");
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_breakers_attack_bombers_stick_is_what_its_rule_gives() {
    let (derived, over) = derive_stick_bomber(&BlueprintDb::standard());
    assert!((over - 1.0).abs() < 0.05, "as quick as with one bomb on the whole: {over:.3}");
    same(&derived, "t1_bomber");
}

/// "The cruiser should still be effective against T3 air ... AA missiles should have a clear edge
/// against T3 air (homing), but the breaker cruiser should be stronger against massed aircraft"
/// (the design owner, 2026-12-28).
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_breakers_cruiser_is_better_against_massed_aircraft_and_less_so_against_t3() {
    let db = BlueprintDb::standard();
    let table: toml::Table = TARGETS.parse().unwrap();
    let rule = &table["own_weapons"]["cruiser"];
    let number = |value: &toml::Value| value.as_float().unwrap();
    let massed: Vec<&str> = rule["massed"].as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
    let share = rule["t3_share"].as_array().unwrap();
    let missiles = cruisers_against_aircraft(&Arc::new(db.clone()));
    let flak = cruisers_against_aircraft(&Arc::new(armed(&db, "t2_cruiser")));
    for ((key, missiles), (_, flak)) in missiles.iter().zip(&flak) {
        let times = flak / missiles;
        if massed.contains(&key.as_str()) {
            assert!(times >= number(&rule["massed_edge_min"]), "{key}: {times:.2} times the missiles'");
        } else {
            assert!((number(&share[0])..=number(&share[1])).contains(&times), "{key}: {times:.2} times the missiles'");
            assert!(*flak > 1.0, "{key}: still worth more than it costs: {flak:.2}");
        }
    }
}

/// "Change one factions tank projectile to a laser beam, but will need a DPS nerf for never missing"
/// (the design owner, 2026-12-29).
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_directorates_tanks_fire_lasers_for_less_damage_and_come_out_even() {
    let db = Arc::new(BlueprintDb::standard());
    let derived = derive_laser_tanks(&db);
    for (key, tier) in laser_tanks() {
        same(&derived, &key);
        let (gun, laser) = (db.get(db.id(&key)).weapon.unwrap(), db.get(db.id(&key)).armed_for("directorate").weapon.unwrap());
        assert_eq!(laser.kind, WeaponKind::Laser);
        let dps = |weapon: &WeaponDef| weapon.damage.to_num::<f64>() / f64::from(weapon.reload_ticks);
        assert!(dps(&laser) < dps(&gun), "{key}: less damage a second for never missing");
        let score = laser_tanks_against_guns(&db, &key, tier);
        assert!(score.abs() <= target_number("counters", "even_margin"), "{key} against the other factions': {score:+.3}");
    }
}

/// "Shorter reach but a third more damage" (the design owner's pick, 2026-12-29).
#[test]
fn the_breakers_gunships_gun_is_what_its_rule_gives() {
    same(&derive_close_gunship(&BlueprintDb::standard()), "t2_gunship");
}

/// The Breakers' Frigate, "two quick guns, shorter reach, more damage", and the Survey Directorate's
/// Attack Submarine, "one heavy torpedo at a time, longer reach" (the design owner's pick, 2026-12-29).
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn the_t1_ships_weapons_are_what_their_rules_give_and_come_out_even() {
    let db = Arc::new(BlueprintDb::standard());
    for (name, key) in SHIPS.into_iter().zip(["t1_frigate", "t1_attack_sub"]) {
        same(&derive_ship(&db, name), key);
        let score = ships_against_shared(&db, name);
        assert!(score.abs() <= target_number("counters", "even_margin"), "{key} against the other factions': {score:+.3}");
    }
    let (gun, own) = (db.get(db.id("t1_frigate")).weapon.unwrap(), db.get(db.id("t1_frigate")).armed_for("breakers").weapon.unwrap());
    assert!(own.range < gun.range && own.reload_ticks < gun.reload_ticks);
    let (torpedo, own) = (db.get(db.id("t1_attack_sub")).weapon.unwrap(), db.get(db.id("t1_attack_sub")).armed_for("directorate").weapon.unwrap());
    assert!(own.range > torpedo.range && own.damage > torpedo.damage);
}
