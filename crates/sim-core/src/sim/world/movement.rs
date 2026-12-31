//! The movement step: every unit's way this tick, round its friends and up to its goal.

use super::*;

/// How far from a goal, in unit radii, a moving unit can settle against a crowd.
const CROWD_SETTLE_RADII: i32 = 30;
/// How often a moving unit looks whether the way straight to its goal is clear, in ticks: often
/// while it is not, and now and then while it is, in case something has been built in the way.
const DIRECT_CHECK_TICKS: u32 = 16;
const DIRECT_RECHECK_TICKS: u32 = 64;
/// How often a unit near its group's goal looks whether the way to its own spot is clear, in ticks.
const SPOT_CHECK_TICKS: u32 = 4;
/// It looks no further than this, in map units, the width of the largest maps. A goal further off
/// is followed by its route until it is nearer.
const DIRECT_REACH_UNITS: i32 = 20_480;
/// Within this of its goal, or three of its turning circles if that is more, a unit that is not
/// facing it, within about 18 degrees, goes back to its route, which brings it into the goal's
/// cell to arrive.
const DIRECT_HANDOVER_UNITS: i32 = 100;
const DIRECT_FACING_COSINE: f64 = 0.95;

/// Whether a unit of `radius` could walk in a straight line from `from` to `to`: every cell along
/// the way, and as far to each side as the unit is wide, can be walked on.
pub(super) fn straight_way_is_clear(passable: &impl Fn(Vec2Fp) -> bool, from: Vec2Fp, to: Vec2Fp, radius: Fp) -> bool {
    let away = to - from;
    let length = sqrt_wide(away.length_squared());
    if length > fp_int(DIRECT_REACH_UNITS) {
        return false;
    }
    if length == Fp::ZERO {
        return true;
    }
    let along = away.normalized();
    let side = Vec2Fp::new(-along.y, along.x).scaled(radius);
    // The lines to each side start a cell on: a unit beside a wall may walk away from it.
    let start = from + along.scaled(fp_int(super::super::config::TERRAIN_CELL_UNITS).min(length));
    let beside_is_open = |side: Vec2Fp| passable(start + side) && every_cell_is_open(passable, start + side, to + side);
    every_cell_is_open(passable, from, to) && (radius == Fp::ZERO || (beside_is_open(side) && beside_is_open(side.scaled(-Fp::ONE))))
}

/// Whether every cell a straight line crosses, after the one it starts in, can be walked on: a unit
/// against a wall may be a hair inside it, and can walk out. Where it passes exactly through
/// a corner, both cells beside the corner must be too. A look at a point every cell's width missed
/// a line of cliff one cell wide, laid aslant: an engineer that took the way for clear stood
/// against it for good (2026-12-31).
fn every_cell_is_open(passable: &impl Fn(Vec2Fp) -> bool, from: Vec2Fp, to: Vec2Fp) -> bool {
    let size = i64::from(super::super::config::TERRAIN_CELL_UNITS) << FP_FRAC_BITS;
    let (from_x, from_y) = (i64::from(from.x.to_bits()), i64::from(from.y.to_bits()));
    let (to_x, to_y) = (i64::from(to.x.to_bits()), i64::from(to.y.to_bits()));
    let (across_x, across_y) = ((to_x - from_x).abs(), (to_y - from_y).abs());
    let (step_x, step_y) = ((to_x - from_x).signum(), (to_y - from_y).signum());
    // A point exactly between two cells is in the one behind it, whichever way the line goes, so
    // that mirror images come out the same; a line that runs between two rows needs both.
    let cell = |point: i64, step: i64| (point - i64::from(step > 0)).div_euclid(size);
    let (mut x, mut y) = (cell(from_x, step_x), cell(from_y, step_y));
    let (end_x, end_y) = (cell(to_x, step_x), cell(to_y, step_y));
    let (between_x, between_y) = (step_x == 0 && from_x % size == 0, step_y == 0 && from_y % size == 0);
    let is_open = |x: i64, y: i64| passable(Vec2Fp::new(Fp::from_bits((x * size + size / 2) as i32), Fp::from_bits((y * size + size / 2) as i32)));
    let open = |x: i64, y: i64| is_open(x, y) && (!between_x || is_open(x - 1, y)) && (!between_y || is_open(x, y - 1));
    // How far along each axis the line goes to leave the cell it is in.
    let edge = |cell: i64, step: i64, from: i64| if step > 0 { (cell + 1) * size - from } else { from - cell * size };
    while (x, y) != (end_x, end_y) {
        let (by_x, by_y) = (edge(x, step_x, from_x) * across_y, edge(y, step_y, from_y) * across_x);
        let turn_x = x != end_x && (y == end_y || by_x <= by_y);
        let turn_y = y != end_y && (x == end_x || by_y <= by_x);
        if turn_x && turn_y && !(open(x + step_x, y) && open(x, y + step_y)) {
            return false;
        }
        if turn_x {
            x += step_x;
        }
        if turn_y {
            y += step_y;
        }
        if !open(x, y) {
            return false;
        }
    }
    true
}

/// How far ahead, in ticks, a unit on the ground or the water looks for friends about to cross
/// its way, and how wide a berth it gives them beyond touching: a share of its own radius.
const LOOK_AHEAD_TICKS: i64 = 20;
const LOOK_AHEAD_BERTH_DIVISOR: i64 = 2;

