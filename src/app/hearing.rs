//! What is heard, said and flashed about the match: its sounds and score, the commander's alarm,
//! the battlefield alerts, and the words for a screen reader.

use sim_engine::alerts::Alerts;
use sim_engine::announcer::Announcer;
use sim_engine::audio;
use sim_engine::audio::{AttackAlarm, SoundEngine};
use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::render::planetfall;

use super::frame::FELT_TICKS;
use super::game::Game;
use super::map_info::raw_to_world;
use super::orders::{commander_of, order_cue};
use super::session::player_team;

pub struct Hearing {
    /// None where the match is silent: test runs, watched matches, and with no sound device.
    pub sound: Option<SoundEngine>,
    /// Whether the player has clicked or pressed a key yet, which the browser waits for before
    /// it plays any sound.
    unlocked: bool,
    /// How fast each unit in view is moving, for the sound of ships, engines, and aircraft.
    movement: audio::Movement,
    /// The snapshot whose one-shot sounds have been played: each is heard once.
    heard_tick: Option<u32>,
    /// How intense the fighting in view has been lately, for the score.
    fight_heat: audio::FightHeat,
    pub attack_alarm: AttackAlarm,
    pub alerts: Alerts,
    alerts_tick: Option<u32>,
    /// What a screen reader hears, for players who turn it on (Settings > Sound > Screen reader).
    pub announcer: Announcer,
}

impl Hearing {
    pub fn new(sound: Option<SoundEngine>) -> Self {
        Self {
            sound,
            unlocked: false,
            movement: audio::Movement::default(),
            heard_tick: None,
            fight_heat: audio::FightHeat::default(),
            attack_alarm: AttackAlarm::default(),
            alerts: Alerts::default(),
            alerts_tick: None,
            announcer: Announcer::default(),
        }
    }

    /// The match starts again: its alarms and alerts are forgotten.
    pub fn again(&mut self) {
        self.attack_alarm = AttackAlarm::default();
        self.fight_heat = audio::FightHeat::default();
        self.alerts = Alerts::default();
    }

    /// The first click or key press, which browsers wait for before letting sound start.
    pub fn unlock(&mut self) {
        if !self.unlocked {
            self.unlocked = true;
            if let Some(engine) = &self.sound {
                engine.resume();
            }
        }
    }

    /// Plays one sound in the middle, if there is sound.
    pub fn play(&self, sound: audio::OneShot, gain: f32) {
        if let Some(engine) = &self.sound {
            engine.play(audio::SoundEvent { sound, gain, pan: 0.0 });
        }
    }
}

/// The sound of a moment in the match's opening.
pub fn entrance_sound(cue: planetfall::Cue) -> audio::SoundEvent {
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

/// Hands `hear` what the camera shows, for working out what is heard: where units and points are
/// across the screen, and the water in view.
pub fn with_listener<T>(camera: &Camera, heights: &HeightField, sea: f64, hear: impl FnOnce(&audio::Listener) -> T) -> T {
    let viewport = camera.viewport();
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
            if let Some(ground) = camera.screen_to_ground(screen, heights) {
                points.push(((screen[0] / viewport[0] * 2.0 - 1.0) as f32, heights.height_at(ground[0], ground[1]) < sea));
            }
        }
    }
    // Where a point is across the screen, held to the edges, and whether it is on it.
    let point = |x: i32, y: i32, z: Option<i32>| {
        let (world_x, world_y) = (raw_to_world(x), raw_to_world(y));
        let height = z.map_or_else(|| heights.height_at(world_x, world_y), raw_to_world);
        camera.world_to_screen([world_x, world_y, height]).map(|at| {
            let on_screen = (0.0..=viewport[0]).contains(&at[0]) && (0.0..=viewport[1]).contains(&at[1]);
            (((at[0] / viewport[0]) * 2.0 - 1.0).clamp(-1.0, 1.0) as f32, on_screen)
        })
    };
    hear(&audio::Listener { zoom: camera.zoom_from_closest(), across: &across, water: audio::water_view(&points), point: &point, sea, focus: camera.focus() })
}

