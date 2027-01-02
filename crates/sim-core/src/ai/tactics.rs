//! What a Hard AI does that Easy and Normal do not (GAME_SPECIFICATION.md §17.1).

use super::*;

/// It starts a T4 unit once its income would pay for one in this many seconds.
const GIANT_SECONDS: i64 = 40;
/// But from this income at most: what the cheapest T4 land unit asks. At 40 seconds the Garrison,
/// whose T4 land units cost a ninth more than the others', had its first five minutes after them,
/// in 1,224 matches, and whoever had one first won 61% (2027-01-02).
const GIANT_INCOME: i64 = 180;
/// And once its generators would power it in this many. The Ecliptic, an aircraft, takes twelve
/// times the energy of any other: started on materiel alone, every engineer the Survey Directorate
/// had waited on it for four minutes with the energy gone, and it won a third of its matches
/// (2026-12-29).
const GIANT_ENERGY_SECONDS: i64 = 60;
/// It starts its faction's T4 artillery once its income, materiel and energy, would pay for it in
/// this many seconds: a long build, which it starts only from an income that leaves its army going.
/// The generators the gun runs on come as its income grows meanwhile. Waiting for those as well, it
/// started one in the 35th minute and matches ended before it was done (2026-12-30).
const GAME_ENDER_SECONDS: i64 = 400;
/// The T3 engineers it makes for a T4 unit, besides those it keeps, and from what mass income: made
/// only once one was begun, they came two minutes late.
const GIANT_ENGINEERS: usize = 6;
const GIANT_ENGINEERS_INCOME: i64 = 150;
/// And for its T4 artillery: one for each this much mass income, as many as can spend it on that,
/// between these. With eight, 4 of the 44 begun in 36 matches were finished; with these, 7 of 35
/// in the same matches (2026-12-31).
const GAME_ENDER_ENGINEER_INCOME: i64 = 30;
const GAME_ENDER_ENGINEERS: (i64, i64) = (8, 24);
/// The share of what its engineers build at together that goes on a T4 unit or artillery it has begun.
pub(super) const T4_BUILDERS_PERCENT: i64 = 80;
/// The strike aircraft it wants, by worth, to answer an enemy's: enough to destroy it in one pass
/// with half of them lost on the way.
const GAME_ENDER_ANSWER: i64 = 20_000;
/// Its commander goes for the enemy's only from here, late in a match nothing else has ended.
pub(super) const LAST_RESORT_TICKS: u32 = 42_000;
/// From here its commander builds only near its start.
pub(super) const STAY_HOME_TICKS: u32 = 6_000;
/// Enemies this near its commander threaten it, once they are worth more than this together. At
/// any enemy at all it spent the match running from raiders: it won 7 of 16 on the default map, 14
/// at 1,500 and 15 at this (2026-12-22), and no fewer on five others.
const COMMANDER_DANGER_UNITS: i32 = 1_100;
const COMMANDER_DANGER_WORTH: i64 = 3_000;

/// Mass income at which it puts up a strategic missile defense without having seen a launcher.
const STRATEGIC_DEFENSE_INCOME: i64 = 90;
/// And only from here: no enemy has had the time and energy for one before.
const STRATEGIC_DEFENSE_TICKS: u32 = 17_000;
/// It keeps T3 strike aircraft home worth this many hundredths of the costliest T4 unit an enemy
/// can raise that they can hit: nothing else beats one for its cost.
const GUARD_PERCENT: i64 = 60;
/// From this mass income of its own, by when an enemy could be near one, seen or not.
const GUARD_INCOME: i64 = 150;
/// A T4 siege unit, or a slow T4 land unit, sets out with at least this many of its army round it.
const SIEGE_ESCORT: usize = 15;
/// It fires from this many hundredths of its reach off its target.
const SIEGE_REACH_PERCENT: i32 = 85;
/// How far its commander gets from where it stood when an enemy strategic missile is launched.
const DODGE_UNITS: i32 = 1_300;