/// Look-ahead avoidance. `desired` is where the unit `me` means to go this tick, and `to_goal` how
/// far it still has to go. Each friend that, going on as it did last tick, will pass closer than a
/// berth within `LOOK_AHEAD_TICKS` (and before the unit gets where it is going) bends the unit's
/// way off to the side it will not be on, the more the sooner and the closer they would pass.
/// The bends add up, so the result cannot depend on the order friends are looked at, and none
/// turns on ids or on rows and columns, so that mirror images steer in mirror image. Speed is
/// kept: the unit goes round, not slower. Friends already touching are left to separation, and
/// enemies to the fight, which this does not change. Two friends meeting dead on both bear to
/// their own right, as people passing in a corridor do.
fn look_ahead(me: &super::super::spatial::GridEntry, grid: &SpatialGrid, max_radius: i32, desired: Vec2Fp, to_goal: Fp) -> Vec2Fp {
    let (vx, vy) = (i64::from(desired.x.to_bits()), i64::from(desired.y.to_bits()));
    let speed = ((vx * vx + vy * vy) as u64).isqrt() as i64;
    if speed == 0 {
        return desired;
    }
    let horizon = LOOK_AHEAD_TICKS.min(i64::from(to_goal.to_bits()) / speed);
    if horizon <= 0 {
        return desired;
    }
    // A friend as fast as this unit, coming the other way, closes at twice its speed.
    let reach = (i64::from(me.radius) + i64::from(max_radius) + 2 * speed * horizon).min(i64::from(i32::MAX)) as i32;
    let (mut steer_x, mut steer_y) = (0i128, 0i128);
    grid.for_each_candidate(Some(me.team), Layer::Mobile, me.x, me.y, reach, |other| {
        if other.index == me.index || other.is_landed != me.is_landed {
            return;
        }
        let (px, py) = (i64::from(other.x) - i64::from(me.x), i64::from(other.y) - i64::from(me.y));
        let touching = i64::from(me.radius) + i64::from(other.radius);
        if px * px + py * py < touching * touching {
            return;
        }
        // This unit's way as seen from the friend's.
        let (rx, ry) = (vx - i64::from(other.velocity[0]), vy - i64::from(other.velocity[1]));
        let closing = px * rx + py * ry;
        let relative_squared = rx * rx + ry * ry;
        // Closest in `closing / relative_squared` ticks: only ahead, and within the horizon.
        if closing <= 0 || relative_squared == 0 || closing >= horizon * relative_squared {
            return;
        }
        let (px, py, rx, ry, closing, relative_squared) = (i128::from(px), i128::from(py), i128::from(rx), i128::from(ry), i128::from(closing), i128::from(relative_squared));
        // Where the friend will be, from this unit, when they are closest, times `relative_squared`.
        let (cx, cy) = (px * relative_squared - rx * closing, py * relative_squared - ry * closing);
        let length = (((cx * cx + cy * cy) as u128).isqrt()) as i128;
        let miss = length / relative_squared;
        let berth = i128::from(touching + i64::from(me.radius) / LOOK_AHEAD_BERTH_DIVISOR);
        if miss >= berth {
            return;
        }
        // Away from where the friend will be; dead on, to the unit's own right.
        let (away_x, away_y, away_length) = if length > 0 {
            (-cx, -cy, length)
        } else {
            let relative = ((rx * rx + ry * ry) as u128).isqrt() as i128;
            (ry, -rx, relative.max(1))
        };
        let how_close = berth - miss;
        let how_soon = i128::from(horizon) * relative_squared - closing;
        let scale = i128::from(speed) * how_close * how_soon;
        let per = away_length * berth * i128::from(horizon) * relative_squared;
        steer_x += away_x * scale / per;
        steer_y += away_y * scale / per;
    });
    if steer_x == 0 && steer_y == 0 {
        return desired;
    }
    let speed = i128::from(speed);
    let (steer_x, steer_y) = (steer_x.clamp(-speed, speed), steer_y.clamp(-speed, speed));
    let (bent_x, bent_y) = (i128::from(vx) + steer_x, i128::from(vy) + steer_y);
    let bent = ((bent_x * bent_x + bent_y * bent_y) as u128).isqrt() as i128;
    if bent == 0 {
        return desired;
    }
    Vec2Fp::new(Fp::from_bits((bent_x * speed / bent) as i32), Fp::from_bits((bent_y * speed / bent) as i32))
}

/// How far beyond its range a unit on an attack-move walks straight at a target it is chasing,
/// before it needs a route there.
const DIRECT_CHASE_UNITS: i32 = 400;
/// How long a unit passes over a target it could not reach when it chased it.
const UNREACHABLE_CHASE_TICKS: u32 = 300;

