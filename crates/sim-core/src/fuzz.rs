//! The order fuzzer (2026-12-09): AI-vs-AI matches with a stream of random orders mixed into each
//! player's own, checked against every rule in `invariants` after each tick. The AIs keep a match
//! going, building bases and armies and fighting, while the random orders do what no AI does on
//! its own: cancel builds half done, send ships inland, attack-move aircraft past the edge, queue
//! a factory's upgrade and take it back, self-destruct a transport full of tanks. Every order is
//! one a player could give: their own units, and points, cells and targets the input layer could
//! send. When a rule breaks, or the simulation panics, the run keeps its replay, which plays the
//! match to that tick exactly, in the game as in a test.
//!
//! Since 2026-12-27 a run also plays the match as the rest of the game would: with players of
//! any faction, difficulty and strategy; drawn for every player and for a watcher now and then;
//! going on from a copy of the world, as a replay's timeline does; and with orders no copy of the
//! game sends but anyone online could (`hostile_order`), cut down to their sender's own units as
//! theirs are (`SimWorld::owned_by`). None of these may break a rule, panic or part the replay.
//!
//! The random orders draw from a generator of their own, seeded from the match's seed: the
//! simulation's own never sees them, so a fuzz run is as deterministic as any match.

use crate::ai::{ai_commands, AiBrain, Difficulty};
use crate::ai_strategy::Strategy;
use crate::invariants::{Invariants, Violation};
use crate::math::fp::{Fp, Vec2Fp, FP_FRAC_BITS};
use crate::math::rng::SimRng;
use crate::replay::{MapRef, Replay};
use crate::sim::blueprints::{BlueprintId, EnhancementId, FactionId, UnitClass};
use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::components::{Blueprinted, BuildTask, Builder, FinishJob, MoveClass, Order, OrderKind, PlayerId, Position, RallyKind, RallyStop, SimId, UnitStats};
use crate::sim::config::TERRAIN_CELL_UNITS;
use crate::sim::world::{MatchResult, SimWorld};

/// How a fuzz run is played.
#[derive(Clone, Debug)]
pub struct FuzzSettings {
    pub map: MapRef,
    pub per_team: usize,
    /// The longest a match runs, in ticks.
    pub max_ticks: u32,
    /// Each player's chance each tick of a random order, in thousandths: 20 is one order every 5
    /// seconds on average, some 12 a minute. More, and the orders undo the AI's faster than it
    /// builds: at 50 a match was still ten units a side after 13 minutes, with nothing to fight.
    pub orders_permille: u32,
    /// Ticks at the start with no random orders, while the AIs lay out their bases.
    pub quiet_ticks: u32,
    /// Whether the AIs play too. Without them, only random orders move anything, and a match
    /// rarely gets past its first factory.
    pub ai: bool,
    /// Whether the players' factions, and the AIs' difficulties and strategies, are any, picked
    /// by the seed, or all Garrison Corps, Normal and Balanced.
    pub mixed: bool,
    /// Each player's chance each tick of an order only a broken or a hostile program would send,
    /// in thousandths, from the end of the quiet ticks.
    pub hostile_permille: u32,
    /// Every this many ticks, the world is drawn for each player and for a watcher, and every
    /// tenth time, the match goes on from a copy of it.
    pub look_every: u32,
}

impl Default for FuzzSettings {
    fn default() -> Self {
        Self { map: MapRef::Skirmish, per_team: 1, max_ticks: 18_000, orders_permille: 20, quiet_ticks: 1_200, ai: true, mixed: true, hostile_permille: 10, look_every: 50 }
    }
}

/// What a fuzz run found.
pub struct FuzzOutcome {
    pub seed: u64,
    pub ticks: u32,
    pub result: Option<MatchResult>,
    /// The rules broken, in the order they broke. The run stops at the tick of the first.
    pub violations: Vec<Violation>,
    /// The simulation's panic message, if it panicked, and on which tick.
    pub panic: Option<(u32, String)>,
    /// Whether playing the replay again gave the same checksums: a fuzzed order that played out
    /// differently a second time would part online players. Not checked after a panic.
    pub replay_matches: bool,
    /// Every order of the match, the AIs' and the random ones, to replay it to where it stopped.
    pub replay: Replay,
}

