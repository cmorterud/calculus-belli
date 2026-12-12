//! The Survey Directorate's submarine hunter, the Fathom, against the Garrison Corps' Torpedo Boat
//! (`[submarine_hunters]` in data/balance_targets.toml, the design owner's targets, 2026-12-12):
//! each of its stats a tenth from the boat's as the Directorate fields it, its strength per
//! materiel 0.9 of the boat's, and the weaker hunter in the water.

use std::sync::Arc;

use sim_balance::balance::{cost_at, derive_fathom, hunting_strength, target_number, Field};
use sim_balance::factions::forces_fight;
use sim_core::sim::blueprints::{Blueprint, BlueprintDb, FactionId, Targets};
use sim_core::math::fp::Fp;
use sim_core::sim::grounds::Ground;

const TARGETS: &str = include_str!("../../../data/balance_targets.toml");

fn target(key: &str) -> f64 {
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    let value = &table["submarine_hunters"][key];
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

fn directorate(db: &BlueprintDb) -> FactionId {
    db.find_faction("directorate").expect("the Survey Directorate")
}

/// The Fathom as the Directorate fields it, and the Torpedo Boat as the Garrison Corps does.
fn pair(db: &BlueprintDb) -> (&Blueprint, &Blueprint) {
    (db.get(db.variant(db.id("t2_fathom"), directorate(db))), db.get(db.id("t2_torpedo_boat")))
}

fn f(value: Fp) -> f64 {
    value.to_num::<f64>()
}

fn assert_near(what: &str, got: f64, want: f64, tolerance: f64) {
    assert!((got / want - 1.0).abs() <= tolerance, "{what}: {got:.3}, want {want:.3} within {:.1}%", tolerance * 100.0);
}

#[test]
fn only_the_directorate_fields_the_fathom_and_it_fields_no_torpedo_boat_or_escort_corvette() {
    let db = BlueprintDb::standard();
    let directorate = directorate(&db);
    for faction in db.factions() {
        let directorate_side = faction.id == directorate;
        assert_eq!(db.get(db.id("t2_fathom")).fielded_by(faction.id), directorate_side, "{} and the Fathom", faction.key);
        for key in ["t2_torpedo_boat", "t2_escort_corvette"] {
            assert_eq!(db.get(db.id(key)).fielded_by(faction.id), !directorate_side, "{} and {key}", faction.key);
        }
        // Each naval yard with T2 ships offers its faction one submarine hunter.
        for yard in db.iter().filter(|unit| unit.builds.contains(&db.id("t2_destroyer"))) {
            let hunters: Vec<String> = db.builds_for(yard.id, faction.id).filter(|&made| db.get(made).weapon.is_some_and(|weapon| weapon.targets.is_torpedo()) && db.get(made).tier == 2).map(|made| db.get(made).key.clone()).collect();
            assert_eq!(hunters.len(), 1, "{} in {}: {hunters:?}", faction.key, yard.key);
        }
    }
}

#[test]
fn each_stat_is_a_tenth_from_the_boats_as_the_directorate_fields_it() {
    let db = BlueprintDb::standard();
    let (fathom, boat) = pair(&db);
    let torpedo = |unit: &Blueprint| unit.weapon.expect("a torpedo");
    assert_eq!(torpedo(fathom).targets, Targets::Submarines);
    assert!(fathom.torpedo_defense.is_none(), "the Fathom drops no decoys");
    assert_near("speed over the boat's", f(fathom.speed) / f(boat.speed), target("speed_over_boat"), 0.005);
    assert_near("the boat's health over its", f(boat.health) / f(fathom.health), target("boat_health_over_it"), 0.002);
    assert_near("the boat's reach over its", f(torpedo(boat).range) / f(torpedo(fathom).range), target("boat_reach_over_it"), 0.002);
    // Sonar past its torpedoes, by the boat's share.
    assert_near("sonar over reach", f(fathom.sonar) / f(torpedo(fathom).range), f(boat.sonar) / f(torpedo(boat).range), 0.002);
    // Its time to kill the boat's, a tenth longer by the Directorate's tempo, as every unit of it.
    let time_to_kill = |unit: &Blueprint| f(unit.health) / sim_balance::balance::damage_per_second(&torpedo(unit));
    let tempo = f64::from(db.faction(directorate(&db)).tempo_permille) / 1000.0;
    assert_near("time to kill over the boat's", time_to_kill(fathom) / time_to_kill(boat), tempo, 0.002);
}

#[test]
fn its_strength_per_materiel_is_point_nine_of_the_boats_and_its_cost_follows() {
    let db = BlueprintDb::standard();
    let (fathom, boat) = pair(&db);
    let per_materiel = |unit: &Blueprint| hunting_strength(&db, unit) / cost_at(unit, 2);
    assert_near("strength per materiel over the boat's", per_materiel(fathom) / per_materiel(boat), target("strength_per_materiel_over_boat"), 0.005);
    let (derived, cost) = derive_fathom(&db);
    let unit = db.get(db.id("t2_fathom"));
    assert_near("the Fathom's cost against what [submarine_hunters] derives", cost_at(unit, 2), cost, 0.005);
    assert_eq!(derived.get(derived.id("t2_fathom")).mass, unit.mass, "run --balance-derive counters and copy its cost");
}

/// The boat, which it cannot hit, beats an equal cost of Fathoms, and keeps at least the top of
/// `[counters] winner_survivors`, as a counter does.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn a_torpedo_boat_beats_an_equal_cost_of_fathoms() {
    let db = Arc::new(BlueprintDb::standard());
    let fathom = db.variant(db.id("t2_fathom"), directorate(&db));
    let result = forces_fight(&db, Field::new(Ground::Water, 2), &[(db.id("t2_torpedo_boat"), 1)], 4.0, &[(fathom, 1)]);
    assert!(result.score >= 0.70, "Torpedo Boats against an equal cost of Fathoms score {:+.3}", result.score);
}

/// The weaker hunter: against an equal cost of its own faction's submarines, Fathoms come out
/// ahead, but by less than boats do against theirs.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn fathoms_hunt_submarines_but_less_well_than_torpedo_boats() {
    let db = Arc::new(BlueprintDb::standard());
    let directorate = directorate(&db);
    let field = Field::new(Ground::Water, 2);
    let sub = db.id("t1_attack_sub");
    let score = |hunter, sub| (4..=7).map(|n| forces_fight(&db, field, &[(hunter, 1)], f64::from(n), &[(sub, 1)]).score).sum::<f64>() / 4.0;
    let boats = score(db.id("t2_torpedo_boat"), sub);
    let fathoms = score(db.variant(db.id("t2_fathom"), directorate), db.variant(sub, directorate));
    let margin = target_number("counters", "even_margin");
    assert!(fathoms > margin, "Fathoms against an equal cost of submarines score {fathoms:+.3}, not past even ({margin})");
    assert!(fathoms < boats, "Fathoms score {fathoms:+.3} against submarines, boats {boats:+.3}: the Fathom should be the weaker hunter");
}
