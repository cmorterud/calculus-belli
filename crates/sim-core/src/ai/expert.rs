//! What an Expert AI does that Hard does not (GAME_SPECIFICATION.md §17.1): a scout over the
//! enemy's side, raids on outlying extractors, and Strategic Bombers that go for the enemy
//! commander all at once. Each won more test matches than the same AI without it; the specification
//! lists what did not.

use super::*;

/// What it makes beside its strategy's aircraft.
const SCOUT: &str = "t1_air_scout";
const SPY_PLANE: &str = "t3_spy_plane";
const STRATEGIC_BOMBER: &str = "t3_strategic_bomber";
/// How many Strategic Bombers go for the enemy commander together: as few as can destroy one with its
/// T2 packs in a pass, and so as soon as they can. Four won more matches than five, six, eight or more.
/// Two more go after each strike that fails, up to the most: that is for a person who stops the first,
/// and made no difference against Hard, which seldom does.
const FIRST_STRIKE: usize = 4;
const LARGEST_STRIKE: usize = 12;
/// The stops on a scout's round of the enemy's deposits.
const SCOUT_STOPS: usize = 6;
/// Until half an hour in, when both sides are past what a rush can do, it arms before it upgrades
/// while the army it has seen is worth more than this percentage of its own and a few tanks.
const ARMING_TICKS: u32 = 18_000;
const OUTGUNNED_PERCENT: i64 = 120;
const ARMY_SLACK: i64 = 200;
/// Land units at least this fast raid, so many at once, and keep off anything worth more than this
/// percentage of them.
const RAIDER_SPEED: i32 = 10;
const RAIDERS: usize = 6;
const RAID_RISK_PERCENT: i64 = 60;
/// How near to a deposit an enemy guards it, and how far from its start an extractor is outlying.
const RAID_GUARD_UNITS: i32 = 700;
const OUTLYING_UNITS: i32 = 1_300;

fn is_idle(world: &SimWorld, entity: hecs::Entity) -> bool {
    world.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Idle)
}

