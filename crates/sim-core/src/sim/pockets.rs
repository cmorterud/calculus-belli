//! Ground closed off by structures: whether a unit is shut in a pocket of it, and the way out.
//!
//! A base packed tight leaves gaps between its structures that nothing on the ground can leave. A
//! factory beside one once drove its tanks into it, and no order got them out (2026-12-31).

use super::config::TERRAIN_CELL_UNITS;
use super::terrain::{Terrain, COST_IMPASSABLE};
use crate::math::fp::Vec2Fp;

/// Ground of no more cells than this, with no way off it, is a pocket. A base's gaps and yards
/// are; the ground of a map, or an island worth landing on, is not.
const POCKET_CELLS: usize = 256;
/// How far round a point an open cell outside every pocket is looked for, in cells each way.
const SEARCH_CELLS: i64 = 24;

/// The pocket a cell is in, its cells in order, or `None` if it is on open ground. A closed cell
/// is in a pocket of no cells. Steps are those a flow field takes: no diagonal cuts a corner.
pub fn pocket(cost: &[u8], cells: usize, start: (usize, usize)) -> Option<Vec<usize>> {
    let open = |x: i64, y: i64| x >= 0 && y >= 0 && x < cells as i64 && y < cells as i64 && cost[y as usize * cells + x as usize] != COST_IMPASSABLE;
    if !open(start.0 as i64, start.1 as i64) {
        return Some(Vec::new());
    }
    // A diagonal that cuts no corner is two straight steps, so straight steps reach everything.
    let mut found = vec![start.1 * cells + start.0];
    let mut seen = std::collections::BTreeSet::from([found[0]]);
    let mut next = 0;
    while next < found.len() {
        let (x, y) = ((found[next] % cells) as i64, (found[next] / cells) as i64);
        next += 1;
        for (x, y) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if open(x, y) && seen.insert(y as usize * cells + x as usize) {
                if found.len() == POCKET_CELLS {
                    return None;
                }
                found.push(y as usize * cells + x as usize);
            }
        }
    }
    Some(seen.into_iter().collect())
}

/// Whether a cell that `open` holds for is part of ground larger than a pocket, going by `open` alone.
pub fn is_open_ground(start: (i64, i64), open: impl Fn(i64, i64) -> bool) -> bool {
    let mut found = vec![start];
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut next = 0;
    while next < found.len() {
        let (x, y) = found[next];
        next += 1;
        for cell in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if !seen.contains(&cell) && open(cell.0, cell.1) {
                if found.len() == POCKET_CELLS {
                    return true;
                }
                seen.insert(cell);
                found.push(cell);
            }
        }
    }
    false
}

/// The nearest open cell to `point` that is in no pocket and that `allowed` accepts; of equals,
/// the one nearest `toward`, then by rules that turn with the map, as `nearest_passable_cell`'s
/// do. A pocket that `home` is in counts as open ground.
pub fn nearest_outside(cost: &[u8], terrain: &Terrain, point: Vec2Fp, toward: Vec2Fp, home: Option<(usize, usize)>, allowed: impl Fn((usize, usize)) -> bool) -> Option<(usize, usize)> {
    let cells = terrain.cells_per_side();
    let side = cells as i64;
    let of = |point: Vec2Fp| {
        let (x, y) = terrain.unit_cell_of(point);
        (x as i64, y as i64)
    };
    let ((cx, cy), (tx, ty)) = (of(point), of(toward));
    let (px, py) = (2 * cx + 1 - side, 2 * cy + 1 - side);
    let mut candidates = Vec::new();
    for y in (cy - SEARCH_CELLS).max(0)..=(cy + SEARCH_CELLS).min(side - 1) {
        for x in (cx - SEARCH_CELLS).max(0)..=(cx + SEARCH_CELLS).min(side - 1) {
            if cost[(y * side + x) as usize] != COST_IMPASSABLE {
                let (hx, hy) = (2 * x + 1 - side, 2 * y + 1 - side);
                let turn = px * (hy - py) - py * (hx - px);
                candidates.push(((x - cx).pow(2) + (y - cy).pow(2), (x - tx).pow(2) + (y - ty).pow(2), hx * hx + hy * hy, -turn, y, x));
            }
        }
    }
    candidates.sort_unstable();
    let home = home.map(|(x, y)| y * cells + x);
    // Cells already found to be in a pocket, so that each pocket is walked once.
    let mut shut = std::collections::BTreeSet::new();
    candidates.into_iter().map(|(.., y, x)| (x as usize, y as usize)).find(|&(x, y)| {
        if shut.contains(&(y * cells + x)) || !allowed((x, y)) {
            return false;
        }
        let Some(pocket) = pocket(cost, cells, (x, y)) else { return true };
        if home.is_some_and(|home| pocket.binary_search(&home).is_ok()) {
            return true;
        }
        shut.extend(pocket);
        false
    })
}

/// Whether every cell within `clearance` of the straight line between two points is one that
/// `crossable` accepts, and on the map.
pub fn line_is_crossable(terrain: &Terrain, from: Vec2Fp, to: Vec2Fp, clearance: u8, crossable: impl Fn(usize, usize) -> bool) -> bool {
    let away = to - from;
    let length = crate::math::fp::sqrt_wide(away.length_squared());
    let along = away.normalized();
    let step = crate::math::fp::fp_int(TERRAIN_CELL_UNITS / 4);
    let steps = (length / step).to_num::<i32>() + 1;
    let (reach, side) = (i64::from(clearance), terrain.cells_per_side() as i64);
    let mut last = None;
    (0..=steps).all(|index| {
        let cell = terrain.unit_cell_of(from + along.scaled((step * index).min(length)));
        if last.replace(cell) == Some(cell) {
            return true;
        }
        let (cx, cy) = (cell.0 as i64, cell.1 as i64);
        (cy - reach..=cy + reach).all(|y| (cx - reach..=cx + reach).all(|x| x >= 0 && y >= 0 && x < side && y < side && crossable(x as usize, y as usize)))
    })
}
