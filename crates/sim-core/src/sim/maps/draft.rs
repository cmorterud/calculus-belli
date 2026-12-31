//! What the generators draw on: the ground as it is raised and cut (`Draft`), and what is then set
//! out on it (`Layout`). Both make every mark with its image turned about the map's center.

use super::*;

/// A cell whose corners differ by more than this, in sixteenths of a unit, is too steep for land
/// units: 0.75 of height for each unit of ground, the limit maps from files use.
const STEEP: i32 = (TERRAIN_CELL_UNITS * 3 / 4) << HEIGHT_FRAC_BITS;

/// Heights in progress, and the map's own random numbers.
pub(super) struct Draft {
    pub(super) cells: usize,
    pub(super) samples: usize,
    pub(super) heights: Vec<i16>,
    pub(super) rng: SimRng,
}

impl Draft {
    pub(super) fn new(cells: usize, seed: u64, base_units: i32) -> Self {
        let samples = cells + 1;
        let base = (base_units << HEIGHT_FRAC_BITS) as i16;
        Self { cells, samples, heights: vec![base; samples * samples], rng: SimRng::new(seed) }
    }

    pub(super) fn map_units(&self) -> i32 {
        self.cells as i32 * TERRAIN_CELL_UNITS
    }

    /// Smooth hills: lattice points `spacing` cells apart, each up to `amplitude` units up or down.
    pub(super) fn hills(&mut self, spacing: usize, amplitude: i32) {
        add_noise_octave(&mut self.heights, self.samples, spacing, amplitude << HEIGHT_FRAC_BITS, &mut self.rng);
    }

    /// Changes every sample within `radius + edge` cells of a cell, by `amount` units inside
    /// `radius`, and less across the `edge` beyond it. A narrow edge makes a cliff.
    pub(super) fn disc(&mut self, center: (i32, i32), radius: i32, edge: i32, amount: i32) {
        let reach = radius + edge;
        let raw = amount << HEIGHT_FRAC_BITS;
        for y in (center.1 - reach).max(0)..=(center.1 + reach).min(self.cells as i32) {
            for x in (center.0 - reach).max(0)..=(center.0 + reach).min(self.cells as i32) {
                let distance = isqrt((x - center.0).pow(2) + (y - center.1).pow(2));
                let share = if distance <= radius { 256 } else if distance < reach { 256 * (reach - distance) / edge.max(1) } else { 0 };
                let height = &mut self.heights[y as usize * self.samples + x as usize];
                *height = (i32::from(*height) + raw * share / 256).clamp(0, i32::from(i16::MAX)) as i16;
            }
        }
    }

    /// Blends the ground within `radius` cells of a cell toward the height there, flat at the
    /// middle and untouched at the rim, so that a base has room to build.
    pub(super) fn flatten(&mut self, center: (i32, i32), radius: i32) {
        let level = i32::from(self.heights[center.1 as usize * self.samples + center.0 as usize]);
        for y in (center.1 - radius).max(0)..=(center.1 + radius).min(self.cells as i32) {
            for x in (center.0 - radius).max(0)..=(center.0 + radius).min(self.cells as i32) {
                let distance = isqrt((x - center.0).pow(2) + (y - center.1).pow(2));
                if distance >= radius {
                    continue;
                }
                // Fully flat out to two thirds of the way, then easing back to the land.
                let keep = (256 * (distance - radius * 2 / 3) / (radius / 3).max(1)).clamp(0, 256);
                let height = &mut self.heights[y as usize * self.samples + x as usize];
                *height = ((level * (256 - keep) + i32::from(*height) * keep) / 256) as i16;
            }
        }
    }

    /// Makes the hills turn into themselves about the map's center, by averaging each height
    /// with its partner's. Copying one half onto the other would leave a seam of false cliffs
    /// down the middle row, where each sample meets one from the far side of the map.
    pub(super) fn symmetrize(&mut self) {
        let last = self.heights.len() - 1;
        for index in 0..self.heights.len() / 2 {
            let average = ((i32::from(self.heights[index]) + i32::from(self.heights[last - index])) / 2) as i16;
            self.heights[index] = average;
            self.heights[last - index] = average;
        }
    }

    /// A sample's partner, turned about the map's center.
    pub(super) fn turned(&self, sample: (i32, i32)) -> (i32, i32) {
        (self.cells as i32 - sample.0, self.cells as i32 - sample.1)
    }

