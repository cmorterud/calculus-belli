//! Experimentals (T4) from the model (2026-12-05, the design owner's goal: "I want to add
//! experimentals of my own and they need to be derivable from the cost model").
//!
//! An experimental is written as a short entry in data/experimentals.toml: what it is (domain,
//! role, movement), what it costs, how fast it goes against its domain's line, what its weapons
//! are for, and the unit that should beat it at equal cost. `derive` fills in every other stat by
//! the rules every other unit follows, carried to tier 4, and solves its strength from the design
//! owner's target (2026-12-05, his pick): it beats an equal cost of its domain's T3 line unit
//! keeping the bottom of `[counters] winner_survivors`, and its named answer still beats it at
//! equal cost. `--balance-derive experimental <key>` prints the card and writes the unit into
//! data/units.toml.
//!
//! | Stat | Rule |
//! | --- | --- |
//! | strength | solved: beats an equal cost of its domain's T3 line keeping `winner_survivors[0]`, times its designer's `strength_over_rule`; artillery (a siege experimental, 2026-12-20) breaks the T3 position within its cost's share of `[siege] seconds_max` at T3 |
//! | health, damage | the strength split by its time to kill, `[model]` at T4 times its role |
//! | reach | `[model]` closing share at T4 x its speed x its time to kill; artillery and anti-air as multiples of the T4 line's reach; at sea, the Battleship's guns and anti-air carried one tier on (closing share and time to kill, T3 to T4) times its role |
//! | speed | the entry's multiple of its domain's T3 line unit |
//! | radius | the ground the equal cost of its T3 line stands on: the line's radius x sqrt(cost / its cost); one with a `length` of its own, half that, as the Battleship's is |
//! | turning | its tier's line circle (`[constants] hull_turning`), its tightest arc in its own radii (`hull_arc_anchor`) |
//! | sight | a little past its gun, as the land line sees (`balance::gun_sight`), or its T3 line's (`balance::tier_sight`) |
//! | reload, turrets | guns and lasers at the T3 line's reload, artillery at the T3 artillery's; as many turrets as keep every shot to the T1 line unit's health (artillery: to the T3 artillery's shell, or its designer's `guns`), each spreading its fire |
//! | artillery least range, blast, spread | the T3 artillery's (the Mobile Heavy Artillery's); the blast its designer's `blast`, if given |
//! | a ship's volleys | its designer's `guns` and `volley`; a gun's shell flight, blast, spread and damage a volley the ship's whose shell it fires (`shell_of`), its reload what brings that to its strength |
//! | shell flight | `balance::shell_speed` and `balance::artillery_shell_speed`; flak the `[shells] flak_speed` anchor |
//! | flak burst, spread | the Mobile Flak's (`[splash] kept_anti_air`, `[constants.owned] spreads`) |
//! | turret | `balance::turret_swivel` |
//! | energy, build time | the anchor's energy per materiel and build seconds per materiel |

use std::fmt::Write as _;
use std::sync::Arc;

use serde::Deserialize;

use crate::balance::{self, cost_at, mirrored_on, model_time_to_kill, nearest_strength, Anchor, Field, Side, Tactics, TARGETS};
use sim_core::sim::blueprints::{BlueprintDb, BlueprintId, Targets};
use sim_core::sim::grounds::Ground;

/// The experimentals written down, compiled into the program.
pub const EXPERIMENTALS: &str = include_str!("../../../data/experimentals.toml");

/// Every experimental's unit block in data/units.toml sits between these lines, with its key.
pub const BEGIN_MARK: &str = "# experimental begin: ";
pub const END_MARK: &str = "# experimental end: ";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(default)]
    pub experimental: Vec<Spec>,
}

/// One experimental, as its designer writes it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub id: String,
    pub name: String,
    /// "land", "navy" or "air". In the air, a bomber: role "bomber", its weapon bombs.
    pub domain: String,
    /// On land: "land" (the default), "hover" or "seabed". At sea: "naval", or "submarine": it dives,
    /// and comes up to fire any gun that is not a torpedo or a missile.
    pub movement: Option<String>,
    /// "line", "heavy" or "artillery"; in the air, "bomber".
    pub role: String,
    /// Materiel. In the air, what a land T4 of that materiel costs at T4's prices, split between
    /// materiel and energy as the T3 Strategic Bomber's is.
    pub cost: f64,
    /// Its top speed over its domain's T3 line unit's.
    pub speed_over_line: f64,
    pub weapons: Vec<WeaponSpec>,
    /// The unit that beats it at equal cost.
    pub answer: String,
    /// The factions that field it (data/factions.toml keys); every faction when empty.
    #[serde(default)]
    pub factions: Vec<String>,
    /// Artillery only: the seconds it stands still setting up before its guns fire (a design
    /// target, as Rampart's 5, 2026-12-22). The siege it is solved by waits for it, so its guns
    /// hit harder for it.
    pub setup_seconds: Option<f64>,
    /// Its strength over the one its target solves, in health and damage alike (a design target): for a
    /// unit that AI matches show does less for its cost than its test fight says.
    pub strength_over_rule: Option<f64>,
    /// On land and at sea: how long its model is, in world units (the design owner's pick, 2026-12-23
    /// for ships and 2026-12-31 on land: a T4 unit takes up the room it is drawn in). Its radius is
    /// half that, and it is drawn twice its radius long. In the air, its size is its rule's, and this
    /// is how wide the ground it is raised on is (`site_width`), to keep its wings out of what stands
    /// beside it (2027-01-02).
    pub length: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponSpec {
    /// "surface" or "air".
    pub job: String,
    /// "gun", "artillery" or "laser"; from a bomber, "bomb". At aircraft, a gun.
    pub kind: String,
    /// Its share of the unit's damage a second.
    pub share: f64,
    /// Artillery and guns: how many guns carry it, in place of as many as keep each artillery shell
    /// to the T3 artillery's, or each gun's shot to a Medium Tank's health: fewer, each firing a far
    /// heavier shell (the design owner's picks: six for the Rampart, 2026-12-23; two for the Cleaver
    /// and four for the Courser, 2026-12-30).
    pub guns: Option<usize>,
    /// A ship's guns only: how many shots each fires together, a barrel each, and then reloads (the
    /// Dreadnought's, 2026-12-30). It needs `guns` and `shell_of`.
    pub volley: Option<u32>,
    /// A ship's gun only, with a `volley`: the ship whose main gun's shell it fires: its flight, blast
    /// and spread, and its whole broadside's damage a volley, in place of the T3 line's stream of
    /// small shot. It reloads as long as that takes to come to its strength.
    pub shell_of: Option<String>,
    /// Artillery and guns at the surface: how far its shells' blast reaches, in place of the T3
    /// artillery's, or of none.
    pub blast: Option<f64>,
    /// Guns only: the seconds between its shots, in place of the T3 line's, so that each of a few
    /// guns lands one great blow (the design owner's pick, 2026-12-30).
    pub reload_seconds: Option<f64>,
    /// Guns at the surface only: its reach over the rule's for its speed (the design owner's pick,
    /// 2026-12-30). Its strength is solved at that reach, so a shorter one is paid for in health
    /// and damage.
    pub reach_over_rule: Option<f64>,
}

pub fn parse(text: &str) -> Result<File, String> {
    toml::from_str(text).map_err(|error| error.to_string())
}

/// The experimentals in data/experimentals.toml.
pub fn standard() -> File {
    parse(EXPERIMENTALS).expect("data/experimentals.toml is valid")
}

