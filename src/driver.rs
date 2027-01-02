//! Runs the simulation on its own thread, so that a slow tick cannot stall a frame. In the
//! browser, where threads need headers a static host cannot send, it runs in a Web Worker, or on the
//! page's own thread, a tick at a time as frames ask for snapshots. All have the same interface.
//! This is presentation code: it paces with wall-clock time, but ticks and their
//! commands are the only way anything reaches the simulation.
#![allow(clippy::disallowed_types)]

use std::sync::Arc;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    sync::mpsc::{self, Receiver, Sender},
    sync::Mutex,
    thread::{self, JoinHandle},
};

use web_time::Instant;

use crate::ai::{ai_commands, AiBrain, Difficulty};
use crate::ai_strategy::Strategy;
use crate::campaign::Director;
use crate::net::OnlineMatch;
use crate::replay::{Replay, Timeline};
use crate::save::{Moment, SaveError};
use crate::seats::{AiSeat, Seats};
use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::components::PlayerId;
use crate::sim::components::Team;
use crate::sim::scenario::{advance_scripted, Scenario};
use crate::sim::world::{SimSnapshot, SimWorld};

pub const TICK_DURATION: Duration = Duration::from_millis(100);

/// The fastest a watched match can play, in ticks per tick of real time.
pub const MAX_SPEED: u32 = 16;

/// Copies of a replay's world its timeline keeps for seeking (`replay::Timeline`): fewer in
/// the browser, where memory is tighter. A copy of a large team match takes about 11 MB.
#[cfg(not(target_arch = "wasm32"))]
const TIMELINE_COPIES: usize = 20;
#[cfg(target_arch = "wasm32")]
const TIMELINE_COPIES: usize = 10;

/// Ticks a seek plays between looks for a newer seek and the stop signal.
#[cfg(not(target_arch = "wasm32"))]
const SEEK_CHUNK: u32 = 20;

/// How often a long seek shows where it has got to.
#[cfg(not(target_arch = "wasm32"))]
const SEEK_VIEW_INTERVAL: Duration = Duration::from_millis(250);

/// No seek asked for.
#[cfg(not(target_arch = "wasm32"))]
const NO_SEEK: u32 = u32::MAX;

/// A viewer as one number, for sharing between threads: 0 for everything, 1 Blue, 2 Red.
#[cfg(not(target_arch = "wasm32"))]
const fn viewer_code(viewer: Option<Team>) -> u8 {
    match viewer {
        None => 0,
        Some(Team::Blue) => 1,
        Some(Team::Red) => 2,
    }
}

#[cfg(not(target_arch = "wasm32"))]
const fn viewer_from_code(code: u8) -> Option<Team> {
    match code {
        1 => Some(Team::Blue),
        2 => Some(Team::Red),
        _ => None,
    }
}

/// How long a tick lasts at a speed.
fn tick_interval(speed: u32) -> Duration {
    TICK_DURATION / speed.clamp(1, MAX_SPEED)
}

/// Where commands come from.
#[derive(Copy, Clone, Debug)]
pub enum CommandSource {
    /// Player input, sent through `SimDriver::send`.
    Player,
    /// `scenario::advance_scripted`, stopping after a fixed number of ticks.
    Script { seed: u64, ticks: u32 },
    /// The player commands the units of one seat through `SimDriver::send`, and an AI those of
    /// each other, allies and enemies alike.
    PlayerVsAi { seed: u64, seats: Seats },
    /// Two scripted opponents, stopping after a fixed number of ticks or at the end of the match.
    /// The same match the soak plays for the seed, so watching one replays it.
    AiVsAi { seed: u64, ticks: u32 },
    /// A saved match, played back to where its recording ends.
    Replay(&'static Replay),
    /// The player commands Blue through `SimDriver::send`, against the script of the campaign
    /// level at this position in `sim::campaign::all()` (`campaign::Director`). Its world must be
    /// that level's.
    Campaign(usize),
}

/// Extra settings for `SimDriver::start_with`.
#[derive(Copy, Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DriverOptions {
    /// Whose fog of war snapshots respect. `None` shows everything.
    pub viewer: Option<Team>,
    /// Ticks to run back to back before pacing starts, to reach a later point in a match.
    pub fast_forward_ticks: u32,
    /// Starts with the clock stopped, after any fast-forward.
    pub start_paused: bool,
    /// Keeps the last snapshot coming once the command source is done, instead of ending, so
    /// that a watcher can still look it over from either side. Test runs end, so they report.
    pub linger: bool,
}

/// How a match starts beyond its settings.
#[derive(Clone, Debug, Default)]
pub struct Start {
    /// The recording to add each tick's commands to: an empty one, or for a saved match, the one
    /// kept with it.
    pub recording: Option<Replay>,
    /// A saved match to go on with (`save::to_bytes`), instead of starting at the beginning.
    /// Check it first (`check_saved`).
    pub saved: Option<Arc<[u8]>>,
}

impl From<Option<Replay>> for Start {
    fn from(recording: Option<Replay>) -> Self {
        Self { recording, saved: None }
    }
}

/// A match under way, saved (`SimDriver::request_save`).
#[derive(Clone, Debug)]
pub struct Saved {
    /// The ticks played.
    pub tick: u32,
    /// `save::to_bytes`, or why it could not be saved.
    pub bytes: Result<Vec<u8>, String>,
    /// The recording up to there, if there is one.
    pub recording: Option<Replay>,
}

/// The match as it begins: at the settings' start, or where it was saved. Also the opening
/// commands, for the first tick.
fn begin(scenario: Scenario, source: CommandSource, saved: Option<&[u8]>) -> Result<(Moment, Vec<SimCommand>), SaveError> {
    let Scenario { world, opening_commands } = scenario;
    let brains = brains_for(&world, source);
    let director = director_for(&world, source);
    let start = Moment { world, brains, director, pending: Vec::new() };
    Ok(match saved {
        Some(bytes) => (Moment::from_bytes(bytes, &start)?, opening_commands),
        None => (start, opening_commands),
    })
}

/// Whether a saved match opens, with the settings that made it: the reason if it does not.
pub fn check_saved(scenario: Scenario, source: CommandSource, saved: &[u8]) -> Result<(), SaveError> {
    begin(scenario, source, Some(saved)).map(|_| ())
}

