//! Hand-shaped maps (GAME_SPECIFICATION.md §17.3): a map file of kind `shaped` lays its ground
//! out by hand, stroke by stroke, rather than naming a kind for the generator to draw. Ridges,
//! mesas and canyons are raised or cut along lines; craters are pressed in; seas are dug down to
//! the sea floor; causeways, breaches and ramps set the ground to a height along a line; and the
//! starts, deposits, vents, woods and rock fields are put where the file says.
//!
//! Every stroke is made with its image turned about the map's center, so a shaped map turns into
//! itself as the generated ones do, and neither side starts better off: the file only lays out
//! one side's half of anything that is not on the middle, and the other side gets its image.
//! Where a stroke meets its own image, as a canyon through the middle does, the two are not
//! added: each place takes whichever of the two reaches it more, so the result is the same
//! whichever side is worked out first.
//!
//! Positions and sizes are in map units, 1,024 to a km, from the north-west corner; heights are
//! in units too, over open ground that lies at about 300 (rolling a little either way with the
//! map's `terrain`). Ground that rises more than 15 units across one 20-unit cell is too steep
//! for land units: a stroke whose `edge` is short makes a cliff, and a long one a slope.

use super::{cell_point, chebyshev, relief, Draft, Layout, MapSettings, TERRAIN_CELL_UNITS};
use crate::math::fp::{fp_int, Vec2Fp};
use crate::math::rng::SimRng;
use crate::sim::components::WreckKind;
use crate::sim::scenario::MapData;
use crate::sim::terrain::{add_noise_octave, HEIGHT_FRAC_BITS, SEA_DEPTH_UNITS};

/// A line on the map, or a single point, with the width the stroke covers either side of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    /// One point makes a round stroke; more make a line through them, in order.
    pub points: Vec<[i32; 2]>,
    /// How far either side of the line, or round the point, the stroke is at its full.
    #[serde(default)]
    pub width: i32,
    /// Instead of one width, a width at each point, eased between them along the line: a
    /// canyon that opens into bays, a ridge that thins to a saddle.
    #[serde(default)]
    pub widths: Vec<i32>,
    /// How far beyond `width` it takes to fade back to the ground: short for a cliff, long for a
    /// slope. Nothing short of 3 cells (60 units) of slope a 100-unit rise is gentle enough to
    /// walk.
    #[serde(default)]
    pub edge: i32,
    /// `raise`: how far up (or, below zero, down) it takes the ground. `level`: the height it
    /// sets the ground to, or two heights, from the first point to the last; or none, for a
    /// ramp from the ground's height at its first point to the ground's at its last, as it lies
    /// when the ramp is made: a way down into a canyon or up onto a mesa that meets the ground
    /// at both ends.
    #[serde(default, deserialize_with = "one_or_more")]
    pub height: Vec<i32>,
    /// `raise` only: "flat", a level top with sides over its `edge` (a mesa, a plateau, a
    /// canyon's floor), or "round", rising all the way from its outer edge to its line (a hill,
    /// a mountain ridge).
    #[serde(default)]
    pub profile: String,
    /// `raise` only: up to how many units of craggy relief it adds over itself, more where it is
    /// higher.
    #[serde(default)]
    pub rough: i32,
}

impl Stroke {
    /// Its width where it is widest.
    fn widest(&self) -> i32 {
        self.widths.iter().copied().fold(self.width, i32::max)
    }
}

/// A number, or a list of them.
fn one_or_more<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<i32>, D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Given {
        One(i32),
        More(Vec<i32>),
    }
    Ok(match serde::Deserialize::deserialize(deserializer)? {
        Given::One(value) => vec![value],
        Given::More(values) => values,
    })
}

/// A crater: a bowl pressed into the ground, with a ring of raised rim round it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crater {
    pub at: [i32; 2],
    /// From its center to the crest of its rim.
    pub radius: i32,
    /// How far its floor lies under the ground round it.
    pub depth: i32,
    /// How far its rim's crest rises over the ground round it.
    pub rim: i32,
    /// How wide the rim is, from its foot outside to its foot inside.
    pub rim_width: i32,
    /// Up to how many units of craggy relief it adds over its rim.
    #[serde(default)]
    pub rough: i32,
}