fn targets() -> toml::Table {
    TARGETS.parse().expect("data/balance_targets.toml is valid")
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

/// What its role sets: its time to kill over its domain's line at T4, its reload in seconds, and
/// artillery's least range as a share of its reach.
struct RoleShape {
    time_to_kill: f64,
    reload_seconds: f64,
    min_range: Option<f64>,
}

/// The T3 artillery role's unit: an artillery experimental's reload, least range, shell size,
/// blast and spread are its (2026-12-20).
const T3_ARTILLERY: &str = "t3_mobile_artillery";

fn t3_line_reload() -> f64 {
    balance::t3_land_roles().into_iter().find(|role| role.role == "line").expect("a T3 line role").reload_seconds
}

fn role_shape(db: &BlueprintDb, role: &str) -> Result<RoleShape, String> {
    let t3 = balance::t3_land_roles();
    let t3_role = |name: &str| t3.iter().find(|role| role.role == name).cloned().expect("a T3 land role");
    let line = t3_role("line");
    match role {
        "line" => Ok(RoleShape { time_to_kill: 1.0, reload_seconds: line.reload_seconds, min_range: None }),
        // The Siege Walker's, the only heavy role: its time to kill over the T3 line's.
        "heavy" => {
            let heavy = t3_role("heavy");
            Ok(RoleShape { time_to_kill: heavy.time_to_kill / line.time_to_kill, reload_seconds: heavy.reload_seconds, min_range: None })
        }
        // `[model] role_time_to_kill artillery`; the reload and least range of the T3 artillery,
        // the Mobile Heavy Artillery (2026-12-20: the T1 Light Artillery's least range, half its
        // reach, left a siege experimental's walls open to a walker army).
        "artillery" => {
            let artillery = db.get(db.find(T3_ARTILLERY).ok_or("no T3 artillery")?).weapon.ok_or("the T3 artillery has a gun")?;
            let factor = number(&targets()["model"]["role_time_to_kill"]["artillery"]);
            let reload_seconds = f64::from(artillery.reload_ticks) / sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
            Ok(RoleShape { time_to_kill: factor, reload_seconds, min_range: Some(artillery.min_range.to_num::<f64>() / artillery.range.to_num::<f64>()) })
        }
        other => Err(format!("role {other:?}: an experimental's role is line, heavy or artillery")),
    }
}

/// An experimental's numbers, worked out.
#[derive(Clone, Debug)]
pub struct Derivation {
    pub key: String,
    /// The unit's block for data/units.toml, between its marks.
    pub block: String,
    /// The strength multiplier its target solved, over the price list's.
    pub strength: f64,
    /// Its score against an equal cost of its T3 line, and its answer's against it.
    pub score_against_line: f64,
    pub answer_score: f64,
    /// Each stat, its value and the rule that set it.
    pub card: Vec<(String, String, String)>,
}

/// The numbers that do not depend on its strength.
struct Shape {
    domain: &'static str,
    movement: Option<&'static str>,
    line_key: String,
    time_to_kill: f64,
    speed: f64,
    radius: f64,
    turn_rate: u32,
    turn_radius: f64,
    health_unit: f64,
    weapons: Vec<WeaponShape>,
    sight: Option<f64>,
    mass: f64,
    energy: f64,
    build_time: f64,
    /// An aircraft's: its `flight` table and its radar, the T3 Strategic Bomber's.
    flight: Option<String>,
    radar: Option<f64>,
}

#[derive(Copy, Clone)]
struct WeaponShape {
    targets: &'static str,
    kind: &'static str,
    range: f64,
    reload_ticks: u32,
    projectile_speed: Option<f64>,
    damage_per_second_unit: f64,
    min_range: f64,
    /// The most one shot may do: its turrets are as many as keep each shot to it.
    shot_cap: f64,
    /// How many turrets carry it whatever its shots do, if its designer says (`WeaponSpec::guns`).
    guns: Option<usize>,
    /// How many shots each of its turrets fires together (`WeaponSpec::volley`), or 1.
    volley: u32,
    /// How far its shells burst, and how wide they scatter: flak's are the Mobile Flak's.
    splash: f64,
    spread: f64,
    /// Its shells go up in a high arc, as the Battleship's do.
    lobbed: bool,
    /// What all its turrets' volleys together do, if set: it reloads as long as its strength takes
    /// to make that up. The volley of the ship whose shell it fires (`WeaponSpec::shell_of`).
    whole_volley: Option<f64>,
}

impl WeaponShape {
    /// Ticks from one shot or volley to the next at a strength.
    fn reload(&self, strength: f64) -> u32 {
        let per_second = sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
        self.whole_volley.map_or(self.reload_ticks, |volley| (volley / (self.damage_per_second_unit * strength) * per_second).floor().max(1.0) as u32)
    }

    /// How many turrets carry it at a strength: its designer's, or enough that no shot does more
    /// than its cap.
    fn turrets(&self, strength: f64) -> usize {
        if let Some(guns) = self.guns {
            return guns;
        }
        let shot = self.damage_per_second_unit * strength * f64::from(self.reload_ticks) / sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
        (shot / self.shot_cap).ceil().max(1.0) as usize
    }
}

/// What carries the Battleship's reach from T3 to T4: the closing share's step and the time to
/// kill's step at sea.
fn sea_reach_carry() -> f64 {
    let targets = targets();
    let shares = targets["model"]["closing_share_land"].as_array().expect("by tier");
    number(&shares[3]) / number(&shares[2]) * model_time_to_kill(4, "navy") / model_time_to_kill(3, "navy")
}

fn shape(db: &BlueprintDb, spec: &Spec) -> Result<Shape, String> {
    let targets = targets();
    let model = &targets["model"];
    let anchor = Anchor::from_targets();
    let (domain, movement) = match (spec.domain.as_str(), spec.movement.as_deref()) {
        ("land", None | Some("land")) => ("land", None),
        ("land", Some("hover")) => ("land", Some("hover")),
        ("land", Some("seabed")) => ("land", Some("seabed")),
        ("navy", None | Some("naval")) => ("navy", Some("naval")),
        ("navy", Some("submarine")) => ("navy", Some("submarine")),
        ("air", None) => return air_shape(db, spec),
        (domain, movement) => return Err(format!("domain {domain:?} with movement {movement:?}: land (land, hover, seabed), navy (naval, submarine) or air")),
    };
    if spec.setup_seconds.is_some() && spec.role != "artillery" {
        return Err("only artillery sets up before it fires".into());
    }
    if spec.cost <= 0.0 || spec.speed_over_line <= 0.0 {
        return Err("cost and speed_over_line must be above zero".into());
    }
    let shares: f64 = spec.weapons.iter().map(|weapon| weapon.share).sum();
    if spec.weapons.is_empty() || (shares - 1.0).abs() > 1e-6 {
        return Err(format!("its weapons' shares add to {shares}, not 1"));
    }
    let role = role_shape(db, &spec.role)?;
    let line_key = targets["price_list"]["line"][domain][2].as_str().expect("a T3 line unit").to_string();
    let line = db.get(db.find(&line_key).ok_or("no T3 line unit")?);
    let line_cost = cost_at(line, 4);

    // Time to kill: [model] at T4 in its domain, times its role.
    let line_time_to_kill = model_time_to_kill(4, domain);
    let time_to_kill = line_time_to_kill * role.time_to_kill;
    // Speed, units a tick: the entry's multiple of the T3 line's, to a tenth.
    let line_speed = line.speed.to_num::<f64>();
    let speed = (line_speed * spec.speed_over_line * 10.0).round() / 10.0;
    // Reach: closing share at T4 x speed x time to kill (speeds a second).
    let mut closing = number(&model["closing_share_land"].as_array().expect("by tier")[3]);
    if domain == "navy" {
        closing *= number(&model["closing_share_navy_over_land"]);
    }
    let per_second = sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
    let mut line_reach = closing * line_speed * per_second * line_time_to_kill;
    let mut own_reach = closing * speed * per_second * time_to_kill;
    let mut anti_air_reach = number(&model["mobile_anti_air_over_line"]) * line_reach;
    // At sea the Battleship's reach is not its speed's: it outranges the T2 Artillery
    // Installation ([domains.cells] battleship_over_t2_artillery_reach). An experimental carries
    // that reach one tier on, by the closing share and the time to kill from T3 to T4, times its
    // role, whatever its speed (the design owner's pick, 2026-12-05); its anti-air carries the
    // Battleship's the same way.
    if domain == "navy" {
        let carry = sea_reach_carry();
        let guns = line.weapon.as_ref().ok_or("the T3 navy line unit has guns")?;
        let air = line.extra_weapons.iter().find(|weapon| weapon.targets == Targets::Air).ok_or("the T3 navy line unit has anti-air")?;
        line_reach = guns.range.to_num::<f64>() * carry;
        own_reach = line_reach * role.time_to_kill;
        anti_air_reach = air.range.to_num::<f64>() * carry;
    }

    // Size: the ground its cost of T3 line units stands on, or half its own length.
    let line_radius = line.radius.to_num::<f64>();
    let radius = match spec.length {
        Some(length) if length <= 0.0 => return Err("length must be above zero".into()),
        Some(length) => (length / 2.0).round(),
        None => (line_radius * (spec.cost / line_cost).sqrt()).round(),
    };
    // Turning: the line's circle; its tightest arc as many of its radii as the anchor's.
    let line_turn = f64::from(line.turn_rate.ok_or("the T3 line unit turns")?);
    let turn_rate = (line_turn * speed / line_speed).round() as u32;
    let arc_anchor = db.get(db.id(targets["constants"]["hull_arc_anchor"].as_str().expect("a unit")));
    let arc_radii = f64::from(arc_anchor.turn_radius) / arc_anchor.radius.to_num::<f64>();
    let turn_radius = (arc_radii * radius).round();

    // Strength by the price list's σ, before the solver scales it: S = cost x anchor x tier
    // efficiency x domain base, split by the time to kill.
    let price_list = &targets["price_list"];
    let efficiency = number(&price_list["tier_efficiency"].as_array().expect("by tier")[3]);
    let base = number(&price_list["domain_base"][domain]);
    let strength = spec.cost * anchor.efficiency() * efficiency * base;
    let health_unit = strength * time_to_kill.sqrt();
    let damage_unit = strength / time_to_kill.sqrt();

    // Shot sizes (2026-12-05, the design owner's pick: an experimental's turrets spread their
    // fire): guns and lasers fire at the T3 line's reload, and no shot does more than the T1 line
    // unit's health in what it hits, the anchor's on the surface and the T1 fighter's in the air.
    let gatling = t3_line_reload();
    let anchor_health = anchor.health;
    let air_line = targets["radii"]["air"]["t1"].as_str().expect("the T1 air line unit");
    let air_health = db.get(db.id(air_line)).health.to_num::<f64>();
    let mut weapons = Vec::new();
    let mut gun_only = true;
    for weapon in &spec.weapons {
        let air = match weapon.job.as_str() {
            "surface" => false,
            "air" => true,
            other => return Err(format!("job {other:?}: surface or air")),
        };
        let gun = !air && weapon.kind == "gun";
        if !gun && weapon.kind != "artillery" && (weapon.guns.is_some() || weapon.blast.is_some()) {
            return Err("only artillery and guns at the surface have guns and blast of their own".into());
        }
        if weapon.volley.is_some() != weapon.shell_of.is_some() {
            return Err("a volley is of another ship's shells: `volley` and `shell_of` go together".into());
        }
        if weapon.volley.is_some() && (weapon.blast.is_some() || weapon.reload_seconds.is_some()) {
            return Err("a volley's blast and reload come from the shell it fires".into());
        }
        if weapon.volley.is_some() && (domain != "navy" || !gun || weapon.guns.is_none() || weapon.volley == Some(0)) {
            return Err("only a ship's guns fire in volleys, of one shot or more, from as many guns as its designer says".into());
        }
        if !gun && (weapon.reload_seconds.is_some() || weapon.reach_over_rule.is_some()) {
            return Err("only guns at the surface have a reload and reach of their own".into());
        }
        if weapon.guns == Some(0) || [weapon.blast, weapon.reload_seconds, weapon.reach_over_rule].into_iter().flatten().any(|value| value <= 0.0) {
            return Err("guns, blast, reload_seconds and reach_over_rule must be above zero".into());
        }
        let own_reach = own_reach * weapon.reach_over_rule.unwrap_or(1.0);
        let reload_seconds = if weapon.kind == "artillery" { role.reload_seconds } else { weapon.reload_seconds.unwrap_or(gatling) };
        let reload_ticks = (reload_seconds * per_second).round().max(1.0) as u32;
        let (mut splash, mut spread, mut artillery_shell, mut lobbed, mut whole_volley) = (0.0, 0.0, 0.0, false, None);
        let (kind, range, projectile_speed, min_range) = match (air, weapon.kind.as_str()) {
            (true, "flak") => {
                // Flak (the design owner's ask, 2026-12-05): it reaches as its gun anti-air would,
                // and bursts and spreads as the Mobile Flak does, the mobile flak there is
                // ([splash] kept_anti_air, [constants.owned] spreads), its shell the
                // [shells] flak_speed anchor.
                gun_only = false;
                let mobile_flak = db.get(db.id("t2_mobile_flak")).weapon.ok_or("the Mobile Flak has a gun")?;
                splash = balance::anti_air_splash("t2_mobile_flak");
                spread = mobile_flak.spread.to_num::<f64>();
                ("flak", anti_air_reach, Some(balance::target_number("shells", "flak_speed")), 0.0)
            }
            (true, "gun") => {
                // Mobile anti-air reaches its multiple of its tier's line; at sea, the Battleship's
                // carried one tier on.
                gun_only = false;
                let range = anti_air_reach;
                ("shell", range, Some(balance::target_number("shells", "anti_air_speed")), 0.0)
            }
            (false, "gun") if weapon.shell_of.is_some() => {
                let key = weapon.shell_of.as_deref().unwrap_or_default();
                let ship = db.find(key).map(|id| db.get(id)).ok_or_else(|| format!("no unit {key:?}"))?;
                let shell = ship.weapon.ok_or_else(|| format!("{key:?} has no main weapon"))?;
                (splash, spread, lobbed) = (shell.splash_radius.to_num::<f64>(), shell.spread.to_num::<f64>(), shell.lobbed);
                // The whole broadside's, so that a T4 ship's volley is no heavier than the one the
                // design owner's targets set ([broadsides]: a commander takes two), only quicker.
                let broadside: f64 = ship.extra_weapons.iter().filter(|gun| gun.broadside).map(|gun| gun.damage.to_num::<f64>()).sum();
                whole_volley = Some(shell.damage.to_num::<f64>() + broadside);
                ("shell", own_reach, Some(shell.projectile_speed.to_num::<f64>()), 0.0)
            }
            (false, "gun") => {
                let flight = if domain == "navy" {
                    balance::target_number("constants", "ship_gun_speed")
                } else {
                    (own_reach / (anchor.range / anchor.projectile_speed)).round()
                };
                splash = weapon.blast.unwrap_or(0.0);
                ("shell", own_reach, Some(flight), 0.0)
            }
            (false, "laser") => {
                gun_only = false;
                ("laser", own_reach, None, 0.0)
            }
            (false, "artillery") => {
                gun_only = false;
                let over = model["artillery_over_line"].as_array().expect("by tier");
                let range = number(&over[over.len() - 1]) * line_reach;
                // Lobbed at one angle: the Light Artillery's speed x sqrt(reach / its reach).
                let anchor_key = targets["shells"]["artillery_anchor"].as_str().expect("a unit");
                let shell = db.get(db.id(anchor_key)).weapon.ok_or("the artillery anchor has a gun")?;
                let flight = (shell.projectile_speed.to_num::<f64>() * (range / shell.range.to_num::<f64>()).sqrt() * 10.0).round() / 10.0;
                // Its blast and spread are the T3 artillery's, and so is its shell (below), but for
                // what its designer sets.
                let heavy = db.get(db.id(T3_ARTILLERY)).weapon.ok_or("the T3 artillery has a gun")?;
                splash = weapon.blast.unwrap_or(heavy.splash_radius.to_num::<f64>());
                spread = heavy.spread.to_num::<f64>();
                artillery_shell = heavy.damage.to_num::<f64>();
                ("artillery", range, Some(flight), (range * role.min_range.unwrap_or(0.5)).round())
            }
            (air, kind) => return Err(format!("a {kind:?} {}: guns or flak at aircraft; guns, lasers or artillery at the surface", if air { "at aircraft" } else { "at the surface" })),
        };
        weapons.push(WeaponShape {
            targets: if air { "air" } else { "ground" },
            kind,
            range: range.round(),
            reload_ticks,
            projectile_speed,
            damage_per_second_unit: damage_unit * weapon.share,
            min_range,
            // Artillery breaks structures, so its shells are the T3 artillery's, not a swarm's
            // (2026-12-20: at a tank's health a siege experimental carried about a hundred guns).
            shot_cap: if air {
                air_health
            } else if kind == "artillery" {
                artillery_shell
            } else {
                anchor_health
            },
            guns: weapon.guns,
            volley: weapon.volley.unwrap_or(1),
            splash,
            spread,
            lobbed,
            whole_volley,
        });
    }
    // Sight: past its gun as the land line sees, for a land unit whose guns all fire straight at
    // the ground; its T3 line's otherwise.
    let sight = if domain == "land" && gun_only {
        let line_role = balance::t1_land_roles().into_iter().find(|role| role.role == "line").expect("a line role");
        let reach = weapons.iter().map(|weapon| weapon.range).fold(0.0, f64::max);
        Some((reach * line_role.sight_over_range / 5.0).round() * 5.0)
    } else {
        Some(line.vision.to_num::<f64>())
    };
    // Economy: the anchor's energy per materiel, and its build seconds per materiel at a T1 Land
    // Factory's build power, as every land role's.
    let factory_power = db.get(db.id("land_factory_t1")).build_power.to_num::<f64>();
    let mass = spec.cost.round();
    let energy = (spec.cost * anchor.energy / anchor.materiel).round();
    let build_time = (spec.cost * anchor.build_seconds / anchor.materiel * factory_power).round();
    Ok(Shape { domain, movement, line_key, time_to_kill, speed, radius, turn_rate, turn_radius, health_unit, weapons, sight, mass, energy, build_time, flight: None, radar: None })
}

/// The T3 bomber a T4 bomber is measured from, as a land or sea T4 unit is from its T3 line.
pub const T3_BOMBER: &str = "t3_strategic_bomber";

/// A T4 bomber (2026-12-22, the design owner's ask): the T3 Strategic Bomber carried a tier on.
/// Its speed is the entry's multiple of the Strategic Bomber's; its size the bomber's grown with
/// its cost; it flies, sees, and is built as the bomber does, by cost. Its time to kill is the
/// [model]'s at T4 on land, what it bombs. Its bombs are the bomber's, on its run and reload, as
/// many as its strength needs, dropped one a tick in a stick (`salvo`) from where the first
/// lands on its target.
fn air_shape(db: &BlueprintDb, spec: &Spec) -> Result<Shape, String> {
    let targets = targets();
    let anchor = Anchor::from_targets();
    if spec.role != "bomber" {
        return Err(format!("role {:?} in the air: a T4 aircraft is a bomber", spec.role));
    }
    if spec.length.is_some_and(|length| length <= 0.0) {
        return Err("length must be above zero".into());
    }
    if spec.setup_seconds.is_some() {
        return Err("only artillery sets up before it fires".into());
    }
    if spec.cost <= 0.0 || spec.speed_over_line <= 0.0 {
        return Err("cost and speed_over_line must be above zero".into());
    }
    if spec.weapons.len() != 1 || spec.weapons[0].kind != "bomb" || spec.weapons[0].job != "surface" || (spec.weapons[0].share - 1.0).abs() > 1e-6 {
        return Err("a T4 bomber carries bombs alone: one weapon, job surface, kind bomb, share 1".into());
    }
    let bomber = db.get(db.find(T3_BOMBER).ok_or("no T3 Strategic Bomber")?);
    let bomb = bomber.weapon.ok_or("the Strategic Bomber has a bomb")?;
    let flight = bomber.flight.ok_or("the Strategic Bomber flies")?;
    let bomber_cost = cost_at(bomber, 4);
    let share = spec.cost / bomber_cost;
    let time_to_kill = model_time_to_kill(4, "land");
    let bomber_speed = bomber.speed.to_num::<f64>();
    let speed = (bomber_speed * spec.speed_over_line * 10.0).round() / 10.0;
    let radius = (bomber.radius.to_num::<f64>() * share.sqrt()).round();
    // Strength by the price list's, as a land or sea T4 unit's, at the T3 air base.
    let price_list = &targets["price_list"];
    let efficiency = number(&price_list["tier_efficiency"].as_array().expect("by tier")[3]);
    let base = number(&price_list["domain_base"]["air_t3"]);
    let strength = spec.cost * anchor.efficiency() * efficiency * base;
    let health_unit = strength * time_to_kill.sqrt();
    let damage_unit = strength / time_to_kill.sqrt();
    let weapons = vec![WeaponShape {
        targets: "ground",
        kind: "bomb",
        range: bomb.range.to_num::<f64>(),
        reload_ticks: bomb.reload_ticks,
        projectile_speed: Some(bomb.projectile_speed.to_num::<f64>()),
        damage_per_second_unit: damage_unit,
        min_range: 0.0,
        // Each bomb the Strategic Bomber's.
        shot_cap: bomb.damage.to_num::<f64>(),
        guns: None,
        volley: 1,
        lobbed: false,
        whole_volley: None,
        splash: bomb.splash_radius.to_num::<f64>(),
        spread: 0.0,
    }];
    let scale = |value: f64| (value * share).round();
    // Its slowest the bomber's share of its top speed.
    let min_speed = (speed * flight.min_speed.to_num::<f64>() / bomber_speed).round();
    let flight = format!(
        "{{ elevation = {}, turn_rate = {}, break_off = {}, fuel = {}, min_speed = {min_speed} }}",
        flight.elevation.to_num::<i32>(),
        flight.turn_rate,
        flight.break_off.to_num::<i32>(),
        flight.fuel_ticks / sim_core::sim::blueprints::TICKS_PER_SECOND as u32,
    );
    Ok(Shape {
        domain: "air",
        movement: None,
        line_key: T3_BOMBER.into(),
        time_to_kill,
        speed,
        radius,
        turn_rate: 0,
        turn_radius: 0.0,
        health_unit,
        weapons,
        sight: Some(bomber.vision.to_num::<f64>()),
        mass: scale(bomber.mass.to_num::<f64>()),
        energy: scale(bomber.energy.to_num::<f64>()),
        build_time: scale(bomber.build_time.to_num::<f64>()),
        flight: Some(flight),
        radar: Some(bomber.radar.to_num::<f64>()),
    })
}

fn decimal(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{}", rounded as i64)
    } else {
        format!("\"{rounded:.1}\"")
    }
}

