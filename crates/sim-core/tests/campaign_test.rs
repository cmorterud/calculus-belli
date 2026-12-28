//! The campaign (data/campaign.toml): every level is well formed and builds with both bases
//! standing, and its script (`sim_core::campaign::Director`) plays the enemy through ordinary
//! commands only, so that a level plays the same every time and its commands, played back with
//! no script at all, give the same match: what a replay does.

use std::collections::BTreeSet;

use sim_core::campaign::{Director, ALERT_TICKS};
use sim_core::sim::blueprints::BlueprintDb;
use sim_core::sim::campaign::{self, ObjectiveState, Outcome};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::Team;
use sim_core::sim::scenario::MapSource;
use sim_core::sim::world::SimWorld;

const SEED: u64 = 7;

fn first_level() -> (SimWorld, Director) {
    let world = MapSource::campaign(0).scenario(SEED).world;
    let director = Director::new(0, &world);
    (world, director)
}

/// Plays the level with an idle player for `ticks`, returning the enemy's commands, tick by tick.
fn play(world: &mut SimWorld, director: &mut Director, ticks: u32) -> Vec<Vec<SimCommand>> {
    let mut log = Vec::new();
    while world.current_tick < ticks && world.match_result.is_none() {
        let commands = director.think(world);
        world.advance_tick(&commands);
        director.update(world);
        log.push(commands);
    }
    log
}

#[test]
fn every_level_is_well_formed() {
    let db = BlueprintDb::standard();
    let all = campaign::all();
    assert!(!all.is_empty());
    let ids: BTreeSet<&str> = all.iter().map(|level| level.id.as_str()).collect();
    assert_eq!(ids.len(), all.len(), "level ids repeat");
    let problems: Vec<String> = all.iter().flat_map(|level| level.problems(&db)).collect();
    assert!(problems.is_empty(), "{problems:#?}");
    for level in all {
        assert!(level.id.chars().all(|letter| letter.is_ascii_lowercase() || letter == '_'), "{} is not a plain id for a page address", level.id);
        assert!(!level.briefing.is_empty() && !level.victory.is_empty() && !level.defeat.is_empty(), "{} needs its text", level.id);
    }
}

/// Every structure fits where the level puts it, and every tag names the units it should.
#[test]
fn every_level_builds_with_both_bases_standing() {
    for (index, level) in campaign::all().iter().enumerate() {
        let world = MapSource::campaign(index).scenario(SEED).world;
        let director = Director::new(index, &world);
        assert!(world.config.fog_of_war, "{}: a level is played in the fog", level.id);
        let snapshot = world.snapshot_for(None);
        for (team, side) in [(Team::Blue, &level.blue), (Team::Red, &level.red)] {
            let wanted: u32 = side.units.iter().map(|group| group.count).sum::<u32>() + u32::from(side.commander.is_some());
            let have = snapshot.units.iter().filter(|unit| unit.team == team).count();
            assert_eq!(have, wanted as usize, "{}: {team:?} starts with {have} units, not {wanted}", level.id);
            for group in &side.units {
                for tag in group.all_tags() {
                    let named: u32 = side.units.iter().filter(|other| other.all_tags().any(|other| other == tag)).map(|other| other.count).sum();
                    assert_eq!(director.tagged(tag), named as usize, "{}: {tag}", level.id);
                }
            }
        }
        assert_eq!(director.tagged("commander"), usize::from(level.red.commander.is_some()), "{}", level.id);
    }
}