/// A wood or a rock field: so many trees or rocks scattered within `radius` of a point.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clump {
    pub at: [i32; 2],
    pub radius: i32,
    pub count: u32,
}

/// A named place on the map, for players to call it by: shown on the map's picture and over the
/// ground when the camera is far out.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Landmark {
    pub name: String,
    pub at: [i32; 2],
}

/// Everything a shaped map's file lays out, beside the settings every map file has.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// The height of the sea's surface; nothing for a dry map. The sea floor is
    /// `SEA_DEPTH_UNITS` under it.
    #[serde(default)]
    pub water_level: Option<i32>,
    /// Blue's start in a 1v1; Red's is its image.
    #[serde(default)]
    pub start: Option<[i32; 2]>,
    /// Blue's team's starts for each size of team match the map holds (2, 3, 4 or 6 a side); Red's team's are their
    /// images, in the same order.
    #[serde(default)]
    pub teams: Vec<Vec<[i32; 2]>>,
    #[serde(default)]
    pub raise: Vec<Stroke>,
    #[serde(default)]
    pub crater: Vec<Crater>,
    #[serde(default)]
    pub sea: Vec<Stroke>,
    #[serde(default)]
    pub level: Vec<Stroke>,
    /// Deposits besides the ones every start gets beside it.
    #[serde(default)]
    pub deposits: Vec<[i32; 2]>,
    #[serde(default)]
    pub vents: Vec<[i32; 2]>,
    #[serde(default)]
    pub forest: Vec<Clump>,
    #[serde(default)]
    pub rocks: Vec<Clump>,
    #[serde(default)]
    pub landmark: Vec<Landmark>,
}

impl Shape {
    /// Whether a file gave any of it: only a shaped map may.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// How far round a start the ground is flattened for its base, in cells.
const BASE_CELLS: i32 = 30;
/// The most strokes, clumps, deposits and so on a file may give, all told.
const MOST_PIECES: usize = 400;

/// The most players a shaped map of a size holds: as a generated one does, but 12 at 20 km.
const fn most_players(size_km: u32) -> u32 {
    if size_km >= 20 { 12 } else { MapSettings::most_players(size_km) }
}

/// Something wrong with a shaped map: what, and the place in its file that it is about, if it is
/// about one (the editor points at it).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Problem {
    pub text: String,
    pub at: Option<[i32; 2]>,
}

