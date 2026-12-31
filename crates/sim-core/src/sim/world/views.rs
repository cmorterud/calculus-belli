//! What the renderer, the interface and a watcher see of a match: plain copies of one tick's state,
//! gathered in a `SimSnapshot`. `snapshot.rs` fills them in.

use super::*;

/// Read-only unit state for the renderer. Values are raw `Fp` bits.
/// A T4 structure begun or finished (`Blueprint::is_game_ender`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GameEnderNews {
    pub team: Team,
    /// Its raw blueprint id, the data's unit.
    pub blueprint: u16,
    pub finished: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnitView {
    pub id: SimId,
    pub team: Team,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub radius: i32,
    /// Raw blueprint id, or `u16::MAX` for a unit without one: for a faction's copy, the id of
    /// the data's unit it was made from (`BlueprintDb::base`).
    pub blueprint: u16,
    /// Whose copy it is (`Blueprint::faction`), for the screen to draw in its faction's look: the
    /// Garrison Corps for anything every faction shares.
    #[serde(default)]
    pub faction: FactionId,
    pub health_permille: u16,
    /// 1000 once finished.
    pub built_permille: u16,
    pub is_structure: bool,
    /// Which way the body faces, as a raw unit vector. Zero for units that turn instantly.
    pub facing: [i32; 2],
    /// Which way the weapon points, as a raw unit vector. Zero for weapons that do not swivel.
    pub aim: [i32; 2],
    /// Which way its first extra weapons point, as `aim` does: a battleship's other turrets.
    pub extra_aims: [[i32; 2]; 3],
    /// How far each turning gun's barrels are raised, the main one's and then its extra
    /// weapons', as the raw sine of their elevation. Zero for level, or for a gun that does not turn.
    pub pitches: [i32; 4],
    /// A factory making something, or a builder at work, with the power to do it. For drawing.
    pub working: bool,
    /// What a factory is building, as a raw blueprint id, and how far along it is in
    /// thousandths, so that it shows in the bay, and which way it faces there, in quarter
    /// turns from east toward north: 0 east, 1 north, 2 west, 3 south. Anyone who can see the
    /// factory sees it.
    pub assembling: Option<(u16, u16, u8)>,
    /// What a structure is upgrading into, as a raw blueprint id, and how far along it is in
    /// thousandths, so that it shows changing as it goes. A factory's upgrade is the head of its
    /// queue. Anyone who can see it sees it.
    pub upgrade: Option<(u16, u16)>,
    /// An enemy structure out of sight, as the viewer last saw it (`KnownStructure`): drawn
    /// faded, with the health it had then. It may be gone.
    pub remembered: bool,
    /// Whether it belongs to an ally: a player of its team other than the one looking, or on a
    /// team that is not the viewer's, other than its first. Theirs to command, not the person's, so it cannot be selected.
    pub ally: bool,
    /// Whose it is, where the viewer knows: not for an enemy structure remembered out of sight.
    /// The interface shows it in that player's color.
    pub owner: Option<PlayerId>,
}

/// A rally stop: how units go to it, and where it is, as raw `Fp` bits with the ground's height.
pub type RallyStopView = (RallyKind, [i32; 3]);

/// A factory's production state, for the build menu. Only for the viewer's team.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FactoryView {
    pub id: SimId,
    pub queue: Vec<u16>,
    pub repeat: bool,
    pub progress_permille: u16,
    /// Where new units go, as raw `Fp` bits: x, y, and ground height.
    pub rally: Option<[i32; 3]>,
    /// Every stop of its rally, `rally` the first, when it is more than one plain move.
    pub rally_route: Vec<RallyStopView>,
}

impl FactoryView {
    /// Every stop new units go to, in order.
    pub fn rally_stops(&self) -> Vec<RallyStopView> {
        match self.rally {
            Some(point) if self.rally_route.is_empty() => vec![(RallyKind::Move, point)],
            _ => self.rally_route.clone(),
        }
    }
}

/// A silo's missile queue, for its order buttons: apart from any factory's queue. Only for the
/// viewer's team.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MissileQueueView {
    pub id: SimId,
    /// The missile it builds.
    pub missile: u16,
    /// Missiles it has still been told to build.
    pub ordered: u32,
    /// Whether it keeps building whenever it has room.
    pub repeat: bool,
    pub progress_permille: u16,
}