/// The level plays the same every time, and the enemy's commands alone, given to a fresh world
/// with no script, play the same match: so a replay of a level plays back as it was played.
#[test]
fn the_script_plays_through_commands_alone() {
    const TICKS: u32 = 4_000;
    let (mut world, mut director) = first_level();
    let log = play(&mut world, &mut director, TICKS);
    let (mut again, mut director_again) = first_level();
    assert_eq!(play(&mut again, &mut director_again, TICKS), log, "the script gave other commands the second time");
    assert_eq!(again.compute_checksum(), world.compute_checksum());
    assert!(log.iter().flatten().count() > 10, "the script hardly did anything");

    let (mut replayed, _) = first_level();
    for commands in &log {
        replayed.advance_tick(commands);
    }
    assert_eq!(replayed.current_tick, world.current_tick);
    assert_eq!(replayed.compute_checksum(), world.compute_checksum(), "the commands alone played a different match");
}

/// The first level's opening, against a player who does nothing: the probe is sent over the
/// south crossing at a minute, with a warning and a flashing marker; the garrison builds and
/// sends waves; and the undefended base falls.
#[test]
fn the_first_level_opens_and_an_idle_player_loses() {
    let level = &campaign::all()[0];
    let (mut world, mut director) = first_level();
    let objective = |id: &str| level.objective.iter().position(|objective| objective.id == id).expect("objective");
    let status = director.status();
    assert_eq!(status.objectives[objective("hold_south")], (ObjectiveState::Active, Some("9 left".to_string())));
    assert_eq!(status.objectives[objective("take_outpost")].0, ObjectiveState::Hidden);

    play(&mut world, &mut director, 610);
    let status = director.status();
    let crossing = level.area.iter().position(|area| area.id == "south_crossing").expect("area");
    assert!(status.alerts.contains(&(crossing, 600 + ALERT_TICKS)), "{:?}", status.alerts);
    let said: Vec<&str> = status.radio.iter().map(|(_, _, text)| text.as_str()).collect();
    assert!(said.iter().any(|text| text.contains("closed")), "{said:?}");
    play(&mut world, &mut director, 900);
    assert!(world.snapshot_for(None).units.iter().any(|unit| unit.team == Team::Red && !unit.is_structure && unit.x / 4096 < 12_400), "the probe did not set off");

    play(&mut world, &mut director, 20 * 600);
    let status = director.status();
    assert!(matches!(status.outcome, Some((Outcome::Lost, _))), "an idle player held out: {:?}", status.outcome);
    assert!(status.radio.iter().any(|(_, _, text)| text.contains("Another wave")), "no wave came");
}

fn position(id: &str) -> usize {
    campaign::position(id).unwrap_or_else(|| panic!("no level {id}"))
}

/// Every level is lost by doing nothing, and each side fights as its own faction.
#[test]
#[cfg_attr(debug_assertions, ignore = "plays every level: release only")]
fn an_idle_player_loses_every_level() {
    std::thread::scope(|scope| {
        for (index, level) in campaign::all().iter().enumerate() {
            scope.spawn(move || {
                let mut world = MapSource::campaign(index).scenario(SEED).world;
                for (team, side) in [(Team::Blue, &level.blue), (Team::Red, &level.red)] {
                    let faction = world.faction_of(world.first_player(team));
                    let faction = &world.blueprints.factions().iter().find(|other| other.id == faction).expect("faction").key;
                    assert_eq!(faction, side.faction.as_deref().unwrap_or("garrison"), "{}: {team:?}", level.id);
                }
                let mut director = Director::new(index, &world);
                while world.current_tick < 25 * 600 && director.status().outcome.is_none() {
                    let commands = director.think(&world);
                    world.advance_tick(&commands);
                    director.update(&world);
                }
                assert!(matches!(director.status().outcome, Some((Outcome::Lost, _))), "{}: an idle player held out: {:?}", level.id, director.status());
            });
        }
    });
}

