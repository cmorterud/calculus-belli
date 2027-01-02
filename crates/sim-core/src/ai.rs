//! The scripted opponent (GAME_SPECIFICATION.md §17). It plays by the player's rules: it
//! acts only through `SimCommand`, and sees enemies only through its team's fog of war.
//! It lives outside `SimWorld`, so a match can be replayed from its command log alone.
#![deny(clippy::float_arithmetic)]

use crate::math::fp::{fp_int, sqrt_wide, wide_mul, Fp, FpWide, Vec2Fp};
use crate::ai_strategy::Strategy;
use crate::math::rng::SimRng;
use crate::sim::blueprints::{BlueprintId, FactionId, FactoryKind, Res, Targets, UnitClass};
use crate::sim::commands::SimCommand;
use crate::sim::components::{PlayerId, Blueprinted, BuildTask, Builder, Combat, Construction, Factory, Launcher, MissileQueue, MoveClass, Order, OrderKind, Position, SimId, Team, UnitStats, Upgrading};
use crate::sim::config::TERRAIN_CELL_UNITS;
use crate::sim::scenario::MapSource;
use crate::sim::world::{MatchResult, SimWorld};

mod attack;
mod building;
mod expert;
mod factories;
mod matches;
mod navy;
mod sites;
mod skill;
mod survey;
mod tactics;

use attack::commander_enhancing;
pub use matches::{CHECKSUM_INTERVAL, CommandLog, MatchRecord, advance_ai_vs_ai, ai_commands, play_match, play_match_as, play_match_on, play_match_with, play_team_match, replay_match, replay_match_as, replay_match_on, replay_team_match};
use sites::{cell_i32, footprint, footprint_cells};
use skill::Skill;
pub use skill::Difficulty;
use survey::{nearest_visible_wreck, visible_enemies};

const COMMANDER_LEASH_UNITS: i32 = 900;
const DEFEND_RADIUS_UNITS: i32 = 1_400;
/// From here, near the soak's 40,000-tick limit, there are no more waves: everything idle, the
/// commander too, goes straight for the enemy commander, or failing sight of it, the enemy's
/// start. Even sides otherwise still traded to the limit now and then, a different seed after
/// each change.
const SUDDEN_DEATH_TICKS: u32 = 30_000;
/// With no land route to the enemy, the late push and sudden death come this much sooner: the
/// way there is across the sea, which takes a commander some eight minutes on a 20 km map, and
/// started at the usual time, sudden death ended matches so near the limit that some ran over.
const NO_LAND_ROUTE_HASTE_TICKS: u32 = 6_000;
/// In sudden death, units already on their way are sent again at the enemy commander this often:
/// sent only once idle, a group walked to where it had been, while it walked home to rebuild, and
/// was 500 short of it when the time ran out.
const SUDDEN_DEATH_REAIM_TICKS: u32 = 300;
/// Fleets set out at this size, growing to `LARGEST_FLEET`.
const FIRST_FLEET: usize = 4;
/// How many it carries a drop, and the fewest worth sending.
const DROP_SIZE: usize = 6;
const FEWEST_DROPPED: usize = 4;

/// Materiel in store from which Hard counts as rich.
const RICH_MASS: i32 = 1_000;