impl FuzzOutcome {
    pub fn failed(&self) -> bool {
        !self.violations.is_empty() || self.panic.is_some() || !self.replay_matches
    }
}

/// Plays one fuzzed match for `seed`, checking `invariants` after every tick.
pub fn fuzz_match(settings: &FuzzSettings, seed: u64, mut invariants: Invariants) -> Result<FuzzOutcome, String> {
    let source = settings.map.resolve(settings.per_team)?;
    let mut world = source.scenario(seed).world;
    let mut rng = SimRng::new(seed ^ 0xF0F0_5EED_0DDE_57A7);
    let mut levels = vec![(Difficulty::Normal, Strategy::balanced()); world.players.len()];
    if settings.mixed {
        let factions = world.blueprints.factions().len() as u32;
        for (player, level) in levels.iter_mut().enumerate() {
            world.set_faction(PlayerId(player as u8), FactionId(rng.below(factions) as u8));
            // Easy hardly builds, so it is the rarest.
            let difficulty = [Difficulty::Easy, Difficulty::Normal, Difficulty::Normal, Difficulty::Hard, Difficulty::Hard, Difficulty::Hard][rng.below(6) as usize];
            *level = (difficulty, &Strategy::all()[rng.below(Strategy::all().len() as u32) as usize]);
        }
    }
    let header = Replay::header_for(&world, seed, settings.map.clone(), settings.per_team, |slot| format!("Fuzz {}", slot + 1));
    let mut replay = Replay::new(header);
    let mut brains: Vec<AiBrain> = if settings.ai {
        (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), seed, levels[player].0, levels[player].1)).collect()
    } else {
        Vec::new()
    };
    let mut panic = None;
    while world.current_tick < settings.max_ticks && world.match_result.is_none() {
        let tick = world.current_tick;
        let step = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut commands = ai_commands(&world, &mut brains);
            for player in 0..world.players.len() {
                if tick >= settings.quiet_ticks && rng.below(1000) < settings.orders_permille {
                    if let Some(command) = random_order(&world, PlayerId(player as u8), &mut rng) {
                        commands.push(PlayerCommand { player: PlayerId(player as u8), command });
                    }
                }
                if tick >= settings.quiet_ticks && rng.below(1000) < settings.hostile_permille {
                    let player = PlayerId(player as u8);
                    commands.extend(hostile_order(&world, player, &mut rng).and_then(|order| world.owned_by(player, &order)).map(|command| PlayerCommand { player, command }));
                }
            }
            replay.record(tick, &commands);
            let bare: Vec<SimCommand> = commands.into_iter().map(|given| given.command).collect();
            world.advance_tick(&bare);
            replay.after_tick(&world);
            if settings.look_every > 0 && world.current_tick.is_multiple_of(settings.look_every) {
                let _ = world.snapshot();
                for player in 0..world.players.len() {
                    let _ = world.snapshot_for_player(PlayerId(player as u8));
                }
                if world.current_tick.is_multiple_of(settings.look_every * 10) {
                    world = world.clone();
                }
            }
        }));
        if let Err(payload) = step {
            let message = payload.downcast_ref::<&str>().map(ToString::to_string).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic with no message".to_string());
            panic = Some((tick, message));
            break;
        }
        if invariants.check(&world) > 0 {
            break;
        }
    }
    let replay_matches = if panic.is_some() {
        replay.end = crate::replay::ReplayEnd { tick: world.current_tick, checksum: None, result: None };
        true
    } else {
        replay.finish(&world);
        replay.verify().map_err(|error| error.to_string())?.is_none()
    };
    Ok(FuzzOutcome { seed, ticks: world.current_tick, result: world.match_result, violations: invariants.violations, panic, replay_matches, replay })
}

