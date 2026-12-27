//! The tutorial (data/tutorial.toml): every lesson names real units, builds on the same map, and
//! can be won by playing its steps as written. The steps are checked by `sim_engine::tutorial`
//! from snapshots, as the game checks them.

use std::collections::BTreeSet;
use std::sync::Arc;

use sim_engine::ai::{AiBrain, Difficulty};
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{SimId, Team};
use sim_engine::sim::lessons::{self, Goal, Lesson, DEPOSITS, MAP_UNITS};
use sim_engine::sim::scenario::MapSource;
use sim_engine::sim::world::{SimSnapshot, SimWorld};
use sim_engine::math::fp::{fp_int, Vec2Fp};
use sim_engine::tutorial::{failed, next_lesson, progress, CameraStart, Seen, Tutorial};

fn lesson(id: &str) -> Lesson {
    lessons::all().into_iter().find(|lesson| lesson.id == id).unwrap_or_else(|| panic!("no lesson {id}"))
}

fn players_units(world: &SimWorld) -> Vec<SimId> {
    world.snapshot_for(Some(Team::Blue)).units.iter().filter(|unit| unit.team == Team::Blue && !unit.is_structure).map(|unit| unit.id).collect()
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

const NOWHERE: CameraStart = CameraStart { focus: [0.0, 0.0], altitude: 1_000.0 };

fn seen<'a>(snapshot: &'a SimSnapshot, selected: &'a [SimId], db: &'a BlueprintDb) -> Seen<'a> {
    Seen { snapshot, selected, db, focus: [0.0, 0.0], altitude: 1_000.0 }
}

#[test]
fn every_lesson_names_real_units_and_is_laid_out_right() {
    let db = BlueprintDb::standard();
    let all = lessons::all();
    assert!(all.len() >= 5, "only {} lessons", all.len());
    let ids: BTreeSet<&str> = all.iter().map(|lesson| lesson.id.as_str()).collect();
    assert_eq!(ids.len(), all.len(), "lesson ids repeat");
    let problems: Vec<String> = all.iter().flat_map(|lesson| lesson.problems(&db)).collect();
    assert!(problems.is_empty(), "{problems:#?}");
    for lesson in &all {
        assert!(lesson.id.chars().all(|letter| letter.is_ascii_lowercase() || letter == '_'), "{} is not a plain id for a page address", lesson.id);
        assert!(!lesson.title.is_empty() && !lesson.intro.is_empty() && !lesson.outro.is_empty(), "{} needs its text", lesson.id);
    }
}

/// Moving from one lesson to the next restarts the match without drawing a new map, so every
/// lesson has the same ground and deposits, and fog of war off.
#[test]
fn every_lesson_is_on_the_same_map() {
    let first = lessons::all()[0].build(1).world;
    for lesson in lessons::all() {
        let world = MapSource::Lesson(Arc::new(lesson.clone())).scenario(1).world;
        assert_eq!(world.terrain.map_units(), MAP_UNITS, "{}", lesson.id);
        assert_eq!(world.terrain.heights(), first.terrain.heights(), "{}: its ground differs", lesson.id);
        assert_eq!(world.deposits, DEPOSITS.to_vec(), "{}: its deposits differ", lesson.id);
        assert!(!world.config.fog_of_war, "{}: fog of war is on", lesson.id);
        for unit in &world.snapshot().units {
            assert!((0..MAP_UNITS << 12).contains(&unit.x) && (0..MAP_UNITS << 12).contains(&unit.y), "{}: a unit is off the map", lesson.id);
        }
    }
}

/// Lesson one's rings are reached by moving there, as the step says, and not before.
#[test]
fn a_reach_step_is_done_once_the_units_stand_in_the_ring() {
    let db = BlueprintDb::standard();
    let lesson = lesson("look_and_move");
    let step = lesson.step.iter().find(|step| step.goal == Goal::Reach).expect("lesson one sends units somewhere");
    let built = lesson.build(1);
    let mut world = built.world;
    let units = players_units(&world);
    assert!(!progress(step, &seen(&world.snapshot_for(Some(Team::Blue)), &[], &db), NOWHERE).done, "done before moving");
    let [x, y] = step.at.expect("a ring");
    world.advance_tick(&[SimCommand::Move { units, goal: point(x, y) }]);
    for _ in 0..600 {
        world.advance_tick(&[]);
    }
    let snapshot = world.snapshot_for(Some(Team::Blue));
    let reached = progress(step, &seen(&snapshot, &[], &db), NOWHERE);
    assert!(reached.done, "not done after moving there: {reached:?}");
}

