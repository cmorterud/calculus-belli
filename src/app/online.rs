//! Getting into an online match, its waiting room and its end. The match itself is `net`.

use std::sync::Arc;

use sim_engine::net::Join;
use sim_engine::net::lockstep::OnlineStatus;
use sim_engine::net::watch::WatchStatus;
use sim_engine::net::protocol::{MatchSettings, build_version};
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::components::Team;
use sim_engine::ui::UiAction;

use super::game::run_windowed;
use super::options::{Options, map_ref_of};
use super::page::cannot_start;

/// Which online match to play: a new one on the chosen map, or the one with the id given.
pub fn online_join(seed: u64, options: &Options) -> Result<Join, String> {
    if options.watch || options.battle || options.autotest_seconds.is_some() {
        return Err("an online match is played, not watched, scripted or tested".into());
    }
    if let Some(id) = &options.spectate {
        if options.host || options.join.is_some() {
            return Err("--spectate watches a match, which goes with neither --host nor --join".into());
        }
        return Ok(Join::Watch { id: id.clone(), from_start: options.from_start });
    }
    match (&options.join, options.host) {
        (Some(id), false) => Ok(Join::Match(id.clone())),
        (None, true) => {
            if seed > (1 << 53) {
                return Err("an online match's seed must be at most 2^53".into());
            }
            let units_hash = BlueprintDb::standard().content_hash();
            Ok(Join::Host(MatchSettings { seed, map: map_ref_of(options), per_team: options.per_team.max(1), starts: options.starts.clone(), fog: !options.no_fog, strangers: false, lobby: options.lobby, version: build_version(units_hash) }))
        }
        _ => Err("--online needs --host, to make a match, --join <id>, to join one, or --spectate <id>, to watch one".into()),
    }
}

/// Connects, waits for the match to start, and plays it.
#[cfg(not(target_arch = "wasm32"))]
pub fn play_online(options: Options, join: &Join) {
    let server = options.online.clone().expect("checked by the caller");
    let name = options.name.clone().unwrap_or_else(|| "Player".into());
    let units_hash = BlueprintDb::standard().content_hash();
    println!("connecting to {server}");
    let online = match sim_engine::net::connect_and_wait(&server, join, &name, options.faction.as_deref(), units_hash, saved_token(&server, join)) {
        Ok(online) => online,
        Err(message) => return cannot_start(&format!("the online match cannot start: {message}")),
    };
    if !online.is_watched() {
        save_seat(&online.seat());
    }
    let map_source = match online.settings.map.resolve_at(online.settings.per_team, &online.settings.starts) {
        Ok(source) => source,
        Err(message) => return cannot_start(&message),
    };
    if online.is_watched() {
        println!("watching online match {}", online.match_id);
    } else {
        println!("online match {} started: you are player {}", online.match_id, online.player.0 + 1);
    }
    pollster::block_on(run_windowed(online.settings.seed, options, map_source, online.settings.map.clone(), None, Some(online), None));
}