/// Whether an enemy strategic missile is in the air: every player is told of a launch, seen or
/// not, though not where it is going.
pub(super) fn launch_heard(world: &SimWorld, team: Team) -> bool {
    world.ecs.query::<(&crate::sim::components::Projectile, &crate::sim::components::Missile)>().iter().any(|(_, (projectile, missile))| missile.strategic && projectile.source_team != team)
}

/// Whether an enemy has T4 artillery, begun or finished: every player is told of one, though not
/// where it stands.
fn game_ender_heard(world: &SimWorld, team: Team) -> bool {
    world.structures.iter().any(|&(_, entity)| {
        world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team != team) && world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| world.blueprints.get(unit.0).is_game_ender())
    })
}

/// Whether what it sees is one.
pub(super) fn is_game_ender(world: &SimWorld, id: SimId) -> bool {
    world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0).is_game_ender())).unwrap_or(false)
}

/// Adds to each tier's list the land units that only some factions field and the list leaves
/// out, so that a faction's own units are built as they are added to the data, with none named here.
/// Not its own anti-air, which is made only against aircraft.
pub(super) fn add_own_units(world: &SimWorld, faction: FactionId, land_mix: &mut [Vec<BlueprintId>; 3]) {
    let Some(factory) = world.blueprints.iter().filter(|unit| unit.factory_kind == Some(FactoryKind::Land)).max_by_key(|unit| (unit.tier, unit.builds.len())) else {
        return;
    };
    for made in world.blueprints.builds_for(factory.id, faction) {
        let unit = world.blueprints.get(made);
        let fights = matches!(unit.class, UnitClass::Bot | UnitClass::Artillery | UnitClass::Tank) && unit.weapon.is_none_or(|weapon| weapon.targets != Targets::Air);
        if fights && !unit.roster.is_empty() && (1..=3).contains(&unit.tier) {
            let mix = &mut land_mix[usize::from(unit.tier) - 1];
            if !mix.contains(&made) {
                mix.push(made);
            }
        }
    }
}

impl AiBrain {
    /// Before more factories: a strategic missile defense, and storage round its T3 extractors.
    pub(super) fn economy_choice(
        &self,
        world: &SimWorld,
        forces: &Forces,
        builder: hecs::Entity,
        planned: &[(u32, u32)],
        planned_blueprints: &[BlueprintId],
    ) -> Option<(BlueprintId, (u32, u32))> {
        let roster = self.roster();
        let economy = &world.economies[self.player.index()];
        let coming = |blueprint: BlueprintId| planned_blueprints.iter().filter(|&&item| item == blueprint).count();
        // A strategic missile ends the match, whoever fires it first: a defense goes up once the
        // enemy could be near one, by its own income, seen or not.
        if world.current_tick >= STRATEGIC_DEFENSE_TICKS
            && self.planned_income((economy.mass_income * 10).to_num::<i64>()) >= STRATEGIC_DEFENSE_INCOME
            && forces.strategic_defenses.len() + coming(roster.strategic_defense) == 0
            && world.can_build(builder, roster.strategic_defense)
        {
            if let Some(cell) = self.site_near_home(world, roster.strategic_defense, 1, planned) {
                return Some((roster.strategic_defense, cell));
            }
        }
        if world.can_build(builder, roster.storage) && coming(roster.storage) < 2 {
            if let Some(cell) = self.ring_site(world, forces, planned) {
                return Some((roster.storage, cell));
            }
        }
        None
    }

    /// The T3 engineers it makes for its T4 units and artillery, besides those it keeps.
    pub(super) fn t4_engineers(&self, forces: &Forces, mass_income: i64) -> usize {
        if !self.skill.finer {
            0
        } else if forces.game_ender_site.is_some() {
            (mass_income / GAME_ENDER_ENGINEER_INCOME).clamp(GAME_ENDER_ENGINEERS.0, GAME_ENDER_ENGINEERS.1) as usize
        } else if forces.giants_building > 0 || mass_income >= GIANT_ENGINEERS_INCOME {
            GIANT_ENGINEERS
        } else {
            0
        }
    }

