//! The browser's simulation in a Web Worker, so that ticks never take time from the page's
//! frames. A page's threads need cross-origin isolation headers that a static host such as
//! GitHub Pages cannot send, but a worker needs none: it runs the game's own WebAssembly a
//! second time, with nothing shared, and the two talk only in messages.
//!
//! The worker builds the match again from a `MatchRecipe`, the same settings that built the
//! page's copy, which the simulation's determinism makes the same world; the page sends the
//! world's checksum along, and the worker refuses to run a world that differs. Commands go in,
//! and each tick's snapshot comes out, as bytes (`postcard`). Everything about pacing, pausing,
//! whose sight and how fast is `driver::Inline`'s, run inside the worker instead of on the page.
//!
//! An online match goes to the worker as well, connection and all but the socket the page opened for
//! it (`net::handover`): the worker runs each turn as the page hands it on.
//!
//! This is presentation code: nothing here reaches the simulation but ticks and their commands.

use serde::{Deserialize, Serialize};

use crate::ai::Difficulty;
use crate::ai_strategy::Strategy;
use crate::driver::{CommandSource, DriverOptions, DriverResult};
#[cfg(any(test, target_arch = "wasm32"))]
use crate::net::handover::{Handover, PageSays, WorkerSays};
use crate::sim::blueprints::FactionId;
use crate::replay::MapRef;
use crate::sim::commands::PlayerCommand;
use crate::sim::commands::SimCommand;
use crate::seats::{AiSeat, Seats};
use crate::sim::components::{PlayerId, Team};
use crate::sim::scenario::{default_battle, Scenario};
use crate::sim::world::SimSnapshot;

/// The settings a match is built from, which build the same world anywhere.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchRecipe {
    pub map: MapRef,
    pub seed: u64,
    /// Players a side.
    pub per_team: usize,
    /// The number of each player's start, where they were chosen (`MapSource::at_starts`).
    #[serde(default)]
    pub starts: Vec<u8>,
    pub fog: bool,
    /// The scripted 5,000-unit battle instead of a match on `map`.
    pub battle: bool,
    /// Each player's faction, in player order (`data/factions.toml`): any left out play the
    /// Garrison Corps.
    #[serde(default)]
    pub factions: Vec<FactionId>,
}

impl MatchRecipe {
    /// The match's world at its start.
    pub fn scenario(&self) -> Result<Scenario, String> {
        if self.battle {
            return Ok(default_battle(self.seed));
        }
        Ok(self.map.resolve_at(self.per_team, &self.starts)?.scenario(self.seed).with_fog_of_war(self.fog).with_player_factions(&self.factions))
    }
}

/// A `CommandSource` as data: its strategy by id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceRecipe {
    Player,
    Script { seed: u64, ticks: u32 },
    /// The person's seat, and each seat's AI.
    PlayerVsAi { seed: u64, human: PlayerId, ais: Vec<(Difficulty, String)> },
    AiVsAi { seed: u64, ticks: u32 },
}

impl SourceRecipe {
    /// The source as data; nothing for a replay's, which plays on the page, where it seeks.
    pub fn of(source: CommandSource) -> Option<Self> {
        Some(match source {
            CommandSource::Player => Self::Player,
            CommandSource::Script { seed, ticks } => Self::Script { seed, ticks },
            CommandSource::PlayerVsAi { seed, seats } => Self::PlayerVsAi { seed, human: seats.human(), ais: seats.ais().iter().map(|ai| (ai.difficulty, ai.strategy.id.clone())).collect() },
            CommandSource::AiVsAi { seed, ticks } => Self::AiVsAi { seed, ticks },
            CommandSource::Replay(_) | CommandSource::Campaign(_) => return None,
        })
    }

    /// The source again, if this game has its strategy.
    pub fn source(&self) -> Option<CommandSource> {
        Some(match self {
            Self::Player => CommandSource::Player,
            &Self::Script { seed, ticks } => CommandSource::Script { seed, ticks },
            Self::PlayerVsAi { seed, human, ais } => {
                let ais = ais.iter().map(|(difficulty, strategy)| Some(AiSeat { difficulty: *difficulty, strategy: Strategy::named(strategy)? })).collect::<Option<Vec<_>>>()?;
                CommandSource::PlayerVsAi { seed: *seed, seats: Seats::new(*human, &ais)? }
            }
            &Self::AiVsAi { seed, ticks } => CommandSource::AiVsAi { seed, ticks },
        })
    }
}

