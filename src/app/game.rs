//! A match in its window: everything the window keeps while it is played, and the events that
//! come to it. What happens each frame is in `frame`.

use std::sync::Arc;

use sim_engine::ui;
use sim_engine::audio::SoundEngine;
use sim_engine::campaign_panel::CampaignPanel;
use sim_engine::chat::Chat;
use sim_engine::driver::DriverOptions;
use sim_engine::game_menu::GameMenu;
use sim_engine::input::hotkeys;
use sim_engine::input::feedback::MarkerKind;
use sim_engine::input::selection::ControlGroups;
use sim_engine::match_summary::SummaryState;
use sim_engine::minimap::Minimap;
use sim_engine::net::OnlineMatch;
use sim_engine::observer::{History, Measure};
use sim_engine::player_colors::AllyColors;
use sim_engine::render::instances;
use sim_engine::render::camera::Camera;
use sim_engine::render::climate::Climate;
use sim_engine::render::instances::InstanceBatches;
use sim_engine::render::pipeline::Renderer;
use sim_engine::render::scene::{MapFeatures, WorldScene};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::sim::components::{SimId, Team};
use sim_engine::sim::scenario::MapSource;
use sim_engine::guide::Guide;
use sim_engine::tutorial::Tutorial;
use sim_engine::ui::{QuickSelectState, UiAction};

use web_time::Instant;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes};
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::LogicalSize;

use super::autotest::Autotest;
use super::hands::{Field, Hands, Key};
use super::hearing::Hearing;
use super::map_info::{MapInfo, climate_of, flora_of, raw_to_world, read_map};
use super::opening::Opening;
use super::options::Options;
use super::page::cannot_start;
use super::plan::Plan;
use super::preferences::Preferences;
use super::saves::{After, Resume, Saver, welcome_back};
use super::session::{Session, close_menu, player_team, set_player_team};
#[cfg(target_arch = "wasm32")]
use super::page::frame_log;

pub const STARTING_ALTITUDE: f64 = 900.0;
/// How close the camera can get in a skirmish. Stress test units are far smaller, and keep the camera's own limit.
const SKIRMISH_MIN_ALTITUDE: f64 = 130.0;
/// How high a watcher who sees everything starts, as a share of the highest the camera goes.
const WATCH_ALTITUDE_FRACTION: f64 = 0.55;

/// What the game's event loop carries beyond winit's own events: on desktop, a screen reader's
/// requests (AccessKit) for the menus, which egui answers.
#[cfg(not(target_arch = "wasm32"))]
pub type UserEvent = egui_winit::accesskit_winit::Event;
#[cfg(target_arch = "wasm32")]
pub type UserEvent = ();

/// What a watcher looks at (observer.rs).
pub struct Watcher {
    /// Whose sight they see by, or everything.
    pub view: Option<Team>,
    /// The player picked.
    pub focus: Option<usize>,
    /// What the graph shows, and each player's figures over the match.
    pub measure: Measure,
    pub history: History,
    /// The tick a replay's timeline is being dragged to, while it is.
    pub scrub: Option<u32>,
    /// Each player's name and team.
    pub names: Vec<String>,
    pub players: Vec<Team>,
    /// A replay's figures ahead of where it has played to.
    #[cfg(not(target_arch = "wasm32"))]
    pub figures: Option<std::sync::mpsc::Receiver<(u32, Vec<sim_engine::sim::world::PlayerStatsView>)>>,
}

pub struct Game {
    pub plan: Plan,
    pub session: Session,
    pub driver_options: DriverOptions,
    pub map: MapInfo,
    pub climate: Climate,
    pub map_features: MapFeatures,
    /// The campaign level's briefing, objectives and radio.
    pub campaign: Option<CampaignPanel>,
    /// The tutorial walking the player through its lessons, each a match of its own on the same
    /// ground.
    pub tutorial: Option<Tutorial>,
    /// Whether the tutorial has stopped the clock, for a step that is read first.
    pub lesson_held: bool,
    /// The guide through a first match, over a match against the AI.
    pub guide: Option<Guide>,
    pub watcher: Watcher,
    pub opening: Opening,
    /// Saves the match, where it can be.
    pub saver: Option<Saver>,
    pub hands: Hands,
    pub hearing: Hearing,
    pub preferences: Preferences,

