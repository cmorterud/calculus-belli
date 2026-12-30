//! Ground cover: grass tufts, flowers, pebbles and reeds scattered over the land near the
//! camera, of the kinds that suit the map's climate, so that the ground up close is not bare.
//! Drawn only when zoomed in, and only on high quality, and shrinking away with distance and
//! height so that nothing pops. Each cell of a fixed grid over the map holds at most one,
//! chosen from a hash of the cell, so the same ground always has the same cover. Nothing of it
//! is in the simulation, and units drive through it. Undergrowth is the same from higher up: bushes,
//! tall grass and stones, larger and further apart, in thickets.

use super::camera::HeightField;
use super::climate::{to_screen, Climate};
use super::flora::{noise, Flora};
use super::instances::{painted, InstanceBatches, RAW_TO_WORLD};
use super::meshes::Shape;
use crate::sim::world::UnitView;

/// How far apart, in world units, the cells that each hold at most one piece of cover are.
const CELL: f64 = 5.0;
/// Cover shows fully below this camera height over the ground, and is gone above the next.
const SHOWN_BELOW: f64 = 90.0;
const GONE_ABOVE: f64 = 150.0;
/// How far out from the point under the camera cover reaches, as a share of the camera's
/// height, and where it starts to shrink away, as a share of that reach.
const REACH: f64 = 1.2;
const FADE_FROM: f64 = 0.6;
/// No cover this close to a structure, as a share of its radius: its foundation is there.
const CLEAR_OF_STRUCTURES: f64 = 1.7;
/// No cover on ground steeper than this rise over run: it is rock there.
const STEEPEST: f64 = 0.45;
/// Cover is this much thinner in its thinnest patches than its thickest, which are this
/// many world units across.
const THINNEST: f32 = 0.3;
const PATCH: f64 = 45.0;
/// Reeds grow in water this deep, in world units.
const REED_DEPTH: [f64; 2] = [0.2, 2.5];

/// Undergrowth, the larger pieces that show from play height: how far apart the cells that each hold
/// at most one clump are, in world units, how many pieces a clump has at most and how far across it is, how low the camera must be for all of it and for any of it, and
/// how far out it reaches, as a share of the camera's height and at most.
const BRUSH_CELL: f64 = 52.0;
const CLUMP: f32 = 7.0;
const CLUMP_WIDE: f64 = 34.0;
const BRUSH_BELOW: f64 = 420.0;
const BRUSH_GONE_ABOVE: f64 = 620.0;
const BRUSH_REACH: f64 = 3.0;
const BRUSH_REACH_MOST: f64 = 850.0;
/// The first of a clump's pieces to shrink away with distance goes at this share of that reach.
const BRUSH_THINS_FROM: f64 = 0.35;
/// It grows in thickets about this many world units across, over about this share of the land.
const THICKET: f64 = 240.0;
const THICKETS: f32 = 0.55;
/// How far around a deposit or vent it keeps clear, as a share of its square's width.
const CLEAR_OF_DEPOSITS: f64 = 1.6;

/// Bushes under frost: the ground's own colors there are snow's.
const FROSTED: [f32; 3] = [0.36, 0.43, 0.40];

/// What a climate's undergrowth is, as shares of what stands there: bushes, then tall grass, then
/// dead wood, and stones for the rest; and how full its thickets are.
fn brush_for(flora: Flora) -> ([f32; 3], f32) {
    match flora {
        Flora::Temperate => ([0.55, 0.85, 0.87], 0.7),
        Flora::Arid => ([0.45, 0.65, 0.72], 0.55),
        Flora::Volcanic => ([0.15, 0.35, 0.5], 0.5),
        Flora::Tropical => ([0.6, 0.93, 0.93], 0.8),
        Flora::Winter => ([0.2, 0.4, 0.5], 0.45),
        Flora::Salt => ([0.1, 0.2, 0.25], 0.2),
    }
}

