//! Units that mean to go somewhere and get nowhere, watched for from outside the simulation, as
//! `invariants` watches its rules: nothing here changes the world.

use std::collections::BTreeMap;

use crate::math::fp::{Fp, Vec2Fp};
use crate::sim::components::{Blueprinted, Boarding, Builder, BuildTask, Combat, Construction, LeavingFactory, MoveClass, Order, OrderKind, Position, SimId, UnitStats};
use crate::sim::world::SimWorld;

/// How often, in ticks, units are looked at.
const LOOK_EVERY: u32 = 10;
/// A unit that means to move and stays within `STAY_UNITS` of one spot this long is stuck.
pub const STUCK_TICKS: u32 = 300;
const STAY_UNITS: i32 = 30;
/// One that keeps moving, but in one part of the map this long, goes in circles.
pub const CIRCLING_TICKS: u32 = 900;
const AREA_UNITS: i32 = 400;

#[derive(Clone, Copy)]
struct Watch {
    /// Where it has stayed near, and since when.
    anchor: Vec2Fp,
    since: u32,
    /// Looks in a row at which it did not mean to move.
    lapses: u32,
    /// Where it was when it last came into a new part of the map, and when.
    area: Vec2Fp,
    area_since: u32,
    reported: bool,
}

/// A unit found to get nowhere.
#[derive(Clone, Debug)]
pub struct Stuck {
    pub tick: u32,
    pub unit: SimId,
    /// What kind of trouble it is in, to count the like of it by.
    pub key: String,
    /// The unit, its orders and what is round it.
    pub detail: String,
}

#[derive(Default)]
pub struct StuckWatch {
    units: BTreeMap<u32, Watch>,
    pub found: Vec<Stuck>,
}

impl StuckWatch {
    /// Looks at every unit after a tick, and returns how many it newly found stuck.
    pub fn check(&mut self, world: &SimWorld) -> usize {
        let tick = world.current_tick;
        if !tick.is_multiple_of(LOOK_EVERY) {
            return 0;
        }
        let before = self.found.len();
        let mut seen = BTreeMap::new();
        for &(id, entity) in &world.units {
            let Ok(stats) = world.ecs.get::<&UnitStats>(entity) else { continue };
            if stats.is_structure || world.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let here = world.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let order = *world.ecs.get::<&Order>(entity).expect("units have orders");
            let goal = world.flow_field.goal(order.route).filter(|_| order.kind != OrderKind::Idle);
            let fresh = Watch { anchor: here, since: tick, lapses: 0, area: here, area_since: tick, reported: false };
            let mut watch = self.units.get(&id.0).copied().unwrap_or(fresh);
            let why = means_to_move(world, id, entity);
            if why.is_none() {
                watch.lapses += 1;
                if watch.lapses > 2 {
                    continue;
                }
            } else {
                watch.lapses = 0;
            }
            let air = stats.move_class == MoveClass::Air;
            if here.distance_squared(&watch.anchor) > i64::from(STAY_UNITS).pow(2) {
                (watch.anchor, watch.since) = (here, tick);
            }
            if why.is_none() || here.distance_squared(&watch.area) > i64::from(AREA_UNITS).pow(2) {
                (watch.area, watch.area_since) = (here, tick);
            }
            let what = if why.is_some() && !air && tick - watch.since >= STUCK_TICKS {
                Some("stuck")
            } else if why.is_some() && tick - watch.area_since >= CIRCLING_TICKS && (why != Some("order") || !world.flow_field.is_following(order.route)) {
                Some("circling")
            } else {
                None
            };
            if let (Some(what), false) = (what, watch.reported) {
                watch.reported = true;
                let name = |id: SimId| world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0).key.clone())).unwrap_or_else(|| "gone".into());
                let task = world.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.tasks.first().copied());
                let task_name = task.map_or("", |task| match task {
                    BuildTask::Build { .. } => "build",
                    BuildTask::Assist { .. } => "assist",
                    BuildTask::Reclaim { .. } => "reclaim",
                    BuildTask::Repair { .. } => "repair",
                    BuildTask::Capture { .. } => "capture",
                    BuildTask::Walk { .. } => "walk",
                    BuildTask::Finish { .. } => "finish",
                });
                let target = match task {
                    Some(BuildTask::Assist { target } | BuildTask::Reclaim { target } | BuildTask::Repair { target } | BuildTask::Capture { target } | BuildTask::Finish { target, .. }) => name(target),
                    Some(BuildTask::Build { blueprint, cell_x, cell_y, site }) => format!("{} at {cell_x},{cell_y} site {site:?}", world.blueprints.get(blueprint).key),
                    _ => String::new(),
                };
                let combat = world.ecs.get::<&Combat>(entity).ok().map(|combat| *combat);
                let mut near = Vec::new();
                for &(other, other_entity) in &world.units {
                    let at = world.ecs.get::<&Position>(other_entity).expect("units have positions").0.xy();
                    let other_stats = world.ecs.get::<&UnitStats>(other_entity).expect("units have stats");
                    let reach = i64::from((stats.radius + other_stats.radius).to_num::<i32>()) + 25;
                    if other != id && at.distance_squared(&here) < reach * reach && near.len() < 12 {
                        let kind = world.ecs.get::<&Order>(other_entity).expect("units have orders").kind;
                        near.push(format!("{}#{}{}@{:.0},{:.0}{:?}", if other_stats.team == stats.team { "" } else { "ENEMY " }, other.0, name(other), at.x, at.y, kind));
                    }
                }
                let (cx, cy) = world.terrain.unit_cell_of(here);
                self.found.push(Stuck {
                    tick,
                    unit: id,
                    key: format!("{what} {} {:?} {task_name}{}{}", why.unwrap_or(""), order.kind, if order.slot.is_some() { " slot" } else { "" }, if goal.is_some() && world.flow_field.is_following(order.route) { " following" } else { "" }),
                    detail: format!(
                        "{} P{} r{:.0} at {:.1},{:.1} cell {cx},{cy} passable {} goal {:?} arrive {:?} slot {:?} ticks {} direct {} target {:?} forced {:?} chasing {:?} lineblocked {:?} task {target} | near: {}",
                        name(id), stats.owner.0, stats.radius, here.x, here.y,
                        air || world.terrain.passable_for(stats.move_class, here),
                        goal.map(|goal| format!("{:.0},{:.0}", goal.x, goal.y)),
                        world.flow_field.arrive_radius(order.route).filter(|_| goal.is_some()).map(|radius| radius.to_num::<i32>()),
                        order.slot.map(|slot| format!("{:.0},{:.0}", slot.x, slot.y)),
                        order.slot_ticks, order.direct,
                        combat.and_then(|combat| combat.target).map(name), combat.and_then(|combat| combat.forced_target).map(name),
                        combat.map(|combat| combat.chasing), combat.map(|combat| combat.line_blocked),
                        near.join(" ")
                    ) + &world.formations.get(&order.route).map_or_else(String::new, |travel| {
                        let mut text = format!(" | formation of {} leader {:.0},{:.0} held {} spot {:?}", travel.members.len(), travel.leader.x, travel.leader.y, travel.held_ticks, travel.spot(id));
                        for member in &travel.members {
                            let Some(entity) = world.unit_entity(member.0) else { continue };
                            let order_of = *world.ecs.get::<&Order>(entity).expect("units have orders");
                            let combat = *world.ecs.get::<&Combat>(entity).expect("armed");
                            let at = world.ecs.get::<&Position>(entity).expect("placed").0.xy();
                            if order_of.route != order.route || combat.target.is_some() {
                                text += &format!(" [{}#{} at {:.0},{:.0} {:?} other route {} target {:?} chasing {} leaving {} task {:?}]", name(member.0), member.0 .0, at.x, at.y, order_of.kind, order_of.route != order.route, combat.target.map(name), combat.chasing, world.ecs.get::<&LeavingFactory>(entity).is_ok(), world.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.tasks.first().copied()));
                            }
                        }
                        text
                    }) + &world.ecs.get::<&crate::sim::components::Flight>(entity).map_or_else(|_| String::new(), |flight| format!(" | {:?}", *flight)),
                });
            }
            seen.insert(id.0, watch);
        }
        self.units = seen;
        self.found.len() - before
    }
}

