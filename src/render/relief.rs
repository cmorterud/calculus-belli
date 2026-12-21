//! The relief field: the ground's height, slope and creases at each height sample, worked out
//! once when a map loads. The terrain's vertices light the ground from it at full detail, and
//! where the grid is drawn coarser (tiles.rs) the terrain shader reads it at each pixel instead,
//! so that the light and the colors that follow the height do not change with the grid. One
//! texel a height sample, up to 1,025 a side, with smaller copies for the far distance:
//!
//! - red, green: how fast the ground rises east and north, per unit of distance;
//! - blue: how far the ground around rises above it, per unit of distance: above 0 in hollows
//!   and creases, below 0 on ridges and crests;
//! - alpha: the height.
//!
//! Half floats, so that gentle slopes light smoothly. Only the renderer reads it.

use super::camera::HeightField;
use super::grading::Area;

/// The most texels a side: every sample of the largest map the terrain grid draws in full.
const MAX_SIDE: usize = 1_025;
/// How many sizes are made, the full one first, each half the last.
const LEVELS: usize = 6;
/// How far off a texel's creases read the ground, in texels.
const REACH: usize = 3;

/// One size of the field, or a stretch of it: `size` texels from `origin`, four half floats each.
pub struct ReliefLevel {
    pub origin: [u32; 2],
    pub size: [u32; 2],
    pub texels: Vec<u16>,
}

/// The field for this ground, the full size first and then each smaller copy, each texel of a
/// copy the average of the four under it.
pub fn relief_levels(heights: &HeightField) -> Vec<ReliefLevel> {
    relief_area(heights, Area::whole(heights.samples()))
}

/// As `relief_levels`, only the stretch of each size that heights in `area` have a part in, for
/// when only those have changed. The smallest sizes can have none.
pub fn relief_area(heights: &HeightField, area: Area) -> Vec<ReliefLevel> {
    let side = heights.samples().clamp(2, MAX_SIDE);
    let cells = heights.samples() - 1;
    let spacing = cells as f64 * heights.cell_units() / (side - 1) as f64;
    // On a map with more samples than texels, those either side of each sample.
    let share = (side - 1) as f64 / cells.max(1) as f64;
    // A texel's creases read the ground up to `REACH` texels off. Then out to whole texels of
    // the smallest size, so that every average is of texels worked out here.
    let block = 1 << (LEVELS - 1);
    let from = |sample: usize| ((sample as f64 * share).floor() as usize).saturating_sub(REACH) / block * block;
    let to = |sample: usize| (((sample as f64 * share).ceil() as usize + REACH) / block * block + block).min(side);
    let (min, max) = (area.min.map(from), area.max.map(to));
    let (width, rows) = (max[0] - min[0], max[1] - min[1]);
    // The ground there and `REACH` round it, clamped to the map's edge, as the shaders clamp
    // their height lookups.
    let stride = width + 2 * REACH;
    let mut ground = vec![0.0_f32; stride * (rows + 2 * REACH)];
    for (row, line) in ground.chunks_exact_mut(stride).enumerate() {
        let y = (min[1] + row).saturating_sub(REACH).min(side - 1);
        for (column, height) in line.iter_mut().enumerate() {
            let x = (min[0] + column).saturating_sub(REACH).min(side - 1);
            *height = heights.height_at(x as f64 * spacing, y as f64 * spacing) as f32;
        }
    }
    let spacing = spacing as f32;
    let mut full = Vec::with_capacity(width * rows);
    for y in 0..rows {
        for x in 0..width {
            let index = (y + REACH) * stride + x + REACH;
            let here = ground[index];
            // As the terrain's vertices worked it out until 2026-11-25: the slope across the
            // neighbouring samples, and creases at the grid's spacing and three times it.
            let rise_around = |reach: usize| (ground[index + reach] + ground[index - reach] + ground[index + reach * stride] + ground[index - reach * stride]) * 0.25 - here;
            let cavity = rise_around(1) / spacing * 0.4 + rise_around(REACH) / (REACH as f32 * spacing) * 0.6;
            full.push([(ground[index + 1] - ground[index - 1]) / (2.0 * spacing), (ground[index + stride] - ground[index - stride]) / (2.0 * spacing), cavity, here]);
        }
    }
    let half_floats = |texels: &[[f32; 4]]| texels.iter().flatten().map(|&value| half_float(value)).collect();
    let mut levels = vec![ReliefLevel { origin: min.map(|at| at as u32), size: [width as u32, rows as u32], texels: half_floats(&full) }];
    let (mut whole, mut origin, mut size, mut texels) = (side, min, [width, rows], full);
    while levels.len() < LEVELS && whole >= 2 {
        whole /= 2;
        origin = origin.map(|at| at / 2);
        // An odd last column or row has no texel in the smaller copy.
        let half = size.map(|length| length / 2);
        let mut smaller = Vec::with_capacity(half[0] * half[1]);
        for y in 0..half[1] {
            for x in 0..half[0] {
                let mut sum = [0.0_f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let texel = texels[(y * 2 + dy) * size[0] + x * 2 + dx];
                    for (total, value) in sum.iter_mut().zip(texel) {
                        *total += value * 0.25;
                    }
                }
                smaller.push(sum);
            }
        }
        (size, texels) = (half, smaller);
        levels.push(ReliefLevel { origin: origin.map(|at| at as u32), size: size.map(|length| length as u32), texels: half_floats(&texels) });
    }
    levels
}