/// From the page to the worker.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ToWorker {
    /// Build the match and start it. `checksum` is the page's world's as
    /// the match begins, to check against, and `saved` a saved match to go on with from there.
    Start { recipe: Box<MatchRecipe>, source: SourceRecipe, paced: bool, options: DriverOptions, checksum: u64, saved: Option<Vec<u8>> },
    /// Save the match as it stands (`SimDriver::request_save`).
    Save,
    Command(SimCommand),
    Paused(bool),
    Viewer(Option<Team>),
    Speed(u32),
    /// Build an online match and go on with it, in place of `Start`. `open` is whether the page
    /// has its connection.
    #[cfg(any(test, target_arch = "wasm32"))]
    StartOnline { handover: Box<Handover>, open: bool, viewer: Option<Team>, checksum: u64 },
    #[cfg(any(test, target_arch = "wasm32"))]
    Online(PageSays),
}

/// What a tick in the worker applied, for the page to record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tick {
    pub given: Vec<PlayerCommand>,
    pub checksum: Option<u64>,
}

/// From the worker to the page.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum FromWorker {
    /// A tick's snapshot, and how long the tick took. With it, for the page's recording of the
    /// match, the commands the tick applied and, every `replay::CHECKSUM_INTERVAL` ticks, the
    /// world's checksum after it (`Tick`); nothing for a snapshot that ran no tick.
    Snapshot { tick_micros: u32, tick: Option<Tick>, snapshot: Box<SimSnapshot> },
    /// The command source ran its course.
    Finished(DriverResult),
    /// The match saved, and the ticks it had played.
    Saved { tick: u32, bytes: Result<Vec<u8>, String> },
    /// The worker cannot run the match: the page runs it itself.
    Failed(String),
    #[cfg(any(test, target_arch = "wasm32"))]
    Online(WorkerSays),
}

pub fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    postcard::to_allocvec(message).expect("messages always encode")
}

