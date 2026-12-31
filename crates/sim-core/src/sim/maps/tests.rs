//! Every bundled and generated map is fair, joined up, and the same each time.

use super::*;
use std::collections::VecDeque;

/// The named maps' own files read as map files, to the same settings.
#[test]
fn named_map_files_read_as_map_files() {
    for (id, text) in NAMED {
        assert_eq!(MapSettings::from_file(text).as_ref(), Ok(&settings(id).expect("named")), "{id}");
    }
}

/// A map file the generator cannot make says why, and never panics.
#[test]
fn map_files_that_cannot_be_made_say_why() {
    let file = |body: &str| MapSettings::from_file(&format!("id = \"mine\"\nname = \"Mine\"\nseed = 3\nresources = \"rich\"\nreclaim = \"lots\"\nterrain = \"flat\"\n{body}"));
    assert!(file("kind = \"passes\"\nsize_km = 10\nplayers = 4\nvalleys = 5").is_ok());
    assert_eq!(file("kind = \"passes\"\nsize_km = 10\nplayers = 4").map(|settings| settings.valleys), Ok(3));
    let lake = file("kind = \"central_lake\"\nsize_km = 15\nplayers = 4\nwater = \"lots\"").expect("a lake");
    assert_eq!((lake.id.as_str(), lake.name.as_str(), lake.seed, lake.water.as_str()), ("mine", "Mine", 3, "lots"));
    for (body, says) in [
        ("kind = \"volcano\"\nsize_km = 10\nplayers = 4", "kind"),
        ("kind = \"islands\"\nsize_km = 12\nplayers = 4", "km"),
        ("kind = \"islands\"\nsize_km = 5\nplayers = 4", "players"),
        ("kind = \"passes\"\nsize_km = 10\nplayers = 4\nvalleys = 2", "valleys"),
        ("kind = \"passes\"\nsize_km = 10\nplayers = 4\nwater = \"lots\"", "water"),
        ("kind = \"islands\"\nsize_km = 10\nplayers = 4\nvalleys = 3", "valleys"),
        ("kind = \"islands\"\nsize_km = 10\nplayers = 4\nmountains = 3", "cannot be read"),
        ("kind = \"islands\"\nsize_km = 10", "cannot be read"),
    ] {
        let problem = file(body).expect_err(body);
        assert!(problem.contains(says), "{body}: {problem}");
    }
    assert!(MapSettings::from_file("id = \"a b\"\nname = \"\"\nkind = \"islands\"\nsize_km = 10\nplayers = 4\nseed = 1\nresources = \"rich\"\nreclaim = \"lots\"\nterrain = \"flat\"").is_err());
}

/// The most valleys a map file may ask for still leave every start joined to every other.
#[test]
fn five_valleys_join_every_start() {
    let text = "id = \"five\"\nname = \"Five\"\nkind = \"passes\"\nsize_km = 10\nplayers = 4\nseed = 9\nresources = \"normal\"\nreclaim = \"some\"\nterrain = \"hilly\"\nvalleys = 5";
    let map = generate(&MapSettings::from_file(text).expect("five valleys"));
    assert_eq!(map.name, "five");
    check(&map);
    check_four(&map);
}