/// What is wrong with a shaped map's pieces, if anything, that leaves nothing to make.
fn check_pieces(settings: &MapSettings) -> Result<(), String> {
    let shape = &settings.shape;
    let map = settings.size_km as i32 * 1024;
    let inside = |what: &str, at: [i32; 2]| {
        if (0..=map).contains(&at[0]) && (0..=map).contains(&at[1]) { Ok(()) } else { Err(format!("{what} at {}, {} is off the {map}-unit map", at[0], at[1])) }
    };
    let size = |what: &str, value: i32, least: i32| {
        if (least..=map).contains(&value) { Ok(()) } else { Err(format!("{what} is {value}: from {least} to {map}")) }
    };
    let pieces = shape.raise.len() + shape.crater.len() + shape.sea.len() + shape.level.len() + shape.deposits.len() + shape.vents.len() + shape.forest.len() + shape.rocks.len() + shape.landmark.len();
    if pieces > MOST_PIECES {
        return Err(format!("a shaped map has at most {MOST_PIECES} pieces, not {pieces}"));
    }
    let start = shape.start.ok_or("a shaped map needs `start`, Blue's start in a 1v1")?;
    inside("the start", start)?;
    // Each team match's starts: two, three, four, or six a team, one list for each size.
    let mut sizes: Vec<usize> = shape.teams.iter().map(Vec::len).collect();
    sizes.sort_unstable();
    // As the other kinds of map do: a 2v2 on any map for more than two, and larger ones beside it.
    let in_order = sizes.windows(2).all(|pair| pair[0] < pair[1]);
    if !in_order || sizes.iter().any(|size| ![2, 3, 4, 6].contains(size)) || sizes.first().is_some_and(|&least| least != 2) {
        return Err("`teams` lists a team of 2 starts, and may list teams of 3, 4 and 6 as well, one list for each size".into());
    }
    let players = sizes.last().map_or(2, |&most| most as u32 * 2);
    if settings.players != players {
        return Err(format!("a shaped map with those teams holds {players} players, so `players` is {players}, not {}", settings.players));
    }
    let most = most_players(settings.size_km);
    if players > most {
        return Err(format!("a {} km map holds at most {most} players, not {players}", settings.size_km));
    }
    for at in shape.teams.iter().flatten() {
        inside("a team start", *at)?;
    }
    for (kind, strokes) in [("raise", &shape.raise), ("sea", &shape.sea), ("level", &shape.level)] {
        for stroke in strokes {
            if stroke.points.is_empty() || stroke.points.len() > 64 {
                return Err(format!("a [[{kind}]] has from 1 to 64 points, not {}", stroke.points.len()));
            }
            // A line may run on off the map's edge, up to a quarter of the map beyond it.
            for &at in &stroke.points {
                if !(-map / 4..=map + map / 4).contains(&at[0]) || !(-map / 4..=map + map / 4).contains(&at[1]) {
                    return Err(format!("a [[{kind}]] point at {}, {} is more than a quarter of the map off its edge", at[0], at[1]));
                }
            }
            if stroke.widths.is_empty() {
                size(&format!("a [[{kind}]]'s width"), stroke.width, 1)?;
            } else if stroke.width != 0 {
                return Err(format!("a [[{kind}]] has one width or a width at each point, not both"));
            }
            if !stroke.widths.is_empty() && stroke.widths.len() != stroke.points.len() {
                return Err(format!("a [[{kind}]]'s widths are one for each of its points: {} points, {} widths", stroke.points.len(), stroke.widths.len()));
            }
            for &width in &stroke.widths {
                size(&format!("a [[{kind}]]'s width"), width, 1)?;
            }
            size(&format!("a [[{kind}]]'s edge"), stroke.edge, 0)?;
            let heights = match kind {
                "raise" => 1..=1,
                "level" => 0..=2,
                _ => 0..=0,
            };
            if !heights.contains(&stroke.height.len()) || stroke.height.iter().any(|height| !(-1_000..=1_000).contains(height)) {
                return Err(format!("a [[{kind}]] has {} height{}, each from -1000 to 1000", if kind == "level" { "none, one, or two" } else if kind == "raise" { "one" } else { "no" }, if kind == "sea" { "" } else { "s" }));
            }
            if kind != "raise" && (!stroke.profile.is_empty() || stroke.rough != 0) {
                return Err(format!("only a [[raise]] has a profile or roughness, not a [[{kind}]]"));
            }
            if !["", "flat", "round"].contains(&stroke.profile.as_str()) {
                return Err(format!("a [[raise]]'s profile is flat or round, not {}", stroke.profile));
            }
            if !(0..=200).contains(&stroke.rough) {
                return Err(format!("a [[raise]]'s roughness is from 0 to 200, not {}", stroke.rough));
            }
        }
    }
    for crater in &shape.crater {
        inside("a [[crater]]", crater.at)?;
        size("a [[crater]]'s radius", crater.radius, 20)?;
        size("a [[crater]]'s rim width", crater.rim_width, 20)?;
        if !(0..=1_000).contains(&crater.depth) || !(0..=1_000).contains(&crater.rim) || !(0..=200).contains(&crater.rough) {
            return Err("a [[crater]]'s depth and rim are from 0 to 1000, and its roughness from 0 to 200".into());
        }
    }
    match shape.water_level {
        Some(level) if !(SEA_DEPTH_UNITS..=1_000).contains(&level) => return Err(format!("the water level is from {SEA_DEPTH_UNITS} to 1000, not {level}")),
        None if !shape.sea.is_empty() => return Err("a map with a [[sea]] needs its `water_level`".into()),
        _ => {}
    }
    for &at in shape.deposits.iter().chain(&shape.vents) {
        inside("a deposit or vent", at)?;
    }
    for clump in shape.forest.iter().chain(&shape.rocks) {
        inside("a wood or rock field", clump.at)?;
        size("a wood or rock field's radius", clump.radius, 20)?;
        if clump.count > 200 {
            return Err(format!("a wood or rock field has at most 200 pieces, not {}", clump.count));
        }
    }
    for landmark in &shape.landmark {
        inside("a landmark", landmark.at)?;
        if landmark.name.trim().is_empty() || landmark.name.chars().count() > 40 {
            return Err("a landmark's name is from 1 to 40 letters".into());
        }
    }
    Ok(())
}

