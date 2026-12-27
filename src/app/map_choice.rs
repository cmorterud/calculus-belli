//! The map an option set asks for, checked: a campaign level's, a lesson's, a scenario's, a
//! generated one, a map file, or one that comes with the game.

use std::sync::Arc;

use sim_engine::sim::scenario::{MapData, MapSource};
use sim_engine::sim::{campaign, lessons, maps, playtest_scenarios};

use super::options::{Options, map_file_text};

/// The map to play on, with the starts for the teams asked for, or why there is none. Says on
/// the terminal what a map holds, for whoever is looking at maps.
pub fn map_choice(options: &Options) -> Result<MapSource, String> {
    let source = map_without_teams(options)?;
    // A team match, on a map with starts for that many a side (GAME_SPECIFICATION.md §17.2).
    let per_team = options.per_team.max(1);
    source.teams(per_team).ok_or_else(|| {
        let holding: Vec<&str> = maps::BUNDLED.into_iter().filter(|name| maps::settings(name).is_some_and(|map| holds(map.players, per_team))).collect();
        let holding = if holding.is_empty() { "no map that comes with the game does".to_string() } else { format!("{} do", holding.join(", ")) };
        format!("this map has no starts for {per_team}v{per_team}: {holding}, and a generated map holds 2v2 with 4 players and 4v4 with 8")
    })
}

/// Whether a map for `players` has starts for that many a side: a map for more than two holds a
/// 2v2 as well as a match for all of them.
fn holds(players: u32, per_team: usize) -> bool {
    players as usize == per_team * 2 || (per_team == 2 && players > 2)
}

fn map_without_teams(options: &Options) -> Result<MapSource, String> {
    // Everything named is looked up first, so that a mistyped name is always reported.
    let scenario = match options.scenario.as_deref() {
        None => None,
        Some(id) => Some(playtest_scenarios::find(id).ok_or_else(|| {
            let ids: Vec<String> = playtest_scenarios::all().into_iter().map(|scenario| scenario.id).collect();
            format!("unknown scenario {id}: the scenarios are {}", ids.join(", "))
        })?),
    };
    // The tutorial's first lesson, or the one asked for.
    let lesson = match &options.tutorial {
        None => None,
        Some(None) => Some(0),
        Some(Some(id)) => Some(lessons::find(id).ok_or_else(|| {
            let ids: Vec<String> = lessons::all().into_iter().map(|lesson| lesson.id).collect();
            format!("unknown lesson {id}: the lessons are {}", ids.join(", "))
        })?),
    };
    // The campaign's first level, or the one asked for.
    let level = match &options.campaign {
        None => None,
        Some(None) => Some(0),
        Some(Some(id)) => Some(campaign::position(id).ok_or_else(|| {
            let ids: Vec<&str> = campaign::all().iter().map(|level| level.id.as_str()).collect();
            format!("unknown campaign level {id}: the levels are {}", ids.join(", "))
        })?),
    };
    let generated = options.generate.as_ref().map(maps::MapSettings::chosen).transpose().map_err(|problem| format!("cannot generate that map: {problem}"))?;

    if let Some(level) = level {
        return Ok(MapSource::campaign(level));
    }
    if let Some(lesson) = lesson {
        return Ok(MapSource::Lesson(Arc::new(lessons::all().swap_remove(lesson))));
    }
    if let Some(scenario) = scenario {
        return Ok(MapSource::Scenario(Arc::new(scenario)));
    }
    if let Some(settings) = generated {
        println!(
            "generated: {} of {} km for {} players, {} resources, {} reclaim, {} terrain{}, map seed {}",
            settings.kind,
            settings.size_km,
            settings.players,
            settings.resources,
            settings.reclaim,
            settings.terrain,
            if settings.water.is_empty() { String::new() } else { format!(", {} water", settings.water) },
            settings.seed
        );
        return Ok(described(maps::generate(&settings)));
    }
    let Some(name) = &options.map else { return Ok(MapSource::Skirmish) };
    if name.to_str() == Some("playtest") {
        return Ok(MapSource::Playtest);
    }
    if let Some(text) = map_file_text(name) {
        let settings = maps::MapSettings::from_file(&text?)?;
        println!("map file: {} ({}), a {} map of {} km for {} players, map seed {}", settings.name, settings.id, settings.kind, settings.size_km, settings.players, settings.seed);
        return Ok(described(maps::generate(&settings)));
    }
    name.to_str()
        .and_then(maps::bundled)
        .map(described)
        .ok_or_else(|| format!("unknown map {}: the maps are {}, and the playtest sandbox", name.display(), maps::BUNDLED.join(", ")))
}

/// A map to play on, having said what it holds.
fn described(map: MapData) -> MapSource {
    let trees = map.scenery.iter().filter(|(kind, _)| *kind == sim_engine::sim::components::WreckKind::Tree).count();
    println!("map {}: {} km, {} materiel deposits, {} trees and {} rocks", map.name, map.map_units / 1024, map.deposits.len(), trees, map.scenery.len() - trees);
    MapSource::Map(Arc::new(map))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(options: &Options) -> String {
        match map_choice(options) {
            Ok(_) => panic!("there is no such map"),
            Err(message) => message,
        }
    }

    #[test]
    fn every_map_that_comes_with_the_game_can_be_asked_for() {
        for name in maps::BUNDLED {
            let options = Options { map: Some(name.into()), ..Options::default() };
            assert!(matches!(map_choice(&options), Ok(MapSource::Map(map)) if !map.deposits.is_empty()), "{name}");
        }
    }

    #[test]
    fn nothing_asked_for_is_the_skirmish_map() {
        assert!(matches!(map_choice(&Options::default()), Ok(MapSource::Skirmish)));
    }

    #[test]
    fn an_unknown_name_is_answered_with_the_known_ones() {
        let unknown = || Some("nowhere".to_string());
        assert!(refused(&Options { map: Some("nowhere".into()), ..Options::default() }).contains(maps::BUNDLED[0]));
        assert!(refused(&Options { scenario: unknown(), ..Options::default() }).contains(&playtest_scenarios::all()[0].id));
        assert!(refused(&Options { tutorial: Some(unknown()), ..Options::default() }).contains(&lessons::all()[0].id));
        assert!(refused(&Options { campaign: Some(unknown()), ..Options::default() }).contains(&campaign::all()[0].id));
    }

    #[test]
    fn a_team_match_needs_a_map_with_the_starts() {
        let on = |map: &str, per_team| map_choice(&Options { map: Some(map.into()), per_team, ..Options::default() });
        assert_eq!(on("saddleback", 3).expect("Saddleback holds 3v3").per_team(), 3);
        // The answer names every map that does hold it, and none that does not.
        for per_team in 2..=4 {
            let answer = refused(&Options { map: Some("highland".into()), per_team, ..Options::default() });
            for name in maps::BUNDLED {
                assert_eq!(answer.contains(name), on(name, per_team).is_ok(), "{name} at {per_team}v{per_team}: {answer}");
            }
        }
    }
}