/// Connects, waits for the match to start, showing how the wait goes on the page, and plays it.
#[cfg(target_arch = "wasm32")]
pub async fn play_online(options: Options, join: Join) {
    use sim_engine::net::{Connecting, Step, Waiting};
    let server = options.online.clone().expect("checked by the caller");
    let name = options.name.clone().unwrap_or_else(|| "Player".into());
    show_status(&if matches!(join, Join::Watch { .. }) { "Finding the match…".to_string() } else { format!("Connecting to {server}…") });
    let mut connecting = match Connecting::start(&server, &join, &name, options.faction.as_deref(), BlueprintDb::standard().content_hash(), saved_token(&server, &join)) {
        Ok(connecting) => connecting,
        Err(message) => {
            online_lobby(None);
            return cannot_start(&format!("the online match cannot start: {message}"));
        }
    };
    // The waiting room is the page's (index.html, `simOnlineLobby`), which keeps whether this
    // player is ready in `simOnlineReady`. Coming from a rematch is being ready already.
    let window = web_sys::window().expect("a page");
    if web_sys::Url::new(&window.location().href().unwrap_or_default()).is_ok_and(|url| url.search_params().has("ready")) {
        let _ = js_sys::Reflect::set(&window, &"simOnlineReady".into(), &true.into());
    }
    // The player may well look at another tab while they wait, to send the invite.
    let waker = std::rc::Rc::new(std::cell::RefCell::new(None::<js_sys::Function>));
    let wake = std::rc::Rc::clone(&waker);
    let ticker = sim_engine::net::ticker::Ticker::start(50, move || {
        let waiting = wake.borrow_mut().take();
        if let Some(waiting) = waiting {
            let _ = waiting.call0(&wasm_bindgen::JsValue::NULL);
        }
    });
    let watching = matches!(join, Join::Watch { .. });
    let mut told_ready = None;
    let mut told_faction = None;
    let online = loop {
        connecting = match connecting.poll() {
            Err(message) => {
                online_lobby(None);
                return cannot_start(&format!("the online match cannot start: {message}"));
            }
            Ok(Step::Started(online)) => break *online,
            Ok(Step::Waiting(mut connecting, news)) => {
                if let Some(Waiting::Joined { players, settings, .. }) = news.as_ref().filter(|_| watching) {
                    let names: Vec<&str> = players.iter().map(|player| player.name.as_str()).collect();
                    let there = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
                    show_status(&format!("This match has not started yet: {} of {} players are there{there}. It opens here by itself once it does.", players.len(), settings.seats()));
                } else if let Some(Waiting::Joined { match_id, slot, players, settings, countdown, reconnecting }) = news {
                    // Reloading the page comes back to this seat, not a new match.
                    if let Some(seat) = connecting.seat() {
                        save_seat(&seat);
                    }
                    let href = window.location().href().unwrap_or_default();
                    replace_page_address(&rejoin_link(&href, &match_id));
                    let origin = window.location().origin().unwrap_or_default();
                    let capacity = settings.seats();
                    let lobby = serde_json::json!({ "match_id": match_id, "slot": slot, "players": players, "capacity": capacity, "settings": settings, "countdown": countdown, "reconnecting": reconnecting, "invite": format!("{origin}/#join={match_id}") });
                    if !online_lobby(Some(&lobby.to_string())) {
                        let names: Vec<&str> = players.iter().map(|player| player.name.as_str()).collect();
                        show_status(&format!("Waiting for players: {} of {capacity} ({}). Send this link to your opponent: {}", players.len(), names.join(", "), join_link(&href, &match_id)));
                    }
                }
                send_from_page(&window, &connecting);
                // The faction, once the player picks another there: before whether they are ready.
                let picked = js_sys::Reflect::get(&window, &"simOnlineFaction".into()).ok().and_then(|value| value.as_string());
                if picked != told_faction {
                    if let Some(faction) = &picked {
                        connecting.set_faction(faction);
                    }
                    told_faction = picked;
                }
                let ready = js_sys::Reflect::get(&window, &"simOnlineReady".into()).ok().and_then(|value| value.as_bool()).unwrap_or(false);
                // Without the page's waiting room, joining is being ready.
                let ready = ready || !page_has_lobby();
                if told_ready != Some(ready) {
                    connecting.set_ready(ready);
                    told_ready = Some(ready);
                }
                connecting
            }
        };
        next_tick(&waker).await;
    };
    drop(ticker);
    online_lobby(None);
    let map_source = match online.settings.map.resolve_at(online.settings.per_team, &online.settings.starts) {
        Ok(source) => source,
        Err(message) => return cannot_start(&message),
    };
    show_status("Starting the match…");
    run_windowed(online.settings.seed, options, map_source, online.settings.map.clone(), None, Some(online), None).await;
}

/// Sends what the page's lobby has put in `simLobbySend`, a list of messages as JSON, in order,
/// leaving there what cannot go yet.
#[cfg(target_arch = "wasm32")]
fn send_from_page(window: &web_sys::Window, connecting: &sim_engine::net::Connecting) {
    use wasm_bindgen::JsCast;
    let Some(waiting) = js_sys::Reflect::get(window, &"simLobbySend".into()).ok().and_then(|value| value.dyn_into::<js_sys::Array>().ok()) else { return };
    while let Some(text) = waiting.get(0).as_string() {
        if !connecting.send_text(text) {
            break;
        }
        waiting.shift();
    }
}