/// The nearest half float to `value`, as its bits. Values too small for a half float's normal
/// range become 0, and values too large its largest.
pub(super) fn half_float(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    if exponent <= 0 || value.is_nan() {
        return sign;
    }
    if exponent >= 31 {
        return sign | 0x7bff;
    }
    // Rounded to nearest: a carry out of the mantissa raises the exponent, as it should.
    let rounded = ((exponent as u32) << 10) + (((bits & 0x007f_ffff) + 0x1000) >> 13);
    sign | rounded.min(0x7bff) as u16
}

/// The value of a half float's bits, as `half_float` makes them: no subnormals or infinities.
pub(super) fn from_half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    if exponent == 0 {
        return 0.0;
    }
    sign * (1.0 + f32::from(bits & 0x3ff) / 1024.0) * 2_f32.powi(exponent - 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_round_to_nearest() {
        for value in [0.0, 1.0, -1.0, 0.5, 0.0123, -0.37, 3.75, 1000.0, 65_504.0] {
            let back = from_half(half_float(value));
            assert!((back - value).abs() <= value.abs() / 1024.0, "{value} came back as {back}");
        }
        assert_eq!(from_half(half_float(1.0e9)), 65_504.0);
        assert_eq!(from_half(half_float(1.0e-9)), 0.0);
    }

    #[test]
    fn a_slope_reads_as_its_rise_and_a_hollow_as_creased() {
        // Ground rising half a unit per unit east, with a pit in the middle.
        let samples = 33;
        let mut heights: Vec<i16> = (0..samples * samples).map(|index| ((index % samples) * 10) as i16).collect();
        heights[16 * samples + 16] -= 40;
        let field = relief_levels(&HeightField::new(samples, heights, 20.0, 1.0));
        assert_eq!(field[0].size, [33, 33]);
        assert_eq!(field[1].size, [16, 16]);
        let texel = |x: usize, y: usize| -> [f32; 4] { std::array::from_fn(|channel| from_half(field[0].texels[(y * 33 + x) * 4 + channel])) };
        let open = texel(8, 8);
        assert!((open[0] - 0.5).abs() < 1e-3 && open[1].abs() < 1e-3, "{open:?}");
        assert!(open[2].abs() < 1e-3, "an even slope has no creases: {open:?}");
        assert!(texel(16, 16)[2] > 0.5, "the pit is a hollow: {:?}", texel(16, 16));
        assert!(texel(17, 16)[2] < 0.0, "and its rim is a crest: {:?}", texel(17, 16));
        assert_eq!(texel(8, 3)[3], 80.0, "the height is kept");
    }

    /// A stretch worked out alone is the same stretch of the whole field, texel for texel, and
    /// takes in every texel that a change to the ground there changes.
    #[test]
    fn a_stretch_matches_the_whole_field() {
        for samples in [33_usize, 257, 1_025, 1_300] {
            let mut heights: Vec<i16> = (0..samples * samples).map(|index| ((index * 7919) % 613) as i16).collect();
            let before = relief_levels(&HeightField::new(samples, heights.clone(), 20.0, 0.25));
            let area = Area { min: [samples / 2, samples - 6], max: [samples / 2 + 9, samples - 1] };
            for y in area.min[1]..=area.max[1] {
                for x in area.min[0]..=area.max[0] {
                    heights[y * samples + x] += 300;
                }
            }
            let ground = HeightField::new(samples, heights, 20.0, 0.25);
            let (whole, part) = (relief_levels(&ground), relief_area(&ground, area));
            assert_eq!(whole.len(), part.len());
            for ((whole, part), before) in whole.iter().zip(&part).zip(&before) {
                assert!(samples < 200 || part.texels.len() * 4 < whole.texels.len(), "only a stretch of it");
                let side = whole.size[0] as usize;
                let mut patched: Vec<u16> = before.texels.clone();
                for (row, texels) in part.texels.chunks_exact((part.size[0] as usize * 4).max(1)).enumerate() {
                    let start = ((part.origin[1] as usize + row) * side + part.origin[0] as usize) * 4;
                    patched[start..start + texels.len()].copy_from_slice(texels);
                }
                assert!(patched == whole.texels, "{samples} samples, a size of {side}");
            }
        }
    }
}
