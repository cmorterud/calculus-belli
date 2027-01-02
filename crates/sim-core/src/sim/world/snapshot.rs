//! Copying a tick's state into a `SimSnapshot`, with only what its viewer may see.

use super::*;

/// How a projectile looks to the renderer, at its position.
pub(super) fn projectile_view(id: SimId, position: &Position, projectile: &Projectile, discharged: Option<&Discharged>, missile: Option<&Missile>, beam: Option<&super::super::components::Beam>) -> ProjectileView {
    let (x, y, z) = (position.0.x.to_bits(), position.0.y.to_bits(), position.0.z.to_bits());
    let kind = match (discharged, missile) {
        _ if beam.is_some() => ProjectileKind::Beam,
        (Some(_), _) => ProjectileKind::Discharge,
        (None, Some(missile)) if missile.strategic => ProjectileKind::StrategicMissile,
        (None, Some(_)) => ProjectileKind::TacticalMissile,
        (None, None) => ProjectileKind::Shell,
    };
    // A Discharge shell's blast is worked out when it lands, by its own reach.
    let splash = discharged.map_or(projectile.splash_radius, |discharged| discharged.def.splash_radius);
    // A beam is drawn from its muzzle whenever it is seen, not only on the tick it was fired.
    let from = beam.map(|beam| [beam.from.x.to_bits(), beam.from.y.to_bits(), beam.from.z.to_bits()]);
    ProjectileView { id, team: projectile.source_team, x, y, z, kind, source: projectile.source, from, splash: splash.to_bits(), damage: projectile.damage.to_num(), faction: FactionId::GARRISON }
}

