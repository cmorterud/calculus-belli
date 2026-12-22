//! The ground's patterns, made once when the renderer starts, so that the shaders look them up
//! instead of working them out for every pixel of every frame. Both tile with no seam.
//!
//! `pattern_levels` is the ground seen from play height, a few dozen units across: what it looks
//! like lit from where the sun stands (`light`), so that its bumps have a bright side and a dark
//! side at no cost while drawing. A pattern a channel, each centred on 128:
//!
//! - red: grass, in tussocks;
//! - green: soil, clods with cracks between and pebbles lying on it;
//! - blue: rock, in broken blocks, lit from above, as a cliff's face is seen from the side;
//! - alpha: how high the ground stands there, for ragged edges where one kind meets another.
//!
//! `field_levels` is where each kind of ground lies, over a stretch of country. Its values are
//! evened out, as many of each from 0 to 255, so that a kind drawn above 0.9 covers a tenth of
//! the land:
//!
//! - red: patches of lighter and darker growth;
//! - green: what grows: open meadow at one end, scrub at the other;
//! - blue: how worn the ground is: gravel at one end, bare earth at the other;
//! - alpha: small blotches.

use super::detail::{smaller_levels, DetailLevel, Wrapping};

/// Texels a side of either texture.
pub const GROUND_SIDE: usize = 512;

/// Smooth noise at several sizes, each finer one weighing `fall` of the one before: from 0 to 1,
/// about a half on average. Worked out once for every texel, a row at a time, and looked up after
/// that, which is several times quicker than working it out wherever it is wanted.
struct Fractal {
    texels: Vec<f32>,
}

impl Fractal {
    fn new(cells: &[usize], fall: f32, seed: u32) -> Self {
        let mut texels = vec![0.0_f32; GROUND_SIDE * GROUND_SIDE];
        let whole: f32 = (0..cells.len()).map(|index| fall.powi(index as i32)).sum();
        for (index, &count) in cells.iter().enumerate() {
            let weight = fall.powi(index as i32) / whole;
            Wrapping::new(count, seed + index as u32 * 7919).add_to(&mut texels, GROUND_SIDE, weight);
        }
        Self { texels }
    }

    fn at(&self, u: f32, v: f32) -> f32 {
        let side = GROUND_SIDE as f32;
        // Shifted up by whole copies, so that cutting off the fraction rounds down.
        let (x, y) = ((u + 4.0) * side, (v + 4.0) * side);
        let (cx, cy) = (x as usize, y as usize);
        let (tx, ty) = (x - cx as f32, y - cy as f32);
        let texel = |x: usize, y: usize| self.texels[(y % GROUND_SIDE) * GROUND_SIDE + x % GROUND_SIDE];
        let near = texel(cx, cy) + (texel(cx + 1, cy) - texel(cx, cy)) * tx;
        let far = texel(cx, cy + 1) + (texel(cx + 1, cy + 1) - texel(cx, cy + 1)) * tx;
        near + (far - near) * ty
    }
}

/// Points scattered one to a cell of a wrapping grid, for stones, clods and blocks.
struct Scattered {
    across: usize,
    along: usize,
    points: Vec<[f32; 3]>,
}

/// The nearest scattered point: how far off it is and the next one is, in cells, and a random
/// value of its own.
struct Nearest {
    first: f32,
    second: f32,
    value: f32,
}

impl Scattered {
    fn new(across: usize, along: usize, seed: u32) -> Self {
        let mut state = seed.max(1);
        let mut random = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as f32 / u32::MAX as f32
        };
        Self { across, along, points: (0..across * along).map(|_| [random(), random(), random()]).collect() }
    }

    fn nearest(&self, u: f32, v: f32) -> Nearest {
        let (x, y) = ((u - u.floor()) * self.across as f32, (v - v.floor()) * self.along as f32);
        let (cx, cy) = (x as usize, y as usize);
        // The cell before, this one, and the next, round the far side of the grid if need be.
        let beside = |cell: usize, cells: usize| [(cell + cells - 1) % cells, cell % cells, (cell + 1) % cells];
        let (columns, rows) = (beside(cx, self.across), beside(cy, self.along));
        let (into_x, into_y) = (x - cx as f32 + 1.0, y - cy as f32 + 1.0);
        let mut found = Nearest { first: f32::MAX, second: f32::MAX, value: 0.0 };
        for (dy, &row) in rows.iter().enumerate() {
            for (dx, &column) in columns.iter().enumerate() {
                let [px, py, value] = self.points[row * self.across + column];
                let (away_x, away_y) = (dx as f32 + px - into_x, dy as f32 + py - into_y);
                let away = away_x * away_x + away_y * away_y;
                if away < found.first {
                    found = Nearest { first: away, second: found.first, value };
                } else if away < found.second {
                    found.second = away;
                }
            }
        }
        Nearest { first: found.first.sqrt(), second: found.second.sqrt(), value: found.value }
    }
}

