//! What is happening to each shield's dome, for drawing it: the strikes still running over it,
//! how hard it has been hit of late, and whether it is rising or breaking up. Worked out from
//! the snapshots alone, as effects.rs works out explosions; the simulation knows none of it.
//!
//! Everything goes to the graphics card with the dome's own instance (`dress`), so a dome is
//! still one instance of one shape drawn once, whatever is happening to it.

use std::collections::BTreeMap;

use super::effects::strike_offset;
use super::instances::{dome_instance, InstanceBatches, UnitInstanceRaw, RAW_TO_WORLD};
use super::meshes::Shape;
use crate::sim::blueprints::TICKS_PER_SECOND;
use crate::sim::components::{SimId, WreckKind};
use crate::sim::world::{ProjectileKind, ShieldImpactView, ShieldView, SimSnapshot};

/// The most strikes drawn running over one dome at once. The shader does work for each at every
/// pixel of a dome being struck, so heavier fire than this shows in the dome's strain instead.
const MOST_STRIKES: usize = 4;
/// How long a strike runs over a dome, in seconds.
const STRIKE_SECONDS: f64 = 0.85;
/// How long a dome takes to rise, and to break up when it falls.
const RISE_SECONDS: f64 = 0.9;
const FALL_SECONDS: f64 = 0.9;
/// How quickly a dome's strain dies away once the firing stops, as the time over which most of
/// it goes, and how much a strike adds, for the lightest and the heaviest.
const STRAIN_SECONDS: f64 = 0.7;
const STRAIN_LIGHT: f32 = 0.05;
const STRAIN_HEAVY: f32 = 0.30;
/// Strikes this close together on a dome, as a share of its radius, and in time, run as one.
const SAME_PLACE: f32 = 0.12;
const SAME_TIME: f64 = 0.15;
/// A blast this wide, in world units from its middle, is as heavy a strike as is drawn.
const HEAVIEST_BLAST: f32 = 90.0;
/// How hard a strike with no blast shows, from 0 to 1.
const LIGHTEST: f32 = 0.12;
/// Snapshots further apart than this are a jump, as when a replay is wound on, not a fight.
const JUMP_TICKS: u32 = 20;

/// How heavy a strike on a dome is, from 0 to 1, from how far its blast reaches and what it was:
/// `before` is the snapshot before the strike, which shows it still in flight if it was.
pub fn strike_weight(hit: &ShieldImpactView, before: &SimSnapshot) -> f32 {
    let kind = before.projectiles.binary_search_by_key(&hit.projectile, |seen| seen.id).ok().map(|index| before.projectiles[index].kind);
    let least = match kind {
        Some(ProjectileKind::Discharge) => 1.0,
        Some(ProjectileKind::TacticalMissile) => 0.5,
        _ => LIGHTEST,
    };
    (least + (f64::from(hit.splash) * RAW_TO_WORLD) as f32 / HEAVIEST_BLAST).min(1.0)
}

/// Shields that have fallen since the snapshot before: worn through, switched off, or lost with
/// their generators. One that only goes out of sight has not fallen.
pub fn fallen<'a>(previous: &'a SimSnapshot, current: &'a SimSnapshot) -> impl Iterator<Item = &'a ShieldView> {
    previous.shields.iter().filter(|shield| shield.up).filter(|shield| match find(&current.shields, shield.id) {
        Some(now) => !now.up,
        None => current.wrecks.iter().any(|wreck| {
            // Its generator left debris where it stood.
            let (dx, dy) = (f64::from(wreck.x - shield.center[0]), f64::from(wreck.y - shield.center[1]));
            wreck.kind == WreckKind::Debris && dx.hypot(dy) <= f64::from(wreck.radius).max(4096.0) * 2.0 && previous.wrecks.binary_search_by_key(&wreck.id, |seen| seen.id).is_err()
        }),
    })
}

/// Shields that have come up since the snapshot before. One that only comes into sight has not.
pub fn risen<'a>(previous: &'a SimSnapshot, current: &'a SimSnapshot) -> impl Iterator<Item = &'a ShieldView> {
    current.shields.iter().filter(|shield| shield.up && find(&previous.shields, shield.id).is_some_and(|before| !before.up))
}