/// One of the player's units, as the orders see it.
#[derive(Copy, Clone)]
struct Mine {
    id: SimId,
    blueprint: BlueprintId,
    at: Vec2Fp,
}

fn pick<T: Copy>(rng: &mut SimRng, items: &[T]) -> Option<T> {
    (!items.is_empty()).then(|| items[rng.below(items.len() as u32) as usize])
}

/// Up to `most` of `items`, picked at random, in the order they come (as a selection is).
fn some_of<T: Copy>(rng: &mut SimRng, items: &[T], most: u32) -> Vec<T> {
    if items.is_empty() {
        return Vec::new();
    }
    let want = 1 + rng.below(most.min(items.len() as u32));
    if want as usize >= items.len() {
        return items.to_vec();
    }
    let mut chosen: Vec<usize> = Vec::new();
    while chosen.len() < want as usize {
        let index = rng.below(items.len() as u32) as usize;
        if !chosen.contains(&index) {
            chosen.push(index);
        }
    }
    chosen.sort_unstable();
    chosen.into_iter().map(|index| items[index]).collect()
}

/// A point on the map: anywhere, or near something, as a player clicks near what they look at.
fn point(world: &SimWorld, rng: &mut SimRng, near: Option<Vec2Fp>) -> Vec2Fp {
    let max = world.terrain.max_coordinate_raw();
    let raw = match near {
        Some(at) if rng.below(3) > 0 => {
            let spread = 1_500 << FP_FRAC_BITS;
            let offset = |rng: &mut SimRng| rng.below(2 * spread as u32) as i32 - spread;
            (at.x.to_bits().saturating_add(offset(rng)), at.y.to_bits().saturating_add(offset(rng)))
        }
        _ => (rng.below(max as u32) as i32, rng.below(max as u32) as i32),
    };
    Vec2Fp::new(Fp::from_bits(raw.0.clamp(1, max)), Fp::from_bits(raw.1.clamp(1, max)))
}

/// A cell near a point, for a structure's corner.
fn cell_near(world: &SimWorld, rng: &mut SimRng, at: Vec2Fp) -> (u32, u32) {
    let cell = i64::from(TERRAIN_CELL_UNITS) << FP_FRAC_BITS;
    let cells = (i64::from(world.terrain.max_coordinate_raw()) / cell).max(1);
    let wobble = |rng: &mut SimRng| i64::from(rng.below(25)) - 12;
    let x = (i64::from(at.x.to_bits()) / cell + wobble(rng)).clamp(0, cells - 1);
    let y = (i64::from(at.y.to_bits()) / cell + wobble(rng)).clamp(0, cells - 1);
    (x as u32, y as u32)
}

