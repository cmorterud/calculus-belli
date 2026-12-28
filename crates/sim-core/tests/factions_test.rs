//! Factions (`data/factions.toml`, GAME_SPECIFICATION.md §14.2): each has one number, its tempo,
//! and builds its own copies of the units it applies to. The Garrison Corps builds the data's own
//! units, and is every player's faction unless chosen, so a match without factions is unchanged.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::{BlueprintDb, BlueprintId, FactionId, Res, WeaponKind, STANDARD_DATA};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Blueprinted, PlayerId, SimId, Team, UnitStats};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn tempo(db: &BlueprintDb, key: &str) -> f64 {
    f64::from(db.faction(db.find_faction(key).expect("a faction")).tempo_permille) / 1000.0
}

fn ratio(a: Fp, b: Fp) -> f64 {
    a.to_num::<f64>() / b.to_num::<f64>()
}

#[test]
fn the_garrison_corps_builds_the_data_as_it_is() {
    let db = BlueprintDb::standard();
    assert_eq!(db.factions()[0].key, "garrison");
    assert_eq!(db.factions()[0].tempo_permille, 1000);
    let plain = BlueprintDb::parse(STANDARD_DATA).unwrap();
    assert_eq!(db.iter().count(), plain.iter().count(), "the factions' copies are kept apart from the data's units");
    for (unit, original) in db.iter().zip(plain.iter()) {
        assert_eq!(db.variant(unit.id, FactionId::GARRISON), unit.id);
        // Which factions field it is known only once the factions are.
        let mut original = original.clone();
        original.fielded = unit.fielded;
        assert_eq!(unit, &original, "{}", unit.key);
    }
}

#[test]
fn a_faction_copy_keeps_strength_and_reach_and_scales_time_to_kill() {
    let db = BlueprintDb::standard();
    for faction in &db.factions()[1..] {
        let t = f64::from(faction.tempo_permille) / 1000.0;
        for unit in db.iter() {
            let copy = db.get(db.variant(unit.id, faction.id));
            if !unit.takes_tempo() {
                assert_eq!(copy.id, unit.id, "{} keeps the Garrison Corps' stats", unit.key);
                continue;
            }
            assert_ne!(copy.id, unit.id, "{} has a copy for {}", unit.key, faction.key);
            assert_eq!((copy.base, copy.faction, copy.key.as_str()), (unit.id, faction.id, unit.key.as_str()));
            assert_eq!((copy.mass, copy.energy, copy.build_time), (unit.mass, unit.energy, unit.build_time), "{}: cost is unchanged", unit.key);
            assert!((ratio(copy.health, unit.health) - t.sqrt()).abs() < 0.002, "{}: health", unit.key);
            // With the weapons this faction's copy carries, where they are its own.
            let armed = unit.armed_for(&faction.key);
            for (weapon, original) in copy.weapon.iter().chain(&copy.extra_weapons).zip(armed.weapon.iter().chain(&armed.extra_weapons)) {
                assert_eq!((weapon.range, weapon.reload_ticks, weapon.projectile_speed), (original.range, original.reload_ticks, original.projectile_speed), "{}: reach is unchanged", unit.key);
                if original.damage > Fp::ZERO {
                    assert!((ratio(weapon.damage, original.damage) - 1.0 / t.sqrt()).abs() < 0.002, "{}: damage a shot", unit.key);
                }
            }
            if unit.flight.is_some() {
                assert_eq!(copy.speed, unit.speed, "{}: aircraft keep their speed", unit.key);
            } else if unit.speed > Fp::ZERO {
                assert!((ratio(copy.speed, unit.speed) - 1.0 / t).abs() < 0.002, "{}: speed", unit.key);
            }
        }
    }
}

#[test]
fn what_takes_the_tempo_is_the_fighting_units() {
    let db = BlueprintDb::standard();
    for key in ["t1_medium_tank", "t2_heavy_tank", "t3_heavy_walker", "t1_frigate", "t3_battleship", "t1_interceptor", "t2_mobile_shield", "t2_escort_corvette"] {
        assert!(db.get(db.id(key)).takes_tempo(), "{key}");
    }
    for key in ["command_rig", "t1_engineer", "t2_combat_engineer", "land_factory_t1", "t1_point_defense", "t3_missile_sub"] {
        assert!(!db.get(db.id(key)).takes_tempo(), "{key}");
    }
}