/// The tutorial moves through steps already done all at once, and stops at one that is not.
#[test]
fn the_tutorial_passes_steps_already_done() {
    let db = BlueprintDb::standard();
    let index = lessons::find("fight").expect("a fight lesson");
    let mut tutorial = Tutorial::new(lessons::all(), index, Vec::new());
    let world = tutorial.lesson().build(1).world;
    let mut world = world;
    world.advance_tick(&[]);
    let snapshot = world.snapshot_for(Some(Team::Blue));
    let selected = players_units(&world);
    tutorial.update(&Seen { snapshot: &snapshot, selected: &selected, db: &db, focus: [0.0, 0.0], altitude: 1_000.0 });
    // The selection step is done; the fight is not.
    assert_eq!(tutorial.step_index(), 1);
    assert_eq!(tutorial.lesson().step[1].goal, Goal::Destroy);
    assert!(!tutorial.lesson_done());
}

/// Runs a lesson's world with the player's units attack-moving at Red's start, or holding where
/// they are, until Red is gone or time is up. Whether the player won, and the ticks it took.
fn play_fight(lesson: &Lesson, charge: bool, seed: u64) -> (bool, u32) {
    let built = lesson.build(seed);
    let mut world = built.world;
    // Past everything of Red's, as the fight lesson says to click.
    let red_start = point(3_400, 2_560);
    let mut commands = built.opening_commands;
    if charge {
        commands.push(SimCommand::AttackMove { units: players_units(&world), goal: red_start });
    }
    world.advance_tick(&commands);
    let destroy = lesson.step.iter().find(|step| step.goal == Goal::Destroy).expect("a fight");
    let db = BlueprintDb::standard();
    for _ in 0..3_000 {
        world.advance_tick(&[]);
        let snapshot = world.snapshot_for(Some(Team::Blue));
        if failed(lesson, &snapshot) {
            return (false, world.current_tick);
        }
        if progress(destroy, &seen(&snapshot, &[], &db), NOWHERE).done {
            return (true, world.current_tick);
        }
    }
    (false, world.current_tick)
}

/// Each fight can be won by doing what its steps say, without fine control, so that a new player
/// can finish it. The cost lesson says to wait for the enemy, or to attack-move.
#[test]
fn every_fight_can_be_won_as_its_steps_say() {
    for (id, charge) in [("fight", true), ("what_things_cost", false), ("what_things_cost", true), ("counters_on_the_ground", true), ("counters_in_the_air", false)] {
        let lesson = lesson(id);
        for seed in 1..=3 {
            let (won, ticks) = play_fight(&lesson, charge, seed);
            assert!(won, "{id} (charging: {charge}) seed {seed}: lost, or still going after {ticks} ticks");
        }
    }
}

/// Nobody is attacked while they read: a lesson holds the clock through every step before its
/// fight, unless a minute of doing nothing costs the player no health at all.
#[test]
fn a_lesson_under_attack_waits_for_its_reader() {
    let mut held = Vec::new();
    for (index, lesson) in lessons::all().iter().enumerate() {
        let Some(fight) = lesson.step.iter().position(|step| step.goal == Goal::Destroy) else { continue };
        if lesson.step[..fight].iter().all(|step| step.hold) {
            assert!(Tutorial::new(lessons::all(), index, Vec::new()).holds_clock(), "{}", lesson.id);
            held.push(lesson.id.clone());
            continue;
        }
        let built = lesson.build(1);
        let mut world = built.world;
        let before = players_units(&world).len();
        world.advance_tick(&built.opening_commands);
        for _ in 0..600 {
            world.advance_tick(&[]);
        }
        let snapshot = world.snapshot_for(Some(Team::Blue));
        let unhurt = snapshot.units.iter().filter(|unit| unit.team == Team::Blue && unit.health_permille >= 1000).count();
        assert_eq!(unhurt, before, "{}: the player is hurt while reading a step that runs the clock", lesson.id);
    }
    assert!(held.len() >= 3, "only {held:?} hold the clock");
}