/// The unit's block for data/units.toml at a strength multiplier, with turret rates.
fn block(spec: &Spec, shape: &Shape, strength: f64, turrets: &[u32]) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "{BEGIN_MARK}{}", spec.id);
    let _ = writeln!(text, "# Derived from data/experimentals.toml by `--balance-derive experimental {}` (src/experimentals.rs).", spec.id);
    let _ = writeln!(text, "[[unit]]");
    let _ = writeln!(text, "id = \"{}\"", spec.id);
    let _ = writeln!(text, "name = \"{}\"", spec.name);
    let class = match spec.role.as_str() {
        "artillery" => "artillery",
        "bomber" => "air",
        _ if spec.movement.as_deref() == Some("hover") => "tank",
        _ => "bot",
    };
    let _ = writeln!(text, "class = \"{class}\"");
    let _ = writeln!(text, "tier = 4");
    if !spec.factions.is_empty() {
        let names: Vec<String> = spec.factions.iter().map(|faction| format!("\"{faction}\"")).collect();
        let _ = writeln!(text, "factions = [{}]", names.join(", "));
    }
    let _ = writeln!(text, "mass = {}", shape.mass);
    let _ = writeln!(text, "energy = {}", shape.energy);
    let _ = writeln!(text, "build_time = {}", shape.build_time);
    let _ = writeln!(text, "health = {}", (shape.health_unit * strength).round());
    let _ = writeln!(text, "speed = {}", decimal(shape.speed));
    if shape.flight.is_none() {
        let _ = writeln!(text, "turn_rate = {}", shape.turn_rate);
        let _ = writeln!(text, "turn_radius = {}", shape.turn_radius);
    }
    let _ = writeln!(text, "radius = {}", shape.radius);
    // Too big for a factory: builders raise it in the field (2026-12-22, the design owner's pick).
    let _ = writeln!(text, "field_built = true");
    if let (Some(length), true) = (spec.length, shape.flight.is_some()) {
        let _ = writeln!(text, "site_width = {length}");
    }
    if let Some(sight) = shape.sight {
        let _ = writeln!(text, "vision = {sight}");
    }
    if let Some(radar) = shape.radar {
        let _ = writeln!(text, "radar = {radar}");
    }
    if let Some(movement) = shape.movement {
        let _ = writeln!(text, "movement = \"{movement}\"");
    }
    if let Some(flight) = &shape.flight {
        let _ = writeln!(text, "flight = {flight}");
    }
    let weapon = |weapon: &WeaponShape, turret: u32, reload_ticks: u32| {
        let damage = weapon.damage_per_second_unit * strength * f64::from(reload_ticks) / sim_core::sim::blueprints::TICKS_PER_SECOND as f64;
        if weapon.kind == "bomb" {
            // One bomb bay: its bombs, each the Strategic Bomber's at most, fall in a stick, one
            // a tick.
            let bombs = weapon.turrets(strength) as u32;
            let mut fields = format!("kind = \"bomb\", range = {}, reload_ticks = {}, projectile_speed = {}, damage = {}, splash_radius = {}", weapon.range, reload_ticks, decimal(weapon.projectile_speed.unwrap_or(0.0)), decimal(damage / bombs as f64), decimal(weapon.splash));
            if bombs > 1 {
                let _ = write!(fields, ", salvo = {{ shots = {bombs}, ticks = {bombs} }}");
            }
            return format!("{{ {fields} }}");
        }
        let mut fields = format!("range = {}, reload_ticks = {reload_ticks}", weapon.range);
        if let Some(speed) = weapon.projectile_speed {
            let _ = write!(fields, ", projectile_speed = {}", decimal(speed));
        }
        let _ = write!(fields, ", damage = {}, turn_rate = {turret}", decimal(damage / f64::from(weapon.volley)));
        if weapon.lobbed {
            let _ = write!(fields, ", splash_radius = {}, spread = {}, lobbed = true", decimal(weapon.splash), decimal(weapon.spread));
        }
        if weapon.volley > 1 {
            // A tick apart, as a bomber's stick falls.
            let _ = write!(fields, ", salvo = {{ shots = {0}, ticks = {0} }}", weapon.volley);
        }
        match weapon.kind {
            "laser" => fields.push_str(", kind = \"laser\""),
            "flak" => {
                let _ = write!(fields, ", kind = \"flak\", splash_radius = {}, spread = {}", decimal(weapon.splash), decimal(weapon.spread));
            }
            "artillery" => {
                let _ = write!(fields, ", artillery = true, min_range = {}, splash_radius = {}, spread = {}", weapon.min_range, decimal(weapon.splash), decimal(weapon.spread));
                if let Some(seconds) = spec.setup_seconds {
                    let _ = write!(fields, ", setup_ticks = {}", (seconds * sim_core::sim::blueprints::TICKS_PER_SECOND as f64).round());
                }
            }
            _ if weapon.splash > 0.0 && !weapon.lobbed => {
                let _ = write!(fields, ", splash_radius = {}", decimal(weapon.splash));
            }
            _ => {}
        }
        if weapon.targets != "ground" {
            let _ = write!(fields, ", targets = \"{}\"", weapon.targets);
        }
        format!("{{ {fields} }}")
    };
    // Each weapon split over its turrets, each with its share of the damage.
    let mut entries = Vec::new();
    for (job, shape_weapon) in shape.weapons.iter().enumerate() {
        let count = if shape_weapon.kind == "bomb" { 1 } else { shape_weapon.turrets(strength) };
        let mut one = WeaponShape { damage_per_second_unit: shape_weapon.damage_per_second_unit / count as f64, ..*shape_weapon };
        one.shot_cap = shape_weapon.shot_cap;
        for _ in 0..count {
            entries.push(weapon(&one, turrets.get(job).copied().unwrap_or(360), shape_weapon.reload(strength)));
        }
    }
    let _ = writeln!(text, "weapon = {}", entries[0]);
    if entries.len() > 1 {
        let _ = writeln!(text, "extra_weapons = [");
        for entry in &entries[1..] {
            let _ = writeln!(text, "    {entry},");
        }
        let _ = writeln!(text, "]");
    }
    let _ = writeln!(text, "{END_MARK}{}", spec.id);
    text
}