#[test]
fn the_tempos_are_the_design_owners_and_within_the_cap() {
    let db = BlueprintDb::standard();
    assert_eq!(tempo(&db, "breakers"), 0.9);
    assert_eq!(tempo(&db, "directorate"), 1.1);
    // The cap (2026-12-09, `--balance-derive factions`): 0.10 either side.
    assert!(db.factions().iter().all(|faction| faction.tempo_permille.abs_diff(1000) <= 100));
}

#[test]
fn the_factions_are_part_of_the_unit_datas_hash() {
    let plain = BlueprintDb::parse(STANDARD_DATA).unwrap();
    let standard = BlueprintDb::standard();
    assert_ne!(plain.content_hash(), standard.content_hash());
    let other = BlueprintDb::parse(STANDARD_DATA)
        .unwrap()
        .with_factions("version = 1\n[[faction]]\nid = \"garrison\"\nname = \"G\"\ntempo_permille = 1000\n[[faction]]\nid = \"breakers\"\nname = \"B\"\ntempo_permille = 950\n[[faction]]\nid = \"directorate\"\nname = \"D\"\ntempo_permille = 1100\n")
        .unwrap();
    assert_ne!(other.content_hash(), standard.content_hash());
}

/// A unit kept for some factions (`factions` in data/units.toml) is on only their factories'
/// lists (2026-12-12: the Fathom is the Survey Directorate's alone, and it has no Torpedo Boat;
/// 2026-12-22: the Escort Corvette is the Garrison Corps' alone). That a yard will not queue it is in build_time_test.rs, which has water.
#[test]
fn a_faction_builds_only_what_it_fields() {
    let db = BlueprintDb::standard();
    let directorate = db.find_faction("directorate").unwrap();
    let yard = db.id("naval_factory_t2");
    let (fathom, boat, corvette) = (db.id("t2_fathom"), db.id("t2_torpedo_boat"), db.id("t2_escort_corvette"));
    for faction in db.factions() {
        let list: Vec<_> = db.builds_for(yard, faction.id).collect();
        let theirs = faction.id == directorate;
        assert_eq!(list.contains(&fathom), theirs, "{}", faction.key);
        assert_eq!(list.contains(&boat), !theirs, "{}", faction.key);
        assert_eq!(list.contains(&corvette), faction.id == FactionId::GARRISON, "{}", faction.key);
    }
    assert!(BlueprintDb::parse(STANDARD_DATA).unwrap().with_factions("version = 1\n[[faction]]\nid = \"garrison\"\nname = \"G\"\ntempo_permille = 1000\n").is_err(), "a unit naming a faction there is not is refused");
}

/// Weapons of a faction's own (`own` in data/units.toml, 2026-12-28) are that faction's alone, and
/// are refused where they could not work: for a faction there is not, for the baseline, on a unit
/// that is the same for everyone, or with other mounts than the unit's.
#[test]
fn a_faction_copy_carries_its_own_weapons_and_bad_ones_are_refused() {
    let db = BlueprintDb::standard();
    let cruiser = db.id("t2_cruiser");
    for faction in db.factions() {
        let anti_air = db.get(db.variant(cruiser, faction.id)).extra_weapons[1];
        assert_eq!(anti_air.homing, faction.key != "breakers", "{}", faction.key);
        assert_eq!(anti_air.kind == WeaponKind::Flak, faction.key == "breakers", "{}", faction.key);
    }
    let factions = include_str!("../../../data/factions.toml");
    let refused = |from: &str, to: &str| {
        assert!(STANDARD_DATA.contains(from), "{from}");
        BlueprintDb::parse(&STANDARD_DATA.replacen(from, to, 1)).and_then(|db| db.with_factions(factions)).is_err()
    };
    assert!(!refused("[unit.own.breakers]", "[unit.own.breakers]"), "the data as it is loads");
    assert!(refused("[unit.own.breakers]", "[unit.own.nobody]"), "a faction there is not");
    assert!(refused("[unit.own.breakers]", "[unit.own.garrison]"), "the baseline");
    assert!(refused("    { kind = \"flak\", range = 1200", "    { kind = \"flak\", mount = [0, 5], range = 1200"), "another mount");
}

#[test]
fn a_change_to_a_unit_reaches_every_factions_copy() {
    let db = BlueprintDb::standard();
    let tank = db.id("t1_medium_tank");
    let changed = db.with_unit(tank, |unit| unit.health *= 2);
    let breakers = db.find_faction("breakers").unwrap();
    assert!((ratio(changed.get(changed.variant(tank, breakers)).health, db.get(db.variant(tank, breakers)).health) - 2.0).abs() < 0.002);
}