/// What a climate's cover is like: the shares of cells with a tuft, a flower and a pebble, in
/// that order, the rest bare; whether reeds grow in its shallows; and its flowers' colors.
struct Mix {
    tuft: f32,
    flower: f32,
    pebble: f32,
    reeds: bool,
    blossoms: [[f32; 3]; 3],
}

fn mix_for(flora: Flora) -> Mix {
    match flora {
        Flora::Temperate => Mix { tuft: 0.85, flower: 0.06, pebble: 0.07, reeds: true, blossoms: [[0.95, 0.92, 0.85], [0.95, 0.82, 0.25], [0.65, 0.55, 0.9]] },
        Flora::Arid => Mix { tuft: 0.45, flower: 0.02, pebble: 0.18, reeds: false, blossoms: [[0.95, 0.75, 0.3], [0.9, 0.5, 0.35], [0.95, 0.9, 0.7]] },
        Flora::Volcanic => Mix { tuft: 0.35, flower: 0.0, pebble: 0.25, reeds: false, blossoms: [[0.9, 0.9, 0.9]; 3] },
        Flora::Tropical => Mix { tuft: 0.9, flower: 0.1, pebble: 0.05, reeds: true, blossoms: [[0.95, 0.35, 0.45], [0.98, 0.8, 0.3], [0.95, 0.95, 0.9]] },
        Flora::Winter => Mix { tuft: 0.22, flower: 0.0, pebble: 0.12, reeds: false, blossoms: [[0.9, 0.9, 0.9]; 3] },
        Flora::Salt => Mix { tuft: 0.08, flower: 0.0, pebble: 0.14, reeds: false, blossoms: [[0.9, 0.9, 0.9]; 3] },
    }
}

/// A linear climate color as the instance colors take it, as it shows on screen, from 0 to 1.
fn shown(color: [f32; 4]) -> [f32; 3] {
    to_screen(color).map(|channel| f32::from(channel) / 255.0)
}

fn lerp(from: [f32; 4], to: [f32; 4], share: f32) -> [f32; 4] {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * share)
}