/// This page's address with `host` swapped for `join=<id>`, for the other player.
#[cfg(target_arch = "wasm32")]
fn join_link(href: &str, match_id: &str) -> String {
    let Ok(url) = web_sys::Url::new(&rejoin_link(href, match_id)) else { return String::new() };
    url.search_params().delete("name");
    url.href()
}

/// This page's address with `host` swapped for `join=<id>`, keeping this player's name: the
/// address to reload this match by.
#[cfg(target_arch = "wasm32")]
fn rejoin_link(href: &str, match_id: &str) -> String {
    let Ok(url) = web_sys::Url::new(href) else { return String::new() };
    let params = url.search_params();
    params.delete("host");
    params.delete("lobby");
    params.set("join", match_id);
    url.href()
}

/// Whether the page has a waiting room to show (index.html's `simOnlineLobby`).
#[cfg(target_arch = "wasm32")]
fn page_has_lobby() -> bool {
    web_sys::window().and_then(|window| js_sys::Reflect::get(&window, &"simOnlineLobby".into()).ok()).is_some_and(|value| value.is_function())
}

/// Shows the waiting room on the page with this state (JSON), or hides it (`None`). False if
/// the page has none.
#[cfg(target_arch = "wasm32")]
fn online_lobby(state: Option<&str>) -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else { return false };
    let Some(show) = js_sys::Reflect::get(&window, &"simOnlineLobby".into()).ok().and_then(|value| value.dyn_into::<js_sys::Function>().ok()) else { return false };
    let argument = state.map_or(wasm_bindgen::JsValue::NULL, wasm_bindgen::JsValue::from_str);
    show.call1(&wasm_bindgen::JsValue::NULL, &argument).is_ok()
}

/// Where a match on this machine reports to the world tally: the page's own site in the
/// browser, the published site on the desktop.
pub fn tally_server() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(origin) = web_sys::window().and_then(|window| window.location().origin().ok()) {
        return origin;
    }
    sim_engine::site::site().url.clone()
}

/// Changes the address bar without loading anything.
#[cfg(target_arch = "wasm32")]
fn replace_page_address(href: &str) {
    if let Some(history) = web_sys::window().and_then(|window| window.history().ok()) {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(href));
    }
}

/// Where this player's last online seat is kept, so that restarting the game (or reloading the
/// page) during a match takes the same seat again: `online-seat.json` on the desktop, beside
/// replays/, and the browser's storage on the web. There it is kept for the tab as well, which looks
/// there first, so that two windows of one browser can sit in the same match (Quick Match).
#[cfg(not(target_arch = "wasm32"))]
const SEAT_FILE: &str = "online-seat.json";

#[cfg(target_arch = "wasm32")]
const SEAT_KEY: &str = "calculus-belli-online-seat";

fn save_seat(seat: &sim_engine::net::Seat) {
    let Ok(text) = serde_json::to_string(seat) else { return };
    #[cfg(not(target_arch = "wasm32"))]
    let _ = std::fs::write(SEAT_FILE, text);
    #[cfg(target_arch = "wasm32")]
    for storage in seat_storages() {
        let _ = storage.set_item(SEAT_KEY, &text);
    }
}

/// Where the page keeps a seat: the tab's own storage, then the browser's.
#[cfg(target_arch = "wasm32")]
fn seat_storages() -> Vec<web_sys::Storage> {
    let Some(window) = web_sys::window() else { return Vec::new() };
    [window.session_storage(), window.local_storage()].into_iter().filter_map(|storage| storage.ok().flatten()).collect()
}

/// The saved token for joining this match again, if the last seat saved was in it.
fn saved_token(server: &str, join: &Join) -> Option<String> {
    let Join::Match(id) = join else { return None };
    #[cfg(not(target_arch = "wasm32"))]
    let texts = [std::fs::read_to_string(SEAT_FILE).ok()?];
    #[cfg(target_arch = "wasm32")]
    let texts: Vec<String> = seat_storages().iter().filter_map(|storage| storage.get_item(SEAT_KEY).ok()?).collect();
    let mut seats = texts.iter().filter_map(|text| serde_json::from_str::<sim_engine::net::Seat>(text).ok());
    seats.find(|seat| seat.server.trim_end_matches('/') == server.trim_end_matches('/') && seat.match_id == id.trim().to_lowercase()).map(|seat| seat.token)
}

