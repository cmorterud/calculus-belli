//! The flow economy, construction, factories, reclaim, and adjacency
//! (GAME_SPECIFICATION.md §3-6). Everything here runs once per tick in `SimId` order.

use std::collections::BTreeMap;
use std::hash::Hasher;

use super::blueprints::{BlueprintId, Res, Targets, UnitClass, WeaponKind, ADJACENCY_SCALE, TICKS_PER_SECOND};
use super::commands::SimCommand;
use super::components::{PlayerId, 
    Adjacency, AntiAir, BeingCaptured, BombBay, Flight, Blueprinted, BuildTask, Builder, FinishJob, Intel, Launcher, Upgrading, MissileDefense, MissileQueue, DischargeOrder, DischargeWeapon, Paused, Shield, Turning, Turret, Veterancy, Combat, Construction, Factory, Footprint, Health, Order, OrderKind, OrderQueue, Patrol,
    Position, SimId, Team, UnitStats, Wreck, WreckKind,
};
use super::config::{
    PATROL_SEARCH_INTERVAL, PATROL_SEARCH_RADIUS_UNITS, RECLAIM_ENERGY_PER_POWER, RECLAIM_MASS_PER_POWER, ROCK_MASS_PER_RADIUS, TERRAIN_CELL_UNITS, TREE_ENERGY, TREE_MASS, TREE_RADIUS_UNITS,
};
use super::spatial::{GridEntry, Layer};
use super::world::{BuildQueueView, EconomyView, OrderStopView, PlanStep, UnitRatesView, PlanStepKind, SimWorld, UnitPlanView, UnitSpawn, UnitSpendingView, WorkLinkView};
use crate::math::fp::{cos_sin_tenths_of_degree, fp_int, wide_mul, Fp, FpWide, Vec2Fp};

mod builders;
mod checksum;
mod factories;
mod orders;
mod placing;
mod reports;
mod salvage;
mod work;

/// How long an engineer's arms take to reach out from stowed into their build pose, in ticks:
/// half a second, long enough to be seen. It starts work only once they are out, and they fold
/// back as it drives off, so it pays this again only after moving, not between jobs in reach.
pub const ENGINEER_ARM_TICKS: u8 = 5;

/// One team's resources. Everything is per tick, except for stored amounts and capacities.
#[derive(Copy, Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Economy {
    pub mass: Res,
    pub energy: Res,
    pub mass_capacity: Res,
    pub energy_capacity: Res,
    /// Storage that comes with the scenario rather than from any structure.
    pub base_mass_capacity: Res,
    pub base_energy_capacity: Res,
    /// Production from finished structures and commanders, updated when they change.
    pub mass_income: Res,
    pub energy_income: Res,
    /// This tick's mass and energy from reclaim.
    pub mass_reclaimed: Res,
    pub energy_reclaimed: Res,
    pub mass_demand: Res,
    pub energy_demand: Res,
    /// The share of demand that was met, from 0 to 1.
    pub satisfaction: Res,
    /// Mass extractors' share of `mass_income`, and the energy they need to make it, per tick.
    pub extractor_income: Res,
    pub extractor_upkeep: Res,
    /// The share of that energy paid this tick, from 0 to 1. Extractors make that share of
    /// their mass, so an energy stall slows them all alike.
    pub extractor_efficiency: Res,
    /// Everything reclaimed so far, for the economy panel. Nothing in the simulation reads it,
    /// so it is left out of the state hash.
    pub mass_reclaimed_total: Res,
    pub energy_reclaimed_total: Res,
}

impl Economy {
    pub fn hash_state(&self, hasher: &mut impl Hasher) {
        for value in [
            self.mass,
            self.energy,
            self.mass_capacity,
            self.energy_capacity,
            self.base_mass_capacity,
            self.base_energy_capacity,
            self.mass_income,
            self.energy_income,
            self.mass_reclaimed,
            self.energy_reclaimed,
            self.mass_demand,
            self.energy_demand,
            self.satisfaction,
            self.extractor_income,
            self.extractor_upkeep,
            self.extractor_efficiency,
        ] {
            hasher.write(&value.to_bits().to_le_bytes());
        }
    }

    /// The mass the extractors are not making this tick for want of energy.
    pub fn extractor_shortfall(&self) -> Res {
        self.extractor_income - self.extractor_income * self.extractor_efficiency
    }

