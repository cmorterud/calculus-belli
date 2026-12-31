//! Its army and aircraft: when a wave sets out and for where, transport drops, missiles, and its
//! commander's discharge.

use super::*;

/// From here, half an hour in, any wave of at least twice the first counts as full strength, so
/// that it goes for the base and the commander comes along: two even sides trading waves of 20
/// to 40 against each other's defenses otherwise played to the time limit.
const LATE_PUSH_TICKS: u32 = 26_000;
/// Enemy deposits farther than this from the enemy's start are raided rather than its base.
const RAID_DISTANCE_UNITS: i32 = 2_000;
/// An army that has not grown for this long attacks with what it has, rather than wait
/// for a wave its economy can no longer field.
const WAVE_PATIENCE_TICKS: u32 = 600;
/// How long it waits for its passengers to board, and between ordering transports.
const BOARDING_PATIENCE_TICKS: u32 = 600;
/// How far short of the target it sets them down, toward home, clear of what guards it.
const DROP_SHORT_UNITS: i32 = 250;
/// The commander discharges only above this share of its health.
const DISCHARGE_HEALTH_PERCENT: i32 = 50;
/// A radar blip this far above the ground or the water is an aircraft, which the army leaves alone.
const BLIP_GROUND_HEIGHT: i32 = 30;

impl AiBrain {
    /// Fighters patrol between home and the rally point, where they meet raiders. Strike
    /// aircraft gather at home and set out together, against what can be seen, or else an
    /// outlying deposit or the enemy's base, and fly home afterwards.
    pub(super) fn command_air(&mut self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        if !forces.idle_fighters.is_empty() {
            commands.push(SimCommand::Patrol { units: forces.idle_fighters.clone(), points: vec![self.home, self.rally_point()], queued: false });
        }
        let strike = if self.skill.finer { self.command_guard(world, forces, sightings, commands) } else { forces.idle_strike.clone() };
        if strike.len() < self.air_wave_size {
            return;
        }
        // Structures first, which cannot dodge, then anything else on the ground; only near home
        // for one that never attacks.
        let defend = fp_int(DEFEND_RADIUS_UNITS);
        let target = sightings
            .iter()
            .filter(|enemy| !enemy.is_air)
            .filter(|enemy| self.skill.attacks || enemy.position.distance_squared(&self.home) <= wide_mul(defend, defend))
            .min_by_key(|enemy| (!enemy.is_structure, enemy.position.distance_squared(&self.home), enemy.id))
            .map(|enemy| enemy.position);
        // A full-size wave goes for the enemy's base, or its commander where it can be seen, and
        // takes half the fighters with it to clear the way: a wave sent at the nearest structure
        // it could see only ever bombed outlying extractors, while most of a hundred aircraft
        // patrolled at home, and on a map of islands nothing broke a base before the late push.
        let full_strength = self.skill.attacks && strike.len() >= self.skill.largest_air_wave;
        let goal = if full_strength {
            let commander = self.enemy_commander(world);
            sightings.iter().find(|enemy| Some(enemy.id) == commander).map_or(self.enemy_home, |enemy| enemy.position)
        } else {
            let Some(goal) = target.or_else(|| self.skill.attacks.then(|| self.search_point(world, false))) else {
                return;
            };
            goal
        };
        let mut wave = strike;
        if full_strength {
            wave.extend(forces.fighters.iter().take(forces.fighters.len() / 2));
        }
        commands.push(SimCommand::AttackMove { units: wave.clone(), goal });
        commands.push(SimCommand::QueueMove { units: wave, goal: self.home, attack: false });
        self.air_wave_size = (self.air_wave_size + 2).min(self.skill.largest_air_wave);
    }