/// Every cell that can be reached from one, over cells that are `open`.
fn reached(cells: usize, open: impl Fn(usize) -> bool, from: (usize, usize)) -> Vec<bool> {
    let mut seen = vec![false; cells * cells];
    let mut queue = VecDeque::from([from]);
    seen[from.1 * cells + from.0] = true;
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if nx < cells && ny < cells && !seen[ny * cells + nx] && open(ny * cells + nx) {
                seen[ny * cells + nx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    seen
}

/// Every cell land units can walk to from one, around blocked ground.
fn walked(map: &MapData, from: (usize, usize)) -> Vec<bool> {
    reached((map.map_units / TERRAIN_CELL_UNITS) as usize, |cell| !map.blocked[cell], from)
}

/// Whether land units can walk from one cell to another, around blocked ground.
fn connected(map: &MapData, from: (usize, usize), to: (usize, usize)) -> bool {
    walked(map, from)[to.1 * (map.map_units / TERRAIN_CELL_UNITS) as usize + to.0]
}

fn cell_of(map: &MapData, point: Vec2Fp) -> (usize, usize) {
    let last = (map.map_units / TERRAIN_CELL_UNITS - 1) as usize;
    let cell = |value: Fp| ((value.to_num::<i32>() / TERRAIN_CELL_UNITS) as usize).min(last);
    (cell(point.x), cell(point.y))
}

/// A map whose 1v1 starts are joined by land, as on every kind but Islands.
fn check(map: &MapData) {
    check_turned(map);
    assert!(connected(map, cell_of(map, map.starts[0]), cell_of(map, map.starts[1])), "the starts must be joined by land");
}

/// What every map that comes with the game is: fair, and with enough to fight over.
fn check_turned(map: &MapData) {
    check_image(map);
    assert!(map.vents.len() >= 6, "{} vents", map.vents.len());
    assert!(map.deposits.len() >= 30, "{} deposits", map.deposits.len());
}

/// What every map is, generated ones too: its own image turned about its center, with its
/// deposits and vents on open ground and its 1v1 starts each other's image.
fn check_image(map: &MapData) {
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    assert_eq!(map.heights.len(), (cells + 1) * (cells + 1));
    // It turns into itself about the center: heights, blocked cells, deposits, and starts.
    let last = map.heights.len() - 1;
    assert!((0..map.heights.len()).all(|index| map.heights[index] == map.heights[last - index]), "heights mirror");
    let last_cell = map.blocked.len() - 1;
    assert!((0..map.blocked.len()).all(|index| map.blocked[index] == map.blocked[last_cell - index]), "blocked cells mirror");
    for &(x, y) in &map.deposits {
        let partner = (cells as u32 - 1 - x, cells as u32 - 1 - y);
        assert!(map.deposits.contains(&partner), "deposit {x}, {y} has no partner");
        assert!(!map.blocked[y as usize * cells + x as usize], "deposit {x}, {y} is on blocked ground");
    }
    // Vents mirror too, and a plant fits over each, clear of deposits.
    for &(x, y) in &map.vents {
        assert!(map.vents.contains(&(cells as u32 - 1 - x, cells as u32 - 1 - y)), "vent {x}, {y} has no partner");
        for (cx, cy) in (y - 1..=y + 1).flat_map(|cy| (x - 1..=x + 1).map(move |cx| (cx, cy))) {
            assert!(!map.blocked[cy as usize * cells + cx as usize] && !map.deposits.contains(&(cx, cy)), "a plant on vent {x}, {y} would not fit");
        }
    }
    let full = fp_int(map.map_units);
    assert_eq!(map.starts[1], Vec2Fp::new(full - map.starts[0].x, full - map.starts[0].y), "the starts mirror");
    // Each start is open.
    let (blue, red) = (cell_of(map, map.starts[0]), cell_of(map, map.starts[1]));
    assert!(!map.blocked[blue.1 * cells + blue.0] && !map.blocked[red.1 * cells + red.0]);
}

/// The hand-shaped maps are fair as the generated ones are, and every start on them is
/// joined to every other by land. Every deposit and vent can be reached from the starts: by
/// land on the dry maps, and on Lantern Atoll and Hoarfrost Sound by land or, on the islands
/// out in the water, over it.
#[test]
fn the_hand_shaped_maps_are_fair_and_join_every_start() {
    for (id, players, wet) in [("caldera", 6, false), ("sunken_road", 8, false), ("lantern_atoll", 8, true), ("whetstone", 2, false), ("dovetail", 6, false), ("hoarfrost_sound", 8, true), ("saltreach", 12, false)] {
        let map = bundled(id).expect(id);
        check(&map);
        assert_eq!(map, bundled(id).expect(id), "{id}: the same every time");
        assert_eq!(map.layouts.last().map_or(2, Vec::len), players, "{id}");
        let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
        let walk = walked(&map, cell_of(&map, map.starts[0]));
        for &start in map.layouts.iter().flatten() {
            let (x, y) = cell_of(&map, start);
            assert!(walk[y * cells + x], "{id}: a team start at {x}, {y} is cut off by land");
        }
        let samples = cells + 1;
        let water = map.water_level.to_num::<i32>() << HEIGHT_FRAC_BITS;
        let under = |cell: usize| {
            let (x, y) = (cell % cells, cell / cells);
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().all(|&(cx, cy)| i32::from(map.heights[cy * samples + cx]) < water)
        };
        let sail = reached(cells, |cell| !map.blocked[cell] || under(cell), cell_of(&map, map.starts[0]));
        assert_eq!(wet, map.blocked.iter().enumerate().any(|(cell, _)| under(cell)), "{id}: water");
        for &(x, y) in map.deposits.iter().chain(&map.vents) {
            let cell = y as usize * cells + x as usize;
            assert!(walk[cell] || (wet && sail[cell]), "{id}: nothing reaches {x}, {y}");
        }
    }
}

/// Caldera's rim walls its floor off from the land round it but for its breaches: without
/// them, nothing on land reaches the deposits inside.
#[test]
fn calderas_rim_is_crossed_only_at_its_breaches() {
    let mut sealed = settings("caldera").expect("caldera");
    let map = generate(&sealed);
    // The breaches run out from the rim, and the Plug's ramp runs up from the floor.
    sealed.shape.level.retain(|stroke| stroke.points.iter().all(|point| (point[0] - 5_120).abs() + (point[1] - 5_120).abs() < 1_500));
    assert_eq!(sealed.shape.level.len(), 1, "only the Plug's ramp is left");
    let sealed = generate(&sealed);
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let inside = (5_120 / TERRAIN_CELL_UNITS) as usize;
    let start = cell_of(&map, map.starts[0]);
    assert!(walked(&map, start)[inside * cells + inside - 40], "the breaches lead in");
    assert!(!walked(&sealed, start)[inside * cells + inside - 40], "without them the rim is a wall");
}

/// The way onto Whetstone's table is up its ramps, and the way down into Saltreach's pan is by
/// its stairs: without them, land units cannot get from a start to the middle of the map.
#[test]
fn whetstones_table_and_saltreachs_pan_are_reached_only_by_their_ramps() {
    for id in ["whetstone", "saltreach"] {
        let mut sealed = settings(id).expect(id);
        let map = generate(&sealed);
        // Whetstone's ramps meet the ground at both ends; Saltreach's go from one height to another.
        sealed.shape.level.retain(|stroke| stroke.height.len() == 1);
        let sealed = generate(&sealed);
        let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
        let (start, middle) = (cell_of(&map, map.starts[0]), cells / 2 * cells + cells / 2);
        assert!(walked(&map, start)[middle], "{id}: the ramps lead there");
        assert!(!walked(&sealed, start)[middle], "{id}: without them there is no way");
    }
}

/// In a 2v2 and a 3v3 on Dovetail the teams interlock: every player's nearest neighbor is an enemy.
#[test]
fn dovetails_nearest_neighbors_are_enemies() {
    let map = bundled("dovetail").expect("dovetail");
    for layout in &map.layouts {
        let per_team = layout.len() / 2;
        for (player, &start) in layout.iter().enumerate() {
            let far = |other: usize| {
                let (dx, dy) = ((layout[other].x - start.x).to_num::<i64>(), (layout[other].y - start.y).to_num::<i64>());
                dx * dx + dy * dy
            };
            let nearest = (0..layout.len()).filter(|&other| other != player).min_by_key(|&other| far(other)).expect("three others");
            assert_ne!(nearest / per_team, player / per_team, "{per_team}v{per_team}: player {player}'s nearest neighbor is their ally");
        }
    }
}

/// A shaped map's file says what is wrong with its layout, and never panics.
#[test]
fn shaped_map_files_that_cannot_be_made_say_why() {
    let head = "id = \"mine\"\nname = \"Mine\"\nkind = \"shaped\"\nsize_km = 10\nseed = 3\nresources = \"normal\"\nreclaim = \"some\"\nterrain = \"flat\"\n";
    let file = |body: &str| MapSettings::from_file(&format!("{head}{body}"));
    let made = file("players = 2\nstart = [1500, 8500]\n[[raise]]\npoints = [[5000, 3000], [6000, 4000]]\nwidth = 200\nedge = 300\nheight = 80\n").expect("a ridge");
    assert_eq!(made.shape.raise.len(), 1);
    assert_eq!(generate(&made).starts.len(), 2);
    for (body, says) in [
        ("players = 2", "start"),
        ("players = 4\nstart = [1500, 8500]", "holds 2 players"),
        ("players = 2\nstart = [20000, 8500]", "off the"),
        ("players = 2\nstart = [5000, 5000]", "too near"),
        ("players = 4\nstart = [1500, 8500]\nteams = [[[1500, 8500]]]", "team of 2"),
        ("players = 6\nstart = [1500, 8500]\nteams = [[[1500, 8500], [1500, 5000], [1500, 2000]]]", "team of 2"),
        ("players = 8\nstart = [1500, 8500]\nteams = [[[1500, 8500], [1500, 2000]], [[1500, 8500], [1500, 5500], [4500, 8500], [1500, 2000]]]", "holds at most 6 players"),
        ("players = 2\nstart = [1500, 8500]\n[[sea]]\npoints = [[5000, 5000]]\nwidth = 500", "water_level"),
        ("players = 2\nstart = [1500, 8500]\n[[raise]]\npoints = [[5000, 5000]]\nwidth = 500\nheight = 80\nprofile = \"spiky\"", "flat or round"),
        ("players = 2\nstart = [1500, 8500]\n[[level]]\npoints = [[5000, 5000]]\nwidth = 500\nheight = [1, 2, 3]", "height"),
        ("players = 2\nstart = [1500, 8500]\n[[raise]]\npoints = [[5000, 5000], [6000, 5000]]\nwidths = [100]\nheight = 80", "one for each"),
        ("players = 2\nstart = [1500, 8500]\nwater_level = 400\n[[sea]]\npoints = [[1500, 8500]]\nwidth = 900", "not on open"),
        ("players = 2\nstart = [1500, 8500]\ndeposits = [[5000, 5000]]\n[[raise]]\npoints = [[5000, 5000]]\nwidth = 40\nedge = 20\nheight = 600", "deposit"),
        ("players = 2\nstart = [1500, 8500]\nmountains = 3", "cannot be read"),
        ("players = 2\nstart = [1500, 8500]\nvalleys = 3", "valleys"),
    ] {
        let problem = file(body).expect_err(body);
        assert!(problem.contains(says), "{body}: {problem}");
    }
    // Only a shaped map lays itself out.
    let problem = MapSettings::from_file("id = \"a\"\nname = \"A\"\nkind = \"islands\"\nsize_km = 10\nplayers = 4\nseed = 1\nresources = \"rich\"\nreclaim = \"lots\"\nterrain = \"flat\"\nstart = [100, 100]").expect_err("a start on an islands map");
    assert!(problem.contains("only a shaped map"), "{problem}");
}

#[test]
fn highland_is_fair_open_where_it_matters_and_the_same_every_time() {
    let map = highland();
    check(&map);
    assert_eq!(map, highland(), "the same every time");
    let steep = map.blocked.iter().filter(|&&blocked| blocked).count();
    assert!((1_000..40_000).contains(&steep), "outcrops and ridges block some ground: {steep} cells");
    let rocks = map.scenery.iter().filter(|(kind, _)| *kind == WreckKind::Rock).count();
    assert!(rocks > 800, "{rocks} rocks");
    // A 2v2 and a 3v3, each player with a base's share, joined by land.
    assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), [4, 6]);
    for &start in map.layouts.iter().flatten() {
        assert!(near(&map, start, 1_000).0 >= 4, "{start:?} has a base's deposits");
        assert!(connected(&map, cell_of(&map, map.starts[0]), cell_of(&map, start)), "{start:?} cannot be reached");
    }
}