    /// A disc and its turned partner.
    pub(super) fn disc_pair(&mut self, center: (i32, i32), radius: i32, edge: i32, amount: i32) {
        self.disc(center, radius, edge, amount);
        self.disc(self.turned(center), radius, edge, amount);
    }

    fn corner(&self, x: usize, y: usize) -> i32 {
        i32::from(self.heights[y * self.samples + x])
    }

    /// Cells too steep for land units, or wholly under the water.
    pub(super) fn blocked(&self, water_raw: i32) -> Vec<bool> {
        let mut blocked = vec![false; self.cells * self.cells];
        for y in 0..self.cells {
            for x in 0..self.cells {
                let corners = [self.corner(x, y), self.corner(x + 1, y), self.corner(x, y + 1), self.corner(x + 1, y + 1)];
                let (low, high) = (corners.iter().min().copied().unwrap_or(0), corners.iter().max().copied().unwrap_or(0));
                blocked[y * self.cells + x] = high - low > STEEP || high < water_raw;
            }
        }
        blocked
    }
}

/// A smooth wavy line: `length` values, from points `spacing` apart, each up to `amplitude`
/// either way, eased between with smoothstep.
pub(super) fn smooth_line(rng: &mut SimRng, length: i32, spacing: i32, amplitude: i32) -> Vec<i32> {
    let points: Vec<i32> = (0..length / spacing + 2).map(|_| rng.below(amplitude as u32 * 2 + 1) as i32 - amplitude).collect();
    eased(&points, length, spacing)
}

/// Keeps a wandering shore's points within `most` of their neighbors, leaving the `pinned` ones
/// where they are. A shore that swings in or out faster than about half as far as it runs is,
/// with the fall of the beach, a wedge of ground too steep to cross.
pub(super) fn gentle(points: &mut [i32], most: i32, pinned: &[usize]) {
    for _ in 0..4 {
        for index in 1..points.len() {
            if !pinned.contains(&index) {
                points[index] = points[index].clamp(points[index - 1] - most, points[index - 1] + most);
            }
        }
        for index in (0..points.len() - 1).rev() {
            if !pinned.contains(&index) {
                points[index] = points[index].clamp(points[index + 1] - most, points[index + 1] + most);
            }
        }
    }
}

/// `length` values through points `spacing` apart, eased between with smoothstep, so that the
/// line is level at each point.
pub(super) fn eased(points: &[i32], length: i32, spacing: i32) -> Vec<i32> {
    (0..length)
        .map(|at| {
            let (index, offset) = ((at / spacing) as usize, i64::from(at % spacing));
            let t = (offset << 16) / i64::from(spacing);
            let weight = (t * t * ((3 << 16) - 2 * t)) >> 32;
            let (from, to) = (i64::from(points[index]), i64::from(points[index + 1]));
            (from + (((to - from) * weight) >> 16)) as i32
        })
        .collect()
}

pub(super) fn isqrt(value: i32) -> i32 {
    crate::math::fp::sqrt_wide(crate::math::fp::FpWide::from_num(value.max(0))).to_num::<i32>()
}

impl Draft {
    /// A sample and its images in both mirrors: across the map's middle column, its middle row,
    /// and both. A map with them all is fair for four players, two each side, and turns into
    /// itself about its center as well, for two.
    pub(super) fn images(&self, sample: (i32, i32)) -> [(i32, i32); 4] {
        let last = self.cells as i32;
        [sample, (last - sample.0, sample.1), (sample.0, last - sample.1), (last - sample.0, last - sample.1)]
    }

    /// Makes the heights their own images in both mirrors, by averaging each with its images.
    pub(super) fn symmetrize_four(&mut self) {
        let half = self.cells as i32 / 2;
        for y in 0..=half {
            for x in 0..=half {
                let images = self.images((x, y));
                let index = |(x, y): (i32, i32)| y as usize * self.samples + x as usize;
                let total: i32 = images.iter().map(|&image| i32::from(self.heights[index(image)])).sum();
                for image in images {
                    let at = index(image);
                    self.heights[at] = (total / 4) as i16;
                }
            }
        }
    }

    /// A disc and its images in both mirrors.
    pub(super) fn disc_four(&mut self, center: (i32, i32), radius: i32, edge: i32, amount: i32) {
        for image in self.images(center) {
            self.disc(image, radius, edge, amount);
        }
    }
}