/// The link to watch a match by: its page on the relay's site (server/src/watch-page.ts).
pub fn watch_link(server: &str, match_id: &str) -> String {
    format!("{}/w/{match_id}", server.trim_end_matches('/'))
}

/// Whether players are offered the link to watch their match (data/site.toml, `live_watching`). The
/// site's owner can try it before it is on for everyone: in a browser that has opened
/// #try-watching, or on the desktop with CALCULUS_BELLI_TRY_WATCHING set.
pub fn offers_watching() -> bool {
    if sim_engine::site::site().live_watching.on {
        return true;
    }
    #[cfg(target_arch = "wasm32")]
    return web_sys::window().and_then(|window| window.local_storage().ok().flatten()).and_then(|storage| storage.get_item("calculus-belli-try-watching").ok().flatten()).is_some();
    #[cfg(not(target_arch = "wasm32"))]
    std::env::var_os("CALCULUS_BELLI_TRY_WATCHING").is_some()
}

/// Watches the same online match again, from its first moment.
pub fn watch_from_start() {
    #[cfg(target_arch = "wasm32")]
    go_to(&[("begin", Some("start"))]);
    #[cfg(not(target_arch = "wasm32"))]
    start_game_with(&["--from-start"]);
}

/// Waits for the waiting room's next tick, which calls what this leaves in `waker`.
#[cfg(target_arch = "wasm32")]
async fn next_tick(waker: &std::rc::Rc<std::cell::RefCell<Option<js_sys::Function>>>) {
    let promise = js_sys::Promise::new(&mut |resolve, _| *waker.borrow_mut() = Some(resolve));
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The page's loading line (index.html, `#status`) set to `message`.
#[cfg(target_arch = "wasm32")]
fn show_status(message: &str) {
    if let Some(status) = web_sys::window().and_then(|window| window.document()).and_then(|document| document.get_element_by_id("status")) {
        status.set_text_content(Some(message));
    }
}

/// What an online match's end needs: this player's seat (whose token also seats them in the
/// rematch), their slot and name, and the switch that asks the relay for a rematch.
pub struct OnlineEnd {
    pub seat: sim_engine::net::Seat,
    pub slot: u8,
    pub name: String,
    pub rematch: Arc<std::sync::atomic::AtomicBool>,
    /// Set once this player is on their way into the rematch.
    pub joining: std::cell::Cell<bool>,
}

/// The end of an online match: Rematch instead of Play again. The first to ask makes the
/// rematch (same map, sides swapped, a new seed) and goes into its waiting room; the others see
/// who wants it, and join with the same button.
pub fn online_match_end_window(ctx: &egui::Context, result: sim_engine::sim::world::MatchResult, player: Team, status: &OnlineStatus, end: &OnlineEnd, actions: &mut Vec<UiAction>) {
    use sim_engine::sim::world::MatchResult;
    let title = match result {
        MatchResult::Winner(team) if team == player => "Victory",
        MatchResult::Winner(_) => "Defeat",
        MatchResult::Draw => "Draw",
    };
    let asked: &[u8] = status.rematch.as_ref().map_or(&[], |(_, asked)| asked.as_slice());
    if let Some((match_id, _)) = &status.rematch {
        if asked.contains(&end.slot) && !end.joining.get() {
            end.joining.set(true);
            join_rematch(end, match_id);
        }
    }
    let others: Vec<&str> = asked.iter().filter(|&&slot| slot != end.slot).filter_map(|&slot| status.players.iter().find(|player| player.slot == slot)).map(|player| player.name.as_str()).collect();
    sim_engine::hud::window(title).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(match title {
            "Victory" => "The enemy commander has been destroyed.",
            "Defeat" => "Your commander has been destroyed.",
            _ => "Both commanders were destroyed.",
        });
        if let Some(change) = status.rated.iter().find(|change| change.slot == end.slot) {
            ui.label(rating_line(change));
        }
        if !others.is_empty() {
            ui.label(format!("{} want{} a rematch.", others.join(" and "), if others.len() == 1 { "s" } else { "" }));
        }
        ui.horizontal(|ui| {
            if end.joining.get() || asked.contains(&end.slot) {
                ui.add_enabled(false, egui::Button::new("Joining the rematch…"));
            } else if ui.button("Rematch").on_hover_text("The same map and players, sides swapped, a new seed").clicked() {
                end.rematch.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if ui.button("Save replay").clicked() {
                actions.push(UiAction::SaveReplay);
            }
        });
    });
}

