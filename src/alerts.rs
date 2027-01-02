//! Battlefield alerts: a short line for what the player should know about away from the
//! camera, units or base under attack, a structure finished, a factory with nothing to do,
//! running short or storage full, an enemy strategic launch or T4 artillery piece, with a ping on the minimap and a
//! key (Tab) that jumps to the latest. Presentation only: it reads snapshots and never touches
//! the simulation.
//!
//! Kept quiet on purpose (Cody, 2026-12-19: "worried about too much noise spam"): only an
//! attack chimes, and never more often than `CHIME_GAP_SECONDS`; each kind has a cooldown, by
//! area where it has one, which a fight still going on there keeps running, so a long fight in
//! one place is one alert, not one a second; and
//! alerts of a kind that come together are merged into one line with a count.
//!
//! What goes to waste for a while keeps a quiet line of its own until it ends (`Lasting`):
//! materiel storage full, and factories and engineers with nothing to do. Its alert is gone in
//! `FEED_SECONDS`, and in the design owner's match of 2026-12-31 the store then sat full for four
//! minutes with nothing said.

use std::collections::BTreeMap;

use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::components::{SimId, Team};
use crate::sim::world::{EconomyView, SimSnapshot, UnitView, WorkLinkView};

/// How long a line stays in the feed, in seconds; the last second it fades.
pub const FEED_SECONDS: f64 = 8.0;
/// The most lines in the feed: a new one pushes out the oldest.
pub const FEED_LINES: usize = 4;
/// How long a ping shows on the minimap, in seconds.
pub const PING_SECONDS: f64 = 3.0;
/// The least time between two chimes, in seconds, whatever is attacked where.
pub const CHIME_GAP_SECONDS: f64 = 10.0;
/// Alerts of a kind this close together, in world units, are one place: the cooldown covers
/// them all, and they merge.
pub const AREA_UNITS: f64 = 1_500.0;
/// A line takes in more of its kind for this long after it was last added to, in seconds.
const MERGE_SECONDS: f64 = 4.0;
/// A structure finished is only said for those worth at least this much materiel: factories,
/// defenses and the larger works, not every extractor, generator and storage, which go up by
/// the dozen and were half of all lines in a 30-minute AI match (2026-12-19).
pub const FINISHED_MIN_MATERIEL: i64 = 150;
/// How long materiel storage has been full, and a factory or engineer idle, before it gets a
/// lasting line, in ticks: 10 and 30 seconds, long enough that ordinary gaps between orders say
/// nothing.
const LASTING_FULL_TICKS: u32 = 100;
const LASTING_IDLE_TICKS: u32 = 300;
/// Storage that dips below full for less than this, in ticks, has been full all along: what is
/// spent changes from tick to tick.
const FULL_LAPSE_TICKS: u32 = 30;
/// How many places Tab remembers to jump back through.
const JUMP_HISTORY: usize = 8;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Resource {
    Materiel,
    Energy,
}