impl AiBrain {
    /// Its finished units of a kind, whatever its faction calls them, in order of `SimId`.
    fn own(&self, world: &SimWorld, key: &str) -> Vec<(SimId, hecs::Entity)> {
        let kind = world.blueprints.id(key);
        world
            .units
            .iter()
            .copied()
            .filter(|&(_, entity)| {
                world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == self.player)
                    && world.ecs.get::<&Construction>(entity).is_err()
                    && world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| world.blueprints.base(unit.0) == kind)
            })
            .collect()
    }

    /// The aircraft an air factory of `tier` makes before its strategy's: a scout while it has none,
    /// and then its strike at the enemy commander, with a spy plane once half the bombers are ready.
    pub(super) fn expert_aircraft(&self, world: &SimWorld, tier: u8) -> Option<BlueprintId> {
        if !self.skill.expert {
            return None;
        }
        if self.own(world, SCOUT).is_empty() {
            return Some(world.blueprints.id(SCOUT));
        }
        if tier < 3 {
            return None;
        }
        let (bombers, wanted) = (self.own(world, STRATEGIC_BOMBER).len(), self.strike_size());
        if bombers * 2 >= wanted && self.own(world, SPY_PLANE).is_empty() {
            return Some(world.blueprints.id(SPY_PLANE));
        }
        (bombers < wanted).then(|| world.blueprints.id(STRATEGIC_BOMBER))
    }

    /// Whether the enemy army it has seen in the last while is worth more than its own by so much
    /// that upgrades wait, its factories' and its extractors', and all it makes goes into units. Not
    /// on islands, where no army walks over.
    pub(super) fn is_outgunned(&self, world: &SimWorld, forces: &Forces) -> bool {
        let own: i64 = forces.idle_combat.iter().chain(&forces.attacking).map(|&id| tactics::worth(world, id)).sum();
        self.land_route && world.current_tick < ARMING_TICKS && self.army_seen() * 100 > (own + ARMY_SLACK) * OUTGUNNED_PERCENT
    }

    /// Its scout flies round the deposits on the enemy's side and over its start, again and again.
    pub(super) fn command_scouts(&self, world: &SimWorld, forces: &mut Forces, commands: &mut Vec<SimCommand>) {
        for (scout, entity) in self.own(world, SCOUT) {
            forces.idle_strike.retain(|&idle| idle != scout);
            if !is_idle(world, entity) {
                continue;
            }
            let mut stops: Vec<Vec2Fp> = world.deposits.iter().map(|&cell| cell_center(cell)).filter(|at| at.distance_squared(&self.enemy_home) < at.distance_squared(&self.home)).collect();
            self.nearest_first(world, self.home, &mut stops);
            let step = (stops.len() / SCOUT_STOPS).max(1);
            let points = stops.into_iter().step_by(step).chain([self.enemy_home]).collect();
            commands.push(SimCommand::Patrol { units: vec![scout], points, queued: false });
        }
    }

    /// Nearest `from` first. Two as near go by where they are from its own side of the map, so that
    /// both sides choose alike.
    fn nearest_first(&self, world: &SimWorld, from: Vec2Fp, spots: &mut [Vec2Fp]) {
        spots.sort_by_key(|spot| {
            let seen = self.plan_position(world, *spot);
            (spot.distance_squared(&from), seen.x, seen.y)
        });
    }

    /// A few of its fastest land units go round the enemy's outlying extractors, where little guards
    /// them, and keep off its army. They are out of the army's orders while they do.
    pub(super) fn command_raids(&mut self, world: &SimWorld, forces: &mut Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        if !self.land_route {
            return;
        }
        let blueprint = |id: SimId| world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0)));
        self.raiders.retain(|&id| world.unit_entity(id).is_some());
        if self.raiders.len() * 2 < RAIDERS {
            let short = RAIDERS - self.raiders.len();
            let fast: Vec<SimId> = forces.idle_combat.iter().copied().filter(|&id| !self.raiders.contains(&id) && blueprint(id).is_some_and(|unit| unit.speed >= fp_int(RAIDER_SPEED))).take(short).collect();
            if fast.len() == short {
                self.raiders.extend(fast);
            }
        }
        // Too few to take an extractor go back to the army.
        if self.raiders.len() * 3 < RAIDERS {
            self.raiders.clear();
        }
        let raiders = self.raiders.clone();
        let Some(at) = raiders.first().and_then(|&id| world.unit_position(id)).map(|at| at.xy()) else { return };
        for others in [&mut forces.idle_combat, &mut forces.idle_crossing, &mut forces.attacking] {
            others.retain(|id| !raiders.contains(id));
        }
        forces.idle_light_combat.retain(|(id, _)| !raiders.contains(id));

        let strength: i64 = raiders.iter().map(|&id| tactics::worth(world, id)).sum();
        let guarded = |spot: Vec2Fp| self.foes_near(spot, RAID_GUARD_UNITS) * 100 > strength * RAID_RISK_PERCENT;
        let order = |id: SimId| world.unit_entity(id).and_then(|entity| world.ecs.get::<&Order>(entity).ok().map(|order| (order.kind, order.slot)));
        let waiting = raiders.iter().filter(|&&id| order(id).is_none_or(|(kind, _)| kind == OrderKind::Idle)).count();
        let goal = raiders.iter().find_map(|&id| order(id).filter(|(kind, _)| *kind == OrderKind::AttackMove).and_then(|(_, slot)| slot));
        // On their way, to somewhere still worth going.
        if waiting * 2 < raiders.len() && !goal.is_some_and(guarded) {
            return;
        }
        let worth_a_raid = |spot: &Vec2Fp| spot.distance_squared(&self.enemy_home) > wide_mul(fp_int(OUTLYING_UNITS), fp_int(OUTLYING_UNITS)) && !guarded(*spot);
        // An extractor they know of, or else a deposit on the enemy's side that nobody watches.
        let mut spots: Vec<Vec2Fp> = sightings.iter().filter(|enemy| enemy.is_structure && !enemy.is_naval && blueprint(enemy.id).is_some_and(|unit| unit.requires_deposit)).map(|enemy| enemy.position).filter(worth_a_raid).collect();
        if spots.is_empty() {
            spots = world
                .deposits
                .iter()
                .map(|&cell| cell_center(cell))
                .filter(|spot| spot.distance_squared(&self.enemy_home) < spot.distance_squared(&self.home) && worth_a_raid(spot))
                .filter(|spot| !world.visibility.is_visible(self.team, spot.x.to_bits(), spot.y.to_bits()) && world.terrain.passable_for(MoveClass::Land, *spot))
                .collect();
        }
        self.nearest_first(world, at, &mut spots);
        match spots.first() {
            Some(&goal) => commands.push(SimCommand::AttackMove { units: raiders, goal }),
            None if tactics::within(at, self.rally_point(), 400) => {}
            None => commands.push(SimCommand::Move { units: raiders, goal: self.rally_point() }),
        }
    }

    fn strike_size(&self) -> usize {
        (FIRST_STRIKE + self.strikes_failed * 2).min(LARGEST_STRIKE)
    }

    /// Its Strategic Bombers wait at home until there are enough, a spy plane finds the enemy
    /// commander, and they all go for it at once. A few at a time were shot down one after another.
    pub(super) fn command_strike(&mut self, world: &SimWorld, forces: &mut Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        let bombers: Vec<(SimId, hecs::Entity)> = self.own(world, STRATEGIC_BOMBER);
        let spies = self.own(world, SPY_PLANE);
        forces.idle_strike.retain(|id| !bombers.iter().chain(&spies).any(|(other, _)| other == id));
        let Some(commander) = self.enemy_commander(world) else { return };
        let seen = sightings.iter().find(|enemy| enemy.id == commander);
        if let Some(enemy) = seen {
            self.commander_seen = Some((commander, enemy.position));
        }
        let units: Vec<SimId> = bombers.iter().map(|&(id, _)| id).collect();
        let going = bombers.iter().any(|&(_, entity)| world.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.forced_target == Some(commander)));
        if let Some(target) = self.striking.filter(|_| !going) {
            self.strikes_failed = if world.unit_entity(target).is_some() { self.strikes_failed + 1 } else { 0 };
        }
        self.striking = going.then_some(commander);
        let wanted = self.strike_size();
        if going {
            // Too few left to finish it.
            if bombers.len() * 3 < wanted {
                commands.push(SimCommand::Move { units, goal: self.home });
            }
        } else if bombers.len() < wanted {
            let out: Vec<SimId> = bombers.iter().filter(|&&(id, entity)| is_idle(world, entity) && world.unit_position(id).is_some_and(|at| !tactics::within(at.xy(), self.home, 1_500))).map(|&(id, _)| id).collect();
            if !out.is_empty() {
                commands.push(SimCommand::Move { units: out, goal: self.home });
            }
        } else if seen.is_some_and(|enemy| !enemy.is_submerged) {
            commands.push(SimCommand::Attack { units, target: commander });
        } else {
            let at = self.commander_seen.filter(|&(seen, _)| seen == commander).map_or(self.enemy_home, |(_, at)| at);
            for &(spy, _) in spies.iter().filter(|&&(_, entity)| is_idle(world, entity)) {
                let there = world.unit_position(spy).is_some_and(|spot| tactics::within(spot.xy(), at, 700));
                commands.push(SimCommand::Move { units: vec![spy], goal: if there { self.home } else { at } });
            }
        }
    }
}