/// "Your rating: 1516 (up 16)".
fn rating_line(change: &sim_engine::net::protocol::RatingChange) -> String {
    let moved = match change.after - change.before {
        0 => "no change".to_string(),
        up @ 1.. => format!("up {up}"),
        down => format!("down {}", -down),
    };
    format!("Your rating: {} ({moved})", change.after)
}

/// Leaves for another campaign level, on another map: the page loads again at its address, or
/// the desktop game starts again with it.
pub fn open_campaign_level(level: usize) {
    let id = &sim_engine::sim::campaign::all()[level].id;
    #[cfg(target_arch = "wasm32")]
    go_to(&[("save", None), ("campaign", Some(id))]);
    #[cfg(not(target_arch = "wasm32"))]
    start_game_with(&["--campaign", "--level", id]);
}

/// Leaves for a match against this AI on the same map, or the skirmish map from the tutorial, with
/// the first match's guide or without. `ground` is what else picks the ground, from a saved match
/// (`Plan::same_ground`).
pub fn open_match_against(ai: &str, guided: bool, ground: &[(&str, String)]) {
    #[cfg(target_arch = "wasm32")]
    {
        let mut options = vec![("tutorial", None), ("save", None), ("seats", None), ("ai", Some(ai)), ("guide", guided.then_some("on"))];
        options.extend(ground.iter().map(|(name, value)| (*name, Some(value.as_str()))));
        go_to(&options);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let ground: Vec<String> = ground.iter().flat_map(|(name, value)| [format!("--{name}"), value.clone()]).collect();
        let mut args = vec!["--ai", ai];
        args.extend(ground.iter().map(String::as_str));
        args.extend(guided.then_some("--guide"));
        start_game_with(&args);
    }
}

/// Goes on with a saved match, by its id, in place of the one being played.
pub fn open_saved_match(id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        // Everything else about the match comes from the save.
        let others = ["map", "kind", "size", "players", "resources", "reclaim", "terrain", "water", "mapseed", "seed", "battle", "ai", "strategy", "guide", "teams", "factions", "seats", "watch", "view", "fog", "scenario", "replay", "tutorial", "campaign", "entrance"];
        let mut options: Vec<(&str, Option<&str>)> = others.into_iter().map(|name| (name, None)).collect();
        options.push(("save", Some(id)));
        go_to(&options);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = sim_engine::saves::disk::path(&sim_engine::saves::disk::folder(), id);
        start_game_with(&["--resume", &path.to_string_lossy()]);
    }
}

/// Loads the page again with these options in its address set, or taken out, and the rest kept.
#[cfg(target_arch = "wasm32")]
fn go_to(options: &[(&str, Option<&str>)]) {
    let Some(window) = web_sys::window() else { return };
    super::page::ask_before_leaving(false);
    if let Ok(url) = web_sys::Url::new(&window.location().href().unwrap_or_default()) {
        for (name, value) in options {
            match value {
                Some(value) => url.search_params().set(name, value),
                None => url.search_params().delete(name),
            }
        }
        // Once the page has kept the match in the replay vault.
        let href = sim_engine::player_counts::carried(&url.href());
        if !sim_engine::replay_vault::web::then_go(&href) {
            let _ = window.location().set_href(&href);
        }
    }
}