/// Deposits and vents within reach of a start, by kind.
fn near(map: &MapData, start: Vec2Fp, reach: i32) -> (usize, usize) {
    let within = |&&(x, y): &&(u32, u32)| {
        let at = cell_point((x as i32, y as i32));
        let (dx, dy) = ((at.x - start.x).to_num::<i64>(), (at.y - start.y).to_num::<i64>());
        dx * dx + dy * dy <= i64::from(reach).pow(2)
    };
    (map.deposits.iter().filter(within).count(), map.vents.iter().filter(within).count())
}

/// A map for four players or more is its own image in both mirrors, across the middle column
/// and the middle row: its ground, what blocks it, and its deposits and vents. It has four
/// team starts, two a side, the first team's in the west, each the others' image, and each
/// start in a set has the same deposits and vents within reach. Where it has starts for more
/// players, each team's have the same shares between them as the other's.
fn check_four(map: &MapData) {
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let (samples, last) = (cells + 1, cells);
    for y in 0..samples {
        for x in 0..samples {
            let height = map.heights[y * samples + x];
            assert_eq!(height, map.heights[y * samples + (last - x)], "heights mirror across the middle column");
            assert_eq!(height, map.heights[(last - y) * samples + x], "heights mirror across the middle row");
        }
    }
    for y in 0..cells {
        for x in 0..cells {
            assert_eq!(map.blocked[y * cells + x], map.blocked[y * cells + (cells - 1 - x)], "blocked cells mirror");
        }
    }
    for &(x, y) in map.deposits.iter().chain(&map.vents) {
        let mirror = (cells as u32 - 1 - x, y);
        assert!(map.deposits.contains(&mirror) || map.vents.contains(&mirror), "{x}, {y} has no mirror image");
    }
    let team = map.layouts.iter().find(|layout| layout.len() == 4).expect("starts for four players");
    let full = fp_int(map.map_units);
    assert_eq!(team[1], Vec2Fp::new(team[0].x, full - team[0].y));
    assert_eq!(team[2], Vec2Fp::new(full - team[0].x, team[0].y));
    assert_eq!(team[3], Vec2Fp::new(full - team[0].x, full - team[0].y));
    assert!(team[0].x < full / 2 && team[2].x > full / 2, "the first team is in the west, the second in the east");
    assert!(map.starts[0].x < full / 2 && map.starts[1].x > full / 2, "the 1v1 starts face each other west and east");
    for set in [map.starts.to_vec(), team.clone()] {
        let first = near(map, set[0], 1_500);
        assert!(first.0 >= 4, "{} deposits near a start", first.0);
        for &start in &set {
            assert_eq!(near(map, start, 1_500), first, "a start has a different share");
        }
    }
    for layout in &map.layouts {
        let shares = |team: &[Vec2Fp]| {
            let mut shares: Vec<(usize, usize)> = team.iter().map(|&start| near(map, start, 1_500)).collect();
            shares.sort_unstable();
            shares
        };
        let (first, second) = layout.split_at(layout.len() / 2);
        assert!(first.iter().all(|start| start.x < full / 2) && second.iter().all(|start| start.x > full / 2), "the first team is in the west, the second in the east");
        assert_eq!(shares(first), shares(second), "the teams of {} have different shares", layout.len() / 2);
    }
}

