//! Passes maps, of any size: ridges across the way, with passes through them. Saddleback is one.

use super::*;

/// A Passes map (GAME_SPECIFICATION.md §17.3) from its settings: a mountain range across the
/// middle, impassable to land units, crossed by valleys, a wide one in the center and narrower
/// ones toward the flanks, whose floors rise gently to a saddle. Each half behind it is open
/// land. It is its own image in both mirrors, so that its four team starts, two each side, are
/// all alike, and it turns into itself about its center, for its 1v1 starts, which face the
/// center valley. The richest deposits are in the valleys.
pub fn passes(settings: &MapSettings) -> MapData {
    assert_eq!(settings.kind, "passes", "{} is not a Passes map", settings.id);
    assert!(settings.valleys % 2 == 1, "{}: valleys must be odd, one in the center", settings.id);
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
    // The range: a band across the middle row, rising steeply on both sides. Its valleys: the
    // center one wide, the rest narrower, spread evenly out to the flanks. A valley's floor rises
    // only a little to its saddle, 10 units: at 40 it hid one end of the valley from the other,
    // so that a point defense at one end could not fire at what stood just past the middle.
    let (band, edge, rise, saddle) = (scale(36), 5, 220, 10);
    // Its edges wander in and out along the map, smoothly, the same on both sides of the middle
    // column and of the middle row, so that it stays fair while looking natural.
    let wander = smooth_line(&mut draft.rng, middle + 1, 40, scale(10));
    let reach = |x: i32| band + wander[x.min(last - x) as usize];
    // Each valley is an hourglass, two triangles tip to tip: widest where it opens onto either
    // side, narrowing to its choke at the middle row, so that each mouth is a funnel to fight
    // over and the choke is short. By center, and half its width at the mouths and at the choke.
    let flanks = settings.valleys as i32 / 2;
    let mut valleys = vec![(middle, scale(30), scale(10))];
    for step in 1..=flanks {
        let offset = scale(150) * step / flanks.max(1);
        valleys.push((middle - offset, scale(15), scale(5)));
        valleys.push((middle + offset, scale(15), scale(5)));
    }
    let half_width = |center: i32, mouth: i32, choke: i32, y: i32| {
        let band = reach(center).max(1);
        choke + (mouth - choke) * (y - middle).abs().min(band) / band
    };
    let gap = |x: i32, y: i32| {
        valleys
            .iter()
            .map(|&(center, mouth, choke)| {
                let (off, width) = ((x - center).abs(), half_width(center, mouth, choke, y));
                if off <= width { 256 } else if off < width + edge { 256 * (width + edge - off) / edge } else { 0 }
            })
            .max()
            .unwrap_or(0)
    };
    let across = |x: i32, y: i32| {
        let (off, band) = ((y - middle).abs(), reach(x));
        if off <= band { 256 } else if off < band + edge { 256 * (band + edge - off) / edge } else { 0 }
    };
    let ridge = |x: i32, y: i32| rise * across(x, y) * (256 - gap(x, y)) / 65_536;
    for y in 0..=last {
        for x in 0..=last {
            // A valley's floor rises gently toward the middle row, to a saddle.
            let toward = (band + edge - (y - middle).abs()).max(0);
            let up = (ridge(x, y) << HEIGHT_FRAC_BITS) + ((saddle * gap(x, y) * toward / (256 * (band + edge))) << HEIGHT_FRAC_BITS);
            let height = &mut draft.heights[y as usize * draft.samples + x as usize];
            *height = (i32::from(*height) + up).clamp(0, i32::from(i16::MAX)) as i16;
        }
    }
    // Peaks along the range, clear of the valleys.
    let mut peaks = 0;
    for _ in 0..400 {
        if peaks == scale(24) {
            break;
        }
        let at = (6 + draft.rng.below((middle - 6) as u32) as i32, middle + draft.rng.below(band as u32) as i32);
        if gap(at.0 - 10, at.1).max(gap(at.0 + 10, at.1)) > 0 {
            continue;
        }
        let (radius, height) = (3 + draft.rng.below(6) as i32, 30 + draft.rng.below(60) as i32);
        draft.disc_four(at, radius, 3, height);
        peaks += 1;
    }
    // The starts: in 1v1 one each side on the middle column, facing the center valley; in 2v2
    // two each side, each nearest a flank valley; and in 3v3 all three each side.
    let duel = (middle, middle + scale(150));
    let team = (middle - scale(150), middle + scale(144));
    // On a map for eight players, two more each side, between those and the middle column.
    let inner = (middle - scale(50), middle + scale(150));
    let sites: Vec<(i32, i32)> = match settings.players {
        0..=2 => vec![duel],
        3..=6 => vec![duel, team],
        _ => vec![duel, team, inner],
    };
    for &start in &sites {
        for image in draft.images(start) {
            draft.flatten(image, scale(30).max(22));
        }
    }
    draft.symmetrize_four();

    let mut blocked = draft.blocked(i32::MIN);
    // The range is impassable outright, its top too, which no land unit could reach anyway.
    for y in 0..cells {
        for x in 0..cells {
            let corners = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            if corners.iter().any(|&(cx, cy)| ridge(cx as i32, cy as i32) > 0) {
                blocked[y * cells + x] = true;
            }
        }
    }
    let mut layout = Layout { cells: last, blocked: &blocked, deposits: Vec::new(), vents: Vec::new(), scenery: Vec::new() };
    // Each 1v1 base has four deposits, and each team base four.
    for offset in [(-6, -4), (-5, 7)] {
        layout.deposit_four((duel.0 + offset.0, duel.1 + offset.1));
    }
    for &start in &sites[1..] {
        for offset in [(-6, -4), (5, -6), (-4, 7), (7, 5)] {
            layout.deposit_four((start.0 + offset.0, start.1 + offset.1));
        }
    }
    // The valleys hold the richest, out in their funnels three quarters of the way to the
    // mouths: eight in the center one, two in each of the others.
    let funnel = |center: i32| middle + reach(center) * 3 / 4;
    for at in [(middle - scale(14), funnel(middle)), (middle - scale(5), funnel(middle) + 3)] {
        layout.deposit_four(at);
    }
    for step in 1..=flanks {
        let center = middle - scale(150) * step / flanks.max(1);
        layout.deposit_four((center - scale(4), funnel(center)));
    }
    // A vent a short walk from every base.
    for &start in &sites {
        let _ = (0..6).find(|step| layout.vent_four((start.0 + 14 + step * 2, start.1 - 14)));
    }
    // Expansions out toward the flanks, more or fewer by the map's resources, and by its size:
    // by its area up to 10 km, and by its length beyond.
    let wanted = match settings.resources.as_str() {
        "sparse" => 6,
        "rich" => 14,
        _ => 9,
    };
    let wanted = if last <= 512 { (wanted * last * last / (512 * 512)).max(1) } else { wanted * last / 512 };
    let start_cells: Vec<(i32, i32)> = sites.iter().flat_map(|&start| layout.images(start)).collect();
    let near_start = |cell: (i32, i32), cells: i32| start_cells.iter().any(|&start| chebyshev(cell, start) <= cells);
    let widest = band + scale(10) + edge;
    let lowland = (middle + widest + 12, last - 16);
    let mut expansions = 0;
    for _ in 0..4_000 {
        if expansions == wanted {
            break;
        }
        let cell = (16 + draft.rng.below((middle - 28) as u32) as i32, lowland.0 + draft.rng.below((lowland.1 - lowland.0) as u32) as i32);
        if near_start(cell, 22) || layout.near_deposit(cell, 14) {
            continue;
        }
        if layout.deposit_four(cell) {
            expansions += 1;
            if draft.rng.below(2) == 0 {
                layout.deposit_four((cell.0 + 2, cell.1 + 1));
            }
        }
    }
    // Rock fields along the foot of the range, and woods out on the land.
    let amount = match settings.reclaim.as_str() {
        "none" => 0,
        "lots" => 2,
        _ => 1,
    };
    let map = draft.map_units();
    let away = |cell: (i32, i32)| near_start(cell, 26);
    let foot = (middle + widest + 4) * TERRAIN_CELL_UNITS;
    for _ in 0..scale(10) * amount {
        let center = Vec2Fp::new(draft.rng.range_fp(fp_int(300), fp_int(map / 2 - 200)), draft.rng.range_fp(fp_int(foot), fp_int(foot + 300)));
        layout.clump_four(&mut draft.rng, WreckKind::Rock, center, 14, 120, &away);
    }
    for _ in 0..scale(8) * amount {
        let center = Vec2Fp::new(draft.rng.range_fp(fp_int(300), fp_int(map / 2 - 200)), draft.rng.range_fp(fp_int(foot + 600), fp_int(map - 300)));
        layout.clump_four(&mut draft.rng, WreckKind::Tree, center, 16, 110, &away);
    }
    // Starts stand in the middle of a cell, never on a line between cells: a unit on the line
    // through the map's middle has two cells equally near the center, and took the same one for
    // both sides, so the sides stopped being mirror images on the first tick, and Red won
    // three matches in five.
    let point = |(x, y): (i32, i32)| Vec2Fp::new(fp_int(x * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2), fp_int(y * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2));
    let full = fp_int(map);
    let mirror = |at: Vec2Fp| [at, Vec2Fp::new(full - at.x, at.y), Vec2Fp::new(at.x, full - at.y), Vec2Fp::new(full - at.x, full - at.y)];
    let duel_at = point(duel);
    let starts = [duel_at, Vec2Fp::new(full - duel_at.x, full - duel_at.y)];
    // Two each side: the first team's in the north, the second's in the south. On a map for six
    // players, three each side as well: the 1v1's start between those two, each of the second
    // team's the image of the first's, turned about the center. On a map for eight, four each
    // side, from west to east.
    let [north_west, north_east, south_west, south_east] = mirror(point(team));
    let mut layouts = Vec::new();
    if settings.players >= 4 {
        layouts.push(vec![north_west, north_east, south_west, south_east]);
    }
    if settings.players == 6 {
        layouts.push(vec![north_west, starts[0], north_east, south_east, starts[1], south_west]);
    }
    if settings.players > 6 {
        let [inner_north_west, inner_north_east, inner_south_west, inner_south_east] = mirror(point(inner));
        layouts.push(vec![north_west, inner_north_west, inner_north_east, north_east, south_west, inner_south_west, inner_south_east, south_east]);
    }
    let (deposits, vents, scenery) = (layout.deposits, layout.vents, layout.scenery);
    // Made with the range across the map, and turned so that it runs up it: the sides face each
    // other west and east, as the camera sees both alike, rather than one looking down at the
    // other.
    quarter_turn(MapData { name: settings.id.clone(), climate: String::new(), map_units: map, heights: draft.heights, blocked, water_level: fp_int(-1000), deposits, vents, starts, layouts, scenery, landmarks: Vec::new() })
}