    /// Transport drops: an idle light transport at home takes on a few idle T1 land units,
    /// sets them down short of an outlying enemy extractor, sends them at it, and flies home.
    /// The units it takes are kept out of the army's orders while they board.
    pub(super) fn command_drops(&mut self, world: &SimWorld, forces: &mut Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        let tick = world.current_tick;
        let Some(transport) = forces.transports.first().copied() else {
            self.drop = None;
            return;
        };
        let Some(mut drop) = self.drop.take().filter(|drop| drop.transport == transport.id) else {
            // A new drop, from home, once there are enough to make it worth it.
            let leash = fp_int(COMMANDER_LEASH_UNITS * 2);
            if !transport.idle || transport.cargo > 0 || transport.position.distance_squared(&self.home) > wide_mul(leash, leash) {
                return;
            }
            let mut nearby = forces.idle_light_combat.clone();
            nearby.sort_by_key(|(id, at)| (at.distance_squared(&transport.position), *id));
            let passengers: Vec<SimId> = nearby.into_iter().take(DROP_SIZE).map(|(id, _)| id).collect();
            if passengers.len() < FEWEST_DROPPED {
                return;
            }
            forces.idle_combat.retain(|id| !passengers.contains(id));
            commands.push(SimCommand::Load { units: passengers.clone(), transport: transport.id });
            self.drop = Some(Drop { transport: transport.id, passengers, target: self.drop_target(world, sightings), phase: DropPhase::Boarding, since: tick });
            return;
        };
        // Its passengers are the transport's while the drop lasts.
        forces.idle_combat.retain(|id| !drop.passengers.contains(id));
        match drop.phase {
            DropPhase::Boarding => {
                let all_aboard = transport.cargo >= drop.passengers.len();
                let waited = tick >= drop.since + BOARDING_PATIENCE_TICKS;
                if all_aboard || (waited && transport.cargo > 0) {
                    let toward_home = (self.home - drop.target).normalized().scaled(fp_int(DROP_SHORT_UNITS));
                    commands.push(SimCommand::Unload { transports: vec![transport.id], point: drop.target + toward_home });
                    drop.phase = DropPhase::Flying;
                    drop.since = tick;
                } else if waited {
                    // Nobody came: give the units back to the army.
                    return;
                }
            }
            DropPhase::Flying => {
                if transport.cargo == 0 && !transport.unloading {
                    commands.push(SimCommand::AttackMove { units: drop.passengers.clone(), goal: drop.target });
                    commands.push(SimCommand::Move { units: vec![transport.id], goal: self.home });
                    drop.phase = DropPhase::Returning;
                    drop.since = tick;
                }
            }
            DropPhase::Returning => {
                if transport.idle {
                    return;
                }
            }
        }
        self.drop = Some(drop);
    }

