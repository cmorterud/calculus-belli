//! What its builders do: which structure comes next, and who helps with what.

use super::*;

/// While energy lags mass income, one more generator may be under way at once for each this
/// much mass income a second, past the first two.
const GENERATOR_INCOME_STEP: i64 = 100;
/// Mass income at which new generators are T2, and T3, when a builder can make them.
const GENERATOR_T2_INCOME: i64 = 15;
const GENERATOR_T3_INCOME: i64 = 45;
/// Mass income at which the AI builds its first air factory, without a T2 land headquarters,
/// and its second. Its air factory upgrades to T2 and T3 at these.
const AIR_FACTORY_INCOME: i64 = 15;
const SECOND_AIR_FACTORY_INCOME: i64 = 50;
/// Anti-air structures it keeps: this many, plus one for every 20 mass a second, up to the most.
const BASE_ANTI_AIR: usize = 2;
const MOST_ANTI_AIR: usize = 6;
/// Aircraft it needs before it builds an airfield.
const STAGING_AIRCRAFT: usize = 6;
/// On a map with water, mass income for its first naval factory, without a T2 land
/// headquarters, and its second; its naval factories upgrade to T2 and T3 at these.
const NAVAL_FACTORY_INCOME: i64 = 20;
const SECOND_NAVAL_FACTORY_INCOME: i64 = 60;
/// With no land route, another naval yard for each this much mass income past the second's, up
/// to this many.
const ISLAND_YARD_INCOME: i64 = 40;
const MOST_ISLAND_YARDS: i64 = 4;
/// A builder within this of a badly hurt factory of ours mends it, up to this many to a factory
/// (2026-11-25).
const REPAIR_REACH_UNITS: i32 = 2_000;
const REPAIR_BUILDERS: usize = 2;
/// A radar once the base has this many factories: early warning for little mass.
const RADAR_FACTORIES: usize = 2;
/// Mass income for the first shield generator, the first tactical missile defense, and the
/// tactical missile launcher. Each needs T2 builders.
const SHIELD_INCOME: i64 = 20;
const MOST_SHIELDS: usize = 4;
const TMD_INCOME: i64 = 20;
const MOST_TMDS: usize = 3;
const TACTICAL_LAUNCHER_INCOME: i64 = 25;
/// Energy income a second at which an AI that discharges puts up an energy storage.
const DISCHARGE_STORAGE_INCOME: i64 = 300;
/// A strategic missile costs 12,000 mass and 1.5 million energy: only a huge economy builds one.
const NUKE_MASS_INCOME: i64 = 100;
const NUKE_ENERGY_INCOME: i64 = 4_000;

/// Mass income from which Hard keeps the greater share of energy that T3 needs.
const LATE_ENERGY_INCOME: i64 = 40;
/// The energy income Hard's generators, built and coming, keep up with, for each of mass, before
/// and after. Normal's 20 with aircraft, with no count of those coming, left energy full and
/// materiel short for most of a match (2026-12-22).
const EARLY_ENERGY_SHARE: i64 = 12;
const LATE_ENERGY_SHARE: i64 = 16;

impl AiBrain {
    /// The order to help with something. Hard's builders finish the one thing and are then free;
    /// helping goes on for good at a factory or a silo, and late in a match every engineer it had
    /// stood at its missile launcher while its energy ran out (2026-12-29).
    fn help(&self, id: SimId, target: SimId) -> SimCommand {
        if self.skill.finer {
            SimCommand::Finish { units: vec![id], target }
        } else {
            SimCommand::Assist { units: vec![id], target }
        }
    }