/// A random order a player could give, or none if they have nothing it could be given to.
pub fn random_order(world: &SimWorld, player: PlayerId, rng: &mut SimRng) -> Option<SimCommand> {
    let mut mine: Vec<Mine> = Vec::new();
    let mut others: Vec<(SimId, Vec2Fp)> = Vec::new();
    world.players.get(usize::from(player.0))?;
    for &(id, entity) in &world.units {
        let (Ok(stats), Ok(unit), Ok(position)) = (world.ecs.get::<&UnitStats>(entity), world.ecs.get::<&Blueprinted>(entity), world.ecs.get::<&Position>(entity)) else { continue };
        if stats.owner == player {
            mine.push(Mine { id, blueprint: unit.0, at: position.0.xy() });
        } else {
            others.push((id, position.0.xy()));
        }
    }
    if mine.is_empty() {
        return None;
    }
    let db = &world.blueprints;
    let of = |mine: &Mine| db.get(mine.blueprint);
    let mobile: Vec<Mine> = mine.iter().copied().filter(|unit| !of(unit).is_structure()).collect();
    let builders: Vec<Mine> = mine.iter().copied().filter(|unit| of(unit).build_power > Fp::ZERO && !of(unit).builds.is_empty() && !of(unit).is_structure()).collect();
    let factories: Vec<Mine> = mine.iter().copied().filter(|unit| of(unit).is_factory() && of(unit).is_structure()).collect();
    let silos: Vec<Mine> = mine.iter().copied().filter(|unit| of(unit).is_silo() || of(unit).max_stock > 0).collect();
    let aircraft: Vec<Mine> = mobile.iter().copied().filter(|unit| of(unit).is_air()).collect();
    let transports: Vec<Mine> = aircraft.iter().copied().filter(|unit| of(unit).transport.is_some()).collect();
    let airfields: Vec<Mine> = mine.iter().copied().filter(|unit| of(unit).airfield.is_some()).collect();
    let land: Vec<Mine> = mobile.iter().copied().filter(|unit| matches!(of(unit).move_class(), MoveClass::Land | MoveClass::Hover | MoveClass::Seabed)).collect();
    let commanders: Vec<Mine> = mine.iter().copied().filter(|unit| of(unit).class == UnitClass::Commander).collect();
    let all_ids = |units: &[Mine]| units.iter().map(|unit| unit.id).collect::<Vec<_>>();
    // Most orders go to what a player would select for them; one in ten to any of their units,
    // structures and all, as a box drag over a base would.
    // The commander, most of the time, is left to the AI: without it building, a match stalls
    // at its first factory, and has nothing for the rules to watch.
    let spare_commander = rng.below(10) > 0;
    let mobile: Vec<Mine> = mobile.into_iter().filter(|unit| !(spare_commander && of(unit).class == UnitClass::Commander)).collect();
    let builders: Vec<Mine> = builders.into_iter().filter(|unit| !(spare_commander && of(unit).class == UnitClass::Commander)).collect();
    let chosen: Vec<Mine> = mine.iter().copied().filter(|unit| !(spare_commander && of(unit).class == UnitClass::Commander)).collect();
    let movers = if rng.below(10) == 0 { chosen.clone() } else { mobile.clone() };
    let group = some_of(rng, &movers, 12);
    let units = all_ids(&group);
    let near = group.first().map(|unit| unit.at);
    let any_target = |rng: &mut SimRng| -> Option<SimId> {
        if !others.is_empty() && rng.below(4) > 0 { pick(rng, &others).map(|other| other.0) } else { pick(rng, &mine).map(|unit| unit.id) }
    };
    let enemy = |rng: &mut SimRng| pick(rng, &others).map(|other| other.0);
    let roll = rng.below(1000);
    let command = match roll {
        0..=139 => SimCommand::Move { units, goal: point(world, rng, near) },
        140..=249 => SimCommand::AttackMove { units, goal: point(world, rng, near) },
        250..=279 => SimCommand::FormationMove { units, goal: point(world, rng, near), attack: rng.below(2) == 0, queued: rng.below(3) == 0 },
        280..=299 => SimCommand::SpreadAttack { units, goal: point(world, rng, near), queued: rng.below(3) == 0 },
        300..=319 => SimCommand::QueueMove { units, goal: point(world, rng, near), attack: rng.below(2) == 0 },
        320..=344 => {
            let count = 2 + rng.below(3);
            let points = (0..count).map(|_| point(world, rng, near)).collect();
            SimCommand::Patrol { units, points, queued: rng.below(4) == 0 }
        }
        345..=364 => {
            let facing = Vec2Fp::new(Fp::from_bits(rng.below(8192) as i32 - 4096), Fp::from_bits(rng.below(8192) as i32 - 4096));
            let goal = point(world, rng, near);
            let order = match rng.below(4) {
                0 => SimCommand::Move { units, goal },
                1 => SimCommand::AttackMove { units, goal },
                2 => SimCommand::QueueMove { units, goal, attack: false },
                _ => SimCommand::FormationMove { units, goal, attack: true, queued: false },
            };
            SimCommand::Faced { facing, order: Box::new(order) }
        }
        365..=379 => SimCommand::Stop { units },
        380..=419 => SimCommand::Attack { units, target: enemy(rng)? },
        420..=429 => SimCommand::QueueAttack { units, target: enemy(rng)? },
        430..=439 => SimCommand::Follow { units, target: any_target(rng)? },
        440..=449 => SimCommand::AttackGround { units, point: point(world, rng, near) },
        450..=559 => {
            // A build, by a builder, of something it builds, near it.
            let builder = pick(rng, &builders)?;
            let blueprint = pick(rng, &of(&builder).builds)?;
            let crew = some_of(rng, &builders, 4);
            let mut units = all_ids(&crew);
            if !units.contains(&builder.id) {
                units.insert(0, builder.id);
            }
            let (cell_x, cell_y) = cell_near(world, rng, builder.at);
            SimCommand::Build { units, blueprint, cell_x, cell_y, queued: rng.below(2) == 0 }
        }
        560..=679 => {
            let factory = pick(rng, &factories)?;
            let blueprint = pick(rng, &of(&factory).builds)?;
            SimCommand::QueueUnit { factory: factory.id, blueprint, count: 1 + rng.below(5) }
        }
        680..=699 => SimCommand::Assist { units: all_ids(&some_of(rng, &builders, 4)), target: pick(rng, &mine)?.id },
        700..=714 => SimCommand::Repair { units: all_ids(&some_of(rng, &builders, 4)), target: pick(rng, &mine)?.id },
        715..=724 => SimCommand::Finish { units: all_ids(&some_of(rng, &builders, 4)), target: pick(rng, &mine)?.id },
        725..=739 => SimCommand::Reclaim { units: all_ids(&some_of(rng, &builders, 4)), target: any_target(rng)? },
        740..=749 => SimCommand::Capture { units: all_ids(&some_of(rng, &builders, 4)), target: enemy(rng)? },
        750..=774 => {
            // Something about a builder's queue: cancel a task, move it, or queue it again.
            let builder = pick(rng, &builders)?;
            let entity = world.unit_entity(builder.id)?;
            let task = {
                let tasks = world.ecs.get::<&Builder>(entity).ok()?;
                pick(rng, &tasks.tasks)?
            };
            let units = vec![builder.id];
            match rng.below(4) {
                0 => SimCommand::MoveOrder { units, task, goal: point(world, rng, Some(builder.at)) },
                1 => {
                    let (cell_x, cell_y) = cell_near(world, rng, builder.at);
                    SimCommand::MoveBuild { units, task, cell_x, cell_y }
                }
                2 => SimCommand::QueueTask { units, task },
                _ => SimCommand::CancelTask { units, task },
            }
        }
        775..=789 => {
            let units = all_ids(&some_of(rng, &chosen, 4));
            SimCommand::Upgrade { units }
        }
        790..=794 => SimCommand::CancelUpgrade { units: all_ids(&some_of(rng, &chosen, 4)) },
        795..=809 => {
            let factory = pick(rng, &factories)?;
            match rng.below(8) {
                6 => SimCommand::AddRally { factory: factory.id, stop: RallyStop { point: point(world, rng, Some(factory.at)), kind: rally_kind(rng) }, queued: rng.below(3) > 0 },
                7 => SimCommand::MoveRally { factory: factory.id, index: rng.below(4), point: point(world, rng, Some(factory.at)) },
                4 => SimCommand::RemoveQueuedBefore { factory: factory.id, blueprint: pick(rng, &of(&factory).builds)?, later: rng.below(3), count: rng.below(6) },
                0 => SimCommand::ClearQueue { factory: factory.id },
                1 => SimCommand::RemoveQueued { factory: factory.id, blueprint: pick(rng, &of(&factory).builds)? },
                2 => SimCommand::SetRepeat { factory: factory.id, repeat: rng.below(2) == 0 },
                3 => SimCommand::SetFerry { factory: factory.id, transport: pick(rng, &transports)?.id },
                _ => SimCommand::SetRally { factory: factory.id, point: point(world, rng, Some(factory.at)) },
            }
        }
        810..=824 => {
            let chosen = all_ids(&some_of(rng, &silos, 3));
            if chosen.is_empty() {
                return None;
            }
            match rng.below(3) {
                0 => SimCommand::BuildMissiles { silos: chosen, count: 1 + rng.below(3) },
                1 => SimCommand::RemoveMissiles { silos: chosen, count: 1 + rng.below(2) },
                _ => SimCommand::SetMissileRepeat { silos: chosen, repeat: rng.below(2) == 0 },
            }
        }
        825..=839 => SimCommand::SetPaused { units: all_ids(&some_of(rng, &chosen, 4)), paused: rng.below(2) == 0 },
        840..=849 => SimCommand::SetCloak { units: all_ids(&some_of(rng, &chosen, 6)), on: rng.below(2) == 0 },
        850..=859 => SimCommand::SetSurfaced { units: all_ids(&some_of(rng, &mobile, 6)), surfaced: rng.below(2) == 0 },
        860..=874 => {
            let commander = pick(rng, &commanders)?;
            let options: Vec<_> = db.enhancements_for(commander.blueprint).map(|enhancement| enhancement.id).collect();
            SimCommand::Enhance { units: vec![commander.id], enhancement: pick(rng, &options)? }
        }
        875..=884 => SimCommand::Discharge { unit: pick(rng, &commanders)?.id, target: enemy(rng)? },
        885..=904 => SimCommand::Load { units: all_ids(&some_of(rng, &land, 6)), transport: pick(rng, &transports)?.id },
        905..=919 => {
            let transport = pick(rng, &transports)?;
            SimCommand::Unload { transports: vec![transport.id], point: point(world, rng, Some(transport.at)) }
        }
        920..=926 => SimCommand::Refit { units: all_ids(&some_of(rng, &aircraft, 6)), staging: pick(rng, &airfields)?.id },
        // Refuel and repair at the nearest airfield, or a named one, now or queued.
        927..=934 => {
            let staging = if rng.below(2) == 0 { None } else { Some(pick(rng, &airfields)?.id) };
            SimCommand::Dock { units: all_ids(&some_of(rng, &aircraft, 6)), staging, queued: rng.below(2) == 0 }
        }
        935..=944 => SimCommand::Teleport { units: all_ids(&some_of(rng, &commanders, 1)), point: point(world, rng, None) },
        // Blowing things up is rare, and a commander almost never: it ends the match.
        945..=949 => {
            let units: Vec<SimId> = all_ids(&some_of(rng, &chosen, 2)).into_iter().filter(|id| rng.below(20) == 0 || !commanders.iter().any(|commander| commander.id == *id)).collect();
            SimCommand::SelfDestruct { units }
        }
        // Sharing with an ally, in a team match.
        950..=964 => {
            let allies: Vec<PlayerId> = world.players_of(world.players[player.index()]).filter(|&other| other != player).collect();
            let to = pick(rng, &allies)?;
            if rng.below(2) == 0 {
                SimCommand::SendResources { from: player, to, mass: rng.below(2_000), energy: rng.below(20_000) }
            } else {
                SimCommand::GiveUnits { units: all_ids(&some_of(rng, &chosen, 6)), to }
            }
        }
        _ => SimCommand::AttackMove { units: all_ids(&aircraft), goal: point(world, rng, None) },
    };
    Some(command)
}