    pub fn view(&self) -> EconomyView {
        let per_second = |value: Res| (value * TICKS_PER_SECOND).to_num::<i64>();
        EconomyView {
            mass: self.mass.to_num(),
            energy: self.energy.to_num(),
            mass_capacity: self.mass_capacity.to_num(),
            energy_capacity: self.energy_capacity.to_num(),
            mass_income: per_second(self.mass_income - self.extractor_shortfall() + self.mass_reclaimed),
            energy_income: per_second(self.energy_income + self.energy_reclaimed),
            mass_demand: per_second(self.mass_demand),
            energy_demand: per_second(self.energy_demand),
            satisfaction_permille: (self.satisfaction.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16,
            mass_reclaim: per_second(self.mass_reclaimed),
            energy_reclaim: per_second(self.energy_reclaimed),
            mass_reclaimed: self.mass_reclaimed_total.to_num(),
            energy_reclaimed: self.energy_reclaimed_total.to_num(),
        }
    }
}

/// A builder that worked on something this tick.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorkLink {
    pub builder: SimId,
    pub target: SimId,
    pub reclaim: bool,
}

/// What a unit of build power is being spent on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(super) enum WorkKind {
    Construct,
    FactoryItem,
    Repair,
    Upgrade,
    Enhance,
    Capture,
    /// A missile on a silo's missile queue.
    Missile,
}

fn fp_to_res(value: Fp) -> Res {
    Res::from_bits(i64::from(value.to_bits()) << 12)
}

pub(super) fn cell_center(cell_x: u32, cell_y: u32, size: u32) -> Vec2Fp {
    let half_cells = |cell: u32| fp_int(cell as i32 * TERRAIN_CELL_UNITS) + fp_int(size as i32 * TERRAIN_CELL_UNITS) / 2;
    Vec2Fp::new(half_cells(cell_x), half_cells(cell_y))
}

impl SimWorld {
    /// Sets both teams' starting resources, once their commanders exist.
    pub fn start_economy(&mut self, mass: i64, energy: i64) {
        self.recompute_economy();
        for economy in &mut self.economies {
            economy.mass = Res::from_num(mass).min(economy.mass_capacity);
            economy.energy = Res::from_num(energy).min(economy.energy_capacity);
        }
    }