/// The unit data with this experimental's block in it, in place of any it had.
pub fn with_block(units: &str, key: &str, block: &str) -> String {
    let begin = format!("{BEGIN_MARK}{key}\n");
    let end = format!("{END_MARK}{key}\n");
    match (units.find(&begin), units.find(&end)) {
        (Some(start), Some(stop)) if stop > start => format!("{}{}{}", &units[..start], block, &units[stop + end.len()..]),
        _ => format!("{}\n{}", units.trim_end_matches('\n').to_string() + "\n", block),
    }
}

fn database(units: &str, key: &str, block: &str) -> Result<BlueprintDb, String> {
    BlueprintDb::parse(&with_block(units, key, block))
}

/// Each weapon's turret rate by `balance::turret_swivel`, on the unit as derived.
fn turret_rates(db: &BlueprintDb, id: BlueprintId) -> Vec<u32> {
    let unit = db.get(id);
    let mut weapons: Vec<_> = unit.weapon.into_iter().collect();
    weapons.extend(unit.extra_weapons.iter().copied());
    weapons.iter().map(|weapon| balance::turret_swivel(db, unit, weapon)).collect()
}

/// Its score against an equal cost of a unit, both attack-moving, the mean over both starts.
fn score_against(db: &Arc<BlueprintDb>, ground: Ground, key: &str, against: &str) -> f64 {
    let (id, other) = (db.id(key), db.id(against));
    let count = (cost_at(db.get(id), 4) / cost_at(db.get(other), 4)).round().max(1.0) as u32;
    let side = |unit, count| Side { unit, count, tactics: Tactics::AttackMove };
    mirrored_on(db, Field::new(ground, 4), &[side(id, 1)], &[side(other, count)], 1.0).score
}