/// A map turned a quarter turn, north to west: a point (x, y) goes to (width - y, x).
fn quarter_turn(map: MapData) -> MapData {
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let samples = cells + 1;
    let full = fp_int(map.map_units);
    let point = |at: Vec2Fp| Vec2Fp::new(full - at.y, at.x);
    let cell = |&(x, y): &(u32, u32)| (cells as u32 - 1 - y, x);
    let mut heights = vec![0; map.heights.len()];
    for y in 0..samples {
        for x in 0..samples {
            heights[x * samples + (cells - y)] = map.heights[y * samples + x];
        }
    }
    let mut blocked = vec![false; map.blocked.len()];
    for y in 0..cells {
        for x in 0..cells {
            blocked[x * cells + (cells - 1 - y)] = map.blocked[y * cells + x];
        }
    }
    MapData {
        heights,
        blocked,
        deposits: map.deposits.iter().map(cell).collect(),
        vents: map.vents.iter().map(cell).collect(),
        starts: map.starts.map(point),
        layouts: map.layouts.iter().map(|layout| layout.iter().copied().map(point).collect()).collect(),
        scenery: map.scenery.iter().map(|&(kind, at)| (kind, point(at))).collect(),
        landmarks: map.landmarks.iter().map(|(name, at)| (name.clone(), point(*at))).collect(),
        ..map
    }
}