#[test]
fn saddleback_is_fair_for_one_on_one_two_on_two_and_three_on_three() {
    let map = saddleback();
    check(&map);
    check_four(&map);
    assert_eq!(map, saddleback(), "the same every time");
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let samples = cells + 1;
    // A 3v3 plays the 1v1's starts and the 2v2's, three a side, each of the second team's
    // the first's image turned about the center.
    assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), [4, 6]);
    let three = &map.layouts[1];
    let full = fp_int(map.map_units);
    for (index, &start) in three[..3].iter().enumerate() {
        assert_eq!(three[index + 3], Vec2Fp::new(full - start.x, full - start.y), "the second team's start {index} is the first's turned");
        assert!(map.starts.contains(&start) || map.layouts[0].contains(&start), "a 3v3 start {start:?} is a 1v1 or 2v2 start");
    }
    // Holding six changes nothing else: the 1v1 and 2v2 play the map they did for four.
    let four = passes(&MapSettings { players: 4, ..settings("saddleback").expect("data/maps/saddleback.toml") });
    assert_eq!(MapData { layouts: four.layouts.clone(), ..map.clone() }, four, "six players change only the layouts");
    assert_eq!(four.layouts, map.layouts[..1]);
    // Every start reaches every other.
    let every: Vec<Vec2Fp> = map.starts.iter().chain(map.layouts.iter().flatten()).copied().collect();
    for &from in &every {
        for &to in &every {
            assert!(connected(&map, cell_of(&map, from), cell_of(&map, to)), "{from:?} cannot reach {to:?}");
        }
    }
    // The range runs up the middle column, crossed only through the valleys: three gaps in
    // it, the center one widest.
    let middle = cells / 2;
    let gaps_in = |column: usize| {
        let mut gaps = Vec::new();
        let mut run = 0;
        for y in 0..cells {
            if map.blocked[y * cells + column] {
                if run > 0 {
                    gaps.push(run);
                }
                run = 0;
            } else {
                run += 1;
            }
        }
        if run > 0 {
            gaps.push(run);
        }
        gaps
    };
    let gaps = gaps_in(middle);
    assert_eq!(gaps.len(), 3, "valleys across the middle column: {gaps:?}");
    assert!(gaps[1] > gaps[0] && gaps[1] > gaps[2], "the center valley is the widest: {gaps:?}");
    // A gun at one end of the center valley fires clear over its saddle to the other: the
    // straight line between points 12 units up at either end stays above the floor.
    let height = |x: usize| f64::from(map.heights[middle * samples + x]) / 16.0;
    let (from, to) = (middle + 40, middle - 40);
    let (start, end) = (height(from) + 12.0, height(to) + 12.0);
    for x in to..=from {
        let along = (from - x) as f64 / (from - to) as f64;
        let line = start + (end - start) * along;
        assert!(height(x) < line, "the saddle at column {x}, {:.1} high, hides one end of the valley from the other ({line:.1})", height(x));
    }
    // Each valley is an hourglass: narrower at the middle column than out toward its mouths.
    let toward_mouth = gaps_in(middle - 20);
    assert_eq!(toward_mouth.len(), 3, "the valleys toward their mouths: {toward_mouth:?}");
    for (choke, wider) in gaps.iter().zip(&toward_mouth) {
        assert!(wider > choke, "a valley {choke} cells wide at its choke and {wider} toward its mouth");
    }
    // The valleys hold more deposits than their share of the ground.
    let in_range = |&&(x, _): &&(u32, u32)| (x as usize).abs_diff(middle) < 40;
    assert!(map.deposits.iter().filter(in_range).count() >= 12, "deposits in the valleys");
}

