//! Maps that come with the game. They are this game's own (GAME_SPECIFICATION.md §20), so they
//! can be shipped: each is generated from a fixed seed with whole-number math, so it is the same
//! map on every machine and in every match. Both turn into themselves about the map's center, as
//! the AI's base plan does, so neither side starts better off.
//!
//! * **Highland:** a 10 km plateau of rolling hills, broken by steep rocky outcrops and ridges,
//!   strewn with rock fields to reclaim, with starts in opposite corners.
//! * **Twin Passes:** 20 km, with a sea down the middle crossed by two land bridges, which are
//!   the ways across, and forests on both shores. The starts face each other across the water.
//!
//! Named maps (GAME_SPECIFICATION.md §17.3) are a kind of map and its settings, in a file in
//! data/maps, from which the kind's generator here makes the map: Saddleback is a Passes map,
//! Stillwater a Central Lake, and Scattered Isles an Islands map. Caldera, Sunken Road,
//! Lantern Atoll, Whetstone, Dovetail, Hoarfrost Sound and Saltreach are hand-shaped maps
//! (`shaped`): their files lay their ground out themselves.

use super::components::WreckKind;
use super::config::TERRAIN_CELL_UNITS;
use super::scenario::MapData;
use super::terrain::{add_noise_octave, HEIGHT_FRAC_BITS, SEA_DEPTH_UNITS};
use crate::math::fp::{fp_int, Fp, Vec2Fp};
use crate::math::rng::SimRng;

mod central_lake;
mod draft;
mod highland;
mod islands;
mod passes;
mod twin_passes;

pub use central_lake::central_lake;
use draft::{Draft, Layout, cell_point, chebyshev, eased, gentle, isqrt, place_vents, smooth_line};
pub use highland::highland;
pub use islands::islands;
pub use passes::passes;
pub use twin_passes::twin_passes;

pub mod file;
pub mod shaped;
pub mod survey;

/// The maps that come with the game, by the name `--map` takes.
pub const BUNDLED: [&str; 12] = ["highland", "twin_passes", "saddleback", "stillwater", "scattered_isles", "caldera", "sunken_road", "lantern_atoll", "whetstone", "dovetail", "hoarfrost_sound", "saltreach"];

/// A bundled map by name.
pub fn bundled(name: &str) -> Option<MapData> {
    match name {
        "highland" => Some(highland()),
        "twin_passes" => Some(twin_passes()),
        _ => settings(name).map(|settings| generate(&settings)),
    }
}

/// The sizes of match a bundled map has starts for, in players a side, without making it.
pub fn team_sizes(name: &str) -> Vec<usize> {
    match name {
        "highland" => vec![1, 2, 3],
        "twin_passes" => vec![1],
        _ => settings(name).map(|settings| settings.team_sizes()).unwrap_or_default(),
    }
}

/// What a map file's `climate` may say: how the map looks (src/render/climate.rs), and nothing of
/// how it plays.
pub const CLIMATES: [&str; 6] = ["temperate", "arid", "volcanic", "tropical", "winter", "salt"];

/// A map from its settings, by its kind.
pub fn generate(settings: &MapSettings) -> MapData {
    MapData { climate: settings.climate.clone(), ..made(settings) }
}

fn made(settings: &MapSettings) -> MapData {
    match settings.kind.as_str() {
        "passes" => passes(settings),
        "central_lake" => central_lake(settings),
        "islands" => islands(settings),
        "shaped" => shaped::make(settings).unwrap_or_else(|error| panic!("{}: {error}", settings.id)),
        kind => panic!("{}: {kind} is not a kind of map", settings.id),
    }
}

