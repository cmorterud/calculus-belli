//! Saved matches: matches against the AI and campaign missions kept to go on with later. Each
//! holds the match itself (`crate::save`), the settings that began it, its replay so far, and
//! where the player was looking. The player saves one from the menu; the game also keeps the
//! match by itself every couple of minutes and as it is left, in one save for each match.
//!
//! On the desktop they are files in `saves/`. In the browser the page keeps them in IndexedDB
//! (index.html, `simSavePut`) and lists them on the front page.
//!
//! Presentation and storage only: the simulation never sees any of it.

use serde::{Deserialize, Serialize};

use crate::ai::Difficulty;
use crate::hud;
use crate::observer::History;
use crate::replay::{MapRef, Replay};
use crate::sim::components::SimId;
use crate::sim::world::PlayerStatsView;

/// The file name extension, without its dot.
pub const EXTENSION: &str = "simsave";
/// The version of the file around the match. One of another version does not open.
const FORMAT: u32 = 1;
/// Matches' own saves kept: past this many, the oldest go. The player's saves stay until deleted.
pub const AUTOMATIC_KEPT: usize = 5;
/// Ticks of play between the game's own saves of a match: two minutes.
pub const SAVE_EVERY_TICKS: u32 = 1_200;
/// A match is worth keeping once it has run this many ticks, as in the replay vault.
pub const SHORTEST_TICKS: u32 = crate::replay_vault::SHORTEST_TICKS;
/// Seconds between the figures kept for the summary's graph.
const FIGURES_EVERY_SECONDS: u32 = 10;

/// A saved match, as a list shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Unique, and the file's name without its extension.
    pub id: String,
    /// When it was saved, in seconds since 1970 (UTC).
    pub saved_at: u64,
    /// The map's name, or the mission's.
    pub map: String,
    /// What was played, such as "Against the Easy AI".
    pub kind: String,
    /// How far the match had got.
    pub ticks: u32,
    /// Saved by the game rather than the player.
    pub automatic: bool,
    pub game_version: String,
    /// The match's replay in the vault, which goes on with it.
    pub replay: Option<String>,
}

/// The settings that began the match, to set it up again around what was saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub seed: u64,
    pub map: MapRef,
    pub per_team: usize,
    pub fog: bool,
    /// Each team's faction by its key, where they were chosen.
    pub factions: Option<[String; 2]>,
    pub difficulty: Difficulty,
    /// By its id in data/ai_strategies.toml.
    pub strategy: String,
    pub guide: bool,
    /// Every seat, as `seats::SeatPlan` writes them, for a match set up seat by seat. The factions,
    /// the difficulty and the strategy above are then what it comes to, for the list.
    #[serde(default)]
    pub seats: Option<String>,
    /// The number of each player's start, where they were chosen (`MapSource::at_starts`).
    #[serde(default)]
    pub starts: Vec<u8>,
}

/// What the player had on their screen and at hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// Where the camera looks, and how high it is.
    pub camera: [f64; 3],
    pub groups: [Vec<SimId>; 10],
    /// How far the guide through a first match had got.
    pub guide_step: usize,
    /// The match's key in the world tally, so that it is counted once.
    pub tally: Option<String>,
    /// The figures behind the summary's graph (`pack_figures`).
    #[serde(with = "serde_bytes")]
    pub figures: Vec<u8>,
}

/// A saved match, whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedMatch {
    format: u32,
    pub entry: Entry,
    pub settings: Settings,
    pub view: View,
    /// `save::to_bytes`.
    #[serde(with = "serde_bytes")]
    pub moment: Vec<u8>,
    /// The replay up to there, as its file's bytes, where the match is recorded.
    #[serde(with = "serde_bytes")]
    pub replay: Option<Vec<u8>>,
}

impl SavedMatch {
    pub fn new(entry: Entry, settings: Settings, view: View, moment: Vec<u8>, replay: Option<&Replay>) -> Self {
        Self { format: FORMAT, entry, settings, view, moment, replay: replay.map(Replay::to_bytes) }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        rmp_serde::to_vec_named(self).expect("a saved match always encodes")
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let damaged = |error: rmp_serde::decode::Error| format!("this is not a saved match this game can read ({error})");
        // What it says of itself first, so that one from another version says so.
        #[derive(Deserialize)]
        struct Peek {
            format: u32,
            entry: Entry,
        }
        let Peek { format, entry } = rmp_serde::from_slice(bytes).map_err(damaged)?;
        if format != FORMAT {
            return Err(crate::save::SaveError::OtherVersion { saved_with: entry.game_version }.to_string());
        }
        rmp_serde::from_slice(bytes).map_err(|error| if entry.game_version == crate::VERSION { damaged(error) } else { crate::save::SaveError::OtherVersion { saved_with: entry.game_version.clone() }.to_string() })
    }