    pub window: Arc<Window>,
    pub renderer: Renderer,
    pub camera: Camera,
    pub world_scene: WorldScene,
    pub scene_instances: InstanceBatches,
    /// Whether the fog has been cleared for seeing everything, since snapshots then carry none.
    pub fog_cleared: bool,
    /// The last tick checked for guns that shake the view.
    pub jolt_tick: Option<u32>,

    pub egui_context: egui::Context,
    pub egui_state: egui_winit::State,
    /// Screen readers see the menus' buttons, sliders and labels (WCAG 4.1.2) through this, once
    /// the event loop has started.
    #[cfg(not(target_arch = "wasm32"))]
    screen_reader: winit::event_loop::EventLoopProxy<UserEvent>,
    /// The open menu mirrored into the page for screen readers (src/menu_access.rs).
    #[cfg(target_arch = "wasm32")]
    pub menu_mirror: Option<sim_engine::menu_access::WebMirror>,
    pub game_menu: GameMenu,
    pub minimap: Minimap,
    pub quick_select: QuickSelectState,
    pub summary_state: SummaryState,
    /// Which kinds of range are outlined for all the viewer's units, and those outlines' rings,
    /// gathered again only when the snapshot, the toggles, or the view changes.
    pub range_toggles: ui::RangeToggles,
    pub overlay_cache: ((u32, ui::RangeToggles, Option<Team>), Vec<ui::RangeOutline>),
    /// What the selection reaches, worked out again only when the selection changes or moves.
    pub reach_cache: (ui::ReachKey, ui::SelectionReach),
    /// Whether allies each show in their own color or all in one, which the person switches with
    /// F9 or the button at the top. It lasts through a restart.
    pub ally_colors: AllyColors,
    /// How strongly the Shift view of everyone's orders shows.
    pub orders_view_strength: f32,
    /// How many cancelled orders the player has been told about.
    pub cancelled_seen: u32,
    /// The selection last frame, so that a new one opens the build bars at its highest level.
    pub last_selected: Vec<SimId>,

    pub autotest: Option<Autotest>,
    pub autotest_selected: bool,
    pub last_frame: Instant,
    pub frames_seen: usize,
    /// The waves move on wall time, so that they keep moving while the game is paused and do
    /// not race when it runs fast.
    pub wave_clock: Instant,
    pub title_timer: Instant,
    pub title_frames: u32,
    #[cfg(target_arch = "wasm32")]
    pub frame_log: Option<js_sys::Array>,
}

/// Plays the match in a window until it is closed. In the browser it returns at once, and the
/// page keeps the match going.
pub async fn run_windowed(seed: u64, options: Options, map_source: MapSource, map_ref: MapRef, replay: Option<&'static Replay>, online: Option<OnlineMatch>, resume: Option<Resume>) {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build().expect("event loop starts");
    let opened = match Plan::new(seed, options, map_source, map_ref, replay, online.is_some()) {
        Ok(mut plan) => {
            plan.going_on = resume.is_some();
            match resume.as_ref().map_or(Ok(()), |resume| resume.check(&plan)) {
                Ok(()) => Game::open(plan, online, resume, &event_loop).await,
                Err(why) => Err(why),
            }
        }
        Err(message) => Err(message),
    };
    let mut game = match opened {
        Ok(game) => game,
        Err(message) => return cannot_start(&message),
    };
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.set_control_flow(ControlFlow::Poll);
    #[cfg(target_arch = "wasm32")]
    event_loop.set_control_flow(ControlFlow::Wait);
    sim_engine::window::run(event_loop, move |event, target| game.handle(event, target));
}