impl Resource {
    const fn name(self) -> &'static str {
        match self {
            Self::Materiel => "materiel",
            Self::Energy => "energy",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AlertKind {
    /// The player's mobile units hit, the commander aside, which has its own alarm.
    UnitsAttacked,
    /// The player's structures hit.
    BaseAttacked,
    StructureFinished,
    FactoryIdle,
    ShortOf(Resource),
    StorageFull(Resource),
    EnemyLaunch,
    /// The enemy has begun one of the T4 artillery pieces.
    EnemyGameEnderBegun,
    /// And has it finished.
    EnemyGameEnderFinished,
}

impl AlertKind {
    /// Whether it chimes. Only an attack does: the rest are lines to read when there is time.
    pub const fn chimes(self) -> bool {
        matches!(self, Self::UnitsAttacked | Self::BaseAttacked)
    }

    /// Whether the player should act on it now, which draws it in the alarm's red.
    pub const fn urgent(self) -> bool {
        matches!(self, Self::UnitsAttacked | Self::BaseAttacked | Self::EnemyLaunch | Self::EnemyGameEnderBegun | Self::EnemyGameEnderFinished)
    }

    /// How long after it the same kind stays quiet, in the same area where it has a place, in
    /// seconds. 0 for those merged instead.
    const fn cooldown(self) -> f64 {
        match self {
            Self::UnitsAttacked => 25.0,
            Self::BaseAttacked => 30.0,
            Self::FactoryIdle => 45.0,
            Self::ShortOf(_) => 45.0,
            Self::StorageFull(_) => 90.0,
            Self::StructureFinished | Self::EnemyLaunch | Self::EnemyGameEnderBegun | Self::EnemyGameEnderFinished => 0.0,
        }
    }

    /// The line, for `count` of them together, `name` naming the one when it is one.
    fn text(self, count: u32, name: &str) -> String {
        match (self, count) {
            (Self::UnitsAttacked, _) => "Units under attack".to_string(),
            (Self::BaseAttacked, _) => "Base under attack".to_string(),
            (Self::StructureFinished, 1) => format!("{name} finished"),
            (Self::StructureFinished, count) => format!("{count} structures finished"),
            (Self::FactoryIdle, 1) => format!("{name} idle"),
            (Self::FactoryIdle, count) => format!("{count} factories idle"),
            (Self::ShortOf(resource), _) => format!("Running short of {}", resource.name()),
            (Self::StorageFull(resource), _) => format!("{} storage full", capitalized(resource.name())),
            (Self::EnemyGameEnderBegun, 1) => format!("The enemy has begun a T4 {name}"),
            (Self::EnemyGameEnderBegun, count) => format!("The enemy has begun {count} T4 artillery pieces"),
            (Self::EnemyGameEnderFinished, 1) => format!("The enemy's {name} is finished"),
            (Self::EnemyGameEnderFinished, count) => format!("{count} enemy T4 artillery pieces are finished"),
            (Self::EnemyLaunch, 1) => "Enemy strategic missile launched".to_string(),
            (Self::EnemyLaunch, count) => format!("{count} enemy strategic missiles launched"),
        }
    }
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// One line in the feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub kind: AlertKind,
    /// Where it happened, in world units, for those that happen somewhere.
    pub at: Option<[f64; 2]>,
    pub count: u32,
    pub text: String,
    /// Seconds since it was last added to.
    pub age: f64,
    /// Seconds since it first showed, for its ping.
    pub shown: f64,
    /// Which line it is, counting from the match's first.
    pub serial: u64,
}

impl Alert {
    /// How strongly to draw its line, from 1 down to 0 over its last second.
    pub fn strength(&self) -> f32 {
        ((FEED_SECONDS - self.age).clamp(0.0, 1.0)) as f32
    }
}

/// What a lasting line is about.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum LastingKind {
    MaterielFull,
    FactoriesIdle,
    EngineersIdle,
}

/// A line that stays for as long as what it says goes on.
#[derive(Clone, Debug, PartialEq)]
pub struct Lasting {
    pub kind: LastingKind,
    pub text: String,
    /// The units idle that long, to select with a click.
    pub units: Vec<SimId>,
}

/// The feed, the cooldowns, and where Tab jumps.
#[derive(Clone, Debug, Default)]
pub struct Alerts {
    feed: Vec<Alert>,
    /// Each kind's quiet time left, with its place.
    cooling: Vec<(AlertKind, Option<[f64; 2]>, f64)>,
    since_chime: Option<f64>,
    /// The places of the latest alerts, newest last, and how far back Tab has gone.
    places: Vec<[f64; 2]>,
    jumped: usize,
    /// New lines not yet handed to a screen reader (`take_new_lines`), by serial.
    new_lines: Vec<u64>,
    serial: u64,
    lasting: Vec<Lasting>,
    /// When materiel storage filled, and when it was last seen full.
    full: Option<(u32, u32)>,
    /// Since when each idle factory and engineer has been.
    idle: BTreeMap<SimId, u32>,
}

fn raw(value: i32) -> f64 {
    f64::from(value) / 4096.0
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= AREA_UNITS
}

/// Whether a unit is the player's own, here now and not remembered.
fn own(unit: &UnitView, team: Team) -> bool {
    unit.team == team && !unit.ally && !unit.remembered && unit.blueprint != u16::MAX
}

/// How long something has gone on, as minutes and seconds.
fn lasted(ticks: u32) -> String {
    format!("{}:{:02}", ticks / 600, ticks / 10 % 60)
}

/// Nearly empty: under one part in a hundred of what can be stored.
fn short(stored: i64, capacity: i64, income: i64, demand: i64) -> bool {
    stored * 100 <= capacity && demand > income
}

fn full(stored: i64, capacity: i64, income: i64, demand: i64) -> bool {
    capacity > 0 && stored >= capacity && income > demand
}

fn economy_states(economy: &EconomyView) -> [(AlertKind, bool); 4] {
    let e = economy;
    [
        (AlertKind::ShortOf(Resource::Materiel), short(e.mass, e.mass_capacity, e.mass_income, e.mass_demand)),
        (AlertKind::ShortOf(Resource::Energy), short(e.energy, e.energy_capacity, e.energy_income, e.energy_demand)),
        (AlertKind::StorageFull(Resource::Materiel), full(e.mass, e.mass_capacity, e.mass_income, e.mass_demand)),
        (AlertKind::StorageFull(Resource::Energy), full(e.energy, e.energy_capacity, e.energy_income, e.energy_demand)),
    ]
}

impl Alerts {
    pub fn feed(&self) -> &[Alert] {
        &self.feed
    }

