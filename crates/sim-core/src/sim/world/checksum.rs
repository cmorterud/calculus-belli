//! The match's checksum: everything that can change a later tick (`SimWorld::compute_checksum`).
//! `production/checksum.rs` hashes the parts only some units have.

use super::*;

impl SimWorld {
    /// Computes a 64-bit checksum of the entire simulation state. Every value that can
    /// affect a future tick is hashed. `Hasher::write_i32` and friends use native
    /// endianness, so all values go through `to_le_bytes`.
    pub fn compute_checksum(&self) -> u64 {
        let mut hasher = XxHash64::with_seed(0);
        hasher.write(&self.current_tick.to_le_bytes());
        hasher.write(&self.next_sim_id.to_le_bytes());
        hasher.write(&self.rng.state().to_le_bytes());
        for stream in &self.scatter_rngs {
            hasher.write(&stream.state().to_le_bytes());
        }
        // Only while any is up, so that checksums from before surfacing still hold.
        if !self.surfaced.is_empty() {
            hasher.write(&[7]);
            for id in &self.surfaced {
                hasher.write(&id.0.to_le_bytes());
            }
        }
        hasher.write(&self.terrain.content_hash().to_le_bytes());
        hasher.write(&[
            u8::from(self.config.friendly_fire),
            u8::from(self.config.invulnerable_units),
            u8::from(self.config.fog_of_war),
        ]);
        hasher.write(&self.max_mobile_radius.to_le_bytes());
        hasher.write(&self.max_structure_radius.to_le_bytes());
        hasher.write(&self.blueprints.content_hash().to_le_bytes());
        for economy in &self.economies {
            economy.hash_state(&mut hasher);
        }
        for &(x, y) in &self.deposits {
            hasher.write(&x.to_le_bytes());
            hasher.write(&y.to_le_bytes());
        }
        // Only maps that have vents hash them.
        if !self.vents.is_empty() {
            hasher.write(&[1]);
            for &(x, y) in &self.vents {
                hasher.write(&x.to_le_bytes());
                hasher.write(&y.to_le_bytes());
            }
        }
        for (&cell, id) in &self.occupancy {
            hasher.write(&cell.to_le_bytes());
            hasher.write(&id.0.to_le_bytes());
        }
        for commander in &self.commanders {
            hasher.write(&commander.map_or(u32::MAX, |id| id.0).to_le_bytes());
        }
        // Players, and who is out, only with more than two, so that 1v1 checksums from before
        // there were players hold.
        if self.players.len() > 2 {
            hasher.write(&[9]);
            for (team, out) in self.players.iter().zip(&self.eliminated) {
                hasher.write(&[*team as u8, u8::from(*out)]);
            }
        }
        hasher.write(&[match self.match_result {
            None => 0,
            Some(MatchResult::Draw) => 1,
            Some(MatchResult::Winner(team)) => 2 + team as u8,
        }]);
        if self.config.fog_of_war {
            self.visibility.hash_state(&mut hasher);
        }
        // Only once a team remembers anything, so that checksums from before remembering hold.
        if self.known_structures.iter().any(|known| !known.is_empty()) {
            hasher.write(&[8]);
            for known in &self.known_structures {
                hasher.write(&(known.len() as u64).to_le_bytes());
                for record in known {
                    hasher.write(&record.id.0.to_le_bytes());
                    hasher.write(&record.blueprint.map_or(u32::MAX, u32::from).to_le_bytes());
                    for value in [record.x, record.y, record.z, record.radius, record.facing[0], record.facing[1], record.aim[0], record.aim[1]] {
                        hasher.write(&value.to_le_bytes());
                    }
                    hasher.write(&record.health_permille.to_le_bytes());
                    hasher.write(&record.built_permille.to_le_bytes());
                    hasher.write(&[u8::from(record.gone)]);
                }
            }
        }

        hasher.write(&(self.units.len() as u64).to_le_bytes());
        for &(id, entity) in &self.units {
            hasher.write(&id.0.to_le_bytes());
            self.hash_unit(entity, &mut hasher);
        }
        // Nothing is written without carried units, so checksums from before transports still hold.
        if !self.carried.is_empty() {
            hasher.write(&[4]);
            hasher.write(&(self.carried.len() as u64).to_le_bytes());
            for &(id, entity) in &self.carried {
                hasher.write(&id.0.to_le_bytes());
                self.hash_unit(entity, &mut hasher);
            }
        }
        hasher.write(&(self.projectiles.len() as u64).to_le_bytes());
        for &(id, entity) in &self.projectiles {
            hasher.write(&id.0.to_le_bytes());
            self.hash_projectile(entity, &mut hasher);
        }
        // Nothing is written without a launch under way, so that checksums from before hold.
        if !self.silo_launches.is_empty() {
            hasher.write(&[0x51]);
            for launch in &self.silo_launches {
                hasher.write(&launch.shot.source.0.to_le_bytes());
                hasher.write(&launch.ticks.to_le_bytes());
                write_vec3(&mut hasher, launch.shot.from);
                write_vec3(&mut hasher, launch.shot.to);
            }
        }
        hasher.write(&(self.wrecks.len() as u64).to_le_bytes());
        for &(id, entity) in &self.wrecks {
            hasher.write(&id.0.to_le_bytes());
            let wreck = self.ecs.get::<&Wreck>(entity).expect("wreck list only holds live wrecks");
            hasher.write(&wreck.mass.to_bits().to_le_bytes());
            hasher.write(&wreck.energy.to_bits().to_le_bytes());
            write_fp(&mut hasher, wreck.position.x);
            write_fp(&mut hasher, wreck.position.y);
            write_fp(&mut hasher, wreck.radius);
            hasher.write(&[wreck.kind as u8]);
            write_fp(&mut hasher, wreck.health);
        }
        // Only while any is in flight, so that checksums from before interceptors flew still hold
        // for matches where none does.
        if !self.interceptors.is_empty() {
            hasher.write(&[0x1c]);
            for interceptor in &self.interceptors {
                hasher.write(&interceptor.id.0.to_le_bytes());
                hasher.write(&interceptor.target.0.to_le_bytes());
                write_vec3(&mut hasher, interceptor.meet);
                hasher.write(&interceptor.arrives.to_le_bytes());
            }
        }
        // Only while any is on its way down, so that checksums from before wrecks fell or sank
        // still hold for matches where none does.
        if !self.settling_wrecks.is_empty() {
            hasher.write(&[0x5e]);
            for &(id, entity) in &self.settling_wrecks {
                let settling = self.ecs.get::<&Settling>(entity).expect("settling wrecks have a way down");
                hasher.write(&id.0.to_le_bytes());
                write_fp(&mut hasher, settling.z);
                write_vec3(&mut hasher, settling.velocity);
                hasher.write(&[u8::from(settling.wet)]);
            }
        }
        self.flow_field.hash_state(&mut hasher);
        // Nothing is written without storms, so checksums from before they existed still hold.
        if !self.storms.is_empty() {
            hasher.write(&[3]);
            hasher.write(&(self.storms.len() as u64).to_le_bytes());
            for storm in &self.storms {
                storm.hash_state(&mut hasher);
            }
        }
        // Nothing is written without formations, so checksums from before they existed still hold.
        if !self.formations.is_empty() {
            hasher.write(&(self.formations.len() as u64).to_le_bytes());
            for (route, travel) in &self.formations {
                hasher.write(&route.to_le_bytes());
                travel.hash_state(&mut hasher);
            }
        }
        hasher.finish()
    }