pub fn decode<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, String> {
    postcard::from_bytes(bytes).map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
pub use web::{worker_main, Remote};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::rc::Rc;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::time::Duration;

    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;
    use web_time::Instant;

    use super::{decode, encode, FromWorker, Handover, MatchRecipe, PageSays, SourceRecipe, Tick, ToWorker, WorkerSays};
    use crate::driver::{CommandSource, DriverOptions, DriverResult, Inline, Start, MAX_SPEED};
    use crate::net::handover::{SentStatus, Shown};
    use crate::net::lockstep::OnlineStatus;
    use crate::net::protocol::ClientMessage;
    use crate::net::socket::{Incoming, Inlet, Socket};
    use crate::net::OnlineMatch;
    use crate::sim::commands::SimCommand;
    use crate::sim::components::Team;
    use crate::sim::scenario::Scenario;
    use crate::sim::world::SimSnapshot;

    /// What the page has heard from the worker.
    #[derive(Default)]
    struct Inbox {
        snapshots: VecDeque<Vec<u8>>,
        tick_micros: u32,
        finished: Option<DriverResult>,
        failed: Option<String>,
        saved: Option<(u32, Result<Vec<u8>, String>)>,
        last_tick: u32,
    }

    /// The page's part in an online match that a worker runs.
    struct OnlineEnd {
        /// The connection the match started on, until it is lost.
        socket: RefCell<Option<Socket>>,
        shown: Shown,
        /// The match as it was handed over, and what has come in since, until the worker shows
        /// that it runs it: the page can go on with it until then.
        spare: RefCell<Option<(Handover, Vec<Incoming>)>>,
        /// When the page last pinged the relay, which it does until the worker is there to.
        pinged: Cell<Instant>,
    }

    impl OnlineEnd {
        fn hear(&self, says: WorkerSays) {
            match says {
                WorkerSays::Send(text) => {
                    if let Some(socket) = &*self.socket.borrow() {
                        socket.send(text);
                    }
                }
                WorkerSays::Close => drop(self.socket.take()),
                WorkerSays::Status(status) => *self.shown.status.lock().expect("nothing panics holding it") = status.read(),
                WorkerSays::Heard(heard) => self.shown.talk.put_heard(heard),
            }
        }
    }

    /// The page's end of a simulation in a worker.
    pub struct Remote {
        worker: web_sys::Worker,
        inbox: Rc<RefCell<Inbox>>,
        _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
        _on_error: Closure<dyn FnMut(web_sys::Event)>,
        paused: Cell<bool>,
        viewer: Cell<Option<Team>>,
        speed: Cell<u32>,
        online: Option<Rc<OnlineEnd>>,
    }

    fn post(worker: &web_sys::Worker, message: &ToWorker) {
        let bytes = js_sys::Uint8Array::from(encode(message).as_slice());
        let _ = worker.post_message_with_transfer(&bytes, &js_sys::Array::of1(&bytes.buffer()));
    }

    /// Whether the page's tab does not show, and so takes no snapshots.
    fn page_is_hidden() -> bool {
        web_sys::window().and_then(|window| window.document()).is_some_and(|document| document.hidden())
    }

    /// The game's JavaScript and WebAssembly, as the page loaded them: the links trunk puts in
    /// the page to fetch them early.
    fn module_urls() -> Option<(String, String)> {
        let document = web_sys::window()?.document()?;
        let href = |selector: &str| -> Option<String> {
            let link = document.query_selector(selector).ok()??;
            js_sys::Reflect::get(&link, &"href".into()).ok()?.as_string().filter(|href| !href.is_empty())
        };
        Some((href("link[rel=modulepreload][href$='.js']")?, href("link[rel=preload][href$='.wasm']")?))
    }

    impl Remote {
        /// Starts the match in a worker, or nothing where the page cannot have one.
        pub fn start(recipe: MatchRecipe, scenario: &Scenario, source: CommandSource, paced: bool, options: DriverOptions, saved: Option<&[u8]>) -> Option<Self> {
            let source = SourceRecipe::of(source)?;
            let remote = Self::spawn(options, None)?;
            remote.post(&ToWorker::Start { recipe: Box::new(recipe), source, paced, options, checksum: scenario.world.compute_checksum(), saved: saved.map(<[u8]>::to_vec) });
            Some(remote)
        }

        /// Hands an online match that has not begun to a worker, or back where the page cannot
        /// have one.
        pub fn start_online(online: OnlineMatch, scenario: &Scenario, viewer: Option<Team>) -> Result<Self, Box<OnlineMatch>> {
            let shown = online.shown();
            let (handover, socket) = online.hand_over();
            let end = Rc::new(OnlineEnd { socket: RefCell::new(socket), shown, spare: RefCell::new(Some((handover.clone(), Vec::new()))), pinged: Cell::new(Instant::now()) });
            let options = DriverOptions { viewer, ..DriverOptions::default() };
            let Some(remote) = Self::spawn(options, Some(Rc::clone(&end))) else {
                return Err(Box::new(Self::back(&end).expect("nothing has run it").expect("read as it was written")));
            };
            remote.post(&ToWorker::StartOnline { handover: Box::new(handover), open: end.socket.borrow().is_some(), viewer, checksum: scenario.world.compute_checksum() });
            if let Some(socket) = &*end.socket.borrow() {
                let (worker, end) = (remote.worker.clone(), Rc::downgrade(&end));
                socket.forward(move |incoming| {
                    if let Some((_, since)) = end.upgrade().as_ref().and_then(|end| end.spare.try_borrow_mut().ok()).as_deref_mut().and_then(Option::as_mut) {
                        since.push(incoming.clone());
                    }
                    let says = match incoming {
                        Incoming::Text(text) => PageSays::Heard(text),
                        Incoming::Closed(why) => PageSays::Closed(why),
                    };
                    post(&worker, &ToWorker::Online(says));
                });
            }
            Ok(remote)
        }

        /// The online match for the page to run itself, unless the worker has begun it.
        fn back(end: &OnlineEnd) -> Option<Result<OnlineMatch, String>> {
            let (handover, since) = end.spare.take()?;
            let socket = end.socket.take();
            if let Some(socket) = &socket {
                socket.stop_forwarding(since);
            }
            Some(OnlineMatch::take_over(handover, socket).map(|mut online| {
                online.show_through(&end.shown);
                online
            }))
        }

        /// After the worker failed, `back` for an online match. One it had begun is over for this
        /// page: playing it again from the start takes the relay's log, which reloading asks for.
        pub fn take_online_back(&self) -> Option<Result<OnlineMatch, String>> {
            let end = self.online.as_ref()?;
            let back = Self::back(end);
            if back.is_none() {
                self.worker.terminate();
                end.socket.take();
                end.shown.status.lock().expect("nothing panics holding it").ended.get_or_insert_with(|| "the game stopped working; reload the page to come back to the match".into());
            }
            back
        }

        fn spawn(options: DriverOptions, online: Option<Rc<OnlineEnd>>) -> Option<Self> {
            let (glue, wasm) = module_urls()?;
            // Messages that come before the game's WebAssembly is running in the worker wait.
            let script = format!(
                "const queued = []; self.onmessage = (event) => queued.push(event.data);\n\
                 import({glue:?}).then(async (game) => {{ await game.default({{ module_or_path: {wasm:?} }}); game.sim_worker_main(queued); }})\n\
                 .catch((error) => self.postMessage(String(error && error.stack || error)));\n"
            );
            let parts = js_sys::Array::of1(&script.into());
            let bag = web_sys::BlobPropertyBag::new();
            bag.set_type("text/javascript");
            let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag).ok()?;
            let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
            let worker_options = web_sys::WorkerOptions::new();
            worker_options.set_type(web_sys::WorkerType::Module);
            worker_options.set_name("simulation");
            // Its address is never revoked: Firefox reads it only later, and the worker failed to
            // start. It holds a few hundred bytes, until the page goes.
            let worker = web_sys::Worker::new_with_options(&url, &worker_options).ok()?;
            let inbox = Rc::new(RefCell::new(Inbox::default()));
            let heard = Rc::clone(&inbox);
            let end = online.clone();
            let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                let data = event.data();
                let mut inbox = heard.borrow_mut();
                let Some(bytes) = data.dyn_ref::<js_sys::Uint8Array>().map(js_sys::Uint8Array::to_vec) else {
                    inbox.failed = Some(data.as_string().unwrap_or_else(|| "the worker did not start".into()));
                    return;
                };
                // Only the tag and the tick time are read now; the snapshot when a frame asks.
                match bytes.first() {
                    Some(0) => {
                        if let Some(end) = &end {
                            end.spare.take();
                            // Nobody takes them in a hidden tab, where the match goes on: only how
                            // things stand now matters when it shows again.
                            if page_is_hidden() {
                                inbox.snapshots.clear();
                            }
                        }
                        inbox.snapshots.push_back(bytes);
                    }
                    _ => match decode::<FromWorker>(&bytes) {
                        Ok(FromWorker::Finished(result)) => inbox.finished = Some(result),
                        Ok(FromWorker::Saved { tick, bytes }) => inbox.saved = Some((tick, bytes)),
                        Ok(FromWorker::Failed(why)) => inbox.failed = Some(why),
                        Ok(FromWorker::Online(says)) => {
                            if let Some(end) = &end {
                                end.hear(says);
                            }
                        }
                        Ok(FromWorker::Snapshot { .. }) => unreachable!("tag 0"),
                        Err(why) => inbox.failed = Some(why),
                    },
                }
            });
            worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
            let erred = Rc::clone(&inbox);
            let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                event.prevent_default();
                let message = js_sys::Reflect::get(&event, &"message".into()).ok().and_then(|message| message.as_string()).unwrap_or_else(|| "the worker failed".into());
                // A panic has already said why (`crate::crash`); this says only "unreachable".
                erred.borrow_mut().failed.get_or_insert(message);
            });
            worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
            Some(Self {
                worker,
                inbox,
                _on_message: on_message,
                _on_error: on_error,
                paused: Cell::new(options.start_paused),
                viewer: Cell::new(options.viewer),
                speed: Cell::new(1),
                online,
            })
        }

        fn post(&self, message: &ToWorker) {
            post(&self.worker, message);
        }

        /// Passes on what the interface asks of an online match's connection, and keeps it alive
        /// while the worker loads, or the relay would take the player for gone.
        pub fn tend_connection(&self) {
            let Some(end) = &self.online else { return };
            if end.spare.borrow().is_some() && end.pinged.get().elapsed() >= Duration::from_secs(1) {
                end.pinged.set(Instant::now());
                // The worker's own pings count from 1.
                let ping = ClientMessage::Ping { id: 0, tick: Some(0), out: false, result: None };
                end.hear(WorkerSays::Send(serde_json::to_string(&ping).expect("messages serialize")));
            }
            for (team, said) in end.shown.talk.take_to_send() {
                self.post(&ToWorker::Online(PageSays::Say { team, said }));
            }
            if end.shown.rematch.swap(false, Ordering::Relaxed) {
                self.post(&ToWorker::Online(PageSays::Rematch));
            }
        }

        /// Tells the other players of an online match that this one is leaving it for good. On the
        /// page's own socket at once, as the page may be gone before the worker gets to it.
        pub fn leave(&self) {
            let Some(end) = &self.online else { return };
            let told = match &*end.socket.borrow() {
                Some(socket) => {
                    socket.send(serde_json::to_string(&ClientMessage::Leave).expect("messages serialize"));
                    true
                }
                None => false,
            };
            self.post(&ToWorker::Online(PageSays::Leave { told }));
        }

        /// Why the worker cannot run the match, once after it has said so.
        pub fn take_failure(&self) -> Option<String> {
            self.inbox.borrow_mut().failed.take()
        }

        pub fn request_save(&self) {
            self.post(&ToWorker::Save);
        }

        /// The match saved, once it is and the page has taken every tick up to it, being at `seen`.
        pub fn take_saved(&self, seen: u32) -> Option<(u32, Result<Vec<u8>, String>)> {
            self.inbox.borrow_mut().saved.take_if(|(tick, _)| *tick <= seen)
        }

        pub fn send(&self, command: SimCommand) {
            self.post(&ToWorker::Command(command));
        }

        /// The oldest snapshot not yet taken, with what the tick behind it applied.
        pub fn try_snapshot(&self) -> Option<(Arc<SimSnapshot>, Option<Tick>)> {
            self.tend_connection();
            let bytes = self.inbox.borrow_mut().snapshots.pop_front()?;
            match decode::<FromWorker>(&bytes) {
                Ok(FromWorker::Snapshot { tick_micros, tick, snapshot }) => {
                    let mut inbox = self.inbox.borrow_mut();
                    inbox.tick_micros = tick_micros;
                    inbox.last_tick = snapshot.tick;
                    Some((Arc::new(*snapshot), tick))
                }
                Ok(_) => None,
                Err(why) => {
                    self.inbox.borrow_mut().failed = Some(why);
                    None
                }
            }
        }

        pub fn set_paused(&self, paused: bool) {
            self.paused.set(paused);
            self.post(&ToWorker::Paused(paused));
        }

        pub fn is_paused(&self) -> bool {
            self.paused.get()
        }

        pub fn set_viewer(&self, viewer: Option<Team>) {
            self.viewer.set(viewer);
            self.post(&ToWorker::Viewer(viewer));
        }

        pub fn viewer(&self) -> Option<Team> {
            self.viewer.get()
        }

        /// Goes to the latest there is of an online match being watched.
        pub fn catch_up(&self) {
            self.post(&ToWorker::Online(PageSays::CatchUp));
        }

        pub fn set_speed(&self, speed: u32) {
            self.speed.set(speed.clamp(1, MAX_SPEED));
            self.post(&ToWorker::Speed(speed));
        }

        pub fn speed(&self) -> u32 {
            self.speed.get()
        }

        /// The last tick the page has seen.
        pub fn last_tick(&self) -> u32 {
            self.inbox.borrow().last_tick
        }

        pub fn last_tick_micros(&self) -> u32 {
            self.inbox.borrow().tick_micros
        }

        pub fn is_finished(&self) -> bool {
            let inbox = self.inbox.borrow();
            inbox.finished.is_some() && inbox.snapshots.is_empty()
        }

        /// The worker's last word on the match: its final state once finished, else the last
        /// tick seen, with no checksum, which only the worker's world has.
        pub fn finish(self) -> DriverResult {
            let inbox = self.inbox.borrow();
            inbox.finished.unwrap_or(DriverResult { tick: inbox.last_tick, checksum: 0 })
        }
    }

    impl Drop for Remote {
        fn drop(&mut self) {
            self.worker.set_onmessage(None);
            self.worker.set_onerror(None);
            self.worker.terminate();
        }
    }

    /// The worker's timer callback, which schedules itself again.
    type Pump = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

    /// The worker's simulation: the page's `Inline` driver, run here.
    struct Running {
        inline: Inline,
        reported_finish: bool,
        online: Option<OnlineRun>,
    }

    /// The worker's part in an online match.
    struct OnlineRun {
        /// Where what comes in on the page's socket goes.
        inlet: Inlet,
        shown: Shown,
        /// What the page was last told of the connection.
        told: OnlineStatus,
    }

    impl Running {
        /// Ticks what is due and tells the page how things stand.
        fn go_on(&mut self) {
            self.inline.advance();
            send_snapshots(self);
            let Some(online) = &mut self.online else { return };
            let heard = online.shown.talk.take_heard();
            if !heard.is_empty() {
                reply(&FromWorker::Online(WorkerSays::Heard(heard)));
            }
            let status = online.shown.status.lock().expect("nothing panics holding it").clone();
            if status != online.told {
                reply(&FromWorker::Online(WorkerSays::Status(Box::new(SentStatus::of(&status)))));
                online.told = status;
            }
        }

        fn hear(&mut self, says: PageSays) {
            let (Some(run), Some(online)) = (&self.online, &mut self.inline.online) else { return };
            match says {
                PageSays::Heard(text) => run.inlet.put(Incoming::Text(text)),
                PageSays::Closed(why) => run.inlet.put(Incoming::Closed(why)),
                PageSays::Say { team, said } => run.shown.talk.say(team, said),
                PageSays::CatchUp => online.catch_up(),
                PageSays::Rematch => run.shown.rematch.store(true, Ordering::Relaxed),
                PageSays::Leave { told: true } => online.left(),
                PageSays::Leave { told: false } => online.leave(),
            }
            self.go_on();
        }
    }

    /// The online match the page handed over, ready to run.
    fn run_online(handover: Handover, open: bool, viewer: Option<Team>, checksum: u64) -> Result<Running, String> {
        let (socket, inlet) = Socket::elsewhere(|text| reply(&FromWorker::Online(text.map_or(WorkerSays::Close, WorkerSays::Send))));
        let online = OnlineMatch::take_over(handover, open.then_some(socket))?;
        let scenario = online.scenario()?;
        if scenario.world.compute_checksum() != checksum {
            return Err("the worker's world differs from the page's".into());
        }
        let shown = online.shown();
        let options = DriverOptions { viewer, ..DriverOptions::default() };
        let mut inline = Inline::new(scenario, CommandSource::Player, true, options, Start::default(), true).map_err(|error| error.to_string())?;
        inline.online = Some(online);
        Ok(Running { inline, reported_finish: false, online: Some(OnlineRun { inlet, shown, told: OnlineStatus::default() }) })
    }

    fn scope() -> web_sys::DedicatedWorkerGlobalScope {
        js_sys::global().unchecked_into()
    }

    fn reply(message: &FromWorker) {
        let bytes = js_sys::Uint8Array::from(encode(message).as_slice());
        let _ = scope().post_message_with_transfer(&bytes, &js_sys::Array::of1(&bytes.buffer()));
    }

    /// Runs in the worker: takes the messages that came while the game was loading, then each
    /// as it comes, and ticks the match as `Inline` paces it, sending each tick's snapshot.
    pub fn worker_main(queued: js_sys::Array) {
        let running: Rc<RefCell<Option<Running>>> = Rc::new(RefCell::new(None));
        let pump: Pump = Rc::new(RefCell::new(None));
        let handle = {
            let running = Rc::clone(&running);
            let pump = Rc::clone(&pump);
            move |data: JsValue| {
                let Some(bytes) = data.dyn_ref::<js_sys::Uint8Array>().map(js_sys::Uint8Array::to_vec) else {
                    return;
                };
                let message = match decode::<ToWorker>(&bytes) {
                    Ok(message) => message,
                    Err(why) => return reply(&FromWorker::Failed(why)),
                };
                let mut slot = running.borrow_mut();
                match message {
                    ToWorker::Start { recipe, source, paced, options, checksum, saved } => {
                        let scenario = match recipe.scenario() {
                            Ok(scenario) => scenario,
                            Err(why) => return reply(&FromWorker::Failed(why)),
                        };
                        if scenario.world.compute_checksum() != checksum {
                            return reply(&FromWorker::Failed("the worker's world differs from the page's".into()));
                        }
                        let Some(source) = source.source() else {
                            return reply(&FromWorker::Failed("unknown strategy".into()));
                        };
                        let start = Start { recording: None, saved: saved.map(Into::into) };
                        let inline = match Inline::new(scenario, source, paced, options, start, true) {
                            Ok(inline) => inline,
                            Err(why) => return reply(&FromWorker::Failed(why.to_string())),
                        };
                        *slot = Some(Running { inline, reported_finish: false, online: None });
                        drop(slot);
                        schedule(&pump, 0);
                    }
                    ToWorker::Command(command) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.pending.push(command);
                        }
                    }
                    ToWorker::Save => {
                        if let Some(running) = slot.as_mut() {
                            // The snapshots up to it go first, for the page's recording.
                            send_snapshots(running);
                            reply(&FromWorker::Saved { tick: running.inline.tick(), bytes: running.inline.saved_bytes() });
                        }
                    }
                    ToWorker::Paused(paused) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.paused = paused;
                        }
                    }
                    ToWorker::Viewer(viewer) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.set_viewer(viewer);
                            send_snapshots(running);
                        }
                    }
                    ToWorker::Speed(speed) => {
                        if let Some(running) = slot.as_mut() {
                            running.inline.speed = speed.clamp(1, MAX_SPEED);
                        }
                    }
                    ToWorker::StartOnline { handover, open, viewer, checksum } => match run_online(*handover, open, viewer, checksum) {
                        Ok(running) => {
                            *slot = Some(running);
                            drop(slot);
                            schedule(&pump, 0);
                        }
                        Err(why) => reply(&FromWorker::Failed(why)),
                    },
                    ToWorker::Online(says) => {
                        if let Some(running) = slot.as_mut() {
                            running.hear(says);
                        }
                    }
                }
            }
        };
        let handle = Rc::new(handle);
        // The pump: ticks what is due, sends the snapshots, and comes back when the next is.
        {
            let running = Rc::clone(&running);
            let again = Rc::clone(&pump);
            *pump.borrow_mut() = Some(Closure::<dyn FnMut()>::new(move || {
                let delay = {
                    let mut slot = running.borrow_mut();
                    let Some(state) = slot.as_mut() else { return };
                    state.go_on();
                    if state.inline.finished && !state.reported_finish {
                        state.reported_finish = true;
                        reply(&FromWorker::Finished(state.inline.result()));
                    }
                    state.inline.wait_ms()
                };
                schedule(&again, delay);
            }));
        }
        for data in queued.iter() {
            handle(data);
        }
        let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| handle(event.data()));
        scope().set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        // The worker lives as long as the page keeps it; so does its handler.
        on_message.forget();
    }

    fn send_snapshots(state: &mut Running) {
        let tick_micros = state.inline.tick_micros;
        while let Some(snapshot) = state.inline.snapshots.pop_front() {
            let tick = state.inline.ticks.as_mut().and_then(std::collections::VecDeque::pop_front).flatten();
            let snapshot = Box::new(Arc::try_unwrap(snapshot).unwrap_or_else(|shared| (*shared).clone()));
            reply(&FromWorker::Snapshot { tick_micros, tick, snapshot });
        }
    }

    fn schedule(pump: &Pump, delay_ms: i32) {
        if let Some(callback) = pump.borrow().as_ref() {
            let _ = scope().set_timeout_with_callback_and_timeout_and_arguments_0(callback.as_ref().unchecked_ref(), delay_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::AiBrain;
    use crate::sim::components::PlayerId;

    /// A recipe builds the world the page built, checksum for checksum, for each kind of map.
    #[test]
    fn recipes_build_the_same_world() {
        let recipes = [
            MatchRecipe { map: MapRef::Skirmish, seed: 7, per_team: 1, starts: Vec::new(), fog: true, battle: false, factions: Default::default() },
            MatchRecipe { map: MapRef::Bundled { name: "stillwater".into() }, seed: 3, per_team: 2, starts: Vec::new(), fog: false, battle: false, factions: Default::default() },
            MatchRecipe { map: MapRef::Playtest, seed: 1, per_team: 1, starts: Vec::new(), fog: true, battle: false, factions: Default::default() },
            MatchRecipe { map: MapRef::Skirmish, seed: 2, per_team: 1, starts: Vec::new(), fog: true, battle: true, factions: Default::default() },
        ];
        for recipe in recipes {
            let sent: MatchRecipe = decode(&encode(&recipe)).expect("decodes");
            assert_eq!(sent, recipe);
            let (page, worker) = (recipe.scenario().expect("builds"), sent.scenario().expect("builds"));
            assert_eq!(page.world.compute_checksum(), worker.world.compute_checksum(), "{recipe:?}");
        }
        let missing = MatchRecipe { map: MapRef::Bundled { name: "no_such_map".into() }, seed: 1, per_team: 1, starts: Vec::new(), fog: true, battle: false, factions: Default::default() };
        assert!(missing.scenario().is_err());
    }

    /// The factions cross with the recipe, so the worker's players are the page's, and a recipe
    /// from before factions reads as the Garrison Corps for both.
    #[test]
    fn a_recipe_carries_each_teams_faction() {
        let db = crate::sim::blueprints::BlueprintDb::standard();
        let directorate = db.find_faction("directorate").expect("the Directorate");
        let recipe = MatchRecipe { map: MapRef::Skirmish, seed: 5, per_team: 1, starts: Vec::new(), fog: true, battle: false, factions: vec![directorate, FactionId::GARRISON] };
        let back: MatchRecipe = serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
        assert_eq!(back, recipe);
        let world = back.scenario().expect("builds").world;
        assert_eq!(world.factions, vec![directorate, FactionId::GARRISON]);
        let mut old = serde_json::to_value(&recipe).unwrap();
        old.as_object_mut().unwrap().remove("factions");
        let old: MatchRecipe = serde_json::from_value(old).unwrap();
        assert_eq!(old.scenario().expect("builds").world.factions, [FactionId::GARRISON; 2]);
    }

    /// Snapshots and commands cross as bytes and come back the same.
    #[test]
    fn messages_cross_unchanged() {
        let scenario = MatchRecipe { map: MapRef::Skirmish, seed: 5, per_team: 1, starts: Vec::new(), fog: true, battle: false, factions: Default::default() }.scenario().expect("builds");
        let mut world = scenario.world;
        let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), 5, Difficulty::Normal, Strategy::balanced())).collect();
        let mut commands = Vec::new();
        for _ in 0..600 {
            let mut pending = Vec::new();
            for brain in &mut brains {
                pending.extend(brain.think(&world));
            }
            commands.extend(pending.iter().cloned());
            world.advance_tick(&pending);
        }
        assert!(!commands.is_empty());
        for command in commands {
            let ToWorker::Command(back) = decode(&encode(&ToWorker::Command(command.clone()))).expect("decodes") else { panic!("a command") };
            assert_eq!(back, command);
        }
        for viewer in [None, Some(Team::Blue)] {
            let snapshot = world.snapshot_for(viewer);
            let bytes = encode(&FromWorker::Snapshot { tick_micros: 42, tick: Some(Tick { given: Vec::new(), checksum: Some(7) }), snapshot: Box::new(snapshot.clone()) });
            assert_eq!(bytes[0], 0, "the page reads a snapshot by its first byte");
            let FromWorker::Snapshot { tick_micros, tick, snapshot: back } = decode(&bytes).expect("decodes") else { panic!("a snapshot") };
            assert_eq!((tick_micros, tick.and_then(|tick| tick.checksum)), (42, Some(7)));
            assert_eq!(format!("{back:?}"), format!("{snapshot:?}"));
        }
    }

    /// The page's copy of a recording, kept from what the worker's ticks applied, is the
    /// recording the page would have made running the match itself.
    #[test]
    fn a_recording_from_the_worker_matches_one_made_on_the_page() {
        use crate::replay::{Replay, CHECKSUM_INTERVAL};
        use crate::sim::commands::PlayerCommand;
        let recipe = MatchRecipe { map: MapRef::Skirmish, seed: 4, per_team: 1, starts: Vec::new(), fog: true, battle: false, factions: Default::default() };
        let mut world = recipe.scenario().expect("builds").world;
        let header = Replay::header_for(&world, 4, MapRef::Skirmish, 1, |slot| format!("AI {}", slot + 1));
        let (mut on_page, mut from_worker) = (Replay::new(header.clone()), Replay::new(header));
        let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), 4, Difficulty::Normal, Strategy::balanced())).collect();
        for _ in 0..(CHECKSUM_INTERVAL * 3 + 7) {
            let mut given = Vec::new();
            for (player, brain) in brains.iter_mut().enumerate() {
                given.extend(brain.think(&world).into_iter().map(|command| PlayerCommand { player: PlayerId(player as u8), command }));
            }
            let bare: Vec<SimCommand> = given.iter().map(|given| given.command.clone()).collect();
            world.advance_tick(&bare);
            on_page.record(world.current_tick - 1, &given);
            on_page.after_tick(&world);
            // As the worker sends it, and the page reads it back.
            let checksum = world.current_tick.is_multiple_of(CHECKSUM_INTERVAL).then(|| world.compute_checksum());
            let sent: Tick = decode(&encode(&Tick { given, checksum })).expect("decodes");
            from_worker.record(world.current_tick - 1, &sent.given);
            from_worker.after_tick_at(world.current_tick, sent.checksum, world.match_result);
        }
        assert_eq!(on_page.to_bytes(), from_worker.to_bytes());
    }

    #[test]
    fn sources_cross_with_their_strategy() {
        let strategy = Strategy::named("turtle").expect("turtle");
        let ais = [AiSeat { difficulty: Difficulty::Easy, strategy }, AiSeat { difficulty: Difficulty::Hard, strategy: Strategy::balanced() }];
        let source = CommandSource::PlayerVsAi { seed: 9, seats: Seats::new(PlayerId(1), &ais).expect("two seats") };
        let back = SourceRecipe::of(source).expect("not a replay").source().expect("known strategy");
        let CommandSource::PlayerVsAi { seed, seats } = back else { panic!("player vs AI") };
        assert_eq!((seed, seats.human(), &seats.ais()[..2]), (9, PlayerId(1), &ais[..]));
        assert!(SourceRecipe::PlayerVsAi { seed: 1, human: PlayerId(0), ais: vec![(Difficulty::Normal, "nonsense".into())] }.source().is_none());
    }
}