    /// What is still going on, a line each, always in the same order.
    pub fn lasting(&self) -> &[Lasting] {
        &self.lasting
    }

    /// Works out the lasting lines from a new snapshot. None once the match is over.
    fn note_lasting(&mut self, current: &SimSnapshot, blueprints: &BlueprintDb) {
        self.lasting.clear();
        if current.match_result.is_some() {
            return;
        }
        let (tick, e) = (current.tick, &current.economy);
        if full(e.mass, e.mass_capacity, e.mass_income, e.mass_demand) {
            self.full = Some((self.full.map_or(tick, |(since, _)| since), tick));
        } else if self.full.is_some_and(|(_, last)| tick - last > FULL_LAPSE_TICKS) {
            self.full = None;
        }
        if let Some((since, _)) = self.full.filter(|(since, _)| tick - since >= LASTING_FULL_TICKS) {
            self.lasting.push(Lasting { kind: LastingKind::MaterielFull, text: format!("Materiel storage full · {}", lasted(tick - since)), units: Vec::new() });
        }
        self.idle.retain(|id, _| current.idle_factories.binary_search(id).is_ok() || current.idle_engineers.binary_search(id).is_ok());
        for (kind, ids, many) in [(LastingKind::FactoriesIdle, &current.idle_factories, "factories"), (LastingKind::EngineersIdle, &current.idle_engineers, "engineers")] {
            let mut longest = 0;
            let mut units = Vec::new();
            for &id in ids {
                let ticks = tick - *self.idle.entry(id).or_insert(tick);
                if ticks >= LASTING_IDLE_TICKS {
                    longest = longest.max(ticks);
                    units.push(id);
                }
            }
            let what = match units[..] {
                [] => continue,
                [one] => current.units.binary_search_by_key(&one, |unit| unit.id).map_or_else(|_| format!("1 of your {many}"), |index| blueprints.get(BlueprintId(current.units[index].blueprint)).name.clone()),
                _ => format!("{} {many}", units.len()),
            };
            self.lasting.push(Lasting { kind, text: format!("{what} idle · {}", lasted(longest)), units });
        }
    }