/// A `hold` objective counts down to done, and a beat that `fail`s a primary one loses the
/// level, with its commander still standing.
#[test]
fn a_hold_counts_down_and_losing_what_it_holds_loses_the_level() {
    let index = position("the_tap");
    let level = &campaign::all()[index];
    let hold = level.objective.iter().position(|objective| objective.id == "hold_tap").expect("objective");
    let mut world = MapSource::campaign(index).scenario(SEED).world;
    let mut director = Director::new(index, &world);
    assert_eq!(director.status().objectives[hold], (ObjectiveState::Active, Some("7:00 to go".to_string())));
    play(&mut world, &mut director, 600);
    assert_eq!(director.status().objectives[hold], (ObjectiveState::Active, Some("6:00 to go".to_string())));

    let tap = director.tagged_units("tap").to_vec();
    world.advance_tick(&[SimCommand::SelfDestruct { units: tap }]);
    play(&mut world, &mut director, 1_200);
    let status = director.status();
    assert_eq!(director.tagged("tap"), 0, "the plant still stands");
    assert!(matches!(status.objectives[hold].0, ObjectiveState::Failed(_)), "{:?}", status.objectives[hold]);
    assert!(matches!(status.outcome, Some((Outcome::Lost, _))), "{:?}", status.outcome);
    assert!(world.match_result.is_none(), "the match itself is not over");
}

/// The first convoy sets off down the road, and one hauler through the yard's ford loses the
/// level: a beat can wait for the enemy's own units to enter an area.
#[test]
fn a_convoy_that_gets_through_loses_the_level() {
    let index = position("the_haul");
    let level = &campaign::all()[index];
    let haul = level.objective.iter().position(|objective| objective.id == "first_haul").expect("objective");
    let mut world = MapSource::campaign(index).scenario(SEED).world;
    let mut director = Director::new(index, &world);
    play(&mut world, &mut director, 5 * 600);
    assert_eq!(director.status().objectives[haul].0, ObjectiveState::Active);
    while world.current_tick < 15 * 600 && director.status().outcome.is_none() {
        let next = world.current_tick + 5;
        play(&mut world, &mut director, next);
    }
    let status = director.status();
    assert!(matches!(status.objectives[haul].0, ObjectiveState::Failed(_)), "{:?}", status.objectives[haul]);
    assert!(matches!(status.outcome, Some((Outcome::Lost, _))));
    assert!(director.tagged("haul_1") > 0);
}

/// The enemy's factories captured are as good as destroyed (2026-12-27): the objective to destroy
/// them could never be done once the player had taken one instead.
#[test]
fn capturing_what_an_objective_is_to_destroy_does_it() {
    let (mut world, mut director) = first_level();
    let factories = director.tagged_units("red_factories").to_vec();
    assert!(!factories.is_empty());
    for &factory in &factories {
        let at = world.unit_position(factory).expect("standing").xy();
        let engineer = world.spawn_mobile(world.blueprints.id("t3_engineer"), Team::Blue, at + sim_core::math::fp::Vec2Fp::new(sim_core::math::fp::fp_int(70), sim_core::math::fp::fp_int(0)));
        world.ecs.get::<&mut sim_core::sim::components::Builder>(world.unit_entity(engineer).unwrap()).unwrap().power = sim_core::math::fp::fp_int(5_000);
        world.economies[0].energy_capacity = sim_core::sim::blueprints::Res::from_num(1_000_000);
        world.economies[0].base_energy_capacity = world.economies[0].energy_capacity;
        world.economies[0].energy = world.economies[0].energy_capacity;
        world.advance_tick(&[SimCommand::Capture { units: vec![engineer], target: factory }]);
        let next = world.current_tick + 60;
        play(&mut world, &mut director, next);
        assert!(world.owns(sim_core::sim::components::PlayerId(0), factory), "captured");
    }
    assert!(director.tagged_units("red_factories").is_empty());
}

