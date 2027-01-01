//! Central Lake maps: a lake ringed by land. Stillwater is one.

use super::*;

/// A Central Lake map (GAME_SPECIFICATION.md §17.3) from its settings: a lake in the middle,
/// inside a ring of land narrowest at the middle of each side and widest in the corners, where
/// the starts are. Land armies go round the lake either way; ships and hovercraft cross it, and
/// only they reach the islands in it, which hold deposits. It is its own image in both mirrors,
/// so that its four starts are all alike: in 1v1 two opposite corners, and in 2v2 each team the
/// two corners of one shore, west or east, with the lake between the teams. The richest
/// deposits on land are on the narrow ground north and south of the lake, between the teams.
/// For six players each team also has the middle of its own shore, between its two corners: the
/// rest of the map is the one it is for four.
pub fn central_lake(settings: &MapSettings) -> MapData {
    const WATER_UNITS: i32 = 140;
    /// How far a shore takes to go down from the land to the lake's floor, in cells, whatever
    /// the map's size: any shorter and it would be too steep to walk down.
    const SHORE: i32 = 26;
    /// The least land left between the lake and the map's edge, in cells.
    const NECK: i32 = 28;
    assert_eq!(settings.kind, "central_lake", "{} is not a Central Lake map", settings.id);
    let cells = (settings.size_km as i32 * 1024 / TERRAIN_CELL_UNITS) as usize;
    let mut draft = Draft::new(cells, settings.seed, 300);
    let (broad, middling, fine) = relief(&settings.terrain);
    draft.hills(80, broad);
    draft.hills(24, middling);
    draft.hills(8, fine);
    let last = cells as i32;
    let middle = last / 2;
    // Sizes are for 10 km, and scale with the map.
    let scale = |value: i32| value * last / 512;
    // The lake: about two fifths of the map with lots of water and a quarter with some, by how
    // far its floor reaches from the middle; the water's edge is a little way up its shore. On a
    // small map it is no wider than leaves a neck of land at the middle of each side.
    let sway = scale(24);
    let wide = last * if settings.water == "lots" { 345 } else { 270 } / 1000;
    let radius = wide.min(middle - SHORE - NECK);
    // Its shore wanders in and out round it, smoothly, the same in every quarter of the map, so
    // that it stays fair while looking natural: by how far round its quarter a sample is, from
    // the middle row to the middle column. It keeps to its plain width where the quarters meet,
    // at the middle of each side, so that the necks of land there are as wide on every map. The
    // shore is worked out in sixteenths of a cell: in whole cells it stepped a cell in or out
    // from one sample to the next, and each step was a line of ground too steep to cross.
    const FINE: i32 = 16;
    // Three points a quarter, each no further in or out than its neighbors than two fifths of
    // the way between them along the shore where they are closest, at the middle of a side.
    let (steps, spacing) = (3, scale(320).max(64));
    let mut points: Vec<i32> = (0..steps + 2).map(|_| draft.rng.below((sway * FINE) as u32 * 2 + 1) as i32 - sway * FINE).collect();
    points[0] = 0;
    points[steps as usize] = 0;
    points[steps as usize + 1] = 0;
    gentle(&mut points, radius * FINE * 2 / (5 * steps), &[0, steps as usize, steps as usize + 1]);
    let wander = eased(&points, steps * spacing + 1, spacing);
    let reach = |dx: i32, dy: i32| {
        let (across, along) = (dx.abs(), dy.abs());
        let round = if across + along == 0 { 0 } else { along * steps * spacing / (across + along) };
        radius * FINE + wander[round as usize]
    };
    let from_middle = |at: (i32, i32)| isqrt((at.0 - middle).pow(2) + (at.1 - middle).pow(2));
    let floor = (WATER_UNITS - SEA_DEPTH_UNITS) << HEIGHT_FRAC_BITS;
    let furthest = radius + sway + SHORE;
    for y in (middle - furthest).max(0)..=(middle + furthest).min(last) {
        for x in (middle - furthest).max(0)..=(middle + furthest).min(last) {
            let (dx, dy) = (x - middle, y - middle);
            let out = isqrt((dx * dx + dy * dy) * FINE * FINE) - reach(dx, dy);
            let depth = if out <= 0 { 256 } else if out < SHORE * FINE { 256 * (SHORE * FINE - out) / (SHORE * FINE) } else { 0 };
            let height = &mut draft.heights[y as usize * draft.samples + x as usize];
            *height = ((i32::from(*height) * (256 - depth) + floor * depth) / 256) as i16;
        }
    }
    // Islands: one in the middle of the lake and one out in each quarter of it, low and flat,
    // with shores gentle enough for hovercraft to climb.
    let (island_rise, island_shore) = (80, 8);
    let islet = radius * 55 / 100 * 181 / 256;
    draft.disc((middle, middle), scale(12).max(8), island_shore, island_rise);
    draft.disc_four((middle - islet, middle - islet), scale(8).max(6), island_shore, island_rise);
    // The starts, in the corners. Around each, and in a lane round the lake's shore, the land is
    // kept clear of outcrops, and the two overlap, so that no outcrops wall a start off from the
    // way round.
    let start = (scale(58), scale(58));
    // On a map for eight players, another on each shore between a corner and the middle of the
    // side, halfway from the map's edge to the lake.
    let between = ((middle - radius - SHORE) / 2, middle - scale(90));
    let sites: Vec<(i32, i32)> = if settings.players > 6 { vec![start, between] } else { vec![start] };
    // On a map for six, the middle of the shore between a team's two corners, on the narrow
    // ground there. It is on the middle row, so it has two images rather than four.
    let shore_middle = (settings.players == 6).then_some(((middle - radius - SHORE) / 2, middle));
    let clear = scale(44).max(30);
    let lane = radius + sway + SHORE + 24;
    let outcrops = match settings.terrain.as_str() {
        "flat" => 0,
        "rugged" => scale(10),
        _ => scale(5),
    };
    let mut placed = 0;
    for _ in 0..400 {
        if placed == outcrops {
            break;
        }
        let cell = (8 + draft.rng.below((middle - 8) as u32) as i32, 8 + draft.rng.below((middle - 8) as u32) as i32);
        if from_middle(cell) < lane + 12 || sites.iter().any(|&site| chebyshev(cell, site) < clear + 12) {
            continue;
        }
        let (size, height) = (3 + draft.rng.below(6) as i32, 30 + draft.rng.below(40) as i32);
        draft.disc_four(cell, size, 2, height);
        placed += 1;
    }
    for &site in &sites {
        for image in draft.images(site) {
            draft.flatten(image, scale(30).max(22));
        }
    }
    if let Some(site) = shore_middle {
        draft.flatten(site, 30);
        draft.flatten(draft.turned(site), 30);
    }
    draft.symmetrize_four();

    let blocked = draft.blocked(WATER_UNITS << HEIGHT_FRAC_BITS);
    let mut layout = Layout { cells: last, blocked: &blocked, deposits: Vec::new(), vents: Vec::new(), scenery: Vec::new() };
    // Each base has four deposits.
    for &site in &sites {
        for offset in [(-6, -4), (5, -6), (-4, 7), (7, 5)] {
            layout.deposit_four((site.0 + offset.0, site.1 + offset.1));
        }
    }
    // The necks, the narrow ground at the middle of each side, halfway from the map's edge to
    // the shore: four deposits on each of the two between the teams, north and south of the
    // lake, and two on each of the two between teammates.
    let neck = (middle - radius - SHORE) / 2;
    layout.deposit_four((middle - scale(8).max(5), neck));
    layout.deposit_four((middle - scale(22).max(12), neck + 2));
    layout.deposit_four((neck, middle - scale(8).max(5)));
    // The islands: four on the middle one, and one on each of the others.
    layout.deposit_four((middle - 3, middle - 4));
    layout.deposit_four((middle - islet - 1, middle - islet));
    // A vent a short walk from every base.
    for &site in &sites {
        let _ = (0..6).find(|step| layout.vent_four((site.0 + 14 + step * 2, site.1 - 14)));
    }
    // Expansions and more vents out on the ring, more or fewer by the map's resources and size.
    let (wanted_deposits, wanted_vents) = match settings.resources.as_str() {
        "sparse" => (3, 0),
        "rich" => (10, 2),
        _ => (6, 1),
    };
    let by_area = |count: i32| if count == 0 { 0 } else { (count * last * last / (512 * 512)).max(1) };
    let start_cells: Vec<(i32, i32)> = sites.iter().flat_map(|&site| layout.images(site)).collect();
    let near_start = |cell: (i32, i32), cells: i32| start_cells.iter().any(|&start| chebyshev(cell, start) <= cells);
    let on_ring = |cell: (i32, i32)| from_middle(cell) > radius + sway + SHORE + 6;
    let somewhere = |rng: &mut SimRng| (12 + rng.below((middle - 12) as u32) as i32, 12 + rng.below((middle - 12) as u32) as i32);
    let mut expansions = 0;
    for _ in 0..4_000 {
        if expansions == by_area(wanted_deposits) {
            break;
        }
        let cell = somewhere(&mut draft.rng);
        if !on_ring(cell) || near_start(cell, 22) || layout.near_deposit(cell, 14) {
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
        if vents == by_area(wanted_vents) {
            break;
        }
        let cell = somewhere(&mut draft.rng);
        if on_ring(cell) && !near_start(cell, 24) && layout.vent_four(cell) {
            vents += 1;
        }
    }
    // Rock fields and woods on the ring.
    let amount = match settings.reclaim.as_str() {
        "none" => 0,
        "lots" => 2,
        _ => 1,
    };
    let map = draft.map_units();
    // Clear of the starts: by less on a small map, where the usual left it no room at all.
    let away = |cell: (i32, i32)| near_start(cell, scale(26).clamp(14, 26));
    for (kind, groups, per_group, spread) in [(WreckKind::Rock, by_area(8) * amount, 14, 120), (WreckKind::Tree, by_area(10) * amount, 16, 110)] {
        let mut made = 0;
        for _ in 0..groups * 20 {
            if made == groups {
                break;
            }
            let cell = somewhere(&mut draft.rng);
            if on_ring(cell) {
                layout.clump_four(&mut draft.rng, kind, cell_point(cell), per_group, spread, &away);
                made += 1;
            }
        }
    }
    // The bases in the middle of the shores: six deposits each, in place of the two on that ground
    // on other maps, and no vent, which their neighbors have.
    if let Some(site) = shore_middle {
        layout.clear(&[site, layout.turned(site)], 22);
        for offset in [(-6, -4), (5, -6), (-1, -10)] {
            layout.deposit_four((site.0 + offset.0, site.1 + offset.1));
        }
    }
    // Starts stand in the middle of a cell, as on a Passes map. Two each side: the first team's
    // in the west, the second's in the east. A 1v1 uses two opposite corners of them.
    let full = fp_int(map);
    let low = cell_point(start);
    let (west_a, west_b) = (Vec2Fp::new(low.x, full - low.y), low);
    let (east_a, east_b) = (Vec2Fp::new(full - low.x, full - low.y), Vec2Fp::new(full - low.x, low.y));
    let starts = [west_a, east_b];
    let mut layouts = Vec::new();
    if settings.players >= 4 {
        layouts.push(vec![west_a, west_b, east_a, east_b]);
    }
    if let Some(site) = shore_middle {
        let west_middle = cell_point(site);
        let east_middle = Vec2Fp::new(full - west_middle.x, full - west_middle.y);
        layouts.push(vec![west_a, west_middle, west_b, east_b, east_middle, east_a]);
    }
    if settings.players > 6 {
        let low = cell_point(between);
        let (west_c, west_d) = (Vec2Fp::new(low.x, full - low.y), low);
        let (east_c, east_d) = (Vec2Fp::new(full - low.x, full - low.y), Vec2Fp::new(full - low.x, low.y));
        layouts.push(vec![west_a, west_c, west_d, west_b, east_a, east_c, east_d, east_b]);
    }
    let (deposits, vents, scenery) = (layout.deposits, layout.vents, layout.scenery);
    MapData { name: settings.id.clone(), climate: String::new(), map_units: map, heights: draft.heights, blocked, water_level: fp_int(WATER_UNITS), deposits, vents, starts, layouts, scenery, landmarks: Vec::new() }
}