/// A named map's settings, as its file in data/maps gives them (GAME_SPECIFICATION.md §17.3):
/// a kind of map, and what it is generated from.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapSettings {
    pub id: String,
    pub name: String,
    /// "passes", "central_lake", or "islands".
    pub kind: String,
    pub size_km: u32,
    /// The most players it holds.
    pub players: u32,
    pub seed: u64,
    /// "sparse", "normal", or "rich": deposits and vents.
    pub resources: String,
    /// "none", "some", or "lots": rock fields and woods.
    pub reclaim: String,
    /// "flat", "hilly", or "rugged": the land away from the map's features.
    pub terrain: String,
    /// Passes: how many valleys cross the range, an odd number.
    #[serde(default)]
    pub valleys: u32,
    /// "some" or "lots": how much of the map is under water, within what its kind allows. A
    /// Passes map has none.
    #[serde(default)]
    pub water: String,
    /// One of `CLIMATES`, for how the map looks; empty for the look that goes with its id, which
    /// for any map but those that come with the game is temperate.
    #[serde(default)]
    pub climate: String,
    /// A shaped map's layout, laid out by hand in its file: empty for every other kind.
    #[serde(skip)]
    pub shape: shaped::Shape,
}

/// The keys of a map file that lay out a shaped map, beside the settings every map file has.
const SHAPE_KEYS: [&str; 12] = ["water_level", "start", "teams", "raise", "crater", "sea", "level", "deposits", "vents", "forest", "rocks", "landmark"];

/// A map file's text read: its settings, and a shaped map's layout.
fn read(text: &str) -> Result<MapSettings, String> {
    from_table(toml::from_str(text).map_err(|error: toml::de::Error| error.message().to_string())?)
}

fn from_table(mut table: toml::Table) -> Result<MapSettings, String> {
    let mut layout = toml::Table::new();
    for key in SHAPE_KEYS {
        if let Some(value) = table.remove(key) {
            layout.insert(key.to_string(), value);
        }
    }
    let mut settings: MapSettings = table.try_into().map_err(|error: toml::de::Error| error.message().to_string())?;
    settings.shape = layout.try_into().map_err(|error: toml::de::Error| error.message().to_string())?;
    Ok(settings)
}

/// What a player chose for a generated map (GAME_SPECIFICATION.md §17.3): its kind, and each
/// setting as given, or nothing for the usual.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choices {
    pub kind: String,
    pub size_km: Option<u32>,
    pub players: Option<u32>,
    pub resources: Option<String>,
    pub reclaim: Option<String>,
    pub terrain: Option<String>,
    pub water: Option<String>,
    pub seed: Option<u64>,
}