/// What a step in a unit's plan is.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlanStepKind {
    Move,
    AttackMove,
    Attack,
    /// Firing at a spot on the ground. The player chose it, so fog of war does not hide it.
    AttackGround,
    Build,
    Support,
    Patrol,
}

/// One of the viewer's aircraft on a trip to refuel and be repaired (`Flight::refit`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RefitView {
    pub aircraft: SimId,
    /// The airfield it is going to, waiting over, or on.
    pub staging: SimId,
    /// On a pad.
    pub docked: bool,
    /// Its place in the line waiting over the airfield for a pad, from 1 for the next to land,
    /// or 0 while it is on its way or on a pad.
    pub place: u16,
}

/// One place a unit intends to go or work, as raw `Fp` bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlanStep {
    pub kind: PlanStepKind,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// For a build that has not started: the width of its outline, as raw `Fp` bits like the rest.
    pub pending_width: i32,
}

/// A unit's pending orders, in the order it will carry them out. Only for the viewer's team.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnitPlanView {
    pub id: SimId,
    pub steps: Vec<PlanStep>,
}

/// A builder's orders, in the order it will carry them out. Only for the viewer's team.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BuildQueueView {
    pub id: SimId,
    pub tasks: Vec<BuildTask>,
}

/// Where one unit's order that can still be moved will take it. Only for the viewer's team.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OrderStopView {
    pub unit: SimId,
    pub task: BuildTask,
    /// Raw `Fp` bits.
    pub position: [i32; 3],
}

/// What a structure or commander makes and spends, in tenths per second. Only for the viewer's team.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnitRatesView {
    pub id: SimId,
    pub mass_income: i32,
    pub energy_income: i32,
    /// What a factory is really spending: less than its full rate during a stall, and more with help.
    pub mass_use: i32,
    pub energy_use: i32,
}

/// What one of the viewer's units would spend at full speed, in tenths per second: its share of
/// the work it is putting build power into, and its upkeep. Only for the viewer's team.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnitSpendingView {
    pub id: SimId,
    pub mass: i32,
    pub energy: i32,
}

/// A builder that is doing work this tick, and where. Only present while work is really
/// happening, so not while walking to a site, waiting, or out of resources.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorkLinkView {
    pub builder: SimId,
    /// Where the work is being done, as raw `Fp` bits.
    pub target: [i32; 3],
    /// Reclaiming takes mass back, instead of spending it.
    pub reclaim: bool,
}

/// Read-only wreck state. Values are raw `Fp` bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WreckView {
    pub id: SimId,
    pub x: i32,
    pub y: i32,
    /// Its middle, half its radius over the ground at rest.
    pub z: i32,
    pub radius: i32,
    pub mass: i32,
    pub energy: i32,
    pub kind: WreckKind,
    /// On its way down, or at rest.
    pub motion: WreckMotion,
}

/// Whether a wreck is falling through the air, sinking through the water, or at rest
/// (`Settling`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WreckMotion {
    #[default]
    Still,
    Falling,
    Sinking,
}

/// A player as the score panel shows them (GAME_SPECIFICATION.md §17.2): what the viewer can see
/// of their units, and, for a player of the viewer's team or a viewer who sees everything, their
/// income and where they started. An enemy's income and base stay hidden behind the fog.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerView {
    pub team: Team,
    /// Out of the match: their commander has fallen.
    pub out: bool,
    /// Their units the viewer can see now, and what the mobile ones among them cost, in mass.
    /// Enemy structures remembered out of sight do not say whose they were, so they are not here.
    pub units: u32,
    pub army: i64,
    /// Mass income a second, as `EconomyView::mass_income`.
    pub mass_income: Option<i64>,
    /// What they have stored and room for, to share with them.
    pub stores: Option<Stores>,
    /// Their start, as raw `Fp` bits.
    pub start: Option<[i32; 2]>,
}

/// What a player has stored, and the most they can store, in whole units.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stores {
    pub mass: i64,
    pub mass_capacity: i64,
    pub energy: i64,
    pub energy_capacity: i64,
}

