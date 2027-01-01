//! What whoever is designing a map wants to know of it while it is not finished: how it lies so
//! far, what the game would refuse in it, and what armies cannot get to. The map editor and
//! `examples/map_picture.rs` ask.

use super::shaped::{self, Problem};
use super::{MapData, MapSettings, CLIMATES, TERRAIN_CELL_UNITS};

/// A hand-shaped map as far as it can be made.
pub struct Survey {
    /// Nothing where the map's pieces themselves make no sense.
    pub map: Option<MapData>,
    /// Why the game would not play it, as `MapSettings::from_file` would say. Empty for a map
    /// that is ready.
    pub problems: Vec<Problem>,
}

/// Makes a hand-shaped map for looking at, with everything that is wrong with it.
pub fn survey(settings: &MapSettings) -> Survey {
    let problem = |text: &str| Survey { map: None, problems: vec![Problem { text: text.into(), at: None }] };
    if settings.kind != "shaped" {
        return problem("only a hand-shaped map can be edited");
    }
    if !MapSettings::SIZES_KM.contains(&settings.size_km) {
        return problem("a map is 5, 10, 15, or 20 km");
    }
    if !settings.climate.is_empty() && !CLIMATES.contains(&settings.climate.as_str()) {
        return problem("there is no such climate");
    }
    let (map, problems) = shaped::try_make(settings);
    Survey { map: map.map(|map| MapData { climate: settings.climate.clone(), ..map }), problems }
}

/// The cells an army that starts where Blue does in a 1v1 can walk to, one flag a cell.
pub fn land_reach(map: &MapData) -> Vec<bool> {
    let cells = (map.map_units / TERRAIN_CELL_UNITS) as usize;
    let mut reached = vec![false; cells * cells];
    let start = (map.starts[0].y.to_num::<i32>() / TERRAIN_CELL_UNITS) as usize * cells + (map.starts[0].x.to_num::<i32>() / TERRAIN_CELL_UNITS) as usize;
    let mut waiting = vec![start];
    reached[start] = true;
    while let Some(at) = waiting.pop() {
        let (x, y) = (at % cells, at / cells);
        for (next, inside) in [(at.wrapping_sub(1), x > 0), (at + 1, x + 1 < cells), (at.wrapping_sub(cells), y > 0), (at + cells, y + 1 < cells)] {
            if inside && !reached[next] && !map.blocked[next] {
                reached[next] = true;
                waiting.push(next);
            }
        }
    }
    reached
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::maps::{generate, settings};

    const SHAPED: [&str; 7] = ["caldera", "sunken_road", "lantern_atoll", "whetstone", "dovetail", "hoarfrost_sound", "saltreach"];

    /// The editor opens the game's own hand-shaped maps to start from. Through its JSON and back
    /// into a file, each is still the same map.
    #[test]
    fn a_hand_shaped_map_is_the_same_after_the_editor_saves_it() {
        for id in SHAPED {
            let mut given = settings(id).expect("a named map");
            given.climate = "winter".into();
            let back = MapSettings::from_json(&given.to_json().to_string()).expect("the editor's own JSON");
            assert_eq!(back, given, "{id} through JSON");
            let read = MapSettings::draft(&given.to_file()).unwrap_or_else(|error| panic!("{id}: {error}\n{}", given.to_file()));
            assert_eq!(read, given, "{id} through its file");
            assert_eq!(MapSettings::from_file(&given.to_file()), Ok(given), "{id} can be played");
        }
    }

    #[test]
    fn a_finished_map_surveys_as_the_game_makes_it() {
        for id in ["whetstone", "caldera"] {
            let given = settings(id).expect("a named map");
            let survey = survey(&given);
            assert!(survey.problems.is_empty(), "{id}: {:?}", survey.problems);
            assert_eq!(survey.map, Some(generate(&given)), "{id}");
        }
    }

    /// A map in the middle of being made still shows, with each thing wrong said and placed, where
    /// a match would only have the first.
    #[test]
    fn an_unfinished_map_still_shows_with_everything_wrong_in_it() {
        let mut given = settings("whetstone").expect("a named map");
        given.shape.water_level = Some(150);
        let start = given.shape.start.expect("it has one");
        given.shape.sea.push(shaped::Stroke { points: vec![start], width: 700, edge: 200, ..Default::default() });
        given.shape.deposits = vec![start, [2560, 2560]];
        given.shape.level.clear();
        let found = survey(&given);
        assert!(found.map.is_some());
        assert!(found.problems.iter().any(|problem| problem.at == Some(start) && problem.text.contains("start")), "{:?}", found.problems);
        assert!(found.problems.iter().any(|problem| problem.at == Some(start) && problem.text.contains("deposit")), "{:?}", found.problems);
        assert_eq!(MapSettings::from_file(&given.to_file()), Err(found.problems[0].text.clone()), "a match says the first of them");
        // Pieces that make no sense leave nothing to show, and never a panic.
        given.shape.raise[0].points.clear();
        let found = survey(&given);
        assert!(found.map.is_none() && found.problems.len() == 1);
    }

    #[test]
    fn armies_reach_what_land_joins_and_not_what_cliffs_or_water_cut_off() {
        let whetstone = generate(&settings("whetstone").expect("a named map"));
        let cell = |map: &MapData, player: usize| {
            let at = map.starts[player];
            (at.y.to_num::<i32>() / TERRAIN_CELL_UNITS * (map.map_units / TERRAIN_CELL_UNITS) + at.x.to_num::<i32>() / TERRAIN_CELL_UNITS) as usize
        };
        assert!(land_reach(&whetstone)[cell(&whetstone, 1)], "Red's start is over land");
        let isles = crate::sim::maps::scattered_isles();
        let reached = land_reach(&isles);
        assert!(reached[cell(&isles, 0)] && !reached[cell(&isles, 1)], "a sea lies between them");
    }

    #[test]
    fn a_climate_is_one_the_game_has() {
        let text = settings("whetstone").expect("a named map").to_file();
        let with = |climate: &str| text.replace("kind = \"shaped\"", &format!("kind = \"shaped\"\nclimate = \"{climate}\""));
        assert_eq!(generate(&MapSettings::from_file(&with("winter")).expect("a climate")).climate, "winter");
        assert!(MapSettings::from_file(&with("lunar")).expect_err("no such climate").contains("lunar"));
    }

    #[test]
    fn names_with_quotes_in_them_are_saved_whole() {
        let mut given = settings("whetstone").expect("a named map");
        given.name = "The \"Old\" \\ Table".into();
        given.shape.landmark = vec![shaped::Landmark { name: "Tom's \"Peak\"".into(), at: [2000, 2000] }];
        assert_eq!(MapSettings::draft(&given.to_file()), Ok(given));
    }
}
