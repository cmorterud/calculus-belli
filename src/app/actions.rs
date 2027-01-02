//! What the interface's buttons, menus and panels do when used, and the keys that do the same.

use sim_engine::ui;
use sim_engine::driver::SimDriver;
use sim_engine::game_menu::MenuAction;
use sim_engine::input::feedback::MarkerKind;
use sim_engine::input::selection::ControlGroups;
use sim_engine::saves::ListAction;
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::scenario::MapSource;
use sim_engine::templates::{Held, MAX_TEMPLATES, Template};
use sim_engine::tutorial::{Look, TutorialAction};
use sim_engine::ui::{ArmedOrder, UiAction};

use winit::event_loop::ActiveEventLoop;

use super::game::{Game, STARTING_ALTITUDE};
use super::interface::Asked;
use super::online::{open_campaign_level, open_match_against, watch_from_start};
use super::orders::{issue_minimap_order, start_load, stop_selection};
use super::replays::{VaultSave, keep_in_vault, report_vault, vault_action};
use super::saves::{self, After};
use super::session::{close_menu, open_menu, player_team, toggle_pause};
#[cfg(not(target_arch = "wasm32"))]
use super::replays::share_from_disk;

impl Game {
    /// Carries out everything asked for this frame.
    pub fn carry_out(&mut self, asked: Asked, target: &ActiveEventLoop) {
        let Asked { mut actions, menu, lessons, campaign, .. } = asked;
        for action in menu {
            match action {
                MenuAction::Resume => close_menu(&mut self.game_menu, &self.session),
                MenuAction::SaveReplay => actions.push(UiAction::SaveReplay),
                MenuAction::Restart => {
                    close_menu(&mut self.game_menu, &self.session);
                    actions.push(UiAction::Restart);
                }
                MenuAction::Leave => {
                    if !self.save_and_go(After::Leave) {
                        self.go(After::Leave, target);
                    }
                }
                MenuAction::SaveMatch => self.save_for_player(),
                MenuAction::OpenSaves => {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.game_menu.set_saves(sim_engine::saves::disk::list(&sim_engine::saves::disk::folder()));
                    #[cfg(target_arch = "wasm32")]
                    sim_engine::saves::web::list(self.game_menu.saves_slot());
                }
                MenuAction::Saves(ListAction::Delete(id)) => saves::remove(&id),
                MenuAction::Saves(ListAction::Load(id)) => {
                    let after = After::Load(id);
                    if !self.save_and_go(after.clone()) {
                        self.go(after, target);
                    }
                }
                MenuAction::OpenReplays => {
                    #[cfg(not(target_arch = "wasm32"))]
                    self.game_menu.set_vault(sim_engine::replay_vault::disk::open(&sim_engine::replay_vault::disk::folder()));
                }
                MenuAction::Vault(action) => vault_action(&mut self.session, &mut self.game_menu, action),
            }
        }
        // A lesson to start: a match of its own, on the same ground as every lesson.
        for action in lessons {
            match action {
                TutorialAction::Start(index) => {
                    if let Some(tutorial) = self.tutorial.as_mut() {
                        tutorial.start(index);
                        self.plan.map_source = MapSource::Lesson(tutorial.lesson());
                        actions.push(UiAction::Restart);
                        let lesson = tutorial.lesson();
                        let start = lesson.commander.or_else(|| lesson.blue.first().and_then(|group| group.at)).unwrap_or_default();
                        let [x, y, altitude] = lesson.camera.unwrap_or([start[0], start[1], STARTING_ALTITUDE as i32]);
                        self.camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
                    }
                }
                TutorialAction::Look(Look { at: [x, y], altitude, screen, half_width, across }) => {
                    self.camera.look_at(x, y, altitude);
                    let ground = |along: f64| self.camera.screen_to_ground([screen[0] + along, screen[1]], &self.map.heights);
                    if let (Some([left, _]), Some([right, _])) = (ground(-half_width), ground(half_width)) {
                        let higher = across / (right - left).max(1.0);
                        if higher > 1.0 {
                            self.camera.set_altitude(self.camera.altitude() * higher);
                        }
                    }
                    // Then along by as much as that spot on the screen is off it.
                    if let Some([shown_x, shown_y]) = self.camera.screen_to_ground(screen, &self.map.heights) {
                        self.camera.look_at(2.0 * x - shown_x, 2.0 * y - shown_y, 0.0);
                    }
                }
                TutorialAction::FirstMatch => open_match_against("beginner", true, &[]),
            }
        }
        for action in campaign {
            match action {
                // The level opens with planetfall, which starts the clock when done.
                sim_engine::campaign_panel::CampaignAction::Begin if self.opening.wanted => self.opening.briefed(),
                sim_engine::campaign_panel::CampaignAction::Begin => {
                    if let Some(driver) = &self.session.driver {
                        driver.set_paused(false);
                    }
                }
                sim_engine::campaign_panel::CampaignAction::Restart => {
                    if let Some(campaign) = self.campaign.as_mut() {
                        campaign.reset();
                        let [x, y, altitude] = campaign.level().camera;
                        self.camera.look_at(f64::from(x), f64::from(y), f64::from(altitude));
                    }
                    actions.push(UiAction::Restart);
                }
                sim_engine::campaign_panel::CampaignAction::Play(level) => {
                    report_vault(keep_in_vault(&mut self.session, VaultSave::Now));
                    open_campaign_level(level);
                }
                sim_engine::campaign_panel::CampaignAction::LookAt(at) => actions.push(UiAction::CenterCamera(at)),
            }
        }
        for action in actions.into_iter().flat_map(UiAction::flatten) {
            self.act(action);
        }
    }