impl MapSettings {
    /// The kinds of map the generator makes.
    pub const KINDS: [&'static str; 3] = ["passes", "central_lake", "islands"];
    /// The sizes it makes them, in km: those that come to a whole, even number of cells.
    pub const SIZES_KM: [u32; 4] = [5, 10, 15, 20];

    /// The most players a generated map of a size holds: 2 at 5 km, 6 at 10 km, and 8 from 15 km.
    /// A shaped map of 20 km may hold 12 (`shaped::most_players`).
    pub const fn most_players(size_km: u32) -> u32 {
        match size_km {
            0..=5 => 2,
            6..=10 => 6,
            _ => 8,
        }
    }

    /// The sizes of match the map has starts for, in players a side, from a 1v1 up. A shaped map
    /// lists its own; a generated one holds a 2v2 as well as a match for all its players.
    pub fn team_sizes(&self) -> Vec<usize> {
        let mut sizes = vec![1];
        if self.kind == "shaped" {
            sizes.extend(self.shape.teams.iter().map(Vec::len));
        } else {
            sizes.extend([2, self.players as usize / 2].into_iter().filter(|&size| size * 2 <= self.players as usize && size > 1));
        }
        sizes.sort_unstable();
        sizes.dedup();
        sizes
    }

    /// A generated map's settings from what a player chose, or what is wrong with the choice.
    /// Left unsaid: 10 km, as many players as the size holds up to four, normal resources, some
    /// reclaim, hilly, some water where the kind has any, and seed 1.
    pub fn chosen(choices: &Choices) -> Result<Self, String> {
        let one_of = |what: &str, given: &Option<String>, usual: &str, allowed: &[&str]| {
            let word = given.as_deref().unwrap_or(usual);
            if allowed.contains(&word) { Ok(word.to_string()) } else { Err(format!("{what} is {}, not {word}", allowed.join(", "))) }
        };
        if choices.kind.is_empty() {
            return Err(format!("a generated map needs its kind: {}", Self::KINDS.join(", ")));
        }
        let kind = one_of("a map's kind", &Some(choices.kind.clone()), "", &Self::KINDS)?;
        let size_km = choices.size_km.unwrap_or(10);
        if !Self::SIZES_KM.contains(&size_km) {
            return Err(format!("a map is 5, 10, 15, or 20 km, not {size_km}"));
        }
        let most = Self::most_players(size_km);
        let players = choices.players.unwrap_or_else(|| most.min(4));
        if ![2, 4, 6, 8].contains(&players) || players > most {
            return Err(format!("a {size_km} km map holds 2{} players, not {players}", if most >= 8 { ", 4, 6, or 8" } else if most >= 6 { ", 4, or 6" } else { "" }));
        }
        let water = if kind == "passes" {
            match choices.water.as_deref() {
                None | Some("none") => String::new(),
                Some(other) => return Err(format!("a Passes map has no water, not {other}")),
            }
        } else {
            one_of("water", &choices.water, "some", &["some", "lots"])?
        };
        Ok(Self {
            id: "generated".into(),
            name: "Generated".into(),
            // One valley on the smallest Passes, where three would each be too narrow to fight in.
            valleys: if kind == "passes" { if size_km <= 5 { 1 } else { 3 } } else { 0 },
            kind,
            size_km,
            players,
            seed: choices.seed.unwrap_or(1),
            resources: one_of("resources", &choices.resources, "normal", &["sparse", "normal", "rich"])?,
            reclaim: one_of("reclaim", &choices.reclaim, "some", &["none", "some", "lots"])?,
            terrain: one_of("terrain", &choices.terrain, "hilly", &["flat", "hilly", "rugged"])?,
            water,
            climate: String::new(),
            shape: shaped::Shape::default(),
        })
    }

    /// A map file's settings: a TOML file laid out as the named maps' are in data/maps, which a
    /// player wrote or saved from the generator. Checked as a generated map's choices are, so
    /// that a file the generator cannot make says what is wrong with it instead of failing
    /// partway. Its `id` names it in the game, and `name` is what it is called.
    pub fn from_file(text: &str) -> Result<Self, String> {
        let given = read(text).map_err(|error| format!("the map file cannot be read: {error}"))?;
        if !given.climate.is_empty() && !CLIMATES.contains(&given.climate.as_str()) {
            return Err(format!("climate is {}, not {}", CLIMATES.join(", "), given.climate));
        }
        if given.kind == "shaped" {
            return Self::shaped_file(given);
        }
        if !given.shape.is_empty() {
            return Err(format!("only a shaped map lays out its own starts, ground, deposits and scenery, not a {} map", given.kind));
        }
        let usual = Self::chosen(&Choices {
            kind: given.kind.clone(),
            size_km: Some(given.size_km),
            players: Some(given.players),
            resources: Some(given.resources.clone()),
            reclaim: Some(given.reclaim.clone()),
            terrain: Some(given.terrain.clone()),
            water: (!given.water.is_empty()).then(|| given.water.clone()),
            seed: Some(given.seed),
        })?;
        let id = given.id.trim();
        if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("a map file's id is a short name of letters, digits, _ and -".into());
        }
        // A Passes map's valleys: odd, so that one is in the center, and few enough to be wide.
        let most_valleys = if usual.size_km <= 5 { 3 } else { 5 };
        let valleys = if usual.kind == "passes" {
            let valleys = if given.valleys == 0 { usual.valleys } else { given.valleys };
            if valleys % 2 == 0 || valleys > most_valleys {
                return Err(format!("a {} km Passes map has 1{} valleys, not {valleys}", usual.size_km, if most_valleys >= 5 { ", 3, or 5" } else { " or 3" }));
            }
            valleys
        } else if given.valleys != 0 {
            return Err(format!("only a Passes map has valleys, not a {} map", usual.kind));
        } else {
            0
        };
        let name = given.name.trim();
        Ok(Self { id: id.to_string(), name: if name.is_empty() { id.to_string() } else { name.chars().take(64).collect() }, valleys, climate: given.climate, ..usual })
    }