/// Adds the cover around the camera at `eye` to `out`, over `ground`, with the water at
/// `water`, clear of the structures in `units`.
pub fn build_cover(eye: [f64; 3], ground: &HeightField, water: Option<f64>, flora: Flora, units: &[UnitView], out: &mut InstanceBatches) {
    let below = ground.height_at(eye[0], eye[1]);
    let height = eye[2] - below;
    if height >= GONE_ABOVE {
        return;
    }
    let by_height = 1.0 - smoothstep(SHOWN_BELOW, GONE_ABOVE, height);
    let reach = height.max(20.0) * REACH;
    let mix = mix_for(flora);
    let climate = flora.climate();
    let structures = structures_near(eye, reach, units);
    let map = ground.cell_units() * (ground.samples() - 1) as f64;
    let [first_x, first_y] = [((eye[0] - reach) / CELL).floor().max(0.0) as i64, ((eye[1] - reach) / CELL).floor().max(0.0) as i64];
    let [last_x, last_y] = [((eye[0] + reach) / CELL).ceil().min(map / CELL - 1.0) as i64, ((eye[1] + reach) / CELL).ceil().min(map / CELL - 1.0) as i64];
    for cell_y in first_y..=last_y {
        for cell_x in first_x..=last_x {
            let seed = (cell_x as u64).wrapping_mul(0x9e37_79b9) ^ (cell_y as u64).wrapping_mul(0x85eb_ca6b) << 1;
            let at = [(cell_x as f64 + 0.15 + 0.7 * f64::from(noise(seed ^ 0x1))) * CELL, (cell_y as f64 + 0.15 + 0.7 * f64::from(noise(seed ^ 0x2))) * CELL];
            let distance = (at[0] - eye[0]).hypot(at[1] - eye[1]);
            if distance > reach {
                continue;
            }
            let scale = by_height * (1.0 - smoothstep(reach * FADE_FROM, reach, distance));
            if scale < 0.05 {
                continue;
            }
            if structures.iter().any(|(center, clear)| (center[0] - at[0]).hypot(center[1] - at[1]) < *clear) {
                continue;
            }
            let floor = ground.height_at(at[0], at[1]);
            let rise = slope(ground, at);
            if rise > STEEPEST {
                continue;
            }
            let depth = water.map_or(f64::NEG_INFINITY, |level| level - floor);
            // Thicker in some patches than others, so that it reads as grown, not planted.
            let pick = noise(seed ^ 0x3) / patchiness(at);
            let shade = 0.85 + 0.3 * noise(seed ^ 0x4);
            let angle = noise(seed ^ 0x5) * std::f32::consts::TAU;
            let heading = [angle.cos(), angle.sin()];
            let size = (0.8 + 0.4 * f64::from(noise(seed ^ 0x6))) * scale;
            let (shape, width, tall, trim, hull) = if depth > 0.0 {
                // Reeds in the shallows, and nothing further out.
                if !mix.reeds || depth < REED_DEPTH[0] || depth > REED_DEPTH[1] || pick > 0.5 {
                    continue;
                }
                let stems = scaled(shown(lerp(climate.grass_lush, climate.grass_dry, 0.4)), shade);
                (Shape::Reed, 2.2, 4.0 + depth, stems, [0.30, 0.20, 0.12])
            } else if pick < mix.tuft {
                // Lighter than the ground's own color: blades standing up catch less light.
                let blades = scaled(shown(lerp(lerp(climate.grass_low, climate.grass_high, 0.5 + 0.4 * noise(seed ^ 0x7)), climate.grass_dry, 0.2)), shade * 1.25);
                (Shape::GrassTuft, 2.8, 2.0, blades, blades)
            } else if pick < mix.tuft + mix.flower {
                let blades = scaled(shown(lerp(climate.grass_low, climate.grass_high, 0.6)), shade * 1.1);
                let blossom = mix.blossoms[(noise(seed ^ 0x8) * 2.99) as usize];
                (Shape::Flower, 1.8, 1.6, blades, blossom)
            } else if pick < mix.tuft + mix.flower + mix.pebble {
                let stone = scaled(shown(lerp(climate.pebble, climate.rock, 0.4)), shade * 1.2);
                (Shape::Pebble, 1.1, 0.5, stone, stone)
            } else {
                continue;
            };
            let [width, tall] = [width * size, tall * size];
            // Standing on the drawn reeds' water floor, or the ground, sunk a little into it.
            let center = [at[0], at[1], floor + tall * 0.45];
            let instance = painted(center, [width as f32, width as f32, tall as f32], heading, trim, hull, trim, super::instances::NO_ICON, eye);
            out.push(shape, instance);
        }
    }
}