/// The starts that are too near another, or its image, for both to have a base of their own.
fn crowded(settings: &MapSettings) -> Vec<Problem> {
    let shape = &settings.shape;
    let map = settings.size_km as i32 * 1024;
    let mut problems = Vec::new();
    let cells = map / TERRAIN_CELL_UNITS;
    let cell = |at: [i32; 2]| ((at[0] / TERRAIN_CELL_UNITS).min(cells - 1), (at[1] / TERRAIN_CELL_UNITS).min(cells - 1));
    let turned = |(x, y): (i32, i32)| (cells - 1 - x, cells - 1 - y);
    for team in shape.start.iter().map(|&start| vec![start]).chain(shape.teams.iter().cloned()) {
        let mine: Vec<(i32, i32)> = team.iter().map(|&at| cell(at)).collect();
        let every: Vec<(i32, i32)> = mine.iter().copied().chain(mine.iter().map(|&at| turned(at))).collect();
        for (index, &one) in every.iter().enumerate() {
            if every[index + 1..].iter().any(|&other| chebyshev(one, other) < BASE_CELLS * 2) {
                let at = team[index % team.len()];
                let problem = Problem { text: format!("the start at {}, {} is too near another start, or its image, for both to have room for a base", one.0 * TERRAIN_CELL_UNITS, one.1 * TERRAIN_CELL_UNITS), at: Some(at) };
                if !problems.iter().any(|known: &Problem| known.at == problem.at) {
                    problems.push(problem);
                }
            }
        }
    }
    problems
}

/// A square root, rounded down, of a whole number.
fn root(value: i64) -> i64 {
    value.max(0).isqrt()
}

/// Smoothstep of a share from 0 to 256.
fn smooth(share: i64) -> i64 {
    let t = share.clamp(0, 256);
    t * t * (768 - 2 * t) / 65_536
}

/// One straight piece of a stroke's line, with what measuring from it takes.
struct Piece {
    from: (i64, i64),
    across: (i64, i64),
    /// Its length squared, and its length.
    span: i64,
    length: i64,
    /// How long the line is before it.
    before: i64,
    /// The width at its start, and how much that changes by its end.
    width: i64,
    widens: i64,
    /// The box round it: left, top, right, bottom.
    bounds: (i64, i64, i64, i64),
}

/// A stroke's line, ready to be measured from.
struct Line {
    pieces: Vec<Piece>,
    total: i64,
    widest: i64,
    edge: i64,
}

impl Line {
    fn new(stroke: &Stroke) -> Self {
        let width = |index: usize| i64::from(stroke.widths.get(index).copied().unwrap_or(stroke.width));
        let to = |index: usize| stroke.points.get(index).map_or((0, 0), |point| (i64::from(point[0]), i64::from(point[1])));
        let mut before = 0;
        // A single point is a piece of no length.
        let pieces = (0..stroke.points.len().max(2) - 1)
            .map(|index| {
                let end = if stroke.points.len() == 1 { index } else { index + 1 };
                let (from, until) = (to(index), to(end));
                let across = (until.0 - from.0, until.1 - from.1);
                let span = across.0.pow(2) + across.1.pow(2);
                let length = root(span);
                before += length;
                let bounds = (from.0.min(until.0), from.1.min(until.1), from.0.max(until.0), from.1.max(until.1));
                Piece { from, across, span, length, before: before - length, width: width(index), widens: width(end) - width(index), bounds }
            })
            .collect();
        Self { pieces, total: before.max(1), widest: i64::from(stroke.widest()), edge: i64::from(stroke.edge) }
    }