    fn hash_unit(&self, entity: hecs::Entity, hasher: &mut impl Hasher) {
        let mut query = self
            .ecs
            .query_one::<(&Position, &Velocity, &UnitStats, &Health, &Combat, &Order)>(entity)
            .expect("unit list only holds live units");
        let (position, velocity, stats, health, combat, order) = query.get().expect("units have every component");
        write_vec3(hasher, position.0);
        write_vec3(hasher, velocity.0);
        write_fp(hasher, stats.max_speed);
        write_fp(hasher, stats.radius);
        hasher.write(&[stats.team as u8, stats.move_class as u8, u8::from(stats.is_structure)]);
        // Its owner, only when it is not its team's own player, as every unit is in a 1v1, so
        // that checksums from before there were players hold.
        if stats.owner.index() != stats.team.index() {
            hasher.write(&[0xA7, stats.owner.0]);
        }
        write_fp(hasher, stats.vision);
        hasher.write(&stats.phase.to_le_bytes());
        write_fp(hasher, health.current);
        write_fp(hasher, health.max);
        write_fp(hasher, combat.range);
        hasher.write(&combat.reload_ticks.to_le_bytes());
        hasher.write(&combat.ticks_until_ready.to_le_bytes());
        write_fp(hasher, combat.projectile_speed);
        write_fp(hasher, combat.projectile_damage);
        write_fp(hasher, combat.projectile_splash);
        hasher.write(&combat.target.map_or(u32::MAX, |target| target.0).to_le_bytes());
        hasher.write(&combat.forced_target.map_or(u32::MAX, |target| target.0).to_le_bytes());
        // Written only while chasing, so that checksums from before chases still hold.
        if combat.chasing {
            hasher.write(&[3]);
        }
        for held in combat.blocked.0 {
            let (blocked, blocked_until) = held.map_or((u32::MAX, 0), |(target, until)| (target.0, until));
            hasher.write(&blocked.to_le_bytes());
            hasher.write(&blocked_until.to_le_bytes());
        }
        // Nothing is written without a ground attack, so checksums from before it existed still hold.
        if let Some(spot) = combat.ground_target {
            hasher.write(&[2]);
            write_fp(hasher, spot.x);
            write_fp(hasher, spot.y);
        }
        hasher.write(&[u8::from(combat.enabled), order.kind as u8, u8::from(combat.line_blocked)]);
        if let Some((closest, since)) = combat.closing {
            hasher.write(&closest[0].to_le_bytes());
            hasher.write(&closest[1].to_le_bytes());
            hasher.write(&since.to_le_bytes());
        }
        hasher.write(&order.route.to_le_bytes());
        if let Some(slot) = order.slot {
            write_fp(hasher, slot.x);
            write_fp(hasher, slot.y);
        }
        hasher.write(&order.slot_ticks.to_le_bytes());
        hasher.write(&[u8::from(order.direct), u8::from(order.settles)]);
        // Nothing without a facing, so that checksums from before it still hold.
        if let Some(face) = order.face {
            hasher.write(&[4]);
            write_fp(hasher, face.x);
            write_fp(hasher, face.y);
        }
        drop(query);
        self.hash_unit_extras(entity, hasher);
    }

