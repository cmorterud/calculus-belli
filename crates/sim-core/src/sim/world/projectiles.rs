//! Shots in the air: how they fly, what stops them (domes, interceptors, decoys), and what they do
//! where they strike. Nuclear launches too, from the silo's doors on.

use super::*;

/// How far off a ship's side, toward the torpedo, an anti-torpedo charge drops its decoy, how deep,
/// and how long the decoy is drawn, in ticks (2026-11-25).
const DECOY_OUT_UNITS: i32 = 120;
const DECOY_DEPTH_UNITS: i32 = 6;
const DECOY_TICKS: u32 = 40;
/// How far off its aim an anti-air gun's burst of rounds still hits an aircraft, beyond the
/// aircraft's own radius: an aircraft that turns on some ticks and not others is only roughly
/// where a gun aiming along its turn expects.
const GUN_BURST_REACH: i32 = 24;

/// A dome that can stop shells this tick.
#[derive(Copy, Clone, Debug)]
struct Dome {
    id: SimId,
    team: Team,
    center: [i32; 3],
    radius: i32,
    /// How high it rises at its middle: its radius, unless flattened.
    height: i32,
}

/// How far above its defense an interceptor leaves from.
const INTERCEPTOR_LAUNCH_HEIGHT_UNITS: i32 = 12;