    /// Whether it builds T4 units and its faction's own by now.
    pub(super) fn builds_own_units(&self, world: &SimWorld) -> bool {
        self.skill.own_units_tick.is_some_and(|from| world.current_tick >= from)
    }

    /// A T4 unit, once the income would pay for it in `GIANT_SECONDS`, or the store holds half of
    /// it, and its energy in `GIANT_ENERGY_SECONDS`: one at a time, whichever it has fewest of, the
    /// cheapest first.
    pub(super) fn giant_choice(&self, world: &SimWorld, forces: &Forces, builder: hecs::Entity, planned: &[(u32, u32)], planned_blueprints: &[BlueprintId]) -> Option<(BlueprintId, (u32, u32))> {
        let roster = self.roster();
        // Hard finishes one T4 thing before it begins another.
        if self.skill.finer && forces.game_ender_site.is_some() {
            return None;
        }
        if forces.giants_building > 0 || planned_blueprints.iter().any(|item| roster.giants.contains(item)) {
            return None;
        }
        let economy = &world.economies[self.player.index()];
        let income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        let energy_income = self.planned_income((economy.energy_income * 10).to_num::<i64>());
        let mut giants: Vec<(usize, i64, BlueprintId)> = roster
            .giants
            .iter()
            .filter(|&&giant| world.can_build(builder, giant))
            .map(|&giant| (forces.giants.get(&giant).copied().unwrap_or(0), world.blueprints.get(giant).mass.to_num::<i64>(), giant))
            .filter(|&(_, mass, _)| income >= GIANT_INCOME.min(mass / GIANT_SECONDS) || economy.mass.to_num::<i64>() * 2 >= mass)
            .filter(|&(_, _, giant)| energy_income * GIANT_ENERGY_SECONDS >= world.blueprints.get(giant).energy.to_num::<i64>())
            .collect();
        giants.sort_unstable();
        giants.into_iter().find_map(|(_, _, giant)| {
            let site = match world.blueprints.get(giant).move_class() {
                MoveClass::Naval | MoveClass::Submarine => self.naval_plan.as_ref().and_then(|plan| plan.sites.iter().copied().find(|&(x, y)| !planned.contains(&(x, y)) && world.can_place(giant, x, y))),
                MoveClass::Land if !self.land_route => None,
                _ => self.site_near_home(world, giant, 1, planned),
            };
            // Not under fire: with an army at its base, it began one again and again, each destroyed at once.
            site.filter(|&cell| self.foes_near(cell_center(cell), DEFEND_RADIUS_UNITS) <= COMMANDER_DANGER_WORTH).map(|cell| (giant, cell))
        })
    }

    /// Its faction's T4 artillery, one at a time, once the income pays for it in `GAME_ENDER_SECONDS`.
    pub(super) fn game_ender_choice(&self, world: &SimWorld, forces: &Forces, builder: hecs::Entity, planned: &[(u32, u32)], planned_blueprints: &[BlueprintId]) -> Option<(BlueprintId, (u32, u32))> {
        let roster = self.roster();
        if self.skill.finer && (forces.giants_building > 0 || planned_blueprints.iter().any(|item| roster.giants.contains(item))) {
            return None;
        }
        if forces.game_enders > 0 || planned_blueprints.iter().any(|item| roster.game_enders.contains(item)) {
            return None;
        }
        let economy = &world.economies[self.player.index()];
        let income = self.planned_income((economy.mass_income * 10).to_num::<i64>());
        let energy_income = self.planned_income((economy.energy_income * 10).to_num::<i64>());
        roster.game_enders.iter().copied().filter(|&ender| world.can_build(builder, ender)).find_map(|ender| {
            let unit = world.blueprints.get(ender);
            let pays = income * GAME_ENDER_SECONDS >= unit.mass.to_num::<i64>();
            let powers = energy_income * GAME_ENDER_SECONDS >= unit.energy.to_num::<i64>();
            (pays && powers).then(|| self.site_near_home(world, ender, 1, planned)).flatten().map(|cell| (ender, cell))
        })
    }