/// What a player has destroyed and lost in the match so far, for watchers and replays. Kept
/// alongside the match, never read by it, and not part of its checksum.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerTally {
    /// Enemy units and structures they made the final hit on.
    pub kills: u32,
    /// What those cost, in mass, as much as had been built of each.
    pub mass_killed: i64,
    /// Their own units and structures destroyed, by anything.
    pub losses: u32,
    pub mass_lost: i64,
    /// Units and structures they finished, from factories and builders alike (factory
    /// upgrades and missiles kept in a silo are not new units). For the world tally.
    #[serde(default)]
    pub built: u32,
    /// Their commanders destroyed.
    #[serde(default)]
    pub commanders_lost: u32,
    /// Strategic missiles they launched.
    #[serde(default)]
    pub missiles: u32,
}

/// Everything about a player that a watcher sees, whoever's sight the snapshot is in: their
/// economy, their army, and what they have destroyed and lost. For watching a match and replays;
/// a person playing is shown only their own.
#[derive(Copy, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlayerStatsView {
    pub economy: EconomyView,
    /// All their units and structures, seen or not.
    pub units: u32,
    /// What their mobile units cost, in mass.
    pub army: i64,
    pub tally: PlayerTally,
}

impl EconomyView {
    /// A team's economy: what its players hold, earn, and spend, added up, building at the pace of
    /// the slowest of them, so that one player stalling shows.
    pub fn team(players: &[Self]) -> Self {
        players.iter().fold(Self { satisfaction_permille: 1000, ..Self::default() }, |sum, player| Self {
            mass: sum.mass + player.mass,
            energy: sum.energy + player.energy,
            mass_capacity: sum.mass_capacity + player.mass_capacity,
            energy_capacity: sum.energy_capacity + player.energy_capacity,
            mass_income: sum.mass_income + player.mass_income,
            energy_income: sum.energy_income + player.energy_income,
            mass_demand: sum.mass_demand + player.mass_demand,
            energy_demand: sum.energy_demand + player.energy_demand,
            satisfaction_permille: sum.satisfaction_permille.min(player.satisfaction_permille),
            mass_reclaim: sum.mass_reclaim + player.mass_reclaim,
            energy_reclaim: sum.energy_reclaim + player.energy_reclaim,
            mass_reclaimed: sum.mass_reclaimed + player.mass_reclaimed,
            energy_reclaimed: sum.energy_reclaimed + player.energy_reclaimed,
        })
    }
}

/// The viewer's economy, in whole units and per-second rates.
#[derive(Copy, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EconomyView {
    pub mass: i64,
    pub energy: i64,
    pub mass_capacity: i64,
    pub energy_capacity: i64,
    pub mass_income: i64,
    pub energy_income: i64,
    pub mass_demand: i64,
    pub energy_demand: i64,
    /// How much of demand is being met, in thousandths.
    pub satisfaction_permille: u16,
    /// What reclaim is bringing in now, a second, and what it has brought in all match.
    pub mass_reclaim: i64,
    pub energy_reclaim: i64,
    pub mass_reclaimed: i64,
    pub energy_reclaimed: i64,
}

/// An enemy structure a team has seen, or had on radar (GAME_SPECIFICATION.md §9, Remembered
/// Structures). Structures do not move, so once found one stays on the team's map, as it was
/// when last seen, and can be fired at, until the team sees that it is gone. Values are raw
/// `Fp` bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KnownStructure {
    pub id: SimId,
    /// What it is, as a raw blueprint id: `None` while it has only been on radar.
    pub blueprint: Option<u16>,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub radius: i32,
    /// Its health, building, and facing when last seen.
    pub health_permille: u16,
    pub built_permille: u16,
    pub facing: [i32; 2],
    pub aim: [i32; 2],
    /// Destroyed or captured since. The team does not know until it sees the spot, so it is
    /// still drawn; but nothing fires at it of its own accord, as there is nothing there.
    pub gone: bool,
}

/// An enemy contact on radar that the viewer cannot see. Values are raw `Fp` bits. A decoy has
/// no unit; the interface shows it like any other, and an attack on it goes there and finds
/// nothing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ContactView {
    pub unit: Option<SimId>,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub is_air: bool,
    pub is_naval: bool,
    pub is_sub: bool,
    pub is_structure: bool,
}