impl Game {
    /// Sound follows what is really happening in view.
    pub fn hear(&mut self, dt: f64) {
        let commander = commander_of(&self.session.current, &self.map.blueprints).and_then(|id| {
            let index = self.session.current.units.binary_search_by_key(&id, |unit| unit.id).ok()?;
            Some((id, self.session.current.units[index].health_permille))
        });
        let attacked = self.plan.is_match && self.hearing.attack_alarm.update(commander, dt);
        // Battlefield alerts, once for each new snapshot, aged every frame.
        self.hearing.alerts.age(dt);
        let mut alert_chime = false;
        if self.plan.is_match && !self.plan.watching && self.hearing.alerts_tick != Some(self.session.current.tick) {
            self.hearing.alerts_tick = Some(self.session.current.tick);
            for (before, now) in self.session.steps() {
                alert_chime |= self.hearing.alerts.observe(before, now, player_team(), &self.map.blueprints, commander.map(|(id, _)| id));
            }
        }
        if let Some(me) = self.me().filter(|_| self.plan.is_match && !self.plan.watching) {
            let names = self.player_names();
            let snapshot = std::sync::Arc::clone(&self.session.current);
            self.hearing.alerts.observe_gifts(&snapshot, me, |player| sim_engine::sharing::ally_name(&snapshot, player, &names));
        }
        // New alert lines, and the commander's alarm, read out to a screen reader.
        let new_lines = self.hearing.alerts.take_new_lines();
        if self.preferences.settings.announcements {
            if attacked {
                self.hearing.announcer.say("Commander under attack".to_string());
            }
            for line in new_lines {
                self.hearing.announcer.say(line);
            }
        }
        // Chat and pings from the other players of an online match.
        let mut chat_cue = None;
        if let (Some(chat), Some(status)) = (self.session.chat.as_mut(), self.session.online.as_ref()) {
            chat.age(dt);
            let status = status.lock().map(|status| status.clone()).unwrap_or_default();
            let settings = &self.preferences.settings;
            let news = chat.listen(&status, settings.chat_from, settings.chat_with_strangers, self.map.map_units);
            for at in news.places {
                self.hearing.alerts.note_place(at);
            }
            if self.preferences.settings.announcements {
                news.lines.into_iter().for_each(|line| self.hearing.announcer.say(line));
            }
            chat_cue = news.cue;
        }
        let cancelled = self.session.current.orders_cancelled;
        // Not in an autotest, where the orders are the AI's.
        if cancelled > self.cancelled_seen && self.autotest.is_none() {
            self.hands.feedback.show_rejected(None, "Can't reach there: order cancelled");
        }
        // A new match starts counting again.
        self.cancelled_seen = cancelled;
        let picked = self.hands.selection.take_picked();
        if let Some(sound) = &self.hearing.sound {
            if picked {
                sound.play_select();
            }
            // One soft cue for each click that ordered something, or was refused.
            if let Some(kind) = self.hands.feedback.take_cue() {
                sound.play(audio::SoundEvent { sound: audio::OneShot::Order(order_cue(kind)), gain: self.preferences.settings.interface_gain(), pan: 0.0 });
            }
            self.hearing.movement.update(&self.session.current);
            let sea = f64::from(self.map.water_level);
            let mut beds = with_listener(&self.camera, &self.map.heights, sea, |listener| audio::scene_levels(&self.session.current, &self.hearing.movement, &self.map.blueprints, listener));
            for bed in &mut beds {
                bed.level *= self.preferences.settings.ambience_gain();
            }
            sound.set_beds(&beds);
            if self.hearing.heard_tick != Some(self.session.current.tick) {
                // Every tick this frame took in, but for those long past.
                let steps = self.session.steps();
                let past = steps.len().saturating_sub(FELT_TICKS);
                let mut ticks = Vec::new();
                for (before, now) in steps.skip(past) {
                    ticks.push(with_listener(&self.camera, &self.map.heights, sea, |listener| audio::scene_events(before, now, &self.map.blueprints, listener)));
                    self.hearing.fight_heat.observe(before, now);
                }
                for mut event in audio::together(ticks) {
                    event.gain *= self.preferences.settings.effects_gain();
                    sound.play(event);
                }
                self.hearing.heard_tick = Some(self.session.current.tick);
            }
            sound.set_volume(self.preferences.settings.master_gain());
            // The score plays through a match, and fades away once it is over.
            let heat = self.hearing.fight_heat.update(dt as f32);
            let music = if self.plan.is_match && self.session.current.match_result.is_none() { self.preferences.settings.music_gain() } else { 0.0 };
            sound.set_music(music, heat);
            if attacked {
                sound.play_alarm();
            }
            match chat_cue {
                Some(sim_engine::chat::Cue::Ping) if !attacked && !alert_chime => sound.play(audio::SoundEvent { sound: audio::OneShot::Alert, gain: self.preferences.settings.alerts_gain(), pan: 0.0 }),
                Some(sim_engine::chat::Cue::Line) => sound.play(audio::SoundEvent { sound: audio::OneShot::Order(audio::Cue::Support), gain: self.preferences.settings.interface_gain(), pan: 0.0 }),
                _ => {}
            }
            if alert_chime && !attacked {
                sound.play(audio::SoundEvent { sound: audio::OneShot::Alert, gain: self.preferences.settings.alerts_gain(), pan: 0.0 });
            }
        }
    }
}
