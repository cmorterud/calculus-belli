//! The website's map editor (assets/web/map-editor.js), on the game's side: it opens and writes map
//! files, and draws a hand-shaped map as the game will make it while it is being worked on, with
//! what is wrong with it. The page has no generator or file format of its own, so what it shows is
//! what is played. It runs this in a worker of its own, through `map_editor_*` in src/main.rs.

use crate::minimap::land_colors;
use crate::render::camera::HeightField;
use crate::render::climate::{usual_climate, Climate};
use crate::sim::components::WreckKind;
use crate::sim::config::TERRAIN_CELL_UNITS;
use crate::sim::maps::survey::{land_reach, survey};
use crate::sim::maps::MapSettings;
use crate::sim::scenario::MapData;
use crate::sim::terrain::HEIGHT_FRAC_BITS;

/// A map file, as the JSON the editor works on. Its look is said even where the file leaves it to
/// the map's name, since a copy gets another name.
pub fn open(file: &str) -> Result<String, String> {
    let mut settings = MapSettings::draft(file)?;
    if settings.climate.is_empty() {
        settings.climate = usual_climate(&settings.id).into();
    }
    Ok(settings.to_json().to_string())
}

/// The editor's JSON as a map file.
pub fn file(map: &str) -> Result<String, String> {
    Ok(MapSettings::from_json(map)?.to_file())
}

/// Whether land units get about a cell of the map.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Way {
    Open = 0,
    /// Too steep to cross.
    Steep = 1,
    Water = 2,
    /// Open, but with no way to it over land from Blue's start.
    CutOff = 3,
}

/// The map as it is so far.
pub struct Sketch {
    /// JSON: `problems` that keep it from being played, each a `text` and where in the map (`at`, or
    /// null); `units`, a side; and where its `deposits`, `vents`, `starts`, `trees` and `rocks` came
    /// to be, those made for it among them, in map units; the places among them that armies `cut_off`
    /// cannot reach; whether land `joined` the two sides; and its `water` level or null.
    pub about: String,
    /// Red, green, blue and alpha for each pixel, the far edge (the largest y) first. Empty, as are
    /// the rest, for a map whose pieces make no sense.
    pub picture: Vec<u8>,
    /// The ground's height at each corner of each cell, in sixteenths, from y = 0 up.
    pub heights: Vec<i16>,
    /// A `Way` a cell, from y = 0 up.
    pub ways: Vec<u8>,
}

/// Draws the editor's JSON, `side` pixels a side, or as many as the map has cells if that is fewer.
pub fn sketch(map: &str, side: usize) -> Result<Sketch, String> {
    let settings = MapSettings::from_json(map)?;
    let survey = survey(&settings);
    let problems = serde_json::to_value(&survey.problems).map_err(|error| error.to_string())?;
    let Some(map) = survey.map else {
        return Ok(Sketch { about: serde_json::json!({ "problems": problems }).to_string(), picture: Vec::new(), heights: Vec::new(), ways: Vec::new() });
    };
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let water = map.water_level.to_num::<f64>();
    let climate = Climate::for_map(&map);
    let reached = land_reach(&map);
    let ways = ways(&map, &reached);

    let middle = |&(x, y): &(u32, u32)| [x as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2, y as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2];
    let units = |at: &crate::math::fp::Vec2Fp| [at.x.to_num::<i32>(), at.y.to_num::<i32>()];
    let can_reach = |at: &[i32; 2]| reached[(at[1] / TERRAIN_CELL_UNITS) as usize * cells + (at[0] / TERRAIN_CELL_UNITS) as usize];
    let deposits: Vec<_> = map.deposits.iter().map(middle).collect();
    let vents: Vec<_> = map.vents.iter().map(middle).collect();
    let mut starts: Vec<_> = map.starts.iter().chain(map.layouts.iter().flatten()).map(units).collect();
    starts.sort_unstable();
    starts.dedup();
    let scenery = |wanted: WreckKind| map.scenery.iter().filter(|(kind, _)| *kind == wanted).map(|(_, at)| units(at)).collect::<Vec<_>>();
    let cut_off: Vec<_> = deposits.iter().chain(&vents).chain(&starts).filter(|at| !can_reach(at)).collect();
    let about = serde_json::json!({
        "problems": problems,
        "units": map.map_units,
        "deposits": deposits,
        "vents": vents,
        "starts": starts,
        "trees": scenery(WreckKind::Tree),
        "rocks": scenery(WreckKind::Rock),
        "cut_off": cut_off,
        "joined": can_reach(&units(&map.starts[1])),
        "water": settings.shape.water_level,
    });

    let heights = HeightField::new(cells + 1, map.heights.clone(), f64::from(TERRAIN_CELL_UNITS), 1.0 / f64::from(1 << HEIGHT_FRAC_BITS));
    let picture = land_colors(&heights, water, &climate, side.clamp(2, cells)).iter().flat_map(|color| color.to_array()).collect();
    Ok(Sketch { about: about.to_string(), picture, heights: map.heights, ways })
}