impl SimWorld {
    /// The shields that are standing: finished, switched on, and not recharging.
    fn standing_domes(&self) -> Vec<Dome> {
        self.shields
            .iter()
            .filter_map(|&(id, entity)| {
                let shield = self.ecs.get::<&Shield>(entity).ok()?;
                if !shield.is_up() || self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                    return None;
                }
                // A stunned generator's dome is down.
                if self.is_disabled(id) {
                    return None;
                }
                let base = self.ecs.get::<&Position>(entity).ok()?.0.xy();
                let stats = *self.ecs.get::<&UnitStats>(entity).ok()?;
                let team = stats.team;
                // A ship's dome sits on the water.
                let floor = if stats.move_class == MoveClass::Naval { self.terrain.height_at(base).max(self.terrain.water_level()) } else { self.terrain.height_at(base) };
                let center = [base.x.to_bits(), base.y.to_bits(), floor.to_bits()];
                Some(Dome { id, team, center, radius: shield.radius.to_bits(), height: shield.height.to_bits() })
            })
            .collect()
    }

    /// Steps the nuclear launches under way: once a silo's doors are open, its missile rises out,
    /// if the silo still stands; the launch is over once they have closed again.
    pub(super) fn step_silo_launches(&mut self) {
        if self.silo_launches.is_empty() {
            return;
        }
        let mut leaving = Vec::new();
        self.silo_launches.retain_mut(|launch| {
            launch.ticks += 1;
            if launch.ticks == SILO_DOOR_TICKS {
                leaving.push(launch.shot);
            }
            launch.ticks < SILO_SEQUENCE_TICKS
        });
        for shot in leaving {
            if self.find_unit(shot.source).is_some() {
                self.launch_nuclear_missile(shot);
            }
        }
    }

    /// A nuclear missile leaves its silo, from inside it, on its flight to the ground at its
    /// target (`NuclearFlight`).
    fn launch_nuclear_missile(&mut self, shot: PendingShot) {
        let missile = shot.missile.expect("a nuclear missile");
        let ground = |at: Vec2Fp| self.terrain.height_at(at);
        // From the floor of the silo, or a submarine's hatch under the water.
        let floor = shot.from.z.min(ground(shot.from.xy()).max(self.terrain.water_level()));
        let start = Vec3Fp::new(shot.from.x, shot.from.y, floor);
        let target = Vec3Fp::new(shot.to.x, shot.to.y, ground(shot.to.xy()));
        let flight = super::super::components::NuclearFlight::new(start, target, missile.cruise_height + target.z.max(start.z), shot.speed);
        let lift = super::super::components::NUCLEAR_LIFT_UNITS as u32 / super::super::components::NUCLEAR_LIFT_SPEED.to_num::<u32>();
        let lifetime = (flight.length() / shot.speed.max(Fp::ONE)).to_num::<u32>() + lift + 20;
        let projectile = Projectile {
            velocity: Vec3Fp::ZERO,
            damage: shot.damage,
            source: shot.source,
            source_team: shot.team,
            lifetime_ticks: lifetime,
            splash_radius: shot.splash,
            allied_safe_ticks: lifetime,
        };
        let id = self.spawn_projectile(start, projectile);
        let entity = self.projectiles.last().filter(|last| last.0 == id).expect("just spawned").1;
        let marker = Missile { target: target.xy(), speed: shot.speed, cruise_height: missile.cruise_height, strategic: true, inner_radius: missile.inner_radius, inner_damage: missile.inner_damage };
        self.ecs.insert(entity, (marker, flight)).expect("just spawned");
        self.missiles.push((id, entity));
    }

    /// How far open each silo's doors are, by launcher, in thousandths, while a launch is under way.
    pub fn silo_doors(&self) -> Vec<(SimId, u16)> {
        self.silo_launches.iter().map(|launch| (launch.shot.source, (silo_doors_open(launch.ticks) * 1_000 / SILO_DOOR_TICKS) as u16)).collect()
    }

    /// Missile defenses that are ready shoot down enemy missiles in range, before anything
    /// moves. Each mount of a tactical defense is a defense of its own: one that is ready
    /// destroys the nearest cruise missile, then reloads. A strategic one spends an interceptor
    /// on a nuclear missile that is in its range. Defenses and their mounts go in `SimId` order,
    /// and each takes only a missile no other has taken: no missile is ever aimed at twice, and
    /// every one aimed at is destroyed, at once.
    /// Returns the missiles destroyed, sorted by `SimId`.
    /// Anti-torpedo charges that are ready each drop a decoy into the water for the nearest enemy
    /// torpedo within range, in `SimId` order, and no torpedo twice: it turns to the decoy and
    /// strikes it instead of its target. They once destroyed the torpedo outright, drawn as a shot
    /// over the water (2026-11-25, the user's call). A charge still stops one torpedo each time it
    /// reloads. Returns the torpedoes destroyed outright, which is none now.
    fn intercept_torpedoes(&mut self) -> Vec<SimId> {
        // The missile defenses' step clears the last tick's interceptions, if there are any.
        if self.missile_defenses.is_empty() && self.interceptors.is_empty() {
            self.interceptions.clear();
        }
        let tick = self.current_tick;
        self.decoys.retain(|&(_, sinks)| sinks > tick);
        let mut lured: Vec<(SimId, hecs::Entity, Vec3Fp)> = Vec::new();
        for index in 0..self.torpedo_defenses.len() {
            let entity = self.torpedo_defenses[index].1;
            let mut defense = *self.ecs.get::<&super::super::components::TorpedoDefense>(entity).expect("defense list only holds defenses");
            defense.ticks_until_ready = defense.ticks_until_ready.saturating_sub(1);
            if defense.ticks_until_ready == 0 {
                let here = self.ecs.get::<&Position>(entity).expect("units have positions").0;
                let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
                let range = i64::from(defense.range.to_bits());
                let mut best: Option<(i64, SimId, hecs::Entity, Vec3Fp)> = None;
                for &(id, torpedo) in &self.projectiles {
                    // A torpedo already turned to a decoy is spent for this.
                    let free = self.ecs.get::<&Homing>(torpedo).is_ok_and(|homing| homing.underwater && homing.lure.is_none());
                    let enemy = self.ecs.get::<&Projectile>(torpedo).is_ok_and(|projectile| projectile.source_team != team);
                    if !free || !enemy || lured.iter().any(|&(other, _, _)| other == id) {
                        continue;
                    }
                    let at = self.ecs.get::<&Position>(torpedo).expect("projectiles have positions").0;
                    let (dx, dy) = (i64::from(at.x.to_bits() - here.x.to_bits()), i64::from(at.y.to_bits() - here.y.to_bits()));
                    let distance = dx * dx + dy * dy;
                    if distance <= range * range && best.is_none_or(|(closest, ..)| distance < closest) {
                        best = Some((distance, id, torpedo, at));
                    }
                }
                if let Some((distance, id, torpedo, at)) = best {
                    // In the water toward the torpedo, a little off the ship's side, or halfway to
                    // it if it is closer than that.
                    let toward = at.xy() - here.xy();
                    let out = fp_int(DECOY_OUT_UNITS).min(Fp::from_bits((distance.isqrt() / 2) as i32));
                    let spot = here.xy() + toward.normalized().scaled(out);
                    let decoy = Vec3Fp::new(spot.x, spot.y, self.terrain.water_level() - fp_int(DECOY_DEPTH_UNITS));
                    lured.push((id, torpedo, decoy));
                    self.decoys.push(([decoy.x.to_bits(), decoy.y.to_bits(), decoy.z.to_bits()], tick + DECOY_TICKS));
                    defense.ticks_until_ready = defense.reload_ticks;
                }
            }
            *self.ecs.get::<&mut super::super::components::TorpedoDefense>(entity).expect("defense list only holds defenses") = defense;
        }
        for (_, torpedo, decoy) in lured {
            if let Ok(mut homing) = self.ecs.get::<&mut Homing>(torpedo) {
                homing.lure = Some(decoy);
            }
        }
        Vec::new()
    }

    fn intercept_missiles(&mut self) -> Vec<SimId> {
        self.interceptions.clear();
        let mut destroyed: Vec<SimId> = Vec::new();
        // Interceptors that reach their missile this tick destroy it, with a flash where they meet.
        let tick = self.current_tick;
        let mut arrived = Vec::new();
        self.interceptors.retain(|interceptor| {
            let here = interceptor.arrives <= tick;
            if here {
                arrived.push(*interceptor);
            }
            !here
        });
        for interceptor in arrived {
            if self.missiles.iter().any(|&(id, _)| id == interceptor.target) && !destroyed.contains(&interceptor.target) {
                destroyed.push(interceptor.target);
            }
            let meet = [interceptor.meet.x.to_bits(), interceptor.meet.y.to_bits(), interceptor.meet.z.to_bits()];
            self.interceptions.push([meet, meet]);
        }
        for index in 0..self.missile_defenses.len() {
            let entity = self.missile_defenses[index].1;
            let mut defense = *self.ecs.get::<&MissileDefense>(entity).expect("defense list only holds defenses");
            let mounts = usize::from(defense.mounts.max(1));
            for timer in &mut defense.ticks_until_ready[..mounts] {
                *timer = timer.saturating_sub(1);
            }
            let working = self.ecs.get::<&Construction>(entity).is_err();
            // Each mount is a defense of its own: each that is ready takes the nearest missile
            // that no defense has taken yet this tick. A strategic defense has one, which fires
            // while it has interceptors.
            for mount in 0..mounts {
                let ready = if defense.strategic { defense.stock > 0 } else { defense.ticks_until_ready[mount] == 0 };
                if !working || !ready || self.missiles.is_empty() {
                    continue;
                }
                let here = self.ecs.get::<&Position>(entity).expect("units have positions").0;
                let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
                let range = i128::from(defense.range.to_bits());
                let within = |dx: i32, dy: i32, dz: i32| {
                    let (dx, dy, dz) = (i128::from(dx), i128::from(dy), i128::from(dz));
                    dx * dx + dy * dy + dz * dz <= range * range
                };
                let mut best: Option<(i128, SimId, Vec3Fp)> = None;
                for &(id, missile_entity) in &self.missiles {
                    let (Ok(missile), Ok(projectile), Ok(position)) =
                        (self.ecs.get::<&Missile>(missile_entity), self.ecs.get::<&Projectile>(missile_entity), self.ecs.get::<&Position>(missile_entity))
                    else {
                        continue;
                    };
                    let at = position.0;
                    let chased = self.interceptors.iter().any(|interceptor| interceptor.target == id);
                    if missile.strategic != defense.strategic || projectile.source_team == team || destroyed.contains(&id) || chased {
                        continue;
                    }
                    let (dx, dy, dz) = (at.x.to_bits() - here.x.to_bits(), at.y.to_bits() - here.y.to_bits(), at.z.to_bits() - here.z.to_bits());
                    // A nuclear missile flies high, so only how far it is across the ground counts.
                    let in_reach = if defense.strategic { within(dx, dy, 0) } else { within(dx, dy, dz) };
                    let distance = i128::from(dx) * i128::from(dx) + i128::from(dy) * i128::from(dy) + i128::from(dz) * i128::from(dz);
                    if in_reach && best.is_none_or(|(closest, _, _)| distance < closest) {
                        best = Some((distance, id, at));
                    }
                }
                let Some((_, id, at)) = best else {
                    // Nothing in reach for this mount, so nothing for the others either.
                    break;
                };
                if defense.strategic {
                    defense.stock -= 1;
                    // It fires an interceptor, to meet the missile further along its path before
                    // it strikes; one that would strike this very tick is destroyed at once.
                    let flight = self.missiles.iter().find(|missile| missile.0 == id).and_then(|missile| self.ecs.get::<&super::super::components::NuclearFlight>(missile.1).ok().map(|flight| *flight));
                    let meeting = flight.and_then(|mut flight| {
                        let mut moves_left = 0u32;
                        let mut ahead = flight;
                        while ahead.travelled < ahead.length() {
                            ahead.travelled += ahead.step();
                            moves_left += 1;
                        }
                        let ticks = INTERCEPTOR_FLIGHT_TICKS.min(moves_left.saturating_sub(1));
                        for _ in 0..ticks {
                            flight.travelled += flight.step();
                        }
                        (ticks > 0).then(|| (ticks, flight.position_at(flight.travelled)))
                    });
                    match meeting {
                        Some((ticks, meet)) => {
                            let from = Vec3Fp::new(here.x, here.y, here.z + fp_int(INTERCEPTOR_LAUNCH_HEIGHT_UNITS));
                            let source = self.missile_defenses[index].0;
                            let interceptor = Interceptor { id: self.next_id(), team, source, from, meet, target: id, launched: tick, arrives: tick + ticks };
                            self.interceptors.push(interceptor);
                        }
                        None => {
                            destroyed.push(id);
                            self.interceptions.push([[here.x.to_bits(), here.y.to_bits(), here.z.to_bits()], [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()]]);
                        }
                    }
                    break;
                }
                destroyed.push(id);
                self.interceptions.push([[here.x.to_bits(), here.y.to_bits(), here.z.to_bits()], [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()]]);
                defense.ticks_until_ready[mount] = defense.reload_ticks;
            }
            *self.ecs.get::<&mut MissileDefense>(entity).expect("defense list only holds defenses") = defense;
        }
        destroyed.sort_unstable();
        destroyed
    }

    pub fn step_projectiles(&mut self) {
        self.landed.clear();
        self.shield_impacts.clear();
        self.pending_shield_hits.clear();
        self.dead_projectiles.clear();
        // Interceptors in flight still arrive when their defense is gone.
        let mut shot_down = if self.missile_defenses.is_empty() && self.interceptors.is_empty() { Vec::new() } else { self.intercept_missiles() };
        if !self.torpedo_defenses.is_empty() {
            shot_down.extend(self.intercept_torpedoes());
            shot_down.sort_unstable();
            shot_down.dedup();
        }
        self.shot_down.clone_from(&shot_down);
        let domes = if self.shields.is_empty() { Vec::new() } else { self.standing_domes() };
        let shield_hits = &mut self.pending_shield_hits;
        let shield_impacts = &mut self.shield_impacts;
        let discharges = &mut self.pending_discharges;
        let terrain = &self.terrain;
        let grid = &self.spatial_grid;
        let hits = &mut self.pending_hits;
        let explosions = &mut self.pending_explosions;
        let wreck_blasts = &mut self.pending_wreck_blasts;
        let dead = &mut self.dead_projectiles;
        let friendly_fire = self.config.friendly_fire;
        let (max_mobile, max_structure) = (self.max_mobile_radius, self.max_structure_radius);
        hits.clear();
        self.pending_stuns.clear();
        let units = &self.units;
        let stuns = &mut self.pending_stuns;
        let mut query = self.ecs.query_mut::<(&mut Position, &mut Projectile, Option<&Discharged>, Option<&Missile>, Option<&mut Homing>, Option<&Falling>, Option<&Stunning>, Option<&super::super::components::Fused>, (Option<&super::super::components::Lobbed>, Option<&mut super::super::components::NuclearFlight>, Option<&super::super::components::Piercing>))>();
        let mut view = query.view();
        for &(id, entity) in &self.projectiles {
            if shot_down.binary_search(&id).is_ok() {
                dead.push(id);
                continue;
            }
            let (position, projectile, discharged, missile, homing, falling, stunning, fused, (lobbed, nuclear, piercing)) = view.get_mut(entity).expect("projectile list only holds live projectiles");
            let stun = stunning.map_or(0, |stunning| stunning.0);
            let start = position.0;
            // A nuclear missile flies its own path, and nothing on the way stops it, shields and
            // units included. It bursts on the ground at its target.
            if let Some(flight) = nuclear {
                flight.travelled += flight.step();
                let end = flight.position_at(flight.travelled);
                projectile.velocity = end - start;
                position.0 = end;
                projectile.lifetime_ticks = projectile.lifetime_ticks.saturating_sub(1);
                if flight.travelled >= flight.length() {
                    position.0 = flight.target;
                    let blast = Explosion { x: flight.target.x.to_bits(), y: flight.target.y.to_bits(), radius: projectile.splash_radius, damage: projectile.damage, source: Some(projectile.source), stun };
                    explosions.push(blast);
                    if let Some(missile) = missile.filter(|missile| missile.inner_radius > Fp::ZERO) {
                        explosions.push(Explosion { radius: missile.inner_radius, damage: missile.inner_damage, stun: 0, ..blast });
                    }
                    dead.push(id);
                }
                continue;
            }
            // A shell at an aircraft that does not steer flies straight on to where it was aimed.
            // Flak bursts there, hitting every enemy aircraft within its blast; a gun's shell hits
            // the nearest aircraft it reaches there, if any.
            if fused.is_some() {
                position.0 = start + projectile.velocity;
                projectile.lifetime_ticks = projectile.lifetime_ticks.saturating_sub(1);
                if projectile.lifetime_ticks == 0 {
                    let at = position.0;
                    let (x, y, z) = (at.x.to_bits(), at.y.to_bits(), at.z.to_bits());
                    let reach = i64::from(projectile.splash_radius.to_bits());
                    // A gun fires a burst of rounds, which hits an aircraft a little off its aim.
                    let gun_reach = if reach > 0 { 0 } else { i64::from(fp_int(GUN_BURST_REACH).to_bits()) };
                    let (damage, source) = (projectile.damage, projectile.source);
                    let mut nearest: Option<(i64, hecs::Entity)> = None;
                    grid.for_each_candidate(Some(projectile.source_team.enemy()), Layer::Air, x, y, projectile.splash_radius.to_bits() + gun_reach as i32 + max_mobile, |other| {
                        if !other.is_air {
                            return;
                        }
                        let (dx, dy, dz) = (i64::from(other.x - x), i64::from(other.y - y), i64::from(other.z - z));
                        let within = reach + gun_reach + i64::from(other.radius);
                        let distance = dx * dx + dy * dy + dz * dz;
                        if distance > within * within {
                            return;
                        }
                        if reach > 0 {
                            hits.push((other.entity, damage, Some(source)));
                        } else if nearest.is_none_or(|(closest, _)| distance < closest) {
                            nearest = Some((distance, other.entity));
                        }
                    });
                    if let Some((_, entity)) = nearest {
                        hits.push((entity, damage, Some(source)));
                    }
                    dead.push(id);
                }
                continue;
            }
            // A shot at an aircraft flies to it and hits only it. With the aircraft gone, it is spent.
            if let Some(homing) = homing {
                projectile.lifetime_ticks = projectile.lifetime_ticks.saturating_sub(1);
                if homing.speed < homing.top_speed {
                    let gain = (homing.top_speed - homing.top_speed / fp_int(TORPEDO_LAUNCH_SHARE)) / fp_int(TORPEDO_SPEED_UP_TICKS);
                    homing.speed = (homing.speed + gain).min(homing.top_speed);
                }
                // A torpedo turned to a decoy runs to it and strikes it, and hits nothing.
                if let Some(decoy) = homing.lure {
                    let distance = sqrt_wide(start.distance_squared(&decoy));
                    if distance <= homing.speed {
                        position.0 = decoy;
                        dead.push(id);
                        continue;
                    }
                    projectile.velocity = (decoy - start).scaled(homing.speed / distance);
                    position.0 = start + projectile.velocity;
                    if projectile.lifetime_ticks == 0 {
                        dead.push(id);
                    }
                    continue;
                }
                let target = units.binary_search_by_key(&homing.target, |unit| unit.0).ok().map(|index| grid.entry(index));
                // Nor can it hit an aircraft that has landed.
                // A torpedo reaches only what is on or under the water.
                let Some(target) = target.filter(|target| if homing.underwater { target.is_sub || target.is_naval } else { target.is_air }) else {
                    dead.push(id);
                    continue;
                };
                let mut aim = Vec3Fp::new(Fp::from_bits(target.x), Fp::from_bits(target.y), Fp::from_bits(target.z));
                // A torpedo stays under the water: at a ship, it runs for the hull below the waterline.
                if homing.underwater {
                    aim.z = aim.z.min(terrain.water_level() - fp_int(TORPEDO_LAUNCH_DEPTH_UNITS));
                }
                let distance = sqrt_wide(start.distance_squared(&aim));
                // An enemy dome stops a torpedo running in from outside it, as it does a shell
                // (the design owner, 2026-12-03): the dome reaches below the water as far as
                // above it, and a ship's shield guards it from torpedoes until it breaks.
                if homing.underwater && distance > Fp::ZERO {
                    let step = (aim - start).scaled(homing.speed.min(distance) / distance);
                    let struck = domes
                        .iter()
                        .enumerate()
                        .filter(|(_, dome)| dome.team != projectile.source_team)
                        .filter_map(|(index, dome)| dome_entry(start, step, dome.center, dome.radius, dome.height).map(|along| (along, index)))
                        .min();
                    if let Some((along, struck)) = struck {
                        let part = |value: Fp| Fp::from_bits(((i64::from(value.to_bits()) * i64::from(along)) / (1 << FP_FRAC_BITS)) as i32);
                        let impact = Vec3Fp::new(start.x + part(step.x), start.y + part(step.y), start.z + part(step.z));
                        position.0 = impact;
                        shield_impacts.push(ShieldImpactView {
                            projectile: id,
                            team: projectile.source_team,
                            dome_team: domes[struck].team,
                            point: [impact.x.to_bits(), impact.y.to_bits(), impact.z.to_bits()],
                            center: domes[struck].center,
                            splash: projectile.splash_radius.to_bits(),
                        });
                        shield_hits.push((domes[struck].id, projectile.damage));
                        dead.push(id);
                        continue;
                    }
                }
                if distance <= homing.speed + Fp::from_bits(target.radius) {
                    position.0 = aim;
                    if projectile.splash_radius > Fp::ZERO {
                        // Flak bursts, and hits every enemy aircraft around it. A torpedo with a
                        // blast hits every enemy ship, submarine and structure on the water around it, and
                        // nothing else.
                        let reach = i64::from(projectile.splash_radius.to_bits());
                        let (x, y) = (target.x, target.y);
                        let damage = projectile.damage;
                        let source = projectile.source;
                        let underwater = homing.underwater;
                        let mut burst = |other: &super::super::spatial::GridEntry| {
                            let (dx, dy) = (i64::from(other.x - x), i64::from(other.y - y));
                            let within = reach + i64::from(other.radius);
                            let reached = if underwater { other.is_sub || other.is_naval } else { other.is_air };
                            if reached && dx * dx + dy * dy <= within * within {
                                hits.push((other.entity, damage, Some(source)));
                            }
                        };
                        let search = projectile.splash_radius.to_bits() + max_mobile;
                        let enemy = Some(projectile.source_team.enemy());
                        if underwater {
                            grid.for_each_candidate(enemy, Layer::Mobile, x, y, search, &mut burst);
                            grid.for_each_candidate(enemy, Layer::Sub, x, y, search, &mut burst);
                            grid.for_each_candidate(enemy, Layer::Structure, x, y, projectile.splash_radius.to_bits() + max_structure, &mut burst);
                        } else {
                            grid.for_each_candidate(enemy, Layer::Air, x, y, search, &mut burst);
                        }
                    } else {
                        hits.push((target.entity, projectile.damage, Some(projectile.source)));
                        if stun > 0 {
                            stuns.push((target.entity, stun));
                        }
                    }
                    dead.push(id);
                    continue;
                }
                let share = homing.speed / distance;
                let offset = aim - start;
                projectile.velocity = offset.scaled(share);
                position.0 = start + projectile.velocity;
                if projectile.lifetime_ticks == 0 {
                    dead.push(id);
                }
                continue;
            }
            // A missile steers itself, and a shell falls.
            if let Some(missile) = missile {
                projectile.velocity = missile_velocity(terrain, start, missile);
            }
            let step = projectile.velocity;
            let end = start + step;
            position.0 = end;
            if falling.is_some() {
                projectile.velocity.z -= BOMB_GRAVITY;
            } else if let Some(lobbed) = lobbed {
                projectile.velocity.z -= lobbed.0;
            } else if missile.is_none() {
                projectile.velocity.z -= GRAVITY;
            }
            let strategic = missile.is_some_and(|missile| missile.strategic);
            projectile.lifetime_ticks = projectile.lifetime_ticks.saturating_sub(1);
            let allies_are_safe = projectile.allied_safe_ticks > 0;
            projectile.allied_safe_ticks = projectile.allied_safe_ticks.saturating_sub(1);

            // A bomb bursts on the water's surface; a shell still goes in, to the sea floor.
            let probe = if falling.is_some() { probe_surface(terrain, start, step) } else { probe_terrain(terrain, start, step) };

            // Shells far above the ground cannot touch a unit, which spares most grid queries.
            // Over the sea, the ground that counts is the surface ships ride on, not the seabed.
            let lowest = start.z.min(end.z);
            let reach = Fp::from_bits(max_mobile.max(max_structure) * 2);
            let mut best: Option<(i32, SimId, hecs::Entity, bool)> = None;
            if lowest <= probe.highest_ground.max(terrain.water_level()) + reach {
                let half = (step.x.to_bits().abs() + step.y.to_bits().abs()) / 2;
                let center_x = start.x.to_bits() + step.x.to_bits() / 2;
                let center_y = start.y.to_bits() + step.y.to_bits() / 2;
                let team_filter = if friendly_fire && !allies_are_safe { None } else { Some(projectile.source_team.enemy()) };
                let source = projectile.source;
                let mut consider = |other: &super::super::spatial::GridEntry| {
                    if other.id == source {
                        return;
                    }
                    if let Some(along) = entry_hit(other, start, step) {
                        let candidate = (along, other.id, other.entity, other.is_structure);
                        if best.is_none_or(|current| (candidate.0, candidate.1) < (current.0, current.1)) {
                            best = Some(candidate);
                        }
                    }
                };
                grid.for_each_candidate(team_filter, Layer::Mobile, center_x, center_y, half + max_mobile, &mut consider);
                if max_structure > 0 {
                    grid.for_each_candidate(team_filter, Layer::Structure, center_x, center_y, half + max_structure, &mut consider);
                }
            }

            // An enemy dome stops a shell coming in from outside before it reaches anything
            // beneath. A splash shell also bleeds into every other enemy dome its blast reaches.
            let dome_hit = domes
                .iter()
                .enumerate()
                // A nuclear missile is not stopped by shields, nor is a shell made to pierce them.
                .filter(|(_, dome)| dome.team != projectile.source_team && !strategic && piercing.is_none())
                .filter_map(|(index, dome)| dome_entry(start, step, dome.center, dome.radius, dome.height).map(|along| (along, index)))
                .min();
            let first = |along: i32| best.is_none_or(|unit| along <= unit.0) && probe.hit.is_none_or(|ground| along <= ground);
            // Parts of the step are divided out, rounding toward zero, rather than shifted, so that
            // a shot and its mirror image strike mirror-image points.
            let point_at = |along: i32| {
                let part = |value: Fp| ((i64::from(value.to_bits()) * i64::from(along)) / (1 << FP_FRAC_BITS)) as i32;
                (start.x.to_bits() + part(step.x), start.y.to_bits() + part(step.y))
            };
            // Where along this step it struck, in full, for the blast and for drawing.
            let impact_at = |along: i32| {
                let part = |value: Fp| Fp::from_bits(((i64::from(value.to_bits()) * i64::from(along)) / (1 << FP_FRAC_BITS)) as i32);
                Vec3Fp::new(start.x + part(step.x), start.y + part(step.y), start.z + part(step.z))
            };
            if let Some((along, struck)) = dome_hit.filter(|(along, _)| first(*along)) {
                let impact = impact_at(along);
                position.0 = impact;
                shield_impacts.push(ShieldImpactView {
                    projectile: id,
                    team: projectile.source_team,
                    dome_team: domes[struck].team,
                    point: [impact.x.to_bits(), impact.y.to_bits(), impact.z.to_bits()],
                    center: domes[struck].center,
                    splash: projectile.splash_radius.to_bits(),
                });
                if let Some(discharged) = discharged {
                    discharges.push(DischargeImpact { def: discharged.def, source: projectile.source, team: projectile.source_team, point: point_at(along), dome: Some(domes[struck].id) });
                    dead.push(id);
                    continue;
                }
                let damage = projectile.damage;
                shield_hits.push((domes[struck].id, damage));
                if projectile.splash_radius > Fp::ZERO {
                    let part = |value: Fp| (i128::from(value.to_bits()) * i128::from(along)) / (1 << FP_FRAC_BITS);
                    let point = [i128::from(start.x.to_bits()) + part(step.x), i128::from(start.y.to_bits()) + part(step.y), i128::from(start.z.to_bits()) + part(step.z)];
                    for (index, dome) in domes.iter().enumerate() {
                        let reach = i128::from(dome.radius) + i128::from(projectile.splash_radius.to_bits());
                        // Heights stretched as `dome_entry` stretches them, for a flattened dome.
                        let dz = (point[2] - i128::from(dome.center[2])) * i128::from(dome.radius) / i128::from(dome.height.max(1));
                        let (dx, dy) = (point[0] - i128::from(dome.center[0]), point[1] - i128::from(dome.center[1]));
                        if index != struck && dome.team != projectile.source_team && dx * dx + dy * dy + dz * dz <= reach * reach {
                            shield_hits.push((dome.id, damage));
                        }
                    }
                }
                dead.push(id);
                continue;
            }

            // Splash shells detonate where they strike, and damage everything nearby.
            let splash = projectile.splash_radius > Fp::ZERO;
            let blast_at = |at: Vec3Fp| Explosion { x: at.x.to_bits(), y: at.y.to_bits(), radius: projectile.splash_radius, damage: projectile.damage, source: Some(projectile.source), stun };
            // A nuclear blast also has an inner ring, that does far more.
            let core_at = |at: Vec3Fp| missile.filter(|missile| missile.inner_radius > Fp::ZERO).map(|missile| Explosion { radius: missile.inner_radius, damage: missile.inner_damage, stun: 0, ..blast_at(at) });

            match (best, probe.hit) {
                (Some((along, _, target, is_structure)), terrain_hit) if terrain_hit.is_none_or(|ground| along <= ground) => {
                    let impact = impact_at(along);
                    position.0 = impact;
                    if let Some(discharged) = discharged {
                        discharges.push(DischargeImpact { def: discharged.def, source: projectile.source, team: projectile.source_team, point: point_at(along), dome: None });
                    } else if splash {
                        explosions.extend([Some(blast_at(impact)), core_at(impact)].into_iter().flatten());
                    } else {
                        let _ = is_structure;
                        hits.push((target, projectile.damage, Some(projectile.source)));
                        if stun > 0 {
                            stuns.push((target, stun));
                        }
                    }
                    dead.push(id);
                }
                (_, Some(ground)) => {
                    let impact = impact_at(ground);
                    position.0 = impact;
                    if let Some(discharged) = discharged {
                        discharges.push(DischargeImpact { def: discharged.def, source: projectile.source, team: projectile.source_team, point: point_at(ground), dome: None });
                    } else if splash {
                        explosions.extend([Some(blast_at(impact)), core_at(impact)].into_iter().flatten());
                    } else {
                        // A shell that comes down on bare ground hits any debris lying there.
                        wreck_blasts.push(Explosion { radius: Fp::ZERO, ..blast_at(impact) });
                    }
                    dead.push(id);
                }
                _ => {
                    // Past the map's edge it flies on, as aircraft do, to the outer margin.
                    if projectile.lifetime_ticks == 0 || !terrain.in_play(end.xy()) {
                        dead.push(id);
                    }
                }
            }
        }

    }

    /// Works out the Discharge shells that landed this tick, by the inspiration's rule: each may
    /// spend a share of the energy in store, split between the team's shells in flight, at so much
    /// a point of damage, up to its most; of that, it spends only what destroys the toughest enemy
    /// unit where it lands, and never less than its least. Against a lone commander, a structure,
    /// or a structure's dome, it does the least, and against a mobile unit's dome, what brings
    /// the dome down. The energy goes when it lands. Its blast hurts only enemies, commanders and
    /// structures at most their own amounts.
    pub(super) fn resolve_discharges(&mut self) {
        if self.pending_discharges.is_empty() {
            return;
        }
        for impact in std::mem::take(&mut self.pending_discharges) {
            let def = impact.def;
            let team = impact.team;
            // The firing player pays, or if it is gone by now, its team's first.
            let owner = self.find_unit(impact.source).map_or_else(|| self.first_player(team), |(_, entity)| self.ecs.get::<&UnitStats>(entity).map_or_else(|_| self.first_player(team), |stats| stats.owner));
            let in_flight = 1 + self
                .projectiles
                .iter()
                .filter(|&&(id, entity)| {
                    self.dead_projectiles.binary_search(&id).is_err()
                        && self.ecs.get::<&Discharged>(entity).is_ok()
                        && self.ecs.get::<&Projectile>(entity).is_ok_and(|projectile| projectile.source_team == team)
                })
                .count() as i64;
            let stored = self.economies[owner.index()].energy.max(Res::ZERO);
            let affordable = stored * i64::from(def.energy_share_permille) / 1000 / in_flight / i64::from(def.energy_per_damage);
            let affordable = Fp::from_num(affordable.min(Res::from_num(def.max_damage)));
            let (x, y) = impact.point;
            // How much the toughest enemy there takes to destroy.
            let mut ideal = Fp::ZERO;
            match impact.dome.and_then(|owner| self.find_unit(owner)) {
                Some((_, owner)) => {
                    let structure = self.ecs.get::<&UnitStats>(owner).is_ok_and(|stats| stats.is_structure);
                    if !structure {
                        ideal = self.ecs.get::<&Shield>(owner).map_or(Fp::ZERO, |shield| shield.max_health);
                    }
                }
                None => {
                    let reach = i64::from(def.search_radius.to_bits());
                    let commanders = &self.commanders;
                    let ecs = &self.ecs;
                    let mut consider = |other: &super::super::spatial::GridEntry| {
                        let (dx, dy) = (i64::from(other.x - x), i64::from(other.y - y));
                        let within = reach + i64::from(other.radius);
                        if dx * dx + dy * dy > within * within || commanders.contains(&Some(other.id)) {
                            return;
                        }
                        let health = ecs.get::<&Health>(other.entity).map_or(Fp::ZERO, |health| health.current);
                        let shield = ecs.get::<&Shield>(other.entity).ok().filter(|shield| shield.is_up()).map_or(Fp::ZERO, |shield| shield.health);
                        ideal = ideal.max(health.saturating_add(shield));
                    };
                    self.spatial_grid.for_each_candidate(Some(team.enemy()), Layer::Mobile, x, y, (def.search_radius + Fp::from_bits(self.max_mobile_radius)).to_bits(), &mut consider);
                }
            }
            if ideal == Fp::ZERO {
                ideal = def.min_damage;
            }
            let damage = if stored < def.energy_required { affordable } else { affordable.min(ideal).max(def.min_damage) };
            let drain = (Res::from_num(damage) * i64::from(def.energy_per_damage)).min(stored);
            self.economies[owner.index()].energy -= drain;
            if let Some(owner) = impact.dome {
                let structure = self.find_unit(owner).is_some_and(|(_, owner)| self.ecs.get::<&UnitStats>(owner).is_ok_and(|stats| stats.is_structure));
                self.pending_shield_hits.push((owner, if structure { damage.min(def.structure_damage) } else { damage }));
                continue;
            }
            let reach = i64::from(def.splash_radius.to_bits());
            let (commanders, hits) = (self.commanders.clone(), &mut self.pending_hits);
            let mut consider = |other: &super::super::spatial::GridEntry| {
                let (dx, dy) = (i64::from(other.x - x), i64::from(other.y - y));
                let within = reach + i64::from(other.radius);
                if dx * dx + dy * dy > within * within {
                    return;
                }
                let dealt = if commanders.contains(&Some(other.id)) {
                    damage.min(def.commander_damage)
                } else if other.is_structure {
                    damage.min(def.structure_damage)
                } else {
                    damage
                };
                hits.push((other.entity, dealt, Some(impact.source)));
            };
            let search = def.splash_radius + Fp::from_bits(self.max_mobile_radius.max(self.max_structure_radius));
            self.spatial_grid.for_each_candidate(Some(team.enemy()), Layer::Mobile, x, y, search.to_bits(), &mut consider);
            self.spatial_grid.for_each_candidate(Some(team.enemy()), Layer::Structure, x, y, search.to_bits(), &mut consider);
        }
    }

    /// Queues a hit on every unit within a blast, friend or foe, and on the debris there.
    pub(super) fn apply_explosion(&mut self, blast: Explosion) {
        self.pending_wreck_blasts.push(blast);
        let (grid, hits, stuns) = (&self.spatial_grid, &mut self.pending_hits, &mut self.pending_stuns);
        let radius = i64::from(blast.radius.to_bits());
        let mut consider = |other: &super::super::spatial::GridEntry| {
            let (dx, dy) = (i64::from(other.x - blast.x), i64::from(other.y - blast.y));
            let reach = radius + i64::from(other.radius);
            if dx * dx + dy * dy <= reach * reach {
                hits.push((other.entity, blast.damage, blast.source));
                if blast.stun > 0 {
                    stuns.push((other.entity, blast.stun));
                }
            }
        };
        let search = blast.radius.to_bits();
        grid.for_each_candidate(None, Layer::Mobile, blast.x, blast.y, search + self.max_mobile_radius, &mut consider);
        grid.for_each_candidate(None, Layer::Structure, blast.x, blast.y, search + self.max_structure_radius, &mut consider);
    }
}