/// Starts the desktop game again with the options it was given and these, less those that pick
/// another match to play.
#[cfg(not(target_arch = "wasm32"))]
fn start_game_with(new: &[&str]) {
    let args = options_to_keep(std::env::args().skip(1)).into_iter().chain(new.iter().map(|arg| (*arg).to_string()));
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(args).spawn()) {
        Ok(_) => std::process::exit(0),
        Err(error) => eprintln!("cannot start the match: {error}; start the game with {}", new.join(" ")),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn options_to_keep(given: impl Iterator<Item = String>) -> Vec<String> {
    let mut kept = Vec::new();
    let mut given = given;
    while let Some(arg) = given.next() {
        match arg.as_str() {
            "--campaign" | "--tutorial" | "--guide" | "--from-start" => {}
            "--level" | "--lesson" | "--ai" | "--seats" | "--resume" => {
                given.next();
            }
            _ => kept.push(arg),
        }
    }
    kept
}

/// Goes into the rematch's waiting room, ready: the page loads again with its join link, or the
/// desktop game starts again joining it. Either way the saved seat's token seats this player.
fn join_rematch(end: &OnlineEnd, match_id: &str) {
    let seat = sim_engine::net::Seat { server: end.seat.server.clone(), match_id: match_id.to_string(), token: end.seat.token.clone() };
    save_seat(&seat);
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let href = window.location().href().unwrap_or_default();
        if let Ok(url) = web_sys::Url::new(&rejoin_link(&href, match_id)) {
            url.search_params().set("ready", "1");
            url.search_params().set("name", &end.name);
            let _ = window.location().set_href(&sim_engine::player_counts::carried(&url.href()));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // The same options, joining the rematch instead of hosting or joining the last match.
        let mut args: Vec<String> = Vec::new();
        let mut given = std::env::args().skip(1);
        while let Some(arg) = given.next() {
            match arg.as_str() {
                "--host" => {}
                "--join" | "--name" | "--seed" => {
                    given.next();
                }
                _ => args.push(arg),
            }
        }
        args.extend(["--join".to_string(), match_id.to_string(), "--name".to_string(), end.name.clone()]);
        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).spawn()) {
            Ok(_) => std::process::exit(0),
            Err(error) => eprintln!("cannot start the rematch: {error}; join it with --online {} --join {match_id}", end.seat.server),
        }
    }
}

/// How long the banner says that a player came, went, or has the AI playing for them.
const NEWS_SECONDS: u64 = 15;
/// A relay that takes longer than this to answer is worth telling the player about: their
/// orders take as long.
const SLOW_ROUND_TRIP: std::time::Duration = std::time::Duration::from_millis(400);

/// What there is to say about an online match's connection to the player in `slot`: who the
/// match waits for, a mismatch, or the end. The flag marks what is bad for good.
fn connection_lines(status: &OnlineStatus, slot: u8, now: web_time::Instant) -> Vec<(String, bool)> {
    use sim_engine::net::protocol::WaitReason;
    let clock = |seconds: u64| format!("{}:{:02}", seconds / 60, seconds % 60);
    let mut lines = Vec::new();
    match status.desync {
        Some(desync) if desync.lasting => lines.push((format!("Out of sync since {}: the players' games no longer match", clock(u64::from(desync.tick / 10))), true)),
        Some(_) => lines.push(("The players' games differ. Going back to where they matched…".to_string(), false)),
        None => {}
    }
    if let Some(reason) = &status.ended {
        lines.push((format!("Online match over: {reason}"), false));
        return lines;
    }
    if let Some(since) = status.reconnecting {
        lines.push((format!("Connection lost. Reconnecting… {}", clock(now.saturating_duration_since(since).as_secs())), false));
        return lines;
    }
    for awaited in &status.paused_for {
        let left = clock(awaited.until.saturating_duration_since(now).as_secs());
        lines.push((match (awaited.slot == slot, awaited.why) {
            (true, _) => format!("The match is waiting for you to catch up ({left})"),
            (false, WaitReason::Away) => format!("Paused: waiting for {} to reconnect ({left}). Then the AI plays for them.", awaited.name),
            (false, WaitReason::Behind) => format!("Paused: waiting for {} to catch up ({left})", awaited.name),
        }, false));
    }
    let news = status.players_changed.is_some_and(|at| now.saturating_duration_since(at).as_secs() < NEWS_SECONDS);
    for player in &status.players {
        let name = &player.name;
        if player.slot == slot {
            if player.ai {
                lines.push(("The AI commands your army until you have caught up".to_string(), false));
            }
        } else if news && !status.paused_for.iter().any(|awaited| awaited.slot == player.slot) {
            match (player.ai, player.left, player.connected) {
                (true, true, _) => lines.push((format!("{name} left. The AI commands their army."), false)),
                (true, false, _) => lines.push((format!("{name} is away. The AI commands their army until they are back."), false)),
                (false, _, false) => lines.push((format!("{name} disconnected"), false)),
                _ => {}
            }
        }
    }
    if status.watchers > 0 && status.watchers_came.is_some_and(|at| now.saturating_duration_since(at).as_secs() < NEWS_SECONDS) {
        lines.push((format!("{} watching this match, about 3 minutes behind", sim_engine::game_menu::people(status.watchers)), false));
    }
    // While the match waits, how fast it would run is beside the point.
    for slow in status.slowed_for.iter().filter(|_| status.paused_for.is_empty()) {
        lines.push((if slow.slot == slot { "The match runs slower: this machine cannot keep up".to_string() } else { format!("The match runs slower: {}'s machine cannot keep up", slow.name) }, false));
    }
    if status.backlog > 20 {
        lines.push((format!("Catching up: {} behind", clock(u64::from(status.backlog / 10))), false));
    }
    if let Some(round_trip) = status.round_trip.filter(|&round_trip| round_trip > SLOW_ROUND_TRIP) {
        lines.push((format!("Slow connection: your orders take about {:.1} s", round_trip.as_secs_f64()), false));
    }
    lines
}