/// What setting up adds to its strength (2026-12-22, the design owner's pick: a slight premium
/// for having to set up). Each fight it starts, it holds its fire `setup_seconds` of its [model]
/// time to kill, so it lands that share f less of its damage: sqrt(1 / (1 - f)), the form the
/// list's submerged and undodgeable premiums take. One with no setup, 1.
fn setup_premium(spec: &Spec, shape: &Shape) -> f64 {
    spec.setup_seconds.map_or(1.0, |setup| (1.0 / (1.0 - (setup / shape.time_to_kill).min(0.9))).sqrt())
}

/// A siege experimental against the T3 position (`balance::T3_POSITION`, its shields kept up):
/// as many of it as come nearest the position's cost, at least one, and how long they take to
/// break it. Returns the seconds and the share of `[siege] seconds_max` that equal materiel
/// allows them, the position's cost over theirs, since an equal cost of artillery must break it
/// within the limit and more of it hits as much harder; None if it does not break. The seconds
/// count from its first hit, and `setup` more: the time it stood setting up in reach before
/// it could fire (2026-12-22, the design owner's pick), which its guns make up for.
///
/// A T4 bomber breaks the T3 position with SAMs beside its point defenses
/// (`balance::T3_AIR_POSITION`), both sides priced at T4's prices, as its duels are: at T1's an
/// aircraft's energy would make one cost five land T4 units.
fn siege_on_t3(db: &Arc<BlueprintDb>, key: &str, setup: f64) -> Option<(f64, f64)> {
    let id = db.id(key);
    let air = db.get(id).flight.is_some();
    let (position, cost): (balance::Position, fn(&sim_core::sim::blueprints::Blueprint) -> f64) = if air { (balance::T3_AIR_POSITION, |unit| cost_at(unit, 4)) } else { (balance::T3_POSITION, balance::cost) };
    let materiel: f64 = position.iter().map(|&(key, _, _)| cost(db.get(db.id(key)))).sum();
    let one = cost(db.get(id));
    let count = (materiel / one).round().max(1.0);
    let result = balance::siege(db, id, count as u32, position);
    result.broken.then_some((result.seconds + setup, materiel / (count * one)))
}