    /// How far a place is outside the stroke's full width (below zero, inside it), how far along
    /// the line its nearest point is, as a share of the line's length from 0 to 65,536, and the
    /// line's width there. Where the width changes along a line, the place is measured from
    /// whichever piece of the line it is least outside, so that the stroke's edge runs on
    /// smoothly round a bend. Nothing where the stroke does not reach.
    fn nearest(&self, at: (i64, i64)) -> Option<(i64, i64, i64)> {
        let mut found = None;
        // At its very edge it still reaches, where it has none to fade over.
        let mut best = self.edge + 1;
        for piece in &self.pieces {
            // No nearer than the box round it is: most pieces of a long line are passed by here.
            let (left, top, right, bottom) = piece.bounds;
            let away = (left - at.0).max(at.0 - right).max((top - at.1).max(at.1 - bottom));
            if away - self.widest >= best {
                continue;
            }
            // How far along this piece the nearest point is, from 0 to 65,536.
            let ((ax, ay), (dx, dy)) = (piece.from, piece.across);
            let t = if piece.span == 0 { 0 } else { (((at.0 - ax) * dx + (at.1 - ay) * dy) * 65_536 / piece.span).clamp(0, 65_536) };
            let (px, py) = (ax + dx * t / 65_536, ay + dy * t / 65_536);
            let here = piece.width + piece.widens * smooth(t / 256) / 256;
            let outside = root((at.0 - px).pow(2) + (at.1 - py).pow(2)) - here;
            if outside < best {
                best = outside;
                found = Some((outside, (piece.before + piece.length * t / 65_536) * 65_536 / self.total, here));
            }
        }
        found
    }
}

/// How much of a stroke reaches a place `outside` its full width, from 0 to 256: all of it
/// within its width, fading over its edge; or, `round`, rising all the way in from its outer
/// edge to its line.
fn reach(width: i64, edge: i32, round: bool, outside: i64) -> i64 {
    let edge = i64::from(edge);
    if round {
        smooth(256 * (edge - outside) / (width + edge).max(1))
    } else if outside <= 0 {
        256
    } else {
        smooth(256 * (edge - outside) / edge.max(1))
    }
}

/// The samples a stroke can reach: the box round its points, out by `out`, in samples.
fn bounds(points: &[[i32; 2]], out: i32, samples: i32) -> (i32, i32, i32, i32) {
    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for point in points {
        left = left.min(point[0] - out);
        top = top.min(point[1] - out);
        right = right.max(point[0] + out);
        bottom = bottom.max(point[1] + out);
    }
    let sample = |units: i32| (units / TERRAIN_CELL_UNITS).clamp(0, samples - 1);
    (sample(left), sample(top), sample(right) + 1, sample(bottom) + 1)
}

/// What a stroke does to the ground at a place, if it reaches it: how strongly, from 0 to 256,
/// and to what.
type Effect<'a> = dyn Fn((i64, i64)) -> Option<(i64, i64)> + 'a;