/// An order no copy of the game sends, but anyone online could: a unit twice, someone else's, long
/// dead or never made; a point off the map, or as far off as a number goes; a cell or a unit type
/// there is none of; another player's route; a task its builder could not have been given. The
/// caller cuts it down to what its sender owns, as every order online is (`SimWorld::owned_by`).
pub fn hostile_order(world: &SimWorld, player: PlayerId, rng: &mut SimRng) -> Option<SimCommand> {
    let own: Vec<SimId> = world.units.iter().filter(|unit| world.owns(player, unit.0)).map(|unit| unit.0).filter(|id| world.commanders[usize::from(player.0)] != Some(*id) || rng.below(10) == 0).collect();
    let one = pick(rng, &own)?;
    let any_unit = |rng: &mut SimRng| match rng.below(8) {
        0 => SimId(u32::MAX),
        1 => SimId(rng.below(world.next_sim_id + 5)),
        2 => pick(rng, &world.wrecks).map_or(one, |wreck| wreck.0),
        3 => pick(rng, &world.projectiles).map_or(one, |projectile| projectile.0),
        4 => pick(rng, &world.carried).map_or(one, |carried| carried.0),
        _ => pick(rng, &world.units).map_or(one, |unit| unit.0),
    };
    let extreme = |rng: &mut SimRng| match rng.below(5) {
        0 => i32::MIN,
        1 => i32::MAX,
        2 => 0,
        3 => -1,
        _ => rng.below(u32::MAX) as i32,
    };
    let wild_point = |rng: &mut SimRng| if rng.below(2) == 0 { point(world, rng, None) } else { Vec2Fp::new(Fp::from_bits(extreme(rng)), Fp::from_bits(extreme(rng))) };
    let wild_cell = |rng: &mut SimRng| match rng.below(4) {
        0 => u32::MAX,
        1 => world.terrain.cells_per_side() as u32 - 1,
        2 => 0,
        _ => rng.below(world.terrain.cells_per_side() as u32 + 4),
    };
    // A type of unit there is, whoever builds it, or one there is not.
    let wild_type = |rng: &mut SimRng| if rng.below(6) == 0 { BlueprintId(rng.below(65_536) as u16) } else { pick(rng, &world.units).and_then(|unit| world.ecs.get::<&Blueprinted>(unit.1).ok().map(|unit| unit.0)).filter(|_| rng.below(3) == 0).unwrap_or(BlueprintId(rng.below(world.blueprints.iter().count() as u32) as u16)) };
    // Their own, some of them twice, in no order, with some that are not theirs.
    let mut units = some_of(rng, &own, 8);
    for _ in 0..rng.below(4) {
        let extra = if rng.below(2) == 0 { units[rng.below(units.len() as u32) as usize] } else { any_unit(rng) };
        units.insert(rng.below(units.len() as u32 + 1) as usize, extra);
    }
    let wild_order = |rng: &mut SimRng| {
        // Mostly the route of an order somebody is on.
        let theirs = pick(rng, &world.units).and_then(|unit| world.ecs.get::<&Order>(unit.1).ok().map(|order| *order)).unwrap_or(Order::IDLE);
        let kind = [OrderKind::Idle, OrderKind::Move, OrderKind::AttackMove, OrderKind::Attack, OrderKind::Refit, theirs.kind][rng.below(6) as usize];
        Order { kind, route: if rng.below(4) == 0 { rng.below(u32::MAX) } else { theirs.route }, slot: Some(wild_point(rng)), slot_ticks: rng.below(u32::MAX), ..theirs }
    };
    let task = match rng.below(8) {
        0 | 1 => BuildTask::Build { blueprint: wild_type(rng), cell_x: wild_cell(rng), cell_y: wild_cell(rng), site: (rng.below(2) == 0).then(|| any_unit(rng)) },
        2 => BuildTask::Walk { order: wild_order(rng), started: rng.below(2) == 0 },
        3 => BuildTask::Assist { target: any_unit(rng) },
        4 => BuildTask::Reclaim { target: any_unit(rng) },
        5 => BuildTask::Repair { target: any_unit(rng) },
        6 => BuildTask::Capture { target: any_unit(rng) },
        _ => BuildTask::Finish { target: any_unit(rng), job: [FinishJob::Unseen, FinishJob::Work, FinishJob::Item { progress: i64::MIN }][rng.below(3) as usize] },
    };
    let count = if rng.below(2) == 0 { u32::MAX } else { rng.below(300) };
    let yes = rng.below(2) == 0;
    Some(match rng.below(46) {
        0 => SimCommand::Move { units, goal: wild_point(rng) },
        1 => SimCommand::AttackMove { units, goal: wild_point(rng) },
        2 => SimCommand::Follow { units, target: any_unit(rng) },
        3 => SimCommand::Attack { units, target: any_unit(rng) },
        4 => SimCommand::QueueAttack { units, target: any_unit(rng) },
        5 => SimCommand::AttackGround { units, point: wild_point(rng) },
        6 => {
            let points = (0..rng.below(4)).map(|_| wild_point(rng)).collect();
            SimCommand::Patrol { units, points, queued: yes }
        }
        7 => SimCommand::QueueMove { units, goal: wild_point(rng), attack: yes },
        8 => SimCommand::SpreadAttack { units, goal: wild_point(rng), queued: yes },
        9 => SimCommand::FormationMove { units, goal: wild_point(rng), attack: yes, queued: rng.below(2) == 0 },
        10 | 11 => {
            let inner = match rng.below(4) {
                0 => SimCommand::Stop { units },
                1 => SimCommand::Faced { facing: wild_point(rng), order: Box::new(SimCommand::Move { units, goal: wild_point(rng) }) },
                2 => SimCommand::FormationMove { units, goal: wild_point(rng), attack: yes, queued: rng.below(2) == 0 },
                _ => SimCommand::QueueMove { units, goal: wild_point(rng), attack: yes },
            };
            SimCommand::Faced { facing: wild_point(rng), order: Box::new(inner) }
        }
        12..=16 => SimCommand::QueueTask { units, task },
        17 => SimCommand::MoveOrder { units, task, goal: wild_point(rng) },
        18 => SimCommand::MoveBuild { units, task, cell_x: wild_cell(rng), cell_y: wild_cell(rng) },
        19 | 20 => SimCommand::Build { units, blueprint: wild_type(rng), cell_x: wild_cell(rng), cell_y: wild_cell(rng), queued: yes },
        21 => SimCommand::Assist { units, target: any_unit(rng) },
        22 => SimCommand::Reclaim { units, target: any_unit(rng) },
        23 => SimCommand::Repair { units, target: any_unit(rng) },
        24 => SimCommand::Capture { units, target: any_unit(rng) },
        25 => SimCommand::Finish { units, target: any_unit(rng) },
        26 => SimCommand::QueueUnit { factory: one, blueprint: wild_type(rng), count },
        27 => SimCommand::RemoveQueued { factory: one, blueprint: wild_type(rng) },
        28 => SimCommand::Upgrade { units },
        29 => SimCommand::SetRally { factory: one, point: wild_point(rng) },
        30 => SimCommand::SetFerry { factory: one, transport: any_unit(rng) },
        31 => SimCommand::SetCloak { units, on: yes },
        32 => SimCommand::SetSurfaced { units, surfaced: yes },
        33 => SimCommand::Enhance { units, enhancement: EnhancementId(rng.below(40) as u16) },
        34 => SimCommand::Load { units, transport: any_unit(rng) },
        35 => SimCommand::Unload { transports: units, point: wild_point(rng) },
        36 => SimCommand::Teleport { units, point: wild_point(rng) },
        37 => SimCommand::Refit { units, staging: any_unit(rng) },
        38 => SimCommand::Dock { units, staging: Some(any_unit(rng)), queued: yes },
        39 => SimCommand::BuildMissiles { silos: units, count },
        40 => SimCommand::Discharge { unit: one, target: any_unit(rng) },
        41 => SimCommand::AddRally { factory: one, stop: RallyStop { point: wild_point(rng), kind: rally_kind(rng) }, queued: yes },
        42 => SimCommand::MoveRally { factory: one, index: rng.below(40), point: wild_point(rng) },
        43 => SimCommand::SendResources { from: PlayerId(rng.below(14) as u8), to: PlayerId(rng.below(14) as u8), mass: count, energy: rng.below(u32::MAX) },
        44 => SimCommand::GiveUnits { units, to: PlayerId(rng.below(14) as u8) },
        _ => SimCommand::SetPaused { units, paused: yes },
    })
}

fn rally_kind(rng: &mut SimRng) -> RallyKind {
    [RallyKind::Move, RallyKind::Attack, RallyKind::Patrol][rng.below(3) as usize]
}