/// Read-only projectile state for the renderer. Values are raw `Fp` bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectileView {
    pub id: SimId,
    pub team: Team,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub kind: ProjectileKind,
    /// The unit that fired it, so that a new shell shows that unit firing.
    pub source: SimId,
    /// Where it was fired from, as raw `Fp` bits, on the tick it was fired only: by then it has
    /// flown a tick, so it is drawn leaving its gun from here.
    pub from: Option<[i32; 3]>,
    /// How far its blast reaches when it lands, as raw `Fp` bits: zero for a direct hit. For
    /// drawing an explosion of the right size.
    pub splash: i32,
    /// What it does to what it hits, in whole points, so that a great gun's shot is drawn as one.
    #[serde(default)]
    pub damage: i32,
    /// The faction whose gun fired it, seen or not, so that a shell from a gun out of sight still
    /// looks its faction's. Drawing only: filled in as the snapshot is made (`SimWorld::shot_faction`).
    #[serde(default)]
    pub faction: FactionId,
}

/// A projectile stopped at a shield's surface, for effects. Positions are raw Fp bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShieldImpactView {
    pub projectile: SimId,
    pub team: Team,
    pub dome_team: Team,
    pub point: [i32; 3],
    pub center: [i32; 3],
    pub splash: i32,
}

/// A unit's blast as it is destroyed, where it was and how far it reaches, as raw `Fp` bits: for
/// drawing an explosion as wide as the damage it does.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlastView {
    pub team: Team,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
}

/// A detonation heard across the whole map, seen or not: a strategic missile striking, or a
/// commander blowing up as it dies. For the sound, which plays it wherever the camera is.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Detonation {
    pub kind: DetonationKind,
    /// Where, as raw `Fp` bits.
    pub x: i32,
    pub y: i32,
    /// The faction whose missile or commander it was, so that it sounds its own.
    #[serde(default)]
    pub faction: FactionId,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DetonationKind {
    StrategicMissile,
    Commander,
}

/// What a projectile is, for drawing it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ProjectileKind {
    Shell,
    /// Drawn larger and brighter.
    Discharge,
    TacticalMissile,
    StrategicMissile,
    /// A strategic missile defense's interceptor, flying up to meet a nuclear missile: drawn as
    /// a large, bright missile with a thick trail, so that it can be followed.
    Interceptor,
    /// A laser's beam, drawn as a line from `from`, its muzzle, to where it struck.
    Beam,
}

/// A shield generator's dome, for drawing and for the command panel. Values are raw `Fp` bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShieldView {
    /// The generator.
    pub id: SimId,
    pub team: Team,
    /// The middle of the dome, on the ground, or for a ship's on the water.
    pub center: [i32; 3],
    pub radius: i32,
    /// How high it rises at its middle: its radius, unless flattened.
    pub height: i32,
    pub health_permille: u16,
    /// Whether the dome is standing. Not while it recharges, is paused, or is still being built.
    pub up: bool,
    /// Ticks until a collapsed dome comes back. Zero otherwise.
    pub recharging: u32,
}

/// One of the viewer's working sensors, for drawing what they cover. Values are raw `Fp` bits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SensorRangeView {
    pub center: [i32; 2],
    /// Zero for none.
    pub radar: i32,
    pub deep_scan: i32,
}

