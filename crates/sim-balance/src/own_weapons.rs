//! Weapons a faction's copy of a shared unit carries in place of its own (`[own_weapons]` in
//! data/balance_targets.toml, `own` in data/units.toml; the design owner's pick, 2026-12-28): the
//! Breakers' Union's flak Cruiser, quick-firing Battleship and Attack Bomber with a stick of bombs. Each
//! is as good a buy on the whole as the unit with the shared weapons, better at some targets and
//! worse at others, before the faction's tempo.

use std::sync::Arc;

use sim_core::math::fp::Fp;
use sim_core::sim::blueprints::{BlueprintDb, SalvoDef, WeaponDef, WeaponKind};
use sim_core::sim::combat::BEAM_SPEED;
use sim_core::sim::grounds::Ground;

use crate::balance::{bought_at, break_even_forces, force_materiel, mirrored_on, nearest_strength, one, target_number, Field, Side, TARGETS};

fn table(name: &str) -> toml::Table {
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    table["own_weapons"][name].as_table().unwrap_or_else(|| panic!("[own_weapons.{name}]")).clone()
}

fn faction() -> String {
    let table: toml::Table = TARGETS.parse().expect("data/balance_targets.toml is valid");
    table["own_weapons"]["faction"].as_str().expect("[own_weapons] faction").to_string()
}

fn number(value: &toml::Value) -> f64 {
    value.as_float().or_else(|| value.as_integer().map(|value| value as f64)).expect("a number")
}

fn text(value: &toml::Value) -> &str {
    value.as_str().expect("a name")
}

/// The data's units with this one armed as the faction's copy is, so that fights measure its
/// weapons alone, apart from the tempo.
pub fn armed(db: &BlueprintDb, key: &str) -> BlueprintDb {
    let faction = faction();
    db.with_unit(db.id(key), |unit| *unit = unit.armed_for(&faction))
}

/// The data with a change to the weapons the faction's copy of a unit carries, the main one first.
fn with_own(db: &BlueprintDb, key: &str, change: impl FnOnce(&mut [&mut WeaponDef])) -> BlueprintDb {
    with_own_of(db, key, &faction(), change)
}

/// `with_own`, for whichever faction's copy.
fn with_own_of(db: &BlueprintDb, key: &str, faction: &str, change: impl FnOnce(&mut [&mut WeaponDef])) -> BlueprintDb {
    db.with_unit(db.id(key), |unit| {
        let own = unit.own.iter_mut().find(|own| own.faction == faction).unwrap_or_else(|| panic!("{key} has weapons of {faction}'s own"));
        change(&mut own.weapon.iter_mut().chain(&mut own.extra_weapons).collect::<Vec<_>>());
    })
}

fn geometric_mean(values: impl Iterator<Item = f64>) -> f64 {
    let logs: Vec<f64> = values.map(f64::ln).collect();
    (logs.iter().sum::<f64>() / logs.len() as f64).exp()
}

/// How many times its cost of each aircraft of `[own_weapons.cruiser]` a group of the cruisers
/// breaks even with, by the data's own weapons in `db`.
pub fn cruisers_against_aircraft(db: &Arc<BlueprintDb>) -> Vec<(String, f64)> {
    let table = table("cruiser");
    let ships = [Side { count: number(&table["ships"]) as u32, ..one(db, text(&table["unit"])) }];
    let aircraft = table["aircraft"].as_table().expect("aircraft by the tier whose prices they fight at");
    std::thread::scope(|scope| {
        let fights: Vec<_> = aircraft
            .iter()
            .map(|(key, tier)| {
                let (ships, tier) = (&ships, number(tier) as u8);
                scope.spawn(move || {
                    let planes = [bought_at(db, key, force_materiel(db, ships, tier), tier)];
                    (key.clone(), break_even_forces(db, Field::new(Ground::Water, tier), ships, &planes).efficiency)
                })
            })
            .collect();
        fights.into_iter().map(|fight| fight.join().expect("the fight ends")).collect()
    })
}