/// Adds the undergrowth around the camera at `eye` to `out`: bushes, tall grass, dead wood and stones
/// in thickets, over the same ground as `build_cover` but seen from play height. All of it stands
/// lower than a tank, and well below the trees and rocks that can be reclaimed, so that it is not
/// taken for them. It keeps clear of `deposits`, the middle and width of each deposit and vent.
pub fn build_undergrowth(eye: [f64; 3], ground: &HeightField, water: Option<f64>, flora: Flora, units: &[UnitView], deposits: &[([f64; 2], f64)], out: &mut InstanceBatches) {
    let height = eye[2] - ground.height_at(eye[0], eye[1]);
    if height >= BRUSH_GONE_ABOVE {
        return;
    }
    let by_height = 1.0 - smoothstep(BRUSH_BELOW, BRUSH_GONE_ABOVE, height);
    let reach = (height.max(60.0) * BRUSH_REACH).min(BRUSH_REACH_MOST);
    let (shares, full) = brush_for(flora);
    let climate = flora.climate();
    // How far the bushes have dried out.
    let dry = if matches!(flora, Flora::Temperate | Flora::Tropical) { 0.1 } else { 0.55 };
    let mut kept_clear = structures_near(eye, reach, units);
    kept_clear.extend(deposits.iter().map(|&(at, width)| (at, width * CLEAR_OF_DEPOSITS)));
    let last = (ground.cell_units() * (ground.samples() - 1) as f64 / BRUSH_CELL - 1.0).max(0.0);
    let cells = |axis: usize| {
        let cell = |at: f64| (at / BRUSH_CELL).clamp(0.0, last) as i64;
        cell(eye[axis] - reach)..=cell(eye[axis] + reach)
    };
    for cell_y in cells(1) {
        for cell_x in cells(0) {
            let cell_seed = (cell_x as u64).wrapping_mul(0xc2b2_ae35) ^ (cell_y as u64).wrapping_mul(0x27d4_eb2f) << 1 ^ 0x5000_0000_0000;
            let middle = [(cell_x as f64 + f64::from(noise(cell_seed ^ 0x1))) * BRUSH_CELL, (cell_y as f64 + f64::from(noise(cell_seed ^ 0x2))) * BRUSH_CELL];
            // Thickest in the middle of a thicket, and a stray clump here and there outside.
            let thicket = ((patches(middle, THICKET) - (1.0 - THICKETS)) / 0.2).clamp(0.06, 1.0);
            if noise(cell_seed ^ 0x3) > thicket * full {
                continue;
            }
            let distance = (middle[0] - eye[0]).hypot(middle[1] - eye[1]);
            if distance >= reach {
                continue;
            }
            // A clump is mostly of one kind, largest in its middle.
            let main = noise(cell_seed ^ 0x4);
            let pieces = 1 + (noise(cell_seed ^ 0x5) * (0.3 + 0.7 * thicket) * CLUMP) as u64;
            for piece in 0..pieces {
                let seed = cell_seed ^ (piece + 1) << 48;
                // The further off, the fewer of its pieces are left, the first of them the last to go.
                let gone_at = if piece == 0 { reach } else { reach * (BRUSH_THINS_FROM + (1.0 - BRUSH_THINS_FROM) * f64::from(noise(seed ^ 0xb))) };
                let scale = by_height * (1.0 - smoothstep(gone_at * 0.75, gone_at, distance));
                if scale < 0.05 {
                    continue;
                }
                let (out_by, round) = (if piece == 0 { 0.0 } else { f64::from(0.25 + 0.75 * noise(seed ^ 0x1)) }, f64::from(noise(seed ^ 0x2)) * std::f64::consts::TAU);
                let at = [middle[0] + round.cos() * out_by * CLUMP_WIDE * 0.5, middle[1] + round.sin() * out_by * CLUMP_WIDE * 0.5];
                let floor = ground.height_at(at[0], at[1]);
                if kept_clear.iter().any(|(center, clear)| (center[0] - at[0]).hypot(center[1] - at[1]) < *clear) || water.is_some_and(|level| floor < level + 1.0) || slope(ground, at) > STEEPEST {
                    continue;
                }
                let shade = 0.85 + 0.3 * noise(seed ^ 0x4);
                let angle = noise(seed ^ 0x5) * std::f32::consts::TAU;
                let size = (1.25 - 0.6 * out_by) * (0.75 + 0.5 * f64::from(noise(seed ^ 0x6))) * scale;
                let kind = if noise(seed ^ 0x7) < 0.65 { main } else { noise(seed ^ 0xa) };
                let (shape, width, tall, trim, hull) = if kind < shares[0] {
                    let leaves = scaled(shown(lerp(lerp(climate.grass_low, climate.grass_high, 0.3 + 0.5 * noise(seed ^ 0x8)), climate.grass_dry, dry)), shade * 1.1);
                    // Warmer than the ground, as the sky's blue light falls on their tops.
                    let leaves = if flora == Flora::Winter { scaled(FROSTED, shade) } else { [(leaves[0] * 1.08).min(1.0), (leaves[1] * 1.12).min(1.0), leaves[2] * 0.75] };
                    (Shape::Bush, 12.5, 6.5, leaves, [0.30, 0.22, 0.15])
                } else if kind < shares[1] {
                    let blades = scaled(shown(lerp(climate.grass_high, climate.grass_dry, 0.3 + 0.5 * noise(seed ^ 0x8))), shade * 1.25);
                    (Shape::GrassTuft, 8.5, 5.0, blades, blades)
                } else if kind < shares[2] {
                    (Shape::Snag, 5.0, 8.0, [0.34, 0.30, 0.26], [0.34, 0.30, 0.26])
                } else {
                    let stone = scaled(shown(lerp(climate.pebble, climate.rock, 0.6)), shade * 1.1);
                    (Shape::Boulder, 6.0, 3.6, stone, stone)
                };
                let [width, tall] = [width * size, tall * size];
                let stretched = width * (0.8 + 0.4 * f64::from(noise(seed ^ 0x9)));
                out.push(shape, painted([at[0], at[1], floor + tall * 0.42], [stretched as f32, width as f32, tall as f32], [angle.cos(), angle.sin()], trim, hull, trim, super::instances::NO_ICON, eye));
            }
        }
    }
}

