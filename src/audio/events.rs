//! What is heard once, from what the latest snapshot shows has happened since the one before:
//! guns fired, lasers and shells striking, units destroyed, and anywhere on the map, a commander
//! blowing up, a strategic missile striking, or one being launched. Call once for each snapshot.

use super::{closeness, Listener, OneShot, SoundEvent};
use crate::render::domes::{fallen, risen, strike_weight};
use crate::render::instances::{great_shot, has_great_gun, Gunnery, ShotLook};
use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::components::{SimId, WreckKind};
use crate::sim::world::{DetonationKind, ProjectileKind, ShieldView, SimSnapshot, UnitView};

/// The fighting carries a little further out than work and engines: in full up to the first of
/// these zooms, gone by the second.
const COMBAT_FULL_ZOOM: f64 = 0.15;
const COMBAT_SILENT_ZOOM: f64 = 0.45;
/// How loud a commander's explosion, and a strategic missile's, are off screen, against on it.
const COMMANDER_OFF_SCREEN: f32 = 0.33;
const NUKE_OFF_SCREEN: f32 = 0.4;
/// The most of each kind of sound started for one snapshot: a battle is heard as a rumble of
/// fire, not a barrage. The nearest and heaviest are kept, a little louder for the rest.
const MOST_GUNS: usize = 4;
const MOST_LASERS: usize = 2;
/// How loud a T1 or T2 unit's laser is, next to a T3 or T4 one's.
const SMALL_LASER_GAIN: f32 = 0.6;
const MOST_MISSILES: usize = 2;
const MOST_IMPACTS: usize = 3;
const MOST_DESTROYED: usize = 3;
const MOST_SHIELD_STRIKES: usize = 2;
const MOST_SHIELD_TURNS: usize = 2;
/// The radius of the widest shield, in world units, which sounds the deepest.
const WIDEST_SHIELD: f32 = 440.0;
/// An artillery installation is heard further out than the rest of the fighting, and off
/// screen: in full zoomed in to the first of these, gone by the second.
const ARTILLERY_FULL_ZOOM: f64 = 0.2;
const ARTILLERY_SILENT_ZOOM: f64 = 0.6;
/// How far an artillery report carries, in world units from the middle of the view: in full
/// within the first, half as loud at about twice that, and gone past the second.
const ARTILLERY_NEAR: f64 = 500.0;
const ARTILLERY_HEARD: f64 = 4_000.0;

fn units_of(raw: i32) -> f32 {
    raw as f32 / 4096.0
}

/// Sounds of one kind for one snapshot: the heaviest kept, then the nearest the middle of the
/// screen, a little louder for those left out.
fn keep(mut events: Vec<SoundEvent>, most: usize, size: impl Fn(&SoundEvent) -> f32) -> Vec<SoundEvent> {
    let count = events.len();
    if count <= most {
        return events;
    }
    events.sort_by(|a, b| size(b).total_cmp(&size(a)).then(a.pan.abs().total_cmp(&b.pan.abs())));
    events.truncate(most);
    let fuller = (count as f32 / most as f32).powf(0.3).min(1.6);
    for event in &mut events {
        event.gain = (event.gain * fuller).min(1.0);
    }
    events
}

/// What is heard of several ticks at once, each as `scene_events` gives it, when one frame takes
/// them all in: no more of each kind than of one tick, so that a slow machine hears a battle and
/// not a barrage, but every great explosion, and one warning.
pub fn together(mut ticks: Vec<Vec<SoundEvent>>) -> Vec<SoundEvent> {
    if ticks.len() <= 1 {
        return ticks.pop().unwrap_or_default();
    }
    let mut kinds: [(usize, Vec<SoundEvent>); 8] = [MOST_GUNS, MOST_LASERS, MOST_MISSILES, MOST_IMPACTS, MOST_SHIELD_STRIKES, MOST_SHIELD_TURNS, MOST_DESTROYED, 1].map(|most| (most, Vec::new()));
    let mut heard = Vec::new();
    let mut artillery: Option<SoundEvent> = None;
    for event in ticks.into_iter().flatten() {
        let kind = match event.sound {
            OneShot::Gun(_) | OneShot::SurveyGun(_) | OneShot::RailGun(_) => 0,
            OneShot::Laser(_) => 1,
            OneShot::Missile(_) | OneShot::Torpedo => 2,
            OneShot::Impact(..) => 3,
            OneShot::ShieldStrike(_) => 4,
            OneShot::ShieldDown(_) | OneShot::ShieldUp(_) => 5,
            OneShot::Destroyed(..) => 6,
            OneShot::LaunchWarning => 7,
            // The loudest report, as within a tick.
            OneShot::Artillery { .. } => {
                if artillery.is_none_or(|loudest| event.gain > loudest.gain) {
                    artillery = Some(event);
                }
                continue;
            }
            _ => {
                heard.push(event);
                continue;
            }
        };
        kinds[kind].1.push(event);
    }
    heard.extend(artillery);
    heard.extend(kinds.into_iter().flat_map(|(most, events)| keep(events, most, size_of)));
    heard
}

