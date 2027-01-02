//! What each team sees and has on its sensors: sight, radar, sonar, deep scan, the structures it
//! remembers, and the blips a player is shown.

use super::*;

/// How often decoy blips move, in ticks.
const DECOY_SHUFFLE_TICKS: u32 = 50;

impl SimWorld {
    /// Updates what each team can see. Units take turns, which spreads out the cost.
    pub fn step_visibility(&mut self) {
        if !self.config.fog_of_war {
            return;
        }
        let tick = self.current_tick;
        self.visibility.set_tick(tick);
        let mut query = self.ecs.query::<&UnitStats>();
        let view = query.view();
        for (index, &(_, entity)) in self.units.iter().enumerate() {
            let stats = view.get(entity).expect("unit list only holds live units");
            // Everyone looks on the first ticks, so that a new match starts with sight.
            if tick >= VISION_REFRESH_TICKS && !stats.phase.wrapping_add(tick).is_multiple_of(VISION_REFRESH_TICKS) {
                continue;
            }
            let entry = self.spatial_grid.entry(index);
            self.visibility.stamp_disc(stats.team, entry.x, entry.y, stats.vision);
        }
        drop(query);
        // Submarines must be hidden even from a team with no sensors at all.
        if !self.intel.is_empty() || !self.submarines.is_empty() || !self.seabed_walkers.is_empty() {
            self.step_sensors(tick);
        } else if self.detected.iter().chain(&self.concealed).any(|list| !list.is_empty()) {
            // The last sensor is gone: what it had on radar is no longer on it. Left as it was, a
            // dead scout's contacts stayed on the map, and could be fired at, all match.
            self.detected = [Vec::new(), Vec::new()];
            self.concealed = [Vec::new(), Vec::new()];
        }
        self.step_structure_memory();
    }

    /// Each team notes the enemy structures it sees, as they are now, and those it first finds on
    /// radar, as unknown structures where they stand; and forgets those it sees are gone.
    fn step_structure_memory(&mut self) {
        let mut query = self.ecs.query::<(&Position, &UnitStats, &Health, Option<&Blueprinted>, Option<&Construction>, Option<&Turning>, Option<&Turret>)>();
        let view = query.view();
        let permille = |done: i64, of: i64| (done * 1000 / of.max(1)).clamp(0, 1000) as u16;
        // The remembered structures each team has just seen are gone, and where they stood.
        let mut forgotten: Vec<(Team, Vec2Fp)> = Vec::new();
        for viewer in [Team::Blue, Team::Red] {
            let enemy = viewer.enemy();
            let (concealed, detected) = (&self.concealed[viewer.index()], &self.detected[viewer.index()]);
            let known = &mut self.known_structures[viewer.index()];
            let mut standing: Vec<SimId> = Vec::new();
            for &(id, entity) in &self.units {
                let (position, stats, health, blueprint, construction, turning, turret) = view.get(entity).expect("unit list only holds live units");
                if !stats.is_structure || stats.team != enemy {
                    continue;
                }
                standing.push(id);
                let (x, y, z) = (position.0.x.to_bits(), position.0.y.to_bits(), position.0.z.to_bits());
                let hidden = concealed.binary_search(&id).is_ok();
                let seen = !hidden && self.visibility.is_visible(viewer, x, y);
                let on_radar = !hidden && detected.binary_search(&id).is_ok();
                let found = known.binary_search_by_key(&id, |record| record.id);
                if !seen && (found.is_ok() || !on_radar) {
                    continue;
                }
                let record = KnownStructure {
                    id,
                    blueprint: seen.then(|| blueprint.map_or(u16::MAX, |blueprint| blueprint.0 .0)),
                    x,
                    y,
                    z,
                    radius: stats.radius.to_bits(),
                    health_permille: if seen { permille(i64::from(health.current.to_bits()), i64::from(health.max.to_bits())) } else { 1000 },
                    built_permille: if seen { construction.map_or(1000, |construction| permille(construction.progress.to_bits(), Res::ONE.to_bits())) } else { 1000 },
                    facing: turning.filter(|_| seen).map_or([0, 0], |turning| [turning.facing.x.to_bits(), turning.facing.y.to_bits()]),
                    aim: turret.filter(|_| seen).map_or([0, 0], |turret| [turret.facing.x.to_bits(), turret.facing.y.to_bits()]),
                    gone: false,
                };
                match found {
                    Ok(index) => known[index] = record,
                    Err(index) => known.insert(index, record),
                }
            }
            for record in known.iter_mut() {
                record.gone = standing.binary_search(&record.id).is_err();
            }
            let visibility = &self.visibility;
            for record in known.iter().filter(|record| record.gone && visibility.is_visible(viewer, record.x, record.y)) {
                forgotten.push((viewer, Vec2Fp::new(Fp::from_bits(record.x), Fp::from_bits(record.y))));
            }
            known.retain(|record| !(record.gone && visibility.is_visible(viewer, record.x, record.y)));
        }
        drop(query);
        if !forgotten.is_empty() {
            self.drop_attacks_on_forgotten(&forgotten);
        }
    }

