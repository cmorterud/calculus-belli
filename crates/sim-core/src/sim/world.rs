use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hasher;
use std::sync::Arc;
use twox_hash::XxHash64;

use super::blueprints::{BlueprintDb, BlueprintId, FactionId, Res, Rings, UnitClass};
use super::air::{bomb_lands_on, BOMB_GRAVITY};
use super::combat::{dome_entry, entry_hit, firing_solution_within, missile_velocity, probe_surface, probe_terrain, shot_is_clear, GRAVITY};
use super::commands::SimCommand;
use super::components::{BuildTask, AntiAir, Artillery, BombBay, Falling, Flight, Homing,
    Blueprinted, Builder, Combat, Construction, Factory, Footprint, Health, MoveClass, Order, OrderKind, OrderQueue, Patrol,
    Intel, Launcher, Missile, Stunning, MissileDefense, Upgrading, Discharged, DischargeOrder, DischargeWeapon, Paused, PlayerId, Position, Projectile, Shield, SimId, Team, Turning, Turret, UnitStats, Velocity, Veterancy,
    Settling, Wreck, WreckKind, rotate_toward, LeavingFactory, RallyKind, RallyStop, Transport,
};
use super::config::{
    SimConfig, TARGET_SEARCH_INTERVAL, TERRAIN_CELL_UNITS, WRECK_AIR_KEEP_SIXTEENTHS, WRECK_HEALTH_PERMILLE, WRECK_SINK_PULL_RAW, WRECK_SINK_SPEED_RAW,
    WRECK_SUNK_PERMILLE, WRECK_WATER_KEEP_SIXTEENTHS,
};
use super::flowfield::{nearest_passable_cell_for, FlowField, FlowSample};
use super::formation::{plan_formation_facing, within, Travel, AIR_FORMATION_SPACING_RADII, FORMATION_SPACING_RADII};
use super::production::{Economy, WorkKind, WorkLink};
use super::spatial::{GridUnit, Layer, SpatialGrid};
use super::terrain::Terrain;
use super::visibility::{Sense, Visibility, VISION_REFRESH_TICKS};
use crate::math::fp::{fp_int, sqrt_wide, wide_mul, Fp, Vec2Fp, Vec3Fp, FP_FRAC_BITS};
use crate::math::rect::RectFp;
use crate::math::rng::SimRng;

mod checksum;
mod cleanup;
mod firing;
mod movement;
mod orders;
mod projectiles;
mod routes;
mod sensing;
mod shut_in;
mod snapshot;
mod veterancy;
mod views;

use movement::straight_way_is_clear;
pub use sensing::decoy_spot;
use snapshot::projectile_view;
pub use veterancy::{COMMANDER_PROMOTION_HEAL_PERMILLE, COMMANDER_VET_MASS, MAX_RANK, PROMOTION_HEAL_PERMILLE, RANK_HEALTH_PERMILLE, VET_MASS_PERMILLE_BY_TIER, VET_MASS_PERMILLE_SUPPORT, VET_REGEN_ROWS, vet_regen_per_second, vet_threshold};
pub use views::{BlastView, BuildQueueView, ContactView, Detonation, DetonationKind, EconomyView, FactoryView, GameEnderNews, KnownStructure, MissileQueueView, OrderStopView, PlanStep, PlanStepKind, PlayerStatsView, PlayerTally, PlayerView, ProjectileKind, ProjectileView, RallyStopView, RefitView, SensorRangeView, ShieldImpactView, ShieldView, SimSnapshot, StormView, UnitPlanView, UnitRatesView, UnitSpendingView, UnitView, WorkLinkView, WreckMotion, WreckView, point_blank};

/// How far under the water a dived submarine's middle is: its radius, so that its top is just
/// under, but never deeper than the sea's floor, which a T4 submarine is too tall for.
pub fn dived_depth(radius: Fp) -> Fp {
    radius.min(fp_int(super::terrain::SEA_DEPTH_UNITS))
}

/// Whether the sea covers what stands with its middle at `middle`: its top is under the water. No
/// sea is deep enough to cover a T4 seabed walker standing, so it folds its legs as it wades in, and
/// is never taller than `STOOPED_UNITS` there (2026-12-27).
fn under_the_sea(stats: &UnitStats, middle: Fp, water: Fp) -> bool {
    let tall = stats.radius * 2;
    let tall = if stats.move_class == MoveClass::Seabed { tall.min(fp_int(STOOPED_UNITS)) } else { tall };
    middle - stats.radius + tall < water
}

/// How tall a T4 seabed walker is with its legs folded under it, a little less than the sea is deep:
/// nine tenths of the bundled maps' seas hide it.
pub const STOOPED_UNITS: i32 = 45;
/// How far under the water a ship's torpedoes start (2026-11-25).
const TORPEDO_LAUNCH_DEPTH_UNITS: i32 = 8;
/// A torpedo leaves at this share of its top speed, about a ship's speed, and reaches its top speed
/// in this many ticks, two seconds, as the inspiration's do (2026-11-25).
const TORPEDO_LAUNCH_SHARE: i32 = 3;
const TORPEDO_SPEED_UP_TICKS: i32 = 20;

