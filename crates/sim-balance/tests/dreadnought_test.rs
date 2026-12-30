//! The Dreadnought is the Garrison Corps' alone, and its guns fire as one blow (the design owner,
//! 2026-12-30: "the dreadnoughts need to not be so much of a mirror of each other").

use sim_core::sim::blueprints::{Blueprint, BlueprintDb, Targets};

#[test]
fn only_the_garrison_fields_the_dreadnought() {
    let db = BlueprintDb::standard();
    let unit = db.get(db.id("dreadnought"));
    for faction in db.factions() {
        assert_eq!(unit.fielded_by(faction.id), faction.key == "garrison", "{}", faction.key);
    }
}

/// Its volley is a Battleship's, as the design owner's targets set it (a commander takes two), and
/// comes sooner.
#[test]
fn its_eight_guns_do_what_a_battleships_volley_does_and_sooner() {
    let db = BlueprintDb::standard();
    let (dreadnought, battleship) = (db.get(db.id("dreadnought")), db.get(db.id("t3_battleship")));
    let volley = |unit: &Blueprint| {
        let guns = unit.weapon.iter().chain(&unit.extra_weapons).filter(|weapon| weapon.targets == Targets::Ground);
        guns.map(|weapon| weapon.damage.to_num::<f64>() * f64::from(weapon.salvo.map_or(1, |salvo| salvo.shots))).sum::<f64>()
    };
    let (ours, theirs) = (volley(dreadnought), volley(battleship));
    assert!((theirs * 0.97..=theirs).contains(&ours), "a volley of {ours} for the Battleship's {theirs}");
    assert!(ours < db.get(db.id("command_rig")).health.to_num::<f64>(), "no one volley destroys a commander");
    let reload = |unit: &Blueprint| unit.weapon.expect("guns").reload_ticks;
    assert!(reload(dreadnought) < reload(battleship));
}
