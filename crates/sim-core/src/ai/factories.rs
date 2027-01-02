//! What its factories make, on land, in the air and at sea, and what it upgrades.

use super::*;

/// Mass income, a second, at which the AI takes each step up the tech tree.
const T2_INCOME: i64 = 8;
/// The most energy income a factory upgrade waits for, a second.
const UPGRADE_ENERGY_INCOME: i64 = 1_500;
/// The most mobile shields the AI keeps, since each costs as much energy to run as four T1
/// generators make.
const MAX_MOBILE_SHIELDS: usize = 2;
/// Mass income at which it upgrades its other T1 factories to T2.
const SECOND_T2_INCOME: i64 = 20;
/// Mass income at which it starts upgrading extractors to T3.
const EXTRACTOR_T3_INCOME: i64 = 40;
const AIR_T2_INCOME: i64 = 25;
const AIR_T3_INCOME: i64 = 60;
/// Enemy aircraft seen this recently call for anti-air.
const AIR_THREAT_TICKS: u32 = 3_000;
const NAVAL_T2_INCOME: i64 = 30;
const NAVAL_T3_INCOME: i64 = 70;
/// With no land route to the enemy, the most land units that cannot cross water it keeps, to
/// guard home: the rest of what it makes goes into ships, aircraft, and hovercraft.
const HOME_GUARD: usize = 12;
/// Mass income at which the radar upgrades to T2, which costs 150 energy a second to run.
const RADAR_T2_INCOME: i64 = 40;
/// The commander takes its T2 fabrication pack at this mass income a second, its heavier
/// cannon at the next, and its T3 suite at the last, each only while it is safe at home: it
/// stands still while an enhancement is fitted. Earlier, the suite's 21,000 energy held back
/// the climb to T3 and the navy.
const COMMANDER_T2_SUITE_INCOME: i64 = 40;
const COMMANDER_CANNON_INCOME: i64 = 60;
const COMMANDER_T3_SUITE_INCOME: i64 = 80;
/// With an air factory and this mass income a second, a light transport drops a few T1 land
/// units by an outlying enemy extractor, far from the base's defenses, then flies home for more.
const TRANSPORT_INCOME: i64 = 35;
const TRANSPORT_RETRY_TICKS: u32 = 1_500;

impl AiBrain {
    /// An income threshold for climbing the tech tree, by its strategy.
    const fn tech(&self, income: i64) -> i64 {
        income * self.skill.tech_percent / 100
    }