/// A ground attack's shell must come down this close to its spot, or the unit walks closer.
const GROUND_SHOT_REACH_UNITS: i32 = 8;
/// How long a unit passes over a target that the ground stops its shots at.
pub(super) const BLOCKED_TARGET_TICKS: u32 = 50;
/// How far below the ground a ground attack aims: a sixteenth of a unit.
const GROUND_AIM_DEPTH: Fp = Fp::from_bits(256);
/// Long enough for a bomb to fall from any aircraft's height.
const BOMB_LIFETIME_TICKS: u32 = 100;
/// How wide flak scatters for the aircraft it is aimed at: on top of its weapon's spread, an
/// eighth of how far the aircraft flies while the shell is in the air. A strategic bomber at 40
/// a tick, 25 ticks off, gets 125 more; a gunship hovering over its target, none.
const FLAK_LEAD_ERROR: i32 = 8;
/// The same for an anti-air gun's shells, which have no blast to make up for it: a fifth of how far
/// the aircraft flies while they are in the air. T1 Mobile Anti-Air hits a T1 bomber nearly every
/// time, a T1 interceptor most times, an air scout more often than not, and a spy plane, the
/// fastest and highest, next to never. Homing missiles, a SAM's, always hit.
const GUN_LEAD_ERROR: i32 = 5;
/// Settings for spawning a unit.
#[derive(Copy, Clone, Debug)]
pub struct UnitSpawn {
    pub position: Vec2Fp,
    pub team: Team,
    /// The player it belongs to, on `team`.
    pub owner: PlayerId,
    pub max_speed: Fp,
    pub radius: Fp,
    pub health: Fp,
    pub range: Fp,
    pub reload_ticks: u32,
    pub projectile_speed: Fp,
    pub projectile_damage: Fp,
    pub projectile_splash: Fp,
    pub is_structure: bool,
    pub vision: Fp,
}

/// How a match ended.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MatchResult {
    Winner(Team),
    Draw,
}

/// A Discharge shell that landed, where, and on whose dome if it struck one.
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize)]
struct DischargeImpact {
    def: super::blueprints::DischargeDef,
    source: SimId,
    team: Team,
    point: (i32, i32),
    dome: Option<SimId>,
}

/// How close, in units, an enemy must come to see a cloaked unit without deep scan.
pub const CLOAK_REVEAL_UNITS: i32 = 100;

/// From this tier up, the experimentals, a unit's extra weapons spread their fire
/// (`ExtraWeapon::spreads`, the design owner's pick, 2026-12-05). Every unit below keeps its
/// weapons on the nearest target, as before.
pub const SPREAD_FIRE_TIER: u8 = 4;
/// Below this speed, in raw `Fp` units a tick, a unit counts as stopped for a missile launcher
/// choosing what to fire at: half a unit a tick.
const MISSILE_STILL_SPEED_RAW: i64 = 1 << (FP_FRAC_BITS - 1);

/// A blast waiting to be applied.
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Explosion {
    x: i32,
    y: i32,
    radius: Fp,
    damage: Fp,
    /// Who gets the credit for what it destroys.
    source: Option<SimId>,
    /// An EMP blast stuns what it reaches this many ticks.
    stun: u32,
}

/// Mixed into the world's seed for the scatter streams, so that they do not repeat its numbers.
const SCATTER_SEED: u64 = 0x5CA7_7E25_0FF5_E7ED;

#[derive(Copy, Clone, serde::Serialize, serde::Deserialize)]
struct PendingShot {
    source: SimId,
    team: Team,
    from: Vec3Fp,
    to: Vec3Fp,
    speed: Fp,
    damage: Fp,
    splash: Fp,
    /// For a Discharge shell, its rule, worked out where it lands.
    discharge: Option<super::blueprints::DischargeDef>,
    missile: Option<MissileShot>,
    /// A shot at an aircraft, that steers itself to it.
    homing: Option<SimId>,
    /// A bomb, with the velocity of the aircraft that dropped it.
    bomb: Option<Vec3Fp>,
    /// How far from where it is aimed an artillery shell may land.
    spread: Fp,
    /// A torpedo, steering under the water.
    underwater: bool,
    /// What it hits is stunned this many ticks.
    stun: u32,
    /// A shell aims where this unit will be when it arrives (§7.1, Leading Shots).
    lead: Option<hecs::Entity>,
    /// A shell at an aircraft that does not steer: it flies straight to where the aircraft will
    /// be if it holds its course.
    fused: bool,
    /// Flak, which also scatters the more, the faster the aircraft and the longer the flight.
    flak: bool,
    /// An artillery shell, lobbed in a high arc to come down on where it was aimed
    /// (GAME_SPECIFICATION.md §7, Artillery): how high, in thousandths of the distance.
    lobbed: Option<u16>,
    /// No dome stops it (`WeaponDef::pierces_shields`).
    #[serde(default)]
    pierces: bool,
    /// The rings of shells it is, rather than one (`WeaponDef::rings`).
    #[serde(default)]
    rings: Rings,
}

/// How long a strategic defense's interceptor flies to meet its nuclear missile, at most, in
/// ticks: less if the missile would strike sooner.
pub const INTERCEPTOR_FLIGHT_TICKS: u32 = 30;
/// How wide an interceptor's burst is drawn, in world units.
const INTERCEPTOR_BURST_UNITS: i32 = 40;

/// A strategic defense's interceptor, flying to the nuclear missile it was fired at. Where they
/// meet is worked out at launch from the missile's path, which is fixed, so it never misses: on
/// the tick it arrives, the missile is destroyed, even if the defense is gone by then.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Interceptor {
    id: SimId,
    team: Team,
    /// The defense that fired it.
    source: SimId,
    from: Vec3Fp,
    meet: Vec3Fp,
    /// The nuclear missile.
    target: SimId,
    launched: u32,
    arrives: u32,
}