/// Works an experimental out against the unit data `units` (data/units.toml's text).
pub fn derive(units: &str, spec: &Spec) -> Result<Derivation, String> {
    let base = BlueprintDb::parse(units)?;
    base.find(&spec.answer).ok_or_else(|| format!("its answer {:?} is not a unit", spec.answer))?;
    let shape = shape(&base, spec)?;
    let ground = if shape.domain == "navy" { Ground::Water } else { Ground::Land };
    let first = database(units, &spec.id, &block(spec, &shape, 1.0, &[]))?;
    let all = if shape.flight.is_some() { vec![0; shape.weapons.len()] } else { turret_rates(&first, first.id(&spec.id)) };
    let mut turrets = Vec::new();
    let mut at_entry = 0;
    for weapon in &shape.weapons {
        turrets.push(all[at_entry]);
        at_entry += weapon.turrets(1.0);
    }
    // A strength past what a fixed-point number holds (health above 524,287) fails to parse: it
    // counts as winning outright, so the search comes back down, and is refused at the end.
    let at = |strength: f64| -> Option<Arc<BlueprintDb>> { database(units, &spec.id, &block(spec, &shape, strength, &turrets)).ok().map(Arc::new) };
    let keeps = number(&targets()["counters"]["winner_survivors"].as_array().expect("a band")[0]);
    // A bomber is solved as siege artillery is, against the T3 position with its SAMs.
    let siege = spec.role == "artillery" || spec.role == "bomber";
    let over_rule = spec.strength_over_rule.unwrap_or(1.0);
    if over_rule <= 0.0 {
        return Err("strength_over_rule must be above zero".into());
    }
    let strength = over_rule * if siege {
        // A siege experimental (2026-12-20, the design owner's pick): the least strength at which
        // its cost breaks the T3 position as fast as an equal cost of artillery must
        // ([siege] seconds_max at T3), outranging it; its answer catches it in the field.
        let limit = number(&targets()["siege"]["seconds_max"].as_array().expect("by tier")[2]);
        let (mut low, mut high) = (-3.0f64, 3.0f64);
        for _ in 0..12 {
            let middle = (low + high) / 2.0;
            let met = at(middle.exp2()).is_none_or(|db| siege_on_t3(&db, &spec.id, spec.setup_seconds.unwrap_or(0.0)).is_some_and(|(seconds, target)| seconds <= target * limit));
            if met {
                high = middle;
            } else {
                low = middle;
            }
        }
        high.exp2() * setup_premium(spec, &shape)
    } else {
        nearest_strength(keeps, true, |strength| at(strength).map_or(1.0, |db| score_against(&db, ground, &spec.id, &shape.line_key)))
    };
    let db = at(strength).ok_or_else(|| format!("at the strength its target needs ({strength:.2} of the price list's) its numbers pass the most the simulation holds (524,287)"))?;
    // A bomber and the T3 bomber cannot fight each other: none for it.
    let score_against_line = if shape.flight.is_some() { 0.0 } else { score_against(&db, ground, &spec.id, &shape.line_key) };
    let answer_score = -score_against(&db, ground, &spec.id, &spec.answer);
    let unit = db.get(db.id(&spec.id));
    let mut card = vec![
        if shape.flight.is_some() {
            ("cost".into(), format!("{} ({} materiel)", spec.cost, shape.mass), format!("the designer's, at T4's prices; materiel and energy split as {}'s", shape.line_key))
        } else {
            ("cost".into(), format!("{}", shape.mass), "the designer's".into())
        },
        (
            "strength".into(),
            format!("{strength:.3} of the price list's"),
            if siege {
                let premium = setup_premium(spec, &shape);
                let premium = if premium > 1.0 { format!("; x {premium:.3} for its setup, sqrt(1 / (1 - setup / time to kill))") } else { String::new() };
                let (seconds, share) = siege_on_t3(&db, &spec.id, spec.setup_seconds.unwrap_or(0.0)).unwrap_or((f64::INFINITY, 1.0));
                format!("breaks the T3 position{} in {seconds:.0} s{}, its cost's share of [siege] seconds_max at T3 ({:.0} s)", if shape.flight.is_some() { " and its SAMs" } else { "" }, spec.setup_seconds.map_or(String::new(), |setup| format!(" with its {setup} s setup")), share * number(&targets()["siege"]["seconds_max"].as_array().expect("by tier")[2])) + &premium
            } else {
                format!("beats an equal cost of {} keeping {keeps} ([counters] winner_survivors)", shape.line_key)
            } + &if over_rule == 1.0 { String::new() } else { format!("; x {over_rule} for its designer's strength_over_rule") },
        ),
        ("health".into(), format!("{}", unit.health), format!("strength x sqrt(time to kill), time to kill {:.1} s ([model] T4 {})", shape.time_to_kill, if shape.flight.is_some() { "on land, what it bombs".to_string() } else { format!("x role {}", spec.role) })),
        ("speed".into(), format!("{}", unit.speed), format!("{} x {}'s", spec.speed_over_line, shape.line_key)),
        ("radius".into(), format!("{}", unit.radius), match spec.length.filter(|_| shape.flight.is_none()) {
            Some(length) => format!("half its model's length, {length}"),
            None => format!("{}'s x sqrt(cost / its cost)", shape.line_key),
        }),
    ];
    if let Some(flight) = &shape.flight {
        card.push(("flight".into(), flight.clone(), format!("{}'s; its slowest the same share of its top speed", shape.line_key)));
        card.push(("sight, radar".into(), format!("{}, {}", unit.vision, unit.radar), format!("{}'s", shape.line_key)));
        card.push(("energy, build time".into(), format!("{}, {}", shape.energy, shape.build_time), format!("{}'s per cost", shape.line_key)));
    } else {
        card.push(("turning".into(), format!("{} deg/s, arc {}", shape.turn_rate, shape.turn_radius), "the T3 line's circle ([constants] hull_turning), arc in its radii (hull_arc_anchor)".into()));
        card.push(("sight".into(), format!("{}", unit.vision), "past its gun (balance::gun_sight) or its T3 line's (balance::tier_sight)".into()));
        card.push(("energy, build time".into(), format!("{}, {}", shape.energy, shape.build_time), "the anchor's per materiel".into()));
    }
    for (index, weapon) in shape.weapons.iter().enumerate() {
        if weapon.kind == "bomb" {
            card.push((
                format!("weapon {} (bombs)", index + 1),
                format!("{} bombs a pass, reach {}, reload {} ticks", weapon.turrets(strength), weapon.range, weapon.reload_ticks),
                format!("{}'s bomb, run and reload; as many as keep each bomb to its, dropped one a tick", shape.line_key),
            ));
            continue;
        }
        card.push((
            format!("weapon {} ({} {})", index + 1, weapon.kind, weapon.targets),
            format!("{} turrets, reach {}, reload {} ticks, swivel {}", weapon.turrets(strength), weapon.range, weapon.reload(strength), turrets.get(index).copied().unwrap_or(0)),
            "[model] closing share at T4 x speed x time to kill (artillery, anti-air: multiples of the T4 line's reach); the T3 line's reload (artillery the T3 artillery's); turrets so no shot passes the T1 line unit's health (artillery the T3 artillery's shell); its designer's guns, blast, reload and reach over the rule's where the entry sets them; balance::turret_swivel".into(),
        ));
    }
    card.push(("against its answer".into(), format!("{answer_score:.2}"), format!("{} must win at equal cost (score above 0)", spec.answer)));
    Ok(Derivation { key: spec.id.clone(), block: block(spec, &shape, strength, &turrets), strength, score_against_line, answer_score, card })
}

