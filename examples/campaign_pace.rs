//! Plays a campaign level headless, to tune its pace without playing it: the enemy's script
//! against an idle player, against the skirmish AI playing the player's side, or against that AI
//! with its army guided: it runs the economy, and the army defends the base and goes for the
//! newest primary objective together, as a player who reads the panel would. Prints the radio, each objective
//! as it is given and done, and each side's units every minute.
//!
//! `cargo run --release --example campaign_pace -- the_narrows idle 20`
//! `cargo run --release --example campaign_pace -- the_narrows ai 30`
//! `cargo run --release --example campaign_pace -- the_narrows guided 40 normal`
//! `cargo run --release --example campaign_pace -- the_lantern guided 40 normal naval`
//!
//! `SEED=2` before it plays another match: the AI's play differs from seed to seed.
use sim_engine::ai::{AiBrain, Difficulty};
use sim_engine::ai_strategy::Strategy;
use sim_engine::campaign::Director;
use sim_engine::math::fp::{fp_int, Vec2Fp};
use sim_engine::sim::campaign::{self, Kind, Level, ObjectiveState};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{PlayerId, Position, SimId, Team, UnitStats};
use sim_engine::sim::scenario::MapSource;
use sim_engine::sim::world::SimWorld;

/// How often the guided army is given its orders, in ticks.
const GUIDE_TICKS: u32 = 300;
/// The army goes for an objective once it has this many units, and holds where it is until then.
const GUIDE_ARMY: usize = 14;
/// It comes home for this many of the enemy's units this near one of the player's structures.
const RAID_UNITS: usize = 4;
const RAID_REACH: i32 = 900;

/// The player's units that fight, commander aside.
fn army(world: &SimWorld) -> Vec<SimId> {
    world
        .units
        .iter()
        .filter_map(|&(id, entity)| {
            let stats = world.ecs.get::<&UnitStats>(entity).ok()?;
            let blueprint = world.blueprints.get(world.ecs.get::<&sim_engine::sim::components::Blueprinted>(entity).ok()?.0);
            (stats.team == Team::Blue && !stats.is_structure && !blueprint.is_commander() && blueprint.builds.is_empty() && blueprint.weapon.is_some()).then_some(id)
        })
        .collect()
}

/// The AI's orders without those to the army.
fn without_army(commands: Vec<SimCommand>, army: &[SimId]) -> Vec<SimCommand> {
    let fights = |units: &[SimId]| units.iter().any(|unit| army.contains(unit));
    commands
        .into_iter()
        .filter(|command| match command {
            SimCommand::Move { units, .. }
            | SimCommand::AttackMove { units, .. }
            | SimCommand::QueueMove { units, .. }
            | SimCommand::FormationMove { units, .. }
            | SimCommand::SpreadAttack { units, .. }
            | SimCommand::Attack { units, .. }
            | SimCommand::QueueAttack { units, .. }
            | SimCommand::AttackGround { units, .. }
            | SimCommand::Patrol { units, .. }
            | SimCommand::Stop { units }
            | SimCommand::Follow { units, .. }
            | SimCommand::Load { units, .. } => !fights(units),
            _ => true,
        })
        .collect()
}

/// The enemy's units at the player's base: those that are not structures, near one of the
/// player's.
fn raiders(world: &SimWorld) -> Vec<Vec2Fp> {
    let of = |team: Team, structures: bool| -> Vec<Vec2Fp> {
        world
            .units
            .iter()
            .filter(|&&(_, entity)| world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team && stats.is_structure == structures))
            .filter_map(|&(_, entity)| world.ecs.get::<&Position>(entity).ok().map(|position| Vec2Fp::new(position.0.x, position.0.y)))
            .collect()
    };
    let near = |a: &Vec2Fp, b: &Vec2Fp| (a.x - b.x).abs() < fp_int(RAID_REACH) && (a.y - b.y).abs() < fp_int(RAID_REACH);
    let structures = of(Team::Blue, true);
    of(Team::Red, false).into_iter().filter(|raider| structures.iter().any(|structure| near(raider, structure))).collect()
}