impl Interceptor {
    /// Where it is on this tick: from its defense to the meeting, picking up speed as it goes.
    fn position(&self, tick: u32) -> Vec3Fp {
        let flight = i64::from((self.arrives - self.launched).max(1));
        let flown = i64::from(tick.saturating_sub(self.launched)).min(flight);
        // A share that starts at half speed and ends at one and a half: s = (t + t²) / 2.
        let share = |from: Fp, to: Fp| {
            let gap = i64::from(to.to_bits()) - i64::from(from.to_bits());
            let along = gap * (flown * flight + flown * flown) / (2 * flight * flight);
            Fp::from_bits((i64::from(from.to_bits()) + along) as i32)
        };
        Vec3Fp::new(share(self.from.x, self.meet.x), share(self.from.y, self.meet.y), share(self.from.z, self.meet.z))
    }

    fn view(&self, tick: u32) -> ProjectileView {
        let at = self.position(tick);
        let bits = |point: Vec3Fp| [point.x.to_bits(), point.y.to_bits(), point.z.to_bits()];
        ProjectileView {
            id: self.id,
            team: self.team,
            x: at.x.to_bits(),
            y: at.y.to_bits(),
            z: at.z.to_bits(),
            kind: ProjectileKind::Interceptor,
            source: self.source,
            from: (tick == self.launched + 1).then(|| bits(self.from)),
            splash: fp_int(INTERCEPTOR_BURST_UNITS).to_bits(),
            damage: 0,
            faction: FactionId::GARRISON,
        }
    }
}

/// A nuclear missile on its way out of a silo or a submarine's hatch (2026-11-25): the doors
/// open over `SILO_DOOR_TICKS`, the missile rises out once they are open, and they close behind
/// it. `ticks` counts from the order.
#[derive(Copy, Clone, serde::Serialize, serde::Deserialize)]
struct SiloLaunch {
    shot: PendingShot,
    ticks: u32,
}

/// How long a silo's doors take to open, and to close.
pub const SILO_DOOR_TICKS: u32 = 30;
/// How long they stay open once the missile is on its way, for it to rise clear: its lift, at its
/// lift speed, and a little more.
pub const SILO_OPEN_TICKS: u32 = 25;
/// A launch from the order until the doors are closed again.
pub const SILO_SEQUENCE_TICKS: u32 = SILO_DOOR_TICKS * 2 + SILO_OPEN_TICKS;

/// How far open a silo's doors are, from 0 to `SILO_DOOR_TICKS`, this many ticks into a launch.
pub const fn silo_doors_open(ticks: u32) -> u32 {
    if ticks <= SILO_DOOR_TICKS {
        ticks
    } else if ticks <= SILO_DOOR_TICKS + SILO_OPEN_TICKS {
        SILO_DOOR_TICKS
    } else {
        SILO_SEQUENCE_TICKS.saturating_sub(ticks)
    }
}