fn ways(map: &MapData, reached: &[bool]) -> Vec<u8> {
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let samples = cells + 1;
    let water = map.water_level.to_num::<i32>() << HEIGHT_FRAC_BITS;
    let highest = |x: usize, y: usize| [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| i32::from(map.heights[y * samples + x])).into_iter().max().unwrap_or(0);
    (0..cells * cells)
        .map(|cell| {
            let way = if reached[cell] {
                Way::Open
            } else if highest(cell % cells, cell / cells) < water {
                Way::Water
            } else if map.blocked[cell] {
                Way::Steep
            } else {
                Way::CutOff
            };
            way as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATOLL: &str = include_str!("../data/maps/lantern_atoll.toml");

    #[test]
    fn a_map_of_the_games_opens_with_its_look_and_saves_as_one_that_plays() {
        let map = open(ATOLL).expect("a hand-shaped map");
        assert!(map.contains("\"climate\":\"tropical\""), "its look goes with a copy by another name");
        let written = file(&map).expect("the editor's own JSON");
        let played = MapSettings::from_file(&written).expect("a map that plays");
        assert_eq!(MapData { climate: String::new(), ..crate::sim::maps::generate(&played) }, crate::sim::maps::bundled("lantern_atoll").expect("a bundled map"));
        assert!(open(include_str!("../data/maps/stillwater.toml")).expect_err("a generated map").contains("central_lake"));
    }

    #[test]
    fn a_sketch_has_the_map_as_it_is_played() {
        let map = open(ATOLL).expect("a hand-shaped map");
        let sketch = sketch(&map, 64).expect("a map");
        let atoll = crate::sim::maps::bundled("lantern_atoll").expect("a bundled map");
        assert_eq!(sketch.picture.len(), 64 * 64 * 4);
        assert_eq!(sketch.heights, atoll.heights);
        let about: serde_json::Value = serde_json::from_str(&sketch.about).expect("JSON");
        assert_eq!(about["problems"], serde_json::json!([]));
        assert_eq!(about["deposits"].as_array().map(Vec::len), Some(atoll.deposits.len()));
        let mut starts: Vec<_> = atoll.layouts.iter().flatten().chain(&atoll.starts).map(|at| (at.x, at.y)).collect();
        starts.sort();
        starts.dedup();
        assert_eq!(about["starts"].as_array().map(Vec::len), Some(starts.len()), "each start once, whichever matches use it");
        assert_eq!(about["joined"], true, "its causeways join the coasts");
        assert!(sketch.ways.contains(&(Way::Water as u8)) && sketch.ways.contains(&(Way::Open as u8)));
        assert!(sketch.ways.iter().zip(&atoll.blocked).all(|(&way, &blocked)| blocked == [Way::Steep as u8, Way::Water as u8].contains(&way)));
    }

    #[test]
    fn a_map_that_makes_no_sense_says_so_and_draws_nothing() {
        let map = open(ATOLL).expect("a hand-shaped map").replace("\"size_km\":20", "\"size_km\":7");
        let sketch = sketch(&map, 64).expect("an answer");
        assert!(sketch.picture.is_empty() && sketch.about.contains("5, 10, 15, or 20 km"), "{}", sketch.about);
        assert!(super::sketch("{}", 64).is_err() && open("nonsense = [").is_err());
    }
}