/// The simulation's state when its thread ended.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DriverResult {
    pub tick: u32,
    pub checksum: u64,
}

#[cfg(not(target_arch = "wasm32"))]
pub struct SimDriver {
    commands: Sender<SimCommand>,
    snapshots: Receiver<Arc<SimSnapshot>>,
    tick_micros: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    controls: Arc<Controls>,
    recording: Arc<Mutex<Option<Replay>>>,
    saved: Receiver<Saved>,
    online: bool,
    thread: Option<JoinHandle<DriverResult>>,
}

/// What a watcher can change while a match runs: whose sight snapshots show, and how fast
/// ticks come. Neither reaches the simulation, so neither changes how the match plays out.
#[cfg(not(target_arch = "wasm32"))]
struct Controls {
    viewer: std::sync::atomic::AtomicU8,
    speed: AtomicU32,
    /// A tick of a replay to go to, or `NO_SEEK`.
    seek_target: AtomicU32,
    /// Whether a seek is asked for or under way.
    seeking: AtomicBool,
    /// Whether a save is asked for.
    save_wanted: AtomicBool,
    /// Whether the latest of an online match being watched is asked for.
    catch_up_wanted: AtomicBool,
}

#[cfg(not(target_arch = "wasm32"))]
impl SimDriver {
    /// Starts the simulation. `paced` runs at 10 Hz; otherwise ticks run back to back.
    pub fn start(scenario: Scenario, source: CommandSource, paced: bool) -> Self {
        Self::start_with(scenario, source, paced, DriverOptions::default())
    }

    pub fn start_with(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions) -> Self {
        Self::start_recorded(scenario, source, paced, options, Start::default())
    }