    /// A free edge of a T3 extractor, the nearest home first: storage there pays for itself in a
    /// minute and a half, against four beside a T2 one.
    fn ring_site(&self, world: &SimWorld, forces: &Forces, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let storage = self.roster().storage;
        let size = footprint(world, storage);
        let mut extractors: Vec<&ExtractorInfo> = forces.extractor_sites.iter().filter(|extractor| extractor.tier >= 3).collect();
        extractors.sort_by_key(|extractor| (extractor.position.distance_squared(&self.home), extractor.id));
        extractors.into_iter().find_map(|extractor| {
            let (x, y) = self.flip_site(world, cell_i32(cell_of(extractor.position)), 1);
            [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                .into_iter()
                .filter_map(|site| self.world_site(world, site, size))
                .find(|cell| world.can_place(storage, cell.0, cell.1) && !planned.contains(cell))
        })
    }
}

/// How long an enemy army unit out of sight is still counted where it was last seen.
const FOE_MEMORY_TICKS: u32 = 900;
/// How far round an ally's attack its units are counted together.
const GROUP_UNITS: i32 = 900;
/// Enemies within this of it fight it.
const FIGHT_UNITS: i32 = 1_400;
/// It joins an ally's attack with at least this share of what is known to be there: the ally makes
/// up the rest.
const JOIN_PERCENT: i64 = 40;
/// A defense is worth this many hundredths of what a mobile unit of its cost is.
const DEFENSE_PERCENT: i64 = 150;

/// An enemy that can fight the land army, as last seen.
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Foe {
    at: Vec2Fp,
    worth: i64,
    seen: u32,
    structure: bool,
    /// A T4 unit.
    giant: bool,
}

pub(super) fn within(a: Vec2Fp, b: Vec2Fp, units: i32) -> bool {
    a.distance_squared(&b) <= wide_mul(fp_int(units), fp_int(units))
}

/// What a unit is worth in a fight: its mass, by the share of its health it has left.
fn worth(world: &SimWorld, id: SimId) -> i64 {
    let Some(entity) = world.unit_entity(id) else { return 0 };
    let mass = world.ecs.get::<&Blueprinted>(entity).map_or(0, |unit| world.blueprints.get(unit.0).mass.to_num::<i64>());
    let health = world.ecs.get::<&crate::sim::components::Health>(entity).map_or(100, |health| (wide_mul(health.current, fp_int(100)) / wide_mul(health.max, fp_int(1)).max(FpWide::DELTA)).to_num::<i64>());
    mass * health.clamp(0, 100) / 100
}

impl AiBrain {
    /// Keeps what it has seen of the enemy's army and defenses, so that it can weigh a fight. Only
    /// from its team's own sight: an enemy that leaves it is counted where it was for a while, and
    /// dropped once that spot is seen to be empty.
    pub(super) fn remember(&mut self, world: &SimWorld, sightings: &[Sighting]) {
        let tick = world.current_tick;
        let in_sight: std::collections::BTreeSet<SimId> = sightings.iter().map(|enemy| enemy.id).collect();
        let team = self.team;
        self.foes.retain(|id, foe| in_sight.contains(id) || (!foe.structure && tick - foe.seen <= FOE_MEMORY_TICKS && !world.visibility.is_visible(team, foe.at.x.to_bits(), foe.at.y.to_bits())));
        for enemy in sightings.iter().filter(|enemy| !enemy.is_air && !enemy.is_submerged) {
            let Some(entity) = world.unit_entity(enemy.id) else { continue };
            let Ok(unit) = world.ecs.get::<&Blueprinted>(entity).map(|unit| world.blueprints.get(unit.0)) else { continue };
            let armed = unit.weapon.iter().chain(&unit.extra_weapons).any(|weapon| matches!(weapon.targets, Targets::Ground | Targets::Both));
            if !armed || unit.class == UnitClass::Silo || world.ecs.get::<&Construction>(entity).is_ok() {
                continue;
            }
            let worth = worth(world, enemy.id) * if enemy.is_structure { DEFENSE_PERCENT } else { 100 } / 100;
            self.foes.insert(enemy.id, Foe { at: enemy.position, worth, seen: tick, structure: enemy.is_structure, giant: unit.field_built });
        }
    }