impl Game {
    /// Starts the match and opens its window.
    async fn open(plan: Plan, online: Option<OnlineMatch>, resume: Option<Resume>, event_loop: &EventLoop<UserEvent>) -> Result<Self, String> {
        let scenario = match &online {
            // Online, everyone builds the match from the host's settings, and plays their own seat.
            Some(online) => {
                let scenario = online.scenario()?;
                if !plan.watching {
                    set_player_team(online.team(&scenario.world));
                }
                scenario
            }
            None => {
                let scenario = plan.scenario();
                if !plan.watching {
                    set_player_team(scenario.world.players[plan.seat().index()]);
                }
                scenario
            }
        };
        let options = &plan.options;
        let watch_view = options.view;
        // A watcher seeing through one team's eyes starts at its base, as its player would.
        let start = match &online {
            Some(online) if !plan.watching => scenario.world.start_of(online.player),
            _ if plan.watching => scenario.world.starts[watch_view.unwrap_or(player_team()).index()],
            _ => scenario.world.start_of(plan.seat()),
        };
        let called = online.as_ref().filter(|_| plan.watching).map(|online| online.player_names(scenario.world.players.len()));
        let map = read_map(&plan.map_source, &scenario);
        let climate = climate_of(&plan.map_source);
        let mut campaign = plan.level.map(CampaignPanel::new);
        let briefed = campaign.is_some();
        if let (Some(campaign), Some(_)) = (campaign.as_mut(), &resume) {
            campaign.skip_briefing();
        }
        let preferences = Preferences::new(options.autotest_seconds.is_none(), options);
        let tutorial = plan.lesson.map(|index| Tutorial::new(sim_engine::sim::lessons::all(), index, preferences.settings.lessons_done.clone()));
        let mut guide = plan.guide.then(|| {
            let start = scenario.world.starts[player_team().enemy().index()];
            Guide::new([raw_to_world(start.x.to_bits()), raw_to_world(start.y.to_bits())])
        });
        let autotest = options.autotest_seconds.map(|seconds| Autotest::new(seconds, options.capture_dir.clone(), options.look_at));

        let viewer = plan.viewer(watch_view);
        let driver_options = plan.driver_options(viewer);
        let players = scenario.world.players.clone();
        let mut session = match online {
            Some(online) => {
                // Each player reports the match under its id, and it counts once.
                let seat = online.seat();
                let slot = online.player.0;
                let mut session = Session::start_online(scenario, online, viewer, !plan.options.no_worker);
                session.tally = plan.counts_in_tally().then(|| sim_engine::world_tally::Reporter::online(&seat.server, &seat.match_id));
                session.counts = plan.counts(usize::from(slot));
                session
            }
            None => {
                // A saved match waits for its player to look round and go on.
                let options = DriverOptions { start_paused: if resume.is_some() { autotest.is_none() } else { driver_options.start_paused }, ..driver_options };
                Session::start(scenario, plan.source(), options, plan.record(), plan.recipe(), resume.as_ref())
            }
        };
        if session.online.is_none() {
            session.tally = plan.local_tally(resume.as_ref().and_then(|resume| resume.saved.view.tally.as_deref()));
            session.counts = match &resume {
                Some(resume) => plan.counts(plan.seat().index()).map(|counts| counts.going_on(resume.saved.entry.ticks, plan.guide.then_some(resume.saved.view.guide_step))),
                None => plan.counts(plan.seat().index()),
            };
        }
        let mut watcher = Watcher {
            view: watch_view,
            focus: None,
            measure: Measure::default(),
            history: History::default(),
            scrub: None,
            names: match plan.replay {
                _ if called.is_some() => called.unwrap_or_default(),
                Some(replay) => replay.header.players.iter().map(|player| player.name.clone()).collect(),
                None => (0..players.len()).map(|slot| sim_engine::observer::default_name(&players, slot, (!plan.watching).then(|| plan.seat().index()))).collect(),
            },
            players,
            #[cfg(not(target_arch = "wasm32"))]
            figures: plan.replay.map(sim_engine::observer::backfill),
        };

        let window = sim_engine::window::open(event_loop, window_attributes());
        let mut renderer = Renderer::new_async(Arc::clone(&window), &map.heights, map.fog_side).await;
        renderer.set_water_level(map.water_level);
        renderer.set_climate(&climate);
        if let Some(quality) = options.quality {
            renderer.set_quality(quality);
        }
        if options.bloom {
            renderer.set_bloom(true);
        }
        // Timing on the graphics card, for the autotest's report. Not while capturing, which
        // disturbs frame timing anyway.
        if autotest.is_some() && options.capture_dir.is_none() {
            renderer.start_gpu_timing();
        }

        let size = window.inner_size();
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        if plan.is_match {
            camera.set_min_altitude(SKIRMISH_MIN_ALTITUDE);
            camera.look_at(raw_to_world(start.x.to_bits()), raw_to_world(start.y.to_bits()), STARTING_ALTITUDE);
        }
        // A watcher who sees everything starts over the middle, high enough for both bases.
        if plan.watching && watch_view.is_none() {
            camera.look_at(map.map_units / 2.0, map.map_units / 2.0, camera.max_altitude() * WATCH_ALTITUDE_FRACTION);
        }
        // A lesson and a campaign level start over what they are about.
        let lesson_view = tutorial.as_ref().and_then(|tutorial| tutorial.lesson().camera);
        let level_view = campaign.as_ref().map(|campaign| campaign.level().camera);
        for [x, y, altitude] in lesson_view.into_iter().chain(level_view) {
            camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
        }
        if let Some([x, y, altitude]) = options.look_at.filter(|_| autotest.is_some()) {
            camera.look_at(x, y, altitude);
        }
        let opening_view = [camera.focus()[0], camera.focus()[1], camera.altitude()];
        let mut opening = Opening::new(plan.has_opening(), plan.waits_for_opening(), briefed, opening_view);
        let saver = plan.can_be_saved().then(|| Saver::new(&plan, resume.as_ref()));
        let mut hands = Hands::new(&map);
        let mut game_menu = GameMenu::default();
        // Back as the player left it, with the menu up until they are ready.
        if let Some(Resume { saved, .. }) = resume {
            opening.pass();
            if options.look_at.is_none() {
                camera.look_at(saved.view.camera[0], saved.view.camera[1], saved.view.camera[2]);
            }
            sim_engine::saves::unpack_figures(&saved.view.figures, &mut watcher.history);
            hands.control_groups = ControlGroups::from_saved(saved.view.groups.clone());
            if let Some(guide) = guide.as_mut() {
                guide.go_on_from(saved.view.guide_step);
            }
            if autotest.is_none() {
                game_menu.open(true);
                game_menu.note = Some(welcome_back(&saved));
            }
        }

        let egui_context = egui::Context::default();
        ui::install_fonts(&egui_context);
        ui::install_style(&egui_context);
        sim_engine::hud::install_portraits(&egui_context);
        egui_context.options_mut(|options| options.zoom_with_keyboard = false);
        let egui_state = egui_winit::State::new(egui_context.clone(), egui::ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, None);

        // Test runs stay silent. The game plays on without sound if there is no device. Browsers
        // only let sound start once the page has been clicked or typed on: the first click or key
        // press resumes it (`Hearing::unlock`).
        let sound = (plan.is_match && !plan.watching && autotest.is_none()).then(SoundEngine::start).and_then(|started| match started {
            Ok(engine) => Some(engine),
            Err(error) => {
                eprintln!("playing without sound: {error}");
                None
            }
        });
        let range_toggles = ui::RangeToggles::default();
        Ok(Self {
            session,
            driver_options,
            climate,
            map_features: map.features(flora_of(&plan.map_source)),
            opening,
            saver,
            campaign,
            tutorial,
            lesson_held: false,
            guide,
            watcher,
            hands,
            hearing: Hearing::new(sound),
            preferences,

            #[cfg(target_arch = "wasm32")]
            menu_mirror: {
                use wasm_bindgen::JsCast;
                use winit::platform::web::WindowExtWebSys;
                window.canvas().and_then(|canvas| sim_engine::menu_access::WebMirror::new(canvas.unchecked_into()))
            },
            window,
            renderer,
            camera,
            // The stress test's units have no blueprints, and stay plain cubes.
            world_scene: WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights),
            scene_instances: InstanceBatches::default(),
            fog_cleared: false,
            jolt_tick: None,

            egui_context,
            egui_state,
            #[cfg(not(target_arch = "wasm32"))]
            screen_reader: event_loop.create_proxy(),
            game_menu,
            minimap: Minimap::default(),
            quick_select: QuickSelectState::default(),
            summary_state: SummaryState::default(),
            range_toggles,
            overlay_cache: ((u32::MAX, range_toggles, None), Vec::new()),
            reach_cache: (Vec::new(), ui::SelectionReach::default()),
            ally_colors: AllyColors::default(),
            orders_view_strength: 0.0,
            cancelled_seen: 0,
            last_selected: Vec::new(),

            autotest,
            autotest_selected: false,
            last_frame: Instant::now(),
            frames_seen: 0,
            wave_clock: Instant::now(),
            title_timer: Instant::now(),
            title_frames: 0,
            #[cfg(target_arch = "wasm32")]
            frame_log: frame_log(),
            map,
            plan,
        })
    }

    /// Starts the match again, or the one of a new seed.
    pub fn start_again(&mut self) {
        self.session = Session::start(self.plan.scenario(), self.plan.source(), self.driver_options, self.plan.record(), self.plan.recipe(), None);
        self.session.tally = self.plan.local_tally(None);
        self.session.counts = self.plan.counts(0);
        self.saver = self.plan.can_be_saved().then(|| Saver::new(&self.plan, None));
        self.lesson_held = false;
        // The match opens again, a campaign level's after its briefing.
        self.opening.again(self.campaign.is_some());
    }

    /// Something that happened to the window.
    fn handle(&mut self, event: Event<UserEvent>, target: &ActiveEventLoop) {
        match event {
            #[cfg(not(target_arch = "wasm32"))]
            Event::UserEvent(egui_winit::accesskit_winit::Event { window_event, .. }) => {
                use egui_winit::accesskit_winit::WindowEvent;
                match window_event {
                    WindowEvent::InitialTreeRequested => self.egui_context.enable_accesskit(),
                    WindowEvent::ActionRequested(request) => self.egui_state.on_accesskit_action_request(request),
                    WindowEvent::AccessibilityDeactivated => self.egui_context.disable_accesskit(),
                }
                self.window.request_redraw();
            }
            #[cfg(not(target_arch = "wasm32"))]
            Event::NewEvents(winit::event::StartCause::Init) => {
                self.egui_state.init_accesskit(target, &self.window, self.screen_reader.clone());
                self.window.set_visible(true);
            }
            #[cfg(target_arch = "wasm32")]
            Event::NewEvents(winit::event::StartCause::Init) => self.window.request_redraw(),
            #[cfg(not(target_arch = "wasm32"))]
            Event::AboutToWait => self.window.request_redraw(),
            Event::WindowEvent { event, .. } => self.window_event(&event, target),
            _ => {}
        }
    }

    fn window_event(&mut self, event: &WindowEvent, target: &ActiveEventLoop) {
        let response = self.egui_state.on_window_event(&self.window, event);
        let key = match event {
            WindowEvent::KeyboardInput { event, .. } => Some(event),
            _ => None,
        };
        // The browser lets sound start only from a click or key press on the page.
        let gesture = matches!(event, WindowEvent::MouseInput { state: ElementState::Pressed, .. }) || key.is_some_and(|key| key.state == ElementState::Pressed);
        if gesture {
            self.hearing.unlock();
        }
        // Any key or click skips the match's opening, and does nothing else.
        if gesture && self.opening.skip() {
            return;
        }
        if let Some(key) = key {
            if self.typed_elsewhere(key) {
                return;
            }
        }
        match event {
            WindowEvent::CloseRequested => {
                // Closed again while the match is being saved, it closes at once.
                if self.saver.as_ref().is_some_and(Saver::is_leaving) || !self.save_and_go(After::Quit) {
                    self.quit(target);
                }
            }
            WindowEvent::Resized(new_size) => {
                self.renderer.resize(new_size.width, new_size.height);
                self.camera.set_viewport([f64::from(new_size.width.max(1)), f64::from(new_size.height.max(1))]);
                #[cfg(target_arch = "wasm32")]
                self.window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.hands.alt_held = modifiers.state().alt_key();
                self.hands.command_held = modifiers.state().super_key() || modifiers.state().control_key();
                self.hands.shift_held = modifiers.state().shift_key();
            }
            WindowEvent::CursorMoved { position, .. } => self.hands.move_cursor([position.x, position.y], &mut self.camera),
            WindowEvent::CursorLeft { .. } => self.hands.cursor_inside = false,
            WindowEvent::CursorEntered { .. } => self.hands.cursor_inside = true,
            WindowEvent::Focused(false) => self.hands.lose_focus(&mut self.camera),
            WindowEvent::MouseWheel { delta, .. } if !response.consumed => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y / 40.0,
                };
                let anchor = self.camera.screen_to_ground(self.hands.selection.cursor(), &self.map.heights);
                self.camera.zoom(steps, anchor);
            }
            // The middle button takes hold of the map, for a watcher too.
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Middle, .. } => self.hands.dragging_map = false,
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Middle, .. } if !response.consumed => self.hands.dragging_map = true,
            // A watcher selects nothing and gives no orders.
            WindowEvent::MouseInput { .. } if self.plan.watching => {}
            WindowEvent::MouseInput { state: ElementState::Released, button, .. } => self.with_hands(|hands, field| hands.release(field, *button)),
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if !response.consumed => match button {
                MouseButton::Left => self.with_hands(Hands::press_left),
                MouseButton::Right => self.with_hands(Hands::press_right),
                _ => {}
            },
            // egui claims every Tab, to move its focus, which nothing here keeps.
            WindowEvent::KeyboardInput { event, .. } if !response.consumed || event.physical_key == PhysicalKey::Code(KeyCode::Tab) => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    // Letter keys the player moved do the work of the key they are on.
                    let key = Key { code: self.preferences.keymap.translate(code), pressed: event.state == ElementState::Pressed, repeat: event.repeat };
                    if !self.with_hands(|hands, field| hands.key(field, key)) && key.pressed {
                        self.interface_key(key);
                    }
                }
            }
            WindowEvent::RedrawRequested => self.frame(target),
            _ => {}
        }
    }

    /// Lets the player's hands at the match.
    fn with_hands<T>(&mut self, act: impl FnOnce(&mut Hands, &mut Field<'_>) -> T) -> T {
        let mut field = Field {
            session: &self.session,
            camera: &mut self.camera,
            map: &self.map,
            scale: self.window.scale_factor(),
            is_match: self.plan.is_match,
            watching: self.plan.watching,
            watch_view: self.watcher.view,
            is_replay: self.plan.replay.is_some(),
        };
        act(&mut self.hands, &mut field)
    }

    /// A key while the menu or the chat box is open, which take them all. Whether one did.
    fn typed_elsewhere(&mut self, key: &KeyEvent) -> bool {
        let pressed = key.state == ElementState::Pressed;
        let PhysicalKey::Code(code) = key.physical_key else {
            return self.game_menu.is_open() || self.session.chat.as_ref().is_some_and(Chat::is_open);
        };
        // With the menu open, keys go to it: Esc or F10 steps back or closes it, and no key gives
        // orders.
        if self.game_menu.is_open() {
            // The Keys page waiting for a key: a letter key takes the letter asked about.
            let letter = hotkeys::LETTER_CODES.iter().position(|&letter| letter == code).map(|index| (b'A' + index as u8) as char);
            if let (Some(letter), true, true) = (letter, self.game_menu.capturing().is_some(), pressed) {
                self.game_menu.capture(&mut self.preferences.settings, letter);
            } else if pressed && !key.repeat && matches!(code, KeyCode::Escape | KeyCode::F10) {
                let still_open = code == KeyCode::Escape && self.game_menu.back();
                if !still_open {
                    close_menu(&mut self.game_menu, &self.session);
                }
            }
            return true;
        }
        // With the chat box open, every key is typing, but Esc, which closes it.
        if let Some(chat) = self.session.chat.as_mut().filter(|chat| chat.is_open()) {
            if pressed && code == KeyCode::Escape {
                chat.close();
            }
            return true;
        }
        false
    }

    /// What the build bar or the command panel does for a letter, for this selection.
    fn letter_action(&self, letter: char) -> Option<UiAction> {
        ui::hotkey_action(&self.session.current, self.hands.selection.selected(), &self.map.blueprints, letter, ui::build_tiers(&self.egui_context), self.hands.placing)
            .map(|action| ui::with_shift(action, self.hands.shift_held, &self.map.blueprints))
    }

    /// A key gone down that `Hands` had no use for.
    fn interface_key(&mut self, key: Key) {
        match key.code {
            // F1 reads the status out to a screen reader, for players who turned it on.
            KeyCode::F1 if !key.repeat && self.plan.is_match && self.preferences.settings.announcements => {
                let kinds = sim_engine::announcer::kinds_of(&self.session.current, self.hands.selection.selected());
                let latest = self.hearing.alerts.feed().last().map(|alert| alert.text.as_str());
                self.hearing.announcer.say(sim_engine::announcer::status(&self.session.current.economy, &self.map.blueprints, &kinds, latest));
            }
            KeyCode::F9 if !key.repeat => {
                self.ally_colors = self.ally_colors.toggled();
                self.hands.feedback.set_label(MarkerKind::Move, self.ally_colors.name().to_string());
            }
            KeyCode::F8 if !key.repeat => {
                let wanted = !self.renderer.bloom();
                let on = self.preferences.set_bloom(&mut self.renderer, wanted);
                let text = match (wanted, on) {
                    (true, true) => "Bloom on",
                    (true, false) => "Bloom is not available on this graphics card",
                    _ => "Bloom off",
                };
                self.hands.feedback.set_label(MarkerKind::Move, text.to_string());
            }
            // Enter opens the chat box, to the team, or with Shift or no allies, to everyone.
            KeyCode::Enter | KeyCode::NumpadEnter if !key.repeat && self.session.chat.is_some() => {
                if let Some(chat) = self.session.chat.as_mut() {
                    chat.open(!self.hands.shift_held);
                }
                // Keys held now come up while typing, where they are not seen.
                self.hands.release_keys(&mut self.camera);
            }
            // H pings the spot under the pointer, on the ground or the minimap.
            KeyCode::KeyH if !key.repeat && !self.hands.command_held && self.session.chat.is_some() => {
                use sim_engine::net::protocol::MarkKind;
                let kind = if self.hands.alt_held { MarkKind::Attack } else if self.hands.shift_held { MarkKind::Help } else { MarkKind::Look };
                let spot = sim_engine::minimap::pointed_at(&self.egui_context, &self.map.heights).or_else(|| self.camera.screen_to_ground(self.hands.selection.cursor(), &self.map.heights));
                let status = self.session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())).unwrap_or_default();
                if let (Some(chat), Some([x, y])) = (self.session.chat.as_mut(), spot) {
                    chat.ping(kind, [x.clamp(0.0, self.map.map_units), y.clamp(0.0, self.map.map_units)], &status);
                }
            }
            // N builds what is in its slot of the build bar shown, and mutes otherwise.
            KeyCode::KeyN if !key.repeat && !self.hands.command_held => {
                match self.letter_action('N') {
                    Some(action) => self.hands.actions.push(action),
                    None => self.preferences.settings.toggle_mute(),
                }
            }
            // - and = build what is in their slots of the bar shown, and set the volume otherwise.
            code @ (KeyCode::Minus | KeyCode::Equal) if !self.hands.command_held => {
                let letter = hotkeys::letter_for(code).expect("both are panel keys");
                match self.letter_action(letter) {
                    Some(action) => self.hands.actions.push(action),
                    None if code == KeyCode::Minus => self.preferences.settings.quieter(),
                    None => self.preferences.settings.louder(),
                }
            }
            // Tab looks at the latest battlefield alert's place, and on each press
            // after, the one before.
            KeyCode::Tab if !self.hands.command_held && self.plan.is_match => {
                if let Some([x, y]) = self.hearing.alerts.jump() {
                    self.camera.look_at(x, y, 0.0);
                } else {
                    self.hands.feedback.set_label(MarkerKind::Rejected, "No alerts to look at".to_string());
                }
            }
            // ` shows the next tech level in the build bars.
            KeyCode::Backquote if !key.repeat && !self.hands.command_held => {
                ui::cycle_build_tiers(&self.egui_context, &self.session.current, self.hands.selection.selected(), &self.map.blueprints);
            }
            // Command and Control belong to the system: Command-Q must not start a factory.
            code if !key.repeat && !self.hands.command_held => {
                if let Some(letter) = hotkeys::letter_for(code) {
                    match self.letter_action(letter) {
                        Some(action) => self.hands.actions.push(action),
                        None if self.hands.selection.selected().is_empty() => self.hands.feedback.show_rejected(None, "No units selected"),
                        None => self.hands.feedback.show_rejected(None, "Not available for this selection"),
                    }
                }
            }
            _ => {}
        }
    }
}

/// The window before it opens.
fn window_attributes() -> WindowAttributes {
    let attributes = WindowAttributes::default().with_title(sim_engine::site::site().name.as_str());
    // Hidden until the screen reader bridge is set up, which AccessKit needs.
    #[cfg(not(target_arch = "wasm32"))]
    let attributes = attributes.with_inner_size(LogicalSize::new(1440.0, 900.0)).with_visible(false);
    // In the browser, a canvas the page sizes, which keeps the keys and right-clicks it is given.
    #[cfg(target_arch = "wasm32")]
    let attributes = {
        use winit::platform::web::WindowAttributesExtWebSys;
        attributes.with_append(true).with_prevent_default(true).with_focusable(true)
    };
    attributes
}