/// Deposits, starts, and scenery placed on the high-row half and turned onto the other.
pub(super) struct Layout<'a> {
    pub(super) cells: i32,
    pub(super) blocked: &'a [bool],
    pub(super) deposits: Vec<(u32, u32)>,
    pub(super) vents: Vec<(u32, u32)>,
    pub(super) scenery: Vec<(WreckKind, Vec2Fp)>,
}

impl Layout<'_> {
    pub(super) fn turned(&self, cell: (i32, i32)) -> (i32, i32) {
        (self.cells - 1 - cell.0, self.cells - 1 - cell.1)
    }

    /// Whether every cell within `margin` of a cell is open ground on the map.
    pub(super) fn open(&self, cell: (i32, i32), margin: i32) -> bool {
        (cell.1 - margin..=cell.1 + margin).all(|y| {
            (cell.0 - margin..=cell.0 + margin).all(|x| (0..self.cells).contains(&x) && (0..self.cells).contains(&y) && !self.blocked[(y * self.cells + x) as usize])
        })
    }

    /// A deposit and its turned partner, if both are on open, level ground.
    pub(super) fn deposit(&mut self, cell: (i32, i32)) -> bool {
        let partner = self.turned(cell);
        if !self.open(cell, 1) || !self.open(partner, 1) || self.deposits.contains(&(cell.0 as u32, cell.1 as u32)) {
            return false;
        }
        self.deposits.push((cell.0 as u32, cell.1 as u32));
        self.deposits.push((partner.0 as u32, partner.1 as u32));
        true
    }

    /// A geothermal vent and its turned partner, if a plant would fit on open, level ground
    /// over both, away from deposits and other vents.
    pub(super) fn vent(&mut self, cell: (i32, i32)) -> bool {
        let partner = self.turned(cell);
        let crowded = |layout: &Self, at: (i32, i32)| {
            layout.near_deposit(at, 3) || layout.vents.iter().any(|&(x, y)| chebyshev((x as i32, y as i32), at) < 12)
        };
        if !self.open(cell, 2) || !self.open(partner, 2) || crowded(self, cell) || crowded(self, partner) {
            return false;
        }
        self.vents.push((cell.0 as u32, cell.1 as u32));
        self.vents.push((partner.0 as u32, partner.1 as u32));
        true
    }

    /// Takes away the deposits, vents and scenery within `cells` of any of these places, to make
    /// room for bases put on ground that was laid out without them. The places come with their
    /// images, so that what is left is as fair as it was.
    pub(super) fn clear(&mut self, places: &[(i32, i32)], cells: i32) {
        let away = |at: (i32, i32)| places.iter().all(|&place| chebyshev(at, place) > cells);
        self.deposits.retain(|&(x, y)| away((x as i32, y as i32)));
        self.vents.retain(|&(x, y)| away((x as i32, y as i32)));
        self.scenery.retain(|(_, at)| away((at.x.to_num::<i32>() / TERRAIN_CELL_UNITS, at.y.to_num::<i32>() / TERRAIN_CELL_UNITS)));
    }

    pub(super) fn near_deposit(&self, cell: (i32, i32), cells: i32) -> bool {
        self.deposits.iter().any(|&(x, y)| (x as i32 - cell.0).abs() <= cells && (y as i32 - cell.1).abs() <= cells)
    }

    /// A clump of scenery around a point, each piece with its turned partner, kept off blocked
    /// ground, away from `avoid`, and clear of deposits.
    pub(super) fn clump(&mut self, rng: &mut SimRng, kind: WreckKind, center: Vec2Fp, count: usize, spread: i32, avoid: &dyn Fn((i32, i32)) -> bool) {
        let map = fp_int(self.cells * TERRAIN_CELL_UNITS);
        let mut placed = 0;
        for _ in 0..count * 4 {
            if placed == count {
                break;
            }
            let offset = |rng: &mut SimRng| rng.range_fp(fp_int(-spread), fp_int(spread));
            let (dx, dy) = (offset(rng), offset(rng));
            if i64::from(dx.to_num::<i32>()).pow(2) + i64::from(dy.to_num::<i32>()).pow(2) > i64::from(spread).pow(2) {
                continue;
            }
            let point = Vec2Fp::new(center.x + dx, center.y + dy);
            if point.x <= Fp::ZERO || point.y <= Fp::ZERO || point.x >= map || point.y >= map {
                continue;
            }
            let cell = ((point.x.to_num::<i32>()) / TERRAIN_CELL_UNITS, (point.y.to_num::<i32>()) / TERRAIN_CELL_UNITS);
            if !self.open(cell, 0) || avoid(cell) || self.near_deposit(cell, 2) {
                continue;
            }
            self.scenery.push((kind, point));
            self.scenery.push((kind, Vec2Fp::new(map - point.x, map - point.y)));
            placed += 1;
        }
    }
}