#[derive(Clone)]
struct Roster {
    /// Its faction's units raised in the field, too big for a factory (T4), in the data's order.
    giants: Vec<BlueprintId>,
    /// Those that go only with an escort (`AiBrain::command_siege`): T4 siege units, and any land unit
    /// slower than the T3 line, which in a wave with each unit at its own speed arrives last and alone.
    escorted: Vec<BlueprintId>,
    /// Its faction's T4 structures.
    game_enders: Vec<BlueprintId>,
    /// Engineers by tier, T1 first.
    engineers: [BlueprintId; 3],
    bot: BlueprintId,
    /// What stands in for a mobile shield it cannot run, at T2.
    tank: BlueprintId,
    factory_t1: BlueprintId,
    /// Support factories, at T2 and T3.
    support_factories: [BlueprintId; 2],
    extractor: BlueprintId,
    /// Generators by tier, T1 first.
    generators: [BlueprintId; 3],
    storage: BlueprintId,
    point_defense: BlueprintId,
    geothermal: BlueprintId,
    air_factory: BlueprintId,
    air_support_factories: [BlueprintId; 2],
    interceptor: BlueprintId,
    air_superiority: BlueprintId,
    /// Strike aircraft by tier: the bomber, the gunship, and the heavy gunship or what flies in its place.
    strike_aircraft: [BlueprintId; 3],
    fighter_bomber: BlueprintId,
    /// Mobile anti-air: T1 and T2, and what a T3 factory makes in turn with T2's, the faction's own
    /// where it has one.
    mobile_anti_air: [BlueprintId; 3],
    /// Anti-air structures by tier.
    anti_air: [BlueprintId; 3],
    airfield: BlueprintId,
    naval_factory: BlueprintId,
    naval_support_factories: [BlueprintId; 2],
    frigate: BlueprintId,
    submarine: BlueprintId,
    destroyer: BlueprintId,
    cruiser: BlueprintId,
    escort_corvette: BlueprintId,
    /// The last ship of a T2 fleet's six: each faction's own, where it has one.
    own_ship: BlueprintId,
    battleship: BlueprintId,
    battlecruiser: BlueprintId,
    /// Two ships of a T3 fleet's twenty-two: the faction's own missile cruiser, where it has one.
    missile_cruiser: BlueprintId,
    energy_storage: BlueprintId,
    torpedo_boat: BlueprintId,
    mobile_shield: BlueprintId,
    heavy_walker: BlueprintId,
    /// The land army that crosses water, for a map with no land route to the enemy.
    hovercraft: BlueprintId,
    /// Radars by tier: the radar and the T2 radar.
    radars: [BlueprintId; 2],
    shield: BlueprintId,
    tactical_launcher: BlueprintId,
    tactical_defense: BlueprintId,
    light_transport: BlueprintId,
    strategic_launcher: BlueprintId,
    strategic_defense: BlueprintId,
    /// The commander's enhancements, in the order it takes them.
    t2_suite: crate::sim::blueprints::EnhancementId,
    heavy_cannon: crate::sim::blueprints::EnhancementId,
    t3_suite: crate::sim::blueprints::EnhancementId,
    /// What land factories build at each tier, in turn: the strategy's lists.
    land_mix: [Vec<BlueprintId>; 3],
    /// Whether the units only its faction fields are in `land_mix`.
    own_units: bool,
}

impl Roster {
    /// For a player of `faction`: where it does without a unit, what it fields in its place.
    fn new(world: &SimWorld, strategy: &Strategy, faction: crate::sim::blueprints::FactionId, own_units: bool) -> Self {
        let id = |key: &str| world.blueprints.id(key);
        let fielded = |id: BlueprintId| world.blueprints.get(id).fielded_by(faction);
        // The first of these the faction fields.
        let first = |keys: &[&str]| keys.iter().map(|key| id(key)).find(|&unit| fielded(unit)).unwrap_or_else(|| id(keys[0]));
        let mix = |keys: &[String]| keys.iter().map(|key| id(key)).filter(|&unit| fielded(unit)).collect::<Vec<BlueprintId>>();
        let mut land_mix = [mix(&strategy.land_t1), mix(&strategy.land_t2), mix(&strategy.land_t3)];
        if own_units {
            tactics::add_own_units(world, faction, &mut land_mix);
        }
        let line_speed = world.blueprints.get(id("t3_heavy_walker")).speed;
        Self {
            own_units,
            land_mix,
            giants: world.blueprints.iter().filter(|unit| unit.field_built && unit.fielded_by(faction)).map(|unit| unit.id).collect(),
            escorted: world
                .blueprints
                .iter()
                .filter(|unit| unit.field_built && unit.fielded_by(faction))
                .filter(|unit| unit.class == UnitClass::Artillery || (matches!(unit.class, UnitClass::Bot | UnitClass::Tank) && unit.speed < line_speed))
                .map(|unit| unit.id)
                .collect(),
            game_enders: world.blueprints.iter().filter(|unit| unit.is_game_ender() && unit.fielded_by(faction)).map(|unit| unit.id).collect(),
            engineers: [id("t1_engineer"), id("t2_engineer"), id("t3_engineer")],
            bot: id("t1_light_walker"),
            tank: id("t2_heavy_tank"),
            factory_t1: id("land_factory_t1"),
            support_factories: [id("land_factory_t2_support"), id("land_factory_t3_support")],
            extractor: id("mass_extractor"),
            generators: [id("power_generator"), id("power_generator_t2"), id("power_generator_t3")],
            storage: id("mass_storage"),
            point_defense: id("t1_point_defense"),
            geothermal: id("geothermal_plant"),
            air_factory: id("air_factory"),
            air_support_factories: [id("air_factory_t2_support"), id("air_factory_t3_support")],
            interceptor: id("t1_interceptor"),
            air_superiority: id("t3_air_superiority"),
            strike_aircraft: [id("t1_bomber"), id("t2_gunship"), first(&["t3_heavy_gunship", "t3_adze"])],
            fighter_bomber: first(&["t2_fighter_bomber", "t2_plumb"]),
            mobile_anti_air: [id("t1_mobile_aa"), id("t2_mobile_flak"), first(&["t3_sextant", "t2_mobile_flak"])],
            anti_air: [id("t1_aa_turret"), id("t2_flak"), id("t3_sam")],
            airfield: id("airfield"),
            naval_factory: id("naval_factory"),
            naval_support_factories: [id("naval_factory_t2_support"), id("naval_factory_t3_support")],
            frigate: id("t1_frigate"),
            submarine: id("t1_attack_sub"),
            destroyer: id("t2_destroyer"),
            cruiser: id("t2_cruiser"),
            // The Survey Directorate has no Escort Corvette: a cruiser carries anti-air in its place.
            escort_corvette: first(&["t2_escort_corvette", "t2_cruiser"]),
            // The Breakers' Union sends a Cutter along in its place at T2, and a cruiser at T3, where
            // the fleet needs the anti-air.
            own_ship: first(&["t2_escort_corvette", "t2_cutter", "t2_cruiser"]),
            battleship: id("t3_battleship"),
            battlecruiser: id("t3_battlecruiser"),
            // The Survey Directorate sends these along where the Garrison Corps has two of its corvettes.
            missile_cruiser: first(&["t3_zenith", "t2_escort_corvette", "t2_cruiser"]),
            // The Survey Directorate hunts submarines with the Fathom.
            torpedo_boat: first(&["t2_torpedo_boat", "t2_fathom"]),
            energy_storage: id("energy_storage"),
            mobile_shield: id("t2_mobile_shield"),
            hovercraft: id("t2_assault_hovercraft"),
            // The Breakers' Union fields the Maul in its place.
            heavy_walker: first(&["t3_heavy_walker", "t3_maul"]),
            radars: [id("radar"), id("radar_t2")],
            shield: id("shield_generator"),
            tactical_launcher: id("tactical_missile_launcher"),
            tactical_defense: id("tactical_missile_defense"),
            light_transport: id("t1_light_transport"),
            strategic_launcher: id("strategic_missile_launcher"),
            strategic_defense: id("strategic_missile_defense"),
            t2_suite: world.blueprints.enhancement_id("t2_fabrication"),
            heavy_cannon: world.blueprints.enhancement_id("heavy_cannon"),
            t3_suite: world.blueprints.enhancement_id("t3_fabrication"),
        }
    }