    /// Runs one tick of the economy and everything that spends from it.
    pub fn step_production(&mut self) {
        self.work_links.clear();
        self.factory_spending.clear();
        self.work_sources.clear();
        self.work_demand.clear();
        self.upkeep_paid.clear();
        if !self.self_destructing.is_empty() {
            self.step_self_destructs();
        }
        // Before anything else: the last builder dying still takes its income with it.
        if self.economy_dirty {
            self.recompute_economy();
        }
        // With nothing that builds, makes, pays upkeep, or patrols, there is nothing to do. A side
        // down to an army with mobile shields used to stop here, so its domes never healed or came
        // back.
        let idle = self.builders.is_empty() && self.factories.is_empty() && self.silos.is_empty() && self.structures.is_empty() && self.patrols.is_empty();
        if idle && self.shields.is_empty() && self.intel.is_empty() && self.teleporting.is_empty() {
            return;
        }
        self.step_patrols();
        self.step_attack_move_reclaims();
        self.step_stations();
        self.step_factory_assists();

        for economy in &mut self.economies {
            economy.mass_reclaimed = Res::ZERO;
            economy.energy_reclaimed = Res::ZERO;
        }
        // Shields are paid for first, then intel, out of what is stored and coming in. Extractors
        // and building share the rest (below).
        let upkeep = self.step_shields();
        let upkeep = self.step_intel_upkeep(upkeep);
        let mut upkeep = if self.teleporting.is_empty() { upkeep } else { self.step_teleports(upkeep) };
        let mut power_by_target: BTreeMap<(SimId, WorkKind), Fp> = BTreeMap::new();
        for index in 0..self.builders.len() {
            let (id, entity) = self.builders[index];
            self.step_builder(id, entity, &mut power_by_target);
            self.fold_unheld_arms(entity);
        }
        for index in 0..self.upgrading.len() {
            let (id, entity) = self.upgrading[index];
            let power = self.upgrade_power(entity);
            *power_by_target.entry((id, WorkKind::Upgrade)).or_insert(Fp::ZERO) += power;
            self.work_sources.push((id, WorkKind::Upgrade, id, power));
        }
        for index in 0..self.enhancing.len() {
            let (id, entity) = self.enhancing[index];
            let power = self.upgrade_power(entity);
            *power_by_target.entry((id, WorkKind::Enhance)).or_insert(Fp::ZERO) += power;
            self.work_sources.push((id, WorkKind::Enhance, id, power));
        }
        for index in 0..self.factories.len() {
            let (id, entity) = self.factories[index];
            let has_item = self.ecs.get::<&Factory>(entity).is_ok_and(|factory| !factory.queue.is_empty());
            if has_item && self.ecs.get::<&Construction>(entity).is_err() {
                let power = self.ecs.get::<&Factory>(entity).expect("factory list only holds factories").power;
                *power_by_target.entry((id, WorkKind::FactoryItem)).or_insert(Fp::ZERO) += power;
                self.work_sources.push((id, WorkKind::FactoryItem, id, power));
            }
        }
        for index in 0..self.silos.len() {
            let (id, entity) = self.silos[index];
            let queue = self.ecs.get::<&MissileQueue>(entity).expect("silo list only holds silos");
            let (wants, power) = (queue.wants(), queue.power);
            drop(queue);
            if wants && self.ecs.get::<&Construction>(entity).is_err() {
                *power_by_target.entry((id, WorkKind::Missile)).or_insert(Fp::ZERO) += power;
                self.work_sources.push((id, WorkKind::Missile, id, power));
            }
        }

        // What is being reclaimed is not worked on meanwhile, other than by an enemy capturing it: a
        // site with helpers still on it would be built as fast as it was undone.
        if self.work_links.iter().any(|link| link.reclaim) {
            let reclaimed: Vec<SimId> = self.work_links.iter().filter(|link| link.reclaim).map(|link| link.target).collect();
            power_by_target.retain(|&(target, kind), _| kind == WorkKind::Capture || !reclaimed.contains(&target));
            self.work_links.retain(|link| link.reclaim || !reclaimed.contains(&link.target));
        }

        // Paused factories and sites take nothing, and nobody works on them meanwhile.
        let is_paused = |world: &Self, target: SimId| world.find_unit(target).is_some_and(|(_, entity)| world.ecs.get::<&Paused>(entity).is_ok());
        power_by_target.retain(|&(target, kind), _| kind == WorkKind::Repair || !is_paused(self, target));
        let mut links = std::mem::take(&mut self.work_links);
        links.retain(|link| link.reclaim || !is_paused(self, link.target));
        self.work_links = links;

        // Work out what everything costs at full speed.
        let mut items = Vec::with_capacity(power_by_target.len());
        for (&(target, kind), &power) in &power_by_target {
            if let Some(item) = self.work_item(target, kind, power) {
                self.work_demand.push((target, kind, item.mass, item.energy, power));
                items.push(item);
            }
        }
        let mut demand = vec![(Res::ZERO, Res::ZERO); self.players.len()];
        for item in &items {
            demand[item.owner.index()].0 += item.mass;
            demand[item.owner.index()].1 += item.energy;
        }

        // When demand exceeds supply, everything slows by the same share. A team is
        // limited by whichever resource is scarcer, so both are spent in step. Extractors' energy
        // slows by the same share as building: paid for first, as it used to be, a team whose
        // generators had been raided spent all its energy on its extractors, had none to build
        // generators with, and stood still for the rest of the match.
        let mut satisfaction = vec![Res::ONE; self.players.len()];
        for (team_index, economy) in self.economies.iter_mut().enumerate() {
            let (mass_demand, energy_demand) = demand[team_index];
            let share = |supply: Res, wanted: Res| {
                if wanted <= supply || wanted == Res::ZERO {
                    Res::ONE
                } else {
                    (supply / wanted).clamp(Res::ZERO, Res::ONE)
                }
            };
            let energy_supply = (economy.energy + economy.energy_income + economy.energy_reclaimed - upkeep[team_index]).max(Res::ZERO);
            let energy_share = share(energy_supply, economy.extractor_upkeep + energy_demand);
            economy.extractor_efficiency = if economy.extractor_upkeep == Res::ZERO { Res::ONE } else { energy_share };
            let extractors = economy.extractor_upkeep * economy.extractor_efficiency;
            let mass_supply = economy.mass + economy.mass_income - economy.extractor_shortfall() + economy.mass_reclaimed;
            satisfaction[team_index] = share(mass_supply, mass_demand).min(if energy_demand == Res::ZERO { Res::ONE } else { energy_share });
            economy.mass_demand = mass_demand;
            economy.energy_demand = energy_demand + upkeep[team_index] + economy.extractor_upkeep;
            upkeep[team_index] += extractors;
            economy.satisfaction = satisfaction[team_index];
        }

        let mut spent = vec![(Res::ZERO, Res::ZERO); self.players.len()];
        for item in &items {
            let team = item.owner.index();
            let share = satisfaction[team];
            // The last bit of work costs only its part: a step rounds down, so a whole number of
            // them falls a hair short, and the one more that was needed was charged in full, a tank
            // costing 40.33 materiel rather than 40.
            let wanted = item.step * share;
            let amount = self.work_left(item.kind, item.entity).map_or(wanted, |left| wanted.min(left));
            let part = if wanted > Res::ZERO { share * (amount / wanted) } else { share };
            spent[team].0 += item.mass * part;
            spent[team].1 += item.energy * part;
            if item.kind == WorkKind::FactoryItem {
                self.factory_spending.push((item.target, item.mass * part, item.energy * part));
            }
            self.apply_work(item, amount);
        }
        if !self.being_captured.is_empty() {
            self.drop_stopped_captures();
        }
        for (team_index, economy) in self.economies.iter_mut().enumerate() {
            let mass = economy.mass + economy.mass_income - economy.extractor_shortfall() + economy.mass_reclaimed - spent[team_index].0;
            let energy = economy.energy + economy.energy_income + economy.energy_reclaimed - spent[team_index].1 - upkeep[team_index];
            economy.mass = mass.clamp(Res::ZERO, economy.mass_capacity);
            economy.energy = energy.clamp(Res::ZERO, economy.energy_capacity);
        }
    }