/// The same for someone watching the match.
fn watching_lines(status: &OnlineStatus, watch: &WatchStatus, now: web_time::Instant) -> Vec<(String, bool)> {
    let clock = |seconds: u32| format!("{}:{:02}", seconds / 60, seconds % 60);
    let live = watch.live;
    let mut lines = Vec::new();
    if let Some(desync) = status.desync {
        lines.push((format!("From {} on, this is not how the match went: this machine played it differently. Reload to watch it again.", clock(desync.tick / 10)), true));
    }
    if let Some(since) = status.reconnecting {
        lines.push((format!("Connection lost. Reconnecting… {}", clock(now.saturating_duration_since(since).as_secs() as u32)), false));
    } else if let Some(reason) = status.ended.as_ref().filter(|_| !live.over && watch.waiting) {
        lines.push((format!("The match stops here: {reason}"), true));
    } else if live.turn < live.behind && watch.tick == 0 {
        let left = (live.behind - live.turn) / 10;
        lines.push((if live.paused { format!("The match is waiting for a player. You can watch once it has gone on for {}.", clock(left)) } else { format!("The match has begun. You watch it {} behind the players, so it starts here in {}.", clock(live.behind / 10), clock(left)) }, false));
    } else if watch.catching_up && status.backlog > 20 {
        lines.push((format!("Catching up with the match: {} to go", clock(status.backlog / 10)), false));
    } else if watch.waiting && live.paused {
        lines.push(("The match is waiting for a player".to_string(), false));
    }
    lines
}