fn size_of(event: &SoundEvent) -> f32 {
    match event.sound {
        OneShot::Gun(size) | OneShot::SurveyGun(size) | OneShot::RailGun(size) | OneShot::Impact(size, _) | OneShot::ShieldStrike(size) | OneShot::ShieldDown(size) | OneShot::ShieldUp(size) | OneShot::Destroyed(size, _) | OneShot::Artillery { size, .. } => size,
        _ => 0.5,
    }
}

/// A unit's size for its sound, from 0 to 1: by tier, and by how big it is.
fn unit_size(unit: &UnitView, blueprints: &BlueprintDb) -> f32 {
    let tier = if unit.blueprint == u16::MAX { 1 } else { blueprints.get(BlueprintId(unit.blueprint)).tier };
    (0.15 + 0.2 * f32::from(tier.saturating_sub(1)) + units_of(unit.radius) / 60.0).clamp(0.0, 1.0)
}

/// Everything heard once since `previous`, for `current`.
pub fn scene_events(previous: &SimSnapshot, current: &SimSnapshot, blueprints: &BlueprintDb, listener: &Listener) -> Vec<SoundEvent> {
    let mut events = Vec::new();
    if current.tick == previous.tick {
        return events;
    }
    let near = closeness(listener.zoom, COMBAT_FULL_ZOOM, COMBAT_SILENT_ZOOM);
    let find = |units: &[UnitView], id: SimId| units.binary_search_by_key(&id, |unit| unit.id).ok().map(|index| units[index]);
    // Only what is on screen, and only zoomed in.
    let in_view = |x: i32, y: i32, z: Option<i32>| (listener.point)(x, y, z).filter(|&(_, on_screen)| on_screen && near > 0.0).map(|(across, _)| across);

    let (mut guns, mut lasers, mut missiles, mut impacts, mut destroyed) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // The loudest artillery report this snapshot, if any: heard on screen or off, softer and
    // duller the further off it is.
    let mut artillery: Option<SoundEvent> = None;
    let artillery_zoom = closeness(listener.zoom, ARTILLERY_FULL_ZOOM, ARTILLERY_SILENT_ZOOM);
    // Fired this tick: a new shell or missile, seen leaving its gun.
    for projectile in current.fired() {
        let Some([x, y, z]) = projectile.from else { continue };
        if previous.projectiles.binary_search_by_key(&projectile.id, |seen| seen.id).is_ok() {
            continue;
        }
        let gunnery = Gunnery::of(projectile.faction);
        let shooter = (projectile.kind == ProjectileKind::Shell)
            .then(|| find(&current.units, projectile.source))
            .flatten()
            .filter(|unit| unit.blueprint != u16::MAX)
            .map(|unit| blueprints.fielded(unit.blueprint, unit.faction));
        let look = shooter.and_then(|shooter| ShotLook::fired(shooter, projectile.splash, f64::from(units_of(z)) < listener.sea));
        // A T4 unit's howitzers, and a great gun's shots, are as big as an installation's, and are
        // heard as one's.
        let installation = shooter.filter(|blueprint| (blueprint.is_structure() && blueprint.weapon.is_some_and(|weapon| weapon.artillery)) || (blueprint.tier >= 4 && (look == Some(ShotLook::Artillery) || great_shot(projectile.damage) > 1.0)));
        if let Some(blueprint) = installation {
            let distance = (f64::from(units_of(x)) - listener.focus[0]).hypot(f64::from(units_of(y)) - listener.focus[1]);
            let carries = (1.0 / (1.0 + ((distance - ARTILLERY_NEAR).max(0.0) / ARTILLERY_NEAR).powi(2))) * ((ARTILLERY_HEARD - distance) / (ARTILLERY_HEARD - ARTILLERY_NEAR)).clamp(0.0, 1.0);
            let gain = artillery_zoom * carries as f32;
            if gain > 0.01 && artillery.is_none_or(|loudest| gain > loudest.gain) {
                let size = if blueprint.tier >= 3 { 1.0 } else { 0.55 };
                let far = (distance / ARTILLERY_HEARD).clamp(0.0, 1.0) as f32;
                let pan = (listener.point)(x, y, Some(z)).map_or(0.0, |(across, _)| across);
                artillery = Some(SoundEvent { sound: OneShot::Artillery { size, far, gunnery }, gain, pan });
            }
            continue;
        }
        let Some(across) = in_view(x, y, Some(z)) else { continue };
        let sound = match projectile.kind {
            // A bomb falls quietly, until it lands.
            ProjectileKind::Shell if look == Some(ShotLook::Bomb) => continue,
            ProjectileKind::Shell if look == Some(ShotLook::Torpedo) => OneShot::Torpedo,
            ProjectileKind::Shell if look == Some(ShotLook::AirMissile) => OneShot::Missile(gunnery),
            ProjectileKind::Shell | ProjectileKind::Discharge => {
                let shooter = find(&current.units, projectile.source);
                let size = if projectile.kind == ProjectileKind::Discharge {
                    0.9
                } else if shooter.is_some_and(|unit| unit.blueprint != u16::MAX && has_great_gun(blueprints.get(BlueprintId(unit.blueprint)))) {
                    1.0
                } else {
                    let tier = shooter.filter(|unit| unit.blueprint != u16::MAX).map_or(1, |unit| blueprints.get(BlueprintId(unit.blueprint)).tier);
                    (0.15 + 0.22 * f32::from(tier.saturating_sub(1)) + units_of(projectile.splash) / 200.0).clamp(0.0, 1.0)
                };
                // A Directorate gun is heard as its own, and so is a Breakers' rail gun.
                match gunnery {
                    Gunnery::Powder => OneShot::Gun(size),
                    Gunnery::Field => OneShot::SurveyGun(size),
                    Gunnery::Rail => OneShot::RailGun(size),
                }
            }
            ProjectileKind::TacticalMissile | ProjectileKind::Interceptor => OneShot::Missile(gunnery),
            // A strategic launch is heard everywhere as a warning, below.
            ProjectileKind::StrategicMissile | ProjectileKind::Beam => continue,
        };
        let event = SoundEvent { sound, gain: near, pan: across };
        if matches!(sound, OneShot::Missile(_) | OneShot::Torpedo) { missiles.push(event) } else { guns.push(event) }
    }
    // What struck this tick. A laser's beam is fired and strikes within the tick: it is heard
    // from where it was fired.
    let detonated = |x: i32, y: i32| current.detonations.iter().any(|detonation| detonation.x == x && detonation.y == y);
    let stopped = |id: SimId| current.shield_impacts.binary_search_by_key(&id, |hit| hit.projectile).is_ok();
    for struck in &current.landed {
        match struck.kind {
            ProjectileKind::Beam => {
                let [x, y, z] = struck.from.unwrap_or([struck.x, struck.y, struck.z]);
                if let Some(across) = in_view(x, y, Some(z)) {
                    // A tank's is softer than a ship's or a T4 unit's.
                    let small = find(&current.units, struck.source).is_some_and(|unit| unit.blueprint != u16::MAX && blueprints.get(BlueprintId(unit.blueprint)).tier <= 2);
                    let gain = if small { near * SMALL_LASER_GAIN } else { near };
                    lasers.push(SoundEvent { sound: OneShot::Laser(Gunnery::of(struck.faction)), gain, pan: across });
                }
            }
            // A strategic missile is heard everywhere, below, and what a shield stops rings it.
            ProjectileKind::StrategicMissile => {}
            _ if stopped(struck.id) => {}
            kind => {
                if let Some(across) = in_view(struck.x, struck.y, Some(struck.z)) {
                    let heavier = if kind == ProjectileKind::TacticalMissile { 0.3 } else { 0.0 };
                    let size = (0.1 + units_of(struck.splash) / 150.0 + heavier).clamp(0.0, 1.0);
                    impacts.push(SoundEvent { sound: OneShot::Impact(size, Gunnery::of(struck.faction)), gain: near, pan: across });
                }
            }
        }
    }
    // Shields struck, and those that broke or came up.
    let mut shield_strikes = Vec::new();
    for hit in &current.shield_impacts {
        if let Some(across) = in_view(hit.point[0], hit.point[1], Some(hit.point[2])) {
            shield_strikes.push(SoundEvent { sound: OneShot::ShieldStrike(strike_weight(hit, previous)), gain: near, pan: across });
        }
    }
    let mut shield_turns = Vec::new();
    let mut turned = |shield: &ShieldView, sound: fn(f32) -> OneShot| {
        if let Some(across) = in_view(shield.center[0], shield.center[1], Some(shield.center[2])) {
            shield_turns.push(SoundEvent { sound: sound((units_of(shield.radius) / WIDEST_SHIELD).min(1.0)), gain: near, pan: across });
        }
    };
    fallen(previous, current).for_each(|shield| turned(shield, OneShot::ShieldDown));
    risen(previous, current).for_each(|shield| turned(shield, OneShot::ShieldUp));
    // Units destroyed: gone since the snapshot before, leaving debris where they stood. A unit
    // that only goes out of sight leaves none, and is not heard.
    let new_debris: Vec<[i32; 3]> = current
        .wrecks
        .iter()
        .filter(|wreck| wreck.kind == WreckKind::Debris && previous.wrecks.binary_search_by_key(&wreck.id, |seen| seen.id).is_err())
        .map(|wreck| [wreck.x, wreck.y, wreck.radius])
        .collect();
    let gone: Vec<&UnitView> = previous.units.iter().filter(|unit| !unit.remembered && find(&current.units, unit.id).is_none()).collect();
    for unit in &gone {
        let reach = i64::from(unit.radius) * 2 + 4096;
        let left_debris = new_debris.iter().any(|&[x, y, _]| (i64::from(x - unit.x)).pow(2) + (i64::from(y - unit.y)).pow(2) <= reach * reach);
        if !left_debris || detonated(unit.x, unit.y) {
            continue;
        }
        if let Some(across) = in_view(unit.x, unit.y, Some(unit.z)) {
            destroyed.push(SoundEvent { sound: OneShot::Destroyed(unit_size(unit, blueprints), Gunnery::of(unit.faction)), gain: near, pan: across });
        }
    }
    // Units that blow up as they die, by how wide the blast reaches; a commander's is heard
    // everywhere, below.
    for blast in current.blasts.iter().filter(|blast| !detonated(blast.x, blast.y)) {
        if let Some(across) = in_view(blast.x, blast.y, None) {
            let size = (0.3 + units_of(blast.radius) / 300.0).clamp(0.0, 1.0);
            // Whose it was: the nearest of its side's that went with it.
            let away = |unit: &UnitView| (i64::from(unit.x - blast.x)).pow(2) + (i64::from(unit.y - blast.y)).pow(2);
            let gunnery = gone.iter().filter(|unit| unit.team == blast.team).min_by_key(|unit| away(unit)).map_or_else(Gunnery::default, |unit| Gunnery::of(unit.faction));
            destroyed.push(SoundEvent { sound: OneShot::Destroyed(size, gunnery), gain: near, pan: across });
        }
    }
    events.extend(keep(guns, MOST_GUNS, size_of));
    events.extend(keep(lasers, MOST_LASERS, size_of));
    events.extend(keep(missiles, MOST_MISSILES, size_of));
    events.extend(keep(impacts, MOST_IMPACTS, size_of));
    events.extend(keep(shield_strikes, MOST_SHIELD_STRIKES, size_of));
    events.extend(keep(shield_turns, MOST_SHIELD_TURNS, size_of));
    events.extend(keep(destroyed, MOST_DESTROYED, size_of));
    events.extend(artillery);

    // Heard wherever the camera is: loudest in view, softer off it, from its side of the screen.
    for detonation in &current.detonations {
        let gunnery = Gunnery::of(detonation.faction);
        let (sound, off_screen) = match detonation.kind {
            DetonationKind::Commander => (OneShot::CommanderExplosion(gunnery), COMMANDER_OFF_SCREEN),
            DetonationKind::StrategicMissile => (OneShot::Nuke(gunnery), NUKE_OFF_SCREEN),
        };
        let (across, on_screen) = (listener.point)(detonation.x, detonation.y, None).unwrap_or((0.0, false));
        events.push(SoundEvent { sound, gain: if on_screen { 1.0 } else { off_screen }, pan: across });
    }
    if !current.strategic_launches.is_empty() || !current.game_enders.is_empty() {
        events.push(SoundEvent { sound: OneShot::LaunchWarning, gain: 1.0, pan: 0.0 });
    }
    events
}
