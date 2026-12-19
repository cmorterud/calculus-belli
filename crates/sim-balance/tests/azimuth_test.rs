//! The Survey Directorate's Azimuth, its T3 missile battery (`[missiles] azimuth` in
//! data/balance_targets.toml, the design owner's targets, 2026-12-12 and 2026-12-19): the Mobile
//! Heavy Artillery's body, cost and time to kill, a tenth shorter in reach, with missiles that
//! neither home in nor scatter, at the least strength that breaks the T3 position in time.

use std::sync::Arc;

use sim_balance::balance::{cost, siege, strength_of, Anchor, Field, T3_POSITION};
use sim_balance::factions::forces_fight;
use sim_core::math::fp::Fp;
use sim_core::sim::blueprints::{Blueprint, BlueprintDb, FactionId, WeaponKind};
use sim_core::sim::grounds::Ground;

const TARGETS: &str = include_str!("../../../data/balance_targets.toml");

fn missiles() -> toml::Table {
    let mut table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    match table.remove("missiles") {
        Some(toml::Value::Table(missiles)) => missiles,
        _ => panic!("[missiles]"),
    }
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

fn f(value: Fp) -> f64 {
    value.to_num::<f64>()
}

fn assert_near(what: &str, got: f64, want: f64, tolerance: f64) {
    assert!((got / want - 1.0).abs() <= tolerance, "{what}: {got:.3}, want {want:.3} within {:.1}%", tolerance * 100.0);
}

fn directorate(db: &BlueprintDb) -> FactionId {
    db.find_faction("directorate").expect("the Survey Directorate")
}

/// The Azimuth and the Mobile Heavy Artillery, as the data has them.
fn pair(db: &BlueprintDb) -> (&Blueprint, &Blueprint) {
    (db.get(db.id("t3_azimuth")), db.get(db.id("t3_mobile_artillery")))
}

#[test]
fn only_the_directorate_fields_it_and_it_keeps_the_mobile_heavy_artillery() {
    let db = BlueprintDb::standard();
    let directorate = directorate(&db);
    let (azimuth, artillery) = pair(&db);
    for faction in db.factions() {
        assert_eq!(azimuth.fielded_by(faction.id), faction.id == directorate, "{} and the Azimuth", faction.key);
        assert!(artillery.fielded_by(faction.id), "{} keeps the Mobile Heavy Artillery", faction.key);
    }
    let factory = db.id("land_factory_t3");
    assert!(db.builds_for(factory, directorate).any(|made| made == azimuth.id), "the Directorate's T3 land factory builds it");
}

#[test]
fn it_is_the_artillerys_body_a_tenth_shorter_at_the_strength_the_siege_target_derives() {
    let db = BlueprintDb::standard();
    let table = missiles();
    let azimuth_table = &table["azimuth"];
    let (azimuth, artillery) = pair(&db);
    let (missile, shell) = (azimuth.weapon.expect("missiles"), artillery.weapon.expect("a gun"));
    assert_eq!(missile.kind, WeaponKind::TacticalMissile);
    assert!(missile.automatic && missile.artillery, "it picks its own targets, as artillery does");
    assert!(!missile.homing, "tactical missiles never home in (the design owner, 2026-12-12)");
    assert_eq!(f(missile.spread), 0.0, "its missiles do not scatter");
    assert_eq!(missile.shots_per_reload(), number(&azimuth_table["salvo"]) as u32);
    assert_near("the artillery's reach over its", f(shell.range) / f(missile.range), number(&azimuth_table["artillery_reach_over_it"]), 0.002);
    assert!(f(missile.range) > f(db.get(db.id("t3_heavy_point_defense")).weapon.expect("a gun").range), "it outranges the Heavy Point Defense");
    assert_near("least range over reach", f(missile.min_range) / f(missile.range), f(shell.min_range) / f(shell.range), 0.005);
    for (what, got, want) in [("speed", azimuth.speed, artillery.speed), ("radius", azimuth.radius, artillery.radius), ("vision", azimuth.vision, artillery.vision)] {
        assert_eq!(got, want, "its {what} is the artillery's");
    }
    assert_eq!(missile.setup_ticks, shell.setup_ticks, "it sets up as the artillery does");
    assert_near("cost over the artillery's", cost(azimuth), cost(artillery), 0.001);
    let (derived, share) = sim_balance::balance::derive_azimuth(&db);
    let anchor = Anchor::from_targets();
    assert_near("strength per materiel over the artillery's, against what the siege target derives", strength_of(&db, &anchor, "t3_azimuth") / strength_of(&db, &anchor, "t3_mobile_artillery"), share, 0.005);
    assert_eq!(derived.get(derived.id("t3_azimuth")).health, azimuth.health, "run --balance-derive counters and copy its health and damage");
    let time_to_kill = |unit: &Blueprint| f(unit.health) / sim_balance::balance::damage_per_second(&unit.weapon.expect("a weapon"));
    assert_near("time to kill over the artillery's", time_to_kill(azimuth), time_to_kill(artillery), 0.005);
}

/// What it is for, measured as the Directorate fields it: an equal cost of it breaks the T3
/// position within the siege target; it loses to the Mobile Heavy Artillery, which outranges it,
/// and to Heavy Walkers that walk into it, as a missile launcher does to what keeps moving.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn it_loses_to_the_artillery_and_to_the_line_and_breaks_a_position() {
    let db = Arc::new(BlueprintDb::standard());
    let directorate = directorate(&db);
    let azimuth = db.variant(db.id("t3_azimuth"), directorate);
    let field = Field::new(Ground::Land, 3);
    let artillery = forces_fight(&db, field, &[(db.variant(db.id("t3_mobile_artillery"), directorate), 1)], 6.0, &[(azimuth, 1)]);
    let line = forces_fight(&db, field, &[(db.variant(db.id("t3_heavy_walker"), directorate), 1)], 10.0, &[(azimuth, 1)]);
    let count = (sim_balance::balance::position_materiel(&db, T3_POSITION) / cost(db.get(azimuth))).round() as u32;
    let broke = siege(&db, azimuth, count, T3_POSITION);
    eprintln!("Azimuth: artillery vs azimuth {:+.3}; walkers vs azimuth {:+.3}; {count} azimuths vs T3 position: broken {} in {:.0} s, losing {:.0}%", artillery.score, line.score, broke.broken, broke.seconds, broke.losses * 100.0);
    assert!(artillery.score > 0.0, "the Mobile Heavy Artillery against an equal cost of Azimuths scores {:+.3}", artillery.score);
    assert!(line.score > 0.0, "Heavy Walkers walking into an equal cost of Azimuths score {:+.3}", line.score);
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    let limit = number(&table["siege"]["seconds_max"][2]);
    assert!(broke.broken && broke.seconds <= limit, "{count} Azimuths took {:.0} s to break the T3 position (broken: {}), past {limit} s", broke.seconds, broke.broken);
}