    /// The lines added since last asked, as they read now, for a screen reader: each new line
    /// once, with what merged into it so far, and not again as more merge in.
    pub fn take_new_lines(&mut self) -> Vec<String> {
        let serials = std::mem::take(&mut self.new_lines);
        self.feed.iter().filter(|alert| serials.contains(&alert.serial)).map(|alert| alert.text.clone()).collect()
    }

    /// The pings to draw on the minimap: where, how far through from 0 to 1, and whether urgent.
    pub fn pings(&self) -> impl Iterator<Item = ([f64; 2], f32, bool)> + '_ {
        self.feed.iter().filter(|alert| alert.shown < PING_SECONDS).filter_map(|alert| Some((alert.at?, (alert.shown / PING_SECONDS) as f32, alert.kind.urgent())))
    }

    /// Ages everything by `dt` seconds, and drops what has run out.
    pub fn age(&mut self, dt: f64) {
        for alert in &mut self.feed {
            alert.age += dt;
            alert.shown += dt;
        }
        self.feed.retain(|alert| alert.age < FEED_SECONDS);
        for cooling in &mut self.cooling {
            cooling.2 -= dt;
        }
        self.cooling.retain(|cooling| cooling.2 > 0.0);
        if let Some(since) = &mut self.since_chime {
            *since += dt;
        }
    }

    /// Where Tab goes: the latest alert's place, and on each press after, the one before,
    /// round again after the oldest. `None` with no place to go.
    pub fn jump(&mut self) -> Option<[f64; 2]> {
        if self.places.is_empty() {
            return None;
        }
        let index = self.places.len() - 1 - self.jumped % self.places.len();
        self.jumped += 1;
        Some(self.places[index])
    }

    /// Makes a place the first that Tab goes to: an alert's, or another player's ping.
    pub fn note_place(&mut self, at: [f64; 2]) {
        self.places.push(at);
        if self.places.len() > JUMP_HISTORY {
            self.places.remove(0);
        }
        self.jumped = 0;
    }

    /// Whether its kind is cooling down there. An attack still going on there keeps it cooling,
    /// and keeps its line up, so that a fight is one alert however long it lasts, and only a
    /// new one after a quiet spell alerts again.
    fn still_cooling(&mut self, kind: AlertKind, at: Option<[f64; 2]>) -> bool {
        let same = |place: Option<[f64; 2]>| match (place, at) {
            (Some(place), Some(at)) => near(place, at),
            _ => true,
        };
        let Some(cooling) = self.cooling.iter_mut().find(|(cooling, place, _)| *cooling == kind && same(*place)) else {
            return false;
        };
        if kind.chimes() {
            cooling.2 = kind.cooldown();
            if let Some(alert) = self.feed.iter_mut().rev().find(|alert| alert.kind == kind && same(alert.at)) {
                alert.age = 0.0;
            }
        }
        true
    }

    /// Adds an alert, merged into a recent line of its kind and place when there is one, unless
    /// its kind is cooling down there. Returns whether it was added.
    fn post(&mut self, kind: AlertKind, at: Option<[f64; 2]>, count: u32, name: &str) -> bool {
        if self.still_cooling(kind, at) {
            return false;
        }
        if kind.cooldown() > 0.0 {
            self.cooling.push((kind, at, kind.cooldown()));
        }
        if let Some(at) = at {
            self.note_place(at);
        }
        let merging = self.feed.iter_mut().rev().find(|alert| {
            alert.kind == kind
                && alert.age < MERGE_SECONDS
                && match (alert.at, at) {
                    (Some(place), Some(at)) => near(place, at) || kind == AlertKind::StructureFinished || kind == AlertKind::FactoryIdle,
                    _ => true,
                }
        });
        if let Some(alert) = merging {
            alert.count += count;
            alert.text = kind.text(alert.count, name);
            alert.age = 0.0;
            alert.at = at.or(alert.at);
            return true;
        }
        if self.feed.len() == FEED_LINES {
            self.feed.remove(0);
        }
        self.serial += 1;
        self.feed.push(Alert { kind, at, count, text: kind.text(count, name), age: 0.0, shown: 0.0, serial: self.serial });
        self.new_lines.push(self.serial);
        true
    }