impl Draft {
    /// Works a stroke and its image into the ground. `effect` says what the stroke does at a
    /// place: `add`ed to the ground, or a height the ground is blended toward by its strength.
    /// At each sample the stroke and its image both have their say, and the stronger one wins,
    /// so the ground stays its own image.
    fn stroke(&mut self, points: &[[i32; 2]], out: i32, add: bool, effect: &Effect<'_>) {
        let samples = self.samples as i32;
        let map = i64::from(self.map_units());
        let mine = bounds(points, out, samples);
        let image = {
            let (left, top, right, bottom) = mine;
            (samples - 1 - right.min(samples - 1), samples - 1 - bottom.min(samples - 1), samples - 1 - left, samples - 1 - top)
        };
        let within = |(left, top, right, bottom): (i32, i32, i32, i32), x: i32, y: i32| (left..=right).contains(&x) && (top..=bottom).contains(&y);
        for (index, area) in [mine, image].into_iter().enumerate() {
            let (left, top, right, bottom) = area;
            for y in top..=bottom.min(samples - 1) {
                for x in left..=right.min(samples - 1) {
                    if index == 1 && within(mine, x, y) {
                        continue;
                    }
                    let at = (i64::from(x * TERRAIN_CELL_UNITS), i64::from(y * TERRAIN_CELL_UNITS));
                    let own = if index == 0 { effect(at) } else { None };
                    let other = if within(image, x, y) { effect((map - at.0, map - at.1)) } else { None };
                    let chosen = match (own, other) {
                        (Some(a), Some(b)) if a.0 == b.0 => Some((a.0, (a.1 + b.1) / 2)),
                        (Some(a), Some(b)) => Some(if a.0 > b.0 { a } else { b }),
                        (a, b) => a.or(b),
                    };
                    let Some((strength, value)) = chosen else { continue };
                    let height = &mut self.heights[y as usize * self.samples + x as usize];
                    let old = i64::from(*height);
                    let new = if add { old + value } else { (old * (256 - strength) + value * strength) / 256 };
                    *height = new.clamp(0, i64::from(i16::MAX)) as i16;
                }
            }
        }
    }
}

/// A shaped map from its settings, or what is wrong with them.
pub(super) fn make(settings: &MapSettings) -> Result<MapData, String> {
    check_pieces(settings)?;
    if let Some(problem) = crowded(settings).into_iter().next() {
        return Err(problem.text);
    }
    let (map, problems) = lay_out(settings);
    problems.into_iter().next().map_or(Ok(map), |problem| Err(problem.text))
}

/// A shaped map as far as it can be made, with everything wrong with it: what the editor shows
/// while a map is being worked on. No map where its pieces themselves make no sense.
pub(super) fn try_make(settings: &MapSettings) -> (Option<MapData>, Vec<Problem>) {
    if let Err(text) = check_pieces(settings) {
        return (None, vec![Problem { text, at: None }]);
    }
    let mut problems = crowded(settings);
    let (map, more) = lay_out(settings);
    problems.extend(more);
    (Some(map), problems)
}