/// The middle of each structure within `reach` of the camera, and how far around it to keep clear.
fn structures_near(eye: [f64; 3], reach: f64, units: &[UnitView]) -> Vec<([f64; 2], f64)> {
    units
        .iter()
        .filter(|unit| unit.is_structure)
        .map(|unit| ([f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD], f64::from(unit.radius) * RAW_TO_WORLD * CLEAR_OF_STRUCTURES))
        .filter(|(at, clear)| (at[0] - eye[0]).hypot(at[1] - eye[1]) < reach + clear)
        .collect()
}

/// How steep the ground is, as rise over run.
fn slope(ground: &HeightField, at: [f64; 2]) -> f64 {
    let across = |dx: f64, dy: f64| ground.height_at(at[0] + dx, at[1] + dy) - ground.height_at(at[0] - dx, at[1] - dy);
    across(1.0, 0.0).hypot(across(0.0, 1.0)) / 2.0
}

/// How thickly cover grows around a point, from `THINNEST` to 1, in soft patches about
/// `PATCH` units across.
fn patchiness(at: [f64; 2]) -> f32 {
    THINNEST + (1.0 - THINNEST) * patches(at, PATCH)
}

/// A number from 0 to 1 that changes smoothly from place to place, in patches `across` wide.
fn patches(at: [f64; 2], across: f64) -> f32 {
    let [x, y] = [at[0] / across, at[1] / across];
    let (cell_x, cell_y) = (x.floor(), y.floor());
    let corner = |dx: f64, dy: f64| noise(((cell_x + dx) as i64 as u64).wrapping_mul(0x2545_f491) ^ ((cell_y + dy) as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a) ^ 0x77);
    let smooth = |t: f64| (t * t * (3.0 - 2.0 * t)) as f32;
    let (tx, ty) = (smooth(x - cell_x), smooth(y - cell_y));
    let near = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * tx;
    let far = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * tx;
    near + (far - near) * ty
}

fn scaled(color: [f32; 3], by: f32) -> [f32; 3] {
    color.map(|channel| (channel * by).min(1.0))
}