    /// Whether another version of the game saved it: the match goes on under this one's rules.
    pub fn from_another_version(&self) -> bool {
        self.entry.game_version != crate::VERSION
    }

    /// The replay so far, for this build to go on recording. A match another version began would
    /// not play back the same, so it is recorded no further.
    pub fn recording(&self) -> Option<Replay> {
        if self.from_another_version() {
            return None;
        }
        Replay::from_bytes(self.replay.as_ref()?).ok()
    }
}

/// The match's figures so far, one in every ten seconds, small enough to save often.
pub fn pack_figures(history: &History) -> Vec<u8> {
    let kept: Vec<(u32, &[PlayerStatsView])> = history.noted().filter(|(second, _)| second.is_multiple_of(FIGURES_EVERY_SECONDS)).collect();
    postcard::to_allocvec(&kept).expect("figures always encode")
}

/// The figures back in `history`. Another version's may not read, and only the graph misses them.
pub fn unpack_figures(bytes: &[u8], history: &mut History) {
    for (second, stats) in postcard::from_bytes::<Vec<(u32, Vec<PlayerStatsView>)>>(bytes).unwrap_or_default() {
        history.insert(second, stats);
    }
}

/// The game's own saves past the most kept, oldest first, but never `newest`.
pub fn past_keeping<'a>(entries: &'a [Entry], newest: &str) -> Vec<&'a Entry> {
    let mut automatic: Vec<&Entry> = entries.iter().filter(|entry| entry.automatic && entry.id != newest).collect();
    automatic.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
    automatic.split_off(automatic.len().min(AUTOMATIC_KEPT - 1))
}

/// Saved matches on the desktop: a file each.
#[cfg(not(target_arch = "wasm32"))]
pub mod disk {
    use std::path::{Path, PathBuf};

    use super::{past_keeping, Entry, SavedMatch, EXTENSION};

    /// The folder they go in, beside where the game runs, as replays do.
    pub fn folder() -> PathBuf {
        PathBuf::from("saves")
    }

    pub fn path(dir: &Path, id: &str) -> PathBuf {
        dir.join(format!("{id}.{EXTENSION}"))
    }

    /// The saves in `dir`, newest first. Files that cannot be read are left out.
    pub fn list(dir: &Path) -> Vec<Entry> {
        #[derive(serde::Deserialize)]
        struct Peek {
            entry: Entry,
        }
        let Ok(files) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut entries: Vec<Entry> = files
            .flatten()
            .map(|file| file.path())
            .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some(EXTENSION))
            .filter_map(|path| {
                let Peek { mut entry } = rmp_serde::from_slice(&std::fs::read(&path).ok()?).ok()?;
                // By the file's name, should someone have renamed it.
                entry.id = path.file_stem()?.to_str()?.to_string();
                Some(entry)
            })
            .collect();
        entries.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
        entries
    }

    /// Writes a save, whole or not at all, and clears out the game's own past the most kept.
    pub fn put(dir: &Path, saved: &SavedMatch) -> Result<PathBuf, String> {
        std::fs::create_dir_all(dir).map_err(|error| format!("cannot make {}: {error}", dir.display()))?;
        let path = path(dir, &saved.entry.id);
        let temporary = path.with_extension("partial");
        std::fs::write(&temporary, saved.to_bytes()).map_err(|error| format!("cannot write {}: {error}", temporary.display()))?;
        std::fs::rename(&temporary, &path).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        if saved.entry.automatic {
            for entry in past_keeping(&list(dir), &saved.entry.id) {
                remove(dir, &entry.id);
            }
        }
        Ok(path)
    }

    pub fn remove(dir: &Path, id: &str) {
        let _ = std::fs::remove_file(path(dir, id));
    }
}

/// Saved matches in the browser: the page keeps them (index.html).
#[cfg(target_arch = "wasm32")]
pub mod web {
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{js_sys, JsFuture};