/// A picture of one value a texel, `GROUND_SIDE` a side, from what `value` gives across it.
fn picture(value: impl Fn(f32, f32) -> f32) -> Vec<f32> {
    let side = GROUND_SIDE;
    (0..side * side).map(|index| value((index % side) as f32 / side as f32, (index / side) as f32 / side as f32)).collect()
}

/// How a surface with these heights looks lit from `light` across it: bright where it faces the
/// light and dark where it faces away, by `relief`, and darker the lower it lies, by `depth`.
fn lit(heights: &[f32], light: [f32; 2], relief: f32, depth: f32) -> Vec<f32> {
    let side = GROUND_SIDE as isize;
    let length = light[0].hypot(light[1]).max(1e-4);
    let mean = heights.iter().sum::<f32>() / heights.len() as f32;
    let at = |x: isize, y: isize| heights[(y.rem_euclid(side) * side + x.rem_euclid(side)) as usize];
    (0..side * side)
        .map(|index| {
            let (x, y) = (index % side, index / side);
            let east = at(x + 1, y) - at(x - 1, y);
            let north = at(x, y + 1) - at(x, y - 1);
            let towards = -(east * light[0] + north * light[1]) / length;
            towards * relief + (at(x, y) - mean) * depth
        })
        .collect()
}

/// The same values spread evenly from 0 to 1, in the same order.
fn evened(values: &[f32]) -> Vec<f32> {
    const BINS: usize = 4096;
    let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |(low, high), &value| (low.min(value), high.max(value)));
    let bin = |value: f32| (((value - low) / (high - low).max(1e-6) * BINS as f32) as usize).min(BINS - 1);
    let mut below = vec![0_u32; BINS + 1];
    for &value in values {
        below[bin(value) + 1] += 1;
    }
    for index in 0..BINS {
        below[index + 1] += below[index];
    }
    values.iter().map(|&value| below[bin(value)] as f32 / values.len() as f32).collect()
}

/// Four pictures as one texture and its smaller copies, from values about 0 (`-1` to `1`).
fn packed(channels: [Vec<f32>; 4]) -> Vec<DetailLevel> {
    let texels = (0..GROUND_SIDE * GROUND_SIDE).map(|index| std::array::from_fn(|channel| channels[channel][index])).collect();
    smaller_levels(texels, GROUND_SIDE)
}

