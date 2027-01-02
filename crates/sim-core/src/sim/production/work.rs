//! Work done on one thing, whoever does it: what it costs a tick, what is left of it, and what
//! happens as it goes in and when it is finished. Captures too.

use super::*;

/// One item's cost per tick at full speed.
pub(super) struct WorkItem {
    pub(super) target: SimId,
    pub(super) entity: hecs::Entity,
    pub(super) kind: WorkKind,
    /// The player who pays for it: whose site, factory, or commander it is, or for a capture,
    /// the capturing side's first player.
    pub(super) owner: PlayerId,
    /// The share of the job finished per tick at full speed.
    pub(super) step: Res,
    pub(super) mass: Res,
    pub(super) energy: Res,
}

impl SimWorld {
    /// The build power a unit puts into its own upgrade.
    pub(super) fn upgrade_power(&self, entity: hecs::Entity) -> Fp {
        match self.ecs.get::<&Builder>(entity) {
            Ok(builder) => builder.power,
            Err(_) => self.ecs.get::<&Blueprinted>(entity).map_or(Fp::ZERO, |unit| self.blueprints.get(unit.0).build_power),
        }
    }

    /// Takes on the upgraded blueprint, at the same share of health.
    fn finish_upgrade(&mut self, id: SimId, entity: hecs::Entity, into: BlueprintId) {
        let unit = self.blueprints.get(into);
        let (power, max_health, vision) = (unit.build_power, unit.health, unit.vision);
        self.ecs.get::<&mut Blueprinted>(entity).expect("upgrades have blueprints").0 = into;
        if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
            builder.power = power;
        }
        self.ecs.get::<&mut UnitStats>(entity).expect("units have stats").vision = vision;
        let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
        let share = i64::from(health.current.to_bits()) * i64::from(max_health.to_bits()) / i64::from(health.max.to_bits().max(1));
        health.current = Fp::from_bits(share as i32);
        health.max = max_health;
        drop(health);
        self.ecs.remove_one::<Upgrading>(entity).expect("it was upgrading");
        self.upgrading.retain(|unit| unit.0 != id);
        self.economy_dirty = true;
    }

    pub(super) fn work_item(&self, target: SimId, kind: WorkKind, power: Fp) -> Option<WorkItem> {
        let (_, entity) = self.find_unit(target)?;
        let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
        let adjacency = self.ecs.get::<&Adjacency>(entity).map_or(Adjacency::default(), |adjacency| *adjacency);
        // A capture takes half the target's build time, and costs its energy, to the player whose
        // builder has worked on it from first, by id, who gets the unit too. It was the team's first
        // player, whoever's builders they were: in a team match an ally's capture took its energy
        // from the first, and gave them the unit.
        if kind == WorkKind::Capture {
            let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
            let capturer = self.work_sources.iter().filter(|source| source.0 == target && source.1 == kind).map(|source| source.2).min();
            let capturer = capturer.and_then(|builder| self.find_unit(builder)).map_or_else(|| self.first_player(team.enemy()), |(_, builder)| self.owner_of(builder));
            let step = fp_to_res(power) * 2 / (unit.build_time * TICKS_PER_SECOND);
            return Some(WorkItem { target, entity, kind, owner: capturer, step, mass: Res::ZERO, energy: unit.energy * step });
        }
        if kind == WorkKind::Enhance {
            let enhancement = self.blueprints.enhancement(self.ecs.get::<&super::super::components::Enhancing>(entity).ok()?.enhancement);
            let step = fp_to_res(power) / (enhancement.build_time * TICKS_PER_SECOND);
            return Some(WorkItem { target, entity, kind, owner: self.owner_of(entity), step, mass: enhancement.mass * step, energy: enhancement.energy * step });
        }
        let blueprint = match kind {
            WorkKind::Enhance | WorkKind::Capture => unreachable!("worked out above"),
            WorkKind::FactoryItem => {
                let factory = self.ecs.get::<&Factory>(entity).ok()?;
                *factory.queue.first()?
            }
            WorkKind::Missile => {
                let queue = self.ecs.get::<&MissileQueue>(entity).ok()?;
                if !queue.wants() {
                    return None;
                }
                queue.missile
            }
            WorkKind::Construct | WorkKind::Repair => self.ecs.get::<&Blueprinted>(entity).ok()?.0,
            WorkKind::Upgrade => self.ecs.get::<&Upgrading>(entity).ok()?.into,
        };
        let unit = self.blueprints.get(blueprint);
        // A full silo builds no more, and takes nothing, until it fires.
        if kind == WorkKind::Missile && self.silo_is_full(entity) {
            return None;
        }
        // A support factory waits, at no cost, for a headquarters of the item's tier.
        if kind == WorkKind::FactoryItem && !self.factory_may_build(entity, blueprint) {
            return None;
        }
        let step = fp_to_res(power) / (unit.build_time * TICKS_PER_SECOND);
        // What a structure builds, or upgrades to, costs less beside the right neighbors.
        let (mass_discount, energy_discount) = if matches!(kind, WorkKind::FactoryItem | WorkKind::Upgrade | WorkKind::Missile) {
            (adjacency.mass_cost_discount, adjacency.energy_cost_discount)
        } else {
            (0, 0)
        };
        let mass = Adjacency::less(unit.mass * step, mass_discount);
        let energy = Adjacency::less(unit.energy * step, energy_discount);
        Some(WorkItem { target, entity, kind, owner: self.owner_of(entity), step, mass, energy })
    }

    /// How much of a piece of work is left to do, if it has a progress bar: repairs are limited by
    /// health instead.
    pub(super) fn work_left(&self, kind: WorkKind, entity: hecs::Entity) -> Option<Res> {
        let done = match kind {
            WorkKind::FactoryItem => self.ecs.get::<&Factory>(entity).map(|factory| factory.progress).ok(),
            WorkKind::Missile => self.ecs.get::<&MissileQueue>(entity).map(|queue| queue.progress).ok(),
            WorkKind::Construct => self.ecs.get::<&Construction>(entity).map(|construction| construction.progress).ok(),
            WorkKind::Upgrade => self.ecs.get::<&Upgrading>(entity).map(|upgrading| upgrading.progress).ok(),
            WorkKind::Enhance => self.ecs.get::<&super::super::components::Enhancing>(entity).map(|enhancing| enhancing.progress).ok(),
            WorkKind::Capture => Some(self.ecs.get::<&BeingCaptured>(entity).map_or(Res::ZERO, |capture| capture.progress)),
            WorkKind::Repair => None,
        };
        done.map(|done| (Res::ONE - done).max(Res::ZERO))
    }

    pub(super) fn apply_work(&mut self, item: &WorkItem, amount: Res) {
        match item.kind {
            WorkKind::Construct => {
                let Ok(mut construction) = self.ecs.get::<&mut Construction>(item.entity) else {
                    return;
                };
                construction.progress += amount;
                let finished = construction.progress >= Res::ONE;
                drop(construction);
                self.heal(item.entity, amount);
                if finished {
                    self.ecs.remove_one::<Construction>(item.entity).expect("just checked");
                    if self.ecs.get::<&UnitStats>(item.entity).is_ok_and(|stats| !stats.is_structure) {
                        let id = *self.ecs.get::<&SimId>(item.entity).expect("units have ids");
                        self.release_field_site(id, item.entity);
                    }
                    self.ecs.get::<&mut Combat>(item.entity).expect("units have combat").enabled = true;
                    let mut health = self.ecs.get::<&mut Health>(item.entity).expect("units have health");
                    // Damage taken while under construction stays; the rest of the health is earned.
                    health.current = health.current.min(health.max);
                    drop(health);
                    self.economy_dirty = true;
                    self.tally_built(item.entity);
                    self.tell_of_game_ender(item.entity, true);
                }
            }
            WorkKind::Repair => self.heal(item.entity, amount),
            WorkKind::Capture => {
                let progress = self.ecs.get::<&BeingCaptured>(item.entity).map_or(Res::ZERO, |capture| capture.progress) + amount;
                if progress >= Res::ONE {
                    self.capture_unit(item.target, item.entity, item.owner);
                } else {
                    self.ecs.insert_one(item.entity, BeingCaptured { progress }).expect("work item checked the unit");
                    if let Err(at) = self.being_captured.binary_search_by_key(&item.target, |unit| unit.0) {
                        self.being_captured.insert(at, (item.target, item.entity));
                    }
                    self.captured_this_tick.push(item.target);
                }
            }
            WorkKind::Enhance => {
                let Ok(mut under_way) = self.ecs.get::<&mut super::super::components::Enhancing>(item.entity) else {
                    return;
                };
                under_way.progress += amount;
                let finished = under_way.progress >= Res::ONE;
                drop(under_way);
                if finished {
                    self.finish_enhancement(item.target, item.entity);
                }
            }
            WorkKind::Upgrade => {
                let Ok(mut upgrading) = self.ecs.get::<&mut Upgrading>(item.entity) else {
                    return;
                };
                upgrading.progress += amount;
                let (finished, into) = (upgrading.progress >= Res::ONE, upgrading.into);
                drop(upgrading);
                if finished {
                    self.finish_upgrade(item.target, item.entity, into);
                    self.note_discount(item.entity, self.mass_discount(item.entity));
                }
            }
            WorkKind::Missile => {
                let mut queue = self.ecs.get::<&mut MissileQueue>(item.entity).expect("work item checked the silo");
                queue.progress += amount;
                if queue.progress < Res::ONE {
                    return;
                }
                queue.progress = Res::ZERO;
                queue.ordered = queue.ordered.saturating_sub(1);
                drop(queue);
                // A silo keeps the missiles it builds, until it fires them.
                if let Ok(mut launcher) = self.ecs.get::<&mut Launcher>(item.entity) {
                    launcher.stock += 1;
                } else if let Ok(mut defense) = self.ecs.get::<&mut MissileDefense>(item.entity) {
                    defense.stock += 1;
                }
            }
            WorkKind::FactoryItem => {
                let mut factory = self.ecs.get::<&mut Factory>(item.entity).expect("work item checked the factory");
                factory.progress += amount;
                if factory.progress < Res::ONE {
                    return;
                }
                factory.progress = Res::ZERO;
                let finished = factory.queue.remove(0);
                // Repeat loops units, not upgrades, which only happen once.
                if factory.repeat && !self.blueprints.get(finished).is_factory_upgrade() {
                    factory.queue.push(finished);
                }
                let ferry = factory.ferry;
                drop(factory);
                // A factory helping another sends what it makes to that one's rally point, if it
                // has none of its own.
                let source = self.rally_source(item.entity);
                let (rally, route) = self.ecs.get::<&Factory>(source).map(|factory| (factory.rally, factory.rally_route.clone())).expect("a rally's source is a factory");
                self.finish_factory_item(item.entity, finished, rally, route, ferry);
            }
        }
    }

    /// What its neighbors take off the materiel cost of what a structure makes or upgrades to.
    pub(super) fn mass_discount(&self, entity: hecs::Entity) -> i32 {
        self.ecs.get::<&Adjacency>(entity).map_or(0, |adjacency| adjacency.mass_cost_discount)
    }

    fn heal(&mut self, entity: hecs::Entity, share: Res) {
        let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
        let gain = Fp::from_bits(((i64::from(health.max.to_bits()) * share.to_bits()) >> 24) as i32);
        health.current = health.current.saturating_add(gain).min(health.max);
    }

    /// Whether a team's builders can capture this unit: an enemy's, finished, and not a
    /// commander or field rig, which cannot be captured.
    pub(super) fn capturable(&self, entity: hecs::Entity, team: Team) -> bool {
        let theirs = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team != team);
        let finished = self.ecs.get::<&Construction>(entity).is_err();
        // Nor can an aircraft in flight be reached.
        let commander = self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| {
            let class = self.blueprints.get(unit.0).class;
            matches!(class, UnitClass::Commander | UnitClass::FieldRig | UnitClass::Air)
        });
        theirs && finished && !commander
    }

    /// A capture nobody worked on this tick starts over.
    pub(super) fn drop_stopped_captures(&mut self) {
        let worked = std::mem::take(&mut self.captured_this_tick);
        let (kept, stopped): (Vec<_>, Vec<_>) = self.being_captured.iter().partition(|unit| worked.contains(&unit.0));
        for (_, entity) in stopped {
            let _ = self.ecs.remove_one::<BeingCaptured>(entity);
        }
        self.being_captured = kept;
    }

    /// Hands a unit to the team that captured it, as it is, with nothing to do.
    fn capture_unit(&mut self, id: SimId, entity: hecs::Entity, owner: PlayerId) {
        let team = self.players[owner.index()];
        self.clear_unit_plans(&[id]);
        self.set_order(id, Order::IDLE);
        let _ = self.ecs.remove_one::<BeingCaptured>(entity);
        self.being_captured.retain(|unit| unit.0 != id);
        let _ = self.ecs.remove_one::<Paused>(entity);
        if self.ecs.remove_one::<super::super::components::SelfDestructing>(entity).is_ok() {
            self.self_destructing.retain(|unit| unit.0 != id);
        }
        if let Ok(mut factory) = self.ecs.get::<&mut Factory>(entity) {
            factory.queue.clear();
            factory.repeat = false;
            factory.progress = Res::ZERO;
            factory.rally = None;
            factory.rally_route.clear();
            factory.ferry = None;
        }
        if let Ok(mut queue) = self.ecs.get::<&mut MissileQueue>(entity) {
            (queue.ordered, queue.repeat, queue.progress) = (0, false, Res::ZERO);
        }
        {
            let mut stats = self.ecs.get::<&mut UnitStats>(entity).expect("units have stats");
            (stats.team, stats.owner) = (team, owner);
        }
        // Nor does it go on shooting at those it now fights beside, with any of its weapons.
        if let Ok(mut combat) = self.ecs.get::<&mut Combat>(entity) {
            combat.target = None;
        }
        if let Ok(mut extras) = self.ecs.get::<&mut super::super::components::ExtraWeapons>(entity) {
            extras.0.iter_mut().for_each(|weapon| weapon.target = None);
        }
        // Nobody on its new side keeps shooting at it, with any weapon, or following it to.
        let mut done = Vec::new();
        for &(other_id, other) in &self.units {
            if self.ecs.get::<&UnitStats>(other).expect("units have stats").team != team {
                continue;
            }
            if let Ok(mut combat) = self.ecs.get::<&mut Combat>(other) {
                if combat.target == Some(id) {
                    combat.target = None;
                }
                if combat.forced_target == Some(id) {
                    (combat.forced_target, combat.chasing) = (None, false);
                    done.push(other_id);
                }
            }
            if let Ok(mut extras) = self.ecs.get::<&mut super::super::components::ExtraWeapons>(other) {
                extras.0.iter_mut().filter(|weapon| weapon.target == Some(id)).for_each(|weapon| weapon.target = None);
            }
            if self.ecs.get::<&DischargeOrder>(other).is_ok_and(|order| order.target == id) {
                let _ = self.ecs.remove_one::<DischargeOrder>(other);
                done.push(other_id);
            }
        }
        done.dedup();
        for other in done {
            self.set_order(other, Order::IDLE);
        }
        self.economy_dirty = true;
    }

    fn silo_is_full(&self, entity: hecs::Entity) -> bool {
        let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity) else {
            return false;
        };
        let limit = self.blueprints.get(blueprint.0).max_stock;
        let launcher = self.ecs.get::<&Launcher>(entity).ok().map(|launcher| launcher.stock);
        let stock = launcher.or_else(|| self.ecs.get::<&MissileDefense>(entity).ok().map(|defense| defense.stock)).unwrap_or(0);
        limit > 0 && stock >= limit
    }
}
