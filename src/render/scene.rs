//! Everything drawn in the world for one frame, made from the last two snapshots: units,
//! shells, explosions and smoke, builders' beams, walls, deposits, wrecks and scenery, and
//! shield domes. The game and the polish views (`--polish`) both draw through here, so that a
//! picture taken for review shows exactly what a player sees. The interface, placement ghosts,
//! and order trails are the game's own and are drawn on top by it.

use std::sync::Arc;

use super::camera::HeightField;
use super::domes::Domes;
use super::effects::Effects;
use super::flora::Flora;
use super::grading::GradedGround;
use super::instances::{self, InstanceBatches, Motion, UnitLook};
use super::links::{self, WorkBeam};
use super::meshes::Shape;
use super::wrecks;
use crate::driver::TICK_DURATION;
use crate::player_colors::Palette;
use crate::sim::components::SimId;
use crate::sim::world::SimSnapshot;

/// Height of each wall segment. Deep enough to reach below the terrain's raised samples.
pub const OBSTACLE_DRAW_HEIGHT: f64 = 18.0;

/// What on the map is drawn every frame and never changes: walls, deposits and vents, and
/// where the water is.
pub struct MapFeatures {
    /// Each wall cell's corner nearest the origin, and the height of its top.
    pub wall_cells: Vec<([f64; 2], f64)>,
    /// Deposits and vents, as terrain cells.
    pub deposits: Vec<(u32, u32)>,
    pub vents: Vec<(u32, u32)>,
    /// The water's height, if the map has any.
    pub water: Option<f64>,
    /// The water's height as the map gives it, even on a dry map, where it lies far below.
    pub water_level: f64,
    pub cell: f64,
    /// What grows on the map, and what its rocks are like.
    pub flora: Flora,
}

/// One frame's own inputs.
pub struct FrameInputs<'a> {
    /// The snapshots before `previous`, one for each tick, that came and went since the last
    /// frame: too short a time to be drawn, but what blew up in them is still seen. Mostly none.
    pub skipped: &'a [Arc<SimSnapshot>],
    pub previous: &'a SimSnapshot,
    pub current: &'a SimSnapshot,
    /// How far from `previous` to `current` the frame is drawn, from 0 to 1.
    pub alpha: f64,
    pub eye: [f64; 3],
    pub selected: &'a [SimId],
    pub palette: &'a Palette,
    /// The snapshot whose adjacency wiring and shield domes are drawn: `current`, unless the
    /// game shows a made-up one for its demonstration screenshots.
    pub shown: &'a SimSnapshot,
    /// Builders' beams and wiring, drawn only up close, where they are not clutter.
    pub beams: Option<Vec<WorkBeam>>,
    /// The clock the beams' pulses move on, in seconds.
    pub beam_time: f64,
    /// The clock the waves move on, in seconds, as the water is drawn with it, so that ships
    /// ride the swell the water shows.
    pub wave_time: f64,
    /// Whether grass, flowers, pebbles and reeds are scattered near the camera: on high quality.
    pub ground_cover: bool,
}

/// Each of the `skipped` snapshots with the one after it, the last with `then`.
pub fn pairs<'a>(skipped: &'a [Arc<SimSnapshot>], then: &'a SimSnapshot) -> impl Iterator<Item = (&'a SimSnapshot, &'a SimSnapshot)> {
    let after = skipped.iter().skip(1).map(|snapshot| &**snapshot).chain(std::iter::once(then));
    skipped.iter().map(|snapshot| &**snapshot).zip(after)
}

/// What a frame drew, for the autotest's report.
pub struct FrameCounts {
    /// Unit parts and shells in flight.
    pub units_and_shells: usize,
}

/// The parts of the world's drawing that carry over from frame to frame: how units are
/// moving (strides, recoil, doors, arms) and the effects still playing out.
pub struct WorldScene {
    pub motion: Motion,
    pub effects: Effects,
    /// Shields' strikes, risings and collapses.
    pub domes: Domes,
    pub looks: Vec<UnitLook>,
    /// The map's ground, and the same graded round finished structures' slabs as the terrain
    /// draws it (grading.rs), for what stands on it: cover, gulls, explosions' scorch.
    ground: GradedGround,
    /// The last snapshot drawn, by its tick, to tell when a replay is wound back.
    tick: u32,
}

impl WorldScene {
    pub fn new(looks: Vec<UnitLook>, ground: &HeightField) -> Self {
        let mut motion = Motion::new();
        // Structures stand level on slopes, on a slab down to the ground.
        motion.set_ground(ground.clone());
        Self { motion, effects: Effects::new(), domes: Domes::default(), looks, ground: GradedGround::new(ground.clone()), tick: 0 }
    }