    fn is_generator(&self, blueprint: BlueprintId) -> bool {
        self.generators.contains(&blueprint)
    }

    fn is_fighter(&self, blueprint: BlueprintId) -> bool {
        blueprint == self.interceptor || blueprint == self.air_superiority
    }
}

/// What the AI's own forces look like this turn.
#[derive(Default)]
struct Forces {
    commander: Option<SimId>,
    idle_builders: Vec<IdleBuilder>,
    engineers: usize,
    /// Engineers of each tier, T1 first.
    engineers_by_tier: [usize; 3],
    factories: Vec<FactoryInfo>,
    /// The team's best finished land headquarters' tier, 1 for none.
    headquarters_tier: u8,
    idle_combat: Vec<SimId>,
    /// Those of them that cross water, hovercraft and seabed walkers, and how many of its land
    /// units cannot.
    idle_crossing: Vec<SimId>,
    landbound: usize,
    /// Land combat units on an attack-move, which sudden death re-aims.
    attacking: Vec<SimId>,
    combat_units: usize,
    extractors: Vec<(u32, u32)>,
    /// Finished extractors that could upgrade, with their tier and whether they are upgrading.
    extractor_sites: Vec<ExtractorInfo>,
    /// Structures still being built that are worth helping with, and where.
    big_sites: Vec<(SimId, Vec2Fp)>,
    /// Finished factories of ours that are badly hurt, and where, and how many builders are
    /// repairing each.
    damaged_factories: Vec<(SimId, Vec2Fp)>,
    repairing: std::collections::BTreeMap<SimId, usize>,
    /// Other structures left unfinished, which idle builders finish after the big ones.
    small_sites: Vec<(SimId, Vec2Fp)>,
    /// Whether any engineer can build T2, or T3, structures.
    builder_tier: u8,
    air_factories: Vec<FactoryInfo>,
    air_headquarters_tier: u8,
    /// Idle fighters, and idle strike aircraft, and all aircraft.
    idle_fighters: Vec<SimId>,
    idle_strike: Vec<SimId>,
    /// Its idle T4 units that wait for an escort (`Roster::escorted`).
    idle_siege: Vec<SimId>,
    /// Its T3 strike aircraft, idle or not.
    gunships: Vec<SimId>,
    /// Every finished fighter, on patrol or not, in order of `SimId`: escorts come from these.
    fighters: Vec<SimId>,
    aircraft: usize,
    anti_air_structures: usize,
    airfields: usize,
    naval_factories: Vec<FactoryInfo>,
    naval_headquarters_tier: u8,
    /// Builders at work on anything but a generator.
    busy_builders: Vec<IdleBuilder>,
    /// What the running extractors' upkeep costs a tick.
    extractor_upkeep: Res,
    /// Energy gone, and less coming in than the extractors alone cost.
    energy_crisis: bool,
    /// Idle ships and submarines, and all of them.
    idle_naval: Vec<SimId>,
    naval_units: usize,
    fleet: Vec<SimId>,
    generators: usize,
    generators_building: usize,
    storages: usize,
    /// Its T4 units, finished or not, by kind, and how many are still being raised.
    giants: std::collections::BTreeMap<BlueprintId, usize>,
    giants_building: usize,
    /// Its T4 structures, finished or not, the one still being built, and what the builders at work
    /// on each thing build at together.
    game_enders: usize,
    game_ender_site: Option<SimId>,
    /// The T4 unit being raised, the nearest done of them.
    giant_site: Option<(Res, SimId)>,
    /// What its engineers build at together.
    engineer_power: i64,
    helping: std::collections::BTreeMap<SimId, i64>,
    energy_storages: usize,
    point_defenses: usize,
    /// Finished radars that could upgrade, and whether they are, and all radars.
    radar_sites: Vec<(SimId, bool)>,
    radars: usize,
    shields: usize,
    tactical_defenses: usize,
    tactical_launchers: Vec<LauncherInfo>,
    transports: Vec<TransportInfo>,
    /// Idle T1 land combat units, which fit a light transport.
    idle_light_combat: Vec<(SimId, Vec2Fp)>,
    /// T1 land combat units on their way somewhere, such as new ones walking out to the rally
    /// point, or sent at an enemy near home, which will be idle, and fit a light transport, soon.
    moving_light_combat: usize,
    strategic_launchers: Vec<LauncherInfo>,
    strategic_defenses: Vec<LauncherInfo>,
    /// Cells that are spoken for: planned by a builder on its way, each site's whole footprint.
    planned: Vec<(u32, u32)>,
    /// What builders are already on their way to start.
    planned_blueprints: Vec<BlueprintId>,
}