    pub(super) fn command_builders(&mut self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let mut planned = forces.planned.clone();
        let mut new_blueprints = forces.planned_blueprints.clone();
        // In an energy crisis, one generator at a time, with every other builder helping: a
        // trickle of energy split between many sites finishes none of them.
        let mut crisis_lead: Option<SimId> = None;
        let mut repairs = forces.repairing.clone();
        let mut helping = forces.helping.clone();
        for &IdleBuilder { id, entity, position } in &forces.idle_builders {
            let is_commander = forces.commander == Some(id);
            if is_commander && self.skill.finer && (self.commander_threatened(position) || tactics::launch_heard(world, self.team)) {
                continue;
            }
            if let Some(lead) = crisis_lead {
                commands.push(self.help(id, lead));
                continue;
            }
            // With no land factory finished, one left unfinished comes before anything new: an
            // energy crisis took the commander off its only factory at 99.8%, it never went back,
            // and with nothing to make engineers, the match never ended.
            if !forces.energy_crisis && !forces.factories.iter().any(|factory| factory.finished) {
                let unfinished = forces.factories.iter().filter_map(|factory| world.unit_entity(factory.id).and_then(|entity| world.ecs.get::<&Position>(entity).ok().map(|at| (factory.id, at.0.xy()))));
                if let Some((site, _)) = unfinished.min_by_key(|(site, at)| (at.distance_squared(&position), *site)) {
                    commands.push(self.help(id, site));
                    continue;
                }
            }
            // A badly hurt factory nearby is mended before anything new is started, by two builders
            // at most: no AI ever repaired anything, and raids that each left its yards a little
            // weaker sank them all in the end (2026-11-25).
            if !forces.energy_crisis {
                let reach = fp_int(REPAIR_REACH_UNITS);
                let hurt = forces
                    .damaged_factories
                    .iter()
                    .filter(|(factory, at)| at.distance_squared(&position) <= wide_mul(reach, reach) && repairs.get(factory).copied().unwrap_or(0) < REPAIR_BUILDERS)
                    .min_by_key(|(factory, at)| (at.distance_squared(&position), *factory));
                if let Some(&(factory, _)) = hurt {
                    *repairs.entry(factory).or_default() += 1;
                    commands.push(SimCommand::Repair { units: vec![id], target: factory });
                    continue;
                }
            }
            // Most of its engineers work on the T4 unit or artillery it has begun until it is done. Left
            // to whoever had nothing else to start, a T4 unit took nine minutes, and most were still
            // sites when the match ended, no Dreadnought among those done (2026-12-31).
            if self.skill.finer && !is_commander && !forces.energy_crisis {
                let mut at_work = 0;
                let site = forces.giant_site.map(|(_, site)| site).into_iter().chain(forces.game_ender_site).find(|site| {
                    at_work += helping.get(site).copied().unwrap_or(0);
                    at_work * 100 < forces.engineer_power * tactics::T4_BUILDERS_PERCENT
                });
                if let Some(site) = site {
                    let power = world.ecs.get::<&Blueprinted>(entity).map_or(0, |unit| world.blueprints.get(unit.0).build_power.to_num::<i64>());
                    *helping.entry(site).or_default() += power;
                    commands.push(self.help(id, site));
                    continue;
                }
            }
            let plan = self.next_structure(world, forces, entity, position, is_commander, &planned, &new_blueprints);
            // Once raids are about, Hard's commander builds only at home.
            let plan = plan.filter(|&(_, cell)| !(is_commander && self.skill.finer && world.current_tick >= tactics::STAY_HOME_TICKS) || tactics::within(cell_center(cell), self.home, COMMANDER_LEASH_UNITS));
            if let Some((blueprint, cell)) = plan {
                planned.extend(footprint_cells(world, blueprint, cell));
                new_blueprints.push(blueprint);
                if blueprint == self.roster().extractor {
                    self.deposit_attempts.push((cell, world.current_tick));
                }
                if forces.energy_crisis && self.roster().is_generator(blueprint) {
                    crisis_lead = Some(id);
                }
                commands.push(SimCommand::Build {
                    units: vec![id],
                    blueprint,
                    cell_x: cell.0,
                    cell_y: cell.1,
                    queued: false,
                });
                continue;
            }
            if is_commander {
                continue;
            }
            // An extractor upgrading near home is the best thing to help with: it pays for itself.
            let upgrade = forces
                .extractor_sites
                .iter()
                .filter(|extractor| extractor.upgrading)
                .min_by_key(|extractor| (extractor.position.distance_squared(&position), extractor.id));
            // A big site first, then any other left unfinished: a builder taken off one, as in an
            // energy crisis, otherwise left it half built for good.
            let nearest = |sites: &[(SimId, Vec2Fp)]| sites.iter().min_by_key(|(site, at)| (at.distance_squared(&position), *site)).copied();
            let site = nearest(&forces.big_sites).or_else(|| nearest(&forces.small_sites));
            if let Some((site, _)) = site {
                commands.push(self.help(id, site));
            } else if let Some(wreck) = nearest_visible_wreck(world, self.team, position, self.home, self.enemy_home) {
                commands.push(SimCommand::Reclaim { units: vec![id], target: wreck });
            } else if let Some(extractor) = upgrade {
                commands.push(self.help(id, extractor.id));
            } else if let Some(factory) = forces.factories.iter().find(|factory| factory.finished && !factory.queue_is_empty) {
                commands.push(self.help(id, factory.id));
            }
        }
    }