/// What a launcher gives the missile it fires.
#[derive(Copy, Clone, serde::Serialize, serde::Deserialize)]
struct MissileShot {
    cruise_height: Fp,
    strategic: bool,
    inner_radius: Fp,
    inner_damage: Fp,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct SimWorld {
    /// Every unit, projectile and wreck's components. A copy of the world copies them too
    /// (`ecs_copy::Ecs`).
    pub ecs: super::ecs_copy::Ecs,
    pub terrain: Terrain,
    pub spatial_grid: SpatialGrid,
    pub flow_field: FlowField,
    pub rng: SimRng,
    /// Where scattering shots land, a stream for each team, both seeded alike: on a mirrored map,
    /// the same shot on each side draws the same numbers, and Red's are turned about the map's
    /// middle, so the sides stay mirror images. From the one shared stream, whichever side fired
    /// first drew first, and the sides parted ways.
    pub scatter_rngs: [SimRng; 2],
    /// Submarines on the surface, by id: on the water like ships, seen and fired on as ships are,
    /// and free to fire their deck guns. Every other submarine is submerged.
    pub surfaced: Vec<SimId>,
    pub config: SimConfig,
    pub current_tick: u32,
    pub next_sim_id: u32,
    /// How many units each player has had, which sets each new unit's `UnitStats::phase`: the
    /// turn it takes at work done every so many ticks, such as looking for a target. By player,
    /// so that a unit and its mirror image on the other team take the same turn: counted by
    /// team, in a team match a player's units took turns one off their opposite number's, and
    /// the teams stopped playing as mirror images within a minute.
    pub units_spawned: Vec<u32>,
    /// Sorted by `SimId`: spawns append, despawns retain order. Any loop whose order
    /// can affect results iterates these, never a `hecs` query.
    pub units: Vec<(SimId, hecs::Entity)>,
    pub projectiles: Vec<(SimId, hecs::Entity)>,
    /// Box obstacles added to the terrain, for the renderer.
    pub obstacles: Vec<RectFp>,
    /// Not in a saved match, which plays on with the game's own.
    #[serde(skip, default = "BlueprintDb::shared")]
    pub blueprints: Arc<BlueprintDb>,
    pub visibility: Visibility,
    /// Each player's team, by player: two players, Blue's and Red's, unless `set_players` says
    /// otherwise.
    pub players: Vec<Team>,
    /// Each player's faction, by player (`data/factions.toml`): the Garrison Corps unless
    /// `set_faction` says otherwise. A faction builds its own copies of the units its tempo
    /// applies to (`BlueprintDb::variant`).
    pub factions: Vec<FactionId>,
    /// By player.
    pub economies: Vec<Economy>,
    /// What each player has destroyed and lost, by player (`PlayerTally`). Not hashed.
    pub tallies: Vec<PlayerTally>,
    pub deposits: Vec<(u32, u32)>,
    /// Geothermal vents, by cell (GAME_SPECIFICATION.md §3.4). A plant is built with one at the
    /// middle of its footprint.
    pub vents: Vec<(u32, u32)>,
    /// The structure on each occupied terrain cell, by cell index.
    pub occupancy: BTreeMap<u32, SimId>,
    pub wrecks: Vec<(SimId, hecs::Entity)>,
    /// Wrecks still falling or sinking (`Settling`), sorted by `SimId`.
    pub settling_wrecks: Vec<(SimId, hecs::Entity)>,
    pub builders: Vec<(SimId, hecs::Entity)>,
    pub factories: Vec<(SimId, hecs::Entity)>,
    /// Silos, with their missile queues (`MissileQueue`), sorted by `SimId`.
    pub silos: Vec<(SimId, hecs::Entity)>,
    pub structures: Vec<(SimId, hecs::Entity)>,
    pub patrols: Vec<(SimId, hecs::Entity)>,
    /// Units that are not builders with movement orders waiting, sorted by `SimId`.
    pub order_queues: Vec<(SimId, hecs::Entity)>,
    /// Units with a veteran rank, sorted by `SimId`.
    pub veterans: Vec<(SimId, hecs::Entity)>,
    /// Shield generators, sorted by `SimId`.
    pub shields: Vec<(SimId, hecs::Entity)>,
    /// Projectiles that are missiles, sorted by `SimId`.
    pub missiles: Vec<(SimId, hecs::Entity)>,
    /// Missile defenses, sorted by `SimId`.
    pub missile_defenses: Vec<(SimId, hecs::Entity)>,
    /// Commanders and structures upgrading in place, sorted by `SimId`.
    pub upgrading: Vec<(SimId, hecs::Entity)>,
    /// Units with sensors, stealth fields, jamming, or cloaks, sorted by `SimId`.
    pub intel: Vec<(SimId, hecs::Entity)>,
    /// Units with field enhancements, and those with one under way, sorted by `SimId`.
    pub enhanced: Vec<(SimId, hecs::Entity)>,
    pub enhancing: Vec<(SimId, hecs::Entity)>,
    /// Units charging a teleport, and those counting down to blowing up, sorted by `SimId`.
    pub teleporting: Vec<(SimId, hecs::Entity)>,
    pub self_destructing: Vec<(SimId, hecs::Entity)>,
    /// Units their own builders reclaimed to nothing this tick, which its end takes off the map.
    #[serde(default)]
    pub taken_apart: Vec<SimId>,
    /// Units an enemy is capturing, sorted by `SimId`, and those worked on this tick.
    pub being_captured: Vec<(SimId, hecs::Entity)>,
    /// Aircraft, and airfields, sorted by `SimId`.
    pub aircraft: Vec<(SimId, hecs::Entity)>,
    /// Units with anti-torpedo charges, sorted by `SimId`.
    pub torpedo_defenses: Vec<(SimId, hecs::Entity)>,
    /// Submarines, and units that walk the seabed, sorted by `SimId`.
    pub submarines: Vec<(SimId, hecs::Entity)>,
    pub seabed_walkers: Vec<(SimId, hecs::Entity)>,
    /// Structures giving neighbors adjacency bonuses they use, as (giver, receiver), sorted.
    /// Worked out with the economy from the structures there, so not hashed.
    pub adjacency_links: Vec<(SimId, SimId)>,
    /// Air transports, sorted by `SimId`.
    pub transports: Vec<(SimId, hecs::Entity)>,
    /// Land units on their way to board a transport, sorted by `SimId`.
    pub boarding: Vec<(SimId, hecs::Entity)>,
    /// Units inside transports, off the map and out of `units`, sorted by `SimId`.
    pub carried: Vec<(SimId, hecs::Entity)>,
    pub airfields: Vec<(SimId, hecs::Entity)>,
    /// Units that are stunned or held in a tractor beam, and units with tractor beams, sorted by
    /// `SimId`. Worked out from what is hashed, so they are not hashed themselves.
    pub disabled: Vec<(SimId, hecs::Entity)>,
    pub tractors: Vec<(SimId, hecs::Entity)>,
    /// Storms roaming where units died (GAME_SPECIFICATION.md §12), oldest first.
    pub storms: Vec<super::exotic::Storm>,
    /// Stuns from this tick's hits and blasts, applied with the damage.
    pub(super) pending_stuns: Vec<(hecs::Entity, u32)>,
    /// Units that tractor beams take hold of this tick: by whom, and whom.
    pub(super) pending_grabs: Vec<(SimId, SimId)>,
    pub(super) captured_this_tick: Vec<SimId>,
    /// For each team, the cloaked enemies it cannot see this tick, sorted by `SimId`. Worked out
    /// again every tick from what is hashed, so it is not hashed itself.
    pub(crate) concealed: [Vec<SimId>; 2],
    /// By team: the enemy units it has on radar, deep scan, or, under the water, sonar, that no
    /// stealth hides, in `SimId` order. They can be fired at as if seen.
    detected: [Vec<SimId>; 2],
    /// By team: the enemy structures it has found, in `SimId` order (`KnownStructure`). Hashed.
    pub known_structures: [Vec<KnownStructure>; 2],
    /// Missiles shot down this tick, from where to where. Only for drawing, so not in the checksum.
    interceptions: Vec<[[i32; 3]; 2]>,
    /// Strategic interceptors in flight, in the order they were fired, which is `SimId` order.
    interceptors: Vec<Interceptor>,
    /// Missiles shot down this tick, sorted by `SimId`: a nuclear one strikes nothing, and so is
    /// not `landed`.
    shot_down: Vec<SimId>,
    /// Nuclear missiles on their way out of their silos, in the order they were fired. Hashed.
    silo_launches: Vec<SiloLaunch>,
    /// Torpedo decoys in the water, and the tick each sinks. Only for drawing: what they do is in
    /// the torpedoes they lure (`Homing::lure`).
    decoys: Vec<([i32; 3], u32)>,
    /// Groups on a formation move, by the route they share.
    pub formations: BTreeMap<u32, Travel>,
    /// While a `SimCommand::Faced` is applied, the way it has its units face where they arrive.
    order_facing: Option<Vec2Fp>,
    /// While a `SimCommand::Faced` is applied, the one grid all its ground units stand in at the
    /// goal, its spacing, and whose each spot is, by id, however many routes their kinds and
    /// widths split them into.
    order_grid: Option<(super::formation::Formation, Fp, Vec<SimId>)>,
    /// By player.
    pub commanders: Vec<Option<SimId>>,
    /// By player: whose commander has died, which puts them out of the match.
    pub eliminated: Vec<bool>,
    pub match_result: Option<MatchResult>,
    /// Where each team's commander started, for the AI's plans and the camera. Fixed for the
    /// match, and set from the map, so it is not hashed: the map's terrain is.
    pub starts: [Vec2Fp; 2],
    /// Where each player's commander started, by player. In a 1v1 the same as `starts`.
    pub player_starts: Vec<Vec2Fp>,
    pub(super) economy_dirty: bool,
    /// Who worked on what this tick. Rebuilt every tick and only used for drawing,
    /// so it is not part of the checksum.
    pub(crate) work_links: Vec<WorkLink>,
    /// What each factory spent this tick. Rebuilt every tick and only used for showing,
    /// so it is not part of the checksum.
    pub(super) factory_spending: Vec<(SimId, Res, Res)>,
    /// Who put build power into what this tick: the job, what kind of work, who, and how much.
    /// Rebuilt every tick and only used for showing, so it is not part of the checksum.
    pub(super) work_sources: Vec<(SimId, WorkKind, SimId, Fp)>,
    /// What each job this tick costs a tick at full speed, and all the power put into it, in the
    /// order of job and kind. Rebuilt every tick and only used for showing, so not hashed.
    pub(super) work_demand: Vec<(SimId, WorkKind, Res, Res, Fp)>,
    /// The upkeep each unit paid this tick: shields, intel, cloaks, stealth, jamming, and
    /// teleports. Rebuilt every tick and only used for showing, so not hashed.
    pub(super) upkeep_paid: Vec<(SimId, Res)>,
    /// Units whose order was cancelled this tick because they cannot reach it, sorted by `SimId`.
    pub(super) unreachable: Vec<SimId>,
    /// How many orders each player has had cancelled that way, for telling them.
    /// Only for showing, so it is not part of the checksum.
    orders_cancelled: Vec<u32>,
    max_mobile_radius: i32,
    max_structure_radius: i32,
    pending_shots: Vec<PendingShot>,
    /// Each hit, and who caused it.
    pub(super) pending_hits: Vec<(hecs::Entity, Fp, Option<SimId>)>,
    /// Hits queued from outside the simulation (`strike`), dealt with the next tick's.
    strikes: Vec<(SimId, Fp)>,
    pending_explosions: Vec<Explosion>,
    /// Shells that came down on a shield this tick, and what they do to it.
    pending_shield_hits: Vec<(SimId, Fp)>,
    /// Discharge shells that landed this tick, to be worked out once the shells have all moved.
    pending_discharges: Vec<DischargeImpact>,
    /// Blasts and shells that land on the ground this tick, which also hit debris.
    pending_wreck_blasts: Vec<Explosion>,
    dead_units: Vec<SimId>,
    dead_projectiles: Vec<SimId>,
    /// Projectiles that struck something, or ran out, this tick, where they did: for drawing
    /// them all the way to what they hit. Not part of the game state.
    landed: Vec<ProjectileView>,
    /// Direct shield contacts for drawing, outside the simulation checksum.
    shield_impacts: Vec<ShieldImpactView>,
    /// Units' blasts as they were destroyed this tick, for drawing. Not part of the game state.
    blasts: Vec<BlastView>,
    /// Commanders' death blasts this tick, where, as raw `Fp` bits, and their factions: heard
    /// wherever the camera is, so kept whether or not anyone sees them. Not part of the game state.
    commander_blasts: Vec<([i32; 2], FactionId)>,
    /// Projectiles fired this tick, by id, and where from as raw `Fp` bits: for drawing a new
    /// shell leaving its gun, not where its first tick took it. Not part of the game state.
    launched: Vec<(SimId, [i32; 3])>,
    /// The T4 structures begun and finished this tick, for everyone to be told of. Only told, so
    /// neither hashed nor saved.
    pub(super) game_ender_news: Vec<GameEnderNews>,
    /// What each hit took off its target this tick, kept only when asked for (`log_hits`): for
    /// measuring what units do in a match. Not part of the game state.
    #[serde(skip)]
    hit_log: Option<Vec<Hit>>,
}

/// One hit, as `SimWorld::hits` gives it.
#[derive(Copy, Clone, Debug)]
pub struct Hit {
    /// Who dealt it, while it still stood.
    pub by: Option<SimId>,
    pub target: SimId,
    pub blueprint: Option<BlueprintId>,
    pub team: Team,
    /// The health it took, no more than the target had left, and the target's whole health.
    pub taken: Fp,
    pub of: Fp,
}

impl SimWorld {
    /// Puts back what a saved match leaves out, from `start`, its world as the match began. False
    /// if that is another map or other sides.
    pub(crate) fn wake(&mut self, start: &Self) -> bool {
        self.blueprints = Arc::clone(&start.blueprints);
        self.flow_field.wake();
        self.players == start.players && self.terrain.wake(&start.terrain)
    }

