//! A hand-shaped map as the map editor works on it (assets/web/map-editor.js): out of a map file
//! and into one. The editor holds a map as JSON, with the same keys a map file has, and this is
//! the only place that turns the one into the other, so that what the editor saves is always a
//! file the game reads back as the same map.

use std::fmt::Write;

use super::shaped::{Clump, Stroke};
use super::{read, MapSettings};

impl MapSettings {
    /// A map file's settings as they are written, whether or not the map can be made: one that is
    /// still being worked on may not be.
    pub fn draft(text: &str) -> Result<Self, String> {
        let settings = read(text).map_err(|error| format!("the map file cannot be read: {error}"))?;
        if settings.kind == "shaped" { Ok(settings) } else { Err(format!("only a hand-shaped map can be edited, not a {} map", settings.kind)) }
    }

    /// The settings and a shaped map's layout in one JSON object, with a map file's keys.
    pub fn to_json(&self) -> serde_json::Value {
        let mut all = serde_json::to_value(self).expect("settings are plain data");
        let layout = serde_json::to_value(&self.shape).expect("a layout is plain data");
        if let (serde_json::Value::Object(all), serde_json::Value::Object(layout)) = (&mut all, layout) {
            all.extend(layout);
        }
        all
    }

    /// Settings from `to_json`'s form. They are read as a map file's are, so that the browser's game
    /// has one reader of them to hold and not two.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let all: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text).map_err(|error| error.to_string())?;
        super::from_table(all.into_iter().filter_map(|(key, value)| Some((key, as_toml(value)?))).collect())
    }

    /// A shaped map's file. Every list is on one line, as the website's pages read `start` and
    /// `teams` from it (assets/web/lobby.js).
    pub fn to_file(&self) -> String {
        let shape = &self.shape;
        let mut out = String::from("# A hand-shaped map for Calculus Belli, as its map editor saves them. To play it, pick \"Your own\n# map\" on the website, or run the game with --map <this file>. docs/map-files.md says what\n# everything in it means, to change it by hand.\n");
        let text = |value: &str| toml::Value::String(value.to_string()).to_string();
        let mut line = |written: std::fmt::Arguments<'_>| writeln!(out, "{written}").expect("a String takes any text");
        line(format_args!("id = {}", text(&self.id)));
        line(format_args!("name = {}", text(&self.name)));
        line(format_args!("kind = \"shaped\""));
        line(format_args!("size_km = {}", self.size_km));
        line(format_args!("players = {}", self.players));
        line(format_args!("seed = {}", self.seed));
        line(format_args!("resources = {}", text(&self.resources)));
        line(format_args!("reclaim = {}", text(&self.reclaim)));
        line(format_args!("terrain = {}", text(&self.terrain)));
        if !self.climate.is_empty() {
            line(format_args!("climate = {}", text(&self.climate)));
        }
        if let Some(level) = shape.water_level {
            line(format_args!("water_level = {level}"));
        }
        line(format_args!(""));
        if let Some(start) = shape.start {
            line(format_args!("start = {start:?}"));
        }
        for (key, points) in [("deposits", &shape.deposits), ("vents", &shape.vents)] {
            if !points.is_empty() {
                line(format_args!("{key} = {points:?}"));
            }
        }
        if !shape.teams.is_empty() {
            line(format_args!("teams = {:?}", shape.teams));
        }
        for (kind, strokes) in [("sea", &shape.sea), ("raise", &shape.raise)] {
            strokes.iter().for_each(|stroke| line(format_args!("\n[[{kind}]]\n{}", stroke_lines(stroke))));
        }
        for crater in &shape.crater {
            line(format_args!("\n[[crater]]\nat = {:?}\nradius = {}\ndepth = {}\nrim = {}\nrim_width = {}", crater.at, crater.radius, crater.depth, crater.rim, crater.rim_width));
            if crater.rough != 0 {
                line(format_args!("rough = {}", crater.rough));
            }
        }
        shape.level.iter().for_each(|stroke| line(format_args!("\n[[level]]\n{}", stroke_lines(stroke))));
        for (kind, clumps) in [("forest", &shape.forest), ("rocks", &shape.rocks)] {
            for Clump { at, radius, count } in clumps {
                line(format_args!("\n[[{kind}]]\nat = {at:?}\nradius = {radius}\ncount = {count}"));
            }
        }
        for landmark in &shape.landmark {
            line(format_args!("\n[[landmark]]\nname = {}\nat = {:?}", text(&landmark.name), landmark.at));
        }
        out
    }
}

/// A JSON value as TOML has it, or nothing for a null: a map file leaves such a key out.
fn as_toml(value: serde_json::Value) -> Option<toml::Value> {
    use serde_json::Value;
    Some(match value {
        Value::Null => return None,
        Value::Bool(value) => toml::Value::Boolean(value),
        Value::Number(number) => number.as_i64().map_or_else(|| toml::Value::Float(number.as_f64().unwrap_or(f64::NAN)), toml::Value::Integer),
        Value::String(text) => toml::Value::String(text),
        Value::Array(values) => toml::Value::Array(values.into_iter().filter_map(as_toml).collect()),
        Value::Object(all) => toml::Value::Table(all.into_iter().filter_map(|(key, value)| Some((key, as_toml(value)?))).collect()),
    })
}

/// A stroke's keys, leaving out those at their usual.
fn stroke_lines(stroke: &Stroke) -> String {
    let mut lines = vec![format!("points = {:?}", stroke.points)];
    if stroke.widths.is_empty() {
        lines.push(format!("width = {}", stroke.width));
    } else {
        lines.push(format!("widths = {:?}", stroke.widths));
    }
    lines.push(format!("edge = {}", stroke.edge));
    match stroke.height[..] {
        [] => {}
        [height] => lines.push(format!("height = {height}")),
        _ => lines.push(format!("height = {:?}", stroke.height)),
    }
    if !stroke.profile.is_empty() {
        lines.push(format!("profile = {}", toml::Value::String(stroke.profile.clone())));
    }
    if stroke.rough != 0 {
        lines.push(format!("rough = {}", stroke.rough));
    }
    lines.join("\n")
}