/// One vent near the start, as close to `near` from it as fits, and the rest anywhere on the
/// high half that `allowed` accepts, each with its turned partner.
pub(super) fn place_vents(layout: &mut Layout<'_>, rng: &mut SimRng, start: (i32, i32), near: (i32, i32), count: usize, allowed: &dyn Fn((i32, i32)) -> bool) {
    let home = (0..6).find_map(|step| {
        let at = (start.0 + near.0 + step * 2, start.1 + near.1);
        layout.vent(at).then_some(at)
    });
    let mut placed = usize::from(home.is_some());
    let half = layout.cells / 2;
    for _ in 0..3_000 {
        if placed == count {
            break;
        }
        let cell = (16 + rng.below(layout.cells as u32 - 32) as i32, half + 8 + rng.below(half as u32 - 24) as i32);
        if allowed(cell) && layout.vent(cell) {
            placed += 1;
        }
    }
}

impl Layout<'_> {
    /// A cell and its images in both mirrors.
    pub(super) fn images(&self, cell: (i32, i32)) -> [(i32, i32); 4] {
        let last = self.cells - 1;
        [cell, (last - cell.0, cell.1), (cell.0, last - cell.1), (last - cell.0, last - cell.1)]
    }

    /// A deposit and its images in both mirrors, if all are on open, level ground.
    pub(super) fn deposit_four(&mut self, cell: (i32, i32)) -> bool {
        let images = self.images(cell);
        if images.iter().any(|&image| !self.open(image, 1) || self.deposits.contains(&(image.0 as u32, image.1 as u32))) {
            return false;
        }
        self.deposits.extend(images.iter().map(|&(x, y)| (x as u32, y as u32)));
        true
    }

    /// A geothermal vent and its images in both mirrors, if a plant fits over each, away from
    /// deposits and other vents.
    pub(super) fn vent_four(&mut self, cell: (i32, i32)) -> bool {
        let images = self.images(cell);
        let crowded = |layout: &Self, at: (i32, i32)| layout.near_deposit(at, 3) || layout.vents.iter().any(|&(x, y)| chebyshev((x as i32, y as i32), at) < 12);
        if images.iter().any(|&image| !self.open(image, 2) || crowded(self, image)) {
            return false;
        }
        self.vents.extend(images.iter().map(|&(x, y)| (x as u32, y as u32)));
        true
    }

    /// A clump of scenery around a point, each piece with its images in both mirrors, kept off
    /// blocked ground, away from `avoid`, and clear of deposits.
    pub(super) fn clump_four(&mut self, rng: &mut SimRng, kind: WreckKind, center: Vec2Fp, count: usize, spread: i32, avoid: &dyn Fn((i32, i32)) -> bool) {
        let map = fp_int(self.cells * TERRAIN_CELL_UNITS);
        let mut placed = 0;
        for _ in 0..count * 4 {
            if placed == count {
                break;
            }
            let offset = |rng: &mut SimRng| rng.range_fp(fp_int(-spread), fp_int(spread));
            let (dx, dy) = (offset(rng), offset(rng));
            let point = Vec2Fp::new(center.x + dx, center.y + dy);
            if point.x <= Fp::ZERO || point.y <= Fp::ZERO || point.x >= map || point.y >= map {
                continue;
            }
            let cell = ((point.x.to_num::<i32>()) / TERRAIN_CELL_UNITS, (point.y.to_num::<i32>()) / TERRAIN_CELL_UNITS);
            if self.images(cell).iter().any(|&image| !self.open(image, 0) || avoid(image) || self.near_deposit(image, 2)) {
                continue;
            }
            for image in [point, Vec2Fp::new(map - point.x, point.y), Vec2Fp::new(point.x, map - point.y), Vec2Fp::new(map - point.x, map - point.y)] {
                self.scenery.push((kind, image));
            }
            placed += 1;
        }
    }
}

pub(super) fn cell_point(cell: (i32, i32)) -> Vec2Fp {
    Vec2Fp::new(fp_int(cell.0 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2), fp_int(cell.1 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2))
}

pub(super) fn chebyshev(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}