impl SimWorld {
    /// The faction of whoever fired a shot from `source`: its owner's, or once that is gone, its
    /// team's first player's.
    fn shot_faction(&self, source: SimId, team: Team) -> FactionId {
        let owner = self.find_unit(source).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.owner));
        self.faction_of(owner.unwrap_or_else(|| self.first_player(team)))
    }

    /// Which way the guns past those a `UnitView` carries point (`SimSnapshot::gun_aims`).
    fn further_gun_aims(&self, units: &[UnitView]) -> Vec<(SimId, Vec<[i32; 3]>)> {
        let many = |unit: &&UnitView| unit.blueprint != u16::MAX && self.blueprints.get(super::super::blueprints::BlueprintId(unit.blueprint)).extra_weapons.len() > unit.extra_aims.len();
        let aim = |weapon: &super::super::components::ExtraWeapon| weapon.turret.map_or([0; 3], |turret| [turret.facing.x.to_bits(), turret.facing.y.to_bits(), turret.elevation.y.to_bits()]);
        units
            .iter()
            .filter(many)
            .filter_map(|unit| {
                let extras = self.ecs.get::<&super::super::components::ExtraWeapons>(self.unit_entity(unit.id)?).ok()?;
                Some((unit.id, extras.0.iter().skip(unit.extra_aims.len()).map(aim).collect()))
            })
            .collect()
    }

    /// Copies everything, with no fog of war. For the stress-test scenarios.
    pub fn snapshot(&self) -> SimSnapshot {
        self.snapshot_for(None)
    }

    /// Copies the state the renderer needs, limited to what `viewer` can see.
    /// Rendering never touches `SimWorld` directly. A team's view is its first player's, the one
    /// a person plays against the AI.
    pub fn snapshot_for(&self, viewer: Option<Team>) -> SimSnapshot {
        self.snapshot_seen_by(viewer, viewer.map(|team| self.first_player(team)))
    }

    /// What one player sees, wherever they sit on their team, as online: their team's sight,
    /// their own economy and idle units, and their team mates' units as allies'.
    pub fn snapshot_for_player(&self, player: PlayerId) -> SimSnapshot {
        self.snapshot_seen_by(Some(self.players[player.index()]), Some(player))
    }

    fn snapshot_seen_by(&self, viewer: Option<Team>, player: Option<PlayerId>) -> SimSnapshot {
        let seen = |team: Team, x: i32, y: i32| match viewer {
            Some(viewer) if self.config.fog_of_war && team != viewer => self.visibility.is_visible(viewer, x, y),
            _ => true,
        };
        // Builders spending power, which shows on them while it lasts.
        let mut builders: Vec<SimId> = self
            .work_links
            .iter()
            .filter(|link| link.reclaim || self.find_unit(link.builder).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| self.economies[stats.owner.index()].satisfaction > Res::ZERO)).unwrap_or(false))
            .map(|link| link.builder)
            .collect();
        builders.sort_unstable();
        let mut unit_query = self.ecs.query::<(&Position, &UnitStats, &Health, Option<&Blueprinted>, Option<&Construction>, Option<&Turning>, Option<&Turret>, Option<&Factory>, Option<&Paused>, Option<&super::super::components::ExtraWeapons>, Option<&super::super::components::MissileQueue>)>();
        let unit_view = unit_query.view();
        // Each player's units in the snapshot, and what the mobile ones cost.
        let mut tallies = vec![(0_u32, 0_i64); self.players.len()];
        let units: Vec<UnitView> = self
            .units
            .iter()
            .filter_map(|&(id, entity)| {
                let (position, stats, health, blueprint, construction, turning, turret, factory, paused, extras, missiles) = unit_view.get(entity).expect("unit list only holds live units");
                let powered = self.economies[stats.owner.index()].satisfaction > Res::ZERO;
                let producing = (factory.is_some_and(|factory| !factory.queue.is_empty()) || missiles.is_some_and(super::super::components::MissileQueue::wants)) && paused.is_none() && powered;
                let (x, y, z) = (position.0.x.to_bits(), position.0.y.to_bits(), position.0.z.to_bits());
                let cloaked_away = viewer.is_some_and(|viewer| self.concealed[viewer.index()].binary_search(&id).is_ok());
                let shown = seen(stats.team, x, y) && !cloaked_away;
                if let (true, Some(tally)) = (shown && blueprint.is_some(), tallies.get_mut(stats.owner.index())) {
                    tally.0 += 1;
                    if !stats.is_structure {
                        tally.1 += blueprint.map_or(0, |blueprint| self.blueprints.get(blueprint.0).mass.to_num::<i64>());
                    }
                }
                shown.then(|| UnitView {
                    id,
                    team: stats.team,
                    ally: stats.owner != player.filter(|_| viewer == Some(stats.team)).unwrap_or_else(|| self.first_player(stats.team)),
                    owner: Some(stats.owner),
                    x,
                    y,
                    z,
                    radius: stats.radius.to_bits(),
                    // A faction's copy shows as the unit it was made from: the screen draws and
                    // describes units by the data's own (`BlueprintDb::iter`).
                    blueprint: blueprint.map_or(u16::MAX, |blueprint| self.blueprints.base(blueprint.0).0),
                    // Drawn as its owner's faction, including units every faction shares, such as
                    // commanders and engineers, and units placed before the faction was chosen.
                    faction: self.faction_of(stats.owner),
                    health_permille: permille(i64::from(health.current.to_bits()), i64::from(health.max.to_bits())),
                    built_permille: construction.map_or(1000, |construction| {
                        (construction.progress.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16
                    }),
                    is_structure: stats.is_structure,
                    facing: turning.map_or([0, 0], |turning| [turning.facing.x.to_bits(), turning.facing.y.to_bits()]),
                    aim: turret.map_or([0, 0], |turret| [turret.facing.x.to_bits(), turret.facing.y.to_bits()]),
                    extra_aims: std::array::from_fn(|index| {
                        let turret = extras.and_then(|extras| extras.0.get(index)).and_then(|weapon| weapon.turret);
                        turret.map_or([0, 0], |turret| [turret.facing.x.to_bits(), turret.facing.y.to_bits()])
                    }),
                    pitches: std::array::from_fn(|index| {
                        let turret = if index == 0 { turret.copied() } else { extras.and_then(|extras| extras.0.get(index - 1)).and_then(|weapon| weapon.turret) };
                        turret.map_or(0, |turret| turret.elevation.y.to_bits())
                    }),
                    working: producing || builders.binary_search(&id).is_ok(),
                    assembling: factory.and_then(|factory| {
                        let item = *factory.queue.first()?;
                        // Upgrades and missiles are not built in the bay.
                        let made = self.blueprints.get(item);
                        let (x, y) = self.bay_heading_of(entity, item, position.0.xy(), self.rally_of(entity));
                        let heading = match (x, y) {
                            (1, _) => 0,
                            (_, 1) => 1,
                            (-1, _) => 2,
                            _ => 3,
                        };
                        (!made.is_factory_upgrade() && made.class != UnitClass::Ammo)
                            .then(|| (item.0, (factory.progress.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16, heading))
                    }),
                    upgrade: {
                        let share = |progress: Res| (progress.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16;
                        let from_queue = factory.and_then(|factory| {
                            let item = *factory.queue.first()?;
                            self.blueprints.get(item).is_factory_upgrade().then(|| (item.0, share(factory.progress)))
                        });
                        from_queue.or_else(|| self.ecs.get::<&Upgrading>(entity).ok().map(|upgrading| (upgrading.into.0, share(upgrading.progress))))
                    },
                    remembered: false,
                })
            })
            .collect();
        // The enemy structures the viewer has found and identified, out of its sight now, as it
        // last saw them. Those only on radar are contacts.
        let mut units = units;
        if let Some(viewer) = viewer.filter(|_| self.config.fog_of_war) {
            let shown: Vec<SimId> = units.iter().map(|unit| unit.id).collect();
            for record in &self.known_structures[viewer.index()] {
                let Some(blueprint) = record.blueprint else {
                    continue;
                };
                if shown.binary_search(&record.id).is_ok() {
                    continue;
                }
                units.push(UnitView {
                    id: record.id,
                    team: viewer.enemy(),
                    ally: false,
                    owner: None,
                    x: record.x,
                    y: record.y,
                    z: record.z,
                    radius: record.radius,
                    blueprint,
                    faction: FactionId::GARRISON,
                    health_permille: record.health_permille,
                    built_permille: record.built_permille,
                    is_structure: true,
                    facing: record.facing,
                    aim: record.aim,
                    extra_aims: [[0, 0]; 3],
                    pitches: [0; 4],
                    working: false,
                    assembling: None,
                    upgrade: None,
                    remembered: true,
                });
            }
            units.sort_by_key(|unit| unit.id);
        }
        // Where its kind alone does not say what reaches a unit. Remembered structures are neither.
        let sunk = units.iter().map(|unit| unit.id).filter(|&id| self.sunk(id)).collect();
        let grounded = units
            .iter()
            .map(|unit| unit.id)
            .filter(|&id| self.find_unit(id).is_some_and(|(_, entity)| self.ecs.get::<&Flight>(entity).is_ok_and(|flight| !flight.airborne())))
            .collect();
        let mut projectile_query = self.ecs.query::<(&Position, &Projectile, Option<&Discharged>, Option<&Missile>, Option<&super::super::components::Beam>)>();
        let projectile_view = projectile_query.view();
        let mut strategic_launches = Vec::new();
        let projectiles = self
            .projectiles
            .iter()
            .filter_map(|&(id, entity)| {
                let (position, projectile, discharged, missile, beam) = projectile_view.get(entity).expect("projectile list only holds live projectiles");
                let mut view = self::projectile_view(id, position, projectile, discharged, missile, beam);
                // Ids only grow, so this tick's launches are in id order.
                if view.from.is_none() {
                    view.from = self.launched.binary_search_by_key(&id, |launch| launch.0).ok().map(|index| self.launched[index].1);
                }
                // A strategic launch is heard by everyone, seen or not.
                if view.kind == ProjectileKind::StrategicMissile && self.launched.binary_search_by_key(&id, |launch| launch.0).is_ok() {
                    strategic_launches.push(projectile.source_team);
                }
                seen(projectile.source_team, view.x, view.y).then_some(view)
            })
            .collect::<Vec<_>>();
        // Strategic interceptors in flight, drawn as missiles.
        let mut projectiles = projectiles;
        if !self.interceptors.is_empty() {
            projectiles.extend(self.interceptors.iter().map(|interceptor| interceptor.view(self.current_tick)).filter(|view| seen(view.team, view.x, view.y)));
            projectiles.sort_by_key(|view| view.id);
        }
        for view in &mut projectiles {
            view.faction = self.shot_faction(view.source, view.team);
        }
        let detonations = self
            .landed
            .iter()
            .filter(|view| view.kind == ProjectileKind::StrategicMissile)
            .map(|view| Detonation { kind: DetonationKind::StrategicMissile, x: view.x, y: view.y, faction: self.shot_faction(view.source, view.team) })
            .chain(self.commander_blasts.iter().map(|&([x, y], faction)| Detonation { kind: DetonationKind::Commander, x, y, faction }))
            .collect();
        let landed = self.landed.iter().filter(|view| seen(view.team, view.x, view.y)).map(|view| ProjectileView { faction: self.shot_faction(view.source, view.team), ..*view }).collect();
        let shield_impacts = self.shield_impacts.iter().filter(|view| seen(view.team, view.point[0], view.point[1])).copied().collect();
        let blasts = self.blasts.iter().filter(|view| seen(view.team, view.x, view.y)).copied().collect();
        let wrecks = self
            .wrecks
            .iter()
            .filter_map(|&(id, entity)| {
                let wreck = self.ecs.get::<&Wreck>(entity).expect("wreck list only holds live wrecks");
                let (x, y) = (wreck.position.x.to_bits(), wreck.position.y.to_bits());
                // Wrecks belong to no one, so use the viewer's own sight for both cases. Trees and
                // rocks are part of the map, and show through fog like the terrain.
                let visible = wreck.kind.is_scenery() || viewer.is_none_or(|viewer| !self.config.fog_of_war || self.visibility.is_visible(viewer, x, y));
                visible.then(|| WreckView {
                    id,
                    x,
                    y,
                    z: self.wreck_height(entity, &wreck).to_bits(),
                    radius: wreck.radius.to_bits(),
                    mass: wreck.mass.to_num::<i32>(),
                    energy: wreck.energy.to_num::<i32>(),
                    kind: wreck.kind,
                    motion: match self.ecs.get::<&Settling>(entity).map(|settling| settling.wet) {
                        Ok(true) => WreckMotion::Sinking,
                        Ok(false) => WreckMotion::Falling,
                        Err(_) => WreckMotion::Still,
                    },
                })
            })
            .collect();
        let shields = self
            .shields
            .iter()
            .filter_map(|&(id, entity)| {
                let shield = self.ecs.get::<&Shield>(entity).ok()?;
                let base = self.ecs.get::<&Position>(entity).ok()?.0.xy();
                let stats = *self.ecs.get::<&UnitStats>(entity).ok()?;
                let team = stats.team;
                // Drawn where it stands: a ship's on the water, as `standing_domes` has it.
                let floor = if stats.move_class == MoveClass::Naval { self.terrain.height_at(base).max(self.terrain.water_level()) } else { self.terrain.height_at(base) };
                let (x, y) = (base.x.to_bits(), base.y.to_bits());
                if !seen(team, x, y) {
                    return None;
                }
                let switched_on = self.ecs.get::<&Construction>(entity).is_err() && self.ecs.get::<&Paused>(entity).is_err();
                Some(ShieldView {
                    id,
                    team,
                    center: [x, y, floor.to_bits()],
                    radius: shield.radius.to_bits(),
                    height: shield.height.to_bits(),
                    health_permille: permille(i64::from(shield.health.to_bits()), i64::from(shield.max_health.to_bits())),
                    up: switched_on && shield.is_up() && !self.is_disabled(id),
                    recharging: shield.recharging,
                })
            })
            .collect();
        let interceptions = self.interceptions.iter().copied().filter(|[from, to]| viewer.is_none_or(|viewer| seen(viewer.enemy(), from[0], from[1]) || seen(viewer.enemy(), to[0], to[1]))).collect();
        let decoys = self.decoys.iter().copied().filter(|(at, _)| viewer.is_none_or(|viewer| seen(viewer.enemy(), at[0], at[1]))).collect();
        let cargo = self
            .transports
            .iter()
            .filter(|&&(_, entity)| viewer.is_none_or(|viewer| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == viewer)))
            .map(|&(id, entity)| (id, self.cargo_counts(entity)))
            .collect();
        let adjacency = self
            .adjacency_links
            .iter()
            .filter_map(|&(giver, receiver)| {
                let (_, giver_entity) = self.find_unit(giver)?;
                let (_, receiver_entity) = self.find_unit(receiver)?;
                let team = self.ecs.get::<&UnitStats>(giver_entity).ok()?.team;
                if viewer.is_some_and(|viewer| viewer != team) {
                    return None;
                }
                let at = |entity: hecs::Entity| self.ecs.get::<&Position>(entity).ok().map(|position| {
                    let ground = self.terrain.height_at(position.0.xy());
                    [position.0.x.to_bits(), position.0.y.to_bits(), ground.to_bits()]
                });
                Some((at(giver_entity)?, at(receiver_entity)?))
            })
            .collect();
        let stocks = viewer.map_or_else(Vec::new, |viewer| {
            self.silos
                .iter()
                .filter(|&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == viewer))
                .filter_map(|&(id, entity)| {
                    let launcher = self.ecs.get::<&Launcher>(entity).ok().map(|launcher| launcher.stock);
                    let defense = self.ecs.get::<&MissileDefense>(entity).ok().map(|defense| defense.stock);
                    launcher.or(defense).map(|stock| (id, stock))
                })
                .collect()
        });
        let upgrades = viewer.map_or_else(Vec::new, |viewer| {
            self.upgrading
                .iter()
                .filter(|&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == viewer))
                .filter_map(|&(id, entity)| {
                    let progress = self.ecs.get::<&Upgrading>(entity).ok()?.progress;
                    Some((id, (progress.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16))
                })
                .collect()
        });
        let own = |list: &[(SimId, hecs::Entity)]| -> Vec<(SimId, hecs::Entity)> {
            viewer.map_or_else(Vec::new, |viewer| {
                list.iter().copied().filter(|&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == viewer)).collect()
            })
        };
        let permille = |done: i64, of: i64| (done * 1000 / of.max(1)).clamp(0, 1000) as u16;
        let enhancements = own(&self.enhanced)
            .into_iter()
            .filter_map(|(id, entity)| {
                let installed = *self.ecs.get::<&super::super::components::Enhancements>(entity).ok()?;
                Some((id, installed.0.map(|slot| slot.map_or(u16::MAX, |enhancement| enhancement.0))))
            })
            .collect();
        let enhancing = own(&self.enhancing)
            .into_iter()
            .filter_map(|(id, entity)| {
                let under_way = *self.ecs.get::<&super::super::components::Enhancing>(entity).ok()?;
                Some((id, under_way.enhancement.0, permille(under_way.progress.to_bits(), Res::ONE.to_bits())))
            })
            .collect();
        let teleports = own(&self.teleporting)
            .into_iter()
            .filter_map(|(id, entity)| {
                let charge = *self.ecs.get::<&super::super::components::Teleporting>(entity).ok()?;
                let done = i64::from(charge.total_ticks - charge.ticks_left);
                Some((id, [charge.destination.x.to_bits(), charge.destination.y.to_bits()], permille(done, i64::from(charge.total_ticks))))
            })
            .collect();
        let self_destructs = own(&self.self_destructing)
            .into_iter()
            .filter_map(|(id, entity)| Some((id, self.ecs.get::<&super::super::components::SelfDestructing>(entity).ok()?.ticks_left)))
            .collect();
        let contacts = match viewer {
            Some(viewer) if self.config.fog_of_war => self.contacts_for(viewer),
            _ => Vec::new(),
        };
        let blips = contacts.iter().map(|contact| [contact.x, contact.y, contact.z]).collect();
        let own_intel = |viewer: Team| self.intel.iter().filter(move |&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == viewer));
        let sensor_ranges = viewer.map_or_else(Vec::new, |viewer| {
            own_intel(viewer)
                .filter(|&&(id, entity)| self.ecs.get::<&Intel>(entity).is_ok_and(|intel| intel.running) && self.ecs.get::<&Construction>(entity).is_err() && !self.is_disabled(id))
                .filter_map(|&(_, entity)| {
                    let (radar, deep_scan) = self.sensor_ranges(entity);
                    let at = self.ecs.get::<&Position>(entity).ok()?.0;
                    (radar > Fp::ZERO || deep_scan > Fp::ZERO).then(|| SensorRangeView { center: [at.x.to_bits(), at.y.to_bits()], radar: radar.to_bits(), deep_scan: deep_scan.to_bits() })
                })
                .collect()
        });
        let cloaks = viewer.map_or_else(Vec::new, |viewer| {
            own_intel(viewer)
                .filter_map(|&(id, entity)| {
                    let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
                    let intel = *self.ecs.get::<&Intel>(entity).ok()?;
                    (unit.cloak_upkeep.is_some() || self.cloak_upkeep(entity).is_some()).then_some((id, intel.cloak_on, intel.cloaked))
                })
                .collect()
        });
        let unpowered = viewer.map_or_else(Vec::new, |viewer| {
            own_intel(viewer)
                .filter(|&&(_, entity)| {
                    let has_upkeep = self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).upkeep > Res::ZERO);
                    has_upkeep
                        && self.ecs.get::<&Intel>(entity).is_ok_and(|intel| !intel.running)
                        && self.ecs.get::<&Construction>(entity).is_err()
                        && self.ecs.get::<&Paused>(entity).is_err()
                })
                .map(|&(id, _)| id)
                .collect()
        });
        let factories = viewer.map_or_else(Vec::new, |viewer| {
            self.factories
                .iter()
                .filter_map(|&(id, entity)| {
                    let stats = self.ecs.get::<&UnitStats>(entity).expect("factories have stats");
                    if stats.team != viewer {
                        return None;
                    }
                    let factory = self.ecs.get::<&Factory>(entity).expect("factory list only holds factories");
                    let place = |point: Vec2Fp| [point.x.to_bits(), point.y.to_bits(), self.terrain.height_at(point).to_bits()];
                    Some(FactoryView {
                        id,
                        queue: factory.queue.iter().map(|blueprint| blueprint.0).collect(),
                        repeat: factory.repeat,
                        progress_permille: (factory.progress.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16,
                        rally: factory.rally.map(place),
                        rally_route: factory.rally_route.iter().map(|stop| (stop.kind, place(stop.point))).collect(),
                        assisting: factory.assisting,
                        rally_from: Some(self.rally_source(entity)).filter(|&source| source != entity).and_then(|source| self.ecs.get::<&SimId>(source).ok().map(|id| *id)),
                    })
                })
                .collect()
        });
        let missile_queues = viewer.map_or_else(Vec::new, |viewer| {
            self.silos
                .iter()
                .filter(|&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == viewer))
                .map(|&(id, entity)| {
                    let queue = self.ecs.get::<&super::super::components::MissileQueue>(entity).expect("silo list only holds silos");
                    MissileQueueView {
                        id,
                        missile: queue.missile.0,
                        ordered: queue.ordered,
                        repeat: queue.repeat,
                        progress_permille: (queue.progress.to_bits() * 1000 / Res::ONE.to_bits()).clamp(0, 1000) as u16,
                    }
                })
                .collect()
        });
        let plans = viewer.map_or_else(Vec::new, |viewer| self.plans_for(viewer));
        let work_links = self.work_link_views(seen);
        let build_queues = viewer.map_or_else(Vec::new, |viewer| self.build_queues_for(viewer));
        let order_stops = viewer.map_or_else(Vec::new, |viewer| self.order_stops_for(viewer));
        let rates = viewer.map_or_else(Vec::new, |viewer| self.rates_for(viewer));
        let spending = viewer.map_or_else(Vec::new, |viewer| self.spending_for(viewer));
        let idle_factories = player.map_or_else(Vec::new, |player| self.idle_factories(player));
        let idle_engineers = player.map_or_else(Vec::new, |player| self.idle_engineers(player));
        let economy = player.map_or_else(EconomyView::default, |player| self.economies[player.index()].view());
        let team_economies = viewer.is_none().then(|| {
            [Team::Blue, Team::Red].map(|team| EconomyView::team(&self.players_of(team).map(|player| self.economies[player.index()].view()).collect::<Vec<_>>()))
        });
        // A player's income and start are known to their own team, and to a watcher seeing all.
        let known = |team: Team| viewer.is_none_or(|viewer| viewer == team);
        let players = self
            .players
            .iter()
            .enumerate()
            .map(|(index, &team)| {
                let player = super::super::components::PlayerId(index as u8);
                let start = self.start_of(player);
                PlayerView {
                    team,
                    out: self.eliminated.get(index).copied().unwrap_or(false),
                    units: tallies[index].0,
                    army: tallies[index].1,
                    mass_income: known(team).then(|| self.economies[index].view().mass_income),
                    start: known(team).then(|| [start.x.to_bits(), start.y.to_bits()]),
                }
            })
            .collect();
        let player_stats = self.player_stats();
        let fog = match viewer {
            Some(viewer) if self.config.fog_of_war => Some(Arc::new(self.visibility.fog_bytes(viewer))),
            _ => None,
        };
        let shown = |id: &SimId| units.binary_search_by_key(id, |unit| unit.id).is_ok();
        let factory_upgrading = self.factories.iter().filter(|&&(_, entity)| {
            let next = self.ecs.get::<&Factory>(entity).ok().and_then(|factory| factory.queue.first().copied());
            let upgrade = self.ecs.get::<&Blueprinted>(entity).ok().and_then(|unit| self.blueprints.get(unit.0).upgrades_to);
            let working = self.ecs.get::<&Construction>(entity).is_err() && self.ecs.get::<&Paused>(entity).is_err();
            working && next.is_some() && next == upgrade
        });
        let mut upgrading: Vec<SimId> = self.upgrading.iter().chain(&self.enhancing).chain(factory_upgrading).map(|unit| unit.0).filter(shown).collect();
        upgrading.sort_unstable();
        upgrading.dedup();
        let (stunned, tractor_beams, storms) = self.exotic_views(&units, &seen);
        // Only silos the viewer sees now: a remembered one shows as it was last seen.
        let mut silo_doors: Vec<(SimId, u16)> =
            self.silo_doors().into_iter().filter(|(id, _)| units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| !units[index].remembered)).collect();
        silo_doors.sort_unstable();
        let mut arms: Vec<(SimId, u16)> =
            self.builder_arms().into_iter().filter(|(id, _)| units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| !units[index].remembered)).collect();
        arms.sort_unstable();
        let gun_aims = self.further_gun_aims(&units);
        SimSnapshot {
            tick: self.current_tick,
            units,
            projectiles,
            landed,
            shield_impacts,
            blasts,
            wrecks,
            shields,
            interceptions,
            decoys,
            stocks,
            silo_doors,
            arms,
            gun_aims,
            cargo,
            adjacency,
            blips,
            contacts,
            sensor_ranges,
            cloaks,
            surfaced: self.surfaced.clone(),
            sunk,
            grounded,
            refits: viewer.map_or_else(Vec::new, |viewer| self.refits_for(viewer)),
            unpowered,
            upgrades,
            enhancements,
            enhancing,
            upgrading,
            stunned,
            tractor_beams,
            storms,
            teleports,
            self_destructs,
            factories,
            missile_queues,
            plans,
            work_links,
            build_queues,
            order_stops,
            rates,
            spending,
            idle_factories,
            idle_engineers,
            orders_cancelled: player.map_or(0, |player| self.orders_cancelled[player.index()]),
            paused: viewer.map_or_else(Vec::new, |viewer| self.paused_for(viewer)),
            veterans: self
                .veterans
                .iter()
                .filter_map(|&(id, entity)| {
                    let position = self.ecs.get::<&Position>(entity).ok()?.0;
                    let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
                    let rank = self.ecs.get::<&Veterancy>(entity).ok()?.rank;
                    seen(team, position.x.to_bits(), position.y.to_bits()).then_some((id, rank))
                })
                .collect(),
            kills: {
                let mut kills: Vec<(SimId, u32)> = self
                    .ecs
                    .query::<(&SimId, &super::super::components::Kills, &UnitStats, &Position)>()
                    .iter()
                    .filter(|(_, (_, _, stats, position))| seen(stats.team, position.0.x.to_bits(), position.0.y.to_bits()))
                    .map(|(_, (id, kills, _, _))| (*id, kills.0))
                    .collect();
                kills.sort_unstable();
                kills
            },
            economy,
            team_economies,
            strategic_launches,
            game_enders: self.game_ender_news.clone(),
            campaign: None,
            replay_parted: None,
            detonations,
            players,
            player_stats,
            fog,
            match_result: self.match_result,
        }
    }
}

fn permille(value: i64, max: i64) -> u16 {
    if max <= 0 {
        return 0;
    }
    (value * 1000 / max).clamp(0, 1000) as u16
}
