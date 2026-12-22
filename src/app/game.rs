//! A match in the window: input, drawing and the interface, from its opening to its end.

use std::sync::Arc;
use std::time::Duration;

use sim_engine::ai::Difficulty;
use sim_engine::ai_strategy::Strategy;
use sim_engine::audio::{self, AttackAlarm, SoundEngine};
use sim_engine::driver::{CommandSource, DriverOptions, SimDriver, TICK_DURATION};
use sim_engine::game_menu::{GameMenu, MenuAction, MenuOptions};
use sim_engine::icons::ICON_ALTITUDE;
use sim_engine::input::feedback::{MarkerKind, OrderFeedback};
use sim_engine::input::hotkeys;
use sim_engine::input::orders::{RightClick, assist_orders, attack_ground_orders, capture_orders, deposit_position, discharge_orders, free_deposits, launch_orders, line_cells, mobile_units, move_orders, pending_builds, placement_cell, placement_is_valid, placement_target, repair_orders, right_click_orders, site_position};
use sim_engine::input::selection::{ControlGroups, Selection, group_center};
use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::net::OnlineMatch;
use sim_engine::player_colors::AllyColors;
use sim_engine::render::camera::Camera;
use sim_engine::render::instances::{self, InstanceBatches};
use sim_engine::render::links;
use sim_engine::render::pipeline::{FrameScene, Quality, Renderer, UiFrame};
use sim_engine::render::planetfall::{self, Planetfall};
use sim_engine::render::scene::{FrameInputs, WorldScene};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::settings::{self, Settings};
use sim_engine::sim::blueprints::{BlueprintDb, BlueprintId};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{BuildTask, SimId, Team};
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::scenario::MapSource;
use sim_engine::sim::world::{PlanStep, PlanStepKind, SensorRangeView, ShieldView, SimSnapshot, UnitPlanView};
use sim_engine::sim_worker::MatchRecipe;
use sim_engine::ui::{self, ArmedOrder, DraggableOrder, OrderHandle, QuickSelectState, UiAction};

use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::LogicalSize;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowAttributes;

use super::autotest::{Autotest, WARMUP_FRAMES, capture};
use super::headless::make_scenario;
use super::map_info::{climate_of, display_name, flora_of, raw_to_world, read_map};
use super::online::{online_banner, online_match_end_window, open_campaign_level, tally_server};
use super::options::{Options, resolve_factions};
use super::orders::{HeldMove, commander_of, drop_order, ground_point, issue_minimap_order, issue_planned_orders, order_cue, patrol_to_cursor, pending_without, place_structures, right_click_refusal, spare_enhancing, start_load, stop_selection};
use super::page::cannot_start;
use super::replays::{VaultSave, keep_in_vault, report_vault, vault_action};
use super::session::{RecordAs, Session, close_menu, leave_game, open_menu, player_team, set_player_team, toggle_pause, watch_source};
#[cfg(target_arch = "wasm32")]
use super::page::{frame_log, log_frame, publish_frame_stats};
#[cfg(not(target_arch = "wasm32"))]
use super::replays::share_from_disk;

/// How far the camera orbits for each pixel the mouse moves with Space held: across a wide
/// screen is most of a turn.
const ORBIT_RADIANS_PER_PIXEL: f64 = 0.004;
const ORBIT_DEGREES_PER_PIXEL: f64 = 0.08;

/// A press of Space shorter than this, with no orbit, is a tap.
const SPACE_TAP: Duration = Duration::from_millis(300);
const STARTING_ALTITUDE: f64 = 900.0;

/// How close the camera can get in a skirmish. Stress test units are far smaller, and keep the camera's own limit.
const SKIRMISH_MIN_ALTITUDE: f64 = 130.0;
/// How high a watcher who sees everything starts, as a share of the highest the camera goes.
const WATCH_ALTITUDE_FRACTION: f64 = 0.55;
/// A Shift-press on an order's icon that moves less than this is only a click.
const MIN_ORDER_DRAG_PIXELS: f64 = 6.0;
/// How long the Shift view of everyone's orders takes to fade after letting go, in seconds.
const ORDERS_FADE_SECONDS: f64 = 1.0;

/// What the game's event loop carries beyond winit's own events: on desktop, a screen reader's
/// requests (AccessKit) for the menus, which egui answers.
#[cfg(not(target_arch = "wasm32"))]
type UserEvent = egui_winit::accesskit_winit::Event;

#[cfg(target_arch = "wasm32")]
type UserEvent = ();

/// The sound of a moment in the match's opening.
fn entrance_sound(cue: planetfall::Cue) -> audio::SoundEvent {
    let (sound, gain) = match cue {
        planetfall::Cue::Reentry => (audio::OneShot::Reentry, 1.0),
        planetfall::Cue::Retro => (audio::OneShot::RetroBurn, 1.0),
        planetfall::Cue::Touchdown { followed: true } => (audio::OneShot::Touchdown, 1.0),
        // Another commander landing, further off.
        planetfall::Cue::Touchdown { followed: false } => (audio::OneShot::Touchdown, 0.3),
        planetfall::Cue::Open => (audio::OneShot::PodOpen, 1.0),
    };
    audio::SoundEvent { sound, gain, pan: 0.0 }
}