/// Cells any of which is under the water.
fn wet(map: &MapData) -> Vec<bool> {
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let water = map.water_level.to_num::<i32>() << HEIGHT_FRAC_BITS;
    (0..cells * cells)
        .map(|cell| {
            let (x, y) = (cell % cells, cell / cells);
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().any(|&(cx, cy)| i32::from(map.heights[cy * (cells + 1) + cx]) < water)
        })
        .collect()
}

/// What a Central Lake map is, whatever its settings: a lake in the middle that ships sail,
/// land all the way round it, by which every start reaches every other, and islands in the
/// lake with deposits no land route reaches. Returns the share of the map under water, in
/// hundredths, and the narrowest the land is at the middle of a side, in cells.
fn check_lake(map: &MapData) -> (usize, usize) {
    use crate::sim::components::MoveClass;
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let middle = cells / 2;
    let every: Vec<Vec2Fp> = map.starts.iter().chain(map.layouts.iter().flatten()).copied().collect();
    let ring = walked(map, cell_of(map, map.starts[0]));
    let on_ring = |(x, y): (usize, usize)| ring[y * cells + x];
    for &start in &every {
        assert!(on_ring(cell_of(map, start)), "{start:?} cannot be reached from the first start by land");
    }
    // The islands: deposits on open ground that no start reaches by land.
    let on_islands: Vec<(u32, u32)> = map.deposits.iter().copied().filter(|&(x, y)| !on_ring((x as usize, y as usize))).collect();
    assert!(on_islands.len() >= 8, "{} deposits on islands in the lake", on_islands.len());
    assert!(on_islands.len() * 4 <= map.deposits.len(), "most deposits are on the ring: {} of {} are not", on_islands.len(), map.deposits.len());
    // Ships sail the lake: from beside the middle island out toward every side.
    let terrain = crate::sim::terrain::Terrain::from_heights(map.map_units, map.heights.clone(), &map.blocked, map.water_level);
    let water = wet(map);
    let sails = |x: usize, y: usize| terrain.passable_for(MoveClass::Naval, cell_point((x as i32, y as i32)));
    let reach = (0..middle).take_while(|&step| water[middle * cells + middle + step] || !map.blocked[middle * cells + middle + step]).filter(|&step| water[middle * cells + middle + step]).count();
    assert!(reach * 5 >= cells, "the lake reaches {reach} cells east of the middle of {cells}");
    for (x, y) in [(middle + reach / 2, middle), (middle - reach / 2, middle), (middle, middle + reach / 2), (middle, middle - reach / 2)] {
        assert!(sails(x, y), "a ship can sail at {x}, {y}");
    }
    // Hovercraft and seabed walkers reach the islands from the shore.
    for &(x, y) in &on_islands {
        assert!(terrain.passable_for(MoveClass::Hover, cell_point((x as i32, y as i32))), "a hovercraft can stand on the island at {x}, {y}");
    }
    // The land is narrowest at the middle of each side: the necks, wide enough to fight over.
    let neck = (0..middle).take_while(|&y| !map.blocked[y * cells + middle]).count();
    let share = water.iter().filter(|&&wet| wet).count() * 100 / water.len();
    (share, neck)
}

#[test]
fn stillwater_is_a_lake_ringed_by_land_fair_for_one_on_one_up_to_three_on_three() {
    let map = stillwater();
    check(&map);
    check_four(&map);
    assert_eq!(map, stillwater(), "the same every time");
    assert_eq!(bundled("stillwater").as_ref(), Some(&map));
    let (share, neck) = check_lake(&map);
    assert!((30..=45).contains(&share), "the lake is {share}% of the map, about two fifths");
    assert!((40..=90).contains(&neck), "the land north of the lake is {neck} cells wide");
    // A 1v1 uses two opposite corners of the four team starts.
    let team = &map.layouts[0];
    assert_eq!(map.starts, [team[0], team[3]]);
    // A 3v3 adds the middle of each team's shore, and changes nothing but the ground there.
    assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), [4, 6]);
    let three = &map.layouts[1];
    assert_eq!([three[0], three[2]], [team[0], team[1]]);
    let four = central_lake(&MapSettings { players: 4, ..settings("stillwater").expect("data/maps/stillwater.toml") });
    assert_eq!(four.layouts, map.layouts[..1]);
    let middle_bases = [cell_of(&map, three[1]), cell_of(&map, three[4])];
    let elsewhere = |&(x, y): &(u32, u32)| middle_bases.iter().all(|&(bx, by)| (x as usize).abs_diff(bx).max((y as usize).abs_diff(by)) > 22);
    let kept = |cells: &[(u32, u32)]| cells.iter().copied().filter(elsewhere).collect::<Vec<_>>();
    assert_eq!(kept(&four.deposits), kept(&map.deposits));
    assert_eq!(kept(&four.vents), kept(&map.vents));
    // The richest ground on land is between the teams, north and south of the lake.
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let between = |&&(x, y): &&(u32, u32)| (x as usize).abs_diff(cells / 2) < 40 && ((y as usize) < neck || (y as usize) >= cells - neck);
    assert!(map.deposits.iter().filter(between).count() >= 8, "deposits on the necks between the teams");
}