struct FactoryInfo {
    id: SimId,
    blueprint: BlueprintId,
    cell: (u32, u32),
    finished: bool,
    queue_is_empty: bool,
    upgrading: bool,
    tier: u8,
    support: bool,
}

#[derive(Copy, Clone)]
struct IdleBuilder {
    id: SimId,
    entity: hecs::Entity,
    position: Vec2Fp,
}

#[derive(Copy, Clone)]
struct LauncherInfo {
    id: SimId,
    position: Vec2Fp,
    finished: bool,
    queue_is_empty: bool,
    stock: u32,
    /// Already firing at something.
    busy: bool,
}

#[derive(Copy, Clone)]
struct TransportInfo {
    id: SimId,
    position: Vec2Fp,
    cargo: usize,
    /// Set down what it carries, or on its way to.
    unloading: bool,
    idle: bool,
}

/// A transport drop under way.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Drop {
    transport: SimId,
    passengers: Vec<SimId>,
    target: Vec2Fp,
    phase: DropPhase,
    since: u32,
}

#[derive(Copy, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum DropPhase {
    Boarding,
    Flying,
    Returning,
}

#[derive(Copy, Clone)]
struct ExtractorInfo {
    id: SimId,
    position: Vec2Fp,
    tier: u8,
    upgrading: bool,
    paused: bool,
}

/// A seen enemy, from the team's own sight.
#[derive(Copy, Clone)]
struct Sighting {
    id: SimId,
    position: Vec2Fp,
    is_structure: bool,
    is_air: bool,
    /// On or under the water: a ship, a submarine, or a structure on the water.
    is_naval: bool,
    /// Under the water, where only torpedoes reach: a submarine, or an amphibious unit on the
    /// seabed. The land army cannot hit it.
    is_submerged: bool,
}

/// Which factories a strategy builds before taking more deposits (`Strategy::favours`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Favours {
    /// None: deposits first, then land, air, and naval factories, in that order.
    Economy,
    Air,
    Naval,
}