    /// Looks at what changed from one snapshot to the next, for `team`, the commander left to
    /// its own alarm. Call once a new snapshot arrives. Returns whether to chime.
    pub fn observe(&mut self, previous: &SimSnapshot, current: &SimSnapshot, team: Team, blueprints: &BlueprintDb, commander: Option<SimId>) -> bool {
        if current.tick <= previous.tick {
            return false;
        }
        self.note_lasting(current, blueprints);
        let mut chime = false;
        let mut finished: Vec<(SimId, [f64; 2], &str)> = Vec::new();
        let mut hit_units = None;
        let mut hit_base = None;
        for unit in current.units.iter().filter(|unit| own(unit, team)) {
            let Ok(index) = previous.units.binary_search_by_key(&unit.id, |before| before.id) else {
                continue;
            };
            let before = &previous.units[index];
            let at = [raw(unit.x), raw(unit.y)];
            if before.built_permille < 1000 && unit.built_permille == 1000 && unit.is_structure {
                let def = blueprints.get(BlueprintId(unit.blueprint));
                if def.mass.to_num::<i64>() >= FINISHED_MIN_MATERIEL {
                    finished.push((unit.id, at, def.name.as_str()));
                }
            }
            // Its own builders taking it apart are no attack.
            let reclaimed = |links: &[WorkLinkView], unit: &UnitView| links.iter().any(|link| link.reclaim && link.target[..2] == [unit.x, unit.y]);
            let hurt = unit.health_permille < before.health_permille && before.built_permille == 1000 && Some(unit.id) != commander && !reclaimed(&current.work_links, unit) && !reclaimed(&previous.work_links, before);
            if hurt && unit.is_structure {
                hit_base.get_or_insert(at);
            } else if hurt {
                hit_units.get_or_insert(at);
            }
        }
        for (kind, at) in [(AlertKind::BaseAttacked, hit_base), (AlertKind::UnitsAttacked, hit_units)] {
            if let Some(at) = at {
                chime |= self.post(kind, Some(at), 1, "") && kind.chimes();
            }
        }
        if let Some(&(_, at, name)) = finished.first() {
            self.post(AlertKind::StructureFinished, Some(at), finished.len() as u32, name);
        }
        // A factory just finished is idle as a matter of course: it says finished, not idle.
        let idle: Vec<SimId> = current.idle_factories.iter().copied().filter(|id| previous.idle_factories.binary_search(id).is_err() && !finished.iter().any(|(done, _, _)| done == id)).collect();
        for id in idle {
            if let Ok(index) = current.units.binary_search_by_key(&id, |unit| unit.id) {
                let unit = &current.units[index];
                self.post(AlertKind::FactoryIdle, Some([raw(unit.x), raw(unit.y)]), 1, &blueprints.get(BlueprintId(unit.blueprint)).name);
            }
        }
        for ((kind, now), (_, before)) in economy_states(&current.economy).into_iter().zip(economy_states(&previous.economy)) {
            if now && !before {
                self.post(kind, None, 1, "");
            }
        }
        let launches = current.strategic_launches.iter().filter(|&&launcher| launcher != team).count();
        if launches > 0 {
            self.post(AlertKind::EnemyLaunch, None, launches as u32, "");
        }
        for news in current.game_enders.iter().filter(|news| news.team != team) {
            let kind = if news.finished { AlertKind::EnemyGameEnderFinished } else { AlertKind::EnemyGameEnderBegun };
            self.post(kind, None, 1, &blueprints.get(BlueprintId(news.blueprint)).name);
        }
        if chime && self.since_chime.is_none_or(|since| since >= CHIME_GAP_SECONDS) {
            self.since_chime = Some(0.0);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests;