    pub fn new(config: SimConfig, seed: u64) -> Self {
        let mut rng = SimRng::new(seed);
        let terrain = Terrain::generate(config.map_units, config.terrain, &mut rng);
        Self::build(config, rng, terrain)
    }

    /// A world on terrain from a map file rather than generated.
    pub fn with_terrain(config: SimConfig, seed: u64, terrain: Terrain) -> Self {
        assert_eq!(config.map_units, terrain.map_units(), "the terrain must fill the map");
        Self::build(config, SimRng::new(seed), terrain)
    }

    fn build(config: SimConfig, rng: SimRng, terrain: Terrain) -> Self {
        let spatial_grid = SpatialGrid::new(config.map_units);
        let flow_field = FlowField::new(&terrain);
        let visibility = Visibility::new(config.map_units);
        Self {
            ecs: super::ecs_copy::Ecs::default(),
            terrain,
            spatial_grid,
            flow_field,
            surfaced: Vec::new(),
            scatter_rngs: [SimRng::new(rng.state() ^ SCATTER_SEED), SimRng::new(rng.state() ^ SCATTER_SEED)],
            rng,
            config,
            current_tick: 0,
            next_sim_id: 0,
            units_spawned: vec![0; 2],
            units: Vec::new(),
            projectiles: Vec::new(),
            obstacles: Vec::new(),
            blueprints: Arc::new(BlueprintDb::standard()),
            visibility,
            players: vec![Team::Blue, Team::Red],
            factions: vec![FactionId::GARRISON; 2],
            economies: vec![Economy::default(), Economy::default()],
            tallies: vec![PlayerTally::default(); 2],
            deposits: Vec::new(),
            vents: Vec::new(),
            occupancy: BTreeMap::new(),
            wrecks: Vec::new(),
            settling_wrecks: Vec::new(),
            builders: Vec::new(),
            factories: Vec::new(),
            silos: Vec::new(),
            structures: Vec::new(),
            patrols: Vec::new(),
            order_queues: Vec::new(),
            veterans: Vec::new(),
            shields: Vec::new(),
            missiles: Vec::new(),
            missile_defenses: Vec::new(),
            upgrading: Vec::new(),
            intel: Vec::new(),
            enhanced: Vec::new(),
            enhancing: Vec::new(),
            teleporting: Vec::new(),
            self_destructing: Vec::new(),
            taken_apart: Vec::new(),
            being_captured: Vec::new(),
            aircraft: Vec::new(),
            submarines: Vec::new(),
            seabed_walkers: Vec::new(),
            adjacency_links: Vec::new(),
            transports: Vec::new(),
            boarding: Vec::new(),
            carried: Vec::new(),
            torpedo_defenses: Vec::new(),
            airfields: Vec::new(),
            disabled: Vec::new(),
            tractors: Vec::new(),
            storms: Vec::new(),
            pending_stuns: Vec::new(),
            pending_grabs: Vec::new(),
            captured_this_tick: Vec::new(),
            concealed: [Vec::new(), Vec::new()],
            detected: [Vec::new(), Vec::new()],
            known_structures: [Vec::new(), Vec::new()],
            interceptions: Vec::new(),
            interceptors: Vec::new(),
            shot_down: Vec::new(),
            silo_launches: Vec::new(),
            decoys: Vec::new(),
            formations: BTreeMap::new(),
            order_facing: None,
            order_grid: None,
            commanders: vec![None, None],
            eliminated: vec![false, false],
            starts: [Vec2Fp::ZERO; 2],
            player_starts: vec![Vec2Fp::ZERO; 2],
            match_result: None,
            economy_dirty: false,
            work_links: Vec::new(),
            factory_spending: Vec::new(),
            work_sources: Vec::new(),
            work_demand: Vec::new(),
            upkeep_paid: Vec::new(),
            unreachable: Vec::new(),
            orders_cancelled: vec![0; 2],
            max_mobile_radius: 0,
            max_structure_radius: 0,
            pending_shots: Vec::new(),
            pending_hits: Vec::new(),
            strikes: Vec::new(),
            pending_explosions: Vec::new(),
            pending_wreck_blasts: Vec::new(),
            pending_shield_hits: Vec::new(),
            pending_discharges: Vec::new(),
            dead_units: Vec::new(),
            dead_projectiles: Vec::new(),
            landed: Vec::new(),
            shield_impacts: Vec::new(),
            blasts: Vec::new(),
            commander_blasts: Vec::new(),
            launched: Vec::new(),
            game_ender_news: Vec::new(),
            hit_log: None,
        }
    }

