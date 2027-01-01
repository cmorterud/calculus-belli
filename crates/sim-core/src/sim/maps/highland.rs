//! Highland: a plateau of rolling hills and rocky outcrops.

use super::*;

/// Highland, 10 km: rolling hills on a plateau, steep outcrops and ridges, rock fields. Beside its
/// 1v1 starts it has two more a side for a 2v2 and a 3v3, on open ground picked by eye: all but
/// that ground is as it was when the map was only for two.
pub fn highland() -> MapData {
    const CELLS: usize = 512;
    let mut draft = Draft::new(CELLS, 0x4849_4748, 300);
    draft.hills(80, 110);
    draft.hills(24, 28);
    draft.hills(8, 6);
    draft.symmetrize();
    let start = (143, 404);
    let allies = [(285, 425), (52, 270)];
    let last = CELLS as i32 - 1;
    let clear_of_start = |cell: (i32, i32), cells: i32| chebyshev(cell, start) > cells && chebyshev(cell, (last - start.0, last - start.1)) > cells;

    // Outcrops and ridges on the high half, steep sided, kept well away from the starts.
    let half = CELLS as i32 / 2;
    let mut outcrops = 0;
    for _ in 0..400 {
        if outcrops == 16 {
            break;
        }
        let cell = (24 + draft.rng.below(CELLS as u32 - 48) as i32, half + 12 + draft.rng.below(half as u32 - 36) as i32);
        if !clear_of_start(cell, 48) {
            continue;
        }
        let (radius, height) = (4 + draft.rng.below(9) as i32, 30 + draft.rng.below(31) as i32);
        // Some are ridges: a few outcrops in a row.
        let links = if draft.rng.below(3) == 0 { 3 + draft.rng.below(4) as i32 } else { 1 };
        let step = (draft.rng.below(9) as i32 - 4, draft.rng.below(9) as i32 - 4);
        for link in 0..links {
            let at = (cell.0 + step.0 * radius * link / 2, cell.1 + step.1 * radius * link / 2);
            if (8..CELLS as i32 - 8).contains(&at.0) && (half + 4..CELLS as i32 - 8).contains(&at.1) && clear_of_start(at, 44) {
                draft.disc_pair(at, radius, 2, height);
            }
        }
        outcrops += 1;
    }
    draft.flatten(start, 30);
    draft.flatten(draft.turned(start), 30);
    for ally in allies {
        draft.flatten(ally, 30);
        draft.flatten(draft.turned(ally), 30);
    }

    let blocked = draft.blocked(i32::MIN);
    let mut layout = Layout { cells: CELLS as i32, blocked: &blocked, deposits: Vec::new(), vents: Vec::new(), scenery: Vec::new() };
    for offset in [(-6, -4), (5, -6), (-4, 7), (7, 5)] {
        layout.deposit((start.0 + offset.0, start.1 + offset.1));
    }
    // A vent a short walk from each base, and two more out on the plateau to fight over.
    place_vents(&mut layout, &mut draft.rng, start, (16, -14), 3, &|cell| clear_of_start(cell, 24));
    let mut expansions = 0;
    for _ in 0..2_000 {
        if expansions == 12 {
            break;
        }
        let cell = (16 + draft.rng.below(CELLS as u32 - 32) as i32, half + 6 + draft.rng.below(half as u32 - 22) as i32);
        if !clear_of_start(cell, 22) || layout.near_deposit(cell, 14) {
            continue;
        }
        if layout.deposit(cell) {
            expansions += 1;
            // Half of them come in pairs.
            if draft.rng.below(2) == 0 {
                layout.deposit((cell.0 + 2, cell.1 + 1));
            }
        }
    }
    let map = draft.map_units();
    let away = |cell: (i32, i32)| !clear_of_start(cell, 26);
    for (kind, groups, per_group, spread) in [(WreckKind::Rock, 32, 24, 140), (WreckKind::Tree, 8, 14, 90)] {
        for _ in 0..groups {
            let center = Vec2Fp::new(draft.rng.range_fp(fp_int(300), fp_int(map - 300)), draft.rng.range_fp(fp_int(map / 2 + 200), fp_int(map - 300)));
            layout.clump(&mut draft.rng, kind, center, per_group, spread, &away);
        }
    }
    // The allies' bases, in place of what the map had there.
    let ally_cells: Vec<(i32, i32)> = allies.iter().flat_map(|&ally| [ally, layout.turned(ally)]).collect();
    layout.clear(&ally_cells, 22);
    for ally in allies {
        for offset in [(-6, -4), (5, -6), (-4, 7), (7, 5)] {
            layout.deposit((ally.0 + offset.0, ally.1 + offset.1));
        }
    }
    // Each of the second team's starts is the image of the first's, turned about the center.
    let team = |cells: &[(i32, i32)]| cells.iter().map(|&cell| cell_point(cell)).chain(cells.iter().map(|&cell| cell_point(layout.turned(cell)))).collect();
    let layouts = vec![team(&[start, allies[0]]), team(&[start, allies[0], allies[1]])];
    let starts = [cell_point(start), cell_point((last - start.0, last - start.1))];
    let (deposits, vents, scenery) = (layout.deposits, layout.vents, layout.scenery);
    MapData { name: "highland".into(), climate: String::new(), map_units: map, heights: draft.heights, blocked, water_level: fp_int(-1000), deposits, vents, starts, layouts, scenery, landmarks: Vec::new() }
}