/// A selection step asks for no more units than are left, or losing one would leave no way on.
#[test]
fn a_select_step_asks_for_no_more_than_are_left() {
    let db = BlueprintDb::standard();
    let lesson = lesson("counters_in_the_air");
    let step = &lesson.step[0];
    let world = lesson.build(1).world;
    let mut snapshot = SimSnapshot::clone(&world.snapshot_for(Some(Team::Blue)));
    let anti_air = db.id("t1_mobile_aa").0;
    let left: Vec<SimId> = snapshot.units.iter().filter(|unit| unit.blueprint == anti_air).map(|unit| unit.id).take(5).collect();
    snapshot.units.retain(|unit| unit.blueprint != anti_air || left.contains(&unit.id));
    assert!(progress(step, &seen(&snapshot, &left, &db), NOWHERE).done);
    let short = progress(step, &seen(&snapshot, &left[1..], &db), NOWHERE);
    assert_eq!((short.done, short.note.as_deref()), (false, Some("4 of 5 selected")));
}

/// The tutorial opens at the first lesson not yet done, and at the first again once all are.
#[test]
fn the_tutorial_goes_on_from_the_next_lesson() {
    let ids: Vec<String> = lessons::all().into_iter().map(|lesson| lesson.id).collect();
    assert_eq!(next_lesson(&[]).as_ref(), Some(&ids[0]));
    assert_eq!(next_lesson(&ids[..2]).as_ref(), Some(&ids[2]));
    assert_eq!(next_lesson(&ids), None);
}

/// The first match's guide, followed as written with T1 tanks and nothing else, beats the
/// Beginner AI: every step can be done, in its order, and the last is a win.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn following_the_guide_wins_the_first_match() {
    let db = BlueprintDb::standard();
    let guide = lessons::first_match();
    let problems = guide.problems(&db);
    assert!(problems.is_empty(), "{problems:#?}");
    for seed in 1..=2 {
        let built = MapSource::Skirmish.scenario(seed);
        let mut world = built.world;
        let mut brain = AiBrain::with_difficulty(Team::Red, seed, world.starts, Difficulty::Beginner);
        let commander = players_units(&world)[0];
        world.advance_tick(&built.opening_commands);
        let start = world.starts[0];
        let from_start = |(x, y): (u32, u32)| (i64::from(x) * 20 - start.x.to_num::<i64>()).pow(2) + (i64::from(y) * 20 - start.y.to_num::<i64>()).pow(2);
        let mut deposits = world.deposits.clone();
        deposits.sort_by_key(|&cell| from_start(cell));
        let (mut step, mut ordered, mut sent) = (0, None, 0);
        // An hour at the most.
        while step < guide.step.len() && world.current_tick < 36_000 {
            let snapshot = world.snapshot_for(Some(Team::Blue));
            let mut commands = brain.think(&world);
            if progress(&guide.step[step], &seen(&snapshot, &[commander], &db), NOWHERE).done {
                step += 1;
                continue;
            }
            let current = &guide.step[step];
            let of = |key: &str| snapshot.units.iter().filter(|unit| unit.team == Team::Blue && unit.blueprint == db.id(key).0).collect::<Vec<_>>();
            // Each step's orders once, as someone reading it would give them.
            if ordered != Some(step) {
                ordered = Some(step);
                match current.unit.as_deref() {
                    Some("t1_medium_tank") => {
                        let factory = of("land_factory_t1")[0].id;
                        commands.push(SimCommand::QueueUnit { factory, blueprint: db.id("t1_medium_tank"), count: current.count() });
                        commands.push(SimCommand::Assist { units: vec![commander], target: factory });
                    }
                    Some(key) if current.goal == Goal::Have => {
                        let blueprint = db.id(key);
                        let have = of(key).len();
                        let mut places: Vec<(u32, u32)> = if key == "mass_extractor" {
                            deposits[have..].to_vec()
                        } else {
                            let (x, y) = ((start.x.to_num::<i32>() / 20) as u32, (start.y.to_num::<i32>() / 20) as u32);
                            let mut places: Vec<_> = (0..12).flat_map(|row| (0..12).map(move |column| (x + 8 * column - 44, y + 8 * row - 44))).collect();
                            places.sort_by_key(|&cell| from_start(cell));
                            places
                        };
                        places.retain(|&(x, y)| world.can_place(blueprint, x, y));
                        commands.extend(places.into_iter().take(current.count() as usize - have).enumerate().map(|(index, (cell_x, cell_y))| SimCommand::Build { units: vec![commander], blueprint, cell_x, cell_y, queued: index > 0 }));
                    }
                    _ => {}
                }
            }
            if current.goal == Goal::Win && world.current_tick.is_multiple_of(600) {
                let tanks: Vec<SimId> = of("t1_medium_tank").iter().map(|unit| unit.id).collect();
                let target = snapshot.units.iter().find(|unit| unit.team == Team::Red && unit.blueprint == db.id("command_rig").0 && !unit.remembered);
                sent += 1;
                commands.push(SimCommand::QueueUnit { factory: of("land_factory_t1")[0].id, blueprint: db.id("t1_medium_tank"), count: 5 });
                commands.push(match target {
                    Some(enemy) => SimCommand::Attack { units: tanks, target: enemy.id },
                    None => SimCommand::AttackMove { units: tanks, goal: world.starts[1] },
                });
            }
            world.advance_tick(&commands);
        }
        let minutes = f64::from(world.current_tick) / 600.0;
        eprintln!("seed {seed}: the guide's step {step} of {} after {minutes:.1} minutes, {sent} orders to attack", guide.step.len());
        assert_eq!(step, guide.step.len(), "seed {seed}: stuck after {minutes:.1} minutes at: {}", guide.step[step.min(guide.step.len() - 1)].text);
        assert!(minutes < 35.0, "seed {seed}: a first match takes {minutes:.1} minutes");
    }
}