    /// Counts down collapsed domes, and for those that are up, takes their upkeep and lets them
    /// heal. A team that cannot pay for a dome loses it, so its shields fail one by one, in
    /// `SimId` order, as its energy runs out. Paused generators and sites neither pay nor heal.
    /// Returns what each player paid this tick.
    fn step_shields(&mut self) -> Vec<Res> {
        let mut paid = vec![Res::ZERO; self.players.len()];
        let mut paid_by = Vec::new();
        for &(id, entity) in &self.shields {
            if self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                continue;
            }
            let team = self.owner_of(entity).index();
            let discount = self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| adjacency.upkeep_discount);
            let mut shield = self.ecs.get::<&mut Shield>(entity).expect("shield list only holds shields");
            if !shield.is_up() {
                shield.recharging -= 1;
                if shield.is_up() {
                    shield.health = shield.max_health;
                }
                continue;
            }
            let cost = Adjacency::less(shield.upkeep, discount);
            let economy = &self.economies[team];
            if economy.energy + economy.energy_income - paid[team] < cost {
                shield.collapse();
                continue;
            }
            paid[team] += cost;
            paid_by.push((id, cost));
            shield.health = (shield.health + shield.regen_per_tick).min(shield.max_health);
        }
        self.upkeep_paid.extend(paid_by);
        paid
    }

    /// Pays for intel, in `SimId` order, after shields: a structure's sensors, field, and
    /// jamming run while paid for, and a cloak that cannot be paid for switches off. Paused and
    /// unfinished structures neither pay nor run. Returns what each player has paid, shields included.
    fn step_intel_upkeep(&mut self, mut paid: Vec<Res>) -> Vec<Res> {
        let mut paid_by = Vec::new();
        for &(id, entity) in &self.intel {
            let blueprint = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("intel units have blueprints").0);
            let (upkeep, cloak_upkeep) = (blueprint.upkeep, self.cloak_upkeep(entity).unwrap_or(Res::ZERO));
            let effects = if self.enhanced.is_empty() { None } else { Some(self.enhancement_effects(entity)) };
            let (stealth_upkeep, jammer_upkeep) = effects.map_or((None, None), |effects| (effects.stealth_upkeep, effects.jammer.and(effects.jammer_upkeep.or(Some(Res::ZERO)))));
            let team = self.owner_of(entity).index();
            let switched_off = self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok();
            // Beside generators a gun's power costs less by as much as a shot's energy does.
            let discount = self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| if blueprint.has_powered_gun() { adjacency.weapon_energy_discount } else { adjacency.upkeep_discount });
            let mut intel = self.ecs.get::<&mut Intel>(entity).expect("intel list only holds intel units");
            // Stunned, or held in a tractor beam, everything is off, and nothing is paid for.
            if !self.disabled.is_empty() && self.disabled.binary_search_by_key(&id, |unit| unit.0).is_ok() {
                intel.running &= upkeep == Res::ZERO;
                (intel.cloaked, intel.stealthed, intel.jamming) = (false, false, false);
                continue;
            }
            let economy = &self.economies[team];
            let mut afford = |cost: Res| {
                let ok = economy.energy + economy.energy_income - paid[team] >= cost;
                if ok {
                    paid[team] += cost;
                    if cost > Res::ZERO {
                        paid_by.push((id, cost));
                    }
                }
                ok
            };
            if upkeep > Res::ZERO {
                intel.running = !switched_off && afford(Adjacency::less(upkeep, discount));
            }
            if intel.cloak_on {
                intel.cloaked = afford(cloak_upkeep);
                intel.cloak_on = intel.cloaked;
            }
            if let Some(cost) = stealth_upkeep {
                intel.stealthed = afford(cost);
            }
            if let Some(cost) = jammer_upkeep {
                intel.jamming = afford(cost);
            }
        }
        self.upkeep_paid.extend(paid_by);
        paid
    }

    /// Recalculates storage, income, and adjacency after a structure appears or disappears.
    fn recompute_economy(&mut self) {
        self.economy_dirty = false;
        for economy in &mut self.economies {
            economy.mass_capacity = economy.base_mass_capacity;
            economy.energy_capacity = economy.base_energy_capacity;
            economy.mass_income = Res::ZERO;
            economy.energy_income = Res::ZERO;
            economy.extractor_income = Res::ZERO;
            economy.extractor_upkeep = Res::ZERO;
        }
        let mut adjacency_updates = Vec::with_capacity(self.structures.len());
        let mut links = Vec::new();
        for &(id, entity) in &self.structures {
            if self.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let blueprint = self.ecs.get::<&Blueprinted>(entity).expect("structures have blueprints").0;
            let footprint = *self.ecs.get::<&Footprint>(entity).expect("structures have footprints");
            let owner = self.owner_of(entity);
            let bonus = self.adjacency_of(id, blueprint, footprint, owner, &mut links);
            adjacency_updates.push((entity, bonus));
            let unit = self.blueprints.get(blueprint);
            // An extractor makes mass for energy, and a paused one makes nothing and needs nothing.
            let extractor = unit.mass_income > Res::ZERO && unit.upkeep > Res::ZERO;
            let paused = extractor && self.ecs.get::<&Paused>(entity).is_ok();
            let economy = &mut self.economies[owner.index()];
            economy.mass_capacity += unit.mass_storage;
            economy.energy_capacity += unit.energy_storage;
            if paused {
                continue;
            }
            let mass = Adjacency::more(unit.mass_income, bonus.mass_output_bonus);
            economy.mass_income += mass;
            economy.energy_income += Adjacency::more(unit.energy_income, bonus.energy_output_bonus);
            if extractor {
                economy.extractor_income += mass;
                economy.extractor_upkeep += Adjacency::less(unit.upkeep, bonus.upkeep_discount);
            }
        }
        links.sort_unstable();
        self.adjacency_links = links;
        for (entity, bonus) in adjacency_updates {
            *self.ecs.get::<&mut Adjacency>(entity).expect("structures have adjacency") = bonus;
        }
        // Commanders and field rigs make and store resources of their own, aboard a transport too:
        // left out there, a rig's went at whatever moment the next structure went up.
        for &(_, entity) in self.builders.iter().chain(&self.carried) {
            let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
                continue;
            };
            let unit = self.blueprints.get(blueprint);
            let stats = *self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            let earns = unit.mass_income > Res::ZERO || unit.energy_income > Res::ZERO || unit.mass_storage > Res::ZERO || unit.energy_storage > Res::ZERO;
            if stats.is_structure || self.ecs.get::<&Builder>(entity).is_err() || !(earns || self.ecs.get::<&super::components::Enhancements>(entity).is_ok()) || self.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let effects = self.enhancement_effects(entity);
            let economy = &mut self.economies[stats.owner.index()];
            economy.mass_capacity += unit.mass_storage;
            economy.energy_capacity += unit.energy_storage;
            economy.mass_income += unit.mass_income + effects.mass_income;
            economy.energy_income += unit.energy_income + effects.energy_income;
        }
        for economy in &mut self.economies {
            economy.mass = economy.mass.min(economy.mass_capacity);
            economy.energy = economy.energy.min(economy.energy_capacity);
        }
    }

    /// Finds the finished, friendly structures touching a footprint's edges.
    /// Also adds to `links` each neighbor that gives this structure a bonus it uses, as (giver,
    /// receiver), for drawing.
    fn adjacency_of(&self, id: SimId, blueprint: BlueprintId, footprint: Footprint, owner: PlayerId, links: &mut Vec<(SimId, SimId)>) -> Adjacency {
        let unit = self.blueprints.get(blueprint);
        let Footprint { cell_x, cell_y, size } = footprint;
        let mut neighbors: Vec<SimId> = Vec::new();
        for offset in 0..size {
            let around = [
                (cell_x.wrapping_sub(1), cell_y + offset),
                (cell_x + size, cell_y + offset),
                (cell_x + offset, cell_y.wrapping_sub(1)),
                (cell_x + offset, cell_y + size),
            ];
            for (x, y) in around {
                let cells = self.terrain.cells_per_side() as u32;
                if x >= cells || y >= cells {
                    continue;
                }
                if let Some(&neighbor) = self.occupancy.get(&self.cell_index(x, y)) {
                    if neighbor != id && !neighbors.contains(&neighbor) {
                        neighbors.push(neighbor);
                    }
                }
            }
        }
        // Each finished neighbor of the same player gives its bonuses for this structure's size, and they add up.
        let size = unit.adjacency_size;
        let artillery = unit.weapon.is_some_and(|weapon| weapon.artillery);
        let mut adjacency = Adjacency::default();
        for neighbor in neighbors {
            let Some((_, entity)) = self.find_unit(neighbor) else {
                continue;
            };
            let same_owner = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == owner);
            if !same_owner || self.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let other = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("structures have blueprints").0);
            if let Some(giver) = other.adjacency_giver {
                let bonus = giver.bonus();
                // Only a bonus this structure has a use for counts as a link worth showing.
                let builds = unit.is_factory() || unit.build_power > Fp::ZERO;
                let upkeep = unit.upkeep > Res::ZERO || unit.shield.is_some();
                let used = (builds && (bonus.energy_active[size] != 0 || bonus.mass_active[size] != 0))
                    || (upkeep && bonus.upkeep[size] != 0)
                    || (unit.mass_income > Res::ZERO && bonus.mass_output[size] != 0)
                    || (unit.energy_income > Res::ZERO && bonus.energy_output[size] != 0)
                    || (artillery && (bonus.weapon_energy[size] != 0 || bonus.rate_of_fire[size] != 0));
                if used {
                    links.push((neighbor, id));
                }
                adjacency.energy_cost_discount += bonus.energy_active[size];
                adjacency.mass_cost_discount += bonus.mass_active[size];
                adjacency.upkeep_discount += bonus.upkeep[size];
                adjacency.mass_output_bonus += bonus.mass_output[size];
                adjacency.energy_output_bonus += bonus.energy_output[size];
                // Weapon energy and rate of fire only matter to artillery, as in the inspiration.
                if artillery {
                    adjacency.weapon_energy_discount += bonus.weapon_energy[size];
                    adjacency.reload_discount += bonus.rate_of_fire[size];
                }
            }
        }
        // A discount can never make something free.
        let most = (ADJACENCY_SCALE * 9 / 10) as i32;
        for discount in [&mut adjacency.energy_cost_discount, &mut adjacency.mass_cost_discount, &mut adjacency.upkeep_discount, &mut adjacency.weapon_energy_discount, &mut adjacency.reload_discount] {
            *discount = (*discount).min(most);
        }
        adjacency
    }

    /// The energy an extractor takes a tick to run at the `efficiency` share its team can power.
    /// Nothing for anything else, or for one that is paused.
    fn extractor_upkeep(&self, entity: hecs::Entity, efficiency: Res) -> Res {
        let Ok(blueprinted) = self.ecs.get::<&Blueprinted>(entity) else {
            return Res::ZERO;
        };
        let unit = self.blueprints.get(blueprinted.0);
        if unit.mass_income == Res::ZERO || unit.upkeep == Res::ZERO || self.ecs.get::<&Paused>(entity).is_ok() {
            return Res::ZERO;
        }
        let discount = self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| adjacency.upkeep_discount);
        Adjacency::less(unit.upkeep, discount) * efficiency
    }
}
