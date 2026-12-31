//! What the AI knows this turn: its own forces counted, and the enemies its team can see.

use super::*;

/// In an energy crisis, a builder stays on a generator bigger than the smallest only if the energy
/// coming in would finish it in this many ticks (a minute).
const CRISIS_FINISH_TICKS: u32 = 600;
/// A structure being built that costs at least this much mass is worth sending idle builders to.
const BIG_SITE_MASS: i32 = 500;

impl AiBrain {
    pub(super) fn survey(&self, world: &SimWorld) -> Forces {
        let roster = self.roster();
        let mut forces = Forces {
            headquarters_tier: world.headquarters_tier(self.team, FactoryKind::Land),
            air_headquarters_tier: world.headquarters_tier(self.team, FactoryKind::Air),
            naval_headquarters_tier: world.headquarters_tier(self.team, FactoryKind::Naval),
            ..Forces::default()
        };
        for &(id, entity) in &world.units {
            let stats = world.ecs.get::<&UnitStats>(entity).expect("units have stats");
            if stats.owner != self.player {
                continue;
            }
            // The data's unit, for a faction's copy, so that the roster knows it.
            let Ok(blueprint) = world.ecs.get::<&Blueprinted>(entity).map(|unit| world.blueprints.base(unit.0)) else {
                continue;
            };
            let position = world.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let order = *world.ecs.get::<&Order>(entity).expect("units have orders");
            let finished = world.ecs.get::<&Construction>(entity).is_err();
            let unit = world.blueprints.get(blueprint);
            let cell = cell_of(position);
            if !finished && unit.is_structure() && unit.mass < Res::from_num(BIG_SITE_MASS) && order.kind == OrderKind::Idle {
                forces.small_sites.push((id, position));
            }
            if unit.is_game_ender() {
                forces.game_enders += 1;
                forces.game_ender_site = forces.game_ender_site.or((!finished).then_some(id));
            }
            if unit.field_built {
                *forces.giants.entry(blueprint).or_default() += 1;
            }
            if !finished && unit.is_placed() && unit.mass >= Res::from_num(BIG_SITE_MASS) {
                forces.big_sites.push((id, position));
            }
            if finished && unit.factory_kind.is_some() {
                let health = world.ecs.get::<&crate::sim::components::Health>(entity).expect("units have health");
                if health.current * 3 < health.max * 2 {
                    forces.damaged_factories.push((id, position));
                }
            }
            // A giant still being raised is a site, not a unit yet.
            if !finished && unit.field_built {
                forces.giants_building += 1;
                let progress = world.ecs.get::<&Construction>(entity).map_or(Res::ZERO, |building| building.progress);
                if forces.giant_site.is_none_or(|(most, _)| progress > most) {
                    forces.giant_site = Some((progress, id));
                }
                continue;
            }
            // Ships and submarines are the fleet's, whatever their class.
            if matches!(stats.move_class, MoveClass::Naval | MoveClass::Submarine) && !unit.is_structure() {
                forces.naval_units += 1;
                if finished {
                    forces.fleet.push(id);
                }
                if order.kind == OrderKind::Idle && finished {
                    forces.idle_naval.push(id);
                }
                continue;
            }
            match unit.class {
                UnitClass::Commander | UnitClass::Engineer => {
                    if unit.class == UnitClass::Commander {
                        forces.commander = Some(id);
                    } else {
                        forces.engineers += 1;
                        forces.engineer_power += unit.build_power.to_num::<i64>();
                        forces.engineers_by_tier[usize::from(unit.tier.clamp(1, 3) - 1)] += 1;
                        forces.builder_tier = forces.builder_tier.max(unit.tier);
                    }
                    let builder = world.ecs.get::<&Builder>(entity).expect("builders have builder parts");
                    for task in &builder.tasks {
                        if let BuildTask::Repair { target } = task {
                            *forces.repairing.entry(*target).or_default() += 1;
                        }
                        if let BuildTask::Build { site: Some(target), .. } | BuildTask::Finish { target, .. } = task {
                            *forces.helping.entry(*target).or_default() += unit.build_power.to_num::<i64>();
                        }
                    }
                    let upgrading = world.ecs.get::<&crate::sim::components::Enhancing>(entity).is_ok();
                    if builder.tasks.is_empty() && order.kind == OrderKind::Idle && !upgrading {
                        forces.idle_builders.push(IdleBuilder { id, entity, position });
                    }
                    // In an energy crisis, a builder on anything but a generator is taken off it, and
                    // so is one on a big generator that the energy coming in would take more than
                    // `CRISIS_FINISH_TICKS` to finish: on Saddleback a commander stayed on a T3
                    // generator, with 2% of the energy it needed, for the last half hour of a match
                    // (2026-11-25).
                    let trickle = world.economies[self.player.index()].energy_income * Res::from_num(CRISIS_FINISH_TICKS);
                    let finishes = |blueprint: BlueprintId, site: Option<SimId>| {
                        let progress = site.and_then(|site| world.unit_entity(site)).and_then(|site| world.ecs.get::<&Construction>(site).ok().map(|building| building.progress));
                        blueprint == roster.generators[0] || world.blueprints.get(blueprint).energy * (Res::ONE - progress.unwrap_or(Res::ZERO)) <= trickle
                    };
                    let off_generators = !builder.tasks.is_empty()
                        && !builder.tasks.iter().any(|task| matches!(*task, BuildTask::Build { blueprint, site, .. } if roster.is_generator(blueprint) && finishes(blueprint, site)));
                    if off_generators && !upgrading {
                        forces.busy_builders.push(IdleBuilder { id, entity, position });
                    }
                    for task in &builder.tasks {
                        if let BuildTask::Build { blueprint, cell_x, cell_y, site: None } = *task {
                            forces.planned.extend(footprint_cells(world, blueprint, (cell_x, cell_y)));
                            forces.planned_blueprints.push(blueprint);
                        }
                    }
                }
                UnitClass::Bot | UnitClass::Artillery | UnitClass::Tank => {
                    forces.combat_units += 1;
                    let crosses = stats.move_class != MoveClass::Land;
                    forces.landbound += usize::from(!crosses);
                    if order.kind == OrderKind::AttackMove {
                        forces.attacking.push(id);
                    }
                    if order.kind == OrderKind::Idle && unit.field_built && unit.class == UnitClass::Artillery {
                        forces.idle_siege.push(id);
                    } else if order.kind == OrderKind::Idle {
                        forces.idle_combat.push(id);
                        if crosses {
                            forces.idle_crossing.push(id);
                        }
                        if unit.tier == 1 && finished && world.ecs.get::<&crate::sim::components::Boarding>(entity).is_err() {
                            forces.idle_light_combat.push((id, position));
                        }
                    }
                    // Those sent at an enemy near home count too, as they come back idle there: on
                    // Scattered Isles, Light Walkers sent at enemies near home counted as neither
                    // idle nor moving, so a squad was built for the waiting transport again and
                    // again, and forty-one stood at home (2026-11-28).
                    let defending = order.kind == OrderKind::AttackMove && position.distance_squared(&self.home) <= wide_mul(fp_int(DEFEND_RADIUS_UNITS), fp_int(DEFEND_RADIUS_UNITS));
                    if (order.kind == OrderKind::Move || defending) && unit.tier == 1 && finished && world.ecs.get::<&crate::sim::components::Boarding>(entity).is_err() {
                        forces.moving_light_combat += 1;
                    }
                }
                UnitClass::Air if blueprint == roster.light_transport => {
                    forces.aircraft += 1;
                    let (cargo, unloading) = world.ecs.get::<&crate::sim::components::Transport>(entity).map_or((0, false), |transport| (transport.cargo.len(), transport.unload.is_some()));
                    forces.transports.push(TransportInfo { id, position, cargo, unloading, idle: order.kind == OrderKind::Idle && finished });
                }
                // Factories of every kind; silos, with their missile queues, are below.
                UnitClass::Factory if unit.factory_kind.is_some() => {
                    let factory = world.ecs.get::<&Factory>(entity).expect("factories have factory parts");
                    let half = i32::from(unit.footprint) / 2;
                    let list = match unit.factory_kind {
                        Some(FactoryKind::Air) => &mut forces.air_factories,
                        Some(FactoryKind::Naval) => &mut forces.naval_factories,
                        _ => &mut forces.factories,
                    };
                    list.push(FactoryInfo {
                        id,
                        blueprint,
                        cell: ((cell.0 as i32 - half) as u32, (cell.1 as i32 - half) as u32),
                        finished,
                        queue_is_empty: factory.queue.is_empty(),
                        upgrading: factory.queue.first().is_some_and(|item| world.blueprints.get(*item).is_factory_upgrade()),
                        tier: unit.tier,
                        support: unit.support,
                    });
                }
                UnitClass::Air => {
                    forces.aircraft += 1;
                    if finished && roster.is_fighter(blueprint) {
                        forces.fighters.push(id);
                    }
                    if finished && blueprint == roster.strike_aircraft[2] {
                        forces.gunships.push(id);
                    }
                    if order.kind == OrderKind::Idle && finished {
                        if roster.is_fighter(blueprint) {
                            forces.idle_fighters.push(id);
                        } else {
                            forces.idle_strike.push(id);
                        }
                    }
                }
                // Of the silos, only the tactical missile launcher. No field rigs yet.
                UnitClass::Silo if blueprint == roster.tactical_launcher => {
                    let queue = world.ecs.get::<&MissileQueue>(entity).expect("silos have missile queues");
                    forces.tactical_launchers.push(LauncherInfo {
                        id,
                        position,
                        finished,
                        queue_is_empty: !queue.wants(),
                        stock: world.ecs.get::<&Launcher>(entity).map_or(0, |launcher| launcher.stock),
                        busy: world.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.forced_target.is_some() || combat.ground_target.is_some()),
                    });
                }
                UnitClass::Silo if blueprint == roster.strategic_launcher || blueprint == roster.strategic_defense => {
                    let queue = world.ecs.get::<&MissileQueue>(entity).expect("silos have missile queues");
                    let info = LauncherInfo {
                        id,
                        position,
                        finished,
                        queue_is_empty: !queue.wants(),
                        stock: world.ecs.get::<&Launcher>(entity).map_or(0, |launcher| launcher.stock),
                        busy: world.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.forced_target.is_some() || combat.ground_target.is_some()),
                    };
                    if blueprint == roster.strategic_launcher {
                        forces.strategic_launchers.push(info);
                    } else {
                        forces.strategic_defenses.push(info);
                    }
                }
                UnitClass::Factory | UnitClass::Silo | UnitClass::Ammo | UnitClass::FieldRig => {}
                UnitClass::Economy | UnitClass::Defense => {
                    if unit.requires_deposit {
                        forces.extractors.push(cell);
                        if finished {
                            let upgrading = world.ecs.get::<&Upgrading>(entity).is_ok();
                            let paused = world.ecs.get::<&crate::sim::components::Paused>(entity).is_ok();
                            if !paused {
                                forces.extractor_upkeep += unit.upkeep;
                            }
                            forces.extractor_sites.push(ExtractorInfo { id, position, tier: unit.tier, upgrading, paused });
                        }
                    } else if roster.is_generator(blueprint) {
                        forces.generators += 1;
                        forces.generators_building += usize::from(!finished);
                    } else if roster.anti_air.contains(&blueprint) {
                        forces.anti_air_structures += 1;
                    } else if blueprint == roster.airfield {
                        forces.airfields += 1;
                    } else if blueprint == roster.storage {
                        forces.storages += 1;
                    } else if blueprint == roster.energy_storage {
                        forces.energy_storages += 1;
                    } else if blueprint == roster.point_defense {
                        forces.point_defenses += 1;
                    } else if roster.radars.contains(&blueprint) {
                        forces.radars += 1;
                        if finished && blueprint == roster.radars[0] {
                            forces.radar_sites.push((id, world.ecs.get::<&Upgrading>(entity).is_ok()));
                        }
                    } else if blueprint == roster.shield {
                        forces.shields += 1;
                    } else if blueprint == roster.tactical_defense {
                        forces.tactical_defenses += 1;
                    }
                }
            }
        }
        // Extractors pay their upkeep before anything is built. Once raids take out the
        // generators and less comes in than they cost, a generator under way never finishes. The
        // radar, shields and other running structures with upkeep count with them: on Highland
        // (2026-11-27) both sides lost every generator at 28 minutes, and their geothermal plants
        // made a little more than the extractors cost but less than those and the T2 radar, so no
        // crisis began, and four extractor upgrades and every build crawled at a fiftieth of their
        // speed until the time ran out.
        let economy = &world.economies[self.player.index()];
        let standing_upkeep = forces.extractor_upkeep + self.running_upkeep(world);
        forces.energy_crisis = economy.energy <= economy.energy_capacity / 20 && economy.energy_income <= standing_upkeep && forces.extractor_upkeep > Res::ZERO;
        if forces.energy_crisis {
            let busy = std::mem::take(&mut forces.busy_builders);
            forces.idle_builders.extend(busy);
        }
        forces
    }

    /// The energy a tick this player's finished, running structures other than extractors pay to
    /// run: the upkeep of the radar, fabricators and the like, and shields' domes.
    fn running_upkeep(&self, world: &SimWorld) -> Res {
        world
            .units
            .iter()
            .filter(|&&(_, entity)| {
                world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == self.player && stats.is_structure)
                    && world.ecs.get::<&Construction>(entity).is_err()
                    && world.ecs.get::<&crate::sim::components::Paused>(entity).is_err()
            })
            .filter_map(|&(_, entity)| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0)))
            .filter(|unit| !unit.requires_deposit)
            .fold(Res::ZERO, |total, unit| total + unit.upkeep + unit.shield.map_or(Res::ZERO, |shield| shield.upkeep))
    }
}