/// Sends the army home if the base is being raided, and otherwise at the newest primary
/// objective being worked on: at the first unit it has to destroy, wherever that is by now, or
/// else at its area.
fn guide(world: &SimWorld, director: &Director, states: &[ObjectiveState], army: &[SimId]) -> Option<SimCommand> {
    let raiders = raiders(world);
    if raiders.len() >= RAID_UNITS {
        return (!army.is_empty()).then(|| SimCommand::AttackMove { units: army.to_vec(), goal: raiders[0] });
    }
    let level: &Level = director.level();
    let (objective, _) = level.objective.iter().zip(states).rev().find(|(objective, state)| objective.kind == Kind::Primary && **state == ObjectiveState::Active)?;
    let target = objective.tag.as_deref().and_then(|tag| director.tagged_units(tag).first().copied());
    let target = target.and_then(|target| world.units.iter().find(|(id, _)| *id == target)).and_then(|&(_, entity)| world.ecs.get::<&Position>(entity).ok().map(|position| Vec2Fp::new(position.0.x, position.0.y)));
    let goal = target.or_else(|| level.area(objective.area.as_deref()?).map(|area| Vec2Fp::new(fp_int(area.at[0]), fp_int(area.at[1]))))?;
    (army.len() >= GUIDE_ARMY).then_some(SimCommand::AttackMove { units: army.to_vec(), goal })
}

fn main() {
    let id = std::env::args().nth(1).unwrap_or_else(|| campaign::all()[0].id.clone());
    let index = campaign::position(&id).unwrap_or_else(|| panic!("no level {id}"));
    let player_is = std::env::args().nth(2).unwrap_or_default();
    let (with_ai, guided) = (player_is == "ai" || player_is == "guided", player_is == "guided");
    let difficulty = std::env::args().nth(4).map_or(Difficulty::Easy, |name| Difficulty::from_name(&name).unwrap_or_else(|| panic!("no difficulty {name}")));
    let strategy = std::env::args().nth(5).map_or_else(Strategy::balanced, |name| Strategy::named(&name).unwrap_or_else(|| panic!("no strategy {name}")));
    let minutes: u32 = std::env::args().nth(3).and_then(|text| text.parse().ok()).unwrap_or(20);
    let seed: u64 = std::env::var("SEED").ok().map_or(1, |seed| seed.parse().expect("SEED is a number"));
    let level = &campaign::all()[index];
    let mut world = MapSource::campaign(index).scenario(seed).world;
    let mut director = Director::new(index, &world);
    let mut player = AiBrain::for_player(&world, PlayerId(0), seed, difficulty, strategy);
    let (mut said, mut states) = (0, Vec::<ObjectiveState>::new());
    while world.current_tick < minutes * 600 && director.status().outcome.is_none() {
        let mut commands = director.think(&world);
        if with_ai {
            let orders = player.think(&world);
            if guided {
                let army = army(&world);
                commands.extend(without_army(orders, &army));
                if world.current_tick.is_multiple_of(GUIDE_TICKS) {
                    commands.extend(guide(&world, &director, &states, &army));
                }
            } else {
                commands.extend(orders);
            }
        }
        world.advance_tick(&commands);
        director.update(&world);
        let status = director.status();
        let time = format!("{:>2}:{:02}", world.current_tick / 600, world.current_tick / 10 % 60);
        // The status keeps only the last lines, so new ones are told by their tick.
        for (_, who, text) in status.radio.iter().filter(|(tick, _, _)| *tick >= said) {
            println!("{time}  {}: {text}", level.speaker[*who].name);
        }
        said = world.current_tick;
        let now: Vec<ObjectiveState> = status.objectives.iter().map(|(state, _)| *state).collect();
        for (index, state) in now.iter().enumerate() {
            if states.get(index) != Some(state) && *state != ObjectiveState::Hidden {
                println!("{time}  objective {}: {}", level.objective[index].id, match state {
                    ObjectiveState::Active => "given",
                    ObjectiveState::Failed(_) => "failed",
                    _ => "done",
                });
            }
        }
        states = now;
        if world.current_tick.is_multiple_of(600) {
            let snapshot = world.snapshot_for(None);
            let count = |team: Team| snapshot.units.iter().filter(|unit| unit.team == team && !unit.is_structure).count();
            println!("{time}  -- units: yours {}, the enemy's {}", count(Team::Blue), count(Team::Red));
        }
    }
    println!("ended at {}:{:02}: {:?}", world.current_tick / 600, world.current_tick / 10 % 60, director.status().outcome.map(|(outcome, _)| outcome));
}