    /// What its guard of strike aircraft against enemy T4 units should be worth: nothing until an
    /// enemy could be near one, or with none that aircraft can hit.
    fn guard_wanted(&self, world: &SimWorld) -> i64 {
        let income = self.planned_income((world.economies[self.player.index()].mass_income * 10).to_num::<i64>());
        if !self.skill.finer || income < GUARD_INCOME {
            return 0;
        }
        let raises = |unit: &&crate::sim::blueprints::Blueprint| {
            unit.field_built
                && matches!(unit.move_class(), MoveClass::Land | MoveClass::Hover | MoveClass::Seabed)
                && world.players_of(self.team.enemy()).any(|enemy| !world.eliminated[enemy.index()] && unit.fielded_by(world.faction_of(enemy)))
        };
        let answer = if game_ender_heard(world, self.team) { GAME_ENDER_ANSWER } else { 0 };
        (world.blueprints.iter().filter(raises).map(|unit| unit.mass.to_num::<i64>()).max().unwrap_or(0) * GUARD_PERCENT / 100).max(answer)
    }

    /// Whether its guard against enemy T4 units is short of aircraft.
    pub(super) fn guard_is_short(&self, world: &SimWorld, forces: &Forces) -> bool {
        let wanted = self.guard_wanted(world);
        wanted > 0 && forces.gunships.iter().map(|&id| worth(world, id)).sum::<i64>() < wanted
    }

    /// Its idle T4 siege units and slow T4 land units go for the enemy structure nearest home, with the waiting army round
    /// them, and stop where they can just reach it: alone, one marched into the enemy's army, or
    /// stood at home, and of the first 71 Drophammers, sent in waves with each unit at its own speed,
    /// twelve were destroyed before they destroyed anything (2026-12-31). Whether they set out.
    pub(super) fn command_siege(&self, world: &SimWorld, forces: &Forces, escort: &[SimId], sightings: &[Sighting], commands: &mut Vec<SimCommand>) -> bool {
        if escort.len() < SIEGE_ESCORT || !self.land_route {
            return false;
        }
        let Some(&first) = forces.idle_siege.first() else { return false };
        let (Some(at), Some(entity)) = (world.unit_position(first).map(|at| at.xy()), world.unit_entity(first)) else { return false };
        let Ok(reach) = world.ecs.get::<&Combat>(entity).map(|combat| combat.range) else { return false };
        let nearest = sightings.iter().filter(|enemy| enemy.is_structure && !enemy.is_submerged).min_by_key(|enemy| {
            let seen = self.plan_position(world, enemy.position);
            (enemy.position.distance_squared(&at), seen.x, seen.y)
        });
        let target = nearest.map_or(self.enemy_home, |enemy| enemy.position);
        // One already in reach is being fired at.
        if target.distance_squared(&at) <= wide_mul(reach, reach) {
            return false;
        }
        let stand_off = reach * fp_int(SIEGE_REACH_PERCENT) / fp_int(100);
        let goal = target + (at - target).normalized().scaled(stand_off);
        let mut units = forces.idle_siege.clone();
        units.extend(escort);
        units.sort_unstable();
        commands.push(SimCommand::FormationMove { units, goal, attack: true, queued: false });
        true
    }

