//! Twin Passes: a sea down the middle, crossed by two land bridges.

use super::*;

/// Twin Passes, 20 km: a sea down the middle, crossed by two land bridges, forests on the shores.
pub fn twin_passes() -> MapData {
    const CELLS: usize = 1024;
    const WATER_UNITS: i32 = 140;
    let mut draft = Draft::new(CELLS, 0x5457_494E, 300);
    draft.hills(128, 80);
    draft.hills(32, 20);
    draft.hills(10, 5);
    draft.symmetrize();
    let (center, half) = (CELLS as i32 / 2, CELLS as i32 / 2);
    // The sea: a band down the middle, with gentle shores, except where a bridge crosses, at 68%
    // of the way and at its turned partner, 32%. Both are symmetric about the center already.
    let (sea_half_width, shore, bridge_row, bridge_half_width, bridge_shore) = (84, 26, CELLS as i32 * 68 / 100, 22, 14);
    let floor = (WATER_UNITS - SEA_DEPTH_UNITS) << HEIGHT_FRAC_BITS;
    // The west shore wanders in and out along the map, smoothly, and the east shore is the west
    // one turned about the center, so the sea stays fair while its coasts look natural.
    let wander = smooth_line(&mut draft.rng, CELLS as i32 + 1, 48, 24);
    for y in 0..=CELLS as i32 {
        let (west, east) = (wander[y as usize], wander[(CELLS as i32 - y) as usize]);
        for x in 0..=CELLS as i32 {
            let across = if x <= center { center - x - west } else { x - center - east };
            let sea = if across <= sea_half_width { 256 } else if across < sea_half_width + shore { 256 * (sea_half_width + shore - across) / shore } else { 0 };
            let along = (y - bridge_row).abs().min((y - (CELLS as i32 - bridge_row)).abs());
            let bridge = if along <= bridge_half_width { 256 } else if along < bridge_half_width + bridge_shore { 256 * (bridge_half_width + bridge_shore - along) / bridge_shore } else { 0 };
            let depth = sea * (256 - bridge) / 256;
            let height = &mut draft.heights[y as usize * draft.samples + x as usize];
            *height = ((i32::from(*height) * (256 - depth) + floor * depth) / 256) as i16;
        }
    }
    let start = (110, 600);
    let last = CELLS as i32 - 1;
    let clear_of_start = |cell: (i32, i32), cells: i32| chebyshev(cell, start) > cells && chebyshev(cell, (last - start.0, last - start.1)) > cells;
    // Rocky outcrops on the land, away from the sea and the starts.
    let mut outcrops = 0;
    for _ in 0..600 {
        if outcrops == 22 {
            break;
        }
        let cell = (24 + draft.rng.below(CELLS as u32 - 48) as i32, half + 16 + draft.rng.below(half as u32 - 40) as i32);
        if (cell.0 - center).abs() < sea_half_width + shore + 20 || !clear_of_start(cell, 60) {
            continue;
        }
        let (radius, height) = (5 + draft.rng.below(10) as i32, 30 + draft.rng.below(30) as i32);
        draft.disc_pair(cell, radius, 2, height);
        outcrops += 1;
    }
    draft.flatten(start, 32);
    draft.flatten(draft.turned(start), 32);

    let water_raw = WATER_UNITS << HEIGHT_FRAC_BITS;
    let blocked = draft.blocked(water_raw);
    let mut layout = Layout { cells: CELLS as i32, blocked: &blocked, deposits: Vec::new(), vents: Vec::new(), scenery: Vec::new() };
    for offset in [(-6, -4), (5, -6), (-4, 7), (7, 5)] {
        layout.deposit((start.0 + offset.0, start.1 + offset.1));
    }
    // A vent near each base, and three more on each shore.
    place_vents(&mut layout, &mut draft.rng, start, (18, 14), 4, &|cell| clear_of_start(cell, 26) && (cell.0 - center).abs() > sea_half_width + shore + 30);
    // Two on each bridge, worth fighting over.
    layout.deposit((center - 40, bridge_row - 4));
    layout.deposit((center + 40, bridge_row + 4));
    let mut expansions = 0;
    for _ in 0..4_000 {
        if expansions == 20 {
            break;
        }
        let cell = (16 + draft.rng.below(CELLS as u32 - 32) as i32, half + 6 + draft.rng.below(half as u32 - 22) as i32);
        if !clear_of_start(cell, 24) || layout.near_deposit(cell, 18) {
            continue;
        }
        if layout.deposit(cell) {
            expansions += 1;
            if draft.rng.below(2) == 0 {
                layout.deposit((cell.0 + 2, cell.1 + 1));
            }
        }
    }
    let map = draft.map_units();
    let away = |cell: (i32, i32)| !clear_of_start(cell, 28);
    for (kind, groups, per_group, spread) in [(WreckKind::Tree, 40, 25, 200), (WreckKind::Rock, 14, 16, 120)] {
        for _ in 0..groups {
            let center = Vec2Fp::new(draft.rng.range_fp(fp_int(300), fp_int(map - 300)), draft.rng.range_fp(fp_int(map / 2 + 200), fp_int(map - 300)));
            layout.clump(&mut draft.rng, kind, center, per_group, spread, &away);
        }
    }
    let starts = [cell_point(start), cell_point((last - start.0, last - start.1))];
    let (deposits, vents, scenery) = (layout.deposits, layout.vents, layout.scenery);
    MapData { name: "twin_passes".into(), climate: String::new(), map_units: map, heights: draft.heights, blocked, water_level: fp_int(WATER_UNITS), deposits, vents, starts, layouts: Vec::new(), scenery, landmarks: Vec::new() }
}