    /// An attack on a remembered structure is a fire order at where it stood (`command_attack`).
    /// Once its team sees the structure is gone, there is nothing there to fire at, and those
    /// units drop the order and go on to the next in their queue, rather than shelling an empty
    /// spot, or waiting on a shore near it, for good.
    fn drop_attacks_on_forgotten(&mut self, forgotten: &[(Team, Vec2Fp)]) {
        let mut dropped = Vec::new();
        for &(id, entity) in &self.units {
            let Ok(stats) = self.ecs.get::<&UnitStats>(entity) else {
                continue;
            };
            let team = stats.team;
            drop(stats);
            let Ok(mut combat) = self.ecs.get::<&mut Combat>(entity) else {
                continue;
            };
            if combat.ground_target.is_some_and(|point| forgotten.contains(&(team, point))) {
                combat.ground_target = None;
                dropped.push(id);
            }
        }
        for id in dropped {
            let attacking = self.find_unit(id).is_some_and(|(_, entity)| self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Attack));
            if attacking {
                self.set_order(id, Order::IDLE);
            }
        }
    }

    /// Radar and deep scan arrays take their turns with sight, and cloaks are worked out every tick.
    /// A cloaked unit is hidden from a team unless that team has deep scan on it, or a unit of its
    /// own within `CLOAK_REVEAL_UNITS`.
    fn step_sensors(&mut self, tick: u32) {
        for index in 0..self.intel.len() {
            let (id, entity) = self.intel[index];
            let phase = self.ecs.get::<&UnitStats>(entity).map_or(0, |stats| stats.phase);
            if tick >= VISION_REFRESH_TICKS && !phase.wrapping_add(tick).is_multiple_of(VISION_REFRESH_TICKS) {
                continue;
            }
            let running = self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.running) && self.ecs.get::<&Construction>(entity).is_err();
            if !running || self.is_disabled(id) {
                continue;
            }
            let (radar, deep_scan) = self.sensor_ranges(entity);
            let sonar = self.ecs.get::<&Blueprinted>(entity).map_or(Fp::ZERO, |unit| self.blueprints.get(unit.0).sonar);
            let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
            let at = self.ecs.get::<&Position>(entity).expect("units have positions").0;
            for (sense, range) in [(Sense::Radar, radar), (Sense::DeepScan, deep_scan), (Sense::Sonar, sonar)] {
                if range > Fp::ZERO {
                    self.visibility.stamp(sense, team, at.x.to_bits(), at.y.to_bits(), range);
                }
            }
        }
        let mut concealed = [Vec::new(), Vec::new()];
        let reach = i64::from(fp_int(CLOAK_REVEAL_UNITS).to_bits());
        for &(id, entity) in &self.intel {
            if !self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.cloaked) {
                continue;
            }
            let enemy = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team.enemy();
            let at = self.ecs.get::<&Position>(entity).expect("units have positions").0;
            let (x, y) = (at.x.to_bits(), at.y.to_bits());
            let mut revealed = self.visibility.senses(Sense::DeepScan, enemy, x, y);
            if !revealed {
                let mut near = |other: &super::super::spatial::GridEntry| {
                    let (dx, dy) = (i64::from(other.x - x), i64::from(other.y - y));
                    revealed |= dx * dx + dy * dy <= reach * reach;
                };
                self.spatial_grid.for_each_candidate(Some(enemy), Layer::Mobile, x, y, reach as i32, &mut near);
                self.spatial_grid.for_each_candidate(Some(enemy), Layer::Structure, x, y, reach as i32 + self.max_structure_radius, &mut near);
            }
            if !revealed {
                concealed[enemy.index()].push(id);
            }
        }
        // A submerged submarine, or seabed walker under the water, is hidden from sight and
        // radar, and only sonar finds it.
        for &(id, entity) in self.submarines.iter().chain(&self.seabed_walkers) {
            let stats = *self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            let enemy = stats.team.enemy();
            let at = self.ecs.get::<&Position>(entity).expect("units have positions").0;
            let submerged = (stats.move_class == MoveClass::Submarine && self.surfaced.binary_search(&id).is_err()) || (stats.move_class != MoveClass::Submarine && under_the_sea(&stats, at.z, self.terrain.water_level()));
            if submerged && !self.visibility.senses(Sense::Sonar, enemy, at.x.to_bits(), at.y.to_bits()) {
                concealed[enemy.index()].push(id);
            }
        }
        if !self.submarines.is_empty() || !self.seabed_walkers.is_empty() {
            for list in &mut concealed {
                list.sort_unstable();
                list.dedup();
            }
        }
        self.concealed = concealed;
        self.detected = [self.radar_contacts(Team::Blue), self.radar_contacts(Team::Red)];
    }
    /// The enemy units `viewer` has on radar or deep scan, or, under the water, on sonar, and
    /// that no stealth field, suppression, or cloak hides from it unless deep scan strips them,
    /// in `SimId` order: whether or not it can see them too. Its units can fire at them all.
    pub fn radar_contacts(&self, viewer: Team) -> Vec<SimId> {
        let visibility = &self.visibility;
        if !self.config.fog_of_war || (!visibility.has_any(Sense::Radar, viewer) && !visibility.has_any(Sense::DeepScan, viewer) && !visibility.has_any(Sense::Sonar, viewer)) {
            return Vec::new();
        }
        let enemy = viewer.enemy();
        let on_radar = |x: i32, y: i32| visibility.senses(Sense::Radar, viewer, x, y) || visibility.senses(Sense::DeepScan, viewer, x, y);
        // The enemy's working stealth fields.
        let mut fields: Vec<(i32, i32, i64)> = Vec::new();
        for &(_, entity) in &self.intel {
            let running = self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.running) && self.ecs.get::<&Construction>(entity).is_err();
            if !running || self.ecs.get::<&UnitStats>(entity).map_or(true, |stats| stats.team != enemy) {
                continue;
            }
            let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("intel units have blueprints").0);
            if unit.stealth_field > Fp::ZERO {
                let at = self.ecs.get::<&Position>(entity).expect("units have positions").0;
                fields.push((at.x.to_bits(), at.y.to_bits(), i64::from(unit.stealth_field.to_bits())));
            }
        }
        let mut contacts = Vec::new();
        for &(id, entity) in &self.units {
            let Ok(stats) = self.ecs.get::<&UnitStats>(entity) else {
                continue;
            };
            if stats.team != enemy || self.concealed[viewer.index()].binary_search(&id).is_ok() {
                continue;
            }
            let at = self.ecs.get::<&Position>(entity).expect("units have positions").0;
            let (x, y) = (at.x.to_bits(), at.y.to_bits());
            // Radar does not reach under the water: a submarine shows only where sonar finds it.
            let submerged = (stats.move_class == MoveClass::Submarine && self.surfaced.binary_search(&id).is_err())
                || (stats.move_class == MoveClass::Seabed && under_the_sea(&stats, at.z, self.terrain.water_level()));
            let sensed = if submerged { visibility.senses(Sense::Sonar, viewer, x, y) } else { on_radar(x, y) };
            if !sensed {
                continue;
            }
            if !visibility.senses(Sense::DeepScan, viewer, x, y) {
                let stealthed = fields.iter().any(|&(fx, fy, radius)| {
                    let (dx, dy) = (i64::from(x - fx), i64::from(y - fy));
                    dx * dx + dy * dy <= radius * radius
                });
                let cloaked = self.intel.binary_search_by_key(&id, |unit| unit.0).is_ok() && self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.cloaked || intel.stealthed);
                if stealthed || cloaked {
                    continue;
                }
            }
            contacts.push(id);
        }
        contacts
    }

    /// The enemy contacts `viewer` has on radar that it cannot see, as raw `Fp` positions with
    /// what each is, real and decoy alike: a real one names its unit; a decoy names none, which
    /// only the interface knows, and shows like any other.
    pub fn contacts_for(&self, viewer: Team) -> Vec<ContactView> {
        let visibility = &self.visibility;
        let mut contacts: Vec<ContactView> = Vec::new();
        for &id in &self.detected[viewer.index()] {
            let Some((index, entity)) = self.units.binary_search_by_key(&id, |unit| unit.0).ok().map(|index| (index, self.units[index].1)) else {
                continue;
            };
            let entry = self.spatial_grid.entry(index);
            if entry.id != id || visibility.is_visible(viewer, entry.x, entry.y) {
                continue;
            }
            // A structure the viewer has identified shows as it was last seen, not as a blip.
            let known = &self.known_structures[viewer.index()];
            if entry.is_structure && known.binary_search_by_key(&id, |record| record.id).is_ok_and(|index| known[index].blueprint.is_some()) {
                continue;
            }
            let _ = entity;
            contacts.push(ContactView { unit: Some(id), x: entry.x, y: entry.y, z: entry.z, is_air: entry.is_air, is_naval: entry.is_naval, is_sub: entry.is_sub, is_structure: entry.is_structure });
        }
        // Structures found only on radar stay where they were found, unidentified, once off it.
        // One gone since names no unit, as a decoy does: an attack on it finds nothing.
        for record in &self.known_structures[viewer.index()] {
            let on_radar_now = contacts.iter().any(|contact| contact.unit == Some(record.id));
            if record.blueprint.is_some() || on_radar_now || visibility.is_visible(viewer, record.x, record.y) {
                continue;
            }
            let unit = (!record.gone).then_some(record.id);
            // Only what is built on the water stands where the ground is under it.
            let is_naval = self.terrain.under_water(Vec2Fp::new(Fp::from_bits(record.x), Fp::from_bits(record.y)));
            contacts.push(ContactView { unit, x: record.x, y: record.y, z: record.z, is_air: false, is_naval, is_sub: false, is_structure: true });
        }
        // Decoys from the enemy's working jammers.
        let enemy = viewer.enemy();
        let on_radar = |x: i32, y: i32| visibility.senses(Sense::Radar, viewer, x, y) || visibility.senses(Sense::DeepScan, viewer, x, y);
        let mut jammers: Vec<(SimId, i32, i32, i32, u32)> = Vec::new();
        for &(id, entity) in &self.intel {
            let running = self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.running) && self.ecs.get::<&Construction>(entity).is_err();
            if !running || self.ecs.get::<&UnitStats>(entity).map_or(true, |stats| stats.team != enemy) {
                continue;
            }
            let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("intel units have blueprints").0);
            let at = self.ecs.get::<&Position>(entity).expect("units have positions").0;
            if let Some(jammer) = unit.jammer {
                jammers.push((id, at.x.to_bits(), at.y.to_bits(), jammer.radius.to_num::<i32>(), jammer.decoys));
            }
            // A jammer enhancement, while it is paid for.
            if self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.jamming) {
                if let Some(jammer) = self.enhancement_effects(entity).jammer {
                    jammers.push((id, at.x.to_bits(), at.y.to_bits(), jammer.radius.to_num::<i32>(), jammer.decoys));
                }
            }
        }
        let period = self.current_tick / DECOY_SHUFFLE_TICKS;
        for (id, jx, jy, radius, decoys) in jammers {
            for decoy in 0..decoys {
                let spot = decoy_spot(id, period, decoy, radius);
                let (x, y) = (jx + (spot.0 << FP_FRAC_BITS), jy + (spot.1 << FP_FRAC_BITS));
                let point = Vec2Fp::new(Fp::from_bits(x), Fp::from_bits(y));
                if !self.terrain.in_bounds(point) || !on_radar(x, y) || visibility.senses(Sense::DeepScan, viewer, x, y) || visibility.is_visible(viewer, x, y) {
                    continue;
                }
                let z = (self.terrain.height_at(point) + fp_int(8)).to_bits();
                contacts.push(ContactView { unit: None, x, y, z, is_air: false, is_naval: false, is_sub: false, is_structure: false });
            }
        }
        contacts
    }

    /// The radar contacts `viewer` cannot see, as raw `Fp` positions, real and decoy alike.
    pub fn blips_for(&self, viewer: Team) -> Vec<[i32; 3]> {
        self.contacts_for(viewer).into_iter().map(|contact| [contact.x, contact.y, contact.z]).collect()
    }
}

/// Where a jammer's decoy is for a while, as whole units from the jammer, within its radius.
/// From a hash, not the simulation's random numbers, which drawing them must never use up.
pub fn decoy_spot(jammer: SimId, period: u32, decoy: u32, radius: i32) -> (i32, i32) {
    let mut value = (u64::from(jammer.0) << 40) ^ (u64::from(period) << 8) ^ u64::from(decoy);
    // SplitMix64.
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    let span = (2 * radius + 1).max(1) as u64;
    let (mut dx, mut dy) = ((value % span) as i32 - radius, ((value >> 32) % span) as i32 - radius);
    // Pulled in from the corners, so that every decoy is within the radius.
    while i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy) > i64::from(radius) * i64::from(radius) {
        (dx, dy) = (dx / 2, dy / 2);
    }
    (dx, dy)
}
