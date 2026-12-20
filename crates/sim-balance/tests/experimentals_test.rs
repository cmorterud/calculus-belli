//! Experimentals from the model (src/experimentals.rs, 2026-12-05): an entry in
//! data/experimentals.toml is worked out by the rules every other unit follows, at tier 4, and
//! its strength solved from the design owner's target.

use sim_balance::experimentals::{self, derive, with_block};
use sim_core::sim::blueprints::{BlueprintDb, STANDARD_DATA};

fn example() -> experimentals::Spec {
    let file = experimentals::parse(include_str!("../../../tests/fixtures/experimental_example.toml")).expect("the example parses");
    file.experimental.into_iter().next().expect("one experimental")
}

/// The experimentals written down all parse, and each one's block in the unit data is the one
/// the model works out today.
#[test]
fn the_written_experimentals_parse_and_their_units_are_derived() {
    let file = experimentals::standard();
    for spec in &file.experimental {
        let derivation = derive(STANDARD_DATA, spec).unwrap_or_else(|error| panic!("{}: {error}", spec.id));
        assert!(STANDARD_DATA.contains(&derivation.block), "{}'s block in data/units.toml is not the derived one: run --balance-derive experimental {}", spec.id, spec.id);
    }
}

/// A placeholder experimental beats an equal cost of the T3 line keeping about the bottom of
/// [counters] winner_survivors, its answer beats it, and its stats follow the rules.
#[test]
fn an_experimental_beats_its_t3_line_and_loses_to_its_answer() {
    let spec = example();
    let derivation = derive(STANDARD_DATA, &spec).expect("the example derives");
    for (stat, value, rule) in &derivation.card {
        println!("{stat:<24} {value:<36} {rule}");
    }
    println!("against the line {:.3}, answer {:.3}", derivation.score_against_line, derivation.answer_score);
    assert!((derivation.score_against_line - 0.40).abs() < 0.10, "it keeps {:.2} against the T3 line", derivation.score_against_line);
    assert!(derivation.answer_score > 0.0, "its answer scores {:.2}", derivation.answer_score);

    let db = BlueprintDb::parse(&with_block(STANDARD_DATA, &spec.id, &derivation.block)).expect("the block parses");
    let unit = db.get(db.id(&spec.id));
    let line = db.get(db.id("t3_heavy_walker"));
    assert_eq!(unit.tier, 4);
    assert_eq!(unit.mass.to_num::<f64>(), spec.cost);
    // Speed, size and turning by their rules.
    let speed = ((line.speed.to_num::<f64>() * spec.speed_over_line) * 10.0).round() / 10.0;
    assert!((unit.speed.to_num::<f64>() - speed).abs() < 0.01, "speed {} for {speed}", unit.speed);
    assert_eq!(unit.radius.to_num::<f64>(), (line.radius.to_num::<f64>() * (spec.cost / line.mass.to_num::<f64>()).sqrt()).round());
    assert_eq!(f64::from(unit.turn_rate.unwrap()), (f64::from(line.turn_rate.unwrap()) * unit.speed.to_num::<f64>() / line.speed.to_num::<f64>()).round());
    // Wide enough to path with a clearance.
    assert!(sim_core::sim::flowfield::clearance_for_radius(unit.radius) > 0, "radius {}", unit.radius);
    // Writing it in again replaces its block rather than adding a second.
    let twice = with_block(&with_block(STANDARD_DATA, &spec.id, &derivation.block), &spec.id, &derivation.block);
    assert_eq!(twice.matches(&format!("id = \"{}\"", spec.id)).count(), 1);
}

/// A placeholder siege experimental (the artillery role, 2026-12-20) is solved from the T3 siege
/// target: its cost breaks the T3 position within its share of [siege] seconds_max, its answer
/// beats it in the field, and it fires a few of the T3 artillery's shells, not a swarm's, from
/// turrets that keep the T3 artillery's least range.
#[test]
fn a_siege_experimental_breaks_the_t3_position_and_loses_to_its_answer() {
    let file = experimentals::parse(include_str!("../../../tests/fixtures/experimental_siege_example.toml")).expect("the example parses");
    let spec = file.experimental.into_iter().next().expect("one experimental");
    let derivation = derive(STANDARD_DATA, &spec).expect("the example derives");
    for (stat, value, rule) in &derivation.card {
        println!("{stat:<24} {value:<36} {rule}");
    }
    assert!(derivation.answer_score > 0.0, "its answer scores {:.2}", derivation.answer_score);
    let strength = derivation.card.iter().find(|(stat, _, _)| stat == "strength").expect("a strength");
    assert!(strength.2.starts_with("breaks the T3 position"), "{}", strength.2);

    let db = BlueprintDb::parse(&with_block(STANDARD_DATA, &spec.id, &derivation.block)).expect("the block parses");
    let unit = db.get(db.id(&spec.id));
    let heavy = db.get(db.id("t3_mobile_artillery")).weapon.expect("a gun");
    let artillery: Vec<_> = unit.weapon.iter().chain(&unit.extra_weapons).filter(|weapon| weapon.artillery).collect();
    assert!((2..=20).contains(&artillery.len()), "{} artillery turrets", artillery.len());
    for weapon in artillery {
        assert!(weapon.damage <= heavy.damage, "a shell of {} past the T3 artillery's {}", weapon.damage, heavy.damage);
        assert_eq!(weapon.reload_ticks, heavy.reload_ticks);
        assert_eq!(weapon.splash_radius, heavy.splash_radius);
        let share = |w: &sim_core::sim::blueprints::WeaponDef| w.min_range.to_num::<f64>() / w.range.to_num::<f64>();
        assert!((share(weapon) - share(&heavy)).abs() < 0.01, "least range {} of {}", weapon.min_range, weapon.range);
    }
}