    /// The strike aircraft free to attack, after the guard: with an enemy T4 unit in sight, none, as
    /// they all go for it at once.
    pub(super) fn command_guard(&self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) -> Vec<SimId> {
        let giant = sightings.iter().filter(|enemy| self.foes.get(&enemy.id).is_some_and(|foe| foe.giant)).min_by_key(|enemy| {
            let seen = self.plan_position(world, enemy.position);
            (enemy.position.distance_squared(&self.home), seen.x, seen.y)
        });
        // An enemy's T4 artillery comes before anything else: wherever it is seen, or, told of
        // one it has not seen, at the enemy's start, by which it stands.
        let wanted = self.guard_wanted(world);
        if game_ender_heard(world, self.team) && wanted > 0 && !forces.idle_strike.is_empty() && !self.guard_is_short(world, forces) {
            let seen = sightings.iter().filter(|enemy| is_game_ender(world, enemy.id)).min_by_key(|enemy| (enemy.position.distance_squared(&self.home), enemy.id));
            commands.push(match seen {
                Some(enemy) => SimCommand::Attack { units: forces.idle_strike.clone(), target: enemy.id },
                None => SimCommand::AttackMove { units: forces.idle_strike.clone(), goal: self.enemy_home },
            });
            commands.push(SimCommand::QueueMove { units: forces.idle_strike.clone(), goal: self.home, attack: false });
            return Vec::new();
        }
        let near_home = giant.is_some_and(|giant| within(giant.position, self.home, DEFEND_RADIUS_UNITS));
        if let Some(giant) = giant.filter(|_| wanted > 0 && !forces.idle_strike.is_empty() && (near_home || !self.guard_is_short(world, forces))) {
            commands.push(SimCommand::Attack { units: forces.idle_strike.clone(), target: giant.id });
            commands.push(SimCommand::QueueMove { units: forces.idle_strike.clone(), goal: self.home, attack: false });
            return Vec::new();
        }
        // Waiting, it meets whatever comes near home on the ground.
        let threat = sightings.iter().filter(|enemy| !enemy.is_air && !enemy.is_structure && !enemy.is_submerged && within(enemy.position, self.home, DEFEND_RADIUS_UNITS)).min_by_key(|enemy| {
            let seen = self.plan_position(world, enemy.position);
            (enemy.position.distance_squared(&self.home), seen.x, seen.y)
        });
        if let Some(threat) = threat.filter(|_| wanted > 0 && !forces.idle_strike.is_empty()) {
            commands.push(SimCommand::AttackMove { units: forces.idle_strike.clone(), goal: threat.position });
            commands.push(SimCommand::QueueMove { units: forces.idle_strike.clone(), goal: self.home, attack: false });
            return Vec::new();
        }
        let mut kept = 0;
        let guard: std::collections::BTreeSet<SimId> = forces
            .idle_strike
            .iter()
            .copied()
            .filter(|id| forces.gunships.contains(id))
            .take_while(|&id| {
                let short = kept < wanted;
                kept += worth(world, id);
                short
            })
            .collect();
        forces.idle_strike.iter().copied().filter(|id| !guard.contains(id)).collect()
    }

    fn foes_near(&self, at: Vec2Fp, units: i32) -> i64 {
        self.foes.values().filter(|foe| within(foe.at, at, units)).map(|foe| foe.worth).sum()
    }

    /// Where to go with an ally's attack that is under way: nowhere, with too few to be worth
    /// sending or too few for what is known to be there.
    pub(super) fn joined_attack(&self, world: &SimWorld, movers: &[SimId]) -> Option<Vec2Fp> {
        if movers.len() < self.skill.first_wave / 2 {
            return None;
        }
        let goal = self.ally_attack(world)?;
        let strength: i64 = movers.iter().map(|&id| worth(world, id)).sum();
        (strength * 100 >= self.foes_near(goal, FIGHT_UNITS) * JOIN_PERCENT).then_some(goal)
    }