/// The enemies a team can see, and the enemy structures it has seen before, which stay where
/// they were (GAME_SPECIFICATION.md §9, Remembered Structures), and nothing else: not a cloaked
/// unit, nor a submarine or seabed walker under the water, in plain sight, until deep scan or sonar
/// finds it, as a player's screen would not show it either (Cody, 2026-12-27). All the AI's knowledge
/// of enemies comes from here, but for where the enemy commander is in sudden death.
pub(super) fn visible_enemies(world: &SimWorld, team: Team) -> Vec<Sighting> {
    let known = &world.known_structures[team.index()];
    let concealed = &world.concealed[team.index()];
    let remembered = |id: SimId| known.binary_search_by_key(&id, |record| record.id).is_ok_and(|index| known[index].blueprint.is_some());
    world
        .spatial_grid
        .entries()
        .iter()
        .filter(|entry| entry.team != team && (world.visibility.is_visible(team, entry.x, entry.y) && concealed.binary_search(&entry.id).is_err() || (entry.is_structure && remembered(entry.id))))
        // A unit may have died since the grid was built.
        .filter(|entry| world.unit_entity(entry.id).is_some())
        .map(|entry| Sighting {
            id: entry.id,
            position: Vec2Fp::new(Fp::from_bits(entry.x), Fp::from_bits(entry.y)),
            is_structure: entry.is_structure,
            is_air: entry.is_air,
            is_submerged: entry.is_sub,
            is_naval: entry.is_naval || entry.is_sub || (entry.is_structure && world.unit_entity(entry.id).is_some_and(|entity| world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| world.blueprints.get(unit.0).on_water))),
        })
        .collect()
}

pub(super) fn nearest_visible_wreck(world: &SimWorld, team: Team, position: Vec2Fp, home: Vec2Fp, enemy_home: Vec2Fp) -> Option<SimId> {
    let mut best: Option<(FpWide, SimId)> = None;
    for &(id, entity) in &world.wrecks {
        let wreck = world.ecs.get::<&crate::sim::components::Wreck>(entity).ok()?;
        let (x, y) = (wreck.position.x.to_bits(), wreck.position.y.to_bits());
        let safe = wreck.position.distance_squared(&home) <= wreck.position.distance_squared(&enemy_home);
        // Trees and rocks show through fog, for the AI as for the player.
        if safe && (wreck.kind.is_scenery() || world.visibility.is_visible(team, x, y)) {
            let distance = wreck.position.distance_squared(&position);
            if best.is_none_or(|(closest, _)| distance < closest) {
                best = Some((distance, id));
            }
        }
    }
    best.map(|(_, id)| id)
}