    /// From now on, keeps each tick's hits for `hits`.
    pub fn log_hits(&mut self) {
        self.hit_log = Some(Vec::new());
    }

    /// The last tick's hits, in the order they were dealt: none unless `log_hits` asked for them.
    pub fn hits(&self) -> &[Hit] {
        self.hit_log.as_deref().unwrap_or_default()
    }

    /// Does the one-time map preparation now, so that it cannot land on the first tick.
    /// Call after adding obstacles. Safe to skip: it would otherwise run on first use.
    pub fn prepare_map(&mut self) {
        self.flow_field.prepare(&self.terrain);
    }

    pub fn add_box_obstacle(&mut self, rect: RectFp) {
        self.terrain.add_box_obstacle(rect);
        self.flow_field.invalidate();
        self.obstacles.push(rect);
    }

    pub(super) fn next_id(&mut self) -> SimId {
        let id = SimId(self.next_sim_id);
        self.next_sim_id += 1;
        id
    }

    /// Sets who plays, each player's team by player, before anything is spawned: the first
    /// player of each team is the one its team's units go to unless a player is named.
    pub fn set_players(&mut self, teams: &[Team]) {
        assert!(self.units.is_empty(), "players are set before anything is spawned");
        assert!(teams.contains(&Team::Blue) && teams.contains(&Team::Red), "both teams have players");
        self.players = teams.to_vec();
        self.factions = vec![FactionId::GARRISON; teams.len()];
        self.units_spawned = vec![0; teams.len()];
        self.economies = vec![Economy::default(); teams.len()];
        self.tallies = vec![PlayerTally::default(); teams.len()];
        self.commanders = vec![None; teams.len()];
        self.eliminated = vec![false; teams.len()];
        self.orders_cancelled = vec![0; teams.len()];
        self.player_starts = vec![Vec2Fp::ZERO; teams.len()];
    }