    /// Where an ally's attack is headed, if one is under way with at least a wave's worth of units.
    fn ally_attack(&self, world: &SimWorld) -> Option<Vec2Fp> {
        if self.allies.is_empty() {
            return None;
        }
        let mut going: Vec<Vec2Fp> = Vec::new();
        for &(_, entity) in &world.units {
            let Ok(stats) = world.ecs.get::<&UnitStats>(entity) else { continue };
            if stats.team != self.team || stats.owner == self.player || stats.is_structure || matches!(stats.move_class, MoveClass::Air | MoveClass::Naval | MoveClass::Submarine) {
                continue;
            }
            let Ok(order) = world.ecs.get::<&Order>(entity) else { continue };
            if let Some(goal) = order.slot.filter(|_| order.kind == OrderKind::AttackMove || self.skill.backs_allies && order.kind == OrderKind::Move) {
                if goal.distance_squared(&self.enemy_home) < goal.distance_squared(&self.home) {
                    going.push(goal);
                }
            }
        }
        if going.len() < self.skill.first_wave {
            return None;
        }
        // The goal most of the others are near.
        going.iter().copied().map(|goal| (going.iter().filter(|other| within(**other, goal, GROUP_UNITS)).count(), goal)).filter(|&(count, _)| count >= self.skill.first_wave).max_by_key(|&(count, goal)| {
            let seen = self.plan_position(world, goal);
            (count, seen.x, seen.y)
        }).map(|(_, goal)| goal)
    }

    /// Whether an enemy army it knows of, and not only raiders, is close to its commander.
    pub(super) fn commander_threatened(&self, at: Vec2Fp) -> bool {
        self.foes.values().filter(|foe| !foe.structure && within(foe.at, at, COMMANDER_DANGER_UNITS)).map(|foe| foe.worth).sum::<i64>() > COMMANDER_DANGER_WORTH
    }