    /// `start_with`, adding every command applied to a recording, when there is one
    /// (`SimDriver::replay`), and going on with a saved match, when there is one.
    pub fn start_recorded(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, start: impl Into<Start>) -> Self {
        let Start { recording, saved } = start.into();
        let recording = Arc::new(Mutex::new(recording));
        let (saved_sender, saved_receiver) = mpsc::channel();
        let thread_recording = Arc::clone(&recording);
        let (command_sender, command_receiver) = mpsc::channel();
        let (snapshot_sender, snapshot_receiver) = mpsc::channel();
        let tick_micros = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_micros = Arc::clone(&tick_micros);
        let thread_stop = Arc::clone(&stop);
        let paused = Arc::new(AtomicBool::new(options.start_paused));
        let thread_paused = Arc::clone(&paused);
        let controls = Arc::new(Controls { viewer: std::sync::atomic::AtomicU8::new(viewer_code(options.viewer)), speed: AtomicU32::new(1), seek_target: AtomicU32::new(NO_SEEK), seeking: AtomicBool::new(false), save_wanted: AtomicBool::new(false), catch_up_wanted: AtomicBool::new(false) });
        let thread_controls = Arc::clone(&controls);
        let thread = thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                run(scenario, source, paced, options, saved.as_deref(), &command_receiver, &snapshot_sender, &saved_sender, &thread_micros, &thread_stop, &thread_paused, &thread_controls, &thread_recording)
            })
            .expect("simulation thread starts");
        Self {
            commands: command_sender,
            snapshots: snapshot_receiver,
            tick_micros,
            stop,
            paused,
            controls,
            recording,
            saved: saved_receiver,
            online: false,
            thread: Some(thread),
        }
    }

    /// Starts an online match: ticks run as their turns arrive from the relay, not on a clock,
    /// and commands sent go to the relay, coming back as part of a turn. Pausing, speed and
    /// seeking do nothing online, but for someone who only watches, who can pause and set the speed.
    pub fn start_online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>) -> Self {
        let (command_sender, command_receiver) = mpsc::channel();
        let (snapshot_sender, snapshot_receiver) = mpsc::channel();
        let tick_micros = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (thread_micros, thread_stop) = (Arc::clone(&tick_micros), Arc::clone(&stop));
        let controls = Arc::new(Controls { viewer: std::sync::atomic::AtomicU8::new(viewer_code(viewer)), speed: AtomicU32::new(1), seek_target: AtomicU32::new(NO_SEEK), seeking: AtomicBool::new(false), save_wanted: AtomicBool::new(false), catch_up_wanted: AtomicBool::new(false) });
        let thread_controls = Arc::clone(&controls);
        let paused = Arc::new(AtomicBool::new(false));
        let thread_paused = Arc::clone(&paused);
        let thread = thread::Builder::new()
            .name("simulation".into())
            .spawn(move || run_online(scenario, online, &command_receiver, &snapshot_sender, &thread_micros, &thread_stop, &thread_paused, &thread_controls))
            .expect("simulation thread starts");
        Self {
            commands: command_sender,
            snapshots: snapshot_receiver,
            tick_micros,
            stop,
            paused,
            controls,
            recording: Arc::new(Mutex::new(None)),
            // Nothing sends one: an online match is not this machine's to save.
            saved: mpsc::channel().1,
            online: true,
            thread: Some(thread),
        }
    }

    /// The match so far, as a replay, if it is being recorded.
    pub fn replay(&self) -> Option<Replay> {
        self.recording.lock().expect("the simulation thread does not panic holding it").clone()
    }

    /// Asks for the match to be saved as it stands before its next tick, or now while paused.
    /// `take_saved` gives it once it is ready. An online match or a replay never answers.
    pub fn request_save(&self) {
        self.controls.save_wanted.store(true, Ordering::Relaxed);
    }

    pub fn take_saved(&self) -> Option<Saved> {
        self.saved.try_recv().ok()
    }

    pub fn send(&self, command: SimCommand) {
        // The thread only ends on shutdown, when a late command no longer matters.
        let _ = self.commands.send(command);
    }

    pub fn try_snapshot(&self) -> Option<Arc<SimSnapshot>> {
        self.snapshots.try_recv().ok()
    }

    /// Stops or restarts the clock. While paused no tick runs, and commands sent meanwhile wait
    /// in order for the next tick, so the player can still give orders. With one human player,
    /// the pause is theirs alone; in multiplayer it will have to be a command every peer applies.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Changes whose sight the snapshots show, from the next one on, even while paused.
    pub fn set_viewer(&self, viewer: Option<Team>) {
        self.controls.viewer.store(viewer_code(viewer), Ordering::Relaxed);
    }

    pub fn viewer(&self) -> Option<Team> {
        viewer_from_code(self.controls.viewer.load(Ordering::Relaxed))
    }

    /// Sets how many ticks run for each tick of real time, from 1 to `MAX_SPEED`.
    pub fn set_speed(&self, speed: u32) {
        self.controls.speed.store(speed.clamp(1, MAX_SPEED), Ordering::Relaxed);
    }

    pub fn speed(&self) -> u32 {
        self.controls.speed.load(Ordering::Relaxed)
    }

    /// Goes to a tick of a replay, before or after the one shown, as fast as it can, keeping
    /// the clock paused or running as it is. A newer seek replaces one under way. Only a
    /// replay seeks; for any other source this does nothing.
    pub fn seek(&self, tick: u32) {
        self.controls.seeking.store(true, Ordering::Relaxed);
        self.controls.seek_target.store(tick.min(NO_SEEK - 1), Ordering::Relaxed);
    }

    /// Goes to the latest there is of an online match being watched, as fast as it can.
    pub fn catch_up(&self) {
        self.controls.catch_up_wanted.store(true, Ordering::Relaxed);
    }

    /// Whether a seek is under way.
    pub fn seeking(&self) -> bool {
        self.controls.seeking.load(Ordering::Relaxed)
    }

    pub fn last_tick_micros(&self) -> u32 {
        self.tick_micros.load(Ordering::Relaxed)
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Leaves an online match for good, before the program ends: waits a moment for the goodbye
    /// to go out, without which the others would wait a minute for this player to come back.
    pub fn leave(&self) {
        if !self.online {
            return;
        }
        self.stop.store(true, Ordering::Relaxed);
        let started = Instant::now();
        while !self.is_finished() && started.elapsed() < Duration::from_secs(1) {
            thread::sleep(Duration::from_millis(5));
        }
        // The socket's own thread sends it on.
        thread::sleep(Duration::from_millis(50));
    }

    /// Stops the simulation and returns its final state.
    pub fn finish(mut self) -> DriverResult {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().expect("finish is only called once").join().expect("simulation thread did not panic")
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SimDriver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn run(
    scenario: Scenario,
    source: CommandSource,
    paced: bool,
    options: DriverOptions,
    saved: Option<&[u8]>,
    commands: &Receiver<SimCommand>,
    snapshots: &Sender<Arc<SimSnapshot>>,
    saves: &Sender<Saved>,
    tick_micros: &AtomicU32,
    stop: &AtomicBool,
    paused: &AtomicBool,
    controls: &Controls,
    recording: &Mutex<Option<Replay>>,
) -> DriverResult {
    let (moment, opening_commands) = begin(scenario, source, saved).expect("a saved match is checked before it starts");
    let Moment { mut world, mut brains, mut director, mut pending } = moment;
    let mut timeline = match source {
        CommandSource::Replay(replay) => Some(Timeline::new(replay, &world, TIMELINE_COPIES)),
        _ => None,
    };
    for _ in 0..options.fast_forward_ticks {
        if world.match_result.is_some() {
            break;
        }
        pending.extend(commands.try_iter());
        let given = step(&mut world, source, &opening_commands, std::mem::take(&mut pending), &mut brains, &mut director);
        record(&mut recording.lock().expect("only this thread writes it"), &world, &given);
        if let Some(timeline) = &mut timeline {
            timeline.note(&world);
        }
    }
    let mut viewer = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
    let _ = snapshots.send(snapshot_of(&world, source, viewer, director.as_ref(), timeline.as_ref()));
    let mut next_tick = Instant::now();
    // The tick a seek is playing to, and when it last showed where it had got to.
    let mut seek_to: Option<u32> = None;
    let mut seek_shown = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if timeline.is_none() && controls.save_wanted.swap(false, Ordering::Relaxed) {
            // Orders given while paused wait for the next tick, and are saved waiting.
            pending.extend(commands.try_iter());
            let bytes = crate::save::to_bytes(&world, &brains, director.as_ref(), &pending);
            let recording = recording.lock().expect("only this thread writes it").clone();
            let _ = saves.send(Saved { tick: world.current_tick, bytes, recording });
        }
        let wanted = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
        if let Some(timeline) = &mut timeline {
            let asked = controls.seek_target.swap(NO_SEEK, Ordering::Relaxed);
            if asked != NO_SEEK {
                seek_to = Some(timeline.begin_seek(&mut world, asked));
            }
            if let Some(target) = seek_to {
                let arrived = timeline.advance_towards(&mut world, target, SEEK_CHUNK);
                if arrived || seek_shown.elapsed() >= SEEK_VIEW_INTERVAL {
                    viewer = wanted;
                    if snapshots.send(snapshot_of(&world, source, viewer, director.as_ref(), Some(timeline))).is_err() {
                        break;
                    }
                    seek_shown = Instant::now();
                }
                if arrived {
                    seek_to = None;
                    if controls.seek_target.load(Ordering::Relaxed) == NO_SEEK {
                        controls.seeking.store(false, Ordering::Relaxed);
                    }
                    next_tick = Instant::now();
                }
                continue;
            }
        }
        if paused.load(Ordering::Relaxed) || source_done(&world, source) {
            // Nothing changes, so no snapshot is sent and the last one stays on screen, unless
            // the watcher asks for another side's view of it.
            if wanted != viewer {
                viewer = wanted;
                if snapshots.send(snapshot_of(&world, source, viewer, director.as_ref(), timeline.as_ref())).is_err() {
                    break;
                }
            }
            if source_done(&world, source) && !paused.load(Ordering::Relaxed) && !options.linger {
                break;
            }
            thread::sleep(TICK_DURATION / 10);
            next_tick = Instant::now();
            continue;
        }
        viewer = wanted;
        let started = Instant::now();
        // A finished match stays on screen until the player leaves it.
        if world.match_result.is_none() {
            pending.extend(commands.try_iter());
            let given = step(&mut world, source, &opening_commands, std::mem::take(&mut pending), &mut brains, &mut director);
            record(&mut recording.lock().expect("only this thread writes it"), &world, &given);
            if let Some(timeline) = &mut timeline {
                timeline.note(&world);
            }
        }
        tick_micros.store(started.elapsed().as_micros() as u32, Ordering::Relaxed);
        if snapshots.send(snapshot_of(&world, source, viewer, director.as_ref(), timeline.as_ref())).is_err() {
            break;
        }
        if paced {
            next_tick += tick_interval(controls.speed.load(Ordering::Relaxed));
            let now = Instant::now();
            if next_tick > now {
                thread::sleep(next_tick - now);
            } else {
                // Fell behind: run slower instead of bursting to catch up.
                next_tick = now;
            }
        }
    }
    DriverResult { tick: world.current_tick, checksum: world.compute_checksum() }
}

/// The most ticks run back to back before a snapshot goes out, when catching up on turns.
const CATCH_UP_TICKS: u32 = 50;

/// With no more turns than this to run, each gets a snapshot of its own, and a few that came in a
/// bunch still play out evenly (`playback`).
const FEW_TICKS: u32 = 3;

/// How long the page's simulation of an online match may work at a time while its tab is hidden:
/// the browser may wake it only now and then, and draws nothing.
#[cfg(target_arch = "wasm32")]
const HIDDEN_BUDGET: Duration = Duration::from_millis(500);

/// The same in a worker, catching up: how long between looks at what else has come in, and
/// between the pictures of how far it has got.
#[cfg(target_arch = "wasm32")]
const WORKER_BUDGET: Duration = Duration::from_millis(50);

/// How many of the turns waiting to run to run now. One at a time keeps pace with the relay;
/// with more than a couple waiting, this machine has fallen behind (or is catching up from the
/// start), and runs more to close the gap.
fn ticks_to_run(backlog: u32) -> u32 {
    match backlog {
        0 => 0,
        1 | 2 => 1,
        _ => (backlog - 1).min(CATCH_UP_TICKS),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn run_online(
    scenario: Scenario,
    mut online: OnlineMatch,
    commands: &Receiver<SimCommand>,
    snapshots: &Sender<Arc<SimSnapshot>>,
    tick_micros: &AtomicU32,
    stop: &AtomicBool,
    paused: &AtomicBool,
    controls: &Controls,
) -> DriverResult {
    let Scenario { mut world, opening_commands } = scenario;
    let mut viewer = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
    let _ = snapshots.send(Arc::new(online.view(&world, viewer)));
    while !stop.load(Ordering::Relaxed) {
        online.send(commands.try_iter().collect());
        online.poll(&world);
        let mut ran = false;
        if let Some(checked) = online.go_back() {
            world = checked;
            ran = true;
        }
        let wanted = viewer_from_code(controls.viewer.load(Ordering::Relaxed));
        if controls.catch_up_wanted.swap(false, Ordering::Relaxed) {
            online.catch_up();
        }
        let watched = online.watched_ticks(&world, paused.load(Ordering::Relaxed), controls.speed.load(Ordering::Relaxed));
        let ticks = watched.unwrap_or_else(|| ticks_to_run(online.backlog(world.current_tick)));
        for left in (0..ticks).rev() {
            let Some(tick_commands) = online.next_tick(&world, &opening_commands) else { break };
            let started = Instant::now();
            world.advance_tick(&tick_commands);
            tick_micros.store(started.elapsed().as_micros() as u32, Ordering::Relaxed);
            online.ran(&world);
            ran = true;
            if ticks <= FEW_TICKS && left > 0 && snapshots.send(Arc::new(online.view(&world, viewer))).is_err() {
                break;
            }
        }
        if ran || wanted != viewer {
            viewer = wanted;
            if snapshots.send(Arc::new(online.view(&world, viewer))).is_err() {
                break;
            }
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
    online.leave();
    online.poll(&world);
    DriverResult { tick: world.current_tick, checksum: world.compute_checksum() }
}

/// Advances one tick from the command source, with the player's commands since the last tick,
/// and returns the commands applied, each with its player. Everything that reaches the
/// simulation goes through here.
fn step(world: &mut SimWorld, source: CommandSource, opening: &[SimCommand], commands: Vec<SimCommand>, brains: &mut [AiBrain], director: &mut Option<Director>) -> Vec<PlayerCommand> {
    let player = seat_of(source);
    let human = |commands: Vec<SimCommand>| commands.into_iter().map(|command| PlayerCommand { player, command });
    let given: Vec<PlayerCommand> = match source {
        CommandSource::Player => {
            let mut pending = if world.current_tick == 0 { opening.to_vec() } else { Vec::new() };
            pending.extend(commands);
            human(pending).collect()
        }
        CommandSource::Script { seed, .. } => {
            advance_scripted(world, opening, seed);
            return Vec::new();
        }
        CommandSource::PlayerVsAi { .. } => {
            let mut pending: Vec<PlayerCommand> = human(commands).collect();
            // Every player has a brain, and the person's stays idle.
            let (before, rest) = brains.split_at_mut(player.index().min(brains.len()));
            pending.extend(ai_commands(world, before));
            pending.extend(ai_commands(world, rest.get_mut(1..).unwrap_or_default()));
            pending
        }
        // The same commands, in the same order, as `ai::advance_ai_vs_ai`.
        CommandSource::AiVsAi { .. } => ai_commands(world, brains),
        CommandSource::Replay(replay) => replay.commands_at(world.current_tick).to_vec(),
        // The level's script plays the enemy, its first player.
        CommandSource::Campaign(_) => {
            let mut pending: Vec<PlayerCommand> = human(commands).collect();
            if let Some(director) = director.as_mut() {
                let enemy = world.first_player(crate::sim::components::Team::Red);
                pending.extend(director.think(world).into_iter().map(|command| PlayerCommand { player: enemy, command }));
            }
            pending
        }
    };
    let bare: Vec<SimCommand> = given.iter().map(|given| given.command.clone()).collect();
    world.advance_tick(&bare);
    if let Some(director) = director.as_mut() {
        director.update(world);
    }
    given
}

/// The player the person at this machine is, where there is one: the first, unless they took
/// another seat.
const fn seat_of(source: CommandSource) -> PlayerId {
    match source {
        CommandSource::PlayerVsAi { seats, .. } => seats.human(),
        _ => PlayerId(0),
    }
}

/// The campaign level's script, for a campaign source. A replay of a level plays back the
/// script's commands from its recording, and shows no objectives: a seek back in time would
/// leave them where they had got to.
fn director_for(world: &SimWorld, source: CommandSource) -> Option<Director> {
    match source {
        CommandSource::Campaign(level) => Some(Director::new(level, world)),
        _ => None,
    }
}

/// What the viewer sees of the world, their own seat's economy and units on their own team, with how the campaign level stands, if it is one, and
/// whether a replay still plays out as it was recorded.
fn snapshot_of(world: &SimWorld, source: CommandSource, viewer: Option<Team>, director: Option<&Director>, timeline: Option<&Timeline>) -> Arc<SimSnapshot> {
    let player = seat_of(source);
    let own = viewer.is_some() && world.players.get(player.index()).copied() == viewer;
    let mut snapshot = if own { world.snapshot_for_player(player) } else { world.snapshot_for(viewer) };
    snapshot.campaign = director.map(Director::status);
    snapshot.replay_parted = timeline.and_then(Timeline::parted);
    Arc::new(snapshot)
}

/// Adds a tick's commands to the recording, if there is one. Call after the tick.
fn record(recording: &mut Option<Replay>, world: &SimWorld, given: &[PlayerCommand]) {
    if let Some(replay) = recording {
        replay.record(world.current_tick - 1, given);
        replay.after_tick(world);
    }
}

/// An AI for each player, for sources that have them.
fn brains_for(world: &SimWorld, source: CommandSource) -> Vec<AiBrain> {
    let (seed, seats) = match source {
        CommandSource::PlayerVsAi { seed, seats } => (seed, seats),
        CommandSource::AiVsAi { seed, .. } => (seed, Seats::against(AiSeat { difficulty: Difficulty::Normal, strategy: Strategy::balanced() })),
        CommandSource::Player | CommandSource::Script { .. } | CommandSource::Replay(_) | CommandSource::Campaign(_) => return Vec::new(),
    };
    (0..world.players.len())
        .map(|player| {
            let player = PlayerId(player as u8);
            let AiSeat { difficulty, strategy } = seats.ai(player);
            let brain = AiBrain::for_player(world, player, seed, difficulty, strategy);
            let beside = matches!(source, CommandSource::PlayerVsAi { .. }) && world.players.get(seats.human().index()) == Some(&world.players[player.index()]);
            if beside { brain.beside_a_person(difficulty) } else { brain }
        })
        .collect()
}

/// Whether a source with a set length has run its course.
fn source_done(world: &SimWorld, source: CommandSource) -> bool {
    match source {
        CommandSource::Script { ticks, .. } | CommandSource::AiVsAi { ticks, .. } => world.current_tick >= ticks || world.match_result.is_some(),
        CommandSource::Replay(replay) => world.current_tick >= replay.end.tick || world.match_result.is_some(),
        CommandSource::Player | CommandSource::PlayerVsAi { .. } | CommandSource::Campaign(_) => false,
    }
}

/// The browser's driver: the simulation runs in a Web Worker where the page can start one
/// (`sim_worker`), and otherwise on the page's own thread, a tick at a time when one is due,
/// whenever a frame asks for the latest snapshot.
#[cfg(target_arch = "wasm32")]
pub struct SimDriver {
    mode: std::rc::Rc<std::cell::RefCell<Mode>>,
    /// Keeps an online match going while the tab is hidden, when no frames do, if it is the page's.
    in_background: Option<crate::net::ticker::Ticker>,
}

#[cfg(target_arch = "wasm32")]
fn shared(mode: Mode) -> std::rc::Rc<std::cell::RefCell<Mode>> {
    std::rc::Rc::new(std::cell::RefCell::new(mode))
}

/// How often an online match runs while its tab is hidden, in milliseconds.
#[cfg(target_arch = "wasm32")]
const HIDDEN_EVERY_MS: i32 = 250;

/// Runs an online match on the page while its tab is hidden. The browser stops the frames then, and without
/// them this player's game would stand still and hold up everyone's, though all they did was look
/// at another tab.
#[cfg(target_arch = "wasm32")]
fn run_while_hidden(mode: &std::rc::Rc<std::cell::RefCell<Mode>>) -> Option<crate::net::ticker::Ticker> {
    let document = web_sys::window()?.document()?;
    let mode = std::rc::Rc::downgrade(mode);
    Some(crate::net::ticker::Ticker::start(HIDDEN_EVERY_MS, move || {
        let Some(mode) = mode.upgrade().filter(|_| document.hidden()) else { return };
        match &mut *mode.borrow_mut() {
            Mode::Inline(state) => state.advance_as(true),
            // It goes on by itself, and this only passes on what was said just before.
            Mode::Worker(remote) => remote.worker.tend_connection(),
        };
    }))
}

#[cfg(target_arch = "wasm32")]
enum Mode {
    Inline(Box<Inline>),
    /// In a worker, with what it takes to start the match again on the page should it fail.
    Worker(Box<Remote>),
}

/// A match in a worker, as the page sees it.
#[cfg(target_arch = "wasm32")]
struct Remote {
    worker: crate::sim_worker::Remote,
    /// The page's copy of the recording, from what each tick in the worker applied.
    recording: Option<Replay>,
    again: Again,
}

/// What it takes to start a worker's match again on the page.
#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
enum Again {
    Local(Box<Local>),
    /// `sim_worker::Remote` keeps it.
    Online,
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
struct Local {
    recipe: crate::sim_worker::MatchRecipe,
    source: CommandSource,
    paced: bool,
    options: DriverOptions,
    start: Start,
}

/// The page's own simulation, or the worker's, which runs the same one.
#[cfg(target_arch = "wasm32")]
pub(crate) struct Inline {
    world: SimWorld,
    source: CommandSource,
    opening: Vec<SimCommand>,
    brains: Vec<AiBrain>,
    director: Option<Director>,
    viewer: Option<Team>,
    pub(crate) speed: u32,
    linger: bool,
    paced: bool,
    pub(crate) paused: bool,
    pub(crate) finished: bool,
    pub(crate) pending: Vec<SimCommand>,
    pub(crate) snapshots: std::collections::VecDeque<Arc<SimSnapshot>>,
    /// In the worker, what each tick behind `snapshots` applied, one for each snapshot.
    pub(crate) ticks: Option<std::collections::VecDeque<Option<crate::sim_worker::Tick>>>,
    next_tick: Instant,
    pub(crate) tick_micros: u32,
    recording: Option<Replay>,
    /// The match saved, once asked for.
    saved: Option<Saved>,
    /// A replay's copies for seeking, and the seek asked for and the one under way.
    timeline: Option<Timeline>,
    seek_asked: Option<u32>,
    seek_to: Option<u32>,
    /// An online match's connection, which then decides when ticks run.
    pub(crate) online: Option<OnlineMatch>,
}

#[cfg(target_arch = "wasm32")]
impl SimDriver {
    /// Starts the simulation on the page. `paced` runs at 10 Hz; otherwise each frame runs a tick.
    pub fn start(scenario: Scenario, source: CommandSource, paced: bool) -> Self {
        Self::start_with(scenario, source, paced, DriverOptions::default())
    }

    pub fn start_with(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions) -> Self {
        Self::start_recorded(scenario, source, paced, options, Start::default())
    }

    /// `start_with`, adding every command applied to a recording, when there is one
    /// (`SimDriver::replay`), and going on with a saved match, when there is one.
    pub fn start_recorded(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, start: impl Into<Start>) -> Self {
        let inline = Inline::new(scenario, source, paced, options, start.into(), false).expect("a saved match is checked before it starts");
        Self { mode: shared(Mode::Inline(Box::new(inline))), in_background: None }
    }

    /// Starts an online match: ticks run as their turns arrive from the relay, and commands sent
    /// go to the relay. Pausing and speed do nothing online. It runs in a worker (`sim_worker`), or
    /// on the page where that is not `wanted` or cannot be.
    pub fn start_online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>, wanted: bool) -> Self {
        let handed = if wanted { crate::sim_worker::Remote::start_online(online, &scenario, viewer) } else { Err(Box::new(online)) };
        let mode = shared(match handed {
            Ok(worker) => Mode::Worker(Box::new(Remote { worker, recording: None, again: Again::Online })),
            Err(online) => Mode::Inline(Box::new(Inline::online(scenario, *online, viewer))),
        });
        let in_background = run_while_hidden(&mode);
        Self { mode, in_background }
    }

    /// `start_recorded`, with the simulation in a Web Worker, built there again from `recipe`,
    /// which must be what built `scenario`. On the page where no worker can start or run it,
    /// and for a replay, which seeks on the page.
    pub fn start_in_worker(recipe: crate::sim_worker::MatchRecipe, scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, start: Start) -> Self {
        match crate::sim_worker::Remote::start(recipe.clone(), &scenario, source, paced, options, start.saved.as_deref()) {
            Some(worker) => {
                let recording = start.recording.clone();
                Self { mode: shared(Mode::Worker(Box::new(Remote { worker, recording, again: Again::Local(Box::new(Local { recipe, source, paced, options, start })) }))), in_background: None }
            }
            None => {
                if !matches!(source, CommandSource::Replay(_)) {
                    log::warn!("no worker for the simulation: it runs on the page");
                }
                Self::start_recorded(scenario, source, paced, options, start)
            }
        }
    }

    /// Whether the simulation runs in a worker.
    pub fn in_worker(&self) -> bool {
        matches!(*self.mode.borrow(), Mode::Worker(..))
    }

    /// Where the worker has failed, the match starts again on the page. An online match that had
    /// begun is over instead, until the page loads again.
    fn fall_back(&self) {
        let mode = self.mode.borrow();
        let Mode::Worker(remote) = &*mode else {
            return;
        };
        let Some(why) = remote.worker.take_failure() else {
            return;
        };
        log::warn!("the simulation's worker failed ({why})");
        crate::crash::tell("worker", &why, "", remote.worker.last_tick());
        let (speed, viewer) = (remote.worker.speed(), remote.worker.viewer());
        let Again::Local(local) = remote.again.clone() else {
            let back = remote.worker.take_online_back();
            drop(mode);
            match back.map(|online| online.and_then(|online| Ok((online.scenario()?, online)))) {
                Some(Ok((scenario, online))) => *self.mode.borrow_mut() = Mode::Inline(Box::new(Inline::online(scenario, online, viewer))),
                Some(Err(why)) => log::error!("the match cannot be built again: {why}"),
                None => {}
            }
            return;
        };
        let Local { recipe, source, paced, options, start } = *local;
        // As the player has it now: a match held only for its opening would otherwise stay held.
        let options = DriverOptions { start_paused: remote.worker.is_paused(), viewer, ..options };
        let built = recipe.scenario();
        drop(mode);
        match built.and_then(|scenario| Inline::new(scenario, source, paced, options, start, false).map_err(|error| error.to_string())) {
            Ok(mut state) => {
                state.speed = speed;
                *self.mode.borrow_mut() = Mode::Inline(Box::new(state));
            }
            Err(why) => log::error!("the match cannot be built again: {why}"),
        }
    }

    /// The match so far, as a replay, if it is being recorded.
    pub fn replay(&self) -> Option<Replay> {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.recording.clone(),
            Mode::Worker(remote) => remote.recording.clone(),
        }
    }

    /// Asks for the match to be saved as it stands between two ticks. `take_saved` gives it once
    /// it is ready. An online match or a replay never answers.
    pub fn request_save(&self) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.save(),
            Mode::Worker(remote) => remote.worker.request_save(),
        }
    }

    pub fn take_saved(&self) -> Option<Saved> {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.saved.take(),
            Mode::Worker(remote) => {
                let recording = remote.recording.as_ref();
                // The page may not have taken every tick up to there yet, or some after it.
                let (tick, bytes) = remote.worker.take_saved(recording.map_or(u32::MAX, |recording| recording.end.tick))?;
                Some(Saved { tick, bytes, recording: recording.map(|recording| recording.up_to(tick)) })
            }
        }
    }

    pub fn send(&self, command: SimCommand) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.pending.push(command),
            Mode::Worker(remote) => remote.worker.send(command),
        }
    }

    /// The oldest snapshot not yet taken: on the page, after running a tick if one is due.
    pub fn try_snapshot(&self) -> Option<Arc<SimSnapshot>> {
        self.fall_back();
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => {
                state.advance();
                state.snapshots.pop_front()
            }
            Mode::Worker(remote) => {
                let (snapshot, tick) = remote.worker.try_snapshot()?;
                if let (Some(replay), Some(tick)) = (&mut remote.recording, tick) {
                    replay.record(snapshot.tick - 1, &tick.given);
                    replay.after_tick_at(snapshot.tick, tick.checksum, snapshot.match_result);
                }
                Some(snapshot)
            }
        }
    }

    /// Stops or restarts the clock. While paused no tick runs, and commands wait for the next.
    pub fn set_paused(&self, paused: bool) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.paused = paused,
            Mode::Worker(remote) => remote.worker.set_paused(paused),
        }
    }

    pub fn is_paused(&self) -> bool {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.paused,
            Mode::Worker(remote) => remote.worker.is_paused(),
        }
    }

    /// Changes whose sight the snapshots show, at once, even while paused.
    pub fn set_viewer(&self, viewer: Option<Team>) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.set_viewer(viewer),
            Mode::Worker(remote) => remote.worker.set_viewer(viewer),
        }
    }

    pub fn viewer(&self) -> Option<Team> {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.viewer,
            Mode::Worker(remote) => remote.worker.viewer(),
        }
    }

    /// Sets how many ticks run for each tick of real time, from 1 to `MAX_SPEED`.
    pub fn set_speed(&self, speed: u32) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => state.speed = speed.clamp(1, MAX_SPEED),
            Mode::Worker(remote) => remote.worker.set_speed(speed),
        }
    }

    pub fn speed(&self) -> u32 {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.speed,
            Mode::Worker(remote) => remote.worker.speed(),
        }
    }

    /// Goes to a tick of a replay, a frame's worth of work at a time. A newer seek replaces
    /// one under way. Only a replay seeks, and a replay plays on the page.
    pub fn seek(&self, tick: u32) {
        if let Mode::Inline(state) = &mut *self.mode.borrow_mut() {
            if state.timeline.is_some() {
                state.seek_asked = Some(tick);
            }
        }
    }

    /// Goes to the latest there is of an online match being watched, as fast as it can.
    pub fn catch_up(&self) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => {
                if let Some(online) = &mut state.online {
                    online.catch_up();
                }
            }
            Mode::Worker(remote) => remote.worker.catch_up(),
        }
    }

    /// Whether a seek is under way.
    pub fn seeking(&self) -> bool {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.seek_asked.is_some() || state.seek_to.is_some(),
            Mode::Worker(_) => false,
        }
    }

    pub fn last_tick_micros(&self) -> u32 {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.tick_micros,
            Mode::Worker(remote) => remote.worker.last_tick_micros(),
        }
    }

    pub fn is_finished(&self) -> bool {
        match &*self.mode.borrow() {
            Mode::Inline(state) => state.finished,
            Mode::Worker(remote) => remote.worker.is_finished(),
        }
    }

    /// Tells the other players of an online match that this one is leaving it for good.
    pub fn leave(&self) {
        match &mut *self.mode.borrow_mut() {
            Mode::Inline(state) => {
                if let Some(online) = &mut state.online {
                    online.leave();
                }
            }
            Mode::Worker(remote) => remote.worker.leave(),
        }
    }

    /// Stops the simulation and returns its final state.
    pub fn finish(self) -> DriverResult {
        drop(self.in_background);
        // The timer holds it only while it runs, which it cannot be doing now.
        let mode = std::rc::Rc::try_unwrap(self.mode).ok().expect("nothing else holds the simulation");
        match mode.into_inner() {
            Mode::Inline(state) => state.result(),
            Mode::Worker(remote) => remote.worker.finish(),
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Inline {
    /// `report` keeps what each tick applied beside its snapshot, for the worker to send.
    pub(crate) fn new(scenario: Scenario, source: CommandSource, paced: bool, options: DriverOptions, start: Start, report: bool) -> Result<Self, SaveError> {
        let Start { mut recording, saved } = start;
        let (moment, opening_commands) = begin(scenario, source, saved.as_deref())?;
        let Moment { mut world, mut brains, mut director, mut pending } = moment;
        let mut timeline = match source {
            CommandSource::Replay(replay) => Some(Timeline::new(replay, &world, TIMELINE_COPIES)),
            _ => None,
        };
        for _ in 0..options.fast_forward_ticks {
            if world.match_result.is_some() {
                break;
            }
            let given = step(&mut world, source, &opening_commands, std::mem::take(&mut pending), &mut brains, &mut director);
            record(&mut recording, &world, &given);
            if let Some(timeline) = &mut timeline {
                timeline.note(&world);
            }
        }
        let first = snapshot_of(&world, source, options.viewer, director.as_ref(), timeline.as_ref());
        Ok(Self {
            world,
            source,
            opening: opening_commands,
            brains,
            director,
            viewer: options.viewer,
            speed: 1,
            linger: options.linger,
            paced,
            paused: options.start_paused,
            finished: false,
            pending,
            snapshots: std::collections::VecDeque::from([first]),
            ticks: report.then(|| std::collections::VecDeque::from([None])),
            next_tick: Instant::now(),
            tick_micros: 0,
            recording,
            saved: None,
            timeline,
            seek_asked: None,
            seek_to: None,
            online: None,
        })
    }

    /// An online match on the page.
    fn online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>) -> Self {
        let options = DriverOptions { viewer, ..DriverOptions::default() };
        let state = Self::new(scenario, CommandSource::Player, true, options, Start::default(), false).expect("nothing saved to open");
        Self { online: Some(online), ..state }
    }

    /// Saves the match as it stands, for `SimDriver::take_saved`.
    fn save(&mut self) {
        if self.timeline.is_none() && self.online.is_none() {
            self.saved = Some(Saved { tick: self.world.current_tick, bytes: self.saved_bytes(), recording: self.recording.clone() });
        }
    }

    /// The match as it stands, with the orders waiting for its next tick.
    pub(crate) fn saved_bytes(&self) -> Result<Vec<u8>, String> {
        crate::save::to_bytes(&self.world, &self.brains, self.director.as_ref(), &self.pending)
    }

    pub(crate) fn tick(&self) -> u32 {
        self.world.current_tick
    }

    /// Queues a snapshot of the world, with what the tick behind it applied, if it ran one.
    fn push_snapshot(&mut self, tick: Option<crate::sim_worker::Tick>) {
        self.snapshots.push_back(match &self.online {
            Some(online) => Arc::new(online.view(&self.world, self.viewer)),
            None => snapshot_of(&self.world, self.source, self.viewer, self.director.as_ref(), self.timeline.as_ref()),
        });
        if let Some(ticks) = &mut self.ticks {
            ticks.push_back(tick);
        }
    }

    /// Shows another side's sight from the next snapshot, which comes at once.
    pub(crate) fn set_viewer(&mut self, viewer: Option<Team>) {
        if self.viewer != viewer {
            self.viewer = viewer;
            self.push_snapshot(None);
        }
    }

    pub(crate) fn result(&self) -> DriverResult {
        DriverResult { tick: self.world.current_tick, checksum: self.world.compute_checksum() }
    }

    /// Milliseconds until the next tick is due: a short wait while paused or done, to hear
    /// orders and changes of view promptly.
    pub(crate) fn wait_ms(&self) -> i32 {
        // Turns run as they arrive, and this looks after the rest: those left over, the player's
        // orders, and the connection.
        if let Some(online) = &self.online {
            return if online.is_watched() { 2 } else if online.backlog(self.world.current_tick) > 0 { 0 } else { 10 };
        }
        if self.paused || self.finished || source_done(&self.world, self.source) {
            return 20;
        }
        if !self.paced {
            return 0;
        }
        // Whole milliseconds, rounded up: a timer that wakes just short of the tick comes back
        // only after the 4 ms that browsers hold repeated timers to.
        self.next_tick.saturating_duration_since(Instant::now()).as_micros().div_ceil(1_000).min(1_000) as i32
    }

    /// Runs the ticks that are due, if any: at most one a frame at normal speed, and when sped
    /// up, at most the speed's worth and no more than `FRAME_TICK_BUDGET` of work, so slow
    /// ticks slow the game instead of stalling the page to catch up.
    pub(crate) fn advance(&mut self) {
        self.advance_as(false);
    }

    /// `hidden` is for an online match in a tab that does not show.
    fn advance_as(&mut self, hidden: bool) {
        const FRAME_TICK_BUDGET: Duration = Duration::from_millis(12);
        let started = Instant::now();
        if let Some(online) = self.online.as_mut() {
            online.send(std::mem::take(&mut self.pending));
            online.poll(&self.world);
            let mut ran = false;
            if let Some(checked) = online.go_back() {
                self.world = checked;
                ran = true;
            }
            // Far behind (back from a drop, or joining a match long under way): spend more of
            // each frame catching up, still drawing now and then to show the progress.
            // In a worker, nothing waits for a frame.
            let budget = if hidden { HIDDEN_BUDGET } else if self.ticks.is_some() { WORKER_BUDGET } else if online.backlog(self.world.current_tick) > 100 { FRAME_TICK_BUDGET * 4 } else { FRAME_TICK_BUDGET };
            let watched = online.watched_ticks(&self.world, self.paused, self.speed);
            let ticks = watched.unwrap_or_else(|| ticks_to_run(online.backlog(self.world.current_tick)));
            for left in (0..ticks).rev() {
                let Some(commands) = online.next_tick(&self.world, &self.opening) else { break };
                let tick_started = Instant::now();
                self.world.advance_tick(&commands);
                self.tick_micros = tick_started.elapsed().as_micros() as u32;
                online.ran(&self.world);
                ran = true;
                if started.elapsed() > budget {
                    break;
                }
                if ticks <= FEW_TICKS && left > 0 && !hidden {
                    self.snapshots.push_back(Arc::new(online.view(&self.world, self.viewer)));
                }
            }
            if hidden && ran {
                // Nobody takes them: only how things stand now matters when the tab shows again.
                self.snapshots.clear();
            }
            if ran {
                self.snapshots.push_back(Arc::new(online.view(&self.world, self.viewer)));
            }
            return;
        }
        if let Some(timeline) = &mut self.timeline {
            if let Some(asked) = self.seek_asked.take() {
                self.seek_to = Some(timeline.begin_seek(&mut self.world, asked));
            }
            if let Some(target) = self.seek_to {
                let mut arrived = false;
                while !arrived && started.elapsed() < FRAME_TICK_BUDGET {
                    arrived = timeline.advance_towards(&mut self.world, target, 5);
                }
                self.push_snapshot(None);
                if arrived {
                    self.seek_to = None;
                    self.finished = false;
                    self.next_tick = Instant::now();
                }
                return;
            }
        }
        for _ in 0..self.speed {
            if !self.advance_one() || started.elapsed() > FRAME_TICK_BUDGET {
                break;
            }
        }
    }

    /// Runs one tick if one is due, and returns whether it did.
    fn advance_one(&mut self) -> bool {
        let now = Instant::now();
        if self.paused || self.finished {
            self.next_tick = now;
            return false;
        }
        if self.paced && now < self.next_tick {
            return false;
        }
        if source_done(&self.world, self.source) {
            self.finished = !self.linger;
            return false;
        }
        let started = Instant::now();
        // A finished match stays on screen until the player leaves it.
        let mut ran = None;
        if self.world.match_result.is_none() {
            let commands = std::mem::take(&mut self.pending);
            let given = step(&mut self.world, self.source, &self.opening, commands, &mut self.brains, &mut self.director);
            record(&mut self.recording, &self.world, &given);
            if let Some(timeline) = &mut self.timeline {
                timeline.note(&self.world);
            }
            if self.ticks.is_some() {
                let checksum = self.world.current_tick.is_multiple_of(crate::replay::CHECKSUM_INTERVAL).then(|| self.world.compute_checksum());
                ran = Some(crate::sim_worker::Tick { given, checksum });
            }
        }
        self.tick_micros = started.elapsed().as_micros() as u32;
        self.push_snapshot(ran);
        let interval = tick_interval(self.speed);
        self.next_tick = if self.next_tick + interval > now { self.next_tick + interval } else { now + interval };
        true
    }
}