/// How many starts each of a generated map's team layouts has: four, and one for every player.
fn layout_sizes(players: u32) -> Vec<usize> {
    match players {
        2 => vec![],
        4 => vec![4],
        more => vec![4, more as usize],
    }
}

/// A map's settings say which sizes of match it has starts for, as making it finds.
#[test]
fn every_bundled_maps_team_sizes_are_those_it_has_starts_for() {
    for name in BUNDLED {
        let map = bundled(name).expect(name);
        let made: Vec<usize> = std::iter::once(1).chain(map.layouts.iter().map(|layout| layout.len() / 2)).collect();
        assert_eq!(team_sizes(name), made, "{name}");
        // Every 10 km map holds a 3v3, every 15 km one a 4v4, and Saltreach a 6v6.
        let most = match map.map_units / 1024 {
            5 => 1,
            10 => 3,
            15 => 4,
            _ => match name { "twin_passes" => 1, "saltreach" => 6, _ => 4 },
        };
        assert_eq!(made.last(), Some(&most), "{name}");
    }
}

/// The generator makes a fair Central Lake from any settings the game offers: every size,
/// amount of water, kind of terrain, and a spread of seeds.
#[test]
fn every_central_lake_is_fair_and_joined_round_its_shore() {
    for (size_km, players) in [(5, 2), (10, 4), (10, 6), (15, 8), (20, 4)] {
        for (index, (water, terrain, resources)) in [("some", "flat", "sparse"), ("lots", "hilly", "normal"), ("some", "rugged", "rich"), ("lots", "rugged", "normal")].into_iter().enumerate() {
            // The largest maps take longest to make, so fewer of them are tried.
            if size_km == 20 && index % 2 == 0 {
                continue;
            }
            let settings = MapSettings {
                id: "generated".into(),
                name: "Generated".into(),
                kind: "central_lake".into(),
                size_km,
                players,
                seed: 7 + index as u64 * 1_001 + u64::from(size_km),
                resources: resources.into(),
                reclaim: "some".into(),
                terrain: terrain.into(),
                valleys: 0,
                water: water.into(),
                ..MapSettings::default()
            };
            let map = generate(&settings);
            let label = format!("{size_km} km, {water} water, {terrain}, seed {}", settings.seed);
            assert_eq!(map.map_units, size_km as i32 * 1024, "{label}");
            assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), layout_sizes(players), "{label}");
            let (share, neck) = check_lake(&map);
            assert!((12..=45).contains(&share), "{label}: the lake is {share}% of the map");
            assert!(neck >= 20, "{label}: the land north of the lake is {neck} cells wide");
            let full = fp_int(map.map_units);
            assert_eq!(map.starts[1], Vec2Fp::new(full - map.starts[0].x, full - map.starts[0].y), "{label}: the starts mirror");
            assert_eq!(near(&map, map.starts[0], 1_500), near(&map, map.starts[1], 1_500), "{label}: the starts have the same share");
            assert!(near(&map, map.starts[0], 1_500).0 >= 4 && near(&map, map.starts[0], 1_500).1 >= 1, "{label}: a start has deposits and a vent");
            if players >= 4 {
                check_four(&map);
            }
        }
    }
}