    /// Chooses what an idle builder should start next, in priority order.
    #[allow(clippy::too_many_arguments)]
    fn next_structure(
        &self,
        world: &SimWorld,
        forces: &Forces,
        builder: hecs::Entity,
        position: Vec2Fp,
        is_commander: bool,
        planned: &[(u32, u32)],
        planned_blueprints: &[BlueprintId],
    ) -> Option<(BlueprintId, (u32, u32))> {
        let roster = self.roster();
        let economy = &world.economies[self.player.index()];
        let per_second = |value: Res| self.planned_income((value * 10).to_num::<i64>());
        let (mass_income, energy_income) = (per_second(economy.mass_income), per_second(economy.energy_income));
        let count_planned = |blueprint: BlueprintId| planned_blueprints.iter().filter(|item| **item == blueprint).count();
        // The best generator this builder can make for the income, and the factory: a support
        // factory once there is a headquarters of its tier, which costs far less.
        // With income for a bigger generator, and an engineer that can build one, small
        // builders leave generators to it, and help instead.
        let wanted_tier = (0..3).rev().find(|&tier| [0, GENERATOR_T2_INCOME, GENERATOR_T3_INCOME][tier] <= mass_income).unwrap_or(0);
        let wanted_tier = wanted_tier.min(usize::from(forces.builder_tier.max(1)) - 1);
        // With no energy at all, the cheapest generator, which the trickle can actually finish.
        let wanted_tier = if forces.energy_crisis { 0 } else { wanted_tier };
        let generator = (0..=wanted_tier).rev().map(|tier| roster.generators[tier]).find(|&blueprint| world.can_build(builder, blueprint));
        let generator_tier = generator.map_or(0, |blueprint| world.blueprints.get(blueprint).tier as usize - 1);
        // But while a shortage of energy is slowing everything down, every builder makes the best
        // generator it can: the few that could make bigger ones were busy elsewhere, and energy
        // sat flat for ten minutes while mass doubled.
        let energy_stall = economy.satisfaction < Res::ONE * 9 / 10 && economy.energy < economy.energy_capacity / 5;
        let generator = generator.filter(|_| generator_tier == wanted_tier || (energy_stall && (!self.skill.finer || forces.generators_building == 0)) || self.rich(economy) && generator_tier > 0);
        let factory = (0..2)
            .rev()
            .map(|tier| roster.support_factories[tier])
            .find(|&blueprint| world.can_build(builder, blueprint) && world.support_allowed(self.team, blueprint))
            .unwrap_or(roster.factory_t1);
        let factories_planned = count_planned(roster.factory_t1) + roster.support_factories.iter().map(|&blueprint| count_planned(blueprint)).sum::<usize>();
        let generators_planned: usize = roster.generators.iter().map(|&blueprint| count_planned(blueprint)).sum();

        let factories_total = forces.factories.len() + factories_planned;
        if factories_total == 0 {
            return self.site_near_home(world, roster.factory_t1, 1, planned).map(|cell| (roster.factory_t1, cell));
        }

        // Extractors cost upkeep, so energy limits everything early on: while it is short, every
        // idle builder makes generators, and a new extractor waits. Generators keep ahead of
        // mass income, two at a time, before each new extractor.
        let energy_is_low = economy.energy < economy.energy_capacity * 2 / 5 && economy.energy_demand > economy.energy_income;
        let generators_coming = forces.generators_building + generators_planned;
        // Aircraft cost far more energy for their mass than anything on the ground.
        let ratio = if forces.air_factories.is_empty() { 12 } else { 20 };
        let energy_lags = energy_income < mass_income * ratio && !self.energy_to_spare(economy);
        // Hard counts what the generators already on their way will make: in a shortage every idle
        // builder started one, and energy then sat full for minutes while mass ran short.
        let enough_coming = self.skill.finer && !forces.energy_crisis && {
            let made = generator.map_or(0, |generator| per_second(world.blueprints.get(generator).energy_income));
            let coming = energy_income + made * generators_coming as i64;
            generators_coming > 0 && coming * 10 >= per_second(economy.energy_demand).max(mass_income * if mass_income < LATE_ENERGY_INCOME { EARLY_ENERGY_SHARE } else { LATE_ENERGY_SHARE }) * 11
        };
        // With materiel piling up and no energy to spend it with, energy is all that is short.
        let starved = self.rich(economy) && (energy_lags || economy.energy < economy.energy_capacity / 2);
        let (energy_is_low, energy_lags) = (energy_is_low && (starved || !enough_coming), starved || energy_lags && !enough_coming);
        // A free vent near home is the cheapest energy there is.
        if energy_is_low || energy_lags {
            if let Some(cell) = self.vent_site(world, planned) {
                return Some((roster.geothermal, cell));
            }
        }
        if energy_is_low {
            return generator.and_then(|generator| self.generator_site(world, forces, generator, planned).map(|cell| (generator, cell)));
        }
        // More at once as income grows: two at a time, while mass income passed 400 a second on
        // islands with T3 extractors, left energy so far behind that naval yards and air
        // factories, which start nothing while it is short, stood idle for half the match.
        let generators_at_once = 2 + usize::try_from(mass_income / GENERATOR_INCOME_STEP).unwrap_or(0) + if starved { 3 } else { 0 };
        if let Some(generator) = generator.filter(|_| energy_lags && generators_coming < generators_at_once) {
            if let Some(cell) = self.generator_site(world, forces, generator, planned) {
                return Some((generator, cell));
            }
        }
        // Air comes once the land side has its T2 headquarters, or the income for it.
        let air_choice = || -> Option<(BlueprintId, (u32, u32))> {
            let air_factory = (0..2)
                .rev()
                .map(|tier| roster.air_support_factories[tier])
                .find(|&blueprint| world.can_build(builder, blueprint) && world.support_allowed(self.team, blueprint))
                .unwrap_or(roster.air_factory);
            let air_planned = count_planned(roster.air_factory) + roster.air_support_factories.iter().map(|&blueprint| count_planned(blueprint)).sum::<usize>();
            // With no land route to the enemy, one at once: aircraft are a way across.
            let air_wanted = if mass_income >= self.air(SECOND_AIR_FACTORY_INCOME) {
                self.skill.max_air_factories
            } else {
                usize::from(!self.land_route || forces.headquarters_tier >= 2 || mass_income >= self.air(AIR_FACTORY_INCOME)).min(self.skill.max_air_factories)
            };
            // The first needs no mass in store: it is cheap, and the AI spends all it makes. Nor
            // do any for a strategy that favours air, which would otherwise never get a second.
            let air_total = forces.air_factories.len() + air_planned;
            let affordable = air_total == 0 || self.skill.favours == Favours::Air || economy.mass > Res::from_num(150);
            if air_total < air_wanted && world.can_build(builder, air_factory) && affordable {
                if let Some(cell) = self.site_near_home(world, air_factory, 1, planned) {
                    return Some((air_factory, cell));
                }
            }
            None
        };

        // On a map with water, a naval factory once the land side has its T2 headquarters, or the income.
        let naval_choice = || -> Option<(BlueprintId, (u32, u32))> {
            let naval_factory = (0..2)
                .rev()
                .map(|tier| roster.naval_support_factories[tier])
                .find(|&blueprint| world.can_build(builder, blueprint) && world.support_allowed(self.team, blueprint))
                .unwrap_or(roster.naval_factory);
            let naval_planned = count_planned(roster.naval_factory) + roster.naval_support_factories.iter().map(|&blueprint| count_planned(blueprint)).sum::<usize>();
            // With no land route to the enemy, one at once: the fleet is the main way across. And
            // more of them as income grows, where on other maps the mass goes into land factories:
            // with two yards and two land factories it banked most of what seventy extractors
            // made, and matches ran to the time limit.
            let naval_wanted = if !self.land_route && mass_income >= self.naval(SECOND_NAVAL_FACTORY_INCOME) {
                (2 + (mass_income - self.naval(SECOND_NAVAL_FACTORY_INCOME)) / ISLAND_YARD_INCOME).min(MOST_ISLAND_YARDS) as usize
            } else if mass_income >= self.naval(SECOND_NAVAL_FACTORY_INCOME) {
                2
            } else {
                usize::from(!self.land_route || forces.headquarters_tier >= 2 || mass_income >= self.naval(NAVAL_FACTORY_INCOME))
            };
            let naval_total = forces.naval_factories.len() + naval_planned;
            let affordable = naval_total == 0 || self.skill.favours == Favours::Naval || economy.mass > Res::from_num(150);
            if naval_total < naval_wanted && world.can_build(builder, naval_factory) && affordable {
                if let Some(cell) = self.naval_site(world, naval_factory, planned) {
                    return Some((naval_factory, cell));
                }
            }
            None
        };
        // A strategy that favours air or naval factories builds them before more extractors, once
        // it makes the income it builds them at. Before any extractor, a yard stalled the Naval
        // AI's economy on islands, where a yard is wanted from the start: at five minutes it made
        // a quarter of Balanced's mass, and it lost every match there to Balanced (2026-11-25).
        match self.skill.favours {
            Favours::Air => {
                if let Some(choice) = air_choice() {
                    return Some(choice);
                }
            }
            Favours::Naval if mass_income >= self.naval(NAVAL_FACTORY_INCOME) => {
                if let Some(choice) = naval_choice() {
                    return Some(choice);
                }
            }
            _ => {}
        }
        // With no land route and mass running over, the yards and air factories its income wants
        // come before more extractors, whose income it could not spend either (2026-11-27): on
        // Scattered Isles both AIs' stores were full from the eighth minute, the yards waited
        // behind seventy deposits, and whether a second came at all turned on a submarine's cost
        // a few percent either way, one yard by the twentieth minute or four. Only from the
        // income a second yard is wanted at: the first still waits for extractors.
        if !self.land_route && mass_income >= self.naval(SECOND_NAVAL_FACTORY_INCOME) && economy.mass >= economy.mass_capacity * 9 / 10 {
            if let Some(choice) = naval_choice().or_else(air_choice) {
                return Some(choice);
            }
        }
        if let Some(cell) = self.nearest_deposit(world, forces, position, is_commander, planned) {
            return Some((roster.extractor, cell));
        }

        if let Some(choice) = self.skill.finer.then(|| self.economy_choice(world, forces, builder, planned, planned_blueprints)).flatten() {
            return Some(choice);
        }
        // Once Hard has a T4 unit and the income for T4 artillery, that comes before another unit.
        if self.skill.finer && !forces.giants.is_empty() {
            if let Some(choice) = self.builds_own_units(world).then(|| self.game_ender_choice(world, forces, builder, planned, planned_blueprints)).flatten() {
                return Some(choice);
            }
        }
        if let Some(choice) = self.builds_own_units(world).then(|| self.giant_choice(world, forces, builder, planned, planned_blueprints)).flatten() {
            return Some(choice);
        }
        if let Some(choice) = self.builds_own_units(world).then(|| self.game_ender_choice(world, forces, builder, planned, planned_blueprints)).flatten() {
            return Some(choice);
        }

        // With no land route to the enemy, a naval yard and an air factory come before a second
        // land factory: those make engineers, the home guard, and, from T2, hovercraft.
        if !self.land_route {
            if let Some(choice) = naval_choice().or_else(air_choice) {
                return Some(choice);
            }
        }
        let factories_wanted = (((1 + mass_income / 10) * self.skill.land_percent + 50) / 100).max(1) as usize;
        // Two until its headquarters is T2: before that they make only the home guard. After,
        // each new one makes hovercraft.
        let overflowing = self.skill.finer && self.rich(economy);
        let factories_wanted = factories_wanted.min(self.skill.max_factories + if overflowing { self.skill.max_factories } else { 0 }).min(if self.land_route || forces.headquarters_tier >= 2 { usize::MAX } else { 2 });
        // A second factory goes up even in a stall, so that an upgrade never stops all production.
        if factories_total < factories_wanted && (economy.mass > Res::from_num(150) || factories_total < 2) {
            if let Some(cell) = self.site_near_home(world, factory, 1, planned) {
                return Some((factory, cell));
            }
        }

        if self.skill.favours != Favours::Air {
            if let Some(choice) = air_choice() {
                return Some(choice);
            }
        }
        if self.skill.favours != Favours::Naval {
            if let Some(choice) = naval_choice() {
                return Some(choice);
            }
        }

        // Once enemy aircraft have been seen, anti-air goes up toward the enemy, the best this
        // builder can make.
        if self.air_threat(world) {
            let wanted = (BASE_ANTI_AIR + mass_income as usize / 20).min(MOST_ANTI_AIR);
            let planned_anti_air: usize = roster.anti_air.iter().map(|&blueprint| count_planned(blueprint)).sum();
            let turret = roster.anti_air.iter().rev().copied().find(|&blueprint| world.can_build(builder, blueprint));
            if let Some(turret) = turret.filter(|_| forces.anti_air_structures + planned_anti_air < wanted) {
                if let Some(cell) = self.site_towards_enemy(world, turret, planned) {
                    return Some((turret, cell));
                }
            }
        }
        if forces.aircraft >= STAGING_AIRCRAFT && forces.airfields + count_planned(roster.airfield) == 0 && world.can_build(builder, roster.airfield) {
            if let Some(cell) = self.site_near_home(world, roster.airfield, 1, planned) {
                return Some((roster.airfield, cell));
            }
        }

        // Intel and defenses. A radar warns of what comes, for little; shields, missile defense,
        // and a missile launcher come with T2 builders and the income to run them.
        if factories_total >= RADAR_FACTORIES && forces.radars + count_planned(roster.radars[0]) == 0 && world.can_build(builder, roster.radars[0]) {
            if let Some(cell) = self.site_towards_enemy(world, roster.radars[0], planned) {
                return Some((roster.radars[0], cell));
            }
        }
        if !energy_lags {
            let shields_wanted = if mass_income >= SHIELD_INCOME { (1 + (mass_income - SHIELD_INCOME) as usize / 30).min(MOST_SHIELDS) } else { 0 };
            if forces.shields + count_planned(roster.shield) < shields_wanted && world.can_build(builder, roster.shield) {
                if let Some(cell) = self.site_near_home(world, roster.shield, 1, planned) {
                    return Some((roster.shield, cell));
                }
            }
            let defenses_wanted = if mass_income >= TMD_INCOME { (1 + (mass_income - TMD_INCOME) as usize / 40).min(MOST_TMDS) } else { 0 };
            if forces.tactical_defenses + count_planned(roster.tactical_defense) < defenses_wanted && world.can_build(builder, roster.tactical_defense) {
                if let Some(cell) = self.site_towards_enemy(world, roster.tactical_defense, planned) {
                    return Some((roster.tactical_defense, cell));
                }
            }
            let launchers_wanted = usize::from(mass_income >= TACTICAL_LAUNCHER_INCOME);
            if forces.tactical_launchers.len() + count_planned(roster.tactical_launcher) < launchers_wanted && world.can_build(builder, roster.tactical_launcher) {
                if let Some(cell) = self.site_near_home(world, roster.tactical_launcher, 1, planned) {
                    return Some((roster.tactical_launcher, cell));
                }
            }
            // A strategic missile defense once the enemy has been seen with a launcher.
            if self.enemy_nuke_seen
                && forces.strategic_defenses.len() + count_planned(roster.strategic_defense) == 0
                && world.can_build(builder, roster.strategic_defense)
            {
                if let Some(cell) = self.site_near_home(world, roster.strategic_defense, 1, planned) {
                    return Some((roster.strategic_defense, cell));
                }
            }
            if self.skill.missiles
                && mass_income >= NUKE_MASS_INCOME
                && energy_income >= NUKE_ENERGY_INCOME
                && forces.strategic_launchers.len() + count_planned(roster.strategic_launcher) == 0
                && world.can_build(builder, roster.strategic_launcher)
            {
                if let Some(cell) = self.site_near_home(world, roster.strategic_launcher, 1, planned) {
                    return Some((roster.strategic_launcher, cell));
                }
            }
        }

        // Discharge needs 7,500 energy in store, more than a commander holds by itself, so an AI
        // that discharges puts up one energy storage once its income can fill it.
        if self.skill.discharge
            && energy_income >= DISCHARGE_STORAGE_INCOME
            && forces.energy_storages + count_planned(roster.energy_storage) == 0
            && world.can_build(builder, roster.energy_storage)
        {
            if let Some(cell) = self.site_near_home(world, roster.energy_storage, 1, planned) {
                return Some((roster.energy_storage, cell));
            }
        }

        if economy.mass > economy.mass_capacity * 7 / 10 {
            if forces.storages < forces.extractors.len() * 2 {
                if let Some(cell) = self.storage_site(world, forces, planned) {
                    return Some((roster.storage, cell));
                }
            }
            if forces.point_defenses + count_planned(roster.point_defense) < self.skill.max_point_defenses {
                if let Some(cell) = self.site_towards_enemy(world, roster.point_defense, planned) {
                    return Some((roster.point_defense, cell));
                }
            }
        }
        None
    }