/// Snapshots list shields by id.
fn find(shields: &[ShieldView], id: SimId) -> Option<&ShieldView> {
    shields.binary_search_by_key(&id, |shield| shield.id).ok().map(|index| &shields[index])
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
struct Strike {
    /// Where on the dome, as if it were a ball one unit in radius.
    place: [f32; 3],
    /// How heavy, from 0 to 1.
    weight: f32,
    /// When it struck, in seconds of the match.
    at: f64,
}

#[derive(Clone, Debug, Default)]
struct DomeState {
    /// Its latest strikes, each kept in the same place until another takes it.
    strikes: Vec<Strike>,
    /// How hard it had been hit of late, from 0 to 1, as of `strained_at`.
    strain: f32,
    strained_at: f64,
    risen_at: Option<f64>,
    /// When it fell, and the dome as it last stood.
    fell: Option<(f64, ShieldView)>,
}

impl DomeState {
    fn strain(&self, time: f64) -> f32 {
        self.strain * (-(time - self.strained_at).max(0.0) / STRAIN_SECONDS).exp() as f32
    }

    fn strike(&mut self, strike: Strike) {
        self.strain = (self.strain(strike.at) + STRAIN_LIGHT + (STRAIN_HEAVY - STRAIN_LIGHT) * strike.weight).min(1.0);
        self.strained_at = strike.at;
        let apart = |other: &Strike| (0..3).map(|axis| (other.place[axis] - strike.place[axis]).powi(2)).sum::<f32>().sqrt();
        if let Some(same) = self.strikes.iter_mut().find(|other| (other.at - strike.at).abs() < SAME_TIME && apart(other) < SAME_PLACE) {
            same.weight = (same.weight.max(strike.weight) + 0.1).min(1.0);
            return;
        }
        if self.strikes.len() < MOST_STRIKES {
            self.strikes.push(strike);
        } else if let Some(oldest) = self.strikes.iter_mut().min_by(|a, b| a.at.total_cmp(&b.at)) {
            *oldest = strike;
        }
    }

    /// How far it has risen, from 0 to 1, then fallen, from 1 to 2.
    fn standing(&self, time: f64) -> f32 {
        if let Some((fell, _)) = self.fell {
            return 1.0 + ((time - fell) / FALL_SECONDS).clamp(0.0, 1.0) as f32;
        }
        self.risen_at.map_or(1.0, |risen| ((time - risen) / RISE_SECONDS).clamp(0.0, 1.0) as f32)
    }

    fn quiet(&self, time: f64) -> bool {
        self.fell.is_none_or(|(fell, _)| time > fell + FALL_SECONDS)
            && self.risen_at.is_none_or(|risen| time > risen + RISE_SECONDS)
            && self.strikes.iter().all(|strike| time > strike.at + STRIKE_SECONDS)
            && self.strain(time) < 0.004
    }

    /// Puts what is happening to a dome into the places its instance has to spare, as `vs_dome`
    /// reads them: strikes' places in the matrix, their ages in the glow and weights in the
    /// marks, and how it stands and its strain in the matrix's last row.
    fn dress(&self, dome: &mut UnitInstanceRaw, time: f64) {
        let (mut places, mut ages, mut weights) = ([[0.0_f32; 2]; MOST_STRIKES], [0_u8; MOST_STRIKES], [0_u8; MOST_STRIKES]);
        for (index, strike) in self.strikes.iter().enumerate() {
            let age = (time - strike.at) / STRIKE_SECONDS;
            if (0.0..1.0).contains(&age) {
                places[index] = [strike.place[0], strike.place[1]];
                ages[index] = (age * 255.0) as u8;
                weights[index] = (strike.weight * 255.0).round().max(1.0) as u8;
            }
        }
        let matrix = &mut dome.model_matrix;
        matrix[1] = [places[0][0], places[0][1], places[1][0], places[1][1]];
        matrix[0][1..].copy_from_slice(&[places[2][0], places[2][1], self.standing(time)]);
        matrix[2][..2].copy_from_slice(&places[3]);
        matrix[2][3] = self.strain(time);
        dome.glow = ages;
        dome.marks = u32::from_le_bytes(weights);
    }
}

/// What is happening to every dome on the map that anything is happening to.
#[derive(Clone, Debug, Default)]
pub struct Domes {
    states: BTreeMap<SimId, DomeState>,
    seen_tick: Option<u32>,
}

impl Domes {
    /// Notes what has happened to shields since the snapshot before: strikes, risings and falls.
    /// Call every frame; each snapshot is looked at once.
    pub fn note(&mut self, previous: &SimSnapshot, current: &SimSnapshot, time: f64) {
        if self.seen_tick == Some(current.tick) {
            return;
        }
        if self.seen_tick.is_some_and(|seen| current.tick < seen || current.tick - seen > JUMP_TICKS) {
            self.states.clear();
        }
        self.seen_tick = Some(current.tick);
        self.states.retain(|_, state| !state.quiet(time));
        // As effects.rs: a shell is drawn flying on to where it struck, as this snapshot is due.
        let arrival = (f64::from(current.tick) / TICKS_PER_SECOND as f64).max(time);
        for hit in &current.shield_impacts {
            // The dome it struck, by where that stands: one that broke this tick too.
            let off = |shield: &&ShieldView| (0..3).map(|axis| (i64::from(shield.center[axis]) - i64::from(hit.center[axis])).pow(2)).sum::<i64>();
            let Some(shield) = current.shields.iter().filter(|shield| shield.team == hit.dome_team).min_by_key(off) else { continue };
            let stretch = [shield.radius, shield.radius, shield.height].map(|raw| 1.0 / f64::from(raw.max(1)));
            let from_center = glam::Vec3::from(std::array::from_fn(|axis| (f64::from(hit.point[axis] - hit.center[axis]) * stretch[axis]) as f32));
            // A torpedo strikes below the water: its ring runs from the dome's foot above it.
            let place = glam::Vec3::new(from_center.x, from_center.y, from_center.z.max(0.0)).try_normalize().unwrap_or(glam::Vec3::Z).to_array();
            self.states.entry(shield.id).or_default().strike(Strike { place, weight: strike_weight(hit, previous), at: arrival + strike_offset(hit.projectile) });
        }
        for shield in risen(previous, current) {
            let state = self.states.entry(shield.id).or_default();
            (state.risen_at, state.fell) = (Some(time), None);
        }
        for shield in fallen(previous, current) {
            let state = self.states.entry(shield.id).or_default();
            (state.risen_at, state.fell) = (None, Some((time, *shield)));
        }
    }

    /// Adds the dome of every shield that is up in `shields`, and of those still breaking up,
    /// `alpha` of the way from where each was in `previous`, as its generator is drawn.
    pub fn build(&self, previous: &[ShieldView], shields: &[ShieldView], alpha: f64, time: f64, eye: [f64; 3], out: &mut InstanceBatches) {
        let still = DomeState::default();
        for shield in shields.iter().filter(|shield| shield.up) {
            let before = find(previous, shield.id).unwrap_or(shield);
            let between = |from: f64, to: f64| from + (to - from) * alpha;
            let foot = std::array::from_fn(|axis| between(f64::from(before.center[axis]), f64::from(shield.center[axis])) * RAW_TO_WORLD);
            let health = between(f64::from(before.health_permille), f64::from(shield.health_permille)) / 1000.0;
            let mut dome = dome_instance(shield, foot, health as f32, eye);
            self.states.get(&shield.id).unwrap_or(&still).dress(&mut dome, time);
            out.push(Shape::Dome, dome);
        }
        for state in self.states.values() {
            let Some((_, shield)) = state.fell.filter(|&(fell, _)| time < fell + FALL_SECONDS) else { continue };
            let foot = shield.center.map(|raw| f64::from(raw) * RAW_TO_WORLD);
            let mut dome = dome_instance(&shield, foot, f32::from(shield.health_permille) / 1000.0, eye);
            state.dress(&mut dome, time);
            out.push(Shape::Dome, dome);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::components::Team;

    fn shield(id: u32, x: i32, up: bool) -> ShieldView {
        ShieldView { id: SimId(id), team: Team::Red, center: [x << 12, 0, 0], radius: 100 << 12, height: 50 << 12, health_permille: 500, up, recharging: 0 }
    }

    fn snapshot(tick: u32, shields: Vec<ShieldView>) -> SimSnapshot {
        SimSnapshot { tick, shields, ..SimSnapshot::default() }
    }

    fn hit(id: u32, center: i32, point: [i32; 3], splash: i32) -> ShieldImpactView {
        ShieldImpactView { projectile: SimId(id), team: Team::Blue, dome_team: Team::Red, point: point.map(|at| at << 12), center: [center << 12, 0, 0], splash: splash << 12 }
    }

    fn drawn(domes: &Domes, before: &SimSnapshot, now: &SimSnapshot, alpha: f64, time: f64) -> Vec<UnitInstanceRaw> {
        let mut out = InstanceBatches::default();
        domes.build(&before.shields, &now.shields, alpha, time, [0.0; 3], &mut out);
        out.shape(Shape::Dome).to_vec()
    }

    fn standing(dome: &UnitInstanceRaw) -> f32 {
        dome.model_matrix[0][3]
    }

    #[test]
    fn a_strike_runs_over_the_dome_it_hit_and_dies_away() {
        let before = snapshot(1, vec![shield(1, 0, true), shield(2, 500, true)]);
        let mut now = snapshot(2, before.shields.clone());
        now.shield_impacts.push(hit(9, 500, [500, 0, 50], 60));
        let mut domes = Domes::default();
        for _ in 0..2 {
            domes.note(&before, &now, 0.1);
        }
        let shown = drawn(&domes, &before, &now, 1.0, 0.4);
        assert_eq!(shown[0].marks, 0, "the other is left alone");
        assert_eq!(shown[1].marks.to_le_bytes().iter().filter(|&&weight| weight > 0).count(), 1, "noted once");
        assert_eq!(shown[1].model_matrix[1][..2], [0.0, 0.0], "on its flattened top");
        assert!(shown[1].model_matrix[2][3] > 0.0, "and it is strained");
        let later = drawn(&domes, &before, &now, 1.0, 2.0);
        assert_eq!(later[1].marks, 0, "gone");
        domes.note(&now, &snapshot(3, now.shields.clone()), 20.0);
        assert!(domes.states.is_empty(), "and forgotten");
    }

    #[test]
    fn heavy_fire_never_runs_more_than_a_few_strikes_at_once() {
        let before = snapshot(1, vec![shield(1, 0, true)]);
        let mut now = snapshot(2, before.shields.clone());
        now.shield_impacts = (0..40).map(|index| hit(index, 0, [(index as i32 * 37) % 90 - 45, (index as i32 * 53) % 90 - 45, 30], 10)).collect();
        let mut domes = Domes::default();
        domes.note(&before, &now, 0.1);
        assert_eq!(domes.states[&SimId(1)].strikes.len(), MOST_STRIKES);
        assert!(domes.states[&SimId(1)].strain <= 1.0);
    }

    #[test]
    fn a_dome_rises_and_breaks_up_but_not_when_it_only_goes_out_of_sight() {
        let (down, up) = (snapshot(1, vec![shield(1, 0, false)]), snapshot(2, vec![shield(1, 0, true)]));
        let mut domes = Domes::default();
        domes.note(&down, &up, 1.0);
        let rising = standing(&drawn(&domes, &down, &up, 1.0, 1.3)[0]);
        assert!(rising > 0.0 && rising < 1.0, "part risen: {rising}");
        assert_eq!(standing(&drawn(&domes, &down, &up, 1.0, 3.0)[0]), 1.0);

        let fell = snapshot(3, down.shields.clone());
        domes.note(&up, &fell, 3.0);
        let breaking = drawn(&domes, &up, &fell, 1.0, 3.2);
        assert!(breaking.len() == 1 && standing(&breaking[0]) > 1.0, "still breaking up");
        assert!(drawn(&domes, &up, &fell, 1.0, 5.0).is_empty(), "then gone");

        let mut domes = Domes::default();
        domes.note(&up, &snapshot(3, Vec::new()), 3.0);
        assert!(drawn(&domes, &up, &snapshot(3, Vec::new()), 1.0, 3.1).is_empty(), "out of sight, not broken");
        let mut domes = Domes::default();
        domes.note(&snapshot(1, Vec::new()), &up, 3.0);
        assert_eq!(standing(&drawn(&domes, &up, &up, 1.0, 3.1)[0]), 1.0, "come into sight, not risen");
    }

    /// A mobile shield's dome moves with it between ticks, rather than jumping ahead each tick.
    #[test]
    fn a_dome_moves_smoothly_with_its_generator() {
        let (before, now) = (snapshot(1, vec![shield(1, 0, true)]), snapshot(2, vec![shield(1, 10, true)]));
        let half = drawn(&Domes::default(), &before, &now, 0.5, 0.1);
        assert!((half[0].model_matrix[3][0] - 5.0).abs() < 1e-3);
    }

    #[test]
    fn winding_a_replay_back_forgets_what_was_happening() {
        let before = snapshot(50, vec![shield(1, 0, true)]);
        let mut now = snapshot(51, before.shields.clone());
        now.shield_impacts.push(hit(9, 0, [0, 0, 50], 60));
        let mut domes = Domes::default();
        domes.note(&before, &now, 5.1);
        domes.note(&snapshot(9, Vec::new()), &snapshot(10, before.shields.clone()), 1.0);
        assert!(domes.states.is_empty());
    }
}