/// What an Islands map is, whatever its settings: a home island at each end, with every
/// start of a team on its own and no land route to the other; a sea between that ships
/// cross, and hovercraft and seabed walkers too; and small islands in it with deposits no
/// home island reaches by land. Returns the share of the map that is land, in hundredths,
/// how many deposits the small islands hold, and whether ships can sail behind a home island.
fn check_isles(map: &MapData) -> (usize, usize, bool) {
    use crate::sim::components::MoveClass;
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let full = fp_int(map.map_units);
    let every: Vec<Vec2Fp> = map.starts.iter().chain(map.layouts.iter().flatten()).copied().collect();
    let (west, east) = (walked(map, cell_of(map, map.starts[0])), walked(map, cell_of(map, map.starts[1])));
    let at = |(x, y): (usize, usize)| y * cells + x;
    assert!(map.starts[0].x < full / 2 && map.starts[1].x > full / 2, "Blue starts in the west and Red in the east");
    for &start in &every {
        let (home, away) = if start.x < full / 2 { (&west, &east) } else { (&east, &west) };
        assert!(home[at(cell_of(map, start))], "{start:?} is on its team's home island");
        assert!(!away[at(cell_of(map, start))], "{start:?} has no land route to the other island");
    }
    let terrain = crate::sim::terrain::Terrain::from_heights(map.map_units, map.heights.clone(), &map.blocked, map.water_level);
    let open_to = |class: MoveClass, cell: usize| terrain.passable_for(class, cell_point(((cell % cells) as i32, (cell / cells) as i32)));
    // Ships: from the first water deep enough for them east of Blue's start, to the first
    // west of Red's, and from the same row at the map's west edge, behind Blue's island.
    let sails = |cell: usize| open_to(MoveClass::Naval, cell);
    let (blue, red) = (cell_of(map, map.starts[0]), cell_of(map, map.starts[1]));
    let blue_sea = (blue.0..cells).find(|&x| sails(at((x, blue.1)))).expect("sea east of Blue's island");
    let red_sea = (0..red.0).rev().find(|&x| sails(at((x, red.1)))).expect("sea west of Red's island");
    let sailed = reached(cells, sails, (blue_sea, blue.1));
    assert!(sailed[at((red_sea, red.1))], "ships cross from one home island to the other");
    let behind = (0..blue.0).any(|x| sailed[at((x, blue.1))]);
    // Hovercraft and seabed walkers go from start to start.
    assert!(reached(cells, |cell| open_to(MoveClass::Hover, cell), blue)[at(red)], "hovercraft cross from start to start");
    // The small islands' deposits: on open ground no home island reaches by land.
    let on_isles = map.deposits.iter().filter(|&&(x, y)| !west[at((x as usize, y as usize))] && !east[at((x as usize, y as usize))]).count();
    assert!(on_isles >= 4, "{on_isles} deposits on the small islands");
    assert!(on_isles * 2 <= map.deposits.len(), "the home islands hold most deposits: {on_isles} of {} are not on them", map.deposits.len());
    let land = wet(map).iter().filter(|&&wet| !wet).count() * 100 / (cells * cells);
    (land, on_isles, behind)
}

#[test]
fn scattered_isles_is_two_home_islands_across_a_sea_of_small_ones() {
    let map = scattered_isles();
    check_turned(&map);
    check_four(&map);
    assert_eq!(map, scattered_isles(), "the same every time");
    assert_eq!(bundled("scattered_isles").as_ref(), Some(&map));
    assert_eq!(map.map_units, 20 * 1024);
    let (land, on_isles, behind) = check_isles(&map);
    assert!((35..=50).contains(&land), "{land}% of the map is land, about a fifth of it each home island");
    assert!(on_isles >= 30, "{on_isles} deposits on the small islands");
    assert!(behind, "ships sail all the way round a home island");
    // Starts for four players and for eight, four to an island: a 1v1 uses the two at
    // opposite far ends, and a 2v2 the two either side of each island's middle.
    assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), [4, 8]);
    let (four, eight) = (&map.layouts[0], &map.layouts[1]);
    assert_eq!(map.starts, [eight[0], eight[7]]);
    assert_eq!(four[..], [eight[1], eight[2], eight[5], eight[6]]);
    let full = fp_int(map.map_units);
    let from_middle = |start: &Vec2Fp| (start.y - full / 2).abs();
    assert!(eight.iter().all(|start| from_middle(start) <= from_middle(&map.starts[0])), "the 1v1 starts are the furthest from the middle row");
}

/// The generator makes a fair Islands map from any settings the game offers.
#[test]
fn every_islands_map_is_fair_and_has_no_land_route_between_its_home_islands() {
    for (size_km, players) in [(5, 2), (10, 4), (10, 6), (15, 8), (20, 8)] {
        for (index, (water, terrain, resources)) in [("some", "flat", "sparse"), ("lots", "hilly", "normal"), ("some", "rugged", "rich")].into_iter().enumerate() {
            // The largest maps take longest to make, so fewer of them are tried.
            if size_km == 20 && index != 1 {
                continue;
            }
            let settings = MapSettings {
                id: "generated".into(),
                name: "Generated".into(),
                kind: "islands".into(),
                size_km,
                players,
                seed: 11 + index as u64 * 1_001 + u64::from(size_km),
                resources: resources.into(),
                reclaim: "some".into(),
                terrain: terrain.into(),
                valleys: 0,
                water: water.into(),
                ..MapSettings::default()
            };
            let map = generate(&settings);
            let label = format!("{size_km} km, {water} water, {terrain}, seed {}", settings.seed);
            assert_eq!(map.map_units, size_km as i32 * 1024, "{label}");
            assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), layout_sizes(players), "{label}");
            let (land, ..) = check_isles(&map);
            assert!((25..=55).contains(&land), "{label}: {land}% of the map is land");
            let full = fp_int(map.map_units);
            assert_eq!(map.starts[1], Vec2Fp::new(full - map.starts[0].x, full - map.starts[0].y), "{label}: the starts mirror");
            assert_eq!(near(&map, map.starts[0], 1_500), near(&map, map.starts[1], 1_500), "{label}: the starts have the same share");
            assert!(near(&map, map.starts[0], 1_500).0 >= 4 && near(&map, map.starts[0], 1_500).1 >= 1, "{label}: a start has deposits and a vent");
            if players >= 4 {
                check_four(&map);
            }
        }
    }
}