    use super::{Entry, ListSlot, SavedMatch, AUTOMATIC_KEPT};

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = simSavePut, catch)]
        fn sim_save_put(entry: &str, bytes: &[u8], automatic_kept: u32) -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = simSaveRemove, catch)]
        fn sim_save_remove(id: &str) -> Result<(), JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = simSaveList, catch)]
        fn sim_save_list() -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = simSaveLoad, catch)]
        fn sim_save_load(id: &str) -> Result<js_sys::Promise, JsValue>;
    }

    fn why(error: JsValue) -> String {
        error.as_string().or_else(|| js_sys::Reflect::get(&error, &"message".into()).ok()?.as_string()).unwrap_or_else(|| "this page cannot keep saved matches".to_string())
    }

    /// Keeps a save, clearing out the game's own past the most kept. What came of it goes in
    /// `slot`.
    pub fn put(saved: &SavedMatch, slot: super::PutSlot) {
        let entry = serde_json::to_string(&saved.entry).expect("entries always encode");
        let started = sim_save_put(&entry, &saved.to_bytes(), AUTOMATIC_KEPT as u32);
        wasm_bindgen_futures::spawn_local(async move {
            let result = match started {
                Ok(promise) => JsFuture::from(promise).await.map(|_| String::new()).map_err(why),
                Err(error) => Err(why(error)),
            };
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(result);
            }
        });
    }

    pub fn remove(id: &str) {
        let _ = sim_save_remove(id);
    }

    /// Reads the list into `slot`, newest first.
    pub fn list(slot: ListSlot) {
        wasm_bindgen_futures::spawn_local(async move {
            let Ok(promise) = sim_save_list() else { return };
            let Ok(text) = JsFuture::from(promise).await else { return };
            let entries: Vec<Entry> = text.as_string().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(entries);
            }
        });
    }

    pub async fn load(id: &str) -> Result<Vec<u8>, String> {
        let value = JsFuture::from(sim_save_load(id).map_err(why)?).await.map_err(why)?;
        Ok(js_sys::Uint8Array::new(&value).to_vec())
    }
}

/// What came of keeping a save: where it went, or why it could not be.
pub type PutSlot = std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>>;
/// The list, once the page has read it.
pub type ListSlot = std::sync::Arc<std::sync::Mutex<Option<Vec<Entry>>>>;

/// What the player did in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListAction {
    /// Go on with this one, leaving the match being played.
    Load(String),
    Delete(String),
}

/// The game menu's list of saved matches.
#[derive(Debug, Default)]
pub struct SaveList {
    pub slot: ListSlot,
    entries: Option<Vec<Entry>>,
    /// The one asked about before it is deleted.
    confirm_delete: Option<String>,
}

impl SaveList {
    pub fn set(&mut self, entries: Vec<Entry>) {
        self.entries = Some(entries);
    }

    /// Forgets the list, for one read again.
    pub fn clear(&mut self) {
        (self.entries, self.confirm_delete) = (None, None);
    }