    /// A shaped map's file, checked by making the map.
    fn shaped_file(given: Self) -> Result<Self, String> {
        let one_of = |what: &str, word: &str, allowed: &[&str]| if allowed.contains(&word) { Ok(()) } else { Err(format!("{what} is {}, not {word}", allowed.join(", "))) };
        if !Self::SIZES_KM.contains(&given.size_km) {
            return Err(format!("a map is 5, 10, 15, or 20 km, not {}", given.size_km));
        }
        one_of("resources", &given.resources, &["sparse", "normal", "rich"])?;
        one_of("reclaim", &given.reclaim, &["none", "some", "lots"])?;
        one_of("terrain", &given.terrain, &["flat", "hilly", "rugged"])?;
        if given.valleys != 0 || !given.water.is_empty() {
            return Err("a shaped map lays out its own valleys and water: it has no `valleys` or `water`".into());
        }
        let id = given.id.trim();
        if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("a map file's id is a short name of letters, digits, _ and -".into());
        }
        let name = given.name.trim();
        let settings = Self { id: id.to_string(), name: if name.is_empty() { id.to_string() } else { name.chars().take(64).collect() }, ..given.clone() };
        shaped::make(&settings)?;
        Ok(settings)
    }
}

/// The named maps' settings files, by id.
const NAMED: [(&str, &str); 10] = [
    ("saddleback", include_str!("../../../../data/maps/saddleback.toml")),
    ("stillwater", include_str!("../../../../data/maps/stillwater.toml")),
    ("scattered_isles", include_str!("../../../../data/maps/scattered_isles.toml")),
    ("caldera", include_str!("../../../../data/maps/caldera.toml")),
    ("sunken_road", include_str!("../../../../data/maps/sunken_road.toml")),
    ("lantern_atoll", include_str!("../../../../data/maps/lantern_atoll.toml")),
    ("whetstone", include_str!("../../../../data/maps/whetstone.toml")),
    ("dovetail", include_str!("../../../../data/maps/dovetail.toml")),
    ("hoarfrost_sound", include_str!("../../../../data/maps/hoarfrost_sound.toml")),
    ("saltreach", include_str!("../../../../data/maps/saltreach.toml")),
];

/// A named map's settings, by id.
pub fn settings(id: &str) -> Option<MapSettings> {
    NAMED.iter().find(|(name, _)| *name == id).map(|(_, text)| read(text).unwrap_or_else(|error| panic!("data/maps/{id}.toml: {error}")))
}

/// Saddleback, 10 km: a mountain range across the middle, crossed by three valleys.
pub fn saddleback() -> MapData {
    passes(&settings("saddleback").expect("data/maps/saddleback.toml"))
}

/// Stillwater, 10 km: a lake in the middle, inside a ring of land, with starts in the corners.
pub fn stillwater() -> MapData {
    central_lake(&settings("stillwater").expect("data/maps/stillwater.toml"))
}

/// Scattered Isles, 20 km: a home island at each end, and a sea of small islands between.
pub fn scattered_isles() -> MapData {
    islands(&settings("scattered_isles").expect("data/maps/scattered_isles.toml"))
}

/// How high the hills of a map's open land are, by its terrain setting: broad, middling, and
/// fine, in units.
fn relief(terrain: &str) -> (i32, i32, i32) {
    match terrain {
        "flat" => (20, 6, 2),
        "rugged" => (110, 30, 8),
        _ => (60, 18, 5),
    }
}

#[cfg(test)]
mod tests;