/// Lines at the top of the screen about an online match's connection, when there is
/// something to say.
pub fn online_banner(ctx: &egui::Context, status: &OnlineStatus, slot: u8) {
    let now = web_time::Instant::now();
    let lines = status.watch.as_ref().map_or_else(|| connection_lines(status, slot, now), |watch| watching_lines(status, watch, now));
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique(sim_engine::ui::ONLINE_BANNER)).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            // An area keeps the width of what it said first, which would fold a longer line later.
            ui.set_max_width((ctx.content_rect().width() * 0.6).min(560.0));
            for (text, bad) in lines {
                ui.colored_label(if bad { egui::Color32::from_rgb(255, 120, 100) } else { egui::Color32::from_rgb(255, 200, 120) }, text);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sim_engine::net::lockstep::{Awaited, Desync};
    use sim_engine::net::protocol::{PlayerInfo, SlowPlayer, WaitReason};
    use web_time::Instant;

    use super::*;

    #[test]
    fn the_end_says_what_became_of_the_rating() {
        let line = |before, after| rating_line(&sim_engine::net::protocol::RatingChange { slot: 0, before, after });
        assert_eq!([line(1500, 1516), line(1516, 1500), line(1500, 1500)], ["Your rating: 1516 (up 16)", "Your rating: 1500 (down 16)", "Your rating: 1500 (no change)"]);
    }

    fn said(status: &OnlineStatus, slot: u8, now: Instant) -> Vec<String> {
        connection_lines(status, slot, now).into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn the_banner_says_who_the_match_waits_for_and_who_the_ai_plays_for() {
        let now = Instant::now();
        let player = |slot, name: &str| PlayerInfo { slot, name: name.into(), faction: String::new(), connected: true, ready: true, ai: false, left: false, computer: None, host: false };
        let mut status = OnlineStatus { players: vec![player(0, "Ann"), player(1, "Ben")], ..OnlineStatus::default() };
        assert!(said(&status, 0, now).is_empty(), "nothing to say about a match that goes well");

        status.players[1].connected = false;
        status.players_changed = Some(now);
        status.paused_for = vec![Awaited { slot: 1, name: "Ben".into(), until: now + Duration::from_secs(42), why: WaitReason::Away }];
        assert_eq!(said(&status, 0, now), ["Paused: waiting for Ben to reconnect (0:42). Then the AI plays for them."]);
        status.slowed_for = vec![SlowPlayer { slot: 1, name: "Ben".into() }];
        assert_eq!(said(&status, 0, now).len(), 1, "not that it runs slower as well");
        status.slowed_for.clear();
        status.paused_for[0].why = WaitReason::Behind;
        assert_eq!(said(&status, 1, now), ["The match is waiting for you to catch up (0:42)"]);

        status.paused_for.clear();
        status.players[1].ai = true;
        assert_eq!(said(&status, 0, now), ["Ben is away. The AI commands their army until they are back."]);
        assert_eq!(said(&status, 1, now), ["The AI commands your army until you have caught up"]);
        assert!(said(&status, 0, now + Duration::from_secs(60)).is_empty(), "said once, not for the rest of the match");

        status.desync = Some(Desync { tick: 1_250, lasting: true });
        assert_eq!(connection_lines(&status, 0, now + Duration::from_secs(60)), [("Out of sync since 2:05: the players' games no longer match".to_string(), true)]);
    }

    #[test]
    fn a_watcher_is_told_what_they_wait_for() {
        use sim_engine::net::watch::Live;
        let now = Instant::now();
        let said = |live: Live, tick: u32, backlog: u32, watch: WatchStatus| -> Vec<String> {
            let status = OnlineStatus { backlog, ..OnlineStatus::default() };
            watching_lines(&status, &WatchStatus { live, tick, ..watch }, now).into_iter().map(|(text, _)| text).collect()
        };
        let live = |turn, paused| Live { turn, behind: 1_800, paused, over: false };
        let waiting = WatchStatus { waiting: true, ..WatchStatus::default() };
        assert_eq!(said(live(550, false), 0, 0, waiting), ["The match has begun. You watch it 3:00 behind the players, so it starts here in 2:05."]);
        assert!(said(live(5_500, false), 3_690, 10, WatchStatus::default()).is_empty(), "nothing to say while it plays");
        assert_eq!(said(live(9_000, false), 50, 7_150, WatchStatus { catching_up: true, ..WatchStatus::default() }), ["Catching up with the match: 11:55 to go"]);
        assert_eq!(said(live(5_500, true), 3_700, 0, waiting), ["The match is waiting for a player"]);
        assert!(said(live(5_500, false), 3_700, 0, waiting).is_empty(), "the next turns are a moment away");
        let parted = OnlineStatus { desync: Some(Desync { tick: 1_250, lasting: true }), ..OnlineStatus::default() };
        assert!(watching_lines(&parted, &WatchStatus { live: live(9_000, false), tick: 1_300, ..WatchStatus::default() }, now)[0].1);
    }

    #[test]
    fn a_match_is_watched_or_played_not_both() {
        let watch = Options { spectate: Some("abcdefghjk".into()), from_start: true, ..Options::default() };
        assert!(matches!(online_join(1, &watch), Ok(Join::Watch { id, from_start: true }) if id == "abcdefghjk"));
        assert!(online_join(1, &Options { host: true, ..watch }).is_err());
        assert_eq!(watch_link("https://calculusbelli.com/", "abcdefghjk"), "https://calculusbelli.com/w/abcdefghjk");
    }
}
