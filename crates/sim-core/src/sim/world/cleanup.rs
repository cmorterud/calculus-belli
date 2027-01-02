//! The end of a tick: damage applied, the dead taken off the map and turned to wrecks, wrecks
//! falling and sinking, and whether the match is over.

use super::*;

const WRECK_SINK_SPEED: Fp = Fp::from_bits(WRECK_SINK_SPEED_RAW);
const WRECK_SINK_PULL: Fp = Fp::from_bits(WRECK_SINK_PULL_RAW);

impl SimWorld {
    /// Counts a unit or structure finished by its owner, for the world tally.
    pub(in crate::sim) fn tally_built(&mut self, entity: hecs::Entity) {
        let owner = self.ecs.get::<&UnitStats>(entity).map(|stats| stats.owner);
        if let Some(tally) = owner.ok().and_then(|owner| self.tallies.get_mut(owner.index())) {
            tally.built += 1;
        }
    }

    /// Counts a unit of `owner`'s worth `mass` destroyed, by `attacker`'s owner if an enemy
    /// made the final hit.
    fn tally_loss(&mut self, owner: super::super::components::PlayerId, attacker: Option<SimId>, mass: i64) {
        if let Some(tally) = self.tallies.get_mut(owner.index()) {
            tally.losses += 1;
            tally.mass_lost += mass;
        }
        let killer = attacker.and_then(|attacker| self.find_unit(attacker)).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.owner));
        if let Some(tally) = killer.and_then(|killer| self.tallies.get_mut(killer.index())) {
            tally.kills += 1;
            tally.mass_killed += mass;
        }
    }

    /// Resolves this tick's damage, including blasts from units that die here and the
    /// chain reactions they cause, then removes everything that died.
    pub fn step_cleanup(&mut self) {
        self.dead_units.clear();
        // Reclaimed to nothing this tick: gone, without the blast, debris or loss of a death.
        self.dead_units.extend_from_slice(&self.taken_apart);
        self.blasts.clear();
        self.commander_blasts.clear();
        if let Some(log) = &mut self.hit_log {
            log.clear();
        }
        self.step_wrecks();
        for (id, damage) in std::mem::take(&mut self.strikes) {
            if let Some((_, entity)) = self.find_unit(id) {
                self.pending_hits.push((entity, damage, None));
            }
        }
        self.step_exotic();
        let mut kills: Vec<(SimId, Team, Res)> = Vec::new();
        if !self.config.invulnerable_units {
            loop {
                for blast in std::mem::take(&mut self.pending_explosions) {
                    self.apply_explosion(blast);
                }
                if self.pending_hits.is_empty() {
                    break;
                }
                for (target, damage, source) in std::mem::take(&mut self.pending_hits) {
                    // Who dealt it, if an enemy that is still about: only enemies earn experience.
                    let attacker = source.and_then(|source| {
                        let (_, source_entity) = self.find_unit(source)?;
                        let source_team = self.ecs.get::<&UnitStats>(source_entity).ok()?.team;
                        let target_team = self.ecs.get::<&UnitStats>(target).ok()?.team;
                        (source_team != target_team).then_some(source)
                    });
                    let (id, position, health, blueprint, stats, construction) = self
                        .ecs
                        .query_one_mut::<(&SimId, &Position, &mut Health, Option<&Blueprinted>, &UnitStats, Option<&Construction>)>(target)
                        .expect("hit entities are live until the end of this step");
                    let was_alive = health.current > Fp::ZERO;
                    // Each hit counts for no more than the unit's whole health, as in the
                    // inspiration.
                    let counted = damage.min(health.max).max(Fp::ZERO);
                    let had = health.current;
                    health.current = health.current.saturating_sub(damage);
                    if let Some(log) = self.hit_log.as_mut().filter(|_| was_alive) {
                        log.push(Hit { by: source, target: *id, blueprint: blueprint.map(|unit| unit.0), team: stats.team, taken: damage.min(had).max(Fp::ZERO), of: health.max });
                    }
                    let dies = was_alive && health.current <= Fp::ZERO;
                    let (id, x, y, blueprint, team, owner) = (*id, position.0.x.to_bits(), position.0.y.to_bits(), blueprint.map(|b| b.0), stats.team, stats.owner);
                    let built = construction.map_or(Res::ONE, |construction| construction.progress);
                    let finished = construction.is_none();
                    if let Some(attacker) = attacker.filter(|_| was_alive && counted > Fp::ZERO) {
                        if self.ecs.get::<&super::super::components::VetDamage>(target).is_err() {
                            self.ecs.insert_one(target, super::super::components::VetDamage::default()).expect("hit entities are live until the end of this step");
                        }
                        let mut record = self.ecs.get::<&mut super::super::components::VetDamage>(target).expect("just made sure");
                        record.total += counted;
                        match record.by.iter_mut().find(|(id, _)| *id == attacker) {
                            Some((_, dealt)) => *dealt += counted,
                            None => record.by.push((attacker, counted)),
                        }
                    }
                    if dies {
                        self.dead_units.push(id);
                        if let Some(blueprint) = blueprint {
                            self.tally_loss(owner, attacker, (self.blueprints.get(blueprint).mass * built).to_num::<i64>());
                            if self.blueprints.get(blueprint).is_commander() {
                                if let Some(tally) = self.tallies.get_mut(owner.index()) {
                                    tally.commanders_lost += 1;
                                }
                            }
                        }
                        // The enemy that made the final hit has destroyed one more.
                        if let Some((_, killer)) = attacker.and_then(|killer| self.find_unit(killer)) {
                            let before = self.ecs.get::<&super::super::components::Kills>(killer).map_or(0, |kills| kills.0);
                            self.ecs.insert_one(killer, super::super::components::Kills(before + 1)).expect("the killer is live");
                        }
                        if let Some(blueprint) = blueprint {
                            // Those who destroyed it share its mass, or as much as had been built,
                            // each by its share of the damage enemies did it.
                            let worth = self.blueprints.get(blueprint).mass * built;
                            if let Ok(record) = self.ecs.get::<&super::super::components::VetDamage>(target) {
                                if record.total > Fp::ZERO {
                                    let total = i64::from(record.total.to_bits());
                                    // Widened, as a big ship's mass times the damage dealt it
                                    // overflows the 64 bits it is kept in.
                                    for &(attacker, dealt) in &record.by {
                                        let share = i128::from(worth.to_bits()) * i128::from(dealt.to_bits()) / i128::from(total);
                                        kills.push((attacker, team, Res::from_bits(share as i64)));
                                    }
                                }
                            }
                            if let Some(blast) = self.blueprints.get(blueprint).death_explosion {
                                // A fabricator only blows up if it was running.
                                let running = finished
                                    && self.ecs.get::<&Paused>(target).is_err()
                                    && self.economies[owner.index()].extractor_efficiency > Res::ZERO;
                                if !blast.only_while_running || running {
                                    self.pending_explosions.push(Explosion { x, y, radius: blast.radius, damage: blast.damage, source: None, stun: 0 });
                                    self.blasts.push(BlastView { team, x, y, radius: blast.radius.to_bits() });
                                    if self.blueprints.get(blueprint).is_commander() {
                                        self.commander_blasts.push(([x, y], self.faction_of(owner)));
                                    }
                                }
                            }
                            if let Some(storm) = self.blueprints.get(blueprint).death_storm {
                                self.storms.push(super::super::exotic::Storm::new(team, Vec2Fp::new(Fp::from_bits(x), Fp::from_bits(y)), storm));
                            }
                        }
                    }
                }
            }
        }
        self.blast_wrecks();
        self.damage_shields();
        self.pending_explosions.clear();
        self.pending_hits.clear();
        if !self.pending_stuns.is_empty() {
            self.apply_stuns();
        }
        for (killer, victim_team, mass) in kills {
            self.award_experience(killer, victim_team, mass);
        }
        self.regenerate_veterans();
        self.regenerate_enhanced();
        self.resolve_match_end();

        if !self.dead_units.is_empty() {
            self.dead_units.sort_unstable();
            self.dead_units.dedup();
            let dead = &self.dead_units;
            self.surfaced.retain(|id| dead.binary_search(id).is_err());
            for index in 0..self.dead_units.len() {
                let id = self.dead_units[index];
                let (_, entity) = self.find_unit(id).expect("dead units are still listed");
                self.release_dead_units_orders(entity);
                // What a transport carries goes down with it.
                let cargo = self.ecs.get::<&Transport>(entity).map(|transport| transport.cargo.clone()).unwrap_or_default();
                for carried in cargo {
                    self.destroy_carried(carried);
                }
                self.remove_unit(entity);
            }
            let dead = &self.dead_units;
            let alive = |unit: &(SimId, hecs::Entity)| dead.binary_search(&unit.0).is_err();
            self.units.retain(alive);
            self.builders.retain(alive);
            self.factories.retain(alive);
            self.silos.retain(alive);
            self.structures.retain(alive);
            self.patrols.retain(alive);
            self.order_queues.retain(alive);
            self.veterans.retain(alive);
            self.shields.retain(alive);
            self.missile_defenses.retain(alive);
            self.upgrading.retain(alive);
            self.intel.retain(alive);
            self.enhanced.retain(alive);
            self.enhancing.retain(alive);
            self.teleporting.retain(alive);
            self.self_destructing.retain(alive);
            self.being_captured.retain(alive);
            self.aircraft.retain(alive);
            self.submarines.retain(alive);
            self.torpedo_defenses.retain(alive);
            self.seabed_walkers.retain(alive);
            self.transports.retain(alive);
            self.boarding.retain(alive);
            self.airfields.retain(alive);
            self.disabled.retain(alive);
            self.tractors.retain(alive);
            self.dead_units.clear();
            self.taken_apart.clear();
        }
        if !self.dead_projectiles.is_empty() {
            let dead = &self.dead_projectiles;
            let ecs = &mut self.ecs;
            // Both lists are sorted by SimId, so one forward pass finds every match.
            let mut next_dead = 0;
            let landed = &mut self.landed;
            let (shot_down, launched) = (&self.shot_down, &self.launched);
            self.projectiles.retain(|&(id, entity)| {
                if dead.get(next_dead) == Some(&id) {
                    next_dead += 1;
                    if let Ok((position, projectile, discharged, missile, beam)) = ecs.query_one_mut::<(&Position, &Projectile, Option<&Discharged>, Option<&Missile>, Option<&super::super::components::Beam>)>(entity) {
                        // A nuclear missile shot down bursts in the air, with no strike to see or hear.
                        let nuclear_shot_down = missile.is_some_and(|missile| missile.strategic) && shot_down.binary_search(&id).is_ok();
                        if !nuclear_shot_down {
                            let mut view = projectile_view(id, position, projectile, discharged, missile, beam);
                            // Fired at what it struck within the tick, no snapshot shows it in flight.
                            if view.from.is_none() {
                                view.from = launched.binary_search_by_key(&id, |launch| launch.0).ok().map(|index| launched[index].1);
                            }
                            landed.push(view);
                        }
                    }
                    ecs.despawn(entity).expect("dead projectiles are live until now");
                    false
                } else {
                    true
                }
            });
            if !self.missiles.is_empty() {
                self.missiles.retain(|missile| dead.binary_search(&missile.0).is_err());
            }
            self.dead_projectiles.clear();
        }
    }

    /// Takes this tick's hits off the shields they landed on. A dome that runs out collapses,
    /// and comes back at full strength after its recharge time.
    fn damage_shields(&mut self) {
        for (id, damage) in std::mem::take(&mut self.pending_shield_hits) {
            let Ok(index) = self.shields.binary_search_by_key(&id, |shield| shield.0) else {
                continue;
            };
            let mut shield = self.ecs.get::<&mut Shield>(self.shields[index].1).expect("shield list only holds shields");
            if !shield.is_up() {
                continue;
            }
            shield.health = shield.health.saturating_sub(damage);
            if shield.health <= Fp::ZERO {
                shield.collapse();
            }
        }
    }

    /// Wears down debris that this tick's blasts and shells landed on. Debris loses its mass in
    /// proportion to the health it loses, and is gone when that runs out (GAME_SPECIFICATION.md §6.2).
    /// Trees and rocks are not harmed. Each wreck adds up everything that hit it, so the order
    /// of the hits makes no difference.
    fn blast_wrecks(&mut self) {
        let blasts = std::mem::take(&mut self.pending_wreck_blasts);
        if blasts.is_empty() {
            return;
        }
        let mut destroyed = Vec::new();
        for &(id, entity) in &self.wrecks {
            let mut wreck = self.ecs.get::<&mut Wreck>(entity).expect("wreck list only holds live wrecks");
            // Nor debris still falling: blasts hit what lies on the ground, or in the water.
            if wreck.kind.is_scenery() || self.ecs.get::<&Settling>(entity).is_ok_and(|settling| !settling.wet) {
                continue;
            }
            let (x, y, radius) = (wreck.position.x.to_bits(), wreck.position.y.to_bits(), i64::from(wreck.radius.to_bits()));
            let mut damage = Fp::ZERO;
            for blast in &blasts {
                let (dx, dy) = (i64::from(blast.x - x), i64::from(blast.y - y));
                let reach = i64::from(blast.radius.to_bits()) + radius;
                if dx * dx + dy * dy <= reach * reach {
                    damage = damage.saturating_add(blast.damage);
                }
            }
            if damage <= Fp::ZERO {
                continue;
            }
            let left = wreck.health.saturating_sub(damage);
            if left <= Fp::ZERO {
                destroyed.push(id);
            } else {
                let share = Res::from_num(left) / Res::from_num(wreck.health);
                wreck.mass *= share;
                wreck.energy *= share;
                wreck.health = left;
            }
        }
        if destroyed.is_empty() {
            return;
        }
        for &id in &destroyed {
            let index = self.wrecks.binary_search_by_key(&id, |wreck| wreck.0).expect("just found");
            self.ecs.despawn(self.wrecks[index].1).expect("wreck list only holds live wrecks");
        }
        self.wrecks.retain(|wreck| destroyed.binary_search(&wreck.0).is_err());
        self.settling_wrecks.retain(|wreck| destroyed.binary_search(&wreck.0).is_err());
    }

    /// A player whose commander died is out, and everything they own goes with it (GAME_SPECIFICATION.md
    /// §16). A team is out once all its players are, and the match ends: a draw if both went out
    /// on the same tick.
    fn resolve_match_end(&mut self) {
        if self.match_result.is_some() || self.dead_units.is_empty() {
            return;
        }
        let newly_out: Vec<usize> = (0..self.players.len())
            .filter(|&player| !self.eliminated[player] && self.commanders[player].is_some_and(|commander| self.dead_units.contains(&commander)))
            .collect();
        if newly_out.is_empty() {
            return;
        }
        for &player in &newly_out {
            self.eliminated[player] = true;
            for index in 0..self.units.len() {
                let (id, entity) = self.units[index];
                let owned = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner.index() == player);
                if owned && !self.dead_units.contains(&id) {
                    self.dead_units.push(id);
                }
            }
            // And what they have aboard an ally's transport.
            let aboard: Vec<SimId> = self.carried.iter().filter(|&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner.index() == player)).map(|unit| unit.0).collect();
            for &(_, transport) in &self.transports {
                self.ecs.get::<&mut Transport>(transport).expect("transport list only holds transports").cargo.retain(|id| !aboard.contains(id));
            }
            for id in aboard {
                self.destroy_carried(id);
            }
        }
        let out = |team: Team| self.players_of(team).all(|player| self.eliminated[player.index()]);
        self.match_result = match (out(Team::Blue), out(Team::Red)) {
            (true, true) => Some(MatchResult::Draw),
            (true, false) => Some(MatchResult::Winner(Team::Red)),
            (false, true) => Some(MatchResult::Winner(Team::Blue)),
            (false, false) => None,
        };
    }

    /// Despawns a dead unit, leaving a wreck if it had any mass in it.
    /// Hands back routes held by orders that will now never start. The list of queues is
    /// tidied up with the other lists afterwards.
    /// Releases the routes held by a unit's queued walks and moves.
    pub(in crate::sim) fn release_unit_plans(&mut self, entity: hecs::Entity) {
        self.release_dead_units_orders(entity);
    }

    /// Removes a unit that is in no list, such as one inside a transport, leaving its wreckage.
    pub(in crate::sim) fn remove_carried_unit(&mut self, entity: hecs::Entity) {
        self.remove_unit(entity);
    }

    fn release_dead_units_orders(&mut self, entity: hecs::Entity) {
        if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
            for task in &builder.tasks {
                if let BuildTask::Walk { order, started: false } = task {
                    self.flow_field.release(order.route);
                }
            }
        }
        if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
            for order in &queue.0 {
                self.flow_field.release(order.route);
            }
        }
    }

    fn remove_unit(&mut self, entity: hecs::Entity) {
        let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
        if order.kind != OrderKind::Idle {
            self.flow_field.release(order.route);
        }
        let position = self.ecs.get::<&Position>(entity).expect("units have positions").0;
        let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
        let velocity = self.ecs.get::<&Velocity>(entity).map_or(Vec3Fp::ZERO, |velocity| velocity.0);
        if let Ok(footprint) = self.ecs.get::<&Footprint>(entity).map(|footprint| *footprint) {
            self.clear_footprint(footprint);
            self.economy_dirty = true;
        }
        // A commander or field rig takes its income and storage with it.
        if let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity) {
            let unit = self.blueprints.get(blueprint.0);
            if unit.mass_income > Res::ZERO || unit.energy_income > Res::ZERO || unit.mass_storage > Res::ZERO || unit.energy_storage > Res::ZERO {
                self.economy_dirty = true;
            }
        }
        // Where its wreck starts: its middle, half its radius over its underside, as a wreck at
        // rest lies half its radius over the ground. A unit on the ground leaves it at rest. One
        // in the air falls, going on the way it was going; one in the water, on it or under it,
        // sinks to the floor (`step_wrecks`).
        let half = radius / 2;
        let start = position.z - half;
        let ground = self.terrain.height_at(position.xy());
        let wet = ground < self.terrain.water_level() && start <= self.terrain.water_level() + half;
        let settling = (start > ground + half).then_some(Settling { z: start, velocity, wet });
        let reclaimed = !self.taken_apart.is_empty() && self.ecs.get::<&SimId>(entity).is_ok_and(|id| self.taken_apart.contains(&id));
        // A unit that blew itself up leaves nothing to reclaim, nor does one that was reclaimed. The
        // inspiration's rules for the rest: 90% of the mass, less by tech level, less again if it
        // sank, for as much as was built; nothing from a unit under half built, or from a structure not finished. What
        // falls into the water loses the share for sinking when it does.
        let wreck = self.ecs.get::<&Blueprinted>(entity).ok().filter(|_| !self.blew_itself_up(entity) && !reclaimed).and_then(|blueprint| {
            let built = self.ecs.get::<&Construction>(entity).map_or(Res::ONE, |construction| construction.progress);
            let unit = self.blueprints.get(blueprint.0);
            if built < Res::ONE / 2 || (unit.is_structure() && built < Res::ONE) {
                return None;
            }
            let mut mass = unit.debris_mass();
            if wet {
                mass = mass * WRECK_SUNK_PERMILLE / 1000;
            }
            let health = Fp::from_num(Res::from_num(unit.health) * WRECK_HEALTH_PERMILLE / 1000 * built).max(Fp::from_bits(1));
            Some((mass * built, health))
        });
        self.ecs.despawn(entity).expect("dead units are live until now");
        if let Some((mass, health)) = wreck.filter(|(mass, _)| *mass > Res::ZERO) {
            let wreck_id = self.next_id();
            let wreck = self.ecs.spawn((wreck_id, Wreck { mass, energy: Res::ZERO, position: position.xy(), radius, kind: WreckKind::Debris, health }));
            self.wrecks.push((wreck_id, wreck));
            if let Some(settling) = settling {
                self.ecs.insert_one(wreck, settling).expect("just spawned");
                self.settling_wrecks.push((wreck_id, wreck));
            }
        }
    }

    /// Moves wrecks on their way down (GAME_SPECIFICATION.md §6.1). In the air, debris falls as
    /// a bomb does, keeping most of the way it was going, so that a downed aircraft comes down
    /// well ahead of where it was hit; it strikes the ground and lies there, or the water, where
    /// it loses the share of its mass for sinking. In the water, it soon slows, and sinks at a
    /// steady pace to the floor, every sea having one (`SEA_DEPTH_UNITS`), and lies there. It can
    /// be reclaimed all the while it is in the water, as on the floor, from above as from beside
    /// it: reclaim reaches as far across, whatever the depth.
    pub(super) fn step_wrecks(&mut self) {
        if self.settling_wrecks.is_empty() {
            return;
        }
        let terrain = &self.terrain;
        let water = terrain.water_level();
        let max = Fp::from_bits(terrain.max_coordinate_raw());
        let mut settled = Vec::new();
        for &(id, entity) in &self.settling_wrecks {
            let (wreck, settling) = self.ecs.query_one_mut::<(&mut Wreck, &mut Settling)>(entity).expect("settling wrecks are live wrecks with a way down");
            let half = wreck.radius / 2;
            let velocity = &mut settling.velocity;
            if settling.wet {
                velocity.x = velocity.x * WRECK_WATER_KEEP_SIXTEENTHS / 16;
                velocity.y = velocity.y * WRECK_WATER_KEEP_SIXTEENTHS / 16;
                // Down to a steady pace: gathering it from still, or losing what it fell in with.
                velocity.z = if velocity.z < -WRECK_SINK_SPEED { (velocity.z - WRECK_SINK_SPEED) / 2 } else { (velocity.z - WRECK_SINK_PULL).max(-WRECK_SINK_SPEED) };
            } else {
                velocity.x = velocity.x * WRECK_AIR_KEEP_SIXTEENTHS / 16;
                velocity.y = velocity.y * WRECK_AIR_KEEP_SIXTEENTHS / 16;
                velocity.z -= BOMB_GRAVITY;
            }
            let at = Vec2Fp::new((wreck.position.x + velocity.x).clamp(Fp::ZERO, max), (wreck.position.y + velocity.y).clamp(Fp::ZERO, max));
            wreck.position = at;
            settling.z += velocity.z;
            let ground = terrain.height_at(at);
            if !settling.wet && ground < water && settling.z <= water + half {
                settling.wet = true;
                wreck.mass = wreck.mass * WRECK_SUNK_PERMILLE / 1000;
            }
            if settling.z <= ground + half {
                settled.push(id);
            }
        }
        if settled.is_empty() {
            return;
        }
        for &id in &settled {
            let index = self.settling_wrecks.binary_search_by_key(&id, |wreck| wreck.0).expect("just found");
            self.ecs.remove_one::<Settling>(self.settling_wrecks[index].1).expect("settling wrecks have a way down");
        }
        self.settling_wrecks.retain(|wreck| settled.binary_search(&wreck.0).is_err());
    }

    /// The height of a wreck's middle: where it is on its way down, or, at rest, half its radius
    /// over the ground, or the sea floor.
    pub fn wreck_height(&self, entity: hecs::Entity, wreck: &Wreck) -> Fp {
        self.ecs.get::<&Settling>(entity).map_or_else(|_| self.terrain.height_at(wreck.position) + wreck.radius / 2, |settling| settling.z)
    }

    /// Whether a wreck is still in the air, falling, where reclaim cannot reach it.
    pub fn wreck_in_the_air(&self, entity: hecs::Entity) -> bool {
        self.ecs.get::<&Settling>(entity).is_ok_and(|settling| !settling.wet)
    }
}