    /// Sets a player's faction, before anything of theirs is spawned: the units they build from
    /// then on are their faction's (`BlueprintDb::variant`).
    pub fn set_faction(&mut self, player: PlayerId, faction: FactionId) {
        assert!(faction.index() < self.blueprints.factions().len(), "no faction {faction:?} in the unit data");
        self.factions[player.index()] = faction;
    }

    /// A player's faction.
    pub fn faction_of(&self, player: PlayerId) -> FactionId {
        self.factions.get(player.index()).copied().unwrap_or_default()
    }

    /// Where a player started: their own start in a team match, or their team's in a 1v1.
    pub fn start_of(&self, player: PlayerId) -> Vec2Fp {
        self.player_starts.get(player.index()).copied().filter(|&at| at != Vec2Fp::ZERO).unwrap_or(self.starts[self.players[player.index()].index()])
    }

    /// A team's first player, who owns its units unless a player is named.
    pub fn first_player(&self, team: Team) -> PlayerId {
        PlayerId(self.players.iter().position(|&of| of == team).expect("both teams have players") as u8)
    }

    /// A team's players, in order.
    pub fn players_of(&self, team: Team) -> impl Iterator<Item = PlayerId> + '_ {
        self.players.iter().enumerate().filter(move |&(_, &of)| of == team).map(|(index, _)| PlayerId(index as u8))
    }

    pub fn spawn_unit(&mut self, spawn: UnitSpawn) -> SimId {
        self.spawn_unit_as(spawn, MoveClass::Land)
    }

    /// Aircraft can start anywhere on the map, even over water or cliffs.
    pub(super) fn spawn_unit_as(&mut self, spawn: UnitSpawn, move_class: MoveClass) -> SimId {
        assert!(self.terrain.passable_for(move_class, spawn.position), "unit spawned where it cannot be");
        self.spawn_unit_anywhere(spawn, move_class)
    }

    /// Spawns a unit even where it could not move, such as a factory's bay, which it then
    /// drives out of.
    pub(super) fn spawn_unit_anywhere(&mut self, spawn: UnitSpawn, move_class: MoveClass) -> SimId {
        assert!(self.terrain.in_bounds(spawn.position), "unit spawned outside the map");
        let id = self.next_id();
        let phase = self.units_spawned[spawn.owner.index()];
        self.units_spawned[spawn.owner.index()] += 1;
        // Ships float on the water.
        let ground = match move_class {
            MoveClass::Naval | MoveClass::Hover => self.terrain.height_at(spawn.position).max(self.terrain.water_level()),
            MoveClass::Submarine => self.terrain.water_level() - dived_depth(spawn.radius) - spawn.radius,
            _ => self.terrain.height_at(spawn.position),
        };
        let entity = self.ecs.spawn((
            id,
            Position(Vec3Fp::new(spawn.position.x, spawn.position.y, ground + spawn.radius)),
            Velocity(Vec3Fp::ZERO),
            UnitStats {
                max_speed: spawn.max_speed,
                radius: spawn.radius,
                team: spawn.team,
                owner: spawn.owner,
                move_class,
                is_structure: spawn.is_structure,
                vision: spawn.vision,
                phase,
            },
            Health { current: spawn.health, max: spawn.health },
            Combat {
                range: spawn.range,
                reload_ticks: spawn.reload_ticks,
                ticks_until_ready: 0,
                projectile_speed: spawn.projectile_speed,
                projectile_damage: spawn.projectile_damage,
                projectile_splash: spawn.projectile_splash,
                target: None,
                forced_target: None,
                line_blocked: false,
                closing: None,
                chasing: false,
                blocked: super::components::Blocked::NONE,
                ground_target: None,
                enabled: true,
            },
            Order::IDLE,
        ));
        self.units.push((id, entity));
        let largest = if spawn.is_structure { &mut self.max_structure_radius } else { &mut self.max_mobile_radius };
        *largest = (*largest).max(spawn.radius.to_bits());
        id
    }

    /// Spawns a projectile directly. Units use this through firing; tests and benchmarks can call it.
    pub fn spawn_projectile(&mut self, position: Vec3Fp, projectile: Projectile) -> SimId {
        let id = self.next_id();
        let entity = self.ecs.spawn((id, Position(position), projectile));
        self.projectiles.push((id, entity));
        self.launched.push((id, [position.x.to_bits(), position.y.to_bits(), position.z.to_bits()]));
        id
    }