/// The ground from play height (see the module), lit from `light`, as `sight::LIGHT` gives it.
pub fn pattern_levels(light: [f32; 3]) -> Vec<DetailLevel> {
    let sun = [light[0], light[1]];
    let swell = Fractal::new(&[5, 11, 23, 47, 97, 191], 0.62, 101);
    let warp = Fractal::new(&[7, 17, 37], 0.6, 211);

    // Tussocks of grass, round tops crowding one another over rolling ground.
    let tufts = Scattered::new(46, 46, 307);
    let small_tufts = Scattered::new(101, 101, 311);
    let grass = picture(|u, v| {
        let bend = (warp.at(u, v) - 0.5) * 0.05;
        let tuft = 1.0 - tufts.nearest(u + bend, v - bend).first.min(1.0);
        let small = 1.0 - small_tufts.nearest(u - bend, v + bend).first.min(1.0);
        swell.at(u, v) * 1.5 + tuft * tuft * 0.32 + small * 0.12
    });

    // Clods split by cracks, with pebbles lying on some of them.
    let clods = Scattered::new(27, 27, 401);
    let stones = Scattered::new(74, 74, 409);
    let soil = picture(|u, v| {
        let bend = (warp.at(v, u) - 0.5) * 0.09;
        let clod = clods.nearest(u + bend, v + bend);
        let crack = ((clod.second - clod.first) * 7.0).min(1.0);
        let stone = stones.nearest(u, v);
        let pebble = if stone.value > 0.72 { (0.36 - stone.first).max(0.0).sqrt() * 0.55 } else { 0.0 };
        swell.at(v, u) * 1.2 + crack * 0.11 + clod.value * 0.1 + pebble
    });

    // Rock broken into blocks, longer up than across, each standing out by its own amount, in
    // two sizes, with a rough face.
    let blocks = Scattered::new(9, 6, 503);
    let chips = Scattered::new(31, 23, 509);
    let rock = picture(|u, v| {
        let bend = (warp.at(u, v) - 0.5) * 0.14;
        let block = blocks.nearest(u + bend, v + bend * 0.5);
        let chip = chips.nearest(u - bend * 0.6, v + bend * 0.6);
        let split = ((block.second - block.first) * 9.0).min(1.0);
        let chipped = ((chip.second - chip.first) * 6.0).min(1.0);
        block.value * 0.6 + split * 0.16 + chip.value * 0.26 + chipped * 0.05 + swell.at(u, v) * 0.9
    });

    let height = evened(&picture(|u, v| swell.at(u + 0.31, v + 0.57)));
    packed([
        lit(&grass, sun, 5.0, 0.55),
        lit(&soil, sun, 4.2, 0.75),
        lit(&rock, [0.55, 0.85], 3.4, 0.55),
        height.into_iter().map(|value| value * 2.0 - 1.0).collect(),
    ])
}

/// Where each kind of ground lies (see the module).
pub fn field_levels() -> Vec<DetailLevel> {
    let warp_x = Fractal::new(&[4, 9, 19, 41], 0.6, 601);
    let warp_y = Fractal::new(&[4, 9, 19, 41], 0.6, 607);
    let bent = |noise: &Fractal, bend: f32| {
        evened(&picture(|u, v| noise.at(u + (warp_x.at(u, v) - 0.5) * bend, v + (warp_y.at(u, v) - 0.5) * bend)))
    };
    let growth = bent(&Fractal::new(&[6, 13, 29, 61, 127], 0.6, 613), 0.1);
    let kinds = bent(&Fractal::new(&[5, 11, 23, 53, 113], 0.52, 617), 0.22);
    let worn = bent(&Fractal::new(&[7, 15, 31, 67, 131], 0.55, 619), 0.26);
    let blotches = bent(&Fractal::new(&[31, 67, 137], 0.7, 631), 0.05);
    packed([growth, kinds, worn, blotches].map(|channel| channel.into_iter().map(|value| value * 2.0 - 1.0).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: [f32; 3] = super::super::sight::LIGHT;

    fn channel(level: &DetailLevel, channel: usize) -> Vec<f32> {
        level.texels.chunks(4).map(|texel| f32::from(texel[channel])).collect()
    }

    #[test]
    fn each_pattern_is_centred_and_varies() {
        let level = &pattern_levels(LIGHT)[0];
        for index in 0..4 {
            let values = channel(level, index);
            let mean = values.iter().sum::<f32>() / values.len() as f32;
            let spread = (values.iter().map(|value| (value - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt();
            assert!((mean - 128.0).abs() < 8.0, "channel {index} is centred near 128: {mean}");
            assert!(spread > 10.0, "channel {index} has some pattern: {spread}");
        }
    }

    #[test]
    fn a_tenth_of_the_country_lies_above_nine_tenths_of_each_field() {
        let level = &field_levels()[0];
        for index in 0..4 {
            let values = channel(level, index);
            let share = values.iter().filter(|&&value| value > 0.9 * 255.0).count() as f32 / values.len() as f32;
            assert!((share - 0.1).abs() < 0.02, "channel {index}: {share}");
        }
    }

    #[test]
    fn they_tile_with_no_seam() {
        for level in [&pattern_levels(LIGHT)[0], &field_levels()[0]] {
            let side = level.side as usize;
            for index in 0..4 {
                let values = channel(level, index);
                let step = |x: usize, next: usize| (0..side).map(|y| (values[y * side + x] - values[y * side + next]).abs()).sum::<f32>() / side as f32;
                let inside = (0..side - 1).map(|x| step(x, x + 1)).fold(0.0, f32::max);
                assert!(step(side - 1, 0) <= inside * 1.2, "channel {index} jumps at its seam");
            }
        }
    }
}