/// The map that `settings`, whose pieces are checked, lay out. A start, deposit or vent that
/// does not fit where it is put is left out and told.
fn lay_out(settings: &MapSettings) -> (MapData, Vec<Problem>) {
    let mut problems = Vec::new();
    let shape = &settings.shape;
    let cells = (settings.size_km as i32 * 1024 / TERRAIN_CELL_UNITS) as usize;
    let mut draft = Draft::new(cells, settings.seed, 300);
    let (broad, middling, fine) = relief(&settings.terrain);
    draft.hills(80, broad);
    draft.hills(24, middling);
    draft.hills(8, fine);
    draft.symmetrize();
    // Craggy relief for rough strokes, from -512 to 512, its own image as the ground is.
    let samples = draft.samples;
    let mut crags = vec![0_i16; samples * samples];
    let mut rng = SimRng::new(settings.seed ^ 0x5348_4150);
    add_noise_octave(&mut crags, samples, 14, 300, &mut rng);
    add_noise_octave(&mut crags, samples, 5, 212, &mut rng);
    let last = crags.len() - 1;
    for index in 0..crags.len() / 2 {
        let average = ((i32::from(crags[index]) + i32::from(crags[last - index])) / 2) as i16;
        crags[index] = average;
        crags[last - index] = average;
    }
    let crag = |at: (i64, i64)| i64::from(crags[(at.1 / i64::from(TERRAIN_CELL_UNITS)) as usize * samples + (at.0 / i64::from(TERRAIN_CELL_UNITS)) as usize]);
    let raw = |units: i64| units << HEIGHT_FRAC_BITS;

    let floor = shape.water_level.map(|level| i64::from(level - SEA_DEPTH_UNITS));
    for stroke in &shape.sea {
        let (line, floor) = (Line::new(stroke), floor.expect("checked: a sea has a water level"));
        let effect = |at: (i64, i64)| {
            let (outside, _, width) = line.nearest(at)?;
            let share = reach(width, stroke.edge, false, outside);
            (share > 0).then(|| (share, raw(floor)))
        };
        draft.stroke(&stroke.points, stroke.widest() + stroke.edge, false, &effect);
    }
    for stroke in &shape.raise {
        let line = Line::new(stroke);
        let (round, height) = (stroke.profile == "round", i64::from(stroke.height[0]));
        let effect = |at: (i64, i64)| {
            let (outside, _, width) = line.nearest(at)?;
            let share = reach(width, stroke.edge, round, outside);
            (share > 0).then(|| {
                let rough = i64::from(stroke.rough) * crag(at) / 512;
                (share * (height.abs() + rough.abs()) / 256, raw((height + rough) * share / 256))
            })
        };
        draft.stroke(&stroke.points, stroke.widest() + stroke.edge, true, &effect);
    }
    for crater in &shape.crater {
        let (radius, half_rim) = (i64::from(crater.radius), i64::from(crater.rim_width) / 2);
        let effect = |at: (i64, i64)| {
            let off = root((at.0 - i64::from(crater.at[0])).pow(2) + (at.1 - i64::from(crater.at[1])).pow(2));
            if off > radius + half_rim {
                return None;
            }
            // The rim: a round ridge along the crest. The bowl: falling from the rim's inner
            // foot to its floor, which is flat over its middle half.
            let rim = smooth(256 * (half_rim - (off - radius).abs()) / half_rim.max(1));
            let inner = (radius - half_rim).max(1);
            let bowl = if off >= inner { 0 } else { smooth(256 * (inner - off) * 2 / inner) };
            let crest = i64::from(crater.rim) + i64::from(crater.rough) * crag(at) / 512;
            let value = crest * rim / 256 - i64::from(crater.depth) * bowl / 256;
            Some((value.abs(), raw(value)))
        };
        draft.stroke(&[crater.at], crater.radius + crater.rim_width, true, &effect);
    }
    for stroke in &shape.level {
        // With no height given, from the ground at one end to the ground at the other.
        let ground = |at: [i32; 2]| {
            let sample = |units: i32| (units / TERRAIN_CELL_UNITS).clamp(0, draft.samples as i32 - 1) as usize;
            i64::from(draft.heights[sample(at[1]) * draft.samples + sample(at[0])]) >> HEIGHT_FRAC_BITS
        };
        let line = Line::new(stroke);
        let ends = (stroke.points[0], stroke.points[stroke.points.len() - 1]);
        let (from, to) = match stroke.height[..] {
            [] => (ground(ends.0), ground(ends.1)),
            [level] => (i64::from(level), i64::from(level)),
            [from, to, ..] => (i64::from(from), i64::from(to)),
        };
        let effect = |at: (i64, i64)| {
            let (outside, along, width) = line.nearest(at)?;
            let share = reach(width, stroke.edge, false, outside);
            (share > 0).then(|| (share, raw(from + (to - from) * along / 65_536)))
        };
        draft.stroke(&stroke.points, stroke.widest() + stroke.edge, false, &effect);
    }

    // Each start's base, and its image's, on flat ground.
    let units_cells = cells as i32;
    let cell = |at: [i32; 2]| ((at[0] / TERRAIN_CELL_UNITS).min(units_cells - 1), (at[1] / TERRAIN_CELL_UNITS).min(units_cells - 1));
    let start = cell(shape.start.expect("checked"));
    let mut bases = vec![start];
    let mut given = vec![shape.start.expect("checked")];
    for &at in shape.teams.iter().flatten() {
        if !bases.contains(&cell(at)) {
            bases.push(cell(at));
            given.push(at);
        }
    }
    for &base in &bases {
        draft.flatten(base, BASE_CELLS);
        draft.flatten(draft.turned(base), BASE_CELLS);
    }
    // No sea deeper than its floor.
    if let Some(floor) = floor {
        let floor = raw(floor) as i16;
        for height in &mut draft.heights {
            *height = (*height).max(floor);
        }
    }

    let water_raw = shape.water_level.map_or(i32::MIN, |level| level << HEIGHT_FRAC_BITS);
    let blocked = draft.blocked(water_raw);
    let mut layout = Layout { cells: units_cells, blocked: &blocked, deposits: Vec::new(), vents: Vec::new(), scenery: Vec::new() };
    let named = |at: [i32; 2]| format!("{}, {}", at[0], at[1]);
    for (&base, &at) in bases.iter().zip(&given) {
        if !layout.open(base, 3) {
            problems.push(Problem { text: format!("the start at {} is not on open, level ground", named(at)), at: Some(at) });
        }
        let beside: &[(i32, i32)] = match settings.resources.as_str() {
            "sparse" => &[(-6, -4), (5, -6), (-4, 7)],
            "rich" => &[(-6, -4), (5, -6), (-4, 7), (7, 5), (-10, 2), (2, 10)],
            _ => &[(-6, -4), (5, -6), (-4, 7), (7, 5)],
        };
        for offset in beside {
            layout.deposit((base.0 + offset.0, base.1 + offset.1));
        }
    }
    for &at in &shape.deposits {
        if !layout.deposit(cell(at)) {
            problems.push(Problem { text: format!("the deposit at {} is not on open, level ground clear of the others, or its image is not", named(at)), at: Some(at) });
        }
    }
    for &at in &shape.vents {
        if !layout.vent(cell(at)) {
            problems.push(Problem { text: format!("the vent at {} does not fit on open, level ground clear of deposits and other vents, or its image does not", named(at)), at: Some(at) });
        }
    }
    let amount = match settings.reclaim.as_str() {
        "none" => 0,
        "lots" => 2,
        _ => 1,
    };
    let turned_bases: Vec<(i32, i32)> = bases.iter().map(|&base| layout.turned(base)).collect();
    let away = |at: (i32, i32)| bases.iter().chain(&turned_bases).any(|&base| chebyshev(at, base) <= BASE_CELLS - 4);
    for (kind, clumps) in [(WreckKind::Tree, &shape.forest), (WreckKind::Rock, &shape.rocks)] {
        for clump in clumps {
            let center = Vec2Fp::new(fp_int(clump.at[0]), fp_int(clump.at[1]));
            layout.clump(&mut draft.rng, kind, center, clump.count as usize * amount, clump.radius, &away);
        }
    }

    let point = |at: (i32, i32)| cell_point(at);
    let image = |at: (i32, i32)| cell_point((units_cells - 1 - at.0, units_cells - 1 - at.1));
    let starts = [point(start), image(start)];
    let mut teams = shape.teams.clone();
    teams.sort_by_key(Vec::len);
    let layouts = teams
        .iter()
        .map(|team| {
            let mine: Vec<(i32, i32)> = team.iter().map(|&at| cell(at)).collect();
            mine.iter().map(|&at| point(at)).chain(mine.iter().map(|&at| image(at))).collect()
        })
        .collect();
    let (deposits, vents, scenery) = (layout.deposits, layout.vents, layout.scenery);
    let water_level = fp_int(shape.water_level.unwrap_or(-1000));
    let landmarks = shape.landmark.iter().map(|landmark| (landmark.name.trim().to_string(), Vec2Fp::new(fp_int(landmark.at[0]), fp_int(landmark.at[1])))).collect();
    (MapData { name: settings.id.clone(), climate: String::new(), map_units: draft.map_units(), heights: draft.heights, blocked, water_level, deposits, vents, starts, layouts, scenery, landmarks }, problems)
}