/// The Breakers' Cruiser's flak by its rule: the data with it, and its strength over the missiles',
/// over every aircraft together.
pub fn derive_flak_cruiser(base: &BlueprintDb) -> (BlueprintDb, f64) {
    let table = table("cruiser");
    let key = text(&table["unit"]);
    let unit = base.get(base.id(key));
    let missiles = *unit.extra_weapons.iter().find(|weapon| weapon.homing).expect("the cruiser's anti-air missiles");
    let flak = base.get(base.id(text(&table["flak"]))).weapon.expect("the Mobile Flak's gun");
    let reach = base.get(base.id("t2_flak")).weapon.expect("the Flak Cannon's gun").range.to_num::<f64>() * target_number("model", "ship_anti_air_over_static");
    let mean = |db: &BlueprintDb| geometric_mean(cruisers_against_aircraft(&Arc::new(db.clone())).into_iter().map(|(_, strength)| strength));
    let shared = mean(base);
    let at = |damage: f64| {
        with_own(base, key, |weapons| {
            let gun = weapons.iter_mut().find(|weapon| weapon.kind == WeaponKind::Flak).expect("its flak");
            **gun = WeaponDef {
                range: Fp::from_num(reach.round()),
                projectile_speed: flak.projectile_speed * Fp::from_num(number(&table["shell_speed_over_flak"])),
                splash_radius: Fp::from_num((missiles.splash_radius.to_num::<f64>() * number(&table["blast_over_missiles"])).round()),
                damage: Fp::from_num(damage.round()),
                turn_rate: missiles.turn_rate,
                ..flak
            };
        })
    };
    // Around the missiles' own damage a second.
    let around = missiles.damage.to_num::<f64>() * f64::from(missiles.shots_per_reload()) * f64::from(flak.reload_ticks) / f64::from(missiles.reload_ticks);
    let strength = nearest_strength(1.0, true, |multiplier| mean(&armed(&at(around * multiplier), key)) / shared);
    let db = at(around * strength);
    let over = mean(&armed(&db, key)) / shared;
    (db, over)
}

/// The Breakers' Battleship's guns by their rule: so many shells for each of the shared unit's, at
/// the same damage a second.
pub fn derive_quick_battleship(base: &BlueprintDb) -> BlueprintDb {
    let table = table("battleship");
    let key = text(&table["unit"]);
    let shared = base.get(base.id(key)).clone();
    let main = shared.weapon.expect("the battleship's guns");
    let reload = (f64::from(main.reload_ticks) / number(&table["shells_for_one"])).round() as u32;
    with_own(base, key, |weapons| {
        for (weapon, shared) in weapons.iter_mut().zip(shared.weapon.iter().chain(&shared.extra_weapons)) {
            **weapon = *shared;
            if shared.lobbed {
                weapon.reload_ticks = reload;
                weapon.damage = Fp::from_num((shared.damage.to_num::<f64>() * f64::from(reload) / f64::from(main.reload_ticks)).round());
            }
        }
    })
}