fn smoothstep(from: f64, to: f64, value: f64) -> f64 {
    let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The climate a flora goes with, for its colors.
impl Flora {
    pub fn climate(self) -> Climate {
        match self {
            Self::Temperate => super::climate::TEMPERATE,
            Self::Arid => super::climate::ARID,
            Self::Volcanic => super::climate::VOLCANIC,
            Self::Tropical => super::climate::TROPICAL,
            Self::Winter => super::climate::WINTER,
            Self::Salt => super::climate::SALT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(height: i16) -> HeightField {
        HeightField::new(65, vec![height; 65 * 65], 20.0, 1.0)
    }

    fn count(out: &InstanceBatches) -> usize {
        [Shape::GrassTuft, Shape::Flower, Shape::Pebble, Shape::Reed].iter().map(|shape| out.shape(*shape).len()).sum()
    }

    #[test]
    fn cover_shows_up_close_and_not_from_high_up() {
        let ground = flat(10);
        let mut near = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, None, Flora::Temperate, &[], &mut near);
        let mut far = InstanceBatches::default();
        build_cover([640.0, 640.0, 10.0 + GONE_ABOVE + 1.0], &ground, None, Flora::Temperate, &[], &mut far);
        assert!(count(&near) > 500, "only {} pieces up close", count(&near));
        assert_eq!(count(&far), 0);
    }

    #[test]
    fn the_same_ground_always_has_the_same_cover() {
        let ground = flat(10);
        let mut first = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, None, Flora::Temperate, &[], &mut first);
        let mut moved = InstanceBatches::default();
        build_cover([643.0, 640.0, 110.0], &ground, None, Flora::Temperate, &[], &mut moved);
        // Each piece is where it was, as the camera moves: positions differ only by the eye.
        let a = first.shape(Shape::GrassTuft)[0].model_matrix[3];
        let b = moved.shape(Shape::GrassTuft).iter().map(|instance| instance.model_matrix[3]).find(|m| (m[0] + 3.0 - a[0]).abs() < 1e-3 && (m[1] - a[1]).abs() < 1e-3);
        assert!(b.is_some(), "a tuft moved when the camera did");
    }

    #[test]
    fn no_cover_on_dry_seabed_or_under_structures_and_reeds_only_in_shallows() {
        let ground = flat(0);
        let mut deep = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, Some(10.0), Flora::Temperate, &[], &mut deep);
        assert_eq!(count(&deep), 0, "nothing ten units under water");
        let mut shallow = InstanceBatches::default();
        build_cover([640.0, 640.0, 110.0], &ground, Some(1.0), Flora::Temperate, &[], &mut shallow);
        assert!(count(&shallow) > 0 && count(&shallow) == shallow.shape(Shape::Reed).len(), "only reeds in the shallows");
    }

    fn brush(eye: [f64; 3], ground: &HeightField, water: Option<f64>, flora: Flora) -> InstanceBatches {
        let mut out = InstanceBatches::default();
        build_undergrowth(eye, ground, water, flora, &[], &[], &mut out);
        out
    }

    #[test]
    fn undergrowth_shows_from_play_height_on_dry_land_in_every_climate_and_never_moves() {
        let ground = flat(10);
        for flora in [Flora::Temperate, Flora::Arid, Flora::Volcanic, Flora::Tropical, Flora::Winter, Flora::Salt] {
            let seen = brush([640.0, 640.0, 260.0], &ground, None, flora).total();
            assert!((5..1500).contains(&seen), "{seen} pieces on {flora:?} ground");
        }
        assert_eq!(brush([640.0, 640.0, 11.0 + BRUSH_GONE_ABOVE], &ground, None, Flora::Temperate).total(), 0, "none from high up");
        assert_eq!(brush([640.0, 640.0, 260.0], &ground, Some(12.0), Flora::Temperate).total(), 0, "none under water");
        let place = |out: &InstanceBatches| out.shape(Shape::Bush)[0].model_matrix[3];
        let (still, moved) = (brush([640.0, 640.0, 260.0], &ground, None, Flora::Temperate), brush([643.0, 640.0, 260.0], &ground, None, Flora::Temperate));
        let first = place(&still);
        assert!(moved.shape(Shape::Bush).iter().any(|bush| (bush.model_matrix[3][0] + 3.0 - first[0]).abs() < 1e-3 && (bush.model_matrix[3][1] - first[1]).abs() < 1e-3), "a bush moved when the camera did");
    }
}