    fn act(&mut self, action: UiAction) {
        match action {
            // A row being dragged out was for the previous structure.
            UiAction::BeginPlacement(blueprint) => self.hands.begin_placing(blueprint),
            UiAction::NextTemplate => {
                let templates = &self.preferences.settings.templates;
                if ui::builder_options(&self.session.current, self.hands.selection.selected(), &self.map.blueprints).is_empty() {
                    self.act(UiAction::SaveTemplate);
                } else if templates.is_empty() {
                    self.hands.feedback.show_rejected(None, "No templates yet: select some buildings and press Shift+T to save them as one");
                } else {
                    let next = self.hands.template.as_ref().map_or(0, |held| (held.index + 1) % templates.len());
                    self.act(UiAction::HoldTemplate(next));
                }
            }
            UiAction::HoldTemplate(index) => {
                if let Some(template) = self.preferences.settings.templates.get(index) {
                    self.hands.hold_template(Held { index, template: template.clone() });
                }
            }
            UiAction::SaveTemplate => {
                let templates = &mut self.preferences.settings.templates;
                match Template::of(self.hands.selection.selected(), &self.session.current.units, &self.map.blueprints) {
                    Err(reason) => self.hands.feedback.show_rejected(None, reason),
                    Ok(template) if templates.contains(&template) => self.hands.feedback.show_rejected(None, "Already saved as a template"),
                    Ok(_) if templates.len() >= MAX_TEMPLATES => self.hands.feedback.show_rejected(None, "No room for another template: Shift+right-click one to delete it"),
                    Ok(template) => {
                        self.hands.feedback.set_label(MarkerKind::Build, format!("Template saved: {} buildings. Place it with engineers and Shift+T.", template.parts.len()));
                        templates.push(template);
                    }
                }
            }
            UiAction::DeleteTemplate(index) => {
                self.hands.template = None;
                if index < self.preferences.settings.templates.len() {
                    self.preferences.settings.templates.remove(index);
                    self.hands.feedback.set_label(MarkerKind::Build, "Template deleted".to_string());
                }
            }
            UiAction::Queue { factories, blueprint, selected_count, count } => {
                let unit = &self.map.blueprints.get(blueprint).name;
                let name = if count > 1 { format!("{unit} x{count}") } else { unit.clone() };
                self.hands.feedback.set_label(MarkerKind::Build, ui::queue_label(&name, factories.len(), selected_count));
                for factory in factories {
                    self.session.send(SimCommand::QueueUnit { factory, blueprint, count });
                }
            }
            UiAction::SetRepeat { factories, repeat } => {
                let state = if repeat { "on" } else { "off" };
                self.hands.feedback.set_label(MarkerKind::Build, format!("Repeat {state}: {}", ui::factory_count(factories.len())));
                for factory in factories {
                    self.session.send(SimCommand::SetRepeat { factory, repeat });
                }
            }
            UiAction::BuildMissiles { silos, count } => {
                let word = if count == 1 { "missile".to_string() } else { format!("{count} missiles") };
                self.hands.feedback.set_label(MarkerKind::Build, format!("Build {word}: {}", ui::silo_count(silos.len())));
                self.session.send(SimCommand::BuildMissiles { silos, count });
            }
            UiAction::RemoveMissiles { silos, count } => {
                let word = if count == u32::MAX { "Missiles cancelled".to_string() } else { "One missile fewer".to_string() };
                self.hands.feedback.set_label(MarkerKind::Build, format!("{word}: {}", ui::silo_count(silos.len())));
                self.session.send(SimCommand::RemoveMissiles { silos, count });
            }
            UiAction::SetMissileRepeat { silos, repeat } => {
                let state = if repeat { "on" } else { "off" };
                self.hands.feedback.set_label(MarkerKind::Build, format!("Keep stocked {state}: {}", ui::silo_count(silos.len())));
                self.session.send(SimCommand::SetMissileRepeat { silos, repeat });
            }
            UiAction::ClearQueue { factories } => {
                self.hands.feedback.set_label(MarkerKind::Build, format!("Queue cleared: {}", ui::factory_count(factories.len())));
                for factory in factories {
                    self.session.send(SimCommand::ClearQueue { factory });
                }
            }
            UiAction::Arm(ArmedOrder::Load) => {
                if start_load(&self.session, &self.hands.selection, &self.map, &mut self.hands.feedback) {
                    self.hands.arm(ArmedOrder::Load);
                }
            }
            UiAction::Arm(order) => {
                self.hands.arm(order);
            }
            UiAction::Stop => stop_selection(&self.session, &self.hands.selection, &mut self.hands.feedback),
            UiAction::Refuel { units } => {
                if ui::has_airfield(&self.session.current, player_team(), &self.map.blueprints) {
                    let order = SimCommand::Dock { units, staging: None, queued: self.hands.shift_held };
                    self.hands.feedback.show_orders(std::slice::from_ref(&order), None, &self.map.blueprints, "");
                    self.session.send(order);
                } else {
                    self.hands.feedback.show_rejected(None, "Build a finished airfield first: aircraft refuel and are repaired on its pads");
                }
            }
            UiAction::SetSurfaced { units, surfaced } => {
                let order = SimCommand::SetSurfaced { units, surfaced };
                self.hands.feedback.show_orders(std::slice::from_ref(&order), None, &self.map.blueprints, "");
                self.session.send(order);
            }
            UiAction::SetCloak { units, on } => {
                let word = if on { "Cloaked" } else { "Uncloaked" };
                self.hands.feedback.set_label(MarkerKind::Support, format!("{word}: {}", units.len()));
                self.session.send(SimCommand::SetCloak { units, on });
            }
            UiAction::Enhance { units, enhancement } => {
                let order = SimCommand::Enhance { units, enhancement };
                self.hands.feedback.show_orders(std::slice::from_ref(&order), None, &self.map.blueprints, "");
                self.session.send(order);
            }
            UiAction::Upgrade { units } => {
                self.hands.feedback.set_label(MarkerKind::Build, format!("Upgrading: {}", units.len()));
                self.session.send(SimCommand::Upgrade { units });
            }
            UiAction::CancelUpgrade { units } => {
                self.hands.feedback.set_label(MarkerKind::Build, format!("Upgrade cancelled: {}", units.len()));
                self.session.send(SimCommand::CancelUpgrade { units });
            }
            UiAction::TogglePause => toggle_pause(&self.session),
            UiAction::OpenMenu => {
                if let Some(chat) = self.session.chat.as_mut() {
                    chat.close();
                }
                // Keys held when it opens would stay held: the menu takes the keys.
                self.hands.release_keys(&mut self.camera);
                open_menu(&mut self.game_menu, &self.session);
            }
            UiAction::CenterCamera([x, y]) => self.camera.look_at(f64::from(x), f64::from(y), 0.0),
            UiAction::MinimapOrder([x, y]) if self.plan.is_match && !self.hands.selection.selected().is_empty() => {
                issue_minimap_order(&self.session, &self.hands.selection, &self.camera, &self.map, &mut self.hands.feedback, [f64::from(x), f64::from(y)], self.hands.alt_held, self.hands.shift_held, self.hands.command_held);
            }
            // With nothing selected, or only watching, a right-click on the
            // minimap moves the view there, as a left-click does.
            UiAction::MinimapOrder([x, y]) => self.camera.look_at(f64::from(x), f64::from(y), 0.0),
            UiAction::SetPaused { units, paused } => {
                let word = if paused { "Paused" } else { "Resumed" };
                self.hands.feedback.set_label(MarkerKind::Build, format!("{word}: {}", units.len()));
                self.session.send(SimCommand::SetPaused { units, paused });
            }
            UiAction::QuickSelect { units, add } => {
                if add {
                    self.hands.selection.add(&units);
                } else {
                    self.hands.selection.select(units);
                }
                self.hands.let_go();
            }
            UiAction::CancelTask { units, task } => {
                self.hands.feedback.set_label(MarkerKind::Build, format!("{} removed", ui::task_name(&task, &self.map.blueprints)));
                self.session.send(SimCommand::CancelTask { units, task });
            }
            UiAction::Deselect(units) => {
                let kept = self.hands.selection.selected().iter().copied().filter(|id| !units.contains(id)).collect();
                self.hands.selection.select(kept);
            }
            UiAction::RemoveQueuedBefore { factory, blueprint, later, count } => {
                self.hands.feedback.set_label(MarkerKind::Build, format!("{} removed", self.map.blueprints.get(blueprint).name));
                self.session.send(SimCommand::RemoveQueuedBefore { factory, blueprint, later, count });
            }
            UiAction::RemoveQueued { factories, blueprint } => {
                self.hands.feedback.set_label(MarkerKind::Build, format!("{} removed", self.map.blueprints.get(blueprint).name));
                for factory in factories {
                    self.session.send(SimCommand::RemoveQueued { factory, blueprint });
                }
            }
            UiAction::Batch(_) => unreachable!("batches were flattened above"),
            UiAction::WatchPlayer(player) => {
                self.watcher.focus = player;
                let view = player.and_then(|player| self.watcher.players.get(player).copied());
                self.watcher.view = view;
                self.driver_options.viewer = view;
                if let Some(driver) = &self.session.driver {
                    driver.set_viewer(view);
                }
            }
            UiAction::SetView(view) => {
                self.watcher.focus = None;
                self.watcher.view = view;
                self.driver_options.viewer = view;
                if let Some(driver) = &self.session.driver {
                    driver.set_viewer(view);
                }
            }
            UiAction::SaveReplay => match keep_in_vault(&mut self.session, VaultSave::Star) {
                Some(Ok(saved)) => {
                    println!("replay saved: {saved}");
                    let place = if cfg!(target_arch = "wasm32") { "on the front page".to_string() } else { saved };
                    self.hands.feedback.set_label(MarkerKind::Move, format!("Replay starred in your replays: {place}"));
                }
                Some(Err(why)) => self.hands.feedback.set_label(MarkerKind::Move, format!("No replay saved: {why}")),
                None => self.hands.feedback.set_label(MarkerKind::Move, "No replay saved: this match is not being recorded".to_string()),
            },
            UiAction::ShareReplay => {
                let slot = self.summary_state.share.start();
                let kept = keep_in_vault(&mut self.session, VaultSave::Star);
                match (kept, self.session.vault.as_ref().map(|recorder| recorder.id.clone())) {
                    (Some(Ok(_)), Some(id)) => {
                        #[cfg(not(target_arch = "wasm32"))]
                        share_from_disk(id, slot);
                        #[cfg(target_arch = "wasm32")]
                        sim_engine::replay_vault::web::share(id, slot);
                    }
                    (Some(Err(why)), _) => self.summary_state.share = sim_engine::match_summary::Share::Done(Err(why)),
                    _ => self.summary_state.share = sim_engine::match_summary::Share::Done(Err("this match is not being recorded".to_string())),
                }
            }
            UiAction::Seek(tick) => {
                if let Some(driver) = &self.session.driver {
                    driver.seek(tick);
                }
            }
            UiAction::ToggleAllyColors => {
                self.ally_colors = self.ally_colors.toggled();
                self.hands.feedback.set_label(MarkerKind::Move, self.ally_colors.name().to_string());
            }
            UiAction::ToggleReclaimValues => {
                self.range_toggles.reclaim = !self.range_toggles.reclaim;
                self.hands.feedback.set_label(MarkerKind::Move, if self.range_toggles.reclaim { "Reclaim values shown" } else { "Reclaim values hidden" }.to_string());
            }
            UiAction::SetSpeed(speed) if speed > 1 && self.session.watch_status().is_some_and(|watch| watch.at_edge) => {
                self.hands.feedback.set_label(MarkerKind::Move, "This is the latest there is to watch".to_string());
            }
            UiAction::CatchUp => {
                if let Some(driver) = &self.session.driver {
                    driver.set_speed(1);
                    driver.set_paused(false);
                    driver.catch_up();
                }
            }
            UiAction::Restart if self.plan.spectates() => watch_from_start(),
            UiAction::SetSpeed(speed) => {
                if let Some(driver) = &self.session.driver {
                    driver.set_speed(speed);
                }
            }
            UiAction::WatchSeed(next) => {
                report_vault(keep_in_vault(&mut self.session, VaultSave::Now));
                self.plan.seed = next;
                self.watcher.history.clear();
                let speed = self.session.driver.as_ref().map_or(1, SimDriver::speed);
                self.start_again();
                if let Some(driver) = &self.session.driver {
                    driver.set_speed(speed);
                }
            }
            UiAction::PlayEasyAi => {
                report_vault(keep_in_vault(&mut self.session, VaultSave::Now));
                open_match_against("easy", false, &self.plan.same_ground());
            }
            UiAction::Restart => {
                report_vault(keep_in_vault(&mut self.session, VaultSave::Now));
                // A replay's figures stay: it is the same match again.
                if self.plan.replay.is_none() {
                    self.watcher.history.clear();
                }
                self.hearing.again();
                self.summary_state.hidden = false;
                self.summary_state.share = sim_engine::match_summary::Share::NotYet;
                self.hands.control_groups = ControlGroups::default();
                self.hands.order_drag = None;
                self.start_again();
                // A campaign level starts again behind its briefing.
                if let Some(campaign) = self.campaign.as_mut() {
                    campaign.reset();
                }
                self.hands.selection.clear();
                self.hands.placing = None;
                self.hands.line_start = None;
                self.hands.armed = None;
                self.hands.patrol_points.clear();
            }
        }
    }
}