    /// In a crisis, pauses its extractors, factories, and everything with upkeep, such as shields
    /// and radar, so that what energy there is goes into generators, and starts them again once
    /// energy is half full. Factories still making units, T3 ones above all, drew so much that
    /// new generators never finished, and a shield and a radar could take all of what little
    /// came in before anything was built.
    pub(super) fn command_energy(&self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let economy = &world.economies[self.player.index()];
        let (paused, running): (Vec<&ExtractorInfo>, Vec<&ExtractorInfo>) = forces.extractor_sites.iter().partition(|extractor| extractor.paused);
        let factories = forces.factories.iter().chain(&forces.air_factories).chain(&forces.naval_factories).filter(|factory| factory.finished).map(|factory| factory.id);
        let extractors: Vec<SimId> = forces.extractor_sites.iter().map(|extractor| extractor.id).collect();
        let upkeep = world
            .units
            .iter()
            .filter(|&&(id, entity)| {
                !extractors.contains(&id)
                    && world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == self.player)
                    && world.ecs.get::<&Construction>(entity).is_err()
                    && world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| {
                        let unit = world.blueprints.get(unit.0);
                        unit.shield.is_some() || unit.upkeep > Res::ZERO
                    })
            })
            .map(|&(id, _)| id);
        let (paused_factories, running_factories): (Vec<SimId>, Vec<SimId>) = factories
            .chain(upkeep)
            .partition(|&id| world.unit_entity(id).is_some_and(|entity| world.ecs.get::<&crate::sim::components::Paused>(entity).is_ok()));
        if forces.energy_crisis && !(running.is_empty() && running_factories.is_empty()) {
            let units = running.iter().map(|extractor| extractor.id).chain(running_factories).collect();
            commands.push(SimCommand::SetPaused { units, paused: true });
        } else if economy.energy >= economy.energy_capacity / 2 && !(paused.is_empty() && paused_factories.is_empty()) {
            let units = paused.iter().map(|extractor| extractor.id).chain(paused_factories).collect();
            commands.push(SimCommand::SetPaused { units, paused: false });
        }
    }
}