impl Skill {
    /// A difficulty's skill, shaped by a strategy: the strategy scales the difficulty's own
    /// numbers, so that a strategy on Easy is still Easy.
    fn with_strategy(self, strategy: &Strategy) -> Self {
        let scale = |value: usize, by: f64| (((value as i64) * Strategy::percent(by) + 50) / 100).max(1) as usize;
        let minute = strategy.first_attack_ticks();
        Self {
            max_factories: scale(self.max_factories, strategy.land_factories),
            max_air_factories: scale(self.max_air_factories, strategy.air_factories),
            max_point_defenses: scale(self.max_point_defenses, strategy.point_defenses),
            first_wave: scale(self.first_wave, strategy.waves),
            largest_wave: scale(self.largest_wave, strategy.waves),
            first_air_wave: scale(self.first_air_wave, strategy.air_waves),
            largest_air_wave: scale(self.largest_air_wave, strategy.air_waves),
            first_attack_tick: self.first_attack_tick.max(minute),
            commander_push_ticks: if strategy.commander_joins { self.commander_push_ticks } else { u32::MAX },
            missiles: self.missiles && strategy.missiles,
            transports: self.transports && strategy.transports,
            attacks: self.attacks && strategy.attacks,
            tech_percent: self.tech_percent * Strategy::percent(strategy.tech_income) / 100,
            air_percent: self.air_percent * Strategy::percent(strategy.air_income) / 100,
            naval_percent: self.naval_percent * Strategy::percent(strategy.naval_income) / 100,
            land_percent: self.land_percent * Strategy::percent(strategy.land_factories) / 100,
            favours: match strategy.favours.as_str() {
                "air" => Favours::Air,
                "naval" => Favours::Naval,
                _ => Favours::Economy,
            },
            upgrade_alone: strategy.upgrade_alone,
            first_upgrade_tick: self.first_upgrade_tick.max(strategy.first_upgrade_ticks()),
            ..self
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AiBrain {
    team: Team,
    /// The player it plays: whose units, economy, and commander are its own.
    player: PlayerId,
    /// Where its allies started, whose bases it defends as well as its own.
    allies: Vec<Vec2Fp>,
    /// How it plays comes from the match's settings, so a saved match leaves it out (`wake`).
    #[serde(skip, default = "normal_skill")]
    skill: Skill,
    #[serde(skip, default = "Strategy::balanced")]
    strategy: &'static Strategy,
    home: Vec2Fp,
    enemy_home: Vec2Fp,
    /// +1 for Blue, -1 for Red, whose plan is Blue's turned about the map's center.
    side: i32,
    /// In sudden death its commander holds where it stands on land, and the enemy's comes to it, rather than both going for each other: Blue on even
    /// seeds, Red on odd ones, so that neither team is always the one waiting.
    holds_last: bool,
    rng: SimRng,
    wave_size: usize,
    /// The most idle combat units seen since the last wave, and when that was first reached.
    gathered: (usize, u32),
    deposit_attempts: Vec<((u32, u32), u32)>,
    #[serde(skip)]
    roster: Option<Roster>,
    rally_set_on: Vec<SimId>,
    unit_counter: u32,
    /// How far down its strategy's list of land units Hard is. Counted with the anti-air and the
    /// ships in `unit_counter`, the first of the four T1 units, the Light Artillery, always fell on
    /// the anti-air's turn, and none was made once an enemy aircraft had been seen (2026-12-29).
    #[serde(default)]
    mix_counter: u32,
    air_counter: u32,
    air_wave_size: usize,
    /// When it last saw an enemy aircraft.
    enemy_air_seen: Option<u32>,
    fleet_size: usize,
    /// Worked out once per map: deep water near home where a naval factory fits, nearest
    /// first, and the deep water nearest the enemy's start, where fleets go.
    naval_plan: Option<NavalPlan>,
    /// Worked out once per map: whether land units can walk from home to the enemy's start. On
    /// a map of islands they cannot, and an army of them would only stand at home.
    land_route: bool,
    /// Whether an enemy strategic missile launcher has been seen, which calls for a defense.
    enemy_nuke_seen: bool,
    /// The transport drop under way, and when a transport was last ordered.
    drop: Option<Drop>,
    transport_ordered: Option<u32>,
    /// Expert's raiding party, and the enemy commander it last saw and where.
    #[serde(default)]
    raiders: Vec<SimId>,
    /// Whether the army it has seen is stronger than its own, so that arming comes before upgrades.
    #[serde(default)]
    outgunned: bool,
    #[serde(default)]
    commander_seen: Option<(SimId, Vec2Fp)>,
    /// The enemy commander its bombers are on a strike at, and how many strikes have failed.
    #[serde(default)]
    striking: Option<SimId>,
    #[serde(default)]
    strikes_failed: usize,
    /// The enemies that can fight its army, as last seen, for Hard to weigh a fight by.
    foes: std::collections::BTreeMap<SimId, tactics::Foe>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct NavalPlan {
    sites: Vec<(u32, u32)>,
    enemy_water: Option<Vec2Fp>,
    /// For each cell, how many cells it is from water the fleet can sail to, a diagonal step
    /// counting as one: what the fleet can hit from the sea (2026-11-25). The same whichever
    /// order it is worked out in, so that mirror-image teams get mirror-image maps.
    sea_distance: Vec<u16>,
}

/// A saved brain's skill until `AiBrain::wake` gives it its own.
fn normal_skill() -> Skill {
    Difficulty::Normal.skill()
}

impl AiBrain {
    /// Puts back what a saved match leaves out, from `start`, this player's brain as the match
    /// began.
    pub(crate) fn wake(&mut self, start: &Self, world: &SimWorld) {
        self.skill = start.skill;
        self.strategy = start.strategy;
        // Its first turn, which works out the roster, works out these plans too, and from a map
        // with nothing built on it. Its next turn adds its faction's own units if it is time.
        if self.naval_plan.is_some() {
            self.roster = Some(Roster::new(world, self.strategy, world.faction_of(self.player), false));
        }
    }

    /// A brain for one team, with both teams' starts from the map, playing normally.
    pub fn new(team: Team, seed: u64, starts: [Vec2Fp; 2]) -> Self {
        Self::with_difficulty(team, seed, starts, Difficulty::Normal)
    }

    pub fn with_difficulty(team: Team, seed: u64, starts: [Vec2Fp; 2], difficulty: Difficulty) -> Self {
        Self::with_plan(team, seed, starts, difficulty, Strategy::balanced())
    }

    /// The same brain, on the side of a person who plays: an Easy one helps them more than an Easy
    /// opponent would press them. The other difficulties play as they do anywhere.
    pub fn beside_a_person(mut self, difficulty: Difficulty) -> Self {
        if difficulty == Difficulty::Easy {
            self.skill = self.skill.beside_a_person();
        }
        self
    }

    /// A brain for one team, playing a strategy at a difficulty.
    pub fn with_plan(team: Team, seed: u64, starts: [Vec2Fp; 2], difficulty: Difficulty, strategy: &'static Strategy) -> Self {
        let skill = difficulty.skill().with_strategy(strategy);
        Self {
            team,
            player: PlayerId(team as u8),
            allies: Vec::new(),
            skill,
            strategy,
            home: starts[team.index()],
            enemy_home: starts[team.enemy().index()],
            side: if team == Team::Blue { 1 } else { -1 },
            holds_last: (team == Team::Blue) == seed.is_multiple_of(2),
            // Both teams draw the same numbers, so that on a mirrored map they make mirrored choices.
            rng: SimRng::new(seed ^ 0xA5A5_5A5A),
            wave_size: skill.first_wave,
            gathered: (0, 0),
            deposit_attempts: Vec::new(),
            roster: None,
            rally_set_on: Vec::new(),
            unit_counter: 0,
            mix_counter: 0,
            air_counter: 0,
            air_wave_size: skill.first_air_wave,
            enemy_air_seen: None,
            fleet_size: FIRST_FLEET,
            naval_plan: None,
            land_route: true,
            enemy_nuke_seen: false,
            drop: None,
            transport_ordered: None,
            raiders: Vec::new(),
            outgunned: false,
            commander_seen: None,
            striking: None,
            strikes_failed: 0,
            foes: std::collections::BTreeMap::new(),
        }
    }

    /// A brain for one player of a match, playing a strategy at a difficulty: from home, its
    /// own start, against the nearest enemy start, and defending its allies' bases too.
    pub fn for_player(world: &SimWorld, player: PlayerId, seed: u64, difficulty: Difficulty, strategy: &'static Strategy) -> Self {
        let team = world.players[player.index()];
        let mut brain = Self::with_plan(team, seed, world.starts, difficulty, strategy);
        let home = world.start_of(player);
        let nearest = world
            .players_of(team.enemy())
            .map(|enemy| world.start_of(enemy))
            .min_by_key(|start| start.distance_squared(&home));
        brain.player = player;
        brain.home = home;
        brain.enemy_home = nearest.unwrap_or(brain.enemy_home);
        brain.allies = world.players_of(team).filter(|&ally| ally != player).map(|ally| world.start_of(ally)).collect();
        brain
    }

    pub const fn team(&self) -> Team {
        self.team
    }

    pub const fn player(&self) -> PlayerId {
        self.player
    }

    /// The enemy commander to go for: the nearest to home of those still in the match.
    fn enemy_commander(&self, world: &SimWorld) -> Option<SimId> {
        world
            .players_of(self.team.enemy())
            .filter(|enemy| !world.eliminated[enemy.index()])
            .filter_map(|enemy| world.commanders[enemy.index()])
            .filter_map(|id| world.unit_position(id).map(|at| (id, at.xy())))
            .min_by_key(|&(id, at)| (at.distance_squared(&self.home), id))
            .map(|(id, _)| id)
    }

    /// Once the enemy it was going for is out of the match, the nearest enemy start still in
    /// it, with the way there by land and the deep water off it worked out again. Its waves,
    /// fleets and air strikes went on going for the empty start: on Scattered Isles (4v4, seed
    /// 1, 2026-11-27) the last player of each side kept sending 150 aircraft and a fleet at the
    /// base of an enemy wiped out at minute 45, until the time ran out at 100.
    fn retarget(&mut self, world: &SimWorld) {
        let live = world
            .players_of(self.team.enemy())
            .filter(|enemy| !world.eliminated[enemy.index()])
            .map(|enemy| world.start_of(enemy))
            .min_by_key(|start| {
                let seen = self.plan_position(world, *start);
                (start.distance_squared(&self.home), seen.x, seen.y)
            });
        let Some(start) = live else {
            return;
        };
        let current_is_live = world.players_of(self.team.enemy()).any(|enemy| !world.eliminated[enemy.index()] && world.start_of(enemy) == self.enemy_home);
        if current_is_live || start == self.enemy_home {
            return;
        }
        self.enemy_home = start;
        self.naval_plan = Some(self.plan_naval(world));
        self.land_route = self.plan_land_route(world);
    }

    pub const fn strategy(&self) -> &'static Strategy {
        self.strategy
    }

    /// An income threshold for air factories, by its strategy.
    const fn air(&self, income: i64) -> i64 {
        income * self.skill.air_percent / 100
    }

    /// An income threshold for naval factories, by its strategy.
    const fn naval(&self, income: i64) -> i64 {
        income * self.skill.naval_percent / 100
    }

    /// Decides this tick's orders. Returns nothing on ticks when it is not this team's turn.
    pub fn think(&mut self, world: &SimWorld) -> Vec<SimCommand> {
        if !world.current_tick.is_multiple_of(self.skill.think_interval) || world.match_result.is_some() {
            return Vec::new();
        }
        // Normal's list of what it builds grows once, late in the match.
        let own_units = self.builds_own_units(world);
        if own_units && self.roster.as_ref().is_some_and(|roster| !roster.own_units) {
            self.roster = Some(Roster::new(world, self.strategy, world.faction_of(self.player), true));
        }
        if self.roster.is_none() {
            self.roster = Some(Roster::new(world, self.strategy, world.faction_of(self.player), own_units));
            self.naval_plan = Some(self.plan_naval(world));
            self.land_route = self.plan_land_route(world);
        }
        self.retarget(world);
        let mut forces = self.survey(world);
        let sightings = visible_enemies(world, self.team);
        if sightings.iter().any(|enemy| enemy.is_air) {
            self.enemy_air_seen = Some(world.current_tick);
        }
        let launcher = self.roster().strategic_launcher;
        self.enemy_nuke_seen |= sightings.iter().any(|enemy| {
            enemy.is_structure && world.unit_entity(enemy.id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| unit.0 == launcher)).unwrap_or(false)
        });
        if self.skill.finer {
            self.remember(world, &sightings);
        }
        self.outgunned = self.skill.expert && self.is_outgunned(world, &forces);
        let mut commands = Vec::new();
        self.command_energy(world, &forces, &mut commands);
        self.command_builders(world, &forces, &mut commands);
        self.command_factories(world, &forces, &mut commands);
        self.command_air_factories(world, &forces, &mut commands);
        self.command_naval_factories(world, &forces, &mut commands);
        self.command_upgrades(world, &forces, &mut commands);
        if self.skill.enhancements {
            self.command_enhancements(world, &forces, &sightings, &mut commands);
        }
        if self.skill.transports {
            self.command_drops(world, &mut forces, &sightings, &mut commands);
        }
        if self.skill.expert {
            self.command_scouts(world, &mut forces, &mut commands);
            self.command_raids(world, &mut forces, &sightings, &mut commands);
            self.command_strike(world, &mut forces, &sightings, &mut commands);
        }
        self.command_army(world, &forces, &sightings, &mut commands);
        self.command_air(world, &forces, &sightings, &mut commands);
        self.command_fleet(world, &forces, &sightings, &mut commands);
        if self.skill.finer {
            self.guard_commander(world, &forces, &mut commands);
        }
        if self.skill.missiles {
            self.command_missiles(world, &forces, &sightings, &mut commands);
        }
        if self.skill.discharge {
            self.command_discharge(world, &forces, &sightings, &mut commands);
        }
        commands
    }

    /// An income, a second, as the AI plans with it: all of it, or less when it plays easy.
    const fn planned_income(&self, income: i64) -> i64 {
        income * self.skill.income_share.0 / self.skill.income_share.1
    }

    /// For Hard: whether materiel is piling up faster than it is spent, so that spending it comes
    /// before saving energy.
    fn rich(&self, economy: &crate::sim::production::Economy) -> bool {
        self.skill.finer && economy.mass * 2 > economy.mass_capacity && economy.mass > Res::from_num(RICH_MASS)
    }

    /// For Easy: whether its energy is full, with half as much again coming in as going
    /// out, so that more generators would only add to what is wasted. Following materiel alone, two
    /// Easy AIs, which spend little of either, each put up 60 generators and wasted over half of
    /// what they made (2026-12-31, the design owner's match).
    fn energy_to_spare(&self, economy: &crate::sim::production::Economy) -> bool {
        self.skill.spares_generators && economy.energy * 10 >= economy.energy_capacity * 9 && economy.energy_income * 2 >= economy.energy_demand * 3
    }

    fn roster(&self) -> &Roster {
        self.roster.as_ref().expect("roster is set before use")
    }
}

fn cell_of(position: Vec2Fp) -> (u32, u32) {
    let cell = |value: Fp| (value.to_num::<i32>() / TERRAIN_CELL_UNITS).max(0) as u32;
    (cell(position.x), cell(position.y))
}

fn cell_center(cell: (u32, u32)) -> Vec2Fp {
    let center = |value: u32| fp_int(value as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2);
    Vec2Fp::new(center(cell.0), center(cell.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::config::{SimConfig, TerrainStyle};
    use crate::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};

    fn seen(world: &SimWorld, id: SimId) -> bool {
        visible_enemies(world, Team::Red).iter().any(|enemy| enemy.id == id)
    }

    fn run(world: &mut SimWorld) {
        for _ in 0..30 {
            world.advance_tick(&[]);
        }
    }

    /// The AI saw submarines and cloaked units wherever its team had sight, as no player does.
    #[test]
    fn the_ai_sees_a_submarine_only_with_sonar() {
        let heights = vec![(-40 << HEIGHT_FRAC_BITS) as i16; 257 * 257];
        let terrain = Terrain::from_heights(5_120, heights, &vec![true; 256 * 256], Fp::ZERO);
        let mut world = SimWorld::with_terrain(SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: true, ..SimConfig::default() }, 1, terrain);
        world.prepare_map();
        let at = |x: i32| Vec2Fp::new(fp_int(x), fp_int(2_000));
        let sub = world.spawn_mobile(world.blueprints.id("t1_attack_sub"), Team::Blue, at(2_000));
        let ship = world.spawn_mobile(world.blueprints.id("t1_frigate"), Team::Blue, at(2_000));
        world.spawn_mobile(world.blueprints.id("t1_interceptor"), Team::Red, at(2_150));
        run(&mut world);
        assert!(seen(&world, ship), "the aircraft sees the ship");
        assert!(!seen(&world, sub), "but not the submarine beside it");
        world.spawn_mobile(world.blueprints.id("t1_frigate"), Team::Red, at(2_250));
        run(&mut world);
        assert!(seen(&world, sub), "a frigate's sonar finds it");
    }

    #[test]
    fn the_ai_does_not_see_a_cloaked_commander_until_it_is_close() {
        let mut world = SimWorld::new(SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: true, ..SimConfig::default() }, 1);
        // Cloaks have left the roster, but the engine keeps them for data that has them.
        let cloak = r#"
[[enhancement]]
id = "test_cloak"
name = "Test cloak"
units = ["command_rig"]
slot = "systems"
mass = 1
energy = 1
build_time = 1
cloak = { upkeep = 1 }
"#;
        let data = format!("{}\n{cloak}", include_str!("../../../data/units.toml"));
        world.blueprints = std::sync::Arc::new(crate::sim::blueprints::BlueprintDb::parse(&data).expect("valid data"));
        let at = |x: i32| Vec2Fp::new(fp_int(x), fp_int(1_000));
        let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, at(1_000));
        world.install_enhancement(commander, world.blueprints.enhancement_id("test_cloak"));
        world.ecs.get::<&mut Combat>(world.unit_entity(commander).unwrap()).unwrap().range = Fp::ZERO;
        let bot = world.spawn_mobile(world.blueprints.id("t1_light_walker"), Team::Red, at(1_300));
        run(&mut world);
        assert!(seen(&world, commander), "uncloaked, it is in plain sight");
        world.advance_tick(&[SimCommand::SetCloak { units: vec![commander], on: true }]);
        run(&mut world);
        assert!(!seen(&world, commander), "cloaked, it is not");
        world.ecs.get::<&mut Position>(world.unit_entity(bot).unwrap()).unwrap().0.x = fp_int(1_080);
        run(&mut world);
        assert!(seen(&world, commander), "close up, it is found");
    }
}
