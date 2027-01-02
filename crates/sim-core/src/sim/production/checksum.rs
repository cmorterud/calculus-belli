//! The parts only some units have, in the match's checksum (`SimWorld::compute_checksum`).

use super::*;

impl SimWorld {
    /// Hashes the parts only some units have. A tag byte keeps "absent" distinct from zero.
    pub(in crate::sim) fn hash_unit_extras(&self, entity: hecs::Entity, hasher: &mut impl Hasher) {
        if let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity) {
            hasher.write(&[1]);
            hasher.write(&blueprint.0 .0.to_le_bytes());
        }
        if let Ok(construction) = self.ecs.get::<&Construction>(entity) {
            hasher.write(&[2]);
            hasher.write(&construction.progress.to_bits().to_le_bytes());
        }
        if let Ok(footprint) = self.ecs.get::<&Footprint>(entity) {
            hasher.write(&[3]);
            for value in [footprint.cell_x, footprint.cell_y, footprint.size] {
                hasher.write(&value.to_le_bytes());
            }
        }
        if let Ok(adjacency) = self.ecs.get::<&Adjacency>(entity) {
            hasher.write(&[4]);
            for value in [adjacency.mass_output_bonus, adjacency.energy_output_bonus, adjacency.energy_cost_discount, adjacency.mass_cost_discount, adjacency.upkeep_discount] {
                hasher.write(&value.to_le_bytes());
            }
            // Only for structures that have them, so that checksums from before artillery still hold.
            if adjacency.weapon_energy_discount != 0 || adjacency.reload_discount != 0 {
                hasher.write(&[1]);
                hasher.write(&adjacency.weapon_energy_discount.to_le_bytes());
                hasher.write(&adjacency.reload_discount.to_le_bytes());
            }
        }
        if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
            hasher.write(&[5]);
            hasher.write(&builder.power.to_bits().to_le_bytes());
            hasher.write(&builder.range.to_bits().to_le_bytes());
            // Only for builders with arms to reach out, so that checksums without engineers hold.
            if builder.arm_ticks > 0 {
                hasher.write(&[builder.arms]);
            }
            if let Some((target, post)) = builder.post {
                hasher.write(&target.0.to_le_bytes());
                hasher.write(&post.x.to_bits().to_le_bytes());
                hasher.write(&post.y.to_bits().to_le_bytes());
            }
            if !builder.cut_off.is_empty() {
                hasher.write(&[42]);
                for wreck in &builder.cut_off {
                    hasher.write(&wreck.0.to_le_bytes());
                }
            }
            for task in &builder.tasks {
                let (kind, first, second, third, fourth) = match *task {
                    BuildTask::Build { blueprint, cell_x, cell_y, site } => {
                        (0u8, u32::from(blueprint.0), cell_x, cell_y, site.map_or(u32::MAX, |site| site.0))
                    }
                    BuildTask::Assist { target } => (1, target.0, 0, 0, 0),
                    BuildTask::Reclaim { target } => (2, target.0, 0, 0, 0),
                    BuildTask::Repair { target } => (3, target.0, 0, 0, 0),
                    BuildTask::Capture { target } => (5, target.0, 0, 0, 0),
                    BuildTask::Finish { target, job } => {
                        let (stage, progress) = match job {
                            FinishJob::Unseen => (0, 0),
                            FinishJob::Work => (1, 0),
                            FinishJob::Item { progress } => (2, progress),
                        };
                        (6, target.0, stage, progress as u32, (progress >> 32) as u32)
                    }
                    BuildTask::Walk { order, started } => {
                        hash_slot(hasher, order.slot);
                        (4, order.route, u32::from(started), order.slot_ticks, order.kind as u32)
                    }
                };
                hasher.write(&[kind]);
                for value in [first, second, third, fourth] {
                    hasher.write(&value.to_le_bytes());
                }
            }
        }
        if let Ok(factory) = self.ecs.get::<&Factory>(entity) {
            hasher.write(&[6, u8::from(factory.repeat)]);
            hasher.write(&factory.power.to_bits().to_le_bytes());
            hasher.write(&factory.progress.to_bits().to_le_bytes());
            for item in &factory.queue {
                hasher.write(&item.0.to_le_bytes());
            }
            if let Some(rally) = factory.rally {
                hasher.write(&rally.x.to_bits().to_le_bytes());
                hasher.write(&rally.y.to_bits().to_le_bytes());
            }
            if let Some(ferry) = factory.ferry {
                hasher.write(&[9]);
                hasher.write(&ferry.0.to_le_bytes());
            }
            hash_rally_route(&factory.rally_route, hasher);
            if let Some(helped) = factory.assisting {
                hasher.write(&[7]);
                hasher.write(&helped.0.to_le_bytes());
            }
        }
        if let Ok(queue) = self.ecs.get::<&MissileQueue>(entity) {
            hasher.write(&[41, u8::from(queue.repeat)]);
            hasher.write(&queue.power.to_bits().to_le_bytes());
            hasher.write(&queue.missile.0.to_le_bytes());
            hasher.write(&queue.ordered.to_le_bytes());
            hasher.write(&queue.progress.to_bits().to_le_bytes());
        }
        if let Ok(salvaged) = self.ecs.get::<&super::super::components::Salvaged>(entity) {
            hasher.write(&[43]);
            hasher.write(&salvaged.left.to_bits().to_le_bytes());
        }
        if self.ecs.get::<&Paused>(entity).is_ok() {
            hasher.write(&[11]);
        }
        if let Ok(weapon) = self.ecs.get::<&DischargeWeapon>(entity) {
            hasher.write(&[12]);
            hasher.write(&weapon.ticks_until_ready.to_le_bytes());
        }
        if let Ok(order) = self.ecs.get::<&DischargeOrder>(entity) {
            hasher.write(&[13]);
            hasher.write(&order.target.0.to_le_bytes());
        }
        if let Ok(damage) = self.ecs.get::<&super::super::components::VetDamage>(entity) {
            hasher.write(&[40]);
            hasher.write(&damage.total.to_bits().to_le_bytes());
            for (attacker, dealt) in &damage.by {
                hasher.write(&attacker.0.to_le_bytes());
                hasher.write(&dealt.to_bits().to_le_bytes());
            }
        }
        if let Ok(veterancy) = self.ecs.get::<&Veterancy>(entity) {
            hasher.write(&[14, veterancy.rank]);
            hasher.write(&veterancy.experience.to_bits().to_le_bytes());
        }
        if let Ok(turret) = self.ecs.get::<&Turret>(entity) {
            hasher.write(&[10]);
            hasher.write(&turret.facing.x.to_bits().to_le_bytes());
            hasher.write(&turret.facing.y.to_bits().to_le_bytes());
            hasher.write(&turret.elevation.x.to_bits().to_le_bytes());
            hasher.write(&turret.elevation.y.to_bits().to_le_bytes());
        }
        if let Ok(turning) = self.ecs.get::<&Turning>(entity) {
            hasher.write(&[9]);
            hasher.write(&turning.facing.x.to_bits().to_le_bytes());
            hasher.write(&turning.facing.y.to_bits().to_le_bytes());
        }
        if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
            hasher.write(&[8]);
            for order in &queue.0 {
                hasher.write(&[order.kind as u8]);
                hasher.write(&order.route.to_le_bytes());
                hasher.write(&order.slot_ticks.to_le_bytes());
                hasher.write(&[u8::from(order.settles)]);
                hash_slot(hasher, order.slot);
                // Nothing without a facing, so that checksums from before it still hold.
                if let Some(face) = order.face {
                    hasher.write(&[1]);
                    hash_slot(hasher, Some(face));
                }
            }
        }
        if let Ok(intel) = self.ecs.get::<&Intel>(entity) {
            hasher.write(&[19, u8::from(intel.running), u8::from(intel.cloak_on), u8::from(intel.cloaked)]);
            if intel.stealthed || intel.jamming {
                hasher.write(&[1, u8::from(intel.jamming)]);
            }
        }
        self.hash_enhancement_state(entity, hasher);
        if let Ok(capture) = self.ecs.get::<&BeingCaptured>(entity) {
            hasher.write(&[24]);
            hasher.write(&capture.progress.to_bits().to_le_bytes());
        }
        if let Ok(flight) = self.ecs.get::<&Flight>(entity) {
            hasher.write(&[25, u8::from(flight.breaking_off), u8::from(flight.docked), flight.pad, flight.size, u8::from(flight.hovers)]);
            for value in [flight.elevation, flight.altitude, flight.speed] {
                hasher.write(&value.to_bits().to_le_bytes());
            }
            for value in [flight.fuel, flight.max_fuel, flight.refit.map_or(u32::MAX, |staging| staging.0), flight.hovering_since, flight.waiting_since] {
                hasher.write(&value.to_le_bytes());
            }
            hasher.write(&flight.break_off.to_bits().to_le_bytes());
            hasher.write(&flight.dive.to_bits().to_le_bytes());
            hasher.write(&flight.breaking_off_ticks.to_le_bytes());
            if let Some(spot) = flight.spot {
                hasher.write(&[26]);
                for value in [spot.x, spot.y] {
                    hasher.write(&value.to_bits().to_le_bytes());
                }
            }
            if let Some(landing) = flight.move_landing {
                hasher.write(&[landing as u8]);
            }
        }
        if let Ok(anti_air) = self.ecs.get::<&AntiAir>(entity) {
            hasher.write(&[26, u8::from(anti_air.also_ground)]);
        }
        if self.ecs.get::<&BombBay>(entity).is_ok() {
            hasher.write(&[27]);
        }
        if let Ok(torpedo) = self.ecs.get::<&super::super::components::Torpedo>(entity) {
            hasher.write(&[30]);
            // Only for a submarine hunter's, so that checksums from before them hold.
            if torpedo.submarines_only {
                hasher.write(&[1]);
            }
        }
        if let Ok(extras) = self.ecs.get::<&super::super::components::ExtraWeapons>(entity) {
            hasher.write(&[29]);
            for weapon in &extras.0 {
                hasher.write(&weapon.ticks_until_ready.to_le_bytes());
                hasher.write(&weapon.target.map_or(u32::MAX, |target| target.0).to_le_bytes());
                // Only for a weapon that fires volleys, so that checksums from before them hold.
                if let Some(salvo) = weapon.salvo {
                    hasher.write(&[1]);
                    hasher.write(&salvo.fired.to_le_bytes());
                    hasher.write(&salvo.next_volley.to_le_bytes());
                }
                // Only while one is passed over, so that checksums from before it hold.
                for (target, until) in weapon.blocked.0.into_iter().flatten() {
                    hasher.write(&[2]);
                    hasher.write(&target.0.to_le_bytes());
                    hasher.write(&until.to_le_bytes());
                }
                if let Some(turret) = weapon.turret {
                    hasher.write(&turret.facing.x.to_bits().to_le_bytes());
                    hasher.write(&turret.facing.y.to_bits().to_le_bytes());
                    hasher.write(&turret.elevation.x.to_bits().to_le_bytes());
                    hasher.write(&turret.elevation.y.to_bits().to_le_bytes());
                }
            }
        }
        if let Ok(salvo) = self.ecs.get::<&super::super::components::Salvo>(entity) {
            hasher.write(&[66]);
            hasher.write(&salvo.fired.to_le_bytes());
            hasher.write(&salvo.next_volley.to_le_bytes());
        }
        if let Ok(artillery) = self.ecs.get::<&super::super::components::Artillery>(entity) {
            hasher.write(&[28]);
            hasher.write(&artillery.min_range.to_bits().to_le_bytes());
            hasher.write(&artillery.spread.to_bits().to_le_bytes());
            hasher.write(&artillery.energy_per_shot.to_bits().to_le_bytes());
            if artillery.pierces_shields {
                hasher.write(&[1]);
            }
            for ring in artillery.rings.iter() {
                hasher.write(&[2]);
                hasher.write(&ring.radius.to_bits().to_le_bytes());
                hasher.write(&ring.shells.to_le_bytes());
            }
        }
        if let Ok(setup) = self.ecs.get::<&super::super::components::Setup>(entity) {
            hasher.write(&[65]);
            hasher.write(&setup.remaining.to_le_bytes());
        }
        if let Ok(upgrading) = self.ecs.get::<&Upgrading>(entity) {
            hasher.write(&[18]);
            hasher.write(&upgrading.into.0.to_le_bytes());
            hasher.write(&upgrading.progress.to_bits().to_le_bytes());
        }
        if let Ok(launcher) = self.ecs.get::<&Launcher>(entity) {
            hasher.write(&[16, u8::from(launcher.strategic)]);
            hasher.write(&launcher.cruise_height.to_bits().to_le_bytes());
            hasher.write(&launcher.stock.to_le_bytes());
            if launcher.inner_radius > Fp::ZERO {
                hasher.write(&launcher.inner_radius.to_bits().to_le_bytes());
                hasher.write(&launcher.inner_damage.to_bits().to_le_bytes());
            }
            if launcher.automatic {
                hasher.write(&[1]);
            }
        }
        if let Ok(defense) = self.ecs.get::<&MissileDefense>(entity) {
            hasher.write(&[17, u8::from(defense.strategic)]);
            hasher.write(&defense.range.to_bits().to_le_bytes());
            for value in [defense.reload_ticks, defense.ticks_until_ready[0], defense.stock] {
                hasher.write(&value.to_le_bytes());
            }
            // Further mounts only, so that checksums from before each had its own reload hold.
            for value in &defense.ticks_until_ready[1..usize::from(defense.mounts.max(1))] {
                hasher.write(&value.to_le_bytes());
            }
        }
        if let Ok(defense) = self.ecs.get::<&super::super::components::TorpedoDefense>(entity) {
            hasher.write(&[31]);
            hasher.write(&defense.ticks_until_ready.to_le_bytes());
        }
        if let Ok(shield) = self.ecs.get::<&Shield>(entity) {
            hasher.write(&[15]);
            for value in [shield.radius, shield.height, shield.health, shield.max_health, shield.regen_per_tick] {
                hasher.write(&value.to_bits().to_le_bytes());
            }
            hasher.write(&shield.recharging.to_le_bytes());
            hasher.write(&shield.recharge_ticks.to_le_bytes());
            hasher.write(&shield.upkeep.to_bits().to_le_bytes());
        }
        // §12's status effects and tractor beams, only for the units that have them.
        if let Ok(stunned) = self.ecs.get::<&super::super::components::Stunned>(entity) {
            hasher.write(&[32]);
            hasher.write(&stunned.ticks_left.to_le_bytes());
        }
        if let Ok(held) = self.ecs.get::<&super::super::components::Held>(entity) {
            hasher.write(&[33]);
            hasher.write(&held.by.0.to_le_bytes());
            hasher.write(&held.ticks_left.to_le_bytes());
        }
        if let Ok(beam) = self.ecs.get::<&super::super::components::TractorBeam>(entity) {
            hasher.write(&[34]);
            hasher.write(&beam.crush_ticks.to_le_bytes());
            hasher.write(&beam.holding.map_or(u32::MAX, |id| id.0).to_le_bytes());
        }
        if let Ok(weapon) = self.ecs.get::<&super::super::components::StunWeapon>(entity) {
            hasher.write(&[35]);
            hasher.write(&weapon.0.to_le_bytes());
        }
        if let Ok(transport) = self.ecs.get::<&super::super::components::Transport>(entity) {
            hasher.write(&[62]);
            hasher.write(&(transport.cargo.len() as u64).to_le_bytes());
            for id in &transport.cargo {
                hasher.write(&id.0.to_le_bytes());
            }
            if transport.gathering {
                hasher.write(b"gathering");
            }
            if let Some((point, route)) = transport.unload {
                hasher.write(&point.x.to_bits().to_le_bytes());
                hasher.write(&point.y.to_bits().to_le_bytes());
                hasher.write(&route.to_le_bytes());
            }
        }
        if let Ok(boarding) = self.ecs.get::<&super::super::components::Boarding>(entity) {
            hasher.write(&[63]);
            hasher.write(&boarding.transport.0.to_le_bytes());
            hasher.write(&boarding.route.to_le_bytes());
        }
        if let Ok(carried) = self.ecs.get::<&super::super::components::Carried>(entity) {
            hasher.write(&[64]);
            hasher.write(&carried.transport.0.to_le_bytes());
            hasher.write(&carried.lists.to_le_bytes());
        }
        if let Ok(leaving) = self.ecs.get::<&super::super::components::LeavingFactory>(entity) {
            hasher.write(&[61]);
            hasher.write(&leaving.exit.x.to_bits().to_le_bytes());
            hasher.write(&leaving.exit.y.to_bits().to_le_bytes());
            if let Some(rally) = leaving.rally {
                hasher.write(&rally.x.to_bits().to_le_bytes());
                hasher.write(&rally.y.to_bits().to_le_bytes());
            }
            if let Some(ferry) = leaving.ferry {
                hasher.write(&[62]);
                hasher.write(&ferry.0.to_le_bytes());
            }
            hash_rally_route(&leaving.route, hasher);
        }
        if let Ok(patrol) = self.ecs.get::<&Patrol>(entity) {
            hasher.write(&[7]);
            hasher.write(&patrol.next.to_le_bytes());
            for point in &patrol.points {
                hasher.write(&point.x.to_bits().to_le_bytes());
                hasher.write(&point.y.to_bits().to_le_bytes());
            }
        }
    }
}

fn hash_slot(hasher: &mut impl Hasher, slot: Option<Vec2Fp>) {
    if let Some(slot) = slot {
        hasher.write(&slot.x.to_bits().to_le_bytes());
        hasher.write(&slot.y.to_bits().to_le_bytes());
    }
}

/// A rally's stops, into the checksum. Nothing for one plain move, which is in it already.
fn hash_rally_route(route: &[super::super::components::RallyStop], hasher: &mut impl Hasher) {
    for stop in route {
        hasher.write(&[67, stop.kind as u8]);
        hasher.write(&stop.point.x.to_bits().to_le_bytes());
        hasher.write(&stop.point.y.to_bits().to_le_bytes());
    }
}