/// A copy of the state the renderer needs from one tick, sorted by `SimId`.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SimSnapshot {
    pub tick: u32,
    pub units: Vec<UnitView>,
    pub projectiles: Vec<ProjectileView>,
    /// Projectiles gone since the last tick, at the point where they struck, or ran out. One
    /// fired this tick too, at something within a tick's flight, says where from, and is in no
    /// snapshot's `projectiles` (`point_blank`).
    pub landed: Vec<ProjectileView>,
    /// Direct contacts with a shield this tick, sorted by projectile ID.
    pub shield_impacts: Vec<ShieldImpactView>,
    /// Blasts of units destroyed this tick that blow up as they go.
    pub blasts: Vec<BlastView>,
    pub wrecks: Vec<WreckView>,
    /// The shields of generators the viewer can see.
    pub shields: Vec<ShieldView>,
    /// Missiles shot down this tick: from the defense that fired, to the missile.
    pub interceptions: Vec<[[i32; 3]; 2]>,
    /// Torpedo decoys in the water the viewer can see, where anti-torpedo charges dropped them, and
    /// the tick each sinks.
    pub decoys: Vec<([i32; 3], u32)>,
    /// Missiles built and waiting in the viewer's silos, by silo, sorted by `SimId`.
    pub stocks: Vec<(SimId, u32)>,
    /// How far open the doors of silos in `units` are, in thousandths, while a launch is under
    /// way, sorted by `SimId`. Drawing only (`SimWorld::silo_doors`).
    pub silo_doors: Vec<(SimId, u16)>,
    /// How far out the arms of builders in `units` are, in thousandths, for those with them out
    /// at all, sorted by `SimId`. Drawing only (`SimWorld::builder_arms`).
    pub arms: Vec<(SimId, u16)>,
    /// Which way the guns past those a `UnitView` has room for point, for the units in `units` with
    /// that many, sorted by `SimId`: a T4 unit's many turrets. Each unit's go on from
    /// `UnitView::extra_aims`, by weapon: the raw unit vector a gun faces, and the raw sine of how
    /// far its barrels are raised. Drawing only.
    #[serde(default)]
    pub gun_aims: Vec<(SimId, Vec<[i32; 3]>)>,
    /// How many units of each size (small, medium, large) each of the viewer's transports
    /// carries, sorted by `SimId`. Everyone's, for a viewer who sees everything.
    pub cargo: Vec<(SimId, [u32; 3])>,
    /// The viewer's structures sharing adjacency bonuses, as the giver's and the receiver's
    /// centers, raw `Fp` bits with ground height. Everyone's, for a viewer who sees everything.
    pub adjacency: Vec<([i32; 3], [i32; 3])>,
    /// Enemy contacts on the viewer's radar that it cannot see, real and decoy alike, as raw
    /// `Fp` positions. Nothing says which is which.
    pub blips: Vec<[i32; 3]>,
    /// The same contacts, with the unit each is and what it is, for orders at them. A decoy
    /// names no unit.
    pub contacts: Vec<ContactView>,
    /// The viewer's working sensors, for drawing their coverage.
    pub sensor_ranges: Vec<SensorRangeView>,
    /// The viewer's units with a cloak: whether it is switched on, and whether it is hiding them.
    pub cloaks: Vec<(SimId, bool, bool)>,
    /// Submarines in the snapshot that are on the surface, sorted.
    pub surfaced: Vec<SimId>,
    /// The viewer's aircraft on trips to refuel and be repaired, sorted by aircraft.
    pub refits: Vec<RefitView>,
    /// The viewer's finished, unpaused intel structures that are not running for want of energy.
    pub unpowered: Vec<SimId>,
    /// How far along the viewer's upgrades in place are, in thousandths, sorted by `SimId`.
    pub upgrades: Vec<(SimId, u16)>,
    /// The viewer's units' field enhancements, one for each slot, `u16::MAX` for none.
    pub enhancements: Vec<(SimId, [u16; 3])>,
    /// The viewer's enhancements under way: which, and how far along, in thousandths.
    pub enhancing: Vec<(SimId, u16, u16)>,
    /// Every unit in `units`, of either team, that is upgrading: a commander or support
    /// commander being fitted with an enhancement, a factory on an unpaused upgrade, or a
    /// structure upgrading in place. It says nothing more, so it gives away nothing else of an
    /// enemy's. Sorted by `SimId`.
    pub upgrading: Vec<SimId>,
    /// Units in `units` that are stunned, sorted by `SimId` (GAME_SPECIFICATION.md §12).
    pub stunned: Vec<SimId>,
    /// Units in `units` held in a tractor beam, and the unit holding each, as raw `Fp`
    /// positions: from the holder to what it holds.
    pub tractor_beams: Vec<[[i32; 3]; 2]>,
    /// Storms the viewer can see: where, as raw `Fp`, and how wide.
    pub storms: Vec<StormView>,
    /// The viewer's teleports charging: to where, and how far along, in thousandths.
    pub teleports: Vec<(SimId, [i32; 2], u16)>,
    /// The viewer's units counting down to blowing up, and the ticks left.
    pub self_destructs: Vec<(SimId, u32)>,
    pub factories: Vec<FactoryView>,
    /// The viewer's silos' missile queues, sorted by `SimId`.
    #[serde(default)]
    pub missile_queues: Vec<MissileQueueView>,
    /// Sorted by `SimId`.
    pub plans: Vec<UnitPlanView>,
    /// Sorted by builder `SimId`.
    pub work_links: Vec<WorkLinkView>,
    /// Sorted by builder `SimId`.
    pub build_queues: Vec<BuildQueueView>,
    /// Sorted by unit `SimId`.
    pub order_stops: Vec<OrderStopView>,
    /// Sorted by `SimId`.
    pub rates: Vec<UnitRatesView>,
    /// Everything of the viewer's that spends, sorted by `SimId`.
    pub spending: Vec<UnitSpendingView>,
    /// The viewer's finished factories with nothing to build and no factory to help, sorted by
    /// `SimId`.
    pub idle_factories: Vec<SimId>,
    /// The viewer's mobile builders with nothing to do, the commander aside, sorted by `SimId`.
    pub idle_engineers: Vec<SimId>,
    /// How many of the viewer's orders have been cancelled because they could not be reached.
    pub orders_cancelled: u32,
    /// The viewer's paused factories and sites, sorted by `SimId`.
    pub paused: Vec<SimId>,
    /// The rank of each veteran the viewer can see, sorted by `SimId`.
    pub veterans: Vec<(SimId, u8)>,
    /// How many enemies each unit the viewer can see has destroyed, for those that have any,
    /// sorted by `SimId`.
    pub kills: Vec<(SimId, u32)>,
    pub economy: EconomyView,
    /// Both teams' economies, Blue's then Red's, for a watcher who sees everything: each the
    /// sum of its players' (`EconomyView::team`). Only in snapshots for no one side.
    pub team_economies: Option<[EconomyView; 2]>,
    /// The team of each strategic missile launched this tick, seen or not, for the launch
    /// warning everyone hears.
    pub strategic_launches: Vec<Team>,
    /// The T4 structures begun or finished this tick, seen or not: everyone is told of one, not
    /// where it stands.
    #[serde(default)]
    pub game_enders: Vec<GameEnderNews>,
    /// What players of the viewer's team gave each other in the last few seconds, oldest first.
    /// Everyone's, for a viewer who sees everything.
    #[serde(default)]
    pub gifts: Vec<Gift>,
    /// How the campaign level stands, when the match is one (`crate::campaign::Director`). The
    /// driver fills it in; the world knows nothing of a level's script.
    /// Not sent from the worker, which never runs a campaign level.
    #[serde(skip)]
    pub campaign: Option<std::sync::Arc<super::super::campaign::CampaignStatus>>,
    /// In a replay, the first tick found to differ from the recording (`replay::Timeline::parted`).
    /// The driver fills it in.
    pub replay_parted: Option<u32>,
    /// This tick's detonations heard across the whole map, seen or not.
    pub detonations: Vec<Detonation>,
    /// Every player of the match, in order, for the score panel.
    pub players: Vec<PlayerView>,
    /// Every player's figures for a watcher, in order (`PlayerStatsView`).
    pub player_stats: Vec<PlayerStatsView>,
    /// Present when fog of war is on: one byte per cell, for the renderer.
    pub fog: Option<Arc<Vec<u8>>>,
    pub match_result: Option<MatchResult>,
}

impl SimSnapshot {
    /// Shots fired this tick: those in flight, and then those that have already struck, but for
    /// lasers, which always have.
    pub fn fired(&self) -> impl Iterator<Item = &ProjectileView> {
        self.projectiles.iter().filter(|projectile| projectile.from.is_some()).chain(point_blank(&self.landed))
    }
}

/// Of the projectiles that `landed` in a tick, those fired in it too, at something nearer than they
/// fly in a tick. A laser's beam always is, and is drawn and heard in its own way, so not those.
pub fn point_blank(landed: &[ProjectileView]) -> impl Iterator<Item = &ProjectileView> {
    landed.iter().filter(|projectile| projectile.from.is_some() && projectile.kind != ProjectileKind::Beam)
}

/// A roaming storm, for drawing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StormView {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
}