/// What a player may choose for a generated map comes to its settings, with the usual for
/// what is left unsaid, and what the generator cannot make is refused with the reason.
#[test]
fn a_generated_maps_settings_are_checked() {
    let choose = |kind: &str| Choices { kind: kind.into(), ..Choices::default() };
    let usual = MapSettings::chosen(&choose("central_lake")).expect("the usual lake");
    assert_eq!((usual.size_km, usual.players, usual.seed), (10, 4, 1));
    assert_eq!([usual.resources.as_str(), usual.reclaim.as_str(), usual.terrain.as_str(), usual.water.as_str()], ["normal", "some", "hilly", "some"]);
    // A Passes map has no water, three valleys, and one where it is smallest.
    let passes = MapSettings::chosen(&choose("passes")).expect("the usual passes");
    assert_eq!((passes.water.as_str(), passes.valleys), ("", 3));
    assert_eq!(MapSettings::chosen(&Choices { size_km: Some(5), ..choose("passes") }).expect("small passes").valleys, 1);
    assert!(MapSettings::chosen(&Choices { water: Some("none".into()), ..choose("passes") }).is_ok());
    assert!(MapSettings::chosen(&Choices { water: Some("lots".into()), ..choose("passes") }).is_err_and(|problem| problem.contains("no water")));
    // As many players as the size holds, up to four unless more are asked for.
    assert_eq!(MapSettings::chosen(&Choices { size_km: Some(5), ..choose("islands") }).expect("small islands").players, 2);
    assert_eq!(MapSettings::chosen(&Choices { size_km: Some(20), ..choose("islands") }).expect("large islands").players, 4);
    assert_eq!(MapSettings::chosen(&Choices { size_km: Some(20), players: Some(8), ..choose("islands") }).expect("for eight").players, 8);
    for (wrong, reason) in [
        (choose("archipelago"), "passes, central_lake, islands"),
        (Choices { size_km: Some(12), ..choose("passes") }, "5, 10, 15, or 20 km"),
        (Choices { size_km: Some(5), players: Some(4), ..choose("islands") }, "a 5 km map holds 2 players"),
        (Choices { players: Some(8), ..choose("central_lake") }, "a 10 km map holds 2, 4, or 6 players"),
        (Choices { size_km: Some(20), players: Some(10), ..choose("islands") }, "2, 4, 6, or 8 players"),
        (Choices { resources: Some("plenty".into()), ..choose("islands") }, "sparse, normal, rich"),
        (Choices { reclaim: Some("much".into()), ..choose("islands") }, "none, some, lots"),
        (Choices { terrain: Some("mountains".into()), ..choose("islands") }, "flat, hilly, rugged"),
        (Choices { water: Some("none".into()), ..choose("central_lake") }, "some, lots"),
    ] {
        let problem = MapSettings::chosen(&wrong).expect_err("refused");
        assert!(problem.contains(reason), "{wrong:?} is refused with: {problem}");
    }
}

/// The generator makes a fair map of every kind, at every size, for every count of players
/// the size holds: its own image, every start with the same share as its opposite number,
/// starts for each count of players up to the map's, and the way between the sides that its
/// kind promises.
#[test]
fn every_kind_of_map_is_fair_at_every_size_for_every_count_of_players() {
    for kind in MapSettings::KINDS {
        for size_km in MapSettings::SIZES_KM {
            for players in [2, 4, 6, 8].into_iter().filter(|&players| players <= MapSettings::most_players(size_km)) {
                let choices = Choices { kind: kind.into(), size_km: Some(size_km), players: Some(players), seed: Some(u64::from(size_km * 7 + players)), ..Choices::default() };
                let settings = MapSettings::chosen(&choices).expect("settings the game offers");
                let map = generate(&settings);
                let label = format!("{kind}, {size_km} km, {players} players");
                assert_eq!(map, generate(&settings), "{label}: the same every time");
                assert_eq!(map.map_units, size_km as i32 * 1024, "{label}");
                check_image(&map);
                assert_eq!(map.layouts.iter().map(Vec::len).collect::<Vec<_>>(), layout_sizes(players), "{label}: starts for each count of players");
                let share = near(&map, map.starts[0], 1_500);
                assert_eq!(share, near(&map, map.starts[1], 1_500), "{label}: the 1v1 starts have the same share");
                assert!(share.0 >= 4 && share.1 >= 1, "{label}: a start has {} deposits and {} vents in reach", share.0, share.1);
                if players >= 4 {
                    check_four(&map);
                }
                match kind {
                    "islands" => drop(check_isles(&map)),
                    "central_lake" => drop(check_lake(&map)),
                    _ => {
                        let walked = walked(&map, cell_of(&map, map.starts[0]));
                        let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
                        for &start in map.starts.iter().chain(map.layouts.iter().flatten()) {
                            let (x, y) = cell_of(&map, start);
                            assert!(walked[y * cells + x], "{label}: {start:?} cannot be reached from the first start by land");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn twin_passes_has_a_sea_crossed_by_two_bridges() {
    let map = twin_passes();
    check(&map);
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    // The middle column is sea, except on the two bridges, at about 32% and 68% of the way.
    let middle = cells / 2;
    let water: Vec<usize> = (0..cells).filter(|&y| map.blocked[y * cells + middle]).collect();
    assert!(water.len() > cells / 2, "most of the middle is water: {}", water.len());
    for row in [cells * 32 / 100, cells * 68 / 100] {
        assert!(!map.blocked[row * cells + middle], "a bridge crosses at row {row}");
    }
    let trees = map.scenery.iter().filter(|(kind, _)| *kind == WreckKind::Tree).count();
    assert!(trees > 1_000, "{trees} trees");
    assert_eq!(bundled("twin_passes").as_ref(), Some(&map));
    assert!(bundled("nowhere").is_none());
}
