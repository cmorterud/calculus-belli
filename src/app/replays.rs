//! Opening replays, and keeping the match being played in the replay vault (`replay_vault`).

use sim_engine::game_menu::GameMenu;
use sim_engine::replay::Replay;
use sim_engine::sim::scenario::MapSource;

use super::session::Session;

/// A replay file read, checked that this game plays it, and kept for the rest of the run, with
/// its map.
pub fn open_replay(bytes: &[u8]) -> Result<(&'static Replay, MapSource), String> {
    let replay = Replay::from_bytes(bytes).map_err(|error| error.to_string())?;
    replay.scenario().map_err(|error| error.to_string())?;
    let source = replay.header.map.resolve(replay.header.per_team)?;
    // Watched until the program ends, and a watcher opens few.
    Ok((Box::leak(Box::new(replay)), source))
}

/// When `keep_in_vault` saves.
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum VaultSave {
    /// When one is due: every so often while the match goes on, and once it ends.
    WhenDue,
    /// Now, if there is anything new: leaving, or starting again.
    Now,
    /// Now, starred: the person saved it.
    Star,
}

/// Keeps the match in the replay vault: on the desktop in replays/, in the browser in the
/// page's store. Where it went, or why it could not, or nothing when nothing was saved.
pub fn keep_in_vault(session: &mut Session, when: VaultSave) -> Option<Result<String, String>> {
    let driver = session.driver.as_ref()?;
    let recorder = session.vault.as_mut()?;
    let tick = session.current.tick;
    if when == VaultSave::Star {
        recorder.starred = true;
    } else if !recorder.due(tick, session.current.match_result.is_some(), when == VaultSave::Now) {
        return None;
    }
    let replay = driver.replay()?;
    let bytes = replay.to_bytes();
    let entry = recorder.entry(&replay, bytes.len() as u64);
    recorder.saved(replay.end.tick.max(tick), replay.end.result.is_some());
    #[cfg(not(target_arch = "wasm32"))]
    return Some(sim_engine::replay_vault::disk::save(&sim_engine::replay_vault::disk::folder(), entry, &bytes).map(|path| path.display().to_string()));
    #[cfg(target_arch = "wasm32")]
    return Some(sim_engine::replay_vault::web::save(&entry, &bytes).map(|()| entry.file));
}

/// Says why an automatic save to the vault failed, if it did.
pub fn report_vault(saved: Option<Result<String, String>>) {
    if let Some(Err(why)) = saved {
        eprintln!("the replay vault could not keep this match: {why}");
    }
}

/// Uploads a replay kept on this machine, on a thread of its own. What comes of it goes in `slot`.
#[cfg(not(target_arch = "wasm32"))]
pub fn share_from_disk(id: String, slot: sim_engine::replay_vault::ShareSlot) {
    use sim_engine::replay_vault::disk;
    std::thread::spawn(move || {
        let result = disk::share_kept(&disk::folder(), &id, &sim_engine::site::site().url);
        if let Ok(mut slot) = slot.lock() {
            *slot = Some((id, result));
        }
    });
}

/// Carries out what the person did in the replays list (the desktop's game menu).
pub fn vault_action(session: &mut Session, menu: &mut GameMenu, action: sim_engine::replay_vault::BrowserAction) {
    #[cfg(target_arch = "wasm32")]
    let _ = (session, menu, action);
    #[cfg(not(target_arch = "wasm32"))]
    {
        use sim_engine::replay_vault::{current_units, disk, BrowserAction};
        let dir = disk::folder();
        let current = session.vault.as_ref().map(|recorder| recorder.id.clone());
        let changed = match action {
            BrowserAction::Watch(id) => {
                report_vault(keep_in_vault(session, VaultSave::Now));
                let Some(entry) = disk::open(&dir).get(&id).cloned() else { return };
                watch_replay_file(&dir.join(entry.file));
                return;
            }
            BrowserAction::Star(id, starred) => {
                if let Some(recorder) = session.vault.as_mut().filter(|recorder| recorder.id == id) {
                    recorder.starred = starred;
                }
                disk::update(&dir, |vault| {
                    vault.star(&id, starred);
                    Vec::new()
                })
            }
            BrowserAction::Delete(id) => {
                // The match under way, deleted, stays deleted.
                if let Some(recorder) = session.vault.as_mut().filter(|recorder| recorder.id == id) {
                    recorder.automatic = false;
                    recorder.starred = false;
                }
                disk::update(&dir, |vault| vault.remove(&id).into_iter().collect())
            }
            BrowserAction::DeleteUnplayable => disk::update(&dir, |vault| vault.remove_unplayable(current_units())),
            BrowserAction::Share(id) => {
                share_from_disk(id.clone(), menu.start_share(&id));
                return;
            }
            BrowserAction::Keep(keep) => disk::update(&dir, |vault| {
                vault.keep = keep;
                vault.prune(current.as_deref())
            }),
        };
        match changed {
            Ok(vault) => menu.set_vault(vault),
            Err(why) => eprintln!("the replay vault could not change: {why}"),
        }
    }
}

/// Starts the game again watching a replay file, and closes this one.
#[cfg(not(target_arch = "wasm32"))]
fn watch_replay_file(path: &std::path::Path) {
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("--replay").arg(path).spawn()) {
        Ok(_) => std::process::exit(0),
        Err(error) => eprintln!("cannot open {}: {error}; watch it with --replay {}", path.display(), path.display()),
    }
}

/// The page's side of replays (index.html): it reads one from the replay vault or an upload,
/// and fetches one by address.
#[cfg(target_arch = "wasm32")]
pub mod web_replay {
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::js_sys;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = simLoadReplay, catch)]
        fn sim_load_replay(which: &str) -> Result<js_sys::Promise, JsValue>;
    }

    /// The replay's bytes: `upload` for the one the page was given, `vault:<id>` for one in the
    /// replay vault, or else its address.
    pub async fn load(which: &str) -> Result<Vec<u8>, String> {
        let why = |error: JsValue| error.as_string().unwrap_or_else(|| format!("{error:?}"));
        let promise = sim_load_replay(which).map_err(why)?;
        let value = wasm_bindgen_futures::JsFuture::from(promise).await.map_err(why)?;
        Ok(js_sys::Uint8Array::new(&value).to_vec())
    }
}