/// How long the bombers of `[own_weapons.bomber]` take to destroy each group of its targets, in
/// seconds, by the data's own weapons in `db`.
pub fn bombers_against_groups(db: &Arc<BlueprintDb>) -> Vec<(String, u32, f64)> {
    let table = table("bomber");
    let bombers = [Side { count: number(&table["bombers"]) as u32, ..one(db, text(&table["unit"])) }];
    std::thread::scope(|scope| {
        let runs: Vec<_> = table["targets"]
            .as_array()
            .expect("[own_weapons.bomber] targets")
            .iter()
            .map(|target| {
                let (key, count) = (text(&target[0]).to_string(), number(&target[1]) as u32);
                let bombers = &bombers;
                scope.spawn(move || {
                    let result = mirrored_on(db, Field::LAND, bombers, &[Side { count, ..one(db, &key) }], 1.0);
                    (key, count, result.seconds)
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().expect("the run ends")).collect()
    })
}

/// The Breakers' Attack Bomber's stick by its rule: the data with it, and how long it takes over the
/// shared unit's one bomb, over every target together.
pub fn derive_stick_bomber(base: &BlueprintDb) -> (BlueprintDb, f64) {
    let table = table("bomber");
    let key = text(&table["unit"]);
    let bomb = base.get(base.id(key)).weapon.expect("its bomb");
    let mean = |db: &BlueprintDb| geometric_mean(bombers_against_groups(&Arc::new(db.clone())).into_iter().map(|(_, _, seconds)| seconds));
    let shared = mean(base);
    let shots = number(&table["bombs"]) as u32;
    let at = |damage: f64| {
        with_own(base, key, |weapons| {
            *weapons[0] = WeaponDef { damage: Fp::from_num(damage.round()), salvo: Some(SalvoDef { shots, ticks: number(&table["ticks"]) as u32 }), ..bomb };
        })
    };
    let each = bomb.damage.to_num::<f64>() / f64::from(shots);
    let strength = nearest_strength(1.0, false, |multiplier| mean(&armed(&at(each * multiplier), key)) / shared);
    let db = at(each * strength);
    let over = mean(&armed(&db, key)) / shared;
    (db, over)
}

/// The Breakers' Gunship's gun by its rule: the shared one's, nearer and harder.
pub fn derive_close_gunship(base: &BlueprintDb) -> BlueprintDb {
    let table = table("gunship");
    let key = text(&table["unit"]);
    let gun = base.get(base.id(key)).weapon.expect("its gun");
    with_own(base, key, |weapons| {
        let damage = (gun.damage.to_num::<f64>() * number(&table["damage_over_gun"])).round();
        *weapons[0] = WeaponDef { range: Fp::from_num(number(&table["reach"])), damage: Fp::from_num(damage), ..gun };
    })
}

/// The ships of `[own_weapons.frigate]` and `[own_weapons.submarine]`, by their tables' names.
pub const SHIPS: [&str; 2] = ["frigate", "submarine"];

/// The faction whose copy a table of `[own_weapons]` arms.
fn owner(table: &toml::Table) -> String {
    table.get("faction").map_or_else(faction, |faction| text(faction).to_string())
}

/// The Breakers' Frigate's gun and the Survey Directorate's Attack Submarine's torpedo by their
/// rules: the table's reach, reload and scatter, at its share of the gun's damage a second, the damage a
/// shot to a tenth.
pub fn derive_ship(base: &BlueprintDb, name: &str) -> BlueprintDb {
    let table = table(name);
    let key = text(&table["unit"]);
    let gun = base.get(base.id(key)).weapon.expect("its gun");
    let reload_ticks = number(&table["reload_ticks"]) as u32;
    let damage = format!("{:.1}", gun.damage.to_num::<f64>() / f64::from(gun.reload_ticks) * f64::from(reload_ticks) * number(&table["dps_over_gun"]));
    with_own_of(base, key, &owner(&table), |weapons| {
        let spread = table.get("spread").map_or(gun.spread, |spread| Fp::from_num(number(spread)));
        *weapons[0] = WeaponDef { range: Fp::from_num(number(&table["reach"])), reload_ticks, damage: damage.parse().expect("a number"), spread, ..gun };
    })
}

/// How the faction's ship, with its own weapon and its tempo, scores against as many of each other
/// faction's, the mean over the numbers of ships its table names.
pub fn ships_against_shared(db: &Arc<BlueprintDb>, name: &str) -> f64 {
    let table = table(name);
    against_shared(db, text(&table["unit"]), &owner(&table), Field::new(Ground::Water, number(&table["tier"]) as u8), &table["ships"])
}

/// The tanks of `[own_weapons.laser_tanks]`, and the tier each fights at.
pub fn laser_tanks() -> Vec<(String, u8)> {
    table("laser_tanks")["units"].as_table().expect("[own_weapons.laser_tanks] units").iter().map(|(key, of)| (key.clone(), number(&of["tier"]) as u8)).collect()
}

/// The Survey Directorate's laser tanks by their rule: the gun's reach and turret, at the table's
/// reload and share of its damage a second, the damage a shot to a tenth.
pub fn derive_laser_tanks(base: &BlueprintDb) -> BlueprintDb {
    let table = table("laser_tanks");
    table["units"].as_table().expect("[own_weapons.laser_tanks] units").iter().fold(base.clone(), |db, (key, of)| {
        let gun = base.get(base.id(key)).weapon.expect("the tank's gun");
        let reload_ticks = number(&of["reload_ticks"]) as u32;
        let damage = format!("{:.1}", gun.damage.to_num::<f64>() / f64::from(gun.reload_ticks) * f64::from(reload_ticks) * number(&of["dps_over_gun"]));
        with_own_of(&db, key, text(&table["faction"]), |weapons| {
            *weapons[0] = WeaponDef { kind: WeaponKind::Laser, projectile_speed: BEAM_SPEED, reload_ticks, damage: damage.parse().expect("a number"), ..gun };
        })
    })
}

/// How the faction's tank, with its laser and its tempo, scores against as many of each other faction's,
/// the mean over the numbers of tanks `[own_weapons.laser_tanks]` names.
pub fn laser_tanks_against_guns(db: &Arc<BlueprintDb>, key: &str, tier: u8) -> f64 {
    let table = table("laser_tanks");
    against_shared(db, key, text(&table["faction"]), Field::new(Ground::Land, tier), &table["tanks"])
}

/// How a faction's copy of a unit scores against as many of each other faction's, the mean over `sizes`.
fn against_shared(db: &Arc<BlueprintDb>, key: &str, faction: &str, field: Field, sizes: &toml::Value) -> f64 {
    let id = db.id(key);
    let owner = db.find_faction(faction).expect("its faction");
    let sizes = sizes.as_array().expect("how many a side");
    let scores: Vec<f64> = std::thread::scope(|scope| {
        let mut fights = Vec::new();
        for other in db.factions().iter().filter(|other| other.id != owner) {
            for count in sizes {
                fights.push(scope.spawn(move || {
                    let side = |faction| Side { unit: db.variant(id, faction), count: number(count) as u32, ..one(db, key) };
                    mirrored_on(db, field, &[side(owner)], &[side(other.id)], 1.0).score
                }));
            }
        }
        fights.into_iter().map(|fight| fight.join().expect("the fight ends")).collect()
    });
    scores.iter().sum::<f64>() / scores.len() as f64
}

/// The `--balance-derive own-weapons` report.
pub fn derive_own_weapons_report() {
    let base = BlueprintDb::standard();
    let gunship = derive_close_gunship(&base);
    let gun = gunship.get(gunship.id("t2_gunship")).armed_for(&faction()).weapon.expect("its gun");
    println!("t2_gunship: range = {}, damage = {}", gun.range, gun.damage);
    for name in SHIPS {
        let ships = Arc::new(derive_ship(&base, name));
        let table = table(name);
        let key = text(&table["unit"]);
        let gun = ships.get(ships.id(key)).armed_for(&owner(&table)).weapon.expect("its gun");
        println!("{key}: range = {}, reload_ticks = {}, damage = {}, spread = {}; scores {:+.3} against as many of the other factions'", gun.range, gun.reload_ticks, gun.damage, gun.spread, ships_against_shared(&ships, name));
    }
    let lasers = Arc::new(derive_laser_tanks(&base));
    for (key, tier) in laser_tanks() {
        let laser = lasers.get(lasers.id(&key)).armed_for("directorate").weapon.expect("a laser");
        println!("{key}: laser damage = {}; scores {:+.3} against as many of the other factions'", laser.damage, laser_tanks_against_guns(&lasers, &key, tier));
    }
    let faction = faction();
    let own = |db: &BlueprintDb, key: &str| db.get(db.id(key)).armed_for(&faction);
    let (cruiser, over) = derive_flak_cruiser(&base);
    let flak = own(&cruiser, "t2_cruiser").extra_weapons.into_iter().find(|weapon| weapon.kind == WeaponKind::Flak).expect("its flak");
    println!("t2_cruiser: flak range = {}, reload_ticks = {}, projectile_speed = {}, damage = {}, splash_radius = {}, spread = {}; {over:.3} of the missiles' strength on the whole", flak.range, flak.reload_ticks, flak.projectile_speed, flak.damage, flak.splash_radius, flak.spread);
    let (missiles, flak) = (cruisers_against_aircraft(&Arc::new(base.clone())), cruisers_against_aircraft(&Arc::new(armed(&cruiser, "t2_cruiser"))));
    for ((key, missiles), (_, flak)) in missiles.iter().zip(&flak) {
        println!("  against {key}: missiles {missiles:.2}, flak {flak:.2}, {:.2} times", flak / missiles);
    }
    let gun = own(&derive_quick_battleship(&base), "t3_battleship").weapon.expect("guns");
    println!("t3_battleship: reload_ticks = {}, damage = {}", gun.reload_ticks, gun.damage);
    let (bomber, over) = derive_stick_bomber(&base);
    println!("t1_bomber: damage = {} a bomb; {over:.3} of one bomb's time on the whole", own(&bomber, "t1_bomber").weapon.expect("bombs").damage);
    let (single, stick) = (bombers_against_groups(&Arc::new(base.clone())), bombers_against_groups(&Arc::new(armed(&bomber, "t1_bomber"))));
    for ((key, count, single), (_, _, stick)) in single.iter().zip(&stick) {
        println!("  {count} {key}: one bomb {single:.1} s, a stick {stick:.1} s");
    }
}
