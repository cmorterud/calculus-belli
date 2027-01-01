//! Islands maps: home islands across a sea of small ones. Scattered Isles is one.

use super::*;

/// An Islands map (GAME_SPECIFICATION.md §17.3) from its settings: each team on a large home
/// island at one end of the map, west or east, long from north to south with rounded ends, and
/// a sea between them dotted with small islands, one of them in the middle. There is no land
/// route between the home islands: ships, aircraft, hovercraft, and seabed walkers cross. Ships
/// sail all the way round a home island on any but the smallest maps. Home islands hold most
/// deposits, and the small islands the contested ones. It is its own image in both mirrors. Each
/// home island has two start sites either side of its middle, and on a map for eight players
/// two more toward its ends; on a map for six, two toward its ends and one in its middle. A
/// 2v2, 3v3 or 4v4 fills each team's island, and a 1v1 uses the two furthest apart, at opposite
/// ends of the two islands.
pub fn islands(settings: &MapSettings) -> MapData {
    const WATER_UNITS: i32 = 140;
    /// How far a home island's shore takes to go down to the sea floor, in cells, whatever the
    /// map's size: any shorter and it would be too steep to walk down.
    const SHORE: i32 = 26;
    /// Shores are worked out in sixteenths of a cell, as a Central Lake's is.
    const FINE: i32 = 16;
    assert_eq!(settings.kind, "islands", "{} is not an Islands map", settings.id);
    let cells = (settings.size_km as i32 * 1024 / TERRAIN_CELL_UNITS) as usize;
    let mut draft = Draft::new(cells, settings.seed, 300);
    let (broad, middling, fine) = relief(&settings.terrain);
    draft.hills(80, broad);
    draft.hills(24, middling);
    draft.hills(8, fine);
    let last = cells as i32;
    let middle = last / 2;
    // Sizes are for 20 km, and scale with the map.
    let scale = |value: i32| value * last / 1024;
    // A home island: its axis runs north to south, 18.5% of the way in from its end of the map;
    // at the water's edge it is a quarter of the map wide and 82% of it long, about a fifth of
    // the map's area. Its level ground stops short of the water's edge by the beach, and on a
    // small map, where that would leave too little, it is as wide as a base needs.
    const BEACH: i32 = 20;
    let axis = last * 185 / 1000;
    let half_width = (last * 125 / 1000 - BEACH).max(24);
    let half_length = (last * 41 / 100 - BEACH).max(half_width + 8);
    // How far from the middle row its sides run before its end rounds off.
    let straight = half_length - half_width;
    // Its two long shores, the one facing the map's edge and the one facing the sea between,
    // wander in and out, smoothly and each its own way, by how far along from the middle row a
    // sample is: the same north and south of it, and on both islands, so that the map stays
    // fair. Both are back at the island's plain width where its end rounds off.
    let sway = scale(16).max(2);
    let (steps, spacing) = (4, (straight / 4).max(4));
    let shore_line = |rng: &mut SimRng| {
        let mut points: Vec<i32> = (0..steps + 2).map(|_| rng.below((sway * FINE) as u32 * 2 + 1) as i32 - sway * FINE).collect();
        points[steps as usize] = 0;
        points[steps as usize + 1] = 0;
        // No further in or out from one point to the next than two fifths of the way between.
        gentle(&mut points, spacing * FINE * 2 / 5, &[steps as usize, steps as usize + 1]);
        eased(&points, steps * spacing + 1, spacing)
    };
    let (outer, inner) = (shore_line(&mut draft.rng), shore_line(&mut draft.rng));
    // How far outside a home island's shore a sample is, in sixteenths of a cell: less than
    // nothing on the island.
    let off_home = |x: i32, y: i32| {
        // From the island's axis toward the sea between the islands, or, below nothing, toward
        // its end of the map.
        let seaward = (middle - axis) - (x - middle).abs();
        let along = (y - middle).abs();
        let past = (along - straight).max(0);
        let line = if seaward >= 0 { &inner } else { &outer };
        isqrt((seaward * seaward + past * past) * FINE * FINE) - half_width * FINE - line[along.min(steps * spacing) as usize]
    };
    let floor = (WATER_UNITS - SEA_DEPTH_UNITS) << HEIGHT_FRAC_BITS;
    for y in 0..=last {
        for x in 0..=last {
            let out = off_home(x, y);
            let land = if out <= 0 { 256 } else if out < SHORE * FINE { 256 * (SHORE * FINE - out) / (SHORE * FINE) } else { 0 };
            let height = &mut draft.heights[y as usize * draft.samples + x as usize];
            *height = ((i32::from(*height) * land + floor * (256 - land)) / 256) as i16;
        }
    }
    // The small islands, low and flat, with shores gentle enough for hovercraft to climb: the
    // largest in the middle of the map, and the rest scattered over the sea between the home
    // islands, more of them with less water, each with its images in both mirrors.
    let (island_rise, island_shore) = (80, 8);
    // East of this, on the west half, the sea floor is flat.
    let sea_from = axis + half_width + sway + SHORE;
    let center_size = scale(34).max(10);
    let center_island = middle - center_size - island_shore > sea_from;
    if center_island {
        draft.disc((middle, middle), center_size, island_shore, island_rise);
    }
    let apart = |a: (i32, i32), b: (i32, i32)| isqrt((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2));
    let wanted_isles = (if settings.water == "lots" { 4 } else { 7 } * last / 1024).max(1) as usize;
    let mut isles: Vec<((i32, i32), i32)> = Vec::new();
    for _ in 0..2_000 {
        if isles.len() == wanted_isles {
            break;
        }
        let size = scale(14 + draft.rng.below(13) as i32).max(6);
        let reach = size + island_shore + 2;
        let (west, east, north, south) = (sea_from + reach, middle - reach - 2, reach + 4, middle - reach - 2);
        if west >= east || north >= south {
            continue;
        }
        let at = (west + draft.rng.below((east - west) as u32) as i32, north + draft.rng.below((south - north) as u32) as i32);
        let room = 2 * island_shore + scale(20);
        if apart(at, (middle, middle)) < size + center_size + room || isles.iter().any(|&(other, other_size)| apart(at, other) < size + other_size + room) {
            continue;
        }
        draft.disc_four(at, size, island_shore, island_rise);
        isles.push((at, size));
    }
    // The start sites, on each island's axis: one either side of its middle, and on a map for
    // eight players another toward each end.
    let inner_site = (axis, middle - half_length * 30 / 100);
    let outer_site = (axis, middle - half_length * 72 / 100);
    let sites: Vec<(i32, i32)> = match settings.players {
        0..=4 => vec![inner_site],
        5..=6 => vec![outer_site],
        _ => vec![inner_site, outer_site],
    };
    // On a map for six players, the middle of each island, between its two ends' sites. It is on
    // the middle row, so it has two images rather than four.
    let middle_site = (settings.players == 6).then_some((axis, middle));
    // Outcrops on the home islands, well in from their shores, clear of the start sites, and
    // never on the strip down an island's axis, which joins its sites whatever else is there.
    let clear = scale(88).max(30);
    let outcrops = match settings.terrain.as_str() {
        "flat" => 0,
        "rugged" => scale(24),
        _ => scale(12),
    };
    let mut placed = 0;
    for _ in 0..600 {
        if placed == outcrops {
            break;
        }
        let cell = (axis - half_width + draft.rng.below(half_width as u32 * 2) as i32, middle - half_length + draft.rng.below(half_length as u32) as i32);
        if off_home(cell.0, cell.1) > -14 * FINE || (cell.0 - axis).abs() < scale(30).max(12) || sites.iter().chain(&middle_site).any(|&site| chebyshev(cell, site) < clear + 12) {
            continue;
        }
        let (size, height) = (3 + draft.rng.below(6) as i32, 30 + draft.rng.below(40) as i32);
        draft.disc_four(cell, size, 2, height);
        placed += 1;
    }
    for &site in sites.iter().chain(&middle_site) {
        for image in draft.images(site) {
            draft.flatten(image, scale(60).max(22));
        }
    }
    draft.symmetrize_four();

    let blocked = draft.blocked(WATER_UNITS << HEIGHT_FRAC_BITS);
    let mut layout = Layout { cells: last, blocked: &blocked, deposits: Vec::new(), vents: Vec::new(), scenery: Vec::new() };
    // Each start site has four deposits, and a vent a short walk away.
    for &site in &sites {
        for offset in [(-6, -4), (5, -6), (-4, 7), (7, 5)] {
            layout.deposit_four((site.0 + offset.0, site.1 + offset.1));
        }
        let _ = (0..6).find(|step| layout.vent_four((site.0 + 14 + step * 2, site.1 - 14)));
    }
    // The one in the middle has six deposits, and no vent, which its neighbors have.
    if let Some(site) = middle_site {
        for offset in [(-6, -4), (5, -6), (-1, -10)] {
            layout.deposit_four((site.0 + offset.0, site.1 + offset.1));
        }
    }
    // The small islands hold the contested deposits: four on the middle one, and one on each of
    // the others, or two on the larger ones of a rich map.
    if center_island {
        layout.deposit_four((middle - 3, middle - 4));
    }
    for &(at, size) in &isles {
        layout.deposit_four((at.0 - 1, at.1 - 1));
        if settings.resources == "rich" && size >= scale(20).max(9) {
            layout.deposit_four((at.0 + 2, at.1 + 1));
        }
    }
    // Expansions and more vents on the home islands, more or fewer by the map's resources and
    // by its length, as the small islands are, so that the home islands always hold more
    // deposits than the small ones do.
    let (wanted_deposits, wanted_vents) = match settings.resources.as_str() {
        "sparse" => (4, 0),
        "rich" => (12, 2),
        _ => (8, 1),
    };
    let by_length = |count: i32| if count == 0 { 0 } else { (count * last / 1024).max(1) };
    let by_area = |count: i32| if count == 0 { 0 } else { (count * last / 1024 * last / 1024).max(1) };
    let site_cells: Vec<(i32, i32)> = sites.iter().chain(&middle_site).flat_map(|&site| layout.images(site)).collect();
    let near_site = |cell: (i32, i32), cells: i32| site_cells.iter().any(|&site| chebyshev(cell, site) <= cells);
    // A cell on the west island's north half, somewhere.
    let somewhere = |rng: &mut SimRng| (axis - half_width + rng.below(half_width as u32 * 2) as i32, middle - half_length + rng.below(half_length as u32) as i32);
    let ashore = |cell: (i32, i32)| off_home(cell.0, cell.1) < -8 * FINE;
    let mut expansions = 0;
    for _ in 0..4_000 {
        if expansions == by_length(wanted_deposits) {
            break;
        }
        let cell = somewhere(&mut draft.rng);
        if !ashore(cell) || near_site(cell, 22) || layout.near_deposit(cell, 14) {
            continue;
        }
        if layout.deposit_four(cell) {
            expansions += 1;
            if draft.rng.below(2) == 0 {
                layout.deposit_four((cell.0 + 2, cell.1 + 1));
            }
        }
    }
    let mut vents = 0;
    for _ in 0..2_000 {
        if vents == by_length(wanted_vents) {
            break;
        }
        let cell = somewhere(&mut draft.rng);
        if ashore(cell) && !near_site(cell, 24) && layout.vent_four(cell) {
            vents += 1;
        }
    }
    // Rock fields and woods on the home islands.
    let amount = match settings.reclaim.as_str() {
        "none" => 0,
        "lots" => 2,
        _ => 1,
    };
    let map = draft.map_units();
    let away = |cell: (i32, i32)| near_site(cell, 26);
    for (kind, groups, per_group, spread) in [(WreckKind::Rock, by_area(12) * amount, 14, 120), (WreckKind::Tree, by_area(20) * amount, 16, 110)] {
        let mut made = 0;
        for _ in 0..groups * 20 {
            if made == groups {
                break;
            }
            let cell = somewhere(&mut draft.rng);
            if ashore(cell) {
                layout.clump_four(&mut draft.rng, kind, cell_point(cell), per_group, spread, &away);
                made += 1;
            }
        }
    }
    // Starts stand in the middle of a cell, as on the other kinds. A site's four images: on the
    // west island or the east, and on its north half or its south.
    let full = fp_int(map);
    let at = |site: (i32, i32), east: bool, south: bool| {
        let low = cell_point(site);
        Vec2Fp::new(if east { full - low.x } else { low.x }, if south { low.y } else { full - low.y })
    };
    // The first team's in the west, the second's in the east, each island's from north to south.
    let mut layouts = Vec::new();
    if settings.players >= 4 {
        let pair = sites[0];
        layouts.push(vec![at(pair, false, false), at(pair, false, true), at(pair, true, false), at(pair, true, true)]);
    }
    if let Some(site) = middle_site {
        // Each of the second team's the image of the first's, turned about the center.
        layouts.push(vec![at(outer_site, false, false), at(site, false, true), at(outer_site, false, true), at(outer_site, true, true), at(site, true, false), at(outer_site, true, false)]);
    }
    if settings.players > 6 {
        let island = |east: bool| [at(outer_site, east, false), at(inner_site, east, false), at(inner_site, east, true), at(outer_site, east, true)];
        layouts.push(island(false).into_iter().chain(island(true)).collect());
    }
    // A 1v1 uses the two sites furthest apart: one at the far end of each island.
    let far = *sites.last().expect("a map has a start site");
    let starts = [at(far, false, false), at(far, true, true)];
    let (deposits, vents, scenery) = (layout.deposits, layout.vents, layout.scenery);
    MapData { name: settings.id.clone(), climate: String::new(), map_units: map, heights: draft.heights, blocked, water_level: fp_int(WATER_UNITS), deposits, vents, starts, layouts, scenery, landmarks: Vec::new() }
}