/// The last level opens with a strategic missile, from a silo that starts with some in stock: it
/// destroys the station it is aimed at, and then the time to destroy the silo runs down.
#[test]
#[cfg_attr(debug_assertions, ignore = "plays two minutes of the largest level: release only")]
fn a_silo_fires_its_missile_and_the_time_to_destroy_it_runs_down() {
    let index = position("the_pan");
    let level = &campaign::all()[index];
    let silo = level.objective.iter().position(|objective| objective.id == "destroy_silo").expect("objective");
    let pier = level.area("pier").expect("area");
    let standing = |world: &SimWorld| {
        let near = |x: i32, y: i32| (x / 4096 - pier.at[0]).abs() < 400 && (y / 4096 - pier.at[1]).abs() < 400;
        world.snapshot_for(None).units.iter().filter(|unit| unit.team == Team::Blue && near(unit.x, unit.y)).count()
    };
    let mut world = MapSource::campaign(index).scenario(SEED).world;
    let mut director = Director::new(index, &world);
    assert_eq!(standing(&world), 5);
    play(&mut world, &mut director, 1_200);
    assert_eq!(standing(&world), 0, "the missile did not reach the station");
    assert_eq!(director.status().objectives[silo], (ObjectiveState::Active, Some("1 left, 23:21 to go".to_string())));
}

/// A `destroy` with a time limit fails when it runs out.
#[test]
#[cfg_attr(debug_assertions, ignore = "plays the whole time limit: release only")]
fn a_time_limit_that_runs_out_loses_the_level() {
    let index = position("the_pan");
    let level = &campaign::all()[index];
    let silo = level.objective.iter().position(|objective| objective.id == "destroy_silo").expect("objective");
    let mut world = MapSource::campaign(index).scenario(SEED).world;
    let mut director = Director::new(index, &world);
    // Only the silo and the commander are left of the enemy, so that nothing ends the level sooner.
    let kept = [director.tagged_units("silo")[0], director.tagged_units("commander")[0]];
    let others = world.snapshot_for(None).units.iter().filter(|unit| unit.team == Team::Red && !kept.contains(&unit.id)).map(|unit| unit.id).collect();
    world.advance_tick(&[SimCommand::SelfDestruct { units: others }]);
    let limit = 200 + level.objective[silo].seconds.expect("a time limit") * 10;
    // Not played by the script, whose second missile would end it first.
    while world.current_tick < 300 {
        let next = world.current_tick + 5;
        play(&mut world, &mut director, next);
    }
    while world.current_tick < limit + 10 {
        world.advance_tick(&[]);
        director.update(&world);
        if world.current_tick == limit - 5 {
            assert_eq!(director.status().outcome, None);
        }
    }
    assert!(matches!(director.status().objectives[silo].0, ObjectiveState::Failed(_)), "{:?}", director.status().objectives[silo]);
    assert!(matches!(director.status().outcome, Some((Outcome::Lost, _))));
}

/// A T4 unit destroyed before the script sends it out still counts: its objective is given and
/// done, and the rest of the level goes on (2026-12-28). Before, the beat waited for it for good,
/// and the level could not be won.
#[test]
fn destroying_a_unit_before_the_script_sends_it_does_not_stop_the_level() {
    let index = position("the_whetstone");
    let level = &campaign::all()[index];
    let state = |director: &Director, id: &str| director.status().objectives[level.objective.iter().position(|objective| objective.id == id).expect("objective")].0;
    let mut world = MapSource::campaign(index).scenario(SEED).world;
    let mut director = Director::new(index, &world);
    let early = ["rampart", "rampart_escort"].iter().flat_map(|tag| director.tagged_units(tag).to_vec()).collect();
    world.advance_tick(&[SimCommand::SelfDestruct { units: early }]);
    play(&mut world, &mut director, 540 * 10);
    assert_eq!(director.tagged("rampart"), 0);
    assert_eq!(state(&director, "break_rampart"), ObjectiveState::Hidden);
    play(&mut world, &mut director, 540 * 10 + 20);
    assert!(matches!(state(&director, "break_rampart"), ObjectiveState::Done(_)));
    assert_eq!(state(&director, "break_vey"), ObjectiveState::Active);
    assert!(director.status().radio.iter().all(|(_, _, text)| !text.contains("it's moving")), "the script announced a Rampart that is gone");
}