    pub(super) fn max_mobile_radius(&self) -> i32 {
        self.max_mobile_radius
    }

    pub(super) fn max_structure_radius(&self) -> i32 {
        self.max_structure_radius
    }

    pub(super) fn find_unit(&self, id: SimId) -> Option<(usize, hecs::Entity)> {
        let index = self.units.binary_search_by_key(&id, |unit| unit.0).ok()?;
        Some((index, self.units[index].1))
    }

    pub fn unit_entity(&self, id: SimId) -> Option<hecs::Entity> {
        self.find_unit(id).map(|(_, entity)| entity)
    }

    pub fn unit_position(&self, id: SimId) -> Option<Vec3Fp> {
        let (_, entity) = self.find_unit(id)?;
        Some(self.ecs.get::<&Position>(entity).ok()?.0)
    }

    pub fn unit_health(&self, id: SimId) -> Option<Fp> {
        let (_, entity) = self.find_unit(id)?;
        Some(self.ecs.get::<&Health>(entity).ok()?.current)
    }

    /// Queues a hit of `damage` on a unit, from no one, as a shell's that lands on it would be:
    /// dealt at the end of the next tick, and, if it takes all the unit's health, destroying it
    /// there, wreck and all. For tests and scripted scenarios. Does nothing if there is no such unit.
    pub fn strike(&mut self, id: SimId, damage: Fp) {
        self.strikes.push((id, damage));
    }

    pub fn unit_order(&self, id: SimId) -> Option<Order> {
        let (_, entity) = self.find_unit(id)?;
        Some(*self.ecs.get::<&Order>(entity).ok()?)
    }

    /// Advances the world by exactly one 100 ms deterministic tick. Commands are applied
    /// in slice order, so callers must supply the same order on every instance.
    pub fn advance_tick(&mut self, commands: &[SimCommand]) {
        self.game_ender_news.clear();
        self.step_commands(commands);
        self.rebuild_grid();
        self.step_movement();
        self.step_transports();
        self.rebuild_grid();
        self.step_visibility();
        self.step_combat();
        self.step_projectiles();
        self.resolve_discharges();
        self.step_production();
        self.step_cleanup();
        self.current_tick += 1;
    }

    /// Whether a unit is a seabed walker under the water, which only torpedoes reach.
    pub fn sunk(&self, id: SimId) -> bool {
        self.find_unit(id).is_some_and(|(_, entity)| {
            let (Ok(stats), Ok(position)) = (self.ecs.get::<&UnitStats>(entity), self.ecs.get::<&Position>(entity)) else { return false };
            stats.move_class == MoveClass::Seabed && under_the_sea(&stats, position.0.z, self.terrain.water_level())
        })
    }

    pub fn rebuild_grid(&mut self) {
        let terrain = &self.terrain;
        let surfaced = &self.surfaced;
        let mut query = self.ecs.query::<(&Position, &UnitStats, &Order, Option<&Flight>, Option<&Velocity>, Option<&Builder>)>();
        let view = query.view();
        self.spatial_grid.rebuild(self.units.iter().map(|&(id, entity)| {
            let (position, stats, order, flight, velocity, builder) = view.get(entity).expect("unit list only holds live units");
            GridUnit {
                id,
                entity,
                team: stats.team,
                x: position.0.x.to_bits(),
                y: position.0.y.to_bits(),
                z: position.0.z.to_bits(),
                radius: stats.radius.to_bits(),
                is_structure: stats.is_structure,
                // A landed aircraft is on the ground.
                is_air: flight.is_some_and(Flight::airborne),
                // A seabed walker under the water is as submerged as a submarine.
                is_sub: (stats.move_class == MoveClass::Submarine && surfaced.binary_search(&id).is_err())
                    || (stats.move_class == MoveClass::Seabed && under_the_sea(stats, position.0.z, terrain.water_level())),
                is_naval: (stats.move_class == MoveClass::Naval && !stats.is_structure) || (stats.move_class == MoveClass::Submarine && surfaced.binary_search(&id).is_ok()),
                is_submarine: stats.move_class == MoveClass::Submarine,
                is_landed: flight.is_some_and(|flight| !flight.airborne()),
                // A builder standing still at work has somewhere to be: a unit that bumps into it
                // has not reached the crowd round its own goal. Counted as settled, a commander
                // building beside a factory stopped the engineers coming out of it short of the
                // rally point, stuck against it.
                is_idle: order.kind == OrderKind::Idle && builder.is_none_or(|builder| builder.tasks.is_empty()),
                velocity: velocity.map_or([0, 0], |velocity| [velocity.0.x.to_bits(), velocity.0.y.to_bits()]),
            }
        }));
    }

    /// Every player's figures for a watcher (`PlayerStatsView`), seen or not.
    pub fn player_stats(&self) -> Vec<PlayerStatsView> {
        let mut all = vec![(0_u32, 0_i64); self.players.len()];
        for &(_, entity) in &self.units {
            let (Ok(stats), Ok(blueprint)) = (self.ecs.get::<&UnitStats>(entity), self.ecs.get::<&Blueprinted>(entity)) else {
                continue;
            };
            if let Some(tally) = all.get_mut(stats.owner.index()) {
                tally.0 += 1;
                if !stats.is_structure {
                    tally.1 += self.blueprints.get(blueprint.0).mass.to_num::<i64>();
                }
            }
        }
        (0..self.players.len())
            .map(|index| PlayerStatsView { economy: self.economies[index].view(), units: all[index].0, army: all[index].1, tally: self.tallies.get(index).copied().unwrap_or_default() })
            .collect()
    }
}