pub async fn run_windowed(mut seed: u64, mut options: Options, mut map_source: MapSource, map_ref: MapRef, replay: Option<&'static Replay>, online: Option<OnlineMatch>) {
    // A replay is watched like an AI match, with its own fog setting.
    if let Some(replay) = replay {
        options.watch = true;
        options.battle = false;
        options.no_fog = !replay.header.fog;
    }
    let battle = options.battle;
    // Watching plays the soak's match for the seed, with no player, seen from any side.
    let watching = options.watch && !battle;
    let mut watch_view = options.view;
    let map_name = match &map_source {
        MapSource::Skirmish => "Skirmish".to_string(),
        MapSource::Map(map) => display_name(&map.name),
        MapSource::Teams(map, per_team) => format!("{} ({per_team}v{per_team})", display_name(&map.name)),
        MapSource::Playtest => "Playtest".to_string(),
        MapSource::Scenario(scenario) => scenario.title.clone(),
        MapSource::Lesson(_) => "Tutorial".to_string(),
        MapSource::Campaign(level, _) => sim_engine::sim::campaign::all()[*level].title.clone(),
    };
    // The campaign level's briefing, objectives and radio (`sim_engine::campaign_panel`).
    // Not for a replay of a level, which plays the recording back as any replay does.
    let mut campaign = match &map_source {
        MapSource::Campaign(level, _) if replay.is_none() => Some(sim_engine::campaign_panel::CampaignPanel::new(*level)),
        _ => None,
    };
    // The tutorial walking the player through its lessons, each a match of its own on the same
    // ground (`sim_engine::tutorial`).
    let mut tutorial = match &map_source {
        MapSource::Lesson(lesson) => {
            let lessons = sim_engine::sim::lessons::all();
            let index = lessons.iter().position(|other| other.id == lesson.id).unwrap_or(0);
            Some(sim_engine::tutorial::Tutorial::new(lessons, index))
        }
        _ => None,
    };
    // A playtest scenario's materiel on each side at the start, at its tier's prices, and the
    // tier, for its score.
    let scenario_start = match &map_source {
        MapSource::Scenario(scenario) => {
            let db = BlueprintDb::standard();
            let tier = scenario.tier(&db);
            Some((sim_engine::scenario_page::side_materiel(&db, &scenario.blue, tier), sim_engine::scenario_page::side_materiel(&db, &scenario.red, tier), tier))
        }
        _ => None,
    };
    // A lesson shows everything, as its steps talk about what is there.
    let fog = !options.no_fog && tutorial.is_none();
    // Each team's faction (`--factions`, `?factions=`): the Garrison Corps unless chosen.
    let factions = match resolve_factions(options.factions.as_ref()) {
        Ok(factions) => factions,
        Err(message) => return cannot_start(&message),
    };
    let scenario = match (replay, &online) {
        (Some(replay), _) => replay.scenario().expect("checked when opened"),
        // Online, everyone builds the match from the host's settings, and plays their own seat.
        (None, Some(online)) => match online.scenario() {
            Ok(scenario) => {
                set_player_team(online.team(&scenario.world));
                scenario
            }
            Err(message) => return cannot_start(&message),
        },
        (None, None) if battle => make_scenario(seed, battle, &map_source, fog),
        (None, None) => make_scenario(seed, battle, &map_source, fog).with_team_factions(factions),
    };
    // A watcher seeing through one team's eyes starts at its base, as its player would.
    let player_start = if let Some(online) = &online { scenario.world.start_of(online.player) } else { scenario.world.starts[if watching { watch_view.unwrap_or(player_team()) } else { player_team() }.index()] };
    let map = read_map(&map_source, &scenario);
    let climate = climate_of(&map_source);
    let is_match = !battle;
    let autotest_seconds = options.autotest_seconds;
    let fast_forward = options.fast_forward;
    let testing_scenario = autotest_seconds.is_some() && scenario_start.is_some();
    // The playtest sandbox is played against a turtle unless asked otherwise.
    let playtest = matches!(map_source, MapSource::Playtest);
    let difficulty = options.difficulty.unwrap_or(if playtest { Difficulty::Normal } else { Difficulty::Easy });
    let strategy = match options.strategy.as_deref() {
        Some("random") => Strategy::random(seed, 1),
        Some(name) => Strategy::named(name).expect("checked when read"),
        None if playtest => Strategy::named("turtle").expect("data/ai_strategies.toml has turtle"),
        None => Strategy::balanced(),
    };

    let mut autotest = autotest_seconds.map(|seconds| Autotest::new(seconds, options.capture_dir.clone(), options.look_at));
    let source = match (autotest_seconds, battle) {
        _ if replay.is_some() => CommandSource::Replay(replay.expect("just checked")),
        // Playtest captures use the same opening orders as interactive play.
        (_, false) if scenario_start.is_some() || tutorial.is_some() => CommandSource::Player,
        (_, false) if campaign.is_some() => CommandSource::Campaign(campaign.as_ref().map_or(0, sim_engine::campaign_panel::CampaignPanel::index)),
        (Some(seconds), true) => CommandSource::Script { seed, ticks: fast_forward + seconds * 10 },
        (Some(seconds), false) => CommandSource::AiVsAi { seed, ticks: fast_forward + seconds * 10 },
        (None, true) => CommandSource::Player,
        (None, false) if watching => watch_source(seed, map_source.per_team(), map_source.map_units()),
        (None, false) => CommandSource::PlayerVsAi { seed, difficulty, strategy },
    };
    let viewer = if watching { watch_view } else { is_match.then_some(player_team()) };
    // A campaign level waits behind its briefing.
    let briefing = campaign.is_some() && (autotest_seconds.is_none() || fast_forward == 0);
    // A match opens with planetfall (`render::planetfall`): not a lesson, which starts over what
    // it teaches, nor a scenario, nor one joined part way through, nor a test run, unless asked.
    let entrance_wanted = is_match && tutorial.is_none() && scenario_start.is_none() && fast_forward == 0 && options.entrance.unwrap_or(autotest_seconds.is_none() || options.entrance_capture.is_some());
    // Played on this machine, the match waits for it, so that nobody loses a moment of play.
    // Online, the relay keeps the time, and the pods come down as the match begins.
    let entrance_holds = entrance_wanted && online.is_none();
    let mut driver_options = DriverOptions { viewer, fast_forward_ticks: fast_forward, start_paused: testing_scenario || briefing || entrance_holds, linger: watching && autotest_seconds.is_none() };
    // Every match and watched AI match is recorded, for saving as a replay; a replay itself,
    // the battle and the playtest scenarios are not.
    let players_of_match = scenario.world.players.clone();
    let record = (is_match && replay.is_none() && online.is_none() && scenario_start.is_none() && tutorial.is_none()).then(|| RecordAs { map: map_ref.clone(), seed, per_team: map_source.per_team(), human: !watching, map_name: map_name.clone() });
    // What built the match, to build it again in a worker in the browser. Not for test runs,
    // which report the world's own checksum, nor the tutorial or a campaign level, whose
    // scripts run on the page, nor online play, whose ticks come from the relay, nor where the page is asked to keep it (`?worker=off`).
    let worker_map = (autotest_seconds.is_none() && tutorial.is_none() && campaign.is_none() && online.is_none() && !options.no_worker).then(|| map_ref.clone());
    let per_team = map_source.per_team();
    let recipe_for = move |seed: u64, battle: bool| worker_map.clone().map(|map| MatchRecipe { map, seed, per_team, fog, battle, factions });
    // A person's match against the AI, a campaign level, or an online match adds to the world
    // tally: not a watched match, a replay, the tutorial, a playtest scenario, the battle, or a
    // test run. Each player of an online match reports it under its id, and it counts once.
    let tally_counts = is_match && !watching && replay.is_none() && tutorial.is_none() && scenario_start.is_none() && autotest_seconds.is_none() && fast_forward == 0;
    let online_seat = online.as_ref().map(OnlineMatch::seat);
    let tally_server = options.online.clone().unwrap_or_else(tally_server);
    let new_tally = move || tally_counts.then(|| sim_engine::world_tally::Reporter::local(&tally_server));
    let mut session = match online {
        Some(online) => Session::start_online(scenario, online, viewer),
        None => Session::start(scenario, source, driver_options, record.clone(), recipe_for(seed, battle)),
    };
    session.tally = match &online_seat {
        Some(seat) => tally_counts.then(|| sim_engine::world_tally::Reporter::online(&seat.server, &seat.match_id)),
        None => new_tally(),
    };
    // The tick a replay's timeline is being dragged to, while it is.
    let mut scrub: Option<u32> = None;
    // Observer mode (observer.rs): each player's name, the player picked, what the graph shows,
    // and each player's figures over the match.
    let player_names: Vec<String> = match replay {
        Some(replay) => replay.header.players.iter().map(|player| player.name.clone()).collect(),
        None => (0..players_of_match.len()).map(|slot| sim_engine::observer::default_name(&players_of_match, slot, !watching)).collect(),
    };
    let mut watch_focus: Option<usize> = None;
    let mut observer_measure = sim_engine::observer::Measure::default();
    let mut observer_history = sim_engine::observer::History::default();
    let mut summary_state = sim_engine::match_summary::SummaryState::default();
    #[cfg(not(target_arch = "wasm32"))]
    let replay_figures = replay.map(sim_engine::observer::backfill);

    let event_loop = EventLoop::<UserEvent>::with_user_event().build().expect("event loop starts");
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
    let window = sim_engine::window::open(&event_loop, attributes);
    let size = window.inner_size();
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
    let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
    if is_match {
        camera.set_min_altitude(SKIRMISH_MIN_ALTITUDE);
        camera.look_at(raw_to_world(player_start.x.to_bits()), raw_to_world(player_start.y.to_bits()), STARTING_ALTITUDE);
    }
    // A watcher who sees everything starts over the middle, high enough for both bases.
    if watching && watch_view.is_none() {
        camera.look_at(map.map_units / 2.0, map.map_units / 2.0, camera.max_altitude() * WATCH_ALTITUDE_FRACTION);
    }
    // A lesson starts over what it is about.
    if let Some([x, y, altitude]) = tutorial.as_ref().and_then(|tutorial| tutorial.lesson().camera) {
        camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
    }
    if let Some([x, y, altitude]) = campaign.as_ref().map(|campaign| campaign.level().camera) {
        camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
    }
    if let Some([x, y, altitude]) = autotest.as_ref().and_then(|test| test.look_at) {
        camera.look_at(x, y, altitude);
    }
    // Where the match's opening hands the camera back: where it would have started.
    let opening_view = [camera.focus()[0], camera.focus()[1], camera.altitude()];
    // The opening: waiting for the first snapshot (a campaign level's, for its briefing to
    // close), then under way, with whether it holds the camera and the match's clock.
    let mut entrance_pending = entrance_wanted && campaign.is_none();
    let mut entrance: Option<Planetfall> = None;
    let mut entrance_camera = false;
    let mut entrance_held = entrance_holds;
    #[cfg(not(target_arch = "wasm32"))]
    let mut entrance_frames = 0_u32;
    // Whether the fog has been cleared for seeing everything, since snapshots then carry none.
    let mut fog_cleared = false;
    // Which kinds of range are outlined for all the viewer's units, and those outlines' rings,
    // gathered again only when the snapshot, the toggles, or the view changes.
    let mut range_toggles = ui::RangeToggles::default();
    // Whether allies each show in their own color or all in one, which the person switches with
    // F9 or the button at the top. It lasts through a restart.
    let mut ally_colors = AllyColors::default();
    let mut overlay_cache: ((u32, ui::RangeToggles, Option<Team>), ui::RangeRings) = ((u32::MAX, range_toggles, None), Vec::new());

    let egui_context = egui::Context::default();
    ui::install_fonts(&egui_context);
    ui::install_style(&egui_context);
    sim_engine::hud::install_portraits(&egui_context);
    let mut minimap = sim_engine::minimap::Minimap::default();
    let mut egui_state = egui_winit::State::new(
        egui_context.clone(),
        egui::ViewportId::ROOT,
        &window,
        Some(window.scale_factor() as f32),
        None,
        None,
    );
    // In the browser, the open menu mirrored into the page for screen readers (src/menu_access.rs).
    #[cfg(target_arch = "wasm32")]
    let mut menu_mirror = {
        use wasm_bindgen::JsCast;
        use winit::platform::web::WindowExtWebSys;
        window.canvas().and_then(|canvas| sim_engine::menu_access::WebMirror::new(canvas.unchecked_into()))
    };
    // Screen readers see the menus' buttons, sliders and labels (WCAG 4.1.2), through this, once
    // the event loop has started.
    #[cfg(not(target_arch = "wasm32"))]
    let screen_reader_proxy = event_loop.create_proxy();

    let mut selection = Selection::default();
    selection.set_armed(sim_engine::input::selection::army_table(&map.blueprints));
    selection.set_commanders(sim_engine::input::selection::commander_table(&map.blueprints));
    let mut placing: Option<BlueprintId> = None;
    let mut armed: Option<ArmedOrder> = None;
    // Where a Shift-drag row of structures began, while the button is held.
    let mut line_start: Option<(u32, u32)> = None;
    let mut orders_view_strength = 0.0_f32;
    let clock = Instant::now();
    let mut feedback = OrderFeedback::default();
    // One entry for each patrol point right-clicked while P is held: once there is one, the
    // patrol is under way, and the rest join its loop.
    let mut patrol_points: Vec<Vec2Fp> = Vec::new();
    // Whether P is held down.
    let mut patrol_held = false;
    let mut pause_chord = false;
    let mut last_frame = Instant::now();
    let mut frames_seen = 0usize;
    let mut held_keys = [false; 4];
    // Space held: when it went down, whether the mouse has turned the camera since, and where
    // the cursor last was.
    let mut orbit_key: Option<(Instant, bool, [f64; 2])> = None;
    let (mut alt_held, mut shift_held, mut command_held) = (false, false, false);
    let mut hotkey_actions: Vec<UiAction> = Vec::new();
    let mut quick_select = QuickSelectState::default();
    let mut control_groups = ControlGroups::default();
    // An order being dragged, and where the drag started.
    let mut order_drag: Option<(OrderHandle, [f64; 2])> = None;
    // A move whose button is still down, previewed and turned by dragging (`HeldMove`).
    let mut held_move: Option<HeldMove> = None;
    // How many cancelled orders the player has been told about.
    let mut cancelled_seen = 0;
    // The selection last frame, so that a new one opens the build bars at its highest level.
    let mut last_selected: Vec<SimId> = Vec::new();
    let mut attack_alarm = AttackAlarm::default();
    let mut alerts = sim_engine::alerts::Alerts::default();
    // What a screen reader hears, for players who turn it on (Settings > Sound > Screen reader).
    let mut announcer = sim_engine::announcer::Announcer::default();
    let mut alerts_tick = None;
    // The player's settings, kept between matches (src/settings.rs), and the menu that changes
    // them. What was last saved and put into effect, to see what changed.
    // Test runs neither read nor keep them, so that their pictures never depend on the machine.
    let keep_settings = autotest.is_none();
    let mut settings = if keep_settings { settings::load() } else { Settings::default() };
    let mut saved_settings = settings.clone();
    // Graphics asked for on the command line, or by the page's match setup, hold over the
    // settings. The page's choices become the settings, as the page is where they are picked;
    // the command line's are for this run only.
    if let Some(quality) = options.quality {
        settings.quality = match quality {
            Quality::Low => settings::QualityChoice::Low,
            Quality::High => settings::QualityChoice::High,
        };
    }
    if options.bloom_given {
        settings.bloom = options.bloom;
    }
    if !cfg!(target_arch = "wasm32") {
        saved_settings.quality = settings.quality;
        saved_settings.bloom = settings.bloom;
    }
    let mut game_menu = GameMenu::default();
    // Which letter key does which letter's work, and the keys put into effect.
    let mut keymap = settings.keymap();
    hotkeys::show_keymap(keymap);
    let mut applied_keys = settings.keys.clone();
    // The interface size in effect: a new size waits until the mouse button is let go, so that
    // the slider does not move under the pointer while being dragged.
    let mut ui_scale = settings.ui_scale;
    // The graphics settings put into effect, none at first.
    let mut applied_quality = None;
    let mut applied_bloom = None;
    let mut cursor_inside = true;
    egui_context.options_mut(|options| options.zoom_with_keyboard = false);
    // How fast each unit in view is moving, for the sound of ships, engines, and aircraft.
    let mut movement = audio::Movement::default();
    // The snapshot whose one-shot sounds have been played: each is heard once.
    let mut heard_tick = None;
    // How intense the fighting in view has been lately, for the score.
    let mut fight_heat = audio::FightHeat::default();
    // The last tick checked for guns that shake the view.
    let mut jolt_tick = None;
    // Whether the player has clicked or pressed a key yet, which the browser waits for before it
    // plays any sound.
    let mut sound_unlocked = false;
    // Test runs stay silent. The game plays on without sound if there is no device. Browsers
    // only let sound start once the page has been clicked or typed on: the first click or key
    // press resumes it (`sound_unlocked`).
    let sound = (is_match && !watching && autotest_seconds.is_none()).then(SoundEngine::start).and_then(|started| match started {
        Ok(engine) => Some(engine),
        Err(error) => {
            eprintln!("playing without sound: {error}");
            None
        }
    });
    let mut scene_instances = InstanceBatches::default();
    // The waves move on wall time, so that they keep moving while the game is paused and do
    // not race when it runs fast.
    let wave_clock = Instant::now();
    #[cfg(target_arch = "wasm32")]
    let frame_log = frame_log();
    let mut title_timer = Instant::now();
    let mut title_frames = 0u32;
    let mut autotest_selected = false;
    // The stress test's units have no blueprints, and stay plain cubes.
    let mut world_scene = WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights);
    let map_features = map.features(flora_of(&map_source));

    #[cfg(not(target_arch = "wasm32"))]
    event_loop.set_control_flow(ControlFlow::Poll);
    #[cfg(target_arch = "wasm32")]
    event_loop.set_control_flow(ControlFlow::Wait);
    let handle_event = move |event: Event<UserEvent>, target: &ActiveEventLoop| match event {
            #[cfg(not(target_arch = "wasm32"))]
            Event::UserEvent(egui_winit::accesskit_winit::Event { window_event, .. }) => {
                use egui_winit::accesskit_winit::WindowEvent;
                match window_event {
                    WindowEvent::InitialTreeRequested => egui_context.enable_accesskit(),
                    WindowEvent::ActionRequested(request) => egui_state.on_accesskit_action_request(request),
                    WindowEvent::AccessibilityDeactivated => egui_context.disable_accesskit(),
                }
                window.request_redraw();
            }
            #[cfg(not(target_arch = "wasm32"))]
            Event::NewEvents(winit::event::StartCause::Init) => {
                egui_state.init_accesskit(target, &window, screen_reader_proxy.clone());
                window.set_visible(true);
            }
            #[cfg(target_arch = "wasm32")]
            Event::NewEvents(winit::event::StartCause::Init) => window.request_redraw(),
            #[cfg(not(target_arch = "wasm32"))]
            Event::AboutToWait => window.request_redraw(),
            Event::WindowEvent { event, .. } => {
                let response = egui_state.on_window_event(&window, &event);
                // The browser lets sound start only from a click or key press on the page.
                let gesture = matches!(event, WindowEvent::MouseInput { state: ElementState::Pressed, .. })
                    || matches!(&event, WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed);
                if gesture && !sound_unlocked {
                    sound_unlocked = true;
                    if let Some(engine) = &sound {
                        engine.resume();
                    }
                }
                // Any key or click skips the match's opening, and does nothing else.
                if gesture && entrance_camera {
                    if let Some(opening) = entrance.as_mut() {
                        opening.skip();
                    }
                    return;
                }
                // With the menu open, keys go to it: Esc or F10 steps back or closes it, and no
                // key gives orders. Keys let go still count, so that none stays held.
                if game_menu.is_open() {
                    if let WindowEvent::KeyboardInput { event: key, .. } = &event {
                        // The Keys page waiting for a key: a letter key takes the letter asked about.
                        let letter = match key.physical_key {
                            PhysicalKey::Code(code) => hotkeys::LETTER_CODES.iter().position(|&letter| letter == code).map(|index| (b'A' + index as u8) as char),
                            PhysicalKey::Unidentified(_) => None,
                        };
                        if let (Some(letter), true, true) = (letter, game_menu.capturing().is_some(), key.state == ElementState::Pressed) {
                            game_menu.capture(&mut settings, letter);
                            return;
                        }
                        if key.state == ElementState::Pressed && !key.repeat && matches!(key.physical_key, PhysicalKey::Code(KeyCode::Escape | KeyCode::F10)) {
                            let still_open = key.physical_key == PhysicalKey::Code(KeyCode::Escape) && game_menu.back();
                            if !still_open {
                                close_menu(&mut game_menu, &session);
                            }
                        }
                        return;
                    }
                }
                // With the chat box open, every key is typing, but Esc, which closes it.
                if let (Some(chat), WindowEvent::KeyboardInput { event: key, .. }) = (session.chat.as_mut().filter(|chat| chat.is_open()), &event) {
                    if key.state == ElementState::Pressed && key.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                        chat.close();
                    }
                    return;
                }
                match event {
                    WindowEvent::CloseRequested => {
                        report_vault(keep_in_vault(&mut session, VaultSave::Now));
                        target.exit();
                    }
                    WindowEvent::Resized(new_size) => {
                        renderer.resize(new_size.width, new_size.height);
                        camera.set_viewport([f64::from(new_size.width.max(1)), f64::from(new_size.height.max(1))]);
                        #[cfg(target_arch = "wasm32")]
                        window.request_redraw();
                    }
                    WindowEvent::ModifiersChanged(modifiers) => {
                        alt_held = modifiers.state().alt_key();
                        command_held = modifiers.state().super_key() || modifiers.state().control_key();
                        shift_held = modifiers.state().shift_key();
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        // With Space held, the mouse turns the camera round the middle of the view.
                        if let Some((_, moved, last)) = &mut orbit_key {
                            let (dx, dy) = (position.x - last[0], position.y - last[1]);
                            if dx != 0.0 || dy != 0.0 {
                                camera.orbit(dx * ORBIT_RADIANS_PER_PIXEL, -dy * ORBIT_DEGREES_PER_PIXEL);
                                *moved = true;
                            }
                            *last = [position.x, position.y];
                        }
                        selection.move_cursor([position.x, position.y]);
                    }
                    WindowEvent::CursorLeft { .. } => cursor_inside = false,
                    WindowEvent::CursorEntered { .. } => cursor_inside = true,
                    // Space let go while the window was elsewhere: back to the usual view.
                    WindowEvent::Focused(false) => {
                        held_move = None;
                        orbit_key = None;
                        camera.end_orbit();
                    }
                    WindowEvent::MouseWheel { delta, .. } if !response.consumed => {
                        let steps = match delta {
                            MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                            MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y / 40.0,
                        };
                        let anchor = camera.screen_to_ground(selection.cursor(), &map.heights);
                        camera.zoom(steps, anchor);
                    }
                    // A watcher selects nothing and gives no orders.
                    WindowEvent::MouseInput { .. } if watching => {}
                    // A held move goes when its button comes up, facing the way it was dragged.
                    WindowEvent::MouseInput { state: ElementState::Released, button, .. } if held_move.as_ref().is_some_and(|held| held.button == button) => {
                        let held = held_move.take().expect("just checked");
                        held.release(&session, &selection, &camera, &map, &mut feedback, clock.elapsed().as_secs_f64());
                        if button == MouseButton::Left {
                            selection.set_clock(clock.elapsed().as_secs_f64());
                            selection.finish_drag(&session.current.units, &camera, player_team(), shift_held);
                        }
                    }
                    WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } if order_drag.is_some() => {
                        let (handle, start) = order_drag.take().expect("just checked");
                        placing = None;
                        let cursor = selection.cursor();
                        if (cursor[0] - start[0]).hypot(cursor[1] - start[1]) < MIN_ORDER_DRAG_PIXELS {
                            // Barely moved, so this was a Shift-click on whatever is there.
                            selection.set_clock(clock.elapsed().as_secs_f64());
                            selection.begin_drag();
                            selection.finish_drag(&session.current.units, &camera, player_team(), shift_held);
                        } else {
                            drop_order(&session, &selection, &camera, &map, &mut feedback, &handle, window.scale_factor());
                        }
                    }
                    WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                        if let (Some(start), Some(blueprint)) = (line_start.take(), placing) {
                            let unit = map.blueprints.get(blueprint);
                            let footprint = unit.footprint;
                            let end = camera.screen_to_ground(selection.cursor(), &map.heights).map_or(start, |ground| placement_cell(ground, footprint));
                            // Deposits are never in a row, so an extractor stays where it snapped.
                            let cells = if unit.requires_deposit || unit.requires_vent { vec![start] } else { line_cells(start, end, footprint) };
                            let placed = place_structures(&session, &selection, &map, &mut feedback, blueprint, &cells, true);
                            if placed && !shift_held {
                                placing = None;
                            }
                        }
                        selection.set_clock(clock.elapsed().as_secs_f64());
                        selection.finish_drag(&session.current.units, &camera, player_team(), shift_held);
                    }
                    WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if !response.consumed => match button {
                        MouseButton::Left => {
                            if let Some(order) = armed {
                                match order {
                                    // With Shift, each click queues another, and the order stays armed.
                                    // Each goes when the button comes up, so that holding it
                                    // shows where the units end up and a drag turns them.
                                    ArmedOrder::Move => {
                                        if !shift_held {
                                            armed = None;
                                        }
                                        let now = clock.elapsed().as_secs_f64();
                                        held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Left, now, (false, shift_held, false), "The selected units cannot move", move_orders).0;
                                    }
                                    ArmedOrder::AttackMove => {
                                        if !shift_held {
                                            armed = None;
                                        }
                                        let now = clock.elapsed().as_secs_f64();
                                        held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Left, now, (true, shift_held, false), "The selected units cannot do that", right_click_orders).0;
                                    }
                                    ArmedOrder::Formation => {
                                        if !shift_held {
                                            armed = None;
                                        }
                                        let plan = if alt_held { right_click_orders } else { move_orders };
                                        let now = clock.elapsed().as_secs_f64();
                                        held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Left, now, (alt_held, shift_held, true), "The selected units cannot move", plan).0;
                                    }
                                    ArmedOrder::AttackGround => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, false, false, "Nothing selected can fire at that", attack_ground_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    // A click patrols there at once; with Shift, after what the units are doing,
                                    // and each further Shift-click joins the loop, with patrol still armed.
                                    ArmedOrder::Patrol => {
                                        if patrol_to_cursor(&session, &selection, &camera, &map, &mut feedback, shift_held) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Discharge => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, false, false, "Click an enemy to Discharge", discharge_orders) {
                                            if !shift_held {
                                                armed = None;
                                            }
                                            // It waits for the energy, so say so.
                                            let needed = map.blueprints.iter().find_map(|unit| unit.discharge).map_or(0, |discharge| discharge.energy_required.to_num::<i64>());
                                            if session.current.economy.energy < needed {
                                                feedback.show_rejected(None, &format!("Discharge is waiting for {needed} energy in store"));
                                            }
                                        }
                                    }
                                    // With Shift, it stays armed for another launch.
                                    ArmedOrder::Launch => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, false, false, "Click an enemy or the ground within the launchers' reach", launch_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Capture => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click an enemy unit or structure to capture", capture_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Repair => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click a friendly unit that is being built, damaged, or building something", repair_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Load => {
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click a transport for the selected land units to board, or a land unit for the selected transport to pick up", sim_engine::input::orders::load_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                    ArmedOrder::Unload => {
                                        let transports = ui::loaded_transports(&session.current, selection.selected());
                                        let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                        match ground {
                                            _ if transports.is_empty() => feedback.show_rejected(None, "Nothing on board: load the transport first (Ctrl+L)"),
                                            Some(point) => {
                                                armed = None;
                                                let order = SimCommand::Unload { transports, point: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])) };
                                                feedback.show_orders(std::slice::from_ref(&order), ground_point(ground, &map.heights), &map.blueprints, "");
                                                session.send(order);
                                            }
                                            None => feedback.show_rejected(None, "Click the ground to unload"),
                                        }
                                    }
                                    // With Shift, it queues and stays armed for another.
                                    ArmedOrder::Spread => {
                                        let units = mobile_units(selection.selected(), &session.current.units, &map.blueprints);
                                        let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                        match ground {
                                            _ if units.is_empty() => feedback.show_rejected(None, "No units selected that can move"),
                                            Some(point) => {
                                                if !shift_held {
                                                    armed = None;
                                                }
                                                let order = SimCommand::SpreadAttack { units, goal: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])), queued: shift_held };
                                                let (orders, held) = spare_enhancing(&session, vec![order]);
                                                let reason = if held { sim_engine::input::orders::ENHANCING_HELD } else { "" };
                                                feedback.show_orders(&orders, ground_point(ground, &map.heights), &map.blueprints, reason);
                                                for order in orders {
                                                    session.send(order);
                                                }
                                            }
                                            None => feedback.show_rejected(None, "Click the ground to attack"),
                                        }
                                    }
                                    ArmedOrder::Teleport => {
                                        let units = ui::teleporters(&session.current, selection.selected(), &map.blueprints);
                                        let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                        match ground {
                                            _ if units.is_empty() => feedback.show_rejected(None, "No units selected that can teleport"),
                                            Some(point) if ui::senses_spot(&session.current, point) => {
                                                armed = None;
                                                let order = SimCommand::Teleport { units, point: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])) };
                                                feedback.show_orders(std::slice::from_ref(&order), ground_point(ground, &map.heights), &map.blueprints, "");
                                                session.send(order);
                                            }
                                            // Stays armed, so that the player can try again.
                                            _ => feedback.show_rejected(None, "Can't teleport there: out of sight and radar"),
                                        }
                                    }
                                    ArmedOrder::Assist => {
                                        // Stays armed after a miss, so that the player can try again.
                                        if issue_planned_orders(&session, &selection, &camera, &map, &mut feedback, false, shift_held, false, "Click a friendly unit to assist", assist_orders) && !shift_held {
                                            armed = None;
                                        }
                                    }
                                }
                            } else if let Some(blueprint) = placing {
                                let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                                let pending = pending_builds(&session.current);
                                let target = placement_target(
                                    &map.placement_map(),
                                    blueprint,
                                    selection.cursor(),
                                    ground,
                                    &camera,
                                    &map.heights,
                                    &session.current.units,
                                    &pending,
                                    window.scale_factor(),
                                );
                                if let Some(cell) = target {
                                    if shift_held {
                                        // Placed on release, as one building or a row if the mouse moved.
                                        line_start = Some(cell);
                                    } else if place_structures(&session, &selection, &map, &mut feedback, blueprint, &[cell], false) {
                                        placing = None;
                                    }
                                }
                            } else {
                                // With Shift held, an order's icon can be picked up.
                                let handles = if is_match && shift_held { ui::order_handles(&session.current) } else { Vec::new() };
                                match ui::handle_under_cursor(&handles, &camera, selection.cursor(), window.scale_factor()) {
                                    Some(index) => {
                                        let handle = handles[index].clone();
                                        if let DraggableOrder::Build { task: BuildTask::Build { blueprint, .. }, .. } = handle.order {
                                            // Shows the same preview, grid, and deposits as placing a new one.
                                            placing = Some(blueprint);
                                        }
                                        order_drag = Some((handle, selection.cursor()));
                                    }
                                    None => selection.begin_drag(),
                                }
                            }
                        }
                        MouseButton::Right => {
                            line_start = None;
                            if held_move.as_ref().is_some_and(|held| held.button == MouseButton::Left) {
                                // Right-click lets a held move go without giving it.
                                held_move = None;
                            } else if order_drag.take().is_some() {
                                // Right-click cancels the drag, and the order stays where it was.
                                placing = None;
                            } else if armed.take().is_some() || placing.take().is_some() {
                                // Right-click only cancels what was armed.
                                patrol_points.clear();
                            } else if patrol_held {
                                // Each right-click while P is held is a patrol point: the first starts the
                                // patrol, and the rest join its loop.
                                let queued = shift_held || !patrol_points.is_empty();
                                if patrol_to_cursor(&session, &selection, &camera, &map, &mut feedback, queued) {
                                    patrol_points.push(Vec2Fp::ZERO);
                                }
                            } else if selection.selected().is_empty() {
                                // With nothing selected there is nothing to order, so the camera
                                // jumps to put the spot clicked in the middle of the view, at the
                                // same zoom.
                                if let Some([x, y]) = camera.screen_to_ground(selection.cursor(), &map.heights) {
                                    camera.look_at(x, y, 0.0);
                                }
                            } else {
                                // Ctrl (or Cmd) makes a move a formation move. A move goes when
                                // the button comes up, so that holding it shows where the units
                                // end up and a drag turns them; anything else goes now.
                                let now = clock.elapsed().as_secs_f64();
                                let reason = if alt_held { "The selected units cannot do that" } else { right_click_refusal(&session, &selection, &camera, &map) };
                                held_move = HeldMove::press(&session, &selection, &camera, &map, &mut feedback, MouseButton::Right, now, (alt_held, shift_held, command_held), reason, right_click_orders).0;
                            }
                        }
                        _ => {}
                    },
                    // egui claims every Tab, to move its focus, which nothing here keeps.
                    WindowEvent::KeyboardInput { event, .. } if !response.consumed || event.physical_key == PhysicalKey::Code(KeyCode::Tab) => {
                        let pressed = event.state == ElementState::Pressed;
                        // Letter keys the player moved do the work of the key they are on.
                        let physical_key = match event.physical_key {
                            PhysicalKey::Code(code) => PhysicalKey::Code(keymap.translate(code)),
                            other => other,
                        };
                        match physical_key {
                            PhysicalKey::Code(KeyCode::ArrowUp) => held_keys[0] = pressed,
                            PhysicalKey::Code(KeyCode::ArrowDown) => held_keys[1] = pressed,
                            PhysicalKey::Code(KeyCode::ArrowLeft) => held_keys[2] = pressed,
                            PhysicalKey::Code(KeyCode::ArrowRight) => held_keys[3] = pressed,
                            // Held, the mouse orbits the camera round the middle of the view, and
                            // letting go puts it back as it usually looks. A quick tap that does not
                            // move the mouse jumps to the commander, or pauses a watched match.
                            PhysicalKey::Code(KeyCode::Space) => {
                                if pressed {
                                    if orbit_key.is_none() {
                                        orbit_key = Some((Instant::now(), false, selection.cursor()));
                                    }
                                } else if let Some((since, moved, _)) = orbit_key.take() {
                                    camera.end_orbit();
                                    if !moved && since.elapsed() < SPACE_TAP {
                                        if watching {
                                            hotkey_actions.push(UiAction::TogglePause);
                                        } else if is_match {
                                            if let Some(commander) = commander_of(&session.current, &map.blueprints) {
                                                let index = session.current.units.binary_search_by_key(&commander, |unit| unit.id).expect("found in this list");
                                                let unit = &session.current.units[index];
                                                camera.look_at(raw_to_world(unit.x), raw_to_world(unit.y), 0.0);
                                                selection.select(vec![commander]);
                                            }
                                        }
                                    }
                                }
                            }
                            // A watcher's keys: pause, whose sight, speed, and ally colors. No other key
                            // gives orders.
                            PhysicalKey::Code(code) if watching => {
                                if pressed && !event.repeat {
                                    let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                                    match code {
                                        KeyCode::KeyS if command_held => hotkey_actions.push(UiAction::SaveReplay),
                                        KeyCode::BracketLeft if replay.is_some() => hotkey_actions.push(UiAction::Seek(session.current.tick.saturating_sub(ui::TIMELINE_JUMP_TICKS))),
                                        KeyCode::BracketRight if replay.is_some() => hotkey_actions.push(UiAction::Seek(session.current.tick + ui::TIMELINE_JUMP_TICKS)),
                                        KeyCode::KeyV => hotkey_actions.push(UiAction::SetView(ui::next_watch_view(watch_view))),
                                        KeyCode::Minus => hotkey_actions.push(UiAction::SetSpeed(ui::step_watch_speed(speed, false))),
                                        KeyCode::Equal => hotkey_actions.push(UiAction::SetSpeed(ui::step_watch_speed(speed, true))),
                                        KeyCode::F9 => hotkey_actions.push(UiAction::ToggleAllyColors),
                                        KeyCode::Escape | KeyCode::F10 => hotkey_actions.push(UiAction::OpenMenu),
                                        _ => {}
                                    }
                                }
                            }
                            // Esc lets a held move go without giving it.
                            PhysicalKey::Code(KeyCode::Escape) if pressed && held_move.is_some() => {
                                held_move = None;
                            }
                            PhysicalKey::Code(KeyCode::Escape) if pressed && order_drag.is_some() => {
                                order_drag = None;
                                placing = None;
                            }
                            // Esc lets go of what is armed or being placed, then of the selection,
                            // and with nothing left to let go of, opens the menu.
                            PhysicalKey::Code(KeyCode::Escape) if pressed => {
                                line_start = None;
                                let was_armed = armed.take().is_some();
                                patrol_points.clear();
                                if placing.take().is_none() && !was_armed {
                                    if selection.selected().is_empty() {
                                        if !event.repeat {
                                            hotkey_actions.push(UiAction::OpenMenu);
                                        }
                                    } else {
                                        selection.clear();
                                    }
                                }
                            }
                            PhysicalKey::Code(KeyCode::F10) if pressed && !event.repeat => hotkey_actions.push(UiAction::OpenMenu),
                            // Ctrl (or Cmd) + S saves a replay of the match so far.
                            PhysicalKey::Code(KeyCode::KeyS) if pressed && command_held && is_match => {
                                if !event.repeat {
                                    hotkey_actions.push(UiAction::SaveReplay);
                                }
                            }
                            // Ctrl (or Cmd) + P stops the clock. Its release is not a patrol tap.
                            PhysicalKey::Code(KeyCode::KeyP) if pressed && command_held && is_match => {
                                if !event.repeat {
                                    pause_chord = true;
                                    toggle_pause(&session);
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyP) if !pressed && pause_chord => pause_chord = false,
                            PhysicalKey::Code(KeyCode::KeyP) => {
                                if pressed {
                                    patrol_held = true;
                                } else {
                                    patrol_held = false;
                                    if !patrol_points.is_empty() {
                                        // Points were placed while it was held: the patrol is already under way.
                                        patrol_points.clear();
                                    } else if ui::has_mobile_units(&session.current, selection.selected()) {
                                        // A tap, with no points placed while holding it.
                                        armed = Some(ArmedOrder::Patrol);
                                        placing = None;
                                        line_start = None;
                                    } else if selection.selected().is_empty() {
                                        feedback.show_rejected(None, "No units selected");
                                    } else {
                                        feedback.show_rejected(None, "Not available for this selection");
                                    }
                                }
                            }
                            // Control or Command saves a group, and the number alone brings it back.
                            PhysicalKey::Code(code) if pressed && !event.repeat && is_match && hotkeys::group_for(code).is_some() => {
                                let group = hotkeys::group_for(code).expect("just checked");
                                if command_held {
                                    if selection.selected().is_empty() {
                                        // Saving nothing means forgetting what was saved.
                                        if control_groups.clear(group) {
                                            feedback.set_label(MarkerKind::Move, format!("Group {group} cleared"));
                                        } else {
                                            feedback.show_rejected(None, &format!("Group {group} is already empty"));
                                        }
                                    } else {
                                        control_groups.store(group, selection.selected());
                                        feedback.set_label(MarkerKind::Move, format!("Group {group} saved: {} units", selection.selected().len()));
                                    }
                                } else {
                                    let members = control_groups.recall(group, &session.current.units).to_vec();
                                    if members.is_empty() {
                                        feedback.show_rejected(None, &format!("Group {group} is empty"));
                                    } else {
                                        // Pressing the key again straight away jumps the camera to the group.
                                        if control_groups.recalled_twice(group, clock.elapsed().as_secs_f64()) {
                                            if let Some([x, y]) = group_center(&members, &session.current.units) {
                                                camera.look_at(x, y, 0.0);
                                            }
                                        }
                                        selection.select(members);
                                        armed = None;
                                        placing = None;
                                        line_start = None;
                                        patrol_points.clear();
                                    }
                                }
                            }
                            // Ctrl+A selects the whole army: every unit that fights, or every unit if none does.
                            PhysicalKey::Code(KeyCode::KeyA) if pressed && !event.repeat && command_held && is_match && !watching => {
                                selection.select_all(&session.current.units, player_team());
                                armed = None;
                                placing = None;
                                line_start = None;
                                patrol_points.clear();
                            }
                            // Ctrl+C arms a capture.
                            PhysicalKey::Code(KeyCode::KeyC) if pressed && !event.repeat && command_held && is_match => {
                                if ui::has_mobile_builders(&session.current, selection.selected(), &map.blueprints) {
                                    armed = Some(ArmedOrder::Capture);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                } else {
                                    feedback.show_rejected(None, "No builders selected");
                                }
                            }
                            // Ctrl+T arms a teleport, and Ctrl+K starts or stops a self-destruct.
                            // Ctrl+L loads land units into transports, at once with both selected.
                            PhysicalKey::Code(KeyCode::KeyL) if pressed && !event.repeat && command_held && is_match => {
                                if start_load(&session, &selection, &map, &mut feedback) {
                                    armed = Some(ArmedOrder::Load);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyU) if pressed && !event.repeat && command_held && is_match => {
                                if sim_engine::input::orders::selected_transports(selection.selected(), &session.current.units, &map.blueprints).is_empty() {
                                    feedback.show_rejected(None, "No transports selected");
                                } else if ui::loaded_transports(&session.current, selection.selected()).is_empty() {
                                    feedback.show_rejected(None, "Nothing on board: load the transport first (Ctrl+L)");
                                } else {
                                    armed = Some(ArmedOrder::Unload);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                            }
                            // Ctrl+F arms a spread attack, beside attack-move's F.
                            PhysicalKey::Code(KeyCode::KeyF) if pressed && !event.repeat && command_held && is_match => {
                                if ui::has_mobile_units(&session.current, selection.selected()) {
                                    armed = Some(ArmedOrder::Spread);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                } else {
                                    feedback.show_rejected(None, "No units selected that can move");
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyT) if pressed && !event.repeat && command_held && is_match => {
                                if ui::teleporters(&session.current, selection.selected(), &map.blueprints).is_empty() {
                                    feedback.show_rejected(None, "No units selected that can teleport");
                                } else {
                                    armed = Some(ArmedOrder::Teleport);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                            }
                            PhysicalKey::Code(KeyCode::KeyK) if pressed && !event.repeat && command_held && is_match => {
                                let own: Vec<SimId> = selection
                                    .selected()
                                    .iter()
                                    .copied()
                                    .filter(|id| session.current.units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| session.current.units[index].team == player_team() && !session.current.units[index].ally))
                                    .collect();
                                if own.is_empty() {
                                    feedback.show_rejected(None, "No units selected");
                                } else {
                                    let order = SimCommand::SelfDestruct { units: own };
                                    feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                    session.send(order);
                                }
                            }
                            // F1 reads the status out to a screen reader, for players who turned it on.
                            PhysicalKey::Code(KeyCode::F1) if pressed && !event.repeat && is_match && settings.announcements => {
                                let kinds = sim_engine::announcer::kinds_of(&session.current, selection.selected());
                                let latest = alerts.feed().last().map(|alert| alert.text.as_str());
                                announcer.say(sim_engine::announcer::status(&session.current.economy, &map.blueprints, &kinds, latest));
                            }
                            PhysicalKey::Code(KeyCode::F9) if pressed && !event.repeat => {
                                ally_colors = ally_colors.toggled();
                                feedback.set_label(MarkerKind::Move, ally_colors.name().to_string());
                            }
                            PhysicalKey::Code(KeyCode::F8) if pressed && !event.repeat => {
                                let wanted = !renderer.bloom();
                                let on = renderer.set_bloom(wanted);
                                settings.bloom = on;
                                applied_bloom = Some(on);
                                let text = match (wanted, on) {
                                    (true, true) => "Bloom on",
                                    (true, false) => "Bloom is not available on this graphics card",
                                    _ => "Bloom off",
                                };
                                feedback.set_label(MarkerKind::Move, text.to_string());
                            }
                            // Enter opens the chat box, to the team, or with Shift or no allies, to everyone.
                            PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter) if pressed && !event.repeat && session.chat.is_some() => {
                                if let Some(chat) = session.chat.as_mut() {
                                    chat.open(!shift_held);
                                }
                                // Keys held now come up while typing, where they are not seen.
                                held_keys = [false; 4];
                                patrol_held = false;
                                if orbit_key.take().is_some() {
                                    camera.end_orbit();
                                }
                            }
                            // H pings the spot under the pointer, on the ground or the minimap.
                            PhysicalKey::Code(KeyCode::KeyH) if pressed && !event.repeat && !command_held && session.chat.is_some() => {
                                use sim_engine::net::protocol::MarkKind;
                                let kind = if alt_held { MarkKind::Attack } else if shift_held { MarkKind::Help } else { MarkKind::Look };
                                let spot = sim_engine::minimap::pointed_at(&egui_context, &map.heights).or_else(|| camera.screen_to_ground(selection.cursor(), &map.heights));
                                let status = session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())).unwrap_or_default();
                                if let (Some(chat), Some([x, y])) = (session.chat.as_mut(), spot) {
                                    chat.ping(kind, [x.clamp(0.0, map.map_units), y.clamp(0.0, map.map_units)], &status);
                                }
                            }
                            // N builds what is in its slot of the build bar shown, and mutes otherwise.
                            PhysicalKey::Code(KeyCode::KeyN) if pressed && !event.repeat && !command_held => {
                                match ui::hotkey_action(&session.current, selection.selected(), &map.blueprints, 'N', ui::build_tiers(&egui_context), placing) {
                                    Some(action) => hotkey_actions.push(ui::with_shift(action, shift_held, &map.blueprints)),
                                    None => settings.toggle_mute(),
                                }
                            }
                            // - and = build what is in their slots of the bar shown, and set the volume otherwise.
                            PhysicalKey::Code(code @ (KeyCode::Minus | KeyCode::Equal)) if pressed && !command_held => {
                                let letter = hotkeys::letter_for(code).expect("both are panel keys");
                                match ui::hotkey_action(&session.current, selection.selected(), &map.blueprints, letter, ui::build_tiers(&egui_context), placing) {
                                    Some(action) => hotkey_actions.push(ui::with_shift(action, shift_held, &map.blueprints)),
                                    None if code == KeyCode::Minus => settings.quieter(),
                                    None => settings.louder(),
                                }
                            }
                            // Tab looks at the latest battlefield alert's place, and on each press
                            // after, the one before.
                            PhysicalKey::Code(KeyCode::Tab) if pressed && !command_held && is_match => {
                                if let Some([x, y]) = alerts.jump() {
                                    camera.look_at(x, y, 0.0);
                                } else {
                                    feedback.set_label(MarkerKind::Rejected, "No alerts to look at".to_string());
                                }
                            }
                            // ` shows the next tech level in the build bars.
                            PhysicalKey::Code(KeyCode::Backquote) if pressed && !event.repeat && !command_held => {
                                ui::cycle_build_tiers(&egui_context, &session.current, selection.selected(), &map.blueprints);
                            }
                            // Command and Control belong to the system: Command-Q must not start a factory.
                            PhysicalKey::Code(code) if pressed && !event.repeat && !command_held => {
                                if let Some(letter) = hotkeys::letter_for(code) {
                                    match ui::hotkey_action(&session.current, selection.selected(), &map.blueprints, letter, ui::build_tiers(&egui_context), placing) {
                                        Some(action) => hotkey_actions.push(ui::with_shift(action, shift_held, &map.blueprints)),
                                        None if selection.selected().is_empty() => feedback.show_rejected(None, "No units selected"),
                                        None => feedback.show_rejected(None, "Not available for this selection"),
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    WindowEvent::RedrawRequested => {
                        let size = window.inner_size();
                        if size.width == 0 || size.height == 0 {
                            return;
                        }
                        if camera.viewport() != [f64::from(size.width), f64::from(size.height)] {
                            renderer.resize(size.width, size.height);
                            camera.set_viewport([f64::from(size.width), f64::from(size.height)]);
                        }

                        let now = Instant::now();
                        let frame_time = now - last_frame;
                        last_frame = now;
                        let dt = frame_time.as_secs_f64().min(0.1);

                        // Settings changed in the menu or by a key: into effect, then kept. Not
                        // while a mouse button is down, so a slider being dragged neither saves
                        // on every step nor resizes the interface under the pointer.
                        if !egui_context.input(|input| input.pointer.any_down()) {
                            if ui_scale != settings.ui_scale {
                                // Panels laid out at the old size would keep its widths, and wrap.
                                egui_context.memory_mut(egui::Memory::reset_areas);
                            }
                            ui_scale = settings.ui_scale;
                            if settings != saved_settings {
                                if keep_settings {
                                    settings::save(&settings);
                                }
                                saved_settings = settings.clone();
                            }
                        }
                        if applied_quality != Some(settings.quality) {
                            renderer.set_quality(settings.quality.quality());
                            applied_quality = Some(settings.quality);
                        }
                        if applied_bloom != Some(settings.bloom) {
                            settings.bloom = renderer.set_bloom(settings.bloom);
                            applied_bloom = Some(settings.bloom);
                        }
                        egui_context.set_zoom_factor(ui_scale);
                        if settings.keys != applied_keys {
                            keymap = settings.keymap();
                            hotkeys::show_keymap(keymap);
                            applied_keys = settings.keys.clone();
                        }

                        // Take the snapshots whose time has come. The frame draws between the last two.
                        if let Some(driver) = session.driver.as_ref() {
                            let mut arrived = false;
                            #[cfg(not(target_arch = "wasm32"))]
                            if let Some(figures) = &replay_figures {
                                for (second, stats) in figures.try_iter() {
                                    observer_history.insert(second, stats);
                                }
                            }
                            session.playback.frame(now - clock);
                            while let Some(snapshot) = driver.try_snapshot() {
                                let tick = snapshot.tick;
                                session.playback.arrived(snapshot, tick);
                            }
                            // A watched match sped up has ticks closer together.
                            let interval = TICK_DURATION / driver.speed();
                            while let Some(snapshot) = session.playback.take(interval) {
                                // For the observer's graph, and the summary at the end of a match.
                                observer_history.note(&snapshot);
                                if settings.world_tally {
                                    if let Some(tally) = session.tally.as_mut() {
                                        tally.note(&snapshot);
                                    }
                                }
                                session.previous = std::mem::replace(&mut session.current, snapshot);
                                arrived = true;
                            }
                            // After a seek, nothing moves between the snapshots either side of it.
                            if arrived && session.current.tick.abs_diff(session.previous.tick) > 1 {
                                session.previous = Arc::clone(&session.current);
                            }
                            if arrived {
                                match (&session.current.fog, map.fog_side) {
                                    (Some(fog), _) => {
                                        renderer.update_fog(fog);
                                        fog_cleared = false;
                                    }
                                    // Seeing everything: no fog anywhere.
                                    (None, Some(side)) if !fog_cleared => {
                                        renderer.update_fog(&vec![u8::MAX; side * side]);
                                        fog_cleared = true;
                                    }
                                    (None, _) => {}
                                }
                                let units = &session.current.units;
                                world_scene.motion.retain(|id| units.binary_search_by_key(id, |unit| unit.id).is_ok());
                            }
                        }
                        selection.retain_alive(&session.current.units);
                        let alpha = session.playback.alpha();

                        let mut pan_x = f64::from(u8::from(held_keys[3])) - f64::from(u8::from(held_keys[2]));
                        let mut pan_y = f64::from(u8::from(held_keys[0])) - f64::from(u8::from(held_keys[1]));
                        // The window's edges pan too, if the player wants, but not under the menu,
                        // while selecting, orbiting, or dragging an order.
                        if settings.edge_scroll && !game_menu.is_open() && orbit_key.is_none() && order_drag.is_none() && selection.drag_box().is_none() && window.has_focus() {
                            let [edge_x, edge_y] = settings::edge_pan(selection.cursor(), camera.viewport(), window.scale_factor(), cursor_inside);
                            if pan_x == 0.0 && pan_y == 0.0 {
                                (pan_x, pan_y) = (edge_x, edge_y);
                            }
                        }
                        let pan_speed = f64::from(settings.pan_speed);
                        camera.pan(pan_x * pan_speed, pan_y * pan_speed, dt);

                        // Test runs follow a fixed zoom sweep, with the commander selected
                        // so that screenshots show the build menu.
                        let mut progress = None;
                        if let Some(test) = autotest.as_mut() {
                            if testing_scenario && test.started.is_none() {
                                if let Some(driver) = &session.driver {
                                    driver.set_paused(false);
                                }
                            }
                            let started = *test.started.get_or_insert(now);
                            let fraction = ((now - started).as_secs_f64() / test.duration.as_secs_f64()).min(1.0);
                            if test.look_at.is_none() && !entrance_camera {
                                camera.set_altitude(Autotest::altitude_at(fraction, camera.min_altitude(), camera.max_altitude()));
                            }
                            progress = Some(fraction);
                            if is_match && !autotest_selected {
                                if let Some(commander) = commander_of(&session.current, &map.blueprints) {
                                    selection.select(vec![commander]);
                                    autotest_selected = true;
                                }
                            }
                        }
                        // The match's opening, once there is a first snapshot to land the
                        // commanders of: it moves the camera, and lets the match begin when done.
                        if entrance_pending && !session.current.units.is_empty() {
                            entrance_pending = false;
                            let followed = if watching { None } else { commander_of(&session.current, &map.blueprints) };
                            let is_commander = |unit: &sim_engine::sim::world::UnitView| unit.blueprint != u16::MAX && map.blueprints.get(BlueprintId(unit.blueprint)).is_commander();
                            entrance = Planetfall::new(&session.current, is_commander, &map.heights, followed, [map.map_units / 2.0; 2]);
                            entrance_camera = entrance.is_some();
                        }
                        if let Some(opening) = entrance.as_mut() {
                            // Pictures of it are taken a fifteenth of a second apart, however slow the drawing.
                            opening.advance(if options.entrance_capture.is_some() { 1.0 / 15.0 } else { dt });
                            if session.online.is_some() {
                                opening.track(&session.current, &map.heights);
                            }
                            if let Some(shot) = opening.shot(&camera, opening_view).filter(|_| entrance_camera) {
                                camera.look_at(shot.focus[0], shot.focus[1], shot.altitude);
                                camera.set_view(shot.yaw, Some(shot.pitch));
                            }
                        }
                        // Handed back: the usual view where the match always started, and the clock running.
                        if entrance_camera && entrance.as_ref().is_none_or(Planetfall::camera_done) {
                            entrance_camera = false;
                            camera.end_orbit();
                            camera.look_at(opening_view[0], opening_view[1], opening_view[2]);
                        }
                        if entrance_held && !entrance_pending && !entrance_camera {
                            entrance_held = false;
                            if let Some(driver) = &session.driver {
                                driver.set_paused(false);
                            }
                        }
                        if entrance.as_ref().is_some_and(Planetfall::finished) {
                            entrance = None;
                        }
                        // The Heavy Artillery Installation shakes the view as it fires, zoomed in beside it.
                        if jolt_tick != Some(session.current.tick) {
                            jolt_tick = Some(session.current.tick);
                            let jolt = sim_engine::render::shake::artillery_jolt(&session.previous, &session.current, &map.blueprints, camera.focus(), camera.zoom_from_closest());
                            if jolt > 0.0 && settings.screen_shake {
                                camera.jolt(jolt);
                            }
                        }
                        camera.update(dt, &map.heights);
                        feedback.update(dt);

                        // Sound follows what is really happening in view.
                        let commander = commander_of(&session.current, &map.blueprints).and_then(|id| {
                            let index = session.current.units.binary_search_by_key(&id, |unit| unit.id).ok()?;
                            Some((id, session.current.units[index].health_permille))
                        });
                        let attacked = is_match && attack_alarm.update(commander, dt);
                        // Battlefield alerts, once for each new snapshot, aged every frame.
                        alerts.age(dt);
                        let mut alert_chime = false;
                        if is_match && !watching && alerts_tick != Some(session.current.tick) {
                            alerts_tick = Some(session.current.tick);
                            alert_chime = alerts.observe(&session.previous, &session.current, player_team(), &map.blueprints, commander.map(|(id, _)| id));
                        }
                        // New alert lines, and the commander's alarm, read out to a screen reader.
                        let new_lines = alerts.take_new_lines();
                        if settings.announcements {
                            if attacked {
                                announcer.say("Commander under attack".to_string());
                            }
                            for line in new_lines {
                                announcer.say(line);
                            }
                        }
                        // Chat and pings from the other players of an online match.
                        let mut chat_cue = None;
                        if let (Some(chat), Some(status)) = (session.chat.as_mut(), session.online.as_ref()) {
                            chat.age(dt);
                            let status = status.lock().map(|status| status.clone()).unwrap_or_default();
                            let news = chat.listen(&status, settings.chat_from, map.map_units);
                            for at in news.places {
                                alerts.note_place(at);
                            }
                            if settings.announcements {
                                news.lines.into_iter().for_each(|line| announcer.say(line));
                            }
                            chat_cue = news.cue;
                        }
                        let cancelled = session.current.orders_cancelled;
                        if cancelled > cancelled_seen {
                            feedback.show_rejected(None, "Can't reach there: order cancelled");
                        }
                        // A new match starts counting again.
                        cancelled_seen = cancelled;
                        let picked = selection.take_picked();
                        if let Some(sound) = &sound {
                            if picked {
                                sound.play_select();
                            }
                            // One soft cue for each click that ordered something, or was refused.
                            if let Some(kind) = feedback.take_cue() {
                                sound.play(audio::SoundEvent { sound: audio::OneShot::Order(order_cue(kind)), gain: settings.interface_gain(), pan: 0.0 });
                            }
                            let viewport = camera.viewport();
                            movement.update(&session.current);
                            // Where a unit is across the screen, from -1 at the left to 1 at the right, if on it.
                            let across = |unit: &sim_engine::sim::world::UnitView| {
                                camera
                                    .world_to_screen([raw_to_world(unit.x), raw_to_world(unit.y), raw_to_world(unit.z)])
                                    .filter(|at| (0.0..=viewport[0]).contains(&at[0]) && (0.0..=viewport[1]).contains(&at[1]))
                                    .map(|at| (at[0] / viewport[0] * 2.0 - 1.0) as f32)
                            };
                            // The water in view, from a grid of points over the screen.
                            const WATER_GRID: usize = 7;
                            let mut points = Vec::with_capacity(WATER_GRID * WATER_GRID);
                            for column in 0..WATER_GRID {
                                for row in 0..WATER_GRID {
                                    let screen = [viewport[0] * (column as f64 + 0.5) / WATER_GRID as f64, viewport[1] * (row as f64 + 0.5) / WATER_GRID as f64];
                                    if let Some(ground) = camera.screen_to_ground(screen, &map.heights) {
                                        let wet = map.heights.height_at(ground[0], ground[1]) < f64::from(map.water_level);
                                        points.push(((screen[0] / viewport[0] * 2.0 - 1.0) as f32, wet));
                                    }
                                }
                            }
                            // Where a point is across the screen, held to the edges, and whether it is on it.
                            let point = |x: i32, y: i32, z: Option<i32>| {
                                let (world_x, world_y) = (raw_to_world(x), raw_to_world(y));
                                let height = z.map_or_else(|| map.heights.height_at(world_x, world_y), raw_to_world);
                                camera.world_to_screen([world_x, world_y, height]).map(|at| {
                                    let on_screen = (0.0..=viewport[0]).contains(&at[0]) && (0.0..=viewport[1]).contains(&at[1]);
                                    (((at[0] / viewport[0]) * 2.0 - 1.0).clamp(-1.0, 1.0) as f32, on_screen)
                                })
                            };
                            let listener = audio::Listener { zoom: camera.zoom_from_closest(), across: &across, water: audio::water_view(&points), point: &point, focus: camera.focus() };
                            let mut beds = audio::scene_levels(&session.current, &movement, &map.blueprints, &listener);
                            for bed in &mut beds {
                                bed.level *= settings.ambience_gain();
                            }
                            sound.set_beds(&beds);
                            if heard_tick != Some(session.current.tick) {
                                for mut event in audio::scene_events(&session.previous, &session.current, &map.blueprints, &listener) {
                                    event.gain *= settings.effects_gain();
                                    sound.play(event);
                                }
                                fight_heat.observe(&session.previous, &session.current);
                                heard_tick = Some(session.current.tick);
                            }
                            sound.set_volume(settings.master_gain());
                            // The score plays through a match, and fades away once it is over.
                            let heat = fight_heat.update(dt as f32);
                            let music = if is_match && session.current.match_result.is_none() { settings.music_gain() } else { 0.0 };
                            sound.set_music(music, heat);
                            if attacked {
                                sound.play_alarm();
                            }
                            match chat_cue {
                                Some(sim_engine::chat::Cue::Ping) if !attacked && !alert_chime => sound.play(audio::SoundEvent { sound: audio::OneShot::Alert, gain: settings.alerts_gain(), pan: 0.0 }),
                                Some(sim_engine::chat::Cue::Line) => sound.play(audio::SoundEvent { sound: audio::OneShot::Order(audio::Cue::Support), gain: settings.interface_gain(), pan: 0.0 }),
                                _ => {}
                            }
                            if alert_chime && !attacked {
                                sound.play(audio::SoundEvent { sound: audio::OneShot::Alert, gain: settings.alerts_gain(), pan: 0.0 });
                            }
                        }
                        if selection.selected().is_empty() {
                            armed = None;
                            if !patrol_held {
                                patrol_points.clear();
                            }
                        }

                        // Screenshots show one of each marker and a queue of builds, since test runs have no clicks.
                        let mut demo_snapshot = None;
                        if let (Some(test), Some(fraction)) = (autotest.as_ref(), progress) {
                            if test.capture_dir.is_some() && test.look_at.is_none() && test.capture_points.first().is_some_and(|&point| fraction >= point) {
                                let mut snapshot = (*session.current).clone();
                                let own: Vec<SimId> = snapshot.units.iter().filter(|unit| unit.team == player_team()).map(|unit| unit.id).collect();
                                if let Some(commander) = commander_of(&snapshot, &map.blueprints) {
                                    let index = snapshot.units.binary_search_by_key(&commander, |unit| unit.id).expect("found in this list");
                                    let (x, y, z) = (snapshot.units[index].x, snapshot.units[index].y, snapshot.units[index].z);
                                    let reach = (camera.altitude() * 0.15 * 4096.0) as i32;
                                    let queued = |dx: i32, dy: i32, width: i32| PlanStep {
                                        kind: PlanStepKind::Build,
                                        x: x + dx * reach,
                                        y: y + dy * reach,
                                        z,
                                        pending_width: width << 12,
                                    };
                                    let steps = vec![queued(1, 1, 0), queued(3, 1, 60), queued(3, -1, 20), queued(1, -2, 20)];
                                    snapshot.plans.retain(|plan| plan.id != commander);
                                    let at = snapshot.plans.partition_point(|plan| plan.id < commander);
                                    snapshot.plans.insert(at, UnitPlanView { id: commander, steps });
                                    // And a shield dome over the commander, at two-thirds strength.
                                    let (radius, height) = map.blueprints.get(map.blueprints.id("shield_generator")).shield.map_or((0, 0), |shield| (shield.radius.to_bits(), shield.height.to_bits()));
                                    let ground = z - snapshot.units[index].radius;
                                    snapshot.shields.push(ShieldView { id: commander, team: player_team(), center: [x, y, ground], radius, height, health_permille: 660, up: true, recharging: 0 });
                                    // Two overlapping radars and a deep scan array, for the coverage outline far out, and
                                    // a few blips beyond them.
                                    let unit = |value: i32| value << 12;
                                    snapshot.sensor_ranges = vec![
                                        SensorRangeView { center: [x, y], radar: unit(1_600), deep_scan: unit(400) },
                                        SensorRangeView { center: [x + unit(1_800), y + unit(600)], radar: unit(1_600), deep_scan: 0 },
                                        SensorRangeView { center: [x + unit(900), y - unit(900)], radar: unit(2_400), deep_scan: unit(800) },
                                    ];
                                    snapshot.blips = (0..6).map(|index| [x + unit(2_600 + 120 * index), y + unit(300 * (index % 3)), ground]).collect();
                                }
                                // Early screenshots show true colors, and later ones the selection's trails.
                                if fraction >= 0.2 {
                                    selection.select(own);
                                } else {
                                    selection.clear();
                                }
                                demo_snapshot = Some(Arc::new(snapshot));
                                quick_select.expand("Land Factory");
                                // Place a generator at the middle of the screen, to show the preview and grid.
                                selection.move_cursor([camera.viewport()[0] * 0.55, camera.viewport()[1] * 0.3]);
                                if fraction >= 0.4 {
                                    // Zoomed out, show how extractors find deposits.
                                    placing = Some(map.blueprints.id("mass_extractor"));
                                    line_start = None;
                                } else {
                                    placing = Some(map.blueprints.id("power_generator"));
                                    let anchor = [camera.viewport()[0] * 0.3, camera.viewport()[1] * 0.3];
                                    line_start = camera.screen_to_ground(anchor, &map.heights).map(|ground| placement_cell(ground, 1));
                                }
                                let kinds = [
                                    MarkerKind::Move,
                                    MarkerKind::AttackMove,
                                    MarkerKind::Attack,
                                    MarkerKind::Support,
                                    MarkerKind::Rally,
                                    MarkerKind::Build,
                                    MarkerKind::Rejected,
                                ];
                                let focus = camera.focus();
                                for (index, kind) in kinds.into_iter().enumerate() {
                                    let x = focus[0] + (index as f64 - 3.0) * camera.altitude() * 0.12;
                                    feedback.add_marker(kind, [x, focus[1], map.heights.height_at(x, focus[1])], None);
                                }
                                feedback.set_label(MarkerKind::AttackMove, "Attack-move: 12 units".to_string());
                            }
                        }

                        // The match kept in the replay vault every so often, and once it ends.
                        report_vault(keep_in_vault(&mut session, VaultSave::WhenDue));
                        // The interface.
                        let mut actions = std::mem::take(&mut hotkey_actions);
                        // What a screen reader did to the mirrored menu, for egui.
                        #[cfg(target_arch = "wasm32")]
                        if let Some(mirror) = &mut menu_mirror {
                            for request in mirror.take_requests() {
                                egui_state.egui_input_mut().events.push(egui::Event::AccessKitActionRequest(request));
                            }
                        }
                        let raw_input = egui_state.take_egui_input(&window);
                        let mut summary_title = None;
                        camera.set_pixels_per_point(window.scale_factor());
                        // Points on the interface, which the interface size scales.
                        let pixels_per_point = window.scale_factor() as f32 * ui_scale;
                        let snapshot = demo_snapshot.unwrap_or_else(|| Arc::clone(&session.current));
                        let selected = selection.selected().to_vec();
                        if let Some(tutorial) = tutorial.as_mut() {
                            tutorial.update(&sim_engine::tutorial::Seen { snapshot: &snapshot, selected: &selected, db: &map.blueprints, focus: camera.focus(), altitude: camera.altitude() });
                        }
                        let mut tutorial_actions = Vec::new();
                        let mut campaign_actions = Vec::new();
                        let mut trails = if is_match { ui::build_trails(&session.previous, &snapshot, alpha, &selected) } else { Vec::new() };
                        ui::estimate_arrivals(&mut trails, &snapshot, &map.blueprints);
                        orders_view_strength = if shift_held {
                            1.0
                        } else {
                            (f64::from(orders_view_strength) - dt / ORDERS_FADE_SECONDS).max(0.0) as f32
                        };
                        if is_match && orders_view_strength > 0.0 {
                            trails.extend(ui::other_units_trails(&session.previous, &snapshot, alpha, &selected, orders_view_strength));
                        }
                        let beams = if is_match { links::work_beams(&session.previous, &snapshot, alpha) } else { Vec::new() };
                        let beam_time = clock.elapsed().as_secs_f64();
                        let pending = match &order_drag {
                            Some((handle, _)) => pending_without(pending_builds(&snapshot), handle),
                            None => pending_builds(&snapshot),
                        };
                        // Icons for moving orders, while Shift shows them.
                        let handles = if is_match && orders_view_strength > 0.0 { ui::order_handles(&snapshot) } else { Vec::new() };
                        let can_grab = shift_held && armed.is_none() && placing.is_none() && order_drag.is_none();
                        let hovered_handle = if can_grab { ui::handle_under_cursor(&handles, &camera, selection.cursor(), window.scale_factor()) } else { None };
                        let cursor_ground = camera.screen_to_ground(selection.cursor(), &map.heights);
                        let placement_spot = placing.and_then(|blueprint| {
                            placement_target(&map.placement_map(), blueprint, selection.cursor(), cursor_ground, &camera, &map.heights, &snapshot.units, &pending, window.scale_factor())
                        });
                        let grid_lines = placement_spot
                            .map(|cell| {
                                let height = deposit_position(cell, &map.heights)[2];
                                ui::placement_grid_lines(cell, f64::from(TERRAIN_CELL_UNITS), height, map.cells_per_side)
                            })
                            .unwrap_or_default();
                        // While placing an extractor, mark the deposits it can go on.
                        // A geothermal plant marks the free vents the same way.
                        let extractor = placing.filter(|blueprint| {
                            let unit = map.blueprints.get(*blueprint);
                            unit.requires_deposit || unit.requires_vent
                        });
                        let site_footprint = extractor.map_or(1, |blueprint| map.blueprints.get(blueprint).footprint);
                        let open_sites: Vec<(u32, u32)> =
                            extractor.map_or_else(Vec::new, |blueprint| free_deposits(&map.placement_map(), blueprint, &snapshot.units, &pending));
                        let open_deposits: Vec<[f64; 3]> = open_sites.iter().map(|&cell| site_position(cell, site_footprint, &map.heights)).collect();
                        let snapped_deposit = placement_spot.filter(|cell| open_sites.contains(cell)).map(|cell| site_position(cell, site_footprint, &map.heights));
                        let group_rows = control_groups.in_use(&snapshot.units);
                        let game_paused = session.driver.as_ref().is_some_and(SimDriver::is_paused);
                        if selection.selected() != last_selected.as_slice() {
                            ui::reset_build_tiers(&egui_context);
                            last_selected = selection.selected().to_vec();
                        }
                        let nuclear_missiles = ui::nuclear_missiles(&session.previous.projectiles, &snapshot.projectiles, alpha);
                        let player_palette = session.colors.shown(ally_colors);
                        let opening_time = entrance.as_ref().filter(|_| entrance_camera).map(Planetfall::time);
                        let menu_options = MenuOptions {
                            can_save_replay: is_match && !watching,
                            can_restart: is_match && !watching && tutorial.is_none() && campaign.is_none() && session.online.is_none(),
                            confirm_leave: is_match && !watching && snapshot.match_result.is_none(),
                            bloom_supported: renderer.bloom_supported(),
                            has_sound: sound.is_some(),
                            in_browser: cfg!(target_arch = "wasm32"),
                            has_vault: cfg!(not(target_arch = "wasm32")),
                        };
                        let mut menu_actions = Vec::new();
                        let output = egui_context.run_pass(raw_input, |ctx| {
                            player_palette.clone().store(ctx);
                            if session.chat.as_ref().is_none_or(|chat| !chat.is_open()) {
                                ui::release_keyboard_focus(ctx);
                            }
                            // While the match opens, only its titles: the interface comes after.
                            if let Some(time) = opening_time {
                                ui::planetfall_overlay(ctx, time, planetfall::CAMERA_SECONDS, &map_name);
                                return;
                            }
                            ui::draw_map_frame(ctx, &camera, &map.heights, pixels_per_point);
                            ui::draw_deposit_markers(ctx, &camera, &map.heights, &map.deposits, &map.vents, pixels_per_point);
                            ui::draw_landmarks(ctx, &camera, &map.heights, &map.landmarks, pixels_per_point);
                            ui::placement_grid(ctx, &camera, &grid_lines, f64::from(TERRAIN_CELL_UNITS), pixels_per_point);
                            ui::deposit_highlights(ctx, &camera, &open_deposits, snapped_deposit, pixels_per_point);
                            ui::pending_build_outlines(ctx, &camera, &pending, pixels_per_point);
                            ui::distant_selection_markers(ctx, &camera, &snapshot, &selected, pixels_per_point);
                            ui::draw_interceptions(ctx, &camera, &snapshot.interceptions, pixels_per_point);
                            ui::draw_decoys(ctx, &camera, &snapshot.decoys, pixels_per_point);
                            ui::draw_teleports(ctx, &camera, &map.heights, &snapshot.teleports, pixels_per_point);
                            ui::draw_exotic(ctx, &camera, &map.heights, &snapshot, pixels_per_point);
                            // The kinds of range toggled on, for all the viewer's units.
                            let overlay_team = if watching { watch_view } else { viewer };
                            if overlay_cache.0 != (snapshot.tick, range_toggles, overlay_team) {
                                overlay_cache = ((snapshot.tick, range_toggles, overlay_team), ui::overlay_ranges(&snapshot, overlay_team, &range_toggles, &map.blueprints));
                            }
                            ui::draw_range_outlines(ctx, &camera, &map.heights, &overlay_cache.1, ui::RingStyle::Faint, pixels_per_point);
                            // What the structure being placed will reach, around where it would go.
                            if let (Some(blueprint), Some(cell)) = (placing, placement_spot) {
                                let unit = map.blueprints.get(blueprint);
                                let ranges = ui::placement_ranges(unit);
                                if !ranges.is_empty() {
                                    let center = site_position(cell, unit.footprint, &map.heights);
                                    ui::draw_placement_ranges(ctx, &camera, &map.heights, [center[0], center[1]], &ranges, pixels_per_point);
                                }
                            }
                            // What the selection reaches, while nothing is being placed.
                            if placing.is_none() {
                                let ranges = ui::selection_ranges(&snapshot, &selected, &map.blueprints);
                                ui::draw_range_outlines(ctx, &camera, &map.heights, &ranges, ui::RingStyle::Labelled, pixels_per_point);
                            }
                            ui::draw_blips(ctx, &camera, &snapshot.blips, pixels_per_point);
                            ui::draw_nuclear_missiles(ctx, &camera, &nuclear_missiles, pixels_per_point);
                            ui::order_trails(ctx, &camera, &trails, pixels_per_point);
                            match &order_drag {
                                Some((handle, _)) => {
                                    ui::draw_dragged_order(ctx, &camera, handle, selection.cursor(), pixels_per_point);
                                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                }
                                None => ui::draw_order_handles(ctx, &camera, &handles, hovered_handle, orders_view_strength, pixels_per_point),
                            }
                            if hovered_handle.is_some() {
                                ctx.set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            ui::order_feedback(ctx, &camera, &snapshot, &feedback, pixels_per_point);
                            if let Some(held) = held_move.as_ref().filter(|held| held.previewing(&camera, &map, selection.cursor(), clock.elapsed().as_secs_f64())) {
                                let facing = held.facing(&camera, &map, selection.cursor());
                                let spots = sim_engine::input::orders::move_preview(&held.orders, facing, &snapshot.units, &map.blueprints, map.has_water);
                                ui::draw_move_preview(ctx, &camera, &map.heights, held.ground, facing, &spots, pixels_per_point);
                            }
                            if let Some(order) = armed {
                                ui::armed_order_hint(ctx, order);
                            }
                            if (armed.is_some() || placing.is_some()) && order_drag.is_none() {
                                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                            }
                            if armed == Some(ArmedOrder::Repair) && order_drag.is_none() && !ctx.is_pointer_over_egui() {
                                ui::draw_armed_pointer(ctx, ArmedOrder::Repair);
                            }
                            // A red target for the pointer, wherever a click fires: armed to launch or
                            // attack the ground, or a right-click that attacks or launches, below.
                            let mut target_pointer = matches!(armed, Some(ArmedOrder::Launch | ArmedOrder::AttackGround)) && order_drag.is_none() && !ctx.is_pointer_over_egui();
                            // Over an enemy, in sight or on radar, the pointer says what a right-click
                            // does: an attack or a launch, if it gives one, or not allowed, if nothing
                            // selected can reach it or hit it.
                            if armed.is_none() && placing.is_none() && order_drag.is_none() && hovered_handle.is_none() && !selected.is_empty() && !watching && !ctx.is_pointer_over_egui() {
                                let click = RightClick {
                                    selected: &selected,
                                    units: &snapshot.units,
                                    wrecks: &snapshot.wrecks,
                                    blueprints: &map.blueprints,
                                    team: player_team(),
                                    camera: &camera,
                                    cursor: selection.cursor(),
                                    ground: None,
                                    attack_move: false,
                                    contacts: &snapshot.contacts,
                                    surfaced: &snapshot.surfaced,
                                    water: map.water(),
                                    reach: Some(&map.reach),
                                };
                                use sim_engine::input::orders::{Pointer, PointerTarget};
                                match sim_engine::input::orders::right_click_pointer(&click) {
                                    Some(Pointer::Enemy(PointerTarget::Attack | PointerTarget::Launch)) => target_pointer = true,
                                    Some(Pointer::Enemy(PointerTarget::OutOfReach)) => ctx.set_cursor_icon(egui::CursorIcon::NotAllowed),
                                    // Over a friend, a wreck or an enemy to capture, the glyph of
                                    // what a right-click there does.
                                    Some(pointer) => {
                                        if let Some(glyph) = ui::pointer_glyph(pointer) {
                                            ui::draw_glyph_pointer(ctx, glyph);
                                        }
                                    }
                                    None => {}
                                }
                            }
                            if target_pointer {
                                ctx.set_cursor_icon(egui::CursorIcon::None);
                                ui::draw_target_pointer(ctx);
                            }
                            if watching {
                                ui::world_overlay(ctx, &camera, &snapshot, &selected, &map.blueprints, pixels_per_point);
                                let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                                let state = ui::WatchState { map: &map_name, seed, view: watch_view, speed, paused: game_paused, replay: replay.is_some(), focus: watch_focus.and_then(|index| Some((index, player_names.get(index)?.as_str()))) };
                                ui::watch_bar(ctx, &snapshot, &map.blueprints, &state, &mut range_toggles, &mut actions);
                                let observer_state = sim_engine::observer::ObserverState { names: &player_names, focus: watch_focus, measure: observer_measure };
                                sim_engine::observer::panel(ctx, &snapshot, &observer_history, &observer_state, &mut observer_measure, &mut actions);
                                if let Some(replay) = replay {
                                    let seeking = session.driver.as_ref().is_some_and(SimDriver::seeking);
                                    let timeline = ui::TimelineState { tick: snapshot.tick, end: replay.end.tick, seeking, parted: snapshot.replay_parted };
                                    ui::replay_timeline(ctx, &timeline, &mut scrub, &mut actions);
                                }
                                minimap.show(ctx, &camera, &map.heights, f64::from(map.water_level), &climate, &snapshot, map.fog_side, &mut actions);
                                let stopped = snapshot.tick >= replay.map_or_else(|| sim_engine::soak::match_tick_limit(map_source.per_team(), map_source.map_units()), |replay| replay.end.tick);
                                ui::watch_end_window(ctx, snapshot.match_result, stopped, snapshot.tick, seed, replay.is_some(), &mut actions);
                            } else if is_match {
                                ui::world_overlay(ctx, &camera, &snapshot, &selected, &map.blueprints, pixels_per_point);
                                let sound_label = sound.as_ref().map(|_| settings.sound_label());
                                let names = match (&session.chat, session.online.as_ref().and_then(|status| status.lock().ok())) {
                                    (Some(chat), Some(status)) => chat.names(&status),
                                    _ => Vec::new(),
                                };
                                ui::resource_bar(ctx, &snapshot, &map.blueprints, &map_name, sound_label.as_deref(), game_paused, player_team(), session.online_end.as_ref().map(|end| sim_engine::sim::components::PlayerId(end.slot)), &names, &mut range_toggles, &mut actions);
                                minimap.show(ctx, &camera, &map.heights, f64::from(map.water_level), &climate, &snapshot, map.fog_side, &mut actions);
                                ui::commander_alert(ctx, attack_alarm.alert_strength());
                                ui::alert_feed(ctx, &alerts, &mut actions);
                                sim_engine::minimap::draw_pings(ctx, &map.heights, alerts.pings().map(|(at, progress, urgent)| sim_engine::minimap::Ping { at, progress, color: sim_engine::minimap::alert_ping_color(urgent), steady: false }));
                                if let Some(chat) = session.chat.as_mut() {
                                    let status = session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())).unwrap_or_default();
                                    chat.draw_marks(ctx, &camera, &map.heights, pixels_per_point);
                                    chat.show(ctx, &status, &mut actions);
                                }
                                if let Some((blue, red, tier)) = scenario_start {
                                    ui::scenario_score(ctx, &snapshot, &map.blueprints, [blue, red], tier, fog);
                                }
                                if let Some(tutorial) = tutorial.as_mut() {
                                    tutorial.show(ctx, &camera, &map.heights, &map.blueprints, pixels_per_point, &mut tutorial_actions);
                                }
                                if let Some(campaign) = campaign.as_mut() {
                                    // Without the briefing, as when a test runs the level.
                                    // A test run from the start shows the briefing, for a picture of it.
                                    if autotest_seconds.is_some() && fast_forward > 0 && campaign.briefing() {
                                        campaign_actions.push(sim_engine::campaign_panel::CampaignAction::Begin);
                                        campaign.skip_briefing();
                                    }
                                    campaign.show(ctx, &camera, &map.heights, snapshot.campaign.as_deref(), snapshot.tick, pixels_per_point, cfg!(target_arch = "wasm32"), &mut campaign_actions);
                                }
                                ui::control_group_bar(ctx, &group_rows, &snapshot, player_team(), &map.blueprints, &selected, &mut actions);
                                ui::quick_select_bar(ctx, &snapshot, player_team(), &map.blueprints, &selected, camera.focus(), &mut quick_select, &mut actions);
                                ui::command_panel(ctx, &snapshot, &selected, &map.blueprints, armed, &mut actions);
                                if let Some(blueprint) = placing.filter(|_| order_drag.is_none()) {
                                    ui::placement_hint(ctx, &map.blueprints, blueprint);
                                }
                                // The tutorial's panel offers its own retry.
                                if let Some(result) = snapshot.match_result.filter(|_| tutorial.is_none() && campaign.is_none()) {
                                    let online_status = session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone()));
                                    match (online_status, &session.online_end) {
                                        (Some(status), Some(end)) => online_match_end_window(ctx, result, player_team(), &status, end, &mut actions),
                                        _ => {
                                            let summary = sim_engine::match_summary::Summary {
                                                result,
                                                player: player_team(),
                                                snapshot: &snapshot,
                                                history: &observer_history,
                                                names: &player_names,
                                                map: &map_name,
                                                can_restart: session.online.is_none(),
                                                world: session.tally.as_ref().filter(|_| settings.world_tally).and_then(|tally| tally.line.lock().ok().map(|line| line.clone())),
                                            };
                                            if let Some(link) = summary_state.share.poll() {
                                                sim_engine::match_summary::copy_link(ctx, &link);
                                            }
                                            summary_title = sim_engine::match_summary::window(ctx, &summary, &mut summary_state, &mut actions);
                                        }
                                    }
                                }
                                if let Some(status) = session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())) {
                                    online_banner(ctx, &status);
                                }
                            }
                            menu_actions = game_menu.show(ctx, &mut settings, &menu_options);
                            // The desktop's live region; the browser's is in the page.
                            #[cfg(not(target_arch = "wasm32"))]
                            announcer.show(ctx);
                        });
                        // A faint tick for each button pressed.
                        if let Some(sound) = &sound {
                            if output.platform_output.events.iter().any(|event| matches!(event, egui::output::OutputEvent::Clicked(_))) {
                                sound.play(audio::SoundEvent { sound: audio::OneShot::Click, gain: settings.interface_gain(), pan: 0.0 });
                            }
                        }
                        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
                        let mut platform_output = output.platform_output;
                        #[cfg(target_arch = "wasm32")]
                        if let (Some(mirror), Some(words)) = (&mut menu_mirror, announcer.take_unsaid()) {
                            mirror.say(&words);
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        let _ = announcer.take_unsaid();
                        #[cfg(target_arch = "wasm32")]
                        if let Some(mirror) = &mut menu_mirror {
                            // The open menu, or else the match summary, if either shows.
                            let menu = if game_menu.is_open() {
                                Some((game_menu.title(), true, sim_engine::game_menu::GameMenu::window_id(), game_menu.backdrop()))
                            } else {
                                summary_title.map(|title| (title, false, sim_engine::match_summary::window_id(), None))
                            };
                            match menu {
                                Some((title, modal, id, after)) => {
                                    // egui writes its tree from the frame after it is asked to.
                                    egui_context.enable_accesskit();
                                    let area = egui_context.memory(|memory| memory.area_rect(id));
                                    if let (Some(update), Some(area)) = (platform_output.accesskit_update.take(), area) {
                                        mirror.sync(Some((title, modal)), &sim_engine::menu_access::controls(&update, area, after));
                                    }
                                }
                                None => mirror.sync(None, &[]),
                            }
                        }
                        #[cfg(not(target_arch = "wasm32"))]
                        let _ = summary_title;
                        egui_state.handle_platform_output(&window, platform_output);
                        for action in menu_actions {
                            match action {
                                MenuAction::Resume => close_menu(&mut game_menu, &session),
                                MenuAction::SaveReplay => actions.push(UiAction::SaveReplay),
                                MenuAction::Restart => {
                                    close_menu(&mut game_menu, &session);
                                    actions.push(UiAction::Restart);
                                }
                                MenuAction::Leave => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    leave_game(target);
                                }
                                MenuAction::OpenReplays => {
                                    #[cfg(not(target_arch = "wasm32"))]
                                    game_menu.set_vault(sim_engine::replay_vault::disk::open(&sim_engine::replay_vault::disk::folder()));
                                }
                                MenuAction::Vault(action) => vault_action(&mut session, &mut game_menu, action),
                            }
                        }
                        let ui_frame = UiFrame {
                            primitives: egui_context.tessellate(output.shapes, output.pixels_per_point),
                            textures: output.textures_delta,
                            screen: egui_wgpu::ScreenDescriptor {
                                size_in_pixels: [camera.viewport()[0] as u32, camera.viewport()[1] as u32],
                                pixels_per_point: output.pixels_per_point,
                            },
                        };
                        // A lesson to start: a match of its own, on the same ground as every lesson.
                        for sim_engine::tutorial::TutorialAction::Start(index) in tutorial_actions {
                            if let Some(tutorial) = tutorial.as_mut() {
                                tutorial.start(index);
                                map_source = MapSource::Lesson(tutorial.lesson());
                                actions.push(UiAction::Restart);
                                let lesson = tutorial.lesson();
                                let start = lesson.commander.or_else(|| lesson.blue.first().and_then(|group| group.at)).unwrap_or_default();
                                let [x, y, altitude] = lesson.camera.unwrap_or([start[0], start[1], STARTING_ALTITUDE as i32]);
                                camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
                            }
                        }
                        for action in campaign_actions {
                            match action {
                                // The level opens with planetfall, which starts the clock when done.
                                sim_engine::campaign_panel::CampaignAction::Begin if entrance_wanted => entrance_pending = true,
                                sim_engine::campaign_panel::CampaignAction::Begin => {
                                    if let Some(driver) = &session.driver {
                                        driver.set_paused(false);
                                    }
                                }
                                sim_engine::campaign_panel::CampaignAction::Restart => {
                                    if let Some(campaign) = campaign.as_mut() {
                                        campaign.reset();
                                        let [x, y, altitude] = campaign.level().camera;
                                        camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
                                    }
                                    actions.push(UiAction::Restart);
                                }
                                sim_engine::campaign_panel::CampaignAction::Play(level) => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    open_campaign_level(level);
                                }
                                sim_engine::campaign_panel::CampaignAction::LookAt(at) => actions.push(UiAction::CenterCamera(at)),
                            }
                        }
                        for action in actions.into_iter().flat_map(UiAction::flatten) {
                            match action {
                                UiAction::BeginPlacement(blueprint) => {
                                    placing = Some(blueprint);
                                    // A row being dragged out was for the previous structure.
                                    line_start = None;
                                    armed = None;
                                    patrol_points.clear();
                                }
                                UiAction::Queue { factories, blueprint, selected_count, count } => {
                                    let unit = &map.blueprints.get(blueprint).name;
                                    let name = if count > 1 { format!("{unit} x{count}") } else { unit.clone() };
                                    feedback.set_label(MarkerKind::Build, ui::queue_label(&name, factories.len(), selected_count));
                                    for factory in factories {
                                        session.send(SimCommand::QueueUnit { factory, blueprint, count });
                                    }
                                }
                                UiAction::SetRepeat { factories, repeat } => {
                                    let state = if repeat { "on" } else { "off" };
                                    feedback.set_label(MarkerKind::Build, format!("Repeat {state}: {}", ui::factory_count(factories.len())));
                                    for factory in factories {
                                        session.send(SimCommand::SetRepeat { factory, repeat });
                                    }
                                }
                                UiAction::BuildMissiles { silos, count } => {
                                    let word = if count == 1 { "missile".to_string() } else { format!("{count} missiles") };
                                    feedback.set_label(MarkerKind::Build, format!("Build {word}: {}", ui::silo_count(silos.len())));
                                    session.send(SimCommand::BuildMissiles { silos, count });
                                }
                                UiAction::RemoveMissiles { silos, count } => {
                                    let word = if count == u32::MAX { "Missiles cancelled".to_string() } else { "One missile fewer".to_string() };
                                    feedback.set_label(MarkerKind::Build, format!("{word}: {}", ui::silo_count(silos.len())));
                                    session.send(SimCommand::RemoveMissiles { silos, count });
                                }
                                UiAction::SetMissileRepeat { silos, repeat } => {
                                    let state = if repeat { "on" } else { "off" };
                                    feedback.set_label(MarkerKind::Build, format!("Keep stocked {state}: {}", ui::silo_count(silos.len())));
                                    session.send(SimCommand::SetMissileRepeat { silos, repeat });
                                }
                                UiAction::ClearQueue { factories } => {
                                    feedback.set_label(MarkerKind::Build, format!("Queue cleared: {}", ui::factory_count(factories.len())));
                                    for factory in factories {
                                        session.send(SimCommand::ClearQueue { factory });
                                    }
                                }
                                UiAction::Arm(ArmedOrder::Load) => {
                                    if start_load(&session, &selection, &map, &mut feedback) {
                                        armed = Some(ArmedOrder::Load);
                                        placing = None;
                                        line_start = None;
                                        patrol_points.clear();
                                    }
                                }
                                UiAction::Arm(order) => {
                                    armed = Some(order);
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                                UiAction::Stop => stop_selection(&session, &selection, &mut feedback),
                                UiAction::Refuel { units } => {
                                    if ui::has_airfield(&session.current, player_team(), &map.blueprints) {
                                        let order = SimCommand::Dock { units, staging: None, queued: shift_held };
                                        feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                        session.send(order);
                                    } else {
                                        feedback.show_rejected(None, "Build a finished airfield first: aircraft refuel and are repaired on its pads");
                                    }
                                }
                                UiAction::SetSurfaced { units, surfaced } => {
                                    let order = SimCommand::SetSurfaced { units, surfaced };
                                    feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                    session.send(order);
                                }
                                UiAction::SetCloak { units, on } => {
                                    let word = if on { "Cloaked" } else { "Uncloaked" };
                                    feedback.set_label(MarkerKind::Support, format!("{word}: {}", units.len()));
                                    session.send(SimCommand::SetCloak { units, on });
                                }
                                UiAction::Enhance { units, enhancement } => {
                                    let order = SimCommand::Enhance { units, enhancement };
                                    feedback.show_orders(std::slice::from_ref(&order), None, &map.blueprints, "");
                                    session.send(order);
                                }
                                UiAction::Upgrade { units } => {
                                    feedback.set_label(MarkerKind::Build, format!("Upgrading: {}", units.len()));
                                    session.send(SimCommand::Upgrade { units });
                                }
                                UiAction::CancelUpgrade { units } => {
                                    feedback.set_label(MarkerKind::Build, format!("Upgrade cancelled: {}", units.len()));
                                    session.send(SimCommand::CancelUpgrade { units });
                                }
                                UiAction::TogglePause => toggle_pause(&session),
                                UiAction::OpenMenu => {
                                    if let Some(chat) = session.chat.as_mut() {
                                        chat.close();
                                    }
                                    // Keys held when it opens would stay held: the menu takes the keys.
                                    held_keys = [false; 4];
                                    patrol_held = false;
                                    open_menu(&mut game_menu, &session);
                                }
                                UiAction::CenterCamera([x, y]) => camera.look_at(f64::from(x), f64::from(y), 0.0),
                                UiAction::MinimapOrder([x, y]) if is_match && !selection.selected().is_empty() => {
                                    issue_minimap_order(&session, &selection, &camera, &map, &mut feedback, [f64::from(x), f64::from(y)], alt_held, shift_held, command_held);
                                }
                                // With nothing selected, or only watching, a right-click on the
                                // minimap moves the view there, as a left-click does.
                                UiAction::MinimapOrder([x, y]) => camera.look_at(f64::from(x), f64::from(y), 0.0),
                                UiAction::SetPaused { units, paused } => {
                                    let word = if paused { "Paused" } else { "Resumed" };
                                    feedback.set_label(MarkerKind::Build, format!("{word}: {}", units.len()));
                                    session.send(SimCommand::SetPaused { units, paused });
                                }
                                UiAction::QuickSelect { units, add } => {
                                    if add {
                                        selection.add(&units);
                                    } else {
                                        selection.select(units);
                                    }
                                    armed = None;
                                    placing = None;
                                    line_start = None;
                                    patrol_points.clear();
                                }
                                UiAction::CancelTask { units, task } => {
                                    feedback.set_label(MarkerKind::Build, format!("{} removed", ui::task_name(&task, &map.blueprints)));
                                    session.send(SimCommand::CancelTask { units, task });
                                }
                                UiAction::RemoveQueued { factories, blueprint } => {
                                    feedback.set_label(MarkerKind::Build, format!("{} removed", map.blueprints.get(blueprint).name));
                                    for factory in factories {
                                        session.send(SimCommand::RemoveQueued { factory, blueprint });
                                    }
                                }
                                UiAction::Batch(_) => unreachable!("batches were flattened above"),
                                UiAction::WatchPlayer(player) => {
                                    watch_focus = player;
                                    let view = player.and_then(|player| players_of_match.get(player).copied());
                                    watch_view = view;
                                    driver_options.viewer = view;
                                    if let Some(driver) = &session.driver {
                                        driver.set_viewer(view);
                                    }
                                }
                                UiAction::SetView(view) => {
                                    watch_focus = None;
                                    watch_view = view;
                                    driver_options.viewer = view;
                                    if let Some(driver) = &session.driver {
                                        driver.set_viewer(view);
                                    }
                                }
                                UiAction::SaveReplay => match keep_in_vault(&mut session, VaultSave::Star) {
                                    Some(Ok(saved)) => {
                                        println!("replay saved: {saved}");
                                        let place = if cfg!(target_arch = "wasm32") { "on the front page".to_string() } else { saved };
                                        feedback.set_label(MarkerKind::Move, format!("Replay starred in your replays: {place}"));
                                    }
                                    Some(Err(why)) => feedback.set_label(MarkerKind::Move, format!("No replay saved: {why}")),
                                    None => feedback.set_label(MarkerKind::Move, "No replay saved: this match is not being recorded".to_string()),
                                },
                                UiAction::ShareReplay => {
                                    let slot = summary_state.share.start();
                                    let kept = keep_in_vault(&mut session, VaultSave::Star);
                                    match (kept, session.vault.as_ref().map(|recorder| recorder.id.clone())) {
                                        (Some(Ok(_)), Some(id)) => {
                                            #[cfg(not(target_arch = "wasm32"))]
                                            share_from_disk(id, slot);
                                            #[cfg(target_arch = "wasm32")]
                                            sim_engine::replay_vault::web::share(id, slot);
                                        }
                                        (Some(Err(why)), _) => summary_state.share = sim_engine::match_summary::Share::Done(Err(why)),
                                        _ => summary_state.share = sim_engine::match_summary::Share::Done(Err("this match is not being recorded".to_string())),
                                    }
                                }
                                UiAction::Seek(tick) => {
                                    if let Some(driver) = &session.driver {
                                        driver.seek(tick);
                                    }
                                }
                                UiAction::ToggleAllyColors => {
                                    ally_colors = ally_colors.toggled();
                                    feedback.set_label(MarkerKind::Move, ally_colors.name().to_string());
                                }
                                UiAction::SetSpeed(speed) => {
                                    if let Some(driver) = &session.driver {
                                        driver.set_speed(speed);
                                    }
                                }
                                UiAction::WatchSeed(next) => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    seed = next;
                                    observer_history.clear();
                                    let speed = session.driver.as_ref().map_or(1, SimDriver::speed);
                                    let record = record.clone().map(|record| RecordAs { seed, ..record });
                                    session = Session::start(map_source.scenario(seed).with_fog_of_war(fog), watch_source(seed, map_source.per_team(), map_source.map_units()), driver_options, record, recipe_for(seed, false));
                                    (entrance, entrance_pending, entrance_held) = (None, entrance_wanted, entrance_holds);
                                    if let Some(driver) = &session.driver {
                                        driver.set_speed(speed);
                                    }
                                }
                                UiAction::Restart => {
                                    report_vault(keep_in_vault(&mut session, VaultSave::Now));
                                    // A replay's figures stay: it is the same match again.
                                    if replay.is_none() {
                                        observer_history.clear();
                                    }
                                    attack_alarm = AttackAlarm::default();
                                    fight_heat = audio::FightHeat::default();
                                    alerts = sim_engine::alerts::Alerts::default();
                                    summary_state.hidden = false;
                                    summary_state.share = sim_engine::match_summary::Share::NotYet;
                                    control_groups = ControlGroups::default();
                                    order_drag = None;
                                    let (scenario, source) = match replay {
                                        Some(replay) => (replay.scenario().expect("checked when opened"), CommandSource::Replay(replay)),
                                        None if watching => (map_source.scenario(seed).with_fog_of_war(fog), watch_source(seed, map_source.per_team(), map_source.map_units())),
                                        None if tutorial.is_some() => (map_source.scenario(seed).with_fog_of_war(fog), CommandSource::Player),
                                        None => match &map_source {
                                            MapSource::Campaign(level, _) => (map_source.scenario(seed).with_fog_of_war(fog), CommandSource::Campaign(*level)),
                                            _ => (map_source.scenario(seed).with_fog_of_war(fog), CommandSource::PlayerVsAi { seed, difficulty, strategy }),
                                        },
                                    };
                                    let record = record.clone().map(|record| RecordAs { seed, ..record });
                                    session = Session::start(scenario, source, driver_options, record, recipe_for(seed, false));
                                    session.tally = new_tally();
                                    // The match opens again, a campaign level's after its briefing.
                                    (entrance, entrance_pending, entrance_held) = (None, entrance_wanted && campaign.is_none(), entrance_holds);
                                    // A campaign level starts again behind its briefing.
                                    if let Some(campaign) = campaign.as_mut() {
                                        campaign.reset();
                                    }
                                    selection.clear();
                                    placing = None;
                                    line_start = None;
                                    armed = None;
                                    patrol_points.clear();
                                }
                            }
                        }

                        // The scene.
                        let eye = camera.eye();
                        // Commanders still up in their pods are not drawn.
                        let shown_previous = entrance.as_ref().and_then(|opening| opening.without_hidden(&session.previous));
                        let shown_current = entrance.as_ref().and_then(|opening| opening.without_hidden(&session.current));
                        let previous: &SimSnapshot = shown_previous.as_ref().unwrap_or(&session.previous);
                        let current: &SimSnapshot = shown_current.as_ref().unwrap_or(&session.current);
                        scene_instances.clear();
                        let frame = FrameInputs {
                            previous,
                            current,
                            alpha,
                            eye,
                            selected: selection.selected(),
                            palette: &player_palette,
                            shown: &snapshot,
                            // Builders' beams and adjacency wiring are in the world, and only up
                            // close: zoomed out to icons, they would be clutter.
                            beams: (camera.altitude() < ICON_ALTITUDE).then(|| beams.clone()),
                            beam_time,
                            wave_time: wave_clock.elapsed().as_secs_f64(),
                            ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High,
                        };
                        let drawn_units_and_shells = world_scene.build(&frame, &map_features, &mut scene_instances).units_and_shells;
                        if let Some(opening) = entrance.as_mut() {
                            opening.build(eye, &player_palette, &mut scene_instances);
                            for cue in opening.take_cues() {
                                if let Some(sound) = &sound {
                                    sound.play(entrance_sound(cue));
                                }
                            }
                        }
                        if let Some(blueprint) = placing {
                            let cell = f64::from(TERRAIN_CELL_UNITS);
                            if let Some(spot) = placement_spot {
                                let unit = map.blueprints.get(blueprint);
                                // While Shift-dragging, preview the whole row. Extractors stay where they snapped.
                                let spots = match line_start {
                                    Some(start) if unit.requires_deposit || unit.requires_vent => vec![start],
                                    Some(start) => line_cells(start, spot, unit.footprint),
                                    None => vec![spot],
                                };
                                let queued = pending_builds(current);
                                let width = f64::from(unit.footprint) * cell;
                                for spot in spots {
                                    let valid = placement_is_valid(&map.placement_map(), blueprint, spot, &current.units, &queued);
                                    let (center_x, center_y) = (f64::from(spot.0) * cell + width * 0.5, f64::from(spot.1) * cell + width * 0.5);
                                    let ground = [center_x, center_y, map.heights.height_at(center_x, center_y)];
                                    let look = instances::unit_look(&unit.key);
                                    scene_instances.push(look.shape, instances::ghost_instance(ground, width, look.height_share, valid, eye));
                                }
                            }
                        }
                        let scene = FrameScene {
                            camera: &camera,
                            instances: &scene_instances,
                            selection_box: selection.drag_box(),
                            time: wave_clock.elapsed().as_secs_f32(),
                        };

                        renderer.begin_ui(&ui_frame);
                        // Every frame of the opening, for pictures of it, and then a second of the match.
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(directory) = &options.entrance_capture {
                            let path = directory.join(format!("entrance_{entrance_frames:04}.bmp"));
                            if let Err(error) = capture(&mut renderer, &scene, Some(&ui_frame), &path, false) {
                                println!("capture failed: {error}");
                            }
                            entrance_frames += 1;
                            let last = if entrance_wanted { ((planetfall::CAMERA_SECONDS + 1.0) * 15.0) as u32 } else { 15 };
                            if entrance_frames >= last && !entrance_pending {
                                println!("captured {entrance_frames} frames of the opening in {}", directory.display());
                                target.exit();
                            }
                        }
                        if let (Some(test), Some(fraction)) = (autotest.as_mut(), progress) {
                            if test.capture_points.first().is_some_and(|&point| fraction >= point) {
                                let point = test.capture_points.remove(0);
                                if let Some(directory) = &test.capture_dir {
                                    let name = if test.look_at.is_some() { format!("tick_{:05}.bmp", session.current.tick) } else { format!("zoom_{:03}.bmp", (point * 100.0) as u32) };
                                    let path = directory.join(name);
                                    // A fixed view is of the world alone, without the interface.
                                    let ui = if test.look_at.is_some() && !options.capture_ui { None } else { Some(&ui_frame) };
                                    match capture(&mut renderer, &scene, ui, &path, options.bloom_both) {
                                        Ok(()) => println!(
                                            "captured {} at altitude {:.0}, {} units, {} projectiles",
                                            path.display(), camera.altitude(), session.current.units.len(), session.current.projectiles.len()
                                        ),
                                        Err(error) => println!("capture failed: {error}"),
                                    }
                                    // A capture is not part of the frame being measured.
                                    last_frame = Instant::now();
                                }
                            }
                        }
                        // Measured frame times span from the last frame's end to this one's,
                        // so they include the drawable wait from the frame before.
                        let previous_acquire = renderer.last_acquire();
                        renderer.render(&scene, Some(&ui_frame));
                        renderer.end_ui(ui_frame);

                        frames_seen += 1;
                        if let Some(test) = autotest.as_mut() {
                            if frames_seen > WARMUP_FRAMES {
                                test.frame_times.push(frame_time);
                                test.work_times.push(frame_time.saturating_sub(previous_acquire));
                                test.frames_by_altitude.push((camera.altitude(), frame_time));
                            }
                            test.peak_projectiles = test.peak_projectiles.max(session.current.projectiles.len());
                            test.peak_instances = test.peak_instances.max(drawn_units_and_shells);
                            let scenario_test_done = testing_scenario && progress.is_some_and(|fraction| fraction >= 1.0);
                            if scenario_test_done || session.driver.as_ref().is_some_and(SimDriver::is_finished) {
                                let result = session.driver.take().expect("driver is present").finish();
                                test.report(result);
                                match renderer.gpu_timing() {
                                    Some(([terrain, units, water], frames)) => println!("autotest: gpu ms per frame over {frames} frames: terrain {terrain:.2}, units {units:.2}, water {water:.2}"),
                                    None => println!("autotest: gpu timing not available on this adapter"),
                                }
                                target.exit();
                            }
                        }

                        #[cfg(target_arch = "wasm32")]
                        if let Some(log) = &frame_log {
                            log_frame(log, now - clock, f64::from(session.current.tick) - 1.0 + alpha, now.elapsed());
                        }

                        // The FPS counter.
                        title_frames += 1;
                        let elapsed = title_timer.elapsed();
                        if elapsed >= Duration::from_millis(500) {
                            let fps = f64::from(title_frames) / elapsed.as_secs_f64();
                            let tick_ms = session.driver.as_ref().map_or(0.0, |driver| f64::from(driver.last_tick_micros()) / 1000.0);
                            let blue = session.current.units.iter().filter(|unit| unit.team == Team::Blue).count();
                            let red = session.current.units.len() - blue;
                            window.set_title(&format!(
                                "{} | {fps:.0} FPS | tick {tick_ms:.1} ms | Blue {blue} vs Red {red} visible | {} shells | {} selected | {:?}",
                                sim_engine::site::site().name,
                                session.current.projectiles.len(),
                                selection.selected().len(),
                                renderer.backend(),
                            ));
                            #[cfg(target_arch = "wasm32")]
                            publish_frame_stats(fps, tick_ms, session.current.tick, renderer.backend());
                            title_timer = Instant::now();
                            title_frames = 0;
                        }
                        #[cfg(target_arch = "wasm32")]
                        window.request_redraw();
                    }
                    _ => {}
                }
            }
            _ => {}
    };
    sim_engine::window::run(event_loop, handle_event);
}