    pub(super) fn command_factories(&mut self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let economy = world.economies[self.player.index()];
        let mass_income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        let energy_income = self.planned_income((economy.energy_income * 10).to_num::<i64>());
        let mut upgrade_under_way = forces.factories.iter().any(|factory| factory.upgrading);
        let mut engineers = forces.engineers;
        let mut by_tier = forces.engineers_by_tier;
        // Units already being made count against the cap too, or each busy factory adds one
        // past it. One making an engineer or upgrading counts as well, which only errs small.
        let busy = |factories: &[FactoryInfo]| factories.iter().filter(|factory| factory.finished && !factory.queue_is_empty).count();
        let mut army = forces.combat_units + busy(&forces.factories);
        // With no land route to the enemy, land units that cannot cross water only guard home.
        let mut landbound = forces.landbound + busy(&forces.factories);
        let engineers_wanted = self.skill.max_engineers.min(2 + mass_income as usize / 5);
        let t3_engineers = self.skill.tier_engineers.1 + self.t4_engineers(forces, mass_income);
        let rally = self.rally_point();
        let headquarters = forces.headquarters_tier;
        // Mobile shields cost a great deal of energy to run, so there are never many, and none
        // are started while energy is short.
        let mobile_shield = self.roster().mobile_shield;
        // A faction's own, such as the Bulwark, counts as one: a dome and no gun.
        let is_dome = |id: BlueprintId| {
            let unit = world.blueprints.get(id);
            id == mobile_shield || unit.shield.is_some() && unit.weapon.is_none() && !unit.is_structure()
        };
        let mut mobile_shields = world
            .units
            .iter()
            .filter(|&&(_, entity)| {
                world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == self.player)
                    && world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| is_dome(world.blueprints.base(unit.0)))
            })
            .count();
        let shields_affordable = economy.energy >= economy.energy_capacity / 2 && energy_income >= mass_income * 12;
        // A light transport waiting at home with too few idle T1 units to take gets raiders built
        // for it: once factories had moved on to T2, a transport that came late waited forever.
        let transport_waiting = self.drop.is_none() && forces.transports.first().is_some_and(|transport| transport.idle && transport.cargo == 0);
        // Counting those still walking out of their factories: counting only the idle, each
        // factory made another while the last walked to the rally point, and on Scattered Isles a
        // second squad's worth stood at home beside the guard (2026-11-25).
        let mut drop_squad = if transport_waiting { DROP_SIZE.saturating_sub(forces.idle_light_combat.len() + forces.moving_light_combat) } else { 0 };
        if forces.idle_light_combat.len() >= FEWEST_DROPPED {
            drop_squad = 0;
        }
        for factory in forces.factories.iter().filter(|factory| factory.finished) {
            if !self.rally_set_on.contains(&factory.id) {
                self.rally_set_on.push(factory.id);
                commands.push(SimCommand::SetRally { factory: factory.id, point: rally });
            }
            if !factory.queue_is_empty {
                continue;
            }
            // Do not add to the queue during a stall, since that only spreads resources thinner.
            if economy.satisfaction < Res::ONE / 2 {
                continue;
            }
            // A support factory builds nothing above its headquarters' tier.
            let tier = if factory.support { factory.tier.min(headquarters) } else { factory.tier };
            let upgrade = world.blueprints.get(factory.blueprint).upgrades_to;
            // One upgrade at a time: the first T1 factory to T2, that one to T3, then the rest.
            // A factory upgrades only while another goes on making units: by the inspiration's
            // costs, an upgrade to T3 takes minutes, and the only factory upgrading left the AI no
            // army.
            let others_producing = self.skill.upgrade_alone || forces.factories.iter().any(|other| other.id != factory.id && other.finished && !other.upgrading);
            let upgrade_wanted = others_producing && !self.outgunned && world.current_tick >= self.skill.first_upgrade_tick && upgrade.is_some_and(|into| {
                let into = world.blueprints.get(into);
                let allowed = world.support_allowed(self.team, into.id) && (!into.support || headquarters >= into.tier);
                let income = match (into.tier, factory.tier < headquarters || factory.support) {
                    (2, false) => self.tech(T2_INCOME),
                    (2, true) => self.tech(SECOND_T2_INCOME),
                    _ => self.tech(self.skill.t3_income),
                };
                // An upgrade draws a great deal of energy, so it waits for an economy that can feed it.
                // Started into a stall, a factory upgrade drags out everything else for minutes.
                // Ten energy a second for each of mass, up to what an upgrade itself draws: a big
                // economy's mass outgrows its energy, and held its factories at T2 for good. A
                // stall from spending all the mass, with energy to spare, does not hold it back:
                // the AI spends every bit of mass it makes, so that kind of stall never ends.
                let energy_to_spare = economy.satisfaction >= Res::ONE || economy.energy >= economy.energy_capacity / 2;
                let energy_ready = energy_to_spare && (self.rich(&economy) || self.energy_to_spare(&economy) || energy_income >= (mass_income * 10).min(UPGRADE_ENERGY_INCOME));
                allowed && energy_ready && mass_income >= income
            });
            let roster = self.roster();
            let engineer_tier = usize::from(tier.clamp(1, 3)) - 1;
            let item = if engineers < engineers_wanted {
                engineers += 1;
                by_tier[engineer_tier] += 1;
                roster.engineers[engineer_tier]
            } else if tier == 2 && by_tier[1] + by_tier[2] < self.skill.tier_engineers.0 {
                by_tier[1] += 1;
                roster.engineers[1]
            } else if tier == 3 && by_tier[2] < t3_engineers {
                by_tier[2] += 1;
                roster.engineers[2]
            } else if upgrade_wanted && (!upgrade_under_way || self.rich(&economy)) {
                upgrade_under_way = true;
                upgrade.expect("just checked")
            } else {
                if army >= self.skill.most_army(world.current_tick) {
                    continue;
                }
                // A squad for a transport is made whatever the map: flying is a way across.
                let for_drop = drop_squad > 0;
                // With no land route, a factory that can makes hovercraft, which cross, and one
                // that cannot adds to the home guard until that is full, and then waits.
                let crossing = !self.land_route && !for_drop && tier >= 2;
                if !self.land_route && !for_drop && !crossing {
                    if landbound >= HOME_GUARD {
                        continue;
                    }
                    landbound += 1;
                }
                army += 1;
                self.unit_counter += 1;
                let air_threat = self.air_threat(world);
                let roster = self.roster.as_ref().expect("roster is set before use");
                // Against aircraft, every fourth unit is anti-air.
                if for_drop {
                    drop_squad -= 1;
                    roster.bot
                } else if air_threat && self.unit_counter.is_multiple_of(4) && (self.land_route || landbound < HOME_GUARD) {
                    landbound += 1;
                    let step = if tier >= 3 && self.unit_counter.is_multiple_of(8) { 2 } else { usize::from(tier >= 2) };
                    roster.mobile_anti_air[step]
                } else if crossing {
                    roster.hovercraft
                } else {
                // Its strategy's list for the tier, in turn. Mobile shields in it are kept to two.
                let mix = &roster.land_mix[usize::from(tier.clamp(1, 3)) - 1];
                self.mix_counter += 1;
                let turn = if self.skill.finer { self.mix_counter } else { self.unit_counter };
                mix[turn as usize % mix.len()]
                }
            };
            let item = if is_dome(item) {
                if mobile_shields < MAX_MOBILE_SHIELDS && shields_affordable {
                    mobile_shields += 1;
                    item
                } else if tier >= 3 {
                    self.roster().heavy_walker
                } else {
                    self.roster().tank
                }
            } else {
                item
            };
            commands.push(SimCommand::QueueUnit { factory: factory.id, blueprint: item, count: 1 });
        }
    }

    /// Naval factories upgrade with the economy, one at a time, and build the fleet.
    pub(super) fn command_naval_factories(&mut self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let economy = world.economies[self.player.index()];
        let mass_income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        let energy_income = self.planned_income((economy.energy_income * 10).to_num::<i64>());
        let mut upgrade_under_way = forces.naval_factories.iter().any(|factory| factory.upgrading);
        let headquarters = forces.naval_headquarters_tier;
        let rally = self.naval_rally(world);
        let mut fleet = forces.naval_units + forces.naval_factories.iter().filter(|factory| factory.finished && !factory.queue_is_empty).count();
        for factory in forces.naval_factories.iter().filter(|factory| factory.finished) {
            if let Some(point) = rally.filter(|_| !self.rally_set_on.contains(&factory.id)) {
                self.rally_set_on.push(factory.id);
                commands.push(SimCommand::SetRally { factory: factory.id, point });
            }
            if !factory.queue_is_empty || economy.satisfaction < Res::ONE / 2 || energy_running_short(&economy, 4) {
                continue;
            }
            let tier = if factory.support { factory.tier.min(headquarters) } else { factory.tier };
            let upgrade = world.blueprints.get(factory.blueprint).upgrades_to.filter(|&into| {
                let into = world.blueprints.get(into);
                // A fleet first: a factory that only upgrades puts nothing on the water.
                let (income, fleet) = if into.tier == 2 { (self.tech(NAVAL_T2_INCOME), 3) } else { (self.tech(NAVAL_T3_INCOME), 6) };
                // Energy for ships, twelve a second for each of mass, up to what an upgrade itself
                // draws, as land factories have it (2026-11-25): a growing economy's mass outran
                // twelve times its energy for good, and the Naval AI's yards stayed T1 all match on
                // Scattered Isles while its mass passed a thousand a second.
                let energy_to_spare = economy.satisfaction >= Res::ONE || economy.energy >= economy.energy_capacity / 2;
                let energy_ready = energy_to_spare && energy_income >= (mass_income * 12).min(UPGRADE_ENERGY_INCOME);
                world.support_allowed(self.team, into.id) && energy_ready && mass_income >= income && forces.naval_units >= fleet
            });
            let item = match upgrade.filter(|_| !upgrade_under_way) {
                Some(into) => {
                    upgrade_under_way = true;
                    into
                }
                None => {
                    if fleet >= self.skill.max_fleet {
                        continue;
                    }
                    fleet += 1;
                    self.unit_counter += 1;
                    let roster = self.roster();
                    let turn = (self.unit_counter % 6) as usize;
                    match tier {
                        1 => [roster.frigate, roster.frigate, roster.submarine][turn % 3],
                        2 => [roster.destroyer, roster.torpedo_boat, roster.cruiser, roster.destroyer, roster.frigate, roster.own_ship][turn],
                        // `[domains.forces] t3_fleet`, in this order: escorts seven-tenths of its
                        // cost, since they carry its anti-air and anti-torpedo charges, and
                        // capital ships without them are torpedo bombers' prey (2026-11-24).
                        _ => {
                            let (bs, bc, cr, de, co, mc) = (roster.battleship, roster.battlecruiser, roster.cruiser, roster.destroyer, roster.escort_corvette, roster.missile_cruiser);
                            let order = [bs, cr, de, cr, mc, cr, cr, de, cr, co, cr, bc, cr, de, cr, mc, cr, cr, de, cr, co, cr];
                            order[self.unit_counter as usize % order.len()]
                        }
                    }
                }
            };
            commands.push(SimCommand::QueueUnit { factory: factory.id, blueprint: item, count: 1 });
        }
    }

    pub(super) fn air_threat(&self, world: &SimWorld) -> bool {
        self.enemy_air_seen.is_some_and(|seen| world.current_tick.saturating_sub(seen) < AIR_THREAT_TICKS)
    }

    /// Air factories upgrade with the economy, one at a time, and make fighters and strike
    /// aircraft: mostly strike aircraft, unless enemy aircraft have been seen. Aircraft cost a
    /// great deal of energy, so none are started while energy is short.
    pub(super) fn command_air_factories(&mut self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let economy = world.economies[self.player.index()];
        let mass_income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        let energy_income = self.planned_income((economy.energy_income * 10).to_num::<i64>());
        let energy_is_low = energy_running_short(&economy, 2);
        let mut upgrade_under_way = forces.air_factories.iter().any(|factory| factory.upgrading);
        let headquarters = forces.air_headquarters_tier;
        let air_threat = self.air_threat(world);
        let guard_short = self.guard_is_short(world, forces);
        let mut aircraft = forces.aircraft + forces.air_factories.iter().filter(|factory| factory.finished && !factory.queue_is_empty).count();
        // One light transport at a time, for drops.
        let mut transport_wanted = self.skill.transports
            && forces.transports.is_empty()
            && mass_income >= TRANSPORT_INCOME
            && self.transport_ordered.is_none_or(|at| world.current_tick >= at + TRANSPORT_RETRY_TICKS);
        for factory in forces.air_factories.iter().filter(|factory| factory.finished && factory.queue_is_empty) {
            if economy.satisfaction < Res::ONE / 2 || energy_is_low {
                continue;
            }
            if transport_wanted && aircraft < self.skill.max_aircraft {
                transport_wanted = false;
                aircraft += 1;
                self.transport_ordered = Some(world.current_tick);
                commands.push(SimCommand::QueueUnit { factory: factory.id, blueprint: self.roster().light_transport, count: 1 });
                continue;
            }
            let tier = if factory.support { factory.tier.min(headquarters) } else { factory.tier };
            let upgrade = world.blueprints.get(factory.blueprint).upgrades_to.filter(|&into| {
                let into = world.blueprints.get(into);
                let income = if into.tier == 2 { self.tech(AIR_T2_INCOME) } else { self.tech(AIR_T3_INCOME) };
                // By now mass always runs short, as the AI spends all it makes, so only energy is checked.
                world.support_allowed(self.team, into.id) && (self.rich(&economy) || guard_short || energy_income >= mass_income * 20) && mass_income >= income
            });
            let item = match upgrade.filter(|_| !upgrade_under_way) {
                Some(into) => {
                    upgrade_under_way = true;
                    into
                }
                None => {
                    if aircraft >= self.skill.max_aircraft {
                        continue;
                    }
                    aircraft += 1;
                    self.air_counter += 1;
                    let roster = self.roster();
                    let fighter = if tier >= 3 { roster.air_superiority } else { roster.interceptor };
                    let strike = match tier {
                        1 => roster.strike_aircraft[0],
                        2 if self.air_counter.is_multiple_of(4) => roster.fighter_bomber,
                        _ => roster.strike_aircraft[usize::from(tier.clamp(1, 3)) - 1],
                    };
                    // A third fighters, or two thirds against enemy aircraft.
                    let fighter_turn = if air_threat { !self.air_counter.is_multiple_of(3) } else { self.air_counter.is_multiple_of(3) };
                    let usual = if fighter_turn && !(guard_short && tier >= 3) { fighter } else { strike };
                    self.expert_aircraft(world, tier).unwrap_or(usual)
                }
            };
            commands.push(SimCommand::QueueUnit { factory: factory.id, blueprint: item, count: 1 });
        }
    }

    /// Extractors near home upgrade first, a few at a time as income grows, unless energy is short.
    pub(super) fn command_upgrades(&mut self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let economy = world.economies[self.player.index()];
        let mass_income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        // Upgrades pay for themselves, so they go ahead while factories spend all the mass, but
        // not into a stall, which would slow everything.
        if self.outgunned || mass_income < self.tech(self.skill.extractor_t2_income) || economy.satisfaction < Res::ONE * 9 / 10 {
            return;
        }
        let energy_is_low = economy.energy < economy.energy_capacity * 2 / 5 && economy.energy_demand > economy.energy_income;
        if energy_is_low {
            return;
        }
        // One radar goes to T2, for its reach, once the income can carry its upkeep.
        let has_t2_radar = forces.radars > forces.radar_sites.len() || forces.radar_sites.iter().any(|&(_, upgrading)| upgrading);
        if mass_income >= RADAR_T2_INCOME && !has_t2_radar {
            if let Some(&(radar, _)) = forces.radar_sites.first() {
                commands.push(SimCommand::Upgrade { units: vec![radar] });
            }
        }
        let under_way = forces.extractor_sites.iter().filter(|extractor| extractor.upgrading).count();
        if under_way > mass_income as usize / self.skill.income_an_upgrade {
            return;
        }
        let top = if mass_income >= self.tech(EXTRACTOR_T3_INCOME) { 2 } else { 1 };
        let next = forces
            .extractor_sites
            .iter()
            .filter(|extractor| !extractor.upgrading && extractor.tier <= top)
            .min_by_key(|extractor| (extractor.tier, extractor.position.distance_squared(&self.home), extractor.id));
        if let Some(extractor) = next {
            commands.push(SimCommand::Upgrade { units: vec![extractor.id] });
        }
    }

    /// The commander's enhancements, one at a time, while it is idle at home and no enemy is near: the
    /// T2 fabrication pack, then the heavy cannon, then the T3 suite, each once the income can
    /// carry it without a stall.
    pub(super) fn command_enhancements(&self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        let Some(commander) = forces.commander else {
            return;
        };
        let Some(entity) = world.unit_entity(commander) else {
            return;
        };
        if world.ecs.get::<&crate::sim::components::Enhancing>(entity).is_ok() {
            return;
        }
        // Only when it has nothing else to do: starting one drops what it was building, and a
        // naval factory dropped that way never went up.
        let idle = forces.idle_builders.iter().any(|builder| builder.id == commander);
        let given_work = commands.iter().any(|command| matches!(command, SimCommand::Build { units, .. } | SimCommand::Finish { units, .. } | SimCommand::Assist { units, .. } | SimCommand::Reclaim { units, .. } if units.contains(&commander)));
        if !idle || given_work {
            return;
        }
        let economy = &world.economies[self.player.index()];
        let mass_income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        let energy_is_low = economy.energy < economy.energy_capacity * 2 / 5 && economy.energy_demand > economy.energy_income;
        if mass_income < COMMANDER_T2_SUITE_INCOME || economy.satisfaction < Res::ONE * 9 / 10 || energy_is_low || forces.energy_crisis {
            return;
        }
        let at = world.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
        let leash = fp_int(COMMANDER_LEASH_UNITS);
        if at.distance_squared(&self.home) > wide_mul(leash, leash) {
            return;
        }
        let danger = fp_int(DEFEND_RADIUS_UNITS);
        if sightings.iter().any(|enemy| !enemy.is_air && enemy.position.distance_squared(&at) <= wide_mul(danger, danger)) {
            return;
        }
        let roster = self.roster();
        let installed = world.ecs.get::<&crate::sim::components::Enhancements>(entity).map_or([None; 3], |slots| slots.0);
        let has = |enhancement| installed.contains(&Some(enhancement));
        let next = if !has(roster.t2_suite) && !has(roster.t3_suite) {
            Some(roster.t2_suite)
        } else if !has(roster.heavy_cannon) && mass_income >= COMMANDER_CANNON_INCOME {
            Some(roster.heavy_cannon)
        } else if has(roster.t2_suite) && mass_income >= COMMANDER_T3_SUITE_INCOME {
            Some(roster.t3_suite)
        } else {
            None
        };
        if let Some(enhancement) = next {
            commands.push(SimCommand::Enhance { units: vec![commander], enhancement });
        }
    }
}

/// Whether energy is running short: less is coming in than going out, and the store is below
/// `1 / part` of what it holds. Factories of energy-hungry units start nothing then. The store
/// alone once decided it, and the store grows with every energy storage built: an economy whose
/// income kept up with what it spent, with the store never half full, never started an aircraft.
fn energy_running_short(economy: &crate::sim::production::Economy, part: i64) -> bool {
    economy.energy_demand >= economy.energy_income && economy.energy < economy.energy_capacity / part
}