/// The `--balance-derive experimental <key>` report: works it out, prints its card, and writes
/// its block into data/units.toml when run from the repository.
pub fn report(key: &str) {
    let file = standard();
    let Some(spec) = file.experimental.iter().find(|spec| spec.id == key) else {
        let keys: Vec<&str> = file.experimental.iter().map(|spec| spec.id.as_str()).collect();
        println!("no experimental {key:?} in data/experimentals.toml; it has {keys:?}");
        return;
    };
    let path = std::path::Path::new("data/units.toml");
    let units = std::fs::read_to_string(path).unwrap_or_else(|_| sim_core::sim::blueprints::STANDARD_DATA.to_string());
    match derive(&units, spec) {
        Err(error) => println!("{key}: {error}"),
        Ok(derivation) => {
            println!("{} ({})", spec.name, key);
            for (stat, value, rule) in &derivation.card {
                println!("  {stat:<24} {value:<36} {rule}");
            }
            println!("  against {:<15} {:.2}", "its T3 line", derivation.score_against_line);
            if derivation.answer_score <= 0.0 {
                println!("  WARNING: {} does not beat it at equal cost ({:.2}); pick another answer or change the design", spec.answer, derivation.answer_score);
            }
            if path.exists() {
                match std::fs::write(path, with_block(&units, key, &derivation.block)) {
                    Ok(()) => println!("wrote its block into data/units.toml"),
                    Err(error) => println!("could not write data/units.toml: {error}"),
                }
            } else {
                println!("\n{}", derivation.block);
            }
        }
    }
}

/// What sets each family of an experimental's stats (data/stat_sources.toml's words, for a unit
/// data/experimentals.toml derives): `Some(None)` for a family an experimental has none of, and
/// None for a unit that is not an experimental.
pub fn stat_source(key: &str, family: crate::stat_sources::Family) -> Option<Option<String>> {
    use crate::stat_sources::Family;
    let spec = specs().iter().find(|spec| spec.id == key)?;
    let gun_sight = spec.domain == "land" && spec.weapons.iter().all(|weapon| weapon.job == "surface" && weapon.kind == "gun");
    let rule = |text: &str| Some(format!("rule: {text} (experimentals::derive, from data/experimentals.toml)"));
    if spec.domain == "air" {
        return Some(match family {
            Family::Health | Family::Damage => rule("the strength at which its cost, at T4's prices, breaks the T3 position with a SAM beside each point defense (balance::siege) within its share of [siege] seconds_max at T3, split by [model] time_to_kill_tier at T4 on land"),
            Family::Body => rule("the T3 Strategic Bomber's radius grown with the square root of its cost's share"),
            Family::Range | Family::Timing => rule("the T3 Strategic Bomber's bomb, run and reload, as many bombs as keep each to its, dropped one a tick in a stick"),
            Family::Speed => rule("the designer's multiple of the T3 Strategic Bomber's speed"),
            Family::Turning => rule("the T3 Strategic Bomber's flight, its slowest the same share of its top speed"),
            Family::Sensors => rule("the T3 Strategic Bomber's sight and radar"),
            Family::Economy | Family::Special => None,
        });
    }
    Some(match family {
        Family::Health | Family::Damage if spec.role == "artillery" => rule("the strength at which its cost breaks the T3 position within its share of [siege] seconds_max at T3, times its designer's strength_over_rule where the entry sets one, split by [model] time_to_kill_tier at T4 and its role"),
        Family::Health | Family::Damage => rule("the strength that beats an equal cost of its domain's T3 line keeping [counters] winner_survivors, times its designer's strength_over_rule where the entry sets one, split by [model] time_to_kill_tier at T4 and its role"),
        Family::Body if spec.length.is_some() => rule("half its model's length, as the Battleship's is, so that it takes up the room it is drawn in"),
        Family::Body => rule("the ground an equal cost of its T3 line unit stands on, [price_list] line"),
        Family::Range => rule("[model] closing_share_land at T4 x its speed x its time to kill; times its designer's reach_over_rule where the entry sets one; artillery [model] artillery_over_line and anti-air [model] mobile_anti_air_over_line of the T4 line's reach; at sea, the Battleship's guns and anti-air carried from T3 to T4 by [model] closing_share_land and time_to_kill_tier, times its role"),
        Family::Speed => rule("the designer's multiple of its T3 line unit's speed, [price_list] line"),
        Family::Turning => rule("its tier's line unit's circle ([constants] hull_turning), its tightest arc in its own radii ([constants] hull_arc_anchor)"),
        Family::Timing => rule("the T3 line's reload (artillery the T3 artillery's), turrets enough that no shot passes the T1 line unit's health (artillery the T3 artillery's shell), unless its designer sets its guns, reload or blast, shells by balance::shell_speed and balance::artillery_shell_speed (flak [shells] flak_speed, its burst and spread the Mobile Flak's; a ship's volleys as many shots as its designer says, together doing what a broadside of the ship whose shell it fires does), turrets by balance::turret_swivel"),
        Family::Sensors if gun_sight => rule("a little past its gun, as the land line sees (balance::gun_sight)"),
        Family::Sensors => rule("its T3 line unit's (balance::tier_sight)"),
        Family::Economy | Family::Special => None,
    })
}