    /// Draws the list. What the player did.
    pub fn show(&mut self, ui: &mut egui::Ui, now: u64) -> Option<ListAction> {
        if let Some(entries) = self.slot.lock().ok().and_then(|mut slot| slot.take()) {
            self.entries = Some(entries);
        }
        let Some(entries) = &self.entries else {
            ui.label("Reading your saved matches...");
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return None;
        };
        let mut action = None;
        if entries.is_empty() {
            ui.label(egui::RichText::new("No saved matches yet. Save one from the menu; the game also keeps the match you are playing every two minutes, and when you leave it.").color(hud::DIM_TEXT));
        }
        egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(340.0).min_scrolled_height(340.0).show(ui, |ui| {
            for entry in entries {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() - 110.0);
                        ui.label(egui::RichText::new(format!("{}, {} in", entry.map, crate::campaign_panel::clock(entry.ticks))).size(hud::LEAD).strong());
                        let how = if entry.automatic { "Kept by the game" } else { "Saved by you" };
                        ui.label(egui::RichText::new(format!("{}. {how}, {}.", entry.kind, crate::replay_vault::when(entry.saved_at, now).to_lowercase())).color(hud::DIM_TEXT));
                        if entry.game_version != crate::VERSION {
                            ui.label(egui::RichText::new("From another version of the game, so it may no longer open.").color(hud::DIM_TEXT));
                        }
                    });
                    let name = |verb: &str| format!("{verb} {}, {} in", entry.map, crate::campaign_panel::clock(entry.ticks));
                    let named = |response: egui::Response, spoken: String| {
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &spoken));
                        response.clicked()
                    };
                    if self.confirm_delete.as_ref() == Some(&entry.id) {
                        if named(ui.button("Delete it"), name("Yes, delete")) {
                            action = Some(ListAction::Delete(entry.id.clone()));
                        }
                        if ui.button("Keep").clicked() {
                            self.confirm_delete = None;
                        }
                    } else {
                        if named(ui.button("Load"), name("Load")) {
                            action = Some(ListAction::Load(entry.id.clone()));
                        }
                        if named(ui.button("Delete"), name("Delete")) {
                            self.confirm_delete = Some(entry.id.clone());
                        }
                    }
                });
                ui.separator();
            }
        });
        if let (Some(ListAction::Delete(id)), Some(entries)) = (&action, &mut self.entries) {
            entries.retain(|entry| entry.id != *id);
            self.confirm_delete = None;
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, saved_at: u64, automatic: bool) -> Entry {
        Entry { id: id.into(), saved_at, map: "Highland".into(), kind: "Against the Easy AI".into(), ticks: 1_234, automatic, game_version: crate::VERSION.into(), replay: Some("r".into()) }
    }

    fn settings() -> Settings {
        Settings { seed: u64::MAX, map: MapRef::Bundled { name: "highland".into() }, per_team: 1, fog: true, factions: Some(["directorate".into(), "breakers".into()]), difficulty: Difficulty::Hard, strategy: "turtle".into(), guide: true, seats: Some("directorate,breakers.hard.turtle".into()), starts: vec![2, 1] }
    }

    #[test]
    fn a_saved_match_reads_back_as_it_was() {
        let view = View { camera: [1.5, -2.0, 900.0], guide_step: 3, tally: Some("l:abc".into()), figures: vec![1, 2], ..View::default() };
        for replay in [None, Some(vec![9; 40])] {
            let mut saved = SavedMatch::new(entry("a", 5, false), settings(), view.clone(), vec![7; 1000], None);
            saved.replay = replay;
            assert_eq!(SavedMatch::from_bytes(&saved.to_bytes()), Ok(saved));
        }
        assert!(SavedMatch::from_bytes(b"something else").is_err());
    }

    #[test]
    fn a_save_in_another_layout_says_which_version_made_it() {
        let mut saved = SavedMatch::new(entry("a", 5, false), settings(), View::default(), Vec::new(), None);
        saved.format += 1;
        saved.entry.game_version = "9.9.9".into();
        assert!(SavedMatch::from_bytes(&saved.to_bytes()).unwrap_err().contains("another version of the game (9.9.9)"));
    }

    #[test]
    fn only_the_oldest_of_the_games_own_saves_go() {
        let mut entries: Vec<Entry> = (0..7).map(|n| entry(&format!("auto{n}"), 100 + n, true)).collect();
        entries.extend((0..9).map(|n| entry(&format!("mine{n}"), n, false)));
        let going: Vec<&str> = past_keeping(&entries, "auto6").iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(going, ["auto1", "auto0"]);
        assert!(past_keeping(&entries[..5], "auto4").is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn saves_are_kept_listed_and_deleted_on_the_desktop() {
        let dir = std::env::temp_dir().join(format!("saves-test-{}", std::process::id()));
        for n in 0..7 {
            disk::put(&dir, &SavedMatch::new(entry(&format!("auto{n}"), 100 + n, true), settings(), View::default(), vec![1], None)).unwrap();
        }
        disk::put(&dir, &SavedMatch::new(entry("mine", 1, false), settings(), View::default(), vec![1], None)).unwrap();
        let ids = |dir: &std::path::Path| disk::list(dir).into_iter().map(|entry| entry.id).collect::<Vec<_>>();
        assert_eq!(ids(&dir), ["auto6", "auto5", "auto4", "auto3", "auto2", "mine"]);
        disk::remove(&dir, "auto5");
        assert_eq!(ids(&dir).len(), 5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_summarys_figures_come_back() {
        let mut history = History::default();
        for second in 0..60 {
            history.insert(second, vec![PlayerStatsView { army: i64::from(second), ..PlayerStatsView::default() }]);
        }
        let mut back = History::default();
        unpack_figures(&pack_figures(&history), &mut back);
        assert_eq!(back.series(0, crate::observer::Measure::Army), (0..6).map(|n| (n * 10, i64::from(n) * 10)).collect::<Vec<_>>());
        unpack_figures(b"\xff\xff", &mut back);
    }
}