impl SimWorld {
    pub fn step_movement(&mut self) {
        // Formations whose leader waits this tick, by their routes.
        let waiting = self.step_formations();
        let tick = self.current_tick;
        let formations = &self.formations;
        let units = &self.units;
        let grid = &self.spatial_grid;
        let terrain = &self.terrain;
        let flow = &mut self.flow_field;
        flow.update_moving_goals(terrain, tick, |target| {
            let index = units.binary_search_by_key(&target, |unit| unit.0).ok()?;
            let entry = grid.entry(index);
            Some(Vec2Fp::new(Fp::from_bits(entry.x), Fp::from_bits(entry.y)))
        });
        flow.build_pending(terrain, tick);

        let max_radius = self.max_mobile_radius;
        let max_coordinate = terrain.max_coordinate_raw();
        let disabled = &self.disabled;
        let surfaced = &self.surfaced;
        // Units whose routes have no way on from where they are.
        let mut no_way = Vec::new();
        let mut chases = Vec::new();
        // Units near their group's goal that need a route of their own to their spot.
        let mut to_spots = Vec::new();
        // Units told to attack what they cannot get in reach of.
        let mut out_of_reach = Vec::new();
        let patrols = &self.patrols;
        // Units that have driven out of their factory, with where they were sent.
        let mut left_factory = Vec::new();
        let mut query = self.ecs.query_mut::<(&mut Position, &mut Velocity, &UnitStats, &mut Order, &Combat, Option<&mut Turning>, Option<&Builder>, Option<&LeavingFactory>, Option<&super::super::components::ExtraWeapons>)>();
        let mut view = query.view();
        for (index, &(id, entity)) in units.iter().enumerate() {
            let (position, velocity, stats, order, combat, mut turning, builder, leaving, extras) = view.get_mut(entity).expect("unit list only holds live units");
            if stats.is_structure || stats.move_class == MoveClass::Air {
                continue;
            }
            // Stunned, or held in a tractor beam, it cannot move.
            if !disabled.is_empty() && disabled.binary_search_by_key(&id, |unit| unit.0).is_ok() {
                velocity.0 = Vec3Fp::ZERO;
                continue;
            }
            let here = position.0.xy();
            // Ships keep to deep water, and float on it.
            let class = stats.move_class;
            let passable = |point: Vec2Fp| terrain.passable_for(class, point);
            // A submarine runs just under the water, or on it, surfaced, as a ship does.
            let up = class == MoveClass::Submarine && surfaced.binary_search(&id).is_ok();
            let surface = |point: Vec2Fp| match class {
                MoveClass::Naval | MoveClass::Hover => terrain.height_at(point).max(terrain.water_level()),
                MoveClass::Submarine if up => terrain.water_level(),
                MoveClass::Submarine => terrain.water_level() - dived_depth(stats.radius) - stats.radius,
                _ => terrain.height_at(point),
            };

            // Just built, or shut in by structures: drive straight out of the factory's open end,
            // or over what shuts it in, facing the way out, and only then follow orders.
            if let Some(leaving) = leaving {
                velocity.0 = Vec3Fp::ZERO;
                let remaining = sqrt_wide(here.distance_squared(&leaving.exit));
                let speed = stats.max_speed.max(Fp::ONE);
                let next = if remaining <= speed {
                    left_factory.push((id, entity, leaving.rally, leaving.ferry, leaving.route.clone()));
                    leaving.exit
                } else {
                    let direction = (leaving.exit - here).normalized();
                    // One shut in turns on the spot first. One in a factory's bay faces the way out.
                    if turning.is_none_or(|turning| turning.face_toward(direction)) {
                        here + direction.scaled(speed)
                    } else {
                        here
                    }
                };
                position.0 = Vec3Fp::new(next.x, next.y, surface(next) + stats.radius);
                continue;
            }

            // A structure was placed on top of this unit: walk straight out, through it if need be.
            if !passable(here) {
                if let Some((cell_x, cell_y)) = nearest_passable_cell_for(terrain, class, here) {
                    let half_cell = TERRAIN_CELL_UNITS << FP_FRAC_BITS >> 1;
                    let cell_size = TERRAIN_CELL_UNITS << FP_FRAC_BITS;
                    let exit = Vec2Fp::new(
                        Fp::from_bits(cell_x as i32 * cell_size + half_cell),
                        Fp::from_bits(cell_y as i32 * cell_size + half_cell),
                    );
                    let direction = (exit - here).normalized();
                    let speed = stats.max_speed.max(Fp::ONE);
                    let next = here + direction.scaled(speed);
                    position.0 = Vec3Fp::new(next.x, next.y, surface(next) + stats.radius);
                }
                continue;
            }

            // On an attack-move, a target that has left range is chased. While it is near and the
            // way to it open, the unit walks straight at it; otherwise it is given an attack order
            // on it, which finds a way. A builder's walks are among its tasks, so only one on
            // patrol with nothing in hand chases.
            let free_builder = builder.is_none_or(|builder| builder.tasks.is_empty() && patrols.binary_search_by_key(&id, |patrol| patrol.0).is_ok());
            let chasing_toward = combat
                .target
                .filter(|_| order.kind == OrderKind::AttackMove && free_builder)
                .and_then(|target| {
                    let entry = grid.entry(units.binary_search_by_key(&target, |unit| unit.0).ok()?);
                    Some((target, Vec2Fp::new(Fp::from_bits(entry.x), Fp::from_bits(entry.y)), Fp::from_bits(entry.radius)))
                })
                .filter(|&(_, point, radius)| !within(here, point, combat.range + radius))
                .and_then(|(target, point, radius)| {
                    let direction = (point - here).normalized();
                    let open = within(here, point, combat.range + radius + fp_int(DIRECT_CHASE_UNITS)) && passable(here + direction.scaled(stats.radius + stats.max_speed));
                    if !open {
                        chases.push((target, id));
                    }
                    open.then_some(point)
                });
            // An ordered target or spot that the ground hides from the gun is walked straight at,
            // until the shot is clear.
            let chasing_toward = chasing_toward.or_else(|| {
                if !combat.line_blocked {
                    return None;
                }
                let point = combat.ground_target.or_else(|| {
                    let entry = grid.entry(units.binary_search_by_key(&combat.forced_target?, |unit| unit.0).ok()?);
                    Some(Vec2Fp::new(Fp::from_bits(entry.x), Fp::from_bits(entry.y)))
                })?;
                if within(here, point, stats.radius) {
                    return None;
                }
                let direction = (point - here).normalized();
                passable(here + direction.scaled(stats.radius + stats.max_speed)).then_some(point)
            });

            // Every so often, it looks whether the way straight to its goal is clear. Not when it
            // follows a unit, which it would walk straight into.
            if order.kind != OrderKind::Idle && !flow.is_following(order.route) {
                let every = if order.direct { DIRECT_RECHECK_TICKS } else { DIRECT_CHECK_TICKS };
                if stats.phase.wrapping_add(tick).is_multiple_of(every) {
                    order.direct = flow.goal(order.route).is_some_and(|goal| straight_way_is_clear(&passable, here, goal, stats.radius));
                }
            }
            // Near its goal, it walks straight only while it faces it: one that turns in arcs,
            // aiming at the very point from beside it, circled it for good, where its route brings
            // it into the goal's cell.
            let straight = order.direct && !flow.is_following(order.route) && flow.goal(order.route).is_some_and(|goal| {
                let circle = turning.as_ref().map_or(Fp::ZERO, |turning| {
                    let walking = if turning.max_turn > Fp::ZERO { stats.max_speed.saturating_div(turning.max_turn) } else { Fp::ZERO };
                    walking.max(turning.radius)
                });
                let handover = circle.saturating_mul(fp_int(3)).max(fp_int(DIRECT_HANDOVER_UNITS));
                let facing_it = turning.as_ref().is_none_or(|turning| {
                    let away = goal - here;
                    away == Vec2Fp::ZERO || {
                        let toward = away.normalized();
                        turning.facing.x * toward.x + turning.facing.y * toward.y >= Fp::from_num(DIRECT_FACING_COSINE)
                    }
                });
                facing_it || !within(here, goal, handover)
            });

            // Steering from the unit's order.
            let mut desired = Vec2Fp::ZERO;
            // Its spot in a formation that waits, which it has to come to rest on.
            let mut waiting_spot = None;
            if let Some(point) = chasing_toward {
                desired = (point - here).normalized().scaled(stats.max_speed);
            } else if order.kind != OrderKind::Idle {
                let goal = flow.goal(order.route).unwrap_or(here);
                let arrive_radius = flow.arrive_radius(order.route).unwrap_or(Fp::ZERO);
                // A flow field ends at the goal's cell, so the last steps are a straight walk.
                // If the goal itself cannot be walked to, reaching that cell is as close as it gets.
                let in_goal_cell = flow.goal_cell(order.route) == Some(terrain.unit_cell_of(here));
                let goal_is_here = in_goal_cell && terrain.in_bounds(goal) && terrain.unit_cell_of(goal) == terrain.unit_cell_of(here);
                let arrived = here.distance_squared(&goal) <= wide_mul(arrive_radius, arrive_radius) || (in_goal_cell && !goal_is_here);
                // Its spot may be past a structure, though near, or, moved off a structure or
                // water, further from the goal than where the group leaves its route. It takes a
                // route of its own there (`route_to_spots`), rather than push against the wall until
                // its time is up, or go back and forth between its spot and the goal. On that
                // route it stays until the way to its spot is open.
                let spot_width = if super::super::flowfield::clearance_for_radius(stats.radius) > 0 { stats.radius } else { Fp::ZERO };
                let walled_off = |slot: Vec2Fp| !straight_way_is_clear(&passable, here, slot, spot_width);
                let spot_is_walled_off = arrived && order.slot.is_some_and(|slot| {
                    if goal == slot || flow.goal_cell(order.route) == Some(terrain.unit_cell_of(slot)) {
                        return !order.direct && !in_goal_cell && walled_off(slot);
                    }
                    let strays = stats.phase.wrapping_add(tick).is_multiple_of(SPOT_CHECK_TICKS) && (!within(goal, slot, arrive_radius) || walled_off(slot));
                    if strays {
                        to_spots.push((id, entity));
                    }
                    strays
                });
                let arrived = arrived && !spot_is_walled_off;
                // Told to attack a structure that is out of its reach from the nearest it can get,
                // it lets the order go once there. It kept it, pushing at the shore, for the rest
                // of the match.
                let too_far = || {
                    let target = grid.entry(units.binary_search_by_key(&combat.forced_target?, |unit| unit.0).ok()?);
                    let (x, y) = flow.goal_cell(order.route)?;
                    let middle = |cell: usize| fp_int(cell as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2);
                    let end = Vec2Fp::new(middle(x), middle(y));
                    let reach = extras.into_iter().flat_map(|extras| extras.0.iter().map(|weapon| weapon.range)).fold(combat.range, Fp::max) + Fp::from_bits(target.radius);
                    let there = Vec2Fp::new(Fp::from_bits(target.x), Fp::from_bits(target.y));
                    Some(target.is_structure && within(here, end, stats.radius * 6) && !within(end, there, reach) && !within(here, there, reach))
                };
                if order.kind == OrderKind::Attack && stats.phase.wrapping_add(tick).is_multiple_of(DIRECT_CHECK_TICKS) && too_far().unwrap_or(false) {
                    out_of_reach.push((id, entity));
                }
                let walk_to_goal = |speed: Fp| {
                    let direction = (goal - here).normalized();
                    let speed = speed.min(sqrt_wide(here.distance_squared(&goal)));
                    direction.scaled(speed)
                };
                // A ground attack stops as soon as its spot is in range.
                let shelling_ground = combat.ground_target.is_some_and(|spot| within(here, spot, combat.range)) && !combat.line_blocked;
                // So does an attack, once any weapon is firing at what it was told to attack: a
                // submarine's deck gun at something on land its torpedoes cannot reach.
                let extra_engaged = combat.forced_target.is_some() && extras.is_some_and(|extras| extras.0.iter().any(|weapon| weapon.target == combat.forced_target));
                // What it fires at on the way to what it was told to attack, or to the spot it
                // was told to shell, does not stop it.
                let stops_for = combat.target.filter(|&target| combat.ground_target.is_none() && combat.forced_target.is_none_or(|forced| forced == target));
                let may_walk = (order.kind == OrderKind::Move || (stops_for.is_none() && !extra_engaged) || combat.line_blocked) && !shelling_ground;
                if let (Some(_), true, false) = (order.slot, order.settles, arrived) {
                    // On its way to a rally point, its time runs all the way (`send_to_rally`).
                    if order.slot_ticks == 0 {
                        flow.release(order.route);
                        *order = Order::IDLE;
                    } else {
                        order.slot_ticks -= 1;
                    }
                }
                if let Some(slot) = order.slot {
                    // Close enough to the group's goal to leave the route and walk to its own spot.
                    if arrived {
                        let close_enough = stats.radius / 2;
                        if order.slot_ticks == 0 || here.distance_squared(&slot) <= wide_mul(close_enough, close_enough) {
                            // One sent to a rally point stops on its spot, rather than coast
                            // on past it as its velocity eases off.
                            if order.settles {
                                velocity.0 = Vec3Fp::ZERO;
                            }
                            flow.release(order.route);
                            // It keeps the way it was told to face, to turn to once there.
                            *order = Order { face: order.face, ..Order::IDLE };
                        } else if may_walk {
                            order.slot_ticks -= 1;
                            let direction = (slot - here).normalized();
                            let remaining = sqrt_wide(here.distance_squared(&slot));
                            // One sent to a rally point brakes as it nears, so that its velocity,
                            // which eases toward this, cannot carry it past its spot to circle back.
                            let speed = stats.max_speed.min(if order.settles { remaining / 2 } else { remaining });
                            desired = direction.scaled(speed);
                        }
                    } else if may_walk {
                        // On a formation move, a member keeps to its spot unless it has fallen too far behind.
                        let spot = formations.get(&order.route).filter(|_| !spot_is_walled_off).and_then(|travel| {
                            travel.spot(id).filter(|spot| within(here, *spot, travel.catch_up_distance) && straight_way_is_clear(&passable, here, *spot, Fp::ZERO))
                        });
                        if goal_is_here {
                            desired = walk_to_goal(stats.max_speed);
                        } else if let Some(spot) = spot {
                            let remaining = sqrt_wide(here.distance_squared(&spot));
                            // While the formation waits, one on its spot stands there, and one
                            // near it slows to turn in to it: tanks drove round and round theirs.
                            let waits = waiting.binary_search(&order.route).is_ok();
                            let stands = waits && remaining <= stats.radius;
                            waiting_spot = waits.then_some(spot);
                            if remaining > Fp::ZERO && !stands {
                                let direction = (spot - here).normalized();
                                let speed = stats.max_speed.min(remaining);
                                desired = direction.scaled(speed);
                            }
                        } else if straight {
                            desired = walk_to_goal(stats.max_speed);
                        } else {
                            match flow.sample(order.route, tick, here, terrain) {
                                FlowSample::Direction(direction) => desired = direction.scaled(stats.max_speed),
                                FlowSample::Unreachable => no_way.push((id, entity)),
                                // Its route's way is still being worked out: it keeps going as
                                // it was, rather than braking for a tick each time it is given a
                                // new order the same way.
                                FlowSample::Hold => desired = Vec2Fp::new(velocity.0.x, velocity.0.y),
                            }
                        }
                    }
                } else if arrived {
                    if !flow.is_following(order.route) {
                        flow.release(order.route);
                        *order = Order { face: order.face, ..Order::IDLE };
                    }
                } else if may_walk {
                    if goal_is_here || straight {
                        desired = walk_to_goal(stats.max_speed);
                    } else {
                        match flow.sample(order.route, tick, here, terrain) {
                            FlowSample::Direction(direction) => desired = direction.scaled(stats.max_speed),
                            FlowSample::Unreachable => no_way.push((id, entity)),
                            FlowSample::Hold => desired = Vec2Fp::new(velocity.0.x, velocity.0.y),
                        }
                    }
                }
            }

            // Look-ahead avoidance: a friend whose way will cross this unit's within the next
            // moments is steered round before they touch, rather than pushed off after. Only on a
            // plain move with nothing to shoot at: on an attack-move or in a fight, units bunch as
            // they did, since a crowd spread by look-ahead took less splash and moved the balance
            // duels (Heavy Walkers walking into Mobile Heavy Artillery scored -0.24, not -0.41).
            if desired != Vec2Fp::ZERO && order.kind == OrderKind::Move && combat.target.is_none() {
                let heading_for = if let Some(point) = chasing_toward {
                    point
                } else {
                    order.slot.unwrap_or_else(|| flow.goal(order.route).unwrap_or(here))
                };
                let bent = look_ahead(grid.entry(index), grid, max_radius, desired, sqrt_wide(here.distance_squared(&heading_for)));
                // Not into a wall: in a gap, it keeps to its way and lets separation sort it out.
                if bent != desired && passable(here + bent.normalized().scaled(stats.radius + stats.max_speed)) {
                    desired = bent;
                }
            }

            // Arrived where the player dragged it to face a way, it turns on the spot to face
            // it, once nothing moves it and it has nothing to fire at.
            if let (Some(face), Some(turning)) = (order.face, turning.as_deref_mut()) {
                if order.kind == OrderKind::Idle && chasing_toward.is_none() && desired == Vec2Fp::ZERO && combat.target.is_none() && turning.face_toward(face) {
                    order.face = None;
                }
            }
            // A unit with a turn rate can only go the way it faces.
            if let Some(turning) = turning {
                let heading_for = if let Some(point) = chasing_toward {
                    point
                } else if order.kind == OrderKind::Idle {
                    here
                } else if let Some(spot) = waiting_spot {
                    spot
                } else {
                    order.slot.filter(|_| desired != Vec2Fp::ZERO).unwrap_or_else(|| flow.goal(order.route).unwrap_or(here))
                };
                desired = turning.steer(desired, sqrt_wide(here.distance_squared(&heading_for)));
            }

            // Ease velocity towards the steering direction to round off the 8-way flow directions.
            let half = |from: Fp, to: Fp| Fp::from_bits(from.to_bits() + (to.to_bits() - from.to_bits()) / 2);
            velocity.0 = Vec3Fp::new(half(velocity.0.x, desired.x), half(velocity.0.y, desired.y), Fp::ZERO);

            // Local separation. Reads positions from the grid, so results cannot depend on update order.
            let me = grid.entry(index);
            let (mut push_x, mut push_y) = (0i64, 0i64);
            // A friend in the way that is stopped, or going much slower the same way, is gone round:
            // the unit slides sideways past it, away from the side it is on, rather than shoving it
            // ahead of itself, as an engineer did a commander at work for 200 units.
            let (mut slide_x, mut slide_y) = (0i64, 0i64);
            let (vx, vy) = (i64::from(velocity.0.x.to_bits()), i64::from(velocity.0.y.to_bits()));
            let my_speed_squared = vx * vx + vy * vy;
            let mut touches_settled_friend = false;
            grid.for_each_candidate(None, Layer::Mobile, me.x, me.y, me.radius + max_radius, |other| {
                // An aircraft parked on the ground keeps its own spot, which the air step holds,
                // and a unit on the ground goes past it rather than be shoved back: gunships parked
                // round a commander boxed it in for the rest of a match (2026-12-04).
                if other.index == me.index || other.is_landed != me.is_landed {
                    return;
                }
                let (dx, dy) = (i64::from(me.x - other.x), i64::from(me.y - other.y));
                let contact = i64::from(me.radius + other.radius);
                let distance_squared = dx * dx + dy * dy;
                if distance_squared >= contact * contact {
                    return;
                }
                touches_settled_friend |= other.is_idle && other.team == me.team;
                if other.team == me.team && my_speed_squared > 0 {
                    let ahead = -(dx * vx + dy * vy) > 0;
                    let its_way = i64::from(other.velocity[0]) * vx + i64::from(other.velocity[1]) * vy;
                    if ahead && its_way * 2 < my_speed_squared {
                        // Which side of the unit's path it is on; dead ahead, a side from their ids.
                        let cross = dx * vy - dy * vx;
                        let side = if cross != 0 { cross.signum() } else if me.id < other.id { 1 } else { -1 };
                        slide_x += side * vy;
                        slide_y -= side * vx;
                    }
                }
                let distance = (distance_squared as u64).isqrt() as i64;
                let overlap = contact - distance;
                if distance == 0 {
                    // Exactly overlapping units push apart along the line from the map's center
                    // to where they are, which turns with the map, so that mirror images part in
                    // mirror image; at the center itself, along a direction from their ids. It was
                    // the ids everywhere until a transport came to rest exactly on its drop point
                    // and set its first rider down on its own spot (2026-11-27), and the ids of
                    // the two sides' pairs pushed them different ways.
                    let from_center = |at: i32| (2 * i64::from(at) - (i64::from(max_coordinate) + 1)).signum();
                    let pair = (me.id.0.min(other.id.0) ^ me.id.0.max(other.id.0)) as usize % 8;
                    let (nx, ny) = match (from_center(me.x), from_center(me.y)) {
                        (0, 0) => [(1, 0), (0, 1), (1, 1), (1, -1), (2, 1), (1, 2), (2, -1), (1, -2)][pair],
                        away => away,
                    };
                    let sign = if me.id > other.id { 1 } else { -1 };
                    push_x += sign * nx * overlap / 2;
                    push_y += sign * ny * overlap / 2;
                } else {
                    push_x += dx * overlap / distance;
                    push_y += dy * overlap / distance;
                }
            });
            // A crowd can cover a shared goal, such as a rally point, so that later units can
            // never reach it. A unit that bumps into a settled friend nearby has arrived too.
            // Units with a spot of their own have a time limit instead.
            // Not a builder on its way to work, which arrives once its work is in reach: settled
            // by a crowd short of that, it was given the same walk again on the next tick, and
            // again, and stood there for the rest of the match.
            let walking_to_work = builder.is_some_and(|builder| !builder.tasks.is_empty());
            if touches_settled_friend
                && !walking_to_work
                && order.slot.is_none()
                && matches!(order.kind, OrderKind::Move | OrderKind::AttackMove)
                && !flow.is_following(order.route)
            {
                let settle_radius = stats.radius * CROWD_SETTLE_RADII;
                let goal = flow.goal(order.route).unwrap_or(here);
                if here.distance_squared(&goal) <= wide_mul(settle_radius, settle_radius) {
                    flow.release(order.route);
                    *order = Order::IDLE;
                }
            }

            // Soft and capped, so dense crowds spread out instead of jittering. The cap keeps up
            // with the unit's own speed, so that fast units cannot simply overpower separation.
            let cap = (i64::from(me.radius) / 2).max(i64::from(stats.max_speed.to_bits()));
            let push_x = (push_x / 3).clamp(-cap, cap) as i32;
            let push_y = (push_y / 3).clamp(-cap, cap) as i32;
            let speed = i64::from(stats.max_speed.to_bits());
            let slide_x = slide_x.clamp(-speed, speed) as i32;
            let slide_y = slide_y.clamp(-speed, speed) as i32;

            let step_x = velocity.0.x.to_bits() + push_x + slide_x;
            let step_y = velocity.0.y.to_bits() + push_y + slide_y;
            if step_x == 0 && step_y == 0 {
                continue;
            }

            // A wide unit where it fits stays where it fits: its turning circle, wider than the
            // room its route leaves it, swung a T4 ship's hull right up the beach. One that does
            // not fit where it is, as just out of its factory, goes by its center until it does.
            let clearance = super::super::flowfield::clearance_for_radius(stats.radius);
            let held = clearance > 0 && flow.fits(class, clearance, terrain, here);
            let mut open = |point: Vec2Fp| passable(point) && (!held || flow.fits(class, clearance, terrain, point));
            // One axis at a time against the cost grid, so units slide along walls.
            let mut next = here;
            let candidate_x = Vec2Fp::new(Fp::from_bits((here.x.to_bits() + step_x).clamp(0, max_coordinate)), next.y);
            if open(candidate_x) {
                next = candidate_x;
            }
            let candidate_y = Vec2Fp::new(next.x, Fp::from_bits((here.y.to_bits() + step_y).clamp(0, max_coordinate)));
            if open(candidate_y) {
                next = candidate_y;
            }
            // Pushed straight into a wall, it gives way along the wall instead: units in line
            // across a narrow gap otherwise stood in each other for good.
            if next == here && (push_x, push_y) != (0, 0) {
                let aside = here + Vec2Fp::new(Fp::from_bits(-push_y), Fp::from_bits(push_x));
                let aside = Vec2Fp::new(Fp::from_bits(aside.x.to_bits().clamp(0, max_coordinate)), Fp::from_bits(aside.y.to_bits().clamp(0, max_coordinate)));
                if open(aside) {
                    next = aside;
                }
            }
            if next != here {
                position.0 = Vec3Fp::new(next.x, next.y, surface(next) + stats.radius);
            }
        }
        // Out of the factory: aboard the ferry while it has room, else to the rally point, unless
        // given an order on the way out.
        for (id, entity, rally, ferry, route) in left_factory {
            let exit = self.ecs.remove_one::<LeavingFactory>(entity).map_or(Vec2Fp::ZERO, |leaving| leaving.exit);
            let idle = self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Idle);
            if let (Some(transport), true) = (ferry, idle) {
                if self.ferry_takes(transport, entity) {
                    self.command_load(&[id], transport, false);
                    continue;
                }
            }
            if let (Some(point), true) = (rally, idle) {
                if route.is_empty() {
                    self.send_to_rally(id, entity, exit, point);
                } else {
                    self.send_along_rally(id, exit, &route);
                }
            }
        }
        self.route_to_spots(to_spots);
        no_way.retain(|unit| !out_of_reach.contains(unit));
        let mut unreachable = self.free_shut_in(no_way);
        for (id, entity) in out_of_reach {
            let order = std::mem::replace(&mut *self.ecs.get::<&mut Order>(entity).expect("units have orders"), Order::IDLE);
            if order.kind != OrderKind::Idle {
                self.flow_field.release(order.route);
            }
            unreachable.push(id);
        }
        unreachable.sort_unstable();
        self.step_aircraft();
        self.start_chases(chases);
        self.cancel_unreachable(unreachable);
    }

    /// Sends units on an attack-move after targets too far, or too hard, to walk straight at, and
    /// units on patrol after what only another of their weapons has in range: each
    /// is given an attack order on its target, and its move waits at the front of its queue, still holding
    /// its route, until the target is destroyed. Units after the same target share a route.
    /// `chases` lists (target, unit) pairs.
    /// One whose move ended this very tick, on its spot or in the crowd round it, has no move to
    /// go back to, and stays (2026-12-27): it used to keep an idle order, on no route, in its queue.
    pub(super) fn start_chases(&mut self, mut chases: Vec<(SimId, SimId)>) {
        chases.retain(|&(_, unit)| self.find_unit(unit).is_some_and(|(_, entity)| self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind != OrderKind::Idle)));
        chases.sort_unstable();
        for group in chases.chunk_by(|first, second| first.0 == second.0) {
            let target = group[0].0;
            let Some(position) = self.unit_position(target) else {
                continue;
            };
            let units: Vec<SimId> = group.iter().map(|&(_, unit)| unit).collect();
            for (id, order) in self.plan_orders(&units, OrderKind::Attack, position.xy(), Some(target), false, false) {
                let (_, entity) = self.find_unit(id).expect("it just chose its target");
                let paused = std::mem::replace(&mut *self.ecs.get::<&mut Order>(entity).expect("units have orders"), order);
                let queued = self.ecs.get::<&mut OrderQueue>(entity).map(|mut queue| queue.0.insert(0, paused)).is_ok();
                if !queued {
                    self.ecs.insert_one(entity, OrderQueue(vec![paused])).expect("unit is live");
                    let at = self.order_queues.partition_point(|queue| queue.0 < id);
                    self.order_queues.insert(at, (id, entity));
                }
                let mut combat = self.ecs.get::<&mut Combat>(entity).expect("it has a weapon");
                (combat.forced_target, combat.chasing) = (Some(target), true);
            }
        }
    }

    /// Gives idle aircraft a real attack order on an enemy they just found in reach.
    /// Replacing that order cancels the pursuit; fire-control targets alone cannot steer idle aircraft.
    /// `scrambles` lists (target, aircraft) pairs.
    pub(super) fn start_scrambles(&mut self, mut scrambles: Vec<(SimId, SimId)>) {
        scrambles.sort_unstable();
        for group in scrambles.chunk_by(|first, second| first.0 == second.0) {
            let target = group[0].0;
            if let Some(position) = self.unit_position(target) {
                let units: Vec<SimId> = group.iter().map(|&(_, unit)| unit).collect();
                self.assign_targeted_attack(&units, target, position.xy(), true);
            }
        }
    }

    /// Finishes cancelling orders that cannot be reached. A forced target goes with its order,
    /// and a patrol ends, since it would only try the same thing again. Builders drop the task
    /// that led there later this tick.
    fn cancel_unreachable(&mut self, mut units: Vec<SimId>) {
        // A chase that cannot reach its target gives it up for a while, and the unit goes back
        // to its move, which was not cancelled.
        let tick = self.current_tick;
        units.retain(|&id| {
            let (_, entity) = self.find_unit(id).expect("the unit just moved");
            let Ok(mut combat) = self.ecs.get::<&mut Combat>(entity) else {
                return true;
            };
            // One walking closer to what it was ordered to shoot, for a clear shot, that can get
            // no closer, keeps its target and fires from where it is.
            if combat.line_blocked {
                let here = combat.closing.map_or([0, 0], |(at, _)| at);
                (combat.line_blocked, combat.closing) = (false, Some((here, super::super::components::NO_CLOSER)));
                return false;
            }
            let Some(target) = combat.forced_target.filter(|_| combat.chasing) else {
                return true;
            };
            (combat.forced_target, combat.chasing, combat.target) = (None, false, None);
            combat.blocked.add(target, tick + UNREACHABLE_CHASE_TICKS);
            false
        });
        for &id in &units {
            let (_, entity) = self.find_unit(id).expect("the unit just moved");
            if let Ok(mut combat) = self.ecs.get::<&mut Combat>(entity) {
                combat.chasing = false;
                combat.forced_target = None;
                combat.ground_target = None;
            }
            self.end_patrol(id, entity);
            let owner = self.ecs.get::<&UnitStats>(entity).expect("units have stats").owner;
            self.orders_cancelled[owner.index()] = self.orders_cancelled[owner.index()].saturating_add(1);
        }
        self.unreachable = units;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way taken for clear has no closed cell on it, however the closed cells lie: a look at a
    /// point every cell's width missed the corners of some, and a unit stood against them for good.
    #[test]
    fn a_way_past_the_corner_of_a_closed_cell_is_not_clear() {
        let size = TERRAIN_CELL_UNITS;
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % below) as i32
        };
        let (mut clear, mut closed_ways) = (0, 0);
        for _ in 0..3_000 {
            let closed: Vec<(i32, i32)> = (0..12).map(|_| (random(20), random(20))).collect();
            let passable = |point: Vec2Fp| !closed.contains(&(point.x.to_num::<i32>().div_euclid(size), point.y.to_num::<i32>().div_euclid(size)));
            let mut spot = || Vec2Fp::new(Fp::from_bits(random(400 << FP_FRAC_BITS)), Fp::from_bits(random(400 << FP_FRAC_BITS)));
            let (from, to) = (spot(), spot());
            // One may start in a closed cell, against a wall, and walk out of it.
            if !passable(from) {
                continue;
            }
            if !straight_way_is_clear(&passable, from, to, Fp::ZERO) {
                closed_ways += 1;
                continue;
            }
            clear += 1;
            let away = to - from;
            let length = sqrt_wide(away.length_squared());
            for step in 0..length.to_num::<i32>() {
                let point = from + away.normalized().scaled(fp_int(step));
                // A point worked out along the line may be a hair to one side of it.
                let hair = Fp::ONE / 8;
                let beside = [(hair, hair), (-hair, hair), (hair, -hair), (-hair, -hair)];
                assert!(beside.iter().any(|&(x, y)| passable(Vec2Fp::new(point.x + x, point.y + y))), "{from:?} to {to:?} is closed at {point:?}");
            }
        }
        assert!(clear > 500 && closed_ways > 500, "{clear} clear, {closed_ways} closed");
    }
}