/// The economy lesson's steps, played as written: extractors on the deposits, two generators, a
/// factory, and three tanks from it, built in good time from the starting materiel.
#[test]
fn the_economy_lesson_can_be_played_through() {
    let db = BlueprintDb::standard();
    let lesson = lesson("economy");
    let built = lesson.build(1);
    let mut world = built.world;
    let commander = players_units(&world)[0];
    let blueprint = |key: &str| db.id(key);
    let mut commands = Vec::new();
    for (index, &(x, y)) in DEPOSITS.iter().take(3).enumerate() {
        commands.push(SimCommand::Build { units: vec![commander], blueprint: blueprint("mass_extractor"), cell_x: x, cell_y: y, queued: index > 0 });
    }
    for (x, y) in [(56, 124), (56, 130)] {
        commands.push(SimCommand::Build { units: vec![commander], blueprint: blueprint("power_generator"), cell_x: x, cell_y: y, queued: true });
    }
    commands.push(SimCommand::Build { units: vec![commander], blueprint: blueprint("land_factory_t1"), cell_x: 64, cell_y: 126, queued: true });
    world.advance_tick(&commands);
    let mut queued = false;
    let seen_step = |world: &SimWorld, index: usize| {
        let snapshot = world.snapshot_for(Some(Team::Blue));
        progress(&lesson.step[index], &seen(&snapshot, &[], &db), NOWHERE).done
    };
    for _ in 0..6_000 {
        world.advance_tick(&[]);
        if !queued {
            let factory = world.snapshot_for(Some(Team::Blue)).units.iter().find(|unit| unit.blueprint == blueprint("land_factory_t1").0 && unit.built_permille >= 1000).map(|unit| unit.id);
            if let Some(factory) = factory {
                world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: blueprint("t1_medium_tank"), count: 3 }, SimCommand::Assist { units: vec![commander], target: factory }]);
                queued = true;
            }
        }
        if seen_step(&world, 5) {
            break;
        }
    }
    let minutes = f64::from(world.current_tick) / 600.0;
    for index in 1..=5 {
        assert!(seen_step(&world, index), "step {} not done after {minutes:.1} minutes: {}", index + 1, lesson.step[index].text);
    }
    assert!(minutes < 8.0, "the economy lesson takes {minutes:.1} minutes");
    eprintln!("economy lesson played through in {minutes:.1} minutes");
}