    /// Where a drop goes: the enemy extractor in sight farthest from the enemy's base, if it is
    /// outlying, or else the outlying deposit on the enemy's side nearest home.
    fn drop_target(&self, world: &SimWorld, sightings: &[Sighting]) -> Vec2Fp {
        let outlying = fp_int(RAID_DISTANCE_UNITS);
        let is_extractor = |id: SimId| {
            world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0).requires_deposit)).unwrap_or(false)
        };
        let seen = sightings
            .iter()
            .filter(|enemy| enemy.is_structure && enemy.position.distance_squared(&self.enemy_home) > wide_mul(outlying, outlying) && is_extractor(enemy.id))
            .max_by_key(|enemy| (enemy.position.distance_squared(&self.enemy_home), std::cmp::Reverse(enemy.id)));
        if let Some(enemy) = seen {
            return enemy.position;
        }
        world
            .deposits
            .iter()
            .map(|&cell| cell_center(cell))
            .filter(|center| {
                let from_enemy = center.distance_squared(&self.enemy_home);
                from_enemy < center.distance_squared(&self.home) && from_enemy > wide_mul(outlying, outlying)
            })
            .min_by_key(|center| {
                // Ties broken the same way on both sides of a mirrored map.
                let seen = self.plan_position(world, *center);
                (center.distance_squared(&self.home), seen.x, seen.y)
            })
            .unwrap_or(self.enemy_home)
    }

    /// A little way from home toward the enemy, on each axis.
    pub(super) fn rally_point(&self) -> Vec2Fp {
        let toward = |home: Fp, enemy: Fp| fp_int(500 * if enemy > home { 1 } else if enemy < home { -1 } else { self.side });
        Vec2Fp::new(self.home.x + toward(self.home.x, self.enemy_home.x), self.home.y + toward(self.home.y, self.enemy_home.y))
    }

    pub(super) fn command_army(&mut self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        let haste = if self.land_route { 0 } else { NO_LAND_ROUTE_HASTE_TICKS };
        let sudden_death = world.current_tick >= (SUDDEN_DEATH_TICKS - haste).max(self.skill.commander_push_ticks);
        let commander_attacking = forces.commander.and_then(|id| world.unit_entity(id)).is_some_and(|entity| world.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::AttackMove));
        // In sudden death the commander goes for the enemy's whenever it has nothing else to do,
        // or nothing left on land or at sea to fight with. It used to go only with a wave of idle
        // units, and none formed: on Scattered Isles (4v4, seed 1, 2026-11-27) the last player of
        // each side had no land army to send, and on Saddleback (2v2, seed 4) the armies were
        // always out attacking or meeting raids at home, while both commanders stood idle at home
        // for the last 15 minutes.
        let nothing_left = forces.combat_units == 0 && forces.fleet.is_empty();
        let commander_idle = forces.idle_builders.iter().any(|builder| Some(builder.id) == forces.commander);
        // In sudden death one side's commander stands its ground on land and the other's comes
        // for it. Both going for each other, two mirror-image commanders on Twin Passes (seed 19,
        // 2026-11-28) crossed the lake between them at the same time, passed each other on the
        // lake bed, where neither can fire, came out on the far shores, and turned back, for the
        // last hour of the match. On a mirrored map they always cross together, so only one of
        // them may go. Holding only once nothing else was left was not enough: on seed 10, with
        // the ships and land units at their roles' speeds, each side kept two Siege Walkers that
        // could not reach the other, and the commanders crossed the lake for 40 minutes.
        // Hard keeps its commander home to the last: its army does the hunting.
        let holds = sudden_death && (self.holds_last || self.skill.finer && world.current_tick < tactics::LAST_RESORT_TICKS);
        if holds && commander_attacking {
            let on_land = forces.commander.and_then(|id| world.unit_position(id)).is_some_and(|at| world.terrain.height_at(at.xy()) >= world.terrain.water_level());
            if on_land {
                commands.push(SimCommand::Stop { units: forces.commander.into_iter().collect() });
            } else if let Some(commander) = forces.commander {
                // Caught on the lake bed by a wave sent before sudden death, it goes back to land
                // at home to hold there. Left with its old order, on Twin Passes seed 2
                // (2026-12-03) both commanders stopped on the lake bed in each other's way, where
                // neither can fire, and the other never got a new goal there, for 70 minutes.
                commands.push(SimCommand::Move { units: vec![commander], goal: self.home });
            }
        }
        if sudden_death && !holds && (nothing_left || commander_idle) && !commander_attacking && !commander_enhancing(world, forces) {
            let goal = self.enemy_commander(world).and_then(|id| world.unit_position(id)).map_or(self.enemy_home, |at| at.xy());
            if let Some(commander) = forces.commander.filter(|_| world.terrain.height_at(goal) >= world.terrain.water_level()) {
                commands.push(SimCommand::AttackMove { units: vec![commander], goal });
            }
        }
        if sudden_death && world.current_tick.is_multiple_of(SUDDEN_DEATH_REAIM_TICKS) {
            let goal = self.enemy_commander(world).and_then(|id| world.unit_position(id)).map_or(self.enemy_home, |at| at.xy());
            let mut going = forces.attacking.clone();
            if commander_attacking && !holds && world.terrain.height_at(goal) >= world.terrain.water_level() {
                going.extend(forces.commander);
            }
            if !going.is_empty() {
                commands.push(SimCommand::AttackMove { units: going, goal });
            }
        }
        if forces.idle_combat.is_empty() {
            return;
        }
        // Enemies near home, or near an ally's, come first, whatever the size of the army.
        let defend = fp_int(DEFEND_RADIUS_UNITS);
        let guarded = |at: &Vec2Fp| std::iter::once(&self.home).chain(&self.allies).map(|home| at.distance_squared(home)).min().expect("home is guarded");
        // The land army cannot catch aircraft, which are the anti-air's and the fighters' job.
        let threat = sightings
            .iter()
            .filter(|enemy| !enemy.is_air && !enemy.is_submerged && guarded(&enemy.position) <= wide_mul(defend, defend))
            .min_by_key(|enemy| (guarded(&enemy.position), enemy.id));
        if let Some(enemy) = threat {
            commands.push(SimCommand::AttackMove { units: forces.idle_combat.clone(), goal: enemy.position });
            return;
        }
        // With a radar, something unseen coming close is met as well, unless it flies.
        let blips = if forces.radars > 0 { world.blips_for(self.team) } else { Vec::new() };
        let blip = blips
            .into_iter()
            .map(|[x, y, z]| (Vec2Fp::new(Fp::from_bits(x), Fp::from_bits(y)), Fp::from_bits(z)))
            .filter(|&(at, z)| z <= world.terrain.height_at(at).max(world.terrain.water_level()) + fp_int(BLIP_GROUND_HEIGHT))
            .filter(|(at, _)| at.distance_squared(&self.home) <= wide_mul(defend, defend))
            .min_by_key(|(at, _)| {
                let seen = self.plan_position(world, *at);
                (at.distance_squared(&self.home), seen.x, seen.y)
            });
        if let Some((at, _)) = blip {
            commands.push(SimCommand::AttackMove { units: forces.idle_combat.clone(), goal: at });
            return;
        }
        if world.current_tick < self.skill.first_attack_tick || !self.skill.attacks {
            return;
        }
        // With no land route to the enemy, only what crosses water goes at them: the rest stays
        // to guard home, where orders to march at the far shore would only bunch it on the beach.
        let movers = if self.land_route { &forces.idle_combat } else { &forces.idle_crossing };
        if movers.is_empty() {
            return;
        }
        let gathered = movers.len();
        if gathered > self.gathered.0 {
            self.gathered = (gathered, world.current_tick);
        }
        let stopped_growing = world.current_tick - self.gathered.1 >= WAVE_PATIENCE_TICKS;
        if sudden_death {
            // Wherever the enemy commander is, seen or not: going for where it was last seen, or
            // else for the enemy's start, two commanders that had each lost their base kept
            // passing each other under the sea, one going home to rebuild and the other
            // hunting it, while the armies marched back and forth around the passes.
            let enemy_commander = self.enemy_commander(world);
            let goal = enemy_commander.and_then(|id| world.unit_position(id)).map_or(self.enemy_home, |at| at.xy());
            let mut everyone = movers.clone();
            // The holding commander stays put: sending it with the wave undid the hold above.
            if !holds && !commander_enhancing(world, forces) && world.terrain.height_at(goal) >= world.terrain.water_level() {
                everyone.extend(forces.commander);
            }
            commands.push(SimCommand::AttackMove { units: everyone, goal });
            self.gathered = (0, world.current_tick);
            return;
        }
        // Hard sets out with an ally's attack, so that the two arrive together, rather than wait for
        // a wave of its own.
        // Easy does beside a person.
        if self.skill.finer || self.skill.backs_allies {
            if let Some(goal) = self.joined_attack(world, movers) {
                commands.push(SimCommand::AttackMove { units: movers.clone(), goal });
                self.gathered = (0, world.current_tick);
                return;
            }
        }
        if self.command_siege(world, forces, movers, sightings, commands) {
            self.gathered = (0, world.current_tick);
            return;
        }
        if gathered < self.wave_size && !(stopped_growing && gathered >= self.skill.first_wave) {
            return;
        }
        // Send a wave at what can be seen, then the enemy's base, then search their deposits.
        let commander = self.enemy_commander(world);
        // Nothing under the water, which the army cannot hit: two commanders that followed
        // their waves onto the seabed once stalked each other there until the time ran out.
        let reachable = |enemy: &&Sighting| !enemy.is_air && !enemy.is_submerged;
        // The enemy commander, then the structure nearest home, then whatever else is nearest,
        // ties broken by where each stands as this side sees the map. It once took the first
        // in the list, the oldest: in a team match that was one enemy player's for one team and
        // the other's for the other, so mirror-image players sent their waves at different bases.
        let target = sightings
            .iter()
            .filter(reachable)
            .min_by_key(|enemy| {
                let seen = self.plan_position(world, enemy.position);
                (Some(enemy.id) != commander, !enemy.is_structure, enemy.position.distance_squared(&self.home), seen.x, seen.y)
            })
            .map(|enemy| enemy.position);
        let late = world.current_tick >= (LATE_PUSH_TICKS - haste).max(self.skill.commander_push_ticks);
        let full_strength = gathered >= self.skill.largest_wave || (late && gathered >= self.skill.first_wave * 2);
        let goal = target.unwrap_or_else(|| self.search_point(world, full_strength));
        // Not in formation: waves at the slowest unit's pace arrived late enough that, in 200
        // AI-vs-AI matches, 6 went past the time limit, against none with each at its own speed.
        let mut wave = movers.clone();
        // A long, even game is one a defended base keeps winning. The commander joins a
        // full-size wave, which either breaks the enemy's base or loses the commander.
        let on_land = world.terrain.height_at(goal) >= world.terrain.water_level();
        // Not while it is fitting an enhancement, which an order would throw away.
        if full_strength && world.current_tick >= self.skill.commander_push_ticks && on_land && !commander_enhancing(world, forces) {
            wave.extend(forces.commander);
        }
        commands.push(SimCommand::AttackMove { units: wave, goal });
        if gathered >= self.wave_size {
            self.wave_size = (self.wave_size + self.wave_size / 4 + 1).min(self.skill.largest_wave);
        }
        self.gathered = (0, world.current_tick);
    }

    /// Tactical missile launchers build missiles one after another, and fire them at enemy
    /// structures in sight and in range: extractors first, which a missile or two destroys,
    /// then the nearest.
    pub(super) fn command_missiles(&self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        // Defenses keep interceptors coming, and fire them on their own.
        for defense in forces.strategic_defenses.iter().filter(|defense| defense.finished && defense.queue_is_empty) {
            commands.push(SimCommand::SetMissileRepeat { silos: vec![defense.id], repeat: true });
        }
        // A launcher keeps building missiles, and fires each at the costliest enemy structure in
        // sight, or with none in sight, at the enemy's start, which every player knows.
        let worth = |id: SimId| {
            world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0).mass)).unwrap_or(Res::ZERO)
        };
        for launcher in forces.strategic_launchers.iter().filter(|launcher| launcher.finished) {
            if launcher.queue_is_empty {
                commands.push(SimCommand::SetMissileRepeat { silos: vec![launcher.id], repeat: true });
            }
            if launcher.busy || launcher.stock == 0 {
                continue;
            }
            // An enemy's T4 artillery in sight comes first: it is destroyed or it wins the match.
            if let Some(ender) = sightings.iter().find(|enemy| tactics::is_game_ender(world, enemy.id)) {
                commands.push(SimCommand::AttackGround { units: vec![launcher.id], point: ender.position });
                continue;
            }
            // Hard's goes for the enemy commander, or where it started, which ends the match.
            let hunted = self.enemy_commander(world).filter(|_| self.skill.finer);
            if let Some(commander) = hunted {
                let point = sightings.iter().find(|enemy| enemy.id == commander).map_or(self.enemy_home, |enemy| enemy.position);
                commands.push(SimCommand::AttackGround { units: vec![launcher.id], point });
                continue;
            }
            let target = sightings.iter().filter(|enemy| enemy.is_structure).max_by_key(|enemy| (worth(enemy.id), std::cmp::Reverse(enemy.id)));
            match target {
                Some(enemy) => commands.push(SimCommand::AttackGround { units: vec![launcher.id], point: enemy.position }),
                None => commands.push(SimCommand::AttackGround { units: vec![launcher.id], point: self.enemy_home }),
            }
        }
        for launcher in forces.tactical_launchers.iter().filter(|launcher| launcher.finished) {
            if launcher.queue_is_empty {
                commands.push(SimCommand::SetMissileRepeat { silos: vec![launcher.id], repeat: true });
            }
            if launcher.busy || launcher.stock == 0 {
                continue;
            }
            let Some(range) = world.unit_entity(launcher.id).and_then(|entity| world.ecs.get::<&Combat>(entity).ok().map(|combat| combat.range)) else {
                continue;
            };
            let is_extractor = |id: SimId| {
                world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0).requires_deposit)).unwrap_or(false)
            };
            let target = sightings
                .iter()
                .filter(|enemy| enemy.is_structure && enemy.position.distance_squared(&launcher.position) <= wide_mul(range, range))
                .min_by_key(|enemy| (!is_extractor(enemy.id), enemy.position.distance_squared(&launcher.position), enemy.id));
            if let Some(enemy) = target {
                commands.push(SimCommand::Attack { units: vec![launcher.id], target: enemy.id });
            }
        }
    }

    /// The commander discharges the costliest enemy unit in its gun's range, other than the
    /// enemy commander, which takes little from it, when the energy the shot needs is in store
    /// and it is above half health. The shot spends what it takes to destroy its target.
    pub(super) fn command_discharge(&self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        let Some(commander) = forces.commander else {
            return;
        };
        let Some(entity) = world.unit_entity(commander) else {
            return;
        };
        // An enemy this close is worth dropping an enhancement for: the commander is the match.
        if world.ecs.get::<&crate::sim::components::DischargeOrder>(entity).is_ok() {
            return;
        }
        let Ok(weapon) = world.ecs.get::<&crate::sim::components::DischargeWeapon>(entity).map(|weapon| *weapon) else {
            return;
        };
        let economy = &world.economies[self.player.index()];
        if weapon.ticks_until_ready > 0 || economy.energy < weapon.def.energy_required {
            return;
        }
        let health = *world.ecs.get::<&crate::sim::components::Health>(entity).expect("units have health");
        if wide_mul(health.current, fp_int(100)) < wide_mul(health.max, fp_int(DISCHARGE_HEALTH_PERCENT)) {
            return;
        }
        let at = world.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
        // Not from the seabed, where its gun cannot fire: the order never went off, and two
        // commanders under the lake each followed an enemy cruiser over it until the time ran
        // out (2026-11-25).
        if world.terrain.height_at(at) < world.terrain.water_level() {
            return;
        }
        // Only what is already in range, so that a shot never draws the commander forward, and
        // nothing under the water, where the shot cannot go: a commander on the shore of the lake
        // on Stillwater (seed 2, 2026-11-27) followed a submarine it had chosen onto the lakebed,
        // where it cannot fire, and stood beside it for the last half hour with both armies idle.
        let Some(reach) = world.ecs.get::<&Combat>(entity).ok().map(|combat| combat.range) else {
            return;
        };
        let enemy_commander = self.enemy_commander(world);
        let worth = |id: SimId| {
            world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0).mass)).unwrap_or(Res::ZERO)
        };
        let target = sightings
            .iter()
            .filter(|enemy| !enemy.is_structure && !enemy.is_air && !enemy.is_submerged && Some(enemy.id) != enemy_commander && enemy.position.distance_squared(&at) <= wide_mul(reach, reach))
            .max_by_key(|enemy| (worth(enemy.id), std::cmp::Reverse(enemy.position.distance_squared(&at)), std::cmp::Reverse(enemy.id)));
        if let Some(enemy) = target {
            commands.push(SimCommand::Discharge { unit: commander, target: enemy.id });
        }
    }

    /// Where to look when no enemy is in sight. The enemy's start is public knowledge, as on
    /// any RTS map. Smaller waves mostly raid the enemy's outlying deposits instead.
    fn search_point(&mut self, world: &SimWorld, full_strength: bool) -> Vec2Fp {
        // A full-size wave goes for the base, to finish a lead that raids have opened up.
        if full_strength || self.rng.below(4) == 0 {
            return self.enemy_home;
        }
        // Outlying extractors are worth more than the base: they are far from its defenses,
        // and every one lost widens a lead that would otherwise stay even.
        let outlying = fp_int(RAID_DISTANCE_UNITS);
        let mut enemy_side: Vec<(u32, u32)> = world
            .deposits
            .iter()
            .copied()
            .filter(|&cell| {
                let center = cell_center(cell);
                let from_enemy = center.distance_squared(&self.enemy_home);
                from_enemy < center.distance_squared(&self.home) && from_enemy > wide_mul(outlying, outlying)
            })
            .collect();
        // In order as Blue's side sees them, so that both sides, drawing the same numbers, pick
        // mirrored deposits on any mirrored map: in the map's own order they did so only where
        // deposits were listed in mirrored pairs.
        enemy_side.sort_by_key(|&cell| {
            let seen = self.plan_position(world, cell_center(cell));
            (seen.x, seen.y)
        });
        match enemy_side.len() as u32 {
            0 => self.enemy_home,
            count => cell_center(enemy_side[self.rng.below(count) as usize]),
        }
    }
}

/// Whether the team's commander is fitting an enhancement, which any order would cancel.
pub(super) fn commander_enhancing(world: &SimWorld, forces: &Forces) -> bool {
    forces.commander.and_then(|id| world.unit_entity(id)).is_some_and(|entity| world.ecs.get::<&crate::sim::components::Enhancing>(entity).is_ok())
}