    fn hash_projectile(&self, entity: hecs::Entity, hasher: &mut impl Hasher) {
        let mut query = self
            .ecs
            .query_one::<(&Position, &Projectile, Option<&Discharged>)>(entity)
            .expect("projectile list only holds live projectiles");
        let (position, projectile, discharged) = query.get().expect("projectiles have every component");
        if let Some(discharged) = discharged {
            hasher.write(&[1]);
            write_fp(hasher, discharged.def.structure_damage);
        }

        write_vec3(hasher, position.0);
        write_vec3(hasher, projectile.velocity);
        write_fp(hasher, projectile.damage);
        hasher.write(&projectile.source.0.to_le_bytes());
        hasher.write(&[projectile.source_team as u8]);
        hasher.write(&projectile.lifetime_ticks.to_le_bytes());
        write_fp(hasher, projectile.splash_radius);
        hasher.write(&projectile.allied_safe_ticks.to_le_bytes());
        drop(query);
        if let Ok(homing) = self.ecs.get::<&Homing>(entity) {
            hasher.write(&[3]);
            hasher.write(&homing.target.0.to_le_bytes());
            write_fp(hasher, homing.speed);
            if homing.underwater {
                hasher.write(&[1]);
                write_fp(hasher, homing.top_speed);
                if let Some(lure) = homing.lure {
                    hasher.write(&[2]);
                    write_fp(hasher, lure.x);
                    write_fp(hasher, lure.y);
                    write_fp(hasher, lure.z);
                }
            }
        }
        if self.ecs.get::<&Falling>(entity).is_ok() {
            hasher.write(&[4]);
        }
        if let Ok(lobbed) = self.ecs.get::<&super::super::components::Lobbed>(entity) {
            hasher.write(&[6]);
            write_fp(hasher, lobbed.0);
        }
        if self.ecs.get::<&super::super::components::Piercing>(entity).is_ok() {
            hasher.write(&[8]);
        }
        if let Ok(stunning) = self.ecs.get::<&Stunning>(entity) {
            hasher.write(&[5]);
            hasher.write(&stunning.0.to_le_bytes());
        }
        if let Ok(flight) = self.ecs.get::<&super::super::components::NuclearFlight>(entity) {
            hasher.write(&[7]);
            write_fp(hasher, flight.travelled);
            write_fp(hasher, flight.apex);
            write_fp(hasher, flight.turn);
            write_vec3(hasher, flight.start);
            write_vec3(hasher, flight.target);
        }
        // Last, so that nothing is written for a shell.
        if let Ok(missile) = self.ecs.get::<&Missile>(entity) {
            hasher.write(&[2, u8::from(missile.strategic)]);
            write_fp(hasher, missile.target.x);
            write_fp(hasher, missile.target.y);
            write_fp(hasher, missile.speed);
            write_fp(hasher, missile.cruise_height);
            if missile.inner_radius > Fp::ZERO {
                write_fp(hasher, missile.inner_radius);
                write_fp(hasher, missile.inner_damage);
            }
        }
    }
}

fn write_fp(hasher: &mut impl Hasher, value: Fp) {
    hasher.write(&value.to_bits().to_le_bytes());
}

fn write_vec3(hasher: &mut impl Hasher, value: Vec3Fp) {
    write_fp(hasher, value.x);
    write_fp(hasher, value.y);
    write_fp(hasher, value.z);
}