fn rich_world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        economy.base_mass_capacity = Res::from_num(100_000);
        economy.base_energy_capacity = Res::from_num(1_000_000);
        economy.mass_capacity = economy.base_mass_capacity;
        economy.energy_capacity = economy.base_energy_capacity;
        economy.mass = economy.mass_capacity;
        economy.energy = economy.energy_capacity;
    }
    world
}

fn blueprint_of(world: &SimWorld, unit: SimId) -> BlueprintId {
    world.ecs.get::<&Blueprinted>(world.unit_entity(unit).unwrap()).unwrap().0
}

#[test]
fn a_shot_is_seen_as_its_owners_factions() {
    let mut world = rich_world();
    let directorate = world.blueprints.find_faction("directorate").unwrap();
    world.set_faction(PlayerId(1), directorate);
    let tank = world.blueprints.id("t1_medium_tank");
    world.spawn_mobile(tank, Team::Blue, point(2_000, 2_000));
    world.spawn_mobile(tank, Team::Red, point(2_150, 2_000));
    let (mut blue, mut red) = (0, 0);
    for _ in 0..200 {
        world.advance_tick(&[]);
        let snapshot = world.snapshot();
        for shot in snapshot.projectiles.iter().chain(&snapshot.landed) {
            match shot.team {
                Team::Blue => blue += 1,
                Team::Red => red += 1,
            }
            assert_eq!(shot.faction, if shot.team == Team::Blue { FactionId::GARRISON } else { directorate });
        }
    }
    assert!(blue > 0 && red > 0, "both fired: {blue} and {red}");
}

#[test]
fn every_player_is_the_garrison_corps_unless_chosen() {
    let mut world = rich_world();
    assert_eq!(world.factions, vec![FactionId::GARRISON; 2]);
    world.set_players(&[Team::Blue, Team::Blue, Team::Red]);
    assert_eq!(world.factions, vec![FactionId::GARRISON; 3]);
}

#[test]
fn a_players_factory_builds_their_factions_copy_and_the_screen_sees_the_data_unit() {
    let mut world = rich_world();
    let breakers = world.blueprints.find_faction("breakers").unwrap();
    world.set_faction(PlayerId(0), breakers);
    let tank = world.blueprints.id("t1_medium_tank");
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 50, 50).unwrap();
    assert_eq!(blueprint_of(&world, factory), world.blueprints.id("land_factory_t1"), "structures are everyone's");
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: tank, count: 1 }, SimCommand::SetRally { factory, point: point(500, 900) }]);
    let mut built = None;
    for _ in 0..2_000 {
        world.advance_tick(&[]);
        built = world.units.iter().map(|&(unit, _)| unit).find(|&unit| unit != factory && world.ecs.get::<&UnitStats>(world.unit_entity(unit).unwrap()).is_ok_and(|stats| !stats.is_structure));
        if built.is_some() {
            break;
        }
    }
    let built = built.expect("the factory finished the tank");
    let copy = world.blueprints.variant(tank, breakers);
    assert_ne!(copy, tank);
    assert_eq!(blueprint_of(&world, built), copy, "a Breakers player's tank is the Breakers' copy");
    assert_eq!(world.ecs.get::<&UnitStats>(world.unit_entity(built).unwrap()).unwrap().max_speed, world.blueprints.get(copy).speed);
    let view = world.snapshot().units.into_iter().find(|view| view.id == built).expect("the tank is seen");
    assert_eq!(view.blueprint, tank.0, "the screen draws and names it as the data's tank");
    // The other player, the Garrison Corps, fields the data's own.
    let red = world.spawn_mobile(tank, Team::Red, point(4_000, 4_000));
    assert_eq!(blueprint_of(&world, red), tank);
}

#[test]
fn commanders_and_engineers_are_the_same_for_every_faction() {
    let mut world = rich_world();
    world.set_faction(PlayerId(0), world.blueprints.find_faction("directorate").unwrap());
    for key in ["command_rig", "t1_engineer"] {
        let id = world.blueprints.id(key);
        let unit = world.spawn_mobile(id, Team::Blue, point(1_000, 1_000));
        assert_eq!(blueprint_of(&world, unit), id, "{key}");
        // Still drawn as their owner's faction.
        let view = world.snapshot().units.into_iter().find(|view| view.id == unit).expect("seen");
        assert_eq!(view.faction, world.faction_of(PlayerId(0)), "{key} is drawn as its owner's faction");
    }
}