pub fn specs() -> &'static [Spec] {
    static SPECS: std::sync::OnceLock<Vec<Spec>> = std::sync::OnceLock::new();
    SPECS.get_or_init(|| standard().experimental)
}

/// The entry data/experimentals.toml has for a unit, if it is an experimental.
pub fn spec(key: &str) -> Option<&'static Spec> {
    specs().iter().find(|spec| spec.id == key)
}

/// Whether a unit is one data/experimentals.toml derives.
pub fn is_experimental(key: &str) -> bool {
    specs().iter().any(|spec| spec.id == key)
}

/// The blast `[splash]` gives an experimental's weapon: none for its lasers and its guns (a gun
/// with another ship's shell, that ship's), the Mobile Flak's for its flak, and the T3 artillery's
/// for its artillery, unless its designer sets one (`WeaponSpec::blast`).
pub fn weapon_blast(key: &str, weapon: &sim_core::sim::blueprints::WeaponDef) -> f64 {
    if weapon.kind == sim_core::sim::blueprints::WeaponKind::Flak {
        balance::anti_air_splash("t2_mobile_flak")
    } else if weapon.kind == sim_core::sim::blueprints::WeaponKind::Bomb {
        balance::splash_size(T3_BOMBER)
    } else if let Some(shell) = spec(key).filter(|_| weapon.lobbed).and_then(|spec| spec.weapons.iter().find_map(|weapon| weapon.shell_of.as_deref())) {
        balance::splash_size(shell)
    } else {
        let kind = if weapon.artillery { "artillery" } else { "gun" };
        let at_surface = weapon.targets != Targets::Air && weapon.kind != sim_core::sim::blueprints::WeaponKind::Laser;
        let own = spec(key).filter(|_| at_surface).and_then(|spec| spec.weapons.iter().find(|weapon| weapon.kind == kind && weapon.job == "surface")).and_then(|weapon| weapon.blast);
        own.unwrap_or_else(|| if weapon.artillery { balance::splash_size(T3_ARTILLERY) } else { 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At sea, an experimental's guns reach the Battleship's carried one tier on, whatever its
    /// speed, and so does its anti-air (the design owner's pick, 2026-12-05).
    #[test]
    fn a_sea_experimental_reaches_the_battleships_carried_a_tier() {
        let db = BlueprintDb::parse(sim_core::sim::blueprints::STANDARD_DATA).expect("the unit data parses");
        let battleship = db.get(db.id("t3_battleship"));
        let carry = sea_reach_carry();
        let guns = (battleship.weapon.as_ref().expect("guns").range.to_num::<f64>() * carry).round();
        let air = battleship.extra_weapons.iter().find(|weapon| weapon.targets == Targets::Air).expect("anti-air");
        let air = (air.range.to_num::<f64>() * carry).round();
        for speed_over_line in [0.5, 1.0] {
            let entry = format!(
                "id = \"sea_probe\"\nname = \"Sea Probe\"\ndomain = \"navy\"\nrole = \"line\"\ncost = 9000\nspeed_over_line = {speed_over_line}\nanswer = \"t2_torpedo_bomber\"\nweapons = [{{ job = \"surface\", kind = \"gun\", share = 0.85 }}, {{ job = \"air\", kind = \"gun\", share = 0.15 }}]"
            );
            let spec: Spec = toml::from_str(&entry).expect("the probe parses");
            let shape = shape(&db, &spec).expect("the probe shapes");
            assert_eq!(shape.weapons[0].range, guns, "guns at speed {speed_over_line}");
            assert_eq!(shape.weapons[1].range, air, "anti-air at speed {speed_over_line}");
        }
        // About 14% past the Battleship's: 2,990 to about 3,400.
        assert!((3350.0..3450.0).contains(&guns), "guns {guns}");
    }

    /// A unit with a length of its own takes up that much room, on land and at sea; without one, the
    /// ground its cost of the T3 line stands on; and a bomber's size is always its rule's.
    #[test]
    fn a_t4_unit_is_as_large_as_its_length() {
        let db = BlueprintDb::parse(sim_core::sim::blueprints::STANDARD_DATA).expect("the unit data parses");
        for (id, rule) in [("dreadnought", 54.0), ("rampart", 61.0)] {
            let mut spec = specs().iter().find(|spec| spec.id == id).expect("it is a T4 unit").clone();
            assert_eq!(shape(&db, &spec).expect("it shapes").radius, spec.length.expect("a length") / 2.0, "{id}");
            spec.length = None;
            assert_eq!(shape(&db, &spec).expect("it shapes without one").radius, rule, "{id}");
        }
        let mut bomber = specs().iter().find(|spec| spec.id == "ecliptic").expect("the Ecliptic").clone();
        let radius = shape(&db, &bomber).expect("it shapes").radius;
        bomber.length = None;
        assert_eq!(shape(&db, &bomber).expect("it shapes without one").radius, radius, "a bomber's size is its rule's");
    }

    /// Every T4 unit on land is narrow enough to cross every bundled map: with 5 cells kept clear
    /// either side, Sunken Road and Lantern Atoll no longer join their starts by land (2026-12-31).
    #[test]
    fn no_t4_unit_on_land_is_too_wide_for_the_maps() {
        let db = BlueprintDb::standard();
        for spec in specs().iter().filter(|spec| spec.domain == "land") {
            let radius = db.get(db.id(&spec.id)).radius;
            assert!(sim_core::sim::flowfield::clearance_for_radius(radius) <= 4, "{} is {radius} wide of its middle", spec.id);
        }
    }

    /// Flak at aircraft bursts and spreads as the Mobile Flak does, reaches as gun anti-air
    /// would, and its unit parses with the flak among its extra weapons.
    #[test]
    fn an_experimental_can_carry_flak() {
        let units = sim_core::sim::blueprints::STANDARD_DATA;
        let db = BlueprintDb::parse(units).expect("the unit data parses");
        let entry = |air: &str| {
            format!(
                "id = \"flak_probe\"\nname = \"Flak Probe\"\ndomain = \"navy\"\nrole = \"line\"\ncost = 9000\nspeed_over_line = 0.5\nanswer = \"t2_torpedo_bomber\"\nweapons = [{{ job = \"surface\", kind = \"gun\", share = 0.85 }}, {{ job = \"air\", kind = \"{air}\", share = 0.15 }}]"
            )
        };
        let flak: Spec = toml::from_str(&entry("flak")).expect("the probe parses");
        let gun: Spec = toml::from_str(&entry("gun")).expect("the probe parses");
        let flak_shape = shape(&db, &flak).expect("the probe shapes");
        let gun_shape = shape(&db, &gun).expect("the probe shapes");
        let mobile_flak = db.get(db.id("t2_mobile_flak")).weapon.expect("a gun");
        let weapon = flak_shape.weapons[1];
        assert_eq!(weapon.kind, "flak");
        assert_eq!(weapon.range, gun_shape.weapons[1].range);
        assert_eq!(weapon.splash, mobile_flak.splash_radius.to_num::<f64>());
        assert_eq!(weapon.spread, mobile_flak.spread.to_num::<f64>());
        let parsed = database(units, &flak.id, &block(&flak, &flak_shape, 1.0, &[])).expect("its unit parses");
        let unit = parsed.get(parsed.id(&flak.id));
        assert!(unit.extra_weapons.iter().any(|weapon| weapon.kind == sim_core::sim::blueprints::WeaponKind::Flak), "it carries flak");
    }
}