    /// Adds the world's instances for one frame to `out`, and notes what changed between the
    /// two snapshots, so call it every frame, in order.
    pub fn build(&mut self, frame: &FrameInputs<'_>, map: &MapFeatures, out: &mut InstanceBatches) -> FrameCounts {
        let FrameInputs { previous, current, alpha, eye, .. } = *frame;
        if current.tick < self.tick {
            self.motion.wound_back();
            self.effects.wound_back();
        }
        self.tick = current.tick;
        let (motion, effects, looks) = (&mut self.motion, &mut self.effects, &self.looks);
        // What happened in ticks that no frame drew, each at its own time: a blast is seen as far
        // along as it would be by now.
        for (before, now) in pairs(frame.skipped, previous) {
            motion.time = f64::from(before.tick) * TICK_DURATION.as_secs_f64();
            motion.note_gun_aims(&before.gun_aims, &now.gun_aims);
            motion.note_shots(&before.projectiles, &now.projectiles, &now.landed, &now.units, looks);
            motion.note_beams(&now.landed, &now.units, looks);
            let ground = self.ground.graded();
            effects.note_events(before, now, motion.time, &|x, y| ground.height_at(x, y), map.water, looks);
            self.domes.note(before, now, motion.time);
        }
        motion.time = (f64::from(previous.tick) + alpha) * TICK_DURATION.as_secs_f64();
        motion.wave_time = frame.wave_time;
        motion.water = map.water;
        motion.note_gun_aims(&previous.gun_aims, &current.gun_aims);
        motion.note_shots(&previous.projectiles, &current.projectiles, &current.landed, &current.units, looks);
        motion.note_doors(&previous.silo_doors, &current.silo_doors);
        motion.note_arms(&previous.arms, &current.arms);
        motion.note_beams(&current.landed, &current.units, looks);
        instances::build_unit_instances(&previous.units, &current.units, alpha, eye, frame.selected, looks, &current.work_links, frame.palette, motion, out);
        if !self.ground.update(&out.pads).is_empty() {
            motion.set_graded(self.ground.is_graded().then(|| self.ground.graded().clone()));
        }
        // Explosions, missile trails, and wakes, made from the snapshots alone. The snapshot's
        // events come first, so that a new shell's look, from the weapon that fired it, is
        // known before it is drawn.
        let ground = self.ground.graded();
        effects.note_events(previous, current, motion.time, &|x, y| ground.height_at(x, y), map.water, looks);
        let units = out.total();
        instances::build_projectile_instances(
            &previous.projectiles,
            &current.projectiles,
            &current.landed,
            alpha,
            eye,
            &|projectile| effects.shot(projectile),
            &|projectile| motion.launch_offset(projectile),
            map.water,
            out,
        );
        let counts = FrameCounts { units_and_shells: units + current.projectiles.len() };
        effects.trail(previous, current, alpha, looks, Some(map.water_level), motion.time);
        // Each shot leaving its gun flashes at the muzzle and puffs smoke.
        effects.muzzle(&motion.take_launches(), map.water);
        effects.follow_lasers(motion);
        effects.build(motion.time, eye, out);
        if let Some(beams) = &frame.beams {
            links::build_work_beam_instances(&links::from_tools(beams.clone(), motion), frame.beam_time, eye, out);
            links::build_wiring_instances(&frame.shown.adjacency, &frame.shown.units, frame.beam_time, eye, out);
        }
        let cell = map.cell;
        for &(min, top) in &map.wall_cells {
            let max = [min[0] + cell, min[1] + cell];
            out.push(Shape::Cube, instances::obstacle_instance(min, max, top - OBSTACLE_DRAW_HEIGHT, OBSTACLE_DRAW_HEIGHT, eye));
        }
        for &(x, y) in &map.deposits {
            let (center_x, center_y) = ((f64::from(x) + 0.5) * cell, (f64::from(y) + 0.5) * cell);
            let center = [center_x, center_y, self.ground.base().height_at(center_x, center_y) + 0.5];
            out.push(Shape::Cube, instances::deposit_instance(center, cell * 0.8, eye));
        }
        // A vent is wider, as wide as the plant that goes on it.
        for &(x, y) in &map.vents {
            let (center_x, center_y) = ((f64::from(x) + 0.5) * cell, (f64::from(y) + 0.5) * cell);
            let center = [center_x, center_y, self.ground.base().height_at(center_x, center_y) + 0.5];
            out.push(Shape::Cube, instances::vent_instance(center, cell * 2.6, eye));
        }
        wrecks::build_wreck_instances(&previous.wrecks, &current.wrecks, alpha, eye, effects, looks, map.water, map.flora, motion.time, out);
        if frame.ground_cover {
            super::cover::build_cover(eye, self.ground.graded(), map.water, map.flora, &current.units, out);
            let middle = |&(x, y): &(u32, u32)| [(f64::from(x) + 0.5) * cell, (f64::from(y) + 0.5) * cell];
            let deposits: Vec<_> = map.deposits.iter().map(|at| (middle(at), cell)).chain(map.vents.iter().map(|at| (middle(at), cell * 2.6))).collect();
            super::cover::build_undergrowth(eye, self.ground.graded(), map.water, map.flora, &current.units, &deposits, out);
            super::life::build_gulls(eye, self.ground.graded(), map.water, motion.time, out);
        }
        self.domes.note(previous, current, motion.time);
        self.domes.build(&previous.shields, &frame.shown.shields, alpha, motion.time, eye, out);
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::world::{ProjectileKind, ProjectileView};

    /// Winding a replay back forgets shots and blasts still to come: until 2026-12-27 every gun
    /// that had fired stayed kicked back until the replay came round to its shot again.
    #[test]
    fn winding_a_replay_back_forgets_what_is_still_to_come() {
        let ground = HeightField::new(3, vec![0; 9], 100.0, 1.0 / 16.0);
        let mut scene = WorldScene::new(Vec::new(), &ground);
        let map = MapFeatures { wall_cells: Vec::new(), deposits: Vec::new(), vents: Vec::new(), water: None, water_level: -1.0e6, cell: 20.0, flora: Flora::Temperate };
        let shell = ProjectileView { id: SimId(9), team: crate::sim::components::Team::Blue, source: SimId(1), kind: ProjectileKind::Shell, x: 0, y: 0, z: 1 << 12, splash: 20 << 12, damage: 0, from: Some([0, 0, 1 << 12]), faction: Default::default() };
        let at = |tick: u32, projectiles: Vec<ProjectileView>| SimSnapshot { tick, projectiles, ..SimSnapshot::default() };
        let draw = |scene: &mut WorldScene, previous: &SimSnapshot, current: &SimSnapshot| {
            let palette = Palette::default();
            let frame = FrameInputs { skipped: &[], previous, current, alpha: 0.5, eye: [0.0, 0.0, 50.0], selected: &[], palette: &palette, shown: current, beams: None, beam_time: 0.0, wave_time: 0.0, ground_cover: false };
            scene.build(&frame, &map, &mut InstanceBatches::default());
        };
        draw(&mut scene, &at(99, Vec::new()), &at(100, vec![shell]));
        draw(&mut scene, &at(100, vec![shell]), &at(101, Vec::new()));
        assert!(!scene.effects.is_empty(), "the shell burst");
        assert!(scene.motion.has_shots(), "and its gun kicked");
        let back = at(60, Vec::new());
        draw(&mut scene, &back, &back);
        assert!(scene.effects.is_empty() && !scene.motion.has_shots());
    }

    /// Until 2026-12-31 what happened in a tick that no frame drew, as at a low frame rate, was
    /// lost: a shell that struck in one never burst, nor did a gun that fired in one flash.
    #[test]
    fn ticks_that_no_frame_drew_still_show_what_happened_in_them() {
        let ground = HeightField::new(3, vec![0; 9], 100.0, 1.0 / 16.0);
        let map = MapFeatures { wall_cells: Vec::new(), deposits: Vec::new(), vents: Vec::new(), water: None, water_level: -1.0e6, cell: 20.0, flora: Flora::Temperate };
        let shell = ProjectileView { id: SimId(9), team: crate::sim::components::Team::Blue, source: SimId(1), kind: ProjectileKind::Shell, x: 0, y: 0, z: 1 << 12, splash: 20 << 12, damage: 0, from: Some([0, 0, 1 << 12]), faction: Default::default() };
        let blast = crate::sim::world::BlastView { team: crate::sim::components::Team::Blue, x: 0, y: 0, radius: 40 << 12 };
        let at = |tick: u32| Arc::new(SimSnapshot { tick, ..SimSnapshot::default() });
        let fired = Arc::new(SimSnapshot { tick: 101, projectiles: vec![shell], ..SimSnapshot::default() });
        let blown = Arc::new(SimSnapshot { tick: 101, blasts: vec![blast], ..SimSnapshot::default() });
        // Three ticks after the first, all at once or one at a time.
        let shown = |second: &Arc<SimSnapshot>, at_once: bool| {
            let ticks = [at(100), Arc::clone(second), at(102), at(103)];
            let mut scene = WorldScene::new(Vec::new(), &ground);
            let mut out = InstanceBatches::default();
            let mut draw = |skipped: &[Arc<SimSnapshot>], previous: &SimSnapshot, current: &SimSnapshot| {
                let palette = Palette::default();
                out.clear();
                let frame = FrameInputs { skipped, previous, current, alpha: 0.0, eye: [0.0, 0.0, 50.0], selected: &[], palette: &palette, shown: current, beams: None, beam_time: 0.0, wave_time: 0.0, ground_cover: false };
                scene.build(&frame, &map, &mut out);
            };
            draw(&[], &ticks[0], &ticks[0]);
            if at_once {
                draw(&ticks[..2], &ticks[2], &ticks[3]);
            } else {
                ticks.windows(2).for_each(|pair| draw(&[], &pair[0], &pair[1]));
            }
            (out.total(), scene.motion.has_shots())
        };
        for (what, second) in [("a unit blew up", &blown), ("a shell was fired and struck", &fired)] {
            let (one_by_one, at_once) = (shown(second, false), shown(second, true));
            assert!(one_by_one.0 > 0, "{what}");
            assert_eq!(at_once, one_by_one, "{what}: as far along as if every tick had been drawn");
        }
    }
}