    /// Its commander, the match itself, falls back to its start when an enemy army comes near it, and
    /// from there to the far side of its base.
    pub(super) fn guard_commander(&self, world: &SimWorld, forces: &Forces, commands: &mut Vec<SimCommand>) {
        let Some(id) = forces.commander else { return };
        let Some(at) = world.unit_position(id).map(|at| at.xy()) else { return };
        if launch_heard(world, self.team) {
            // Away from where it stands and from its base, one of which the missile is going for,
            // to the clearest ground in reach. Already on its way, it keeps going.
            let under_way = world.unit_entity(id).is_some_and(|entity| world.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Move));
            if !under_way {
                let diagonal = fp_int(DODGE_UNITS * 7 / 10);
                let straight = fp_int(DODGE_UNITS);
                let zero = Fp::ZERO;
                let map = fp_int(world.terrain.map_units());
                let spot = [(straight, zero), (diagonal, diagonal), (zero, straight), (-diagonal, diagonal), (-straight, zero), (-diagonal, -diagonal), (zero, -straight), (diagonal, -diagonal)]
                    .into_iter()
                    .map(|(x, y)| Vec2Fp::new(at.x + x, at.y + y))
                    .filter(|spot| spot.x > zero && spot.y > zero && spot.x < map && spot.y < map && world.terrain.passable_for(MoveClass::Seabed, *spot))
                    .min_by_key(|spot| {
                        let seen = self.plan_position(world, *spot);
                        (self.foes_near(*spot, COMMANDER_DANGER_UNITS), std::cmp::Reverse(spot.distance_squared(&self.home)), seen.x, seen.y)
                    });
                if let Some(goal) = spot {
                    commands.push(SimCommand::Move { units: vec![id], goal });
                }
            }
            return;
        }
        if !self.commander_threatened(at) || commander_enhancing(world, forces) {
            return;
        }
        let refuge = if within(at, self.home, 500) {
            let away = (self.home - self.enemy_home).normalized();
            self.home + away.scaled(fp_int(450))
        } else {
            self.home
        };
        if !within(at, refuge, 120) {
            commands.push(SimCommand::Move { units: vec![id], goal: refuge });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::scenario;

    /// Normal builds its faction's own units and T4 ones only late in a match, Hard from its start,
    /// and Easy never (2026-12-27, the design owner's pick).
    #[test]
    fn normal_builds_its_own_units_and_t4_late_in_a_match() {
        let mut world = scenario::skirmish(1).world;
        let builds = |world: &SimWorld| [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard].map(|difficulty| AiBrain::for_player(world, PlayerId(0), 1, difficulty, Strategy::balanced()).builds_own_units(world));
        assert_eq!(builds(&world), [false, false, true]);
        world.current_tick = 14_999;
        assert_eq!(builds(&world), [false, false, true]);
        world.current_tick = 15_000;
        assert_eq!(builds(&world), [false, true, true]);
        // And its list of what it builds grows as that time comes.
        world.current_tick = 0;
        let mut brain = AiBrain::for_player(&world, PlayerId(0), 1, Difficulty::Normal, Strategy::balanced());
        brain.think(&world);
        assert!(!brain.roster().own_units);
        world.current_tick = 15_000;
        brain.think(&world);
        assert!(brain.roster().own_units);
    }

    /// Read from the data, so that a unit added for one faction is built without a change here:
    /// every land unit that fights and only some factions field, and every T4 unit.
    #[test]
    fn hard_builds_every_unit_its_faction_has_alone() {
        let world = scenario::skirmish(1).world;
        let own = |unit: &&crate::sim::blueprints::Blueprint| matches!(unit.class, UnitClass::Bot | UnitClass::Artillery | UnitClass::Tank) && !unit.roster.is_empty() && unit.tier <= 3 && unit.move_class() != MoveClass::Naval && unit.move_class() != MoveClass::Submarine;
        let mut found = 0;
        for faction in ["garrison", "breakers", "directorate"] {
            let faction = world.blueprints.find_faction(faction).expect("a faction");
            let roster = Roster::new(&world, Strategy::balanced(), faction, true);
            for unit in world.blueprints.iter().filter(own).filter(|unit| unit.fielded_by(faction)) {
                assert!(roster.land_mix.iter().flatten().chain(&roster.mobile_anti_air).any(|&made| made == unit.id), "{} is never built", unit.key);
                found += 1;
            }
            for unit in world.blueprints.iter().filter(|unit| unit.tier == 4 && unit.fielded_by(faction)) {
                assert!(roster.giants.contains(&unit.id) || roster.game_enders.contains(&unit.id), "{} is never raised", unit.key);
                found += 1;
            }
            assert!(roster.land_mix.iter().flatten().all(|&made| world.blueprints.get(made).fielded_by(faction)), "nothing its faction does without");
        }
        assert!(found >= 6, "only {found} units to check");
    }

    /// The materiel for an Ecliptic is not enough: it waits for the generators.
    #[test]
    fn a_t4_unit_waits_for_the_energy_it_takes() {
        let directorate = scenario::skirmish(1).world.blueprints.find_faction("directorate").expect("a faction");
        let mut world = scenario::skirmish(1).with_team_factions([directorate; 2]).world;
        let home = world.start_of(PlayerId(0));
        let engineer = world.spawn_mobile_for(world.blueprints.id("t3_engineer"), PlayerId(0), home);
        let engineer = world.unit_entity(engineer).expect("the engineer");
        let mut brain = AiBrain::for_player(&world, PlayerId(0), 1, Difficulty::Hard, Strategy::balanced());
        brain.think(&world);
        let mut choice = |energy_income: i32| {
            world.economies[0].mass_income = Res::from_num(12);
            world.economies[0].energy_income = Res::from_num(energy_income);
            brain.giant_choice(&world, &Forces::default(), engineer, &[], &[]).map(|(giant, _)| world.blueprints.get(giant).key.clone())
        };
        assert_eq!(choice(260), None, "with T2 generators");
        assert_eq!(choice(900).as_deref(), Some("ecliptic"), "with T3 ones");
    }
}