/// Why a unit should be on the move just now, or `None` if it may well stand where it is.
fn means_to_move(world: &SimWorld, id: SimId, entity: hecs::Entity) -> Option<&'static str> {
    if world.disabled.binary_search_by_key(&id, |unit| unit.0).is_ok() {
        return None;
    }
    if world.ecs.get::<&LeavingFactory>(entity).is_ok() {
        return Some("leaving");
    }
    let stats = world.ecs.get::<&UnitStats>(entity).ok()?;
    let here = world.ecs.get::<&Position>(entity).ok()?.0.xy();
    let order = *world.ecs.get::<&Order>(entity).ok()?;
    let within = |spot: Vec2Fp, reach: Fp| here.distance_squared(&spot) <= crate::math::fp::wide_mul(reach, reach);
    if let Ok(flight) = world.ecs.get::<&crate::sim::components::Flight>(entity) {
        if flight.docked || flight.refit.is_some() || world.patrols.binary_search_by_key(&id, |patrol| patrol.0).is_ok() {
            return None;
        }
        if order.kind == OrderKind::Idle {
            return (flight.speed > Fp::ZERO && world.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.target.is_none())).then_some("landing");
        }
    }
    if order.kind == OrderKind::Idle {
        let builder = world.ecs.get::<&Builder>(entity).ok()?;
        let task = builder.tasks.first()?;
        if world.work_links.iter().any(|link| link.builder == id) || world.ecs.get::<&crate::sim::components::Enhancing>(entity).is_ok() || matches!(task, BuildTask::Assist { .. } | BuildTask::Walk { .. }) || builder.arms > 0 {
            return None;
        }
        return Some("idle-builder");
    }
    let combat = world.ecs.get::<&Combat>(entity).ok().map(|combat| *combat);
    if order.kind != OrderKind::Move && combat.is_some_and(|combat| combat.target.is_some() || combat.ground_target.is_some_and(|spot| within(spot, combat.range))) {
        return None;
    }
    // Or any of its other weapons is on what it was told to attack, and it is not under the water,
    // where a gun does not fire.
    let dived = stats.move_class == MoveClass::Submarine && world.surfaced.binary_search(&id).is_err();
    if order.kind == OrderKind::Attack && !dived {
        let forced = combat.and_then(|combat| combat.forced_target);
        if world.ecs.get::<&crate::sim::components::ExtraWeapons>(entity).is_ok_and(|extras| extras.0.iter().any(|weapon| weapon.target.is_some() && weapon.target == forced)) {
            return None;
        }
    }
    // Its transport is on its way to it.
    let carrier = world.ecs.get::<&Boarding>(entity).ok().and_then(|boarding| world.unit_entity(boarding.transport));
    if carrier.is_some_and(|carrier| world.ecs.get::<&Order>(carrier).is_ok_and(|order| order.kind != OrderKind::Idle)) {
        return None;
    }
    let goal = world.flow_field.goal(order.route)?;
    if world.flow_field.is_following(order.route) {
        let reach = world.flow_field.arrive_radius(order.route).unwrap_or(Fp::ZERO) + stats.radius * 2;
        if within(goal, reach) {
            return None;
        }
    }
    Some("order")
}
