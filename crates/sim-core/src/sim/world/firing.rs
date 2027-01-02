//! The combat step: every unit's weapons pick targets, aim, and fire (GAME_SPECIFICATION.md §7).
//!
//! `SimWorld::step_combat` runs once a tick, in three parts:
//!
//! 1. `fire_weapons` goes over the units in `SimId` order. Each one's `Gunner` takes its orders,
//!    picks a target, aims, and fires its main weapon, then its extra weapons. Nothing is
//!    spawned yet: each shot goes on `pending_shots`, and what it means for orders in `Aftermath`.
//! 2. `settle_orders` ends the orders that are done, and starts attacks units began themselves.
//! 3. `spawn_shot` makes each pending shot a projectile: missile, torpedo, bomb, beam or shell.
//!
//! `Field` is what every unit reads and none changes; `Shooter` is where one unit stands in it,
//! and what it can see and reach from there; `MainGun` is what its main weapon can hit.

use super::super::blueprints::{Rings, ADJACENCY_SCALE, BROADSIDE_RIPPLE_TICKS, RING_TICKS};
use super::super::combat::{is_beam, launch_velocity, lead_aim, lobbed_solution, shot_lands_near, Aim, ARC_PERMILLE};
use super::super::components::{Adjacency, Beam, Blocked, ExtraWeapon, ExtraWeapons, Fused, HighArc, Intel, Lobbed, NoseGun, Piercing, Salvo, Scatter, Setup, StunWeapon, Torpedo, TractorBeam};
use super::super::spatial::GridEntry;
use super::*;

/// What the units' shots mean for their orders, settled once every unit has fired.
#[derive(Default)]
struct Aftermath {
    finished_attacks: Vec<SimId>,
    finished_discharges: Vec<SimId>,
    fired_nukes: Vec<SimId>,
    /// Idle aircraft starting an attack on an enemy within reach: (target, aircraft).
    scrambles: Vec<(SimId, SimId)>,
    /// Units on patrol going after what only one of their other weapons has in range:
    /// (target, unit).
    patrol_chases: Vec<(SimId, SimId)>,
}

/// What every unit reads as it fires, and none changes.
struct Field<'a> {
    tick: u32,
    fog: bool,
    units: &'a [(SimId, hecs::Entity)],
    grid: &'a SpatialGrid,
    terrain: &'a Terrain,
    visibility: &'a Visibility,
    concealed: &'a [Vec<SimId>; 2],
    detected: &'a [Vec<SimId>; 2],
    known: &'a [Vec<KnownStructure>; 2],
    disabled: &'a [(SimId, hecs::Entity)],
    patrols: &'a [(SimId, hecs::Entity)],
    order_queues: &'a [(SimId, hecs::Entity)],
    /// How each unit is moving and turning, for the guns that lead it, read before the units'
    /// weapons are borrowed: as the shots will read them when they are fired.
    courses: Vec<(Vec3Fp, Vec2Fp)>,
    max_mobile: i32,
    max_structure: i32,
}

impl Field<'_> {
    /// The ground, or over the sea the water's surface.
    fn surface(&self, at: Vec2Fp) -> Fp {
        self.terrain.height_at(at).max(self.terrain.water_level())
    }

    /// Where a shot at a spot on the ground aims: a hair below it, so that rounding cannot leave the
    /// shell just above it, to skim on past. Any deeper, and a flat shot lands short.
    fn ground_aim(&self, spot: Vec2Fp) -> Vec3Fp {
        Vec3Fp::new(spot.x, spot.y, self.terrain.height_at(spot) - GROUND_AIM_DEPTH)
    }

    /// The velocity a shot leaves its gun with, before any scatter, as it will be fired: a gun
    /// on a turret points along it before it fires. A shot that steers itself, or a missile,
    /// points straight at its target. `lead` is the unit it aims ahead of.
    fn launch(&self, from: Vec3Fp, to: Vec3Fp, speed: Fp, lead: Option<&GridEntry>, fused: bool, lobbed: Option<u16>) -> Vec3Fp {
        let (velocity, turn) = lead.map_or((None, Vec2Fp::new(Fp::ONE, Fp::ZERO)), |entry| {
            let (velocity, turn) = self.courses[entry.index as usize];
            (Some(velocity), turn)
        });
        let aim = lead_aim(from, to, speed, fused, velocity, turn, |at| self.surface(at));
        launch_velocity(from, aim.to, speed, aim.flak_ticks, aim.least_ticks, lobbed)
    }

    fn locate(&self, target: SimId) -> Option<&GridEntry> {
        self.units.binary_search_by_key(&target, |unit| unit.0).ok().map(|index| self.grid.entry(index))
    }
}

/// What a weapon can hit. Only anti-air weapons hit aircraft, and most of them hit nothing else. A
/// torpedo hits what is on the water (ships, and structures built there) and submarines, and a
/// submarine hunter's only submarines.
#[derive(Copy, Clone)]
struct Hits {
    air: bool,
    ground: bool,
    torpedo: bool,
    submarines_only: bool,
}

impl Hits {
    fn of(weapon: &ExtraWeapon) -> Self {
        Self { air: weapon.hits_air, ground: weapon.hits_ground, torpedo: weapon.torpedo, submarines_only: weapon.submarines_only }
    }

    fn can_hit(self, entry: &GridEntry) -> bool {
        if self.submarines_only {
            entry.is_submarine
        } else if entry.is_sub {
            self.torpedo
        } else if entry.is_air {
            self.air
        } else {
            self.ground || (self.torpedo && entry.is_naval)
        }
    }
}

/// A unit about to fire: where it stands, and what it can see and reach from there.
#[derive(Copy, Clone)]
struct Shooter<'a> {
    field: &'a Field<'a>,
    id: SimId,
    stats: &'a UnitStats,
    me: &'a GridEntry,
    /// The height its guns are at. They sit on top of a unit, not in its middle, which lets a ship
    /// fire over a bank and a tank over a low rise.
    muzzle: i32,
    /// Which way it faces.
    front: Option<Vec2Fp>,
    /// An aircraft fires nothing on the ground: not until it has taken off and climbed to
    /// the height it flies at, and nothing once it comes down to land, whatever its weapon
    /// (the design owner, 2026-11-27). Half its height out of fuel.
    aloft: bool,
    patrolling: bool,
    /// Whether it looks for new targets this tick. Searches are spread across ticks.
    searches: bool,
}

impl Shooter<'_> {
    fn squared_distance(&self, x: i32, y: i32) -> i64 {
        let (dx, dy) = (i64::from(x - self.me.x), i64::from(y - self.me.y));
        dx * dx + dy * dy
    }

    fn squared_distance_to(&self, spot: Vec2Fp) -> i64 {
        self.squared_distance(spot.x.to_bits(), spot.y.to_bits())
    }

    /// How far off a target is for its weapons' reach, squared: across the ground, and for an
    /// aircraft in flight, up to it as well, so that what flies higher is out of reach sooner.
    fn reach_distance(&self, entry: &GridEntry) -> i64 {
        let up = if entry.is_air { i64::from(entry.z.saturating_sub(self.muzzle)) } else { 0 };
        self.squared_distance(entry.x, entry.y) + up * up
    }

    /// A cloaked enemy its team cannot see is no target, even in plain sight.
    fn hidden(&self, id: SimId) -> bool {
        self.field.concealed[self.stats.team.index()].binary_search(&id).is_ok()
    }

    /// What its team sees, or has on radar, deep scan, or sonar: any of it can be fired at,
    /// as the team knows where it is and what it is. A bomber lets its bombs go far short of
    /// its target, beyond its own sight, so it needs this most.
    fn sensed(&self, entry: &GridEntry) -> bool {
        let field = self.field;
        let team = self.stats.team;
        !field.fog || field.visibility.is_visible(team, entry.x, entry.y) || field.detected[team.index()].binary_search(&entry.id).is_ok()
            // Structures it has found stay where they were, so they can be fired at
            // unseen. Only standing ones are in the grid to be picked.
            || (entry.is_structure && field.known[team.index()].binary_search_by_key(&entry.id, |record| record.id).is_ok())
    }

    /// The height a shot leaves at. A ship, a surfaced submarine, or a launcher lets its torpedoes go
    /// just under the water, as a submarine does, not from its guns' height: from the deck they
    /// flew to the water as shells, and were drawn so (2026-11-25). Torpedo bombers drop theirs
    /// from the air.
    fn launch_height(&self, torpedo: bool) -> i32 {
        if torpedo && !self.me.is_air {
            self.muzzle.min((self.field.terrain.water_level() - fp_int(TORPEDO_LAUNCH_DEPTH_UNITS)).to_bits())
        } else {
            self.muzzle
        }
    }

    /// Where a shot leaves a gun at `gun` on the map.
    fn leaves_from(&self, gun: (i32, i32), torpedo: bool) -> Vec3Fp {
        raw_point(gun.0, gun.1, self.launch_height(torpedo))
    }

    /// Where a gun on a turret, or in the unit's middle without one, is on the map.
    fn gun_position(&self, turret: Option<&Turret>) -> (i32, i32) {
        match (turret, self.front) {
            (Some(turret), Some(front)) => turret.position((self.me.x, self.me.y), front),
            _ => (self.me.x, self.me.y),
        }
    }

    /// Whether a point is within `arc` of straight ahead, seen from `from`.
    fn within_arc(&self, arc: Fp, from: (i32, i32), at: (i32, i32)) -> bool {
        self.front.is_some_and(|front| {
            let away = Vec2Fp::new(Fp::from_bits(at.0 - from.0), Fp::from_bits(at.1 - from.1));
            away != Vec2Fp::ZERO && {
                let away = away.normalized();
                front.x * away.x + front.y * away.y >= arc
            }
        })
    }

    /// Goes over every enemy a weapon could hit within about `reach`, with some further off, in an
    /// order that means nothing.
    fn for_each_enemy(&self, hits: Hits, reach: i32, mut consider: impl FnMut(&GridEntry)) {
        let Field { grid, max_mobile, max_structure, .. } = *self.field;
        let enemy = Some(self.stats.team.enemy());
        let (x, y) = (self.me.x, self.me.y);
        if hits.air {
            grid.for_each_candidate(enemy, Layer::Air, x, y, reach + max_mobile, &mut consider);
        }
        if hits.ground || hits.torpedo {
            grid.for_each_candidate(enemy, Layer::Mobile, x, y, reach + max_mobile, &mut consider);
        }
        if (hits.ground || hits.torpedo) && max_structure > 0 {
            grid.for_each_candidate(enemy, Layer::Structure, x, y, reach + max_structure, &mut consider);
        }
        if hits.torpedo {
            grid.for_each_candidate(enemy, Layer::Sub, x, y, reach + max_mobile, &mut consider);
        }
    }

    /// A pending shot from this unit, with nothing special about it.
    fn shot(&self, from: Vec3Fp, to: Vec3Fp, speed: Fp, damage: Fp) -> PendingShot {
        PendingShot {
            source: self.id,
            team: self.stats.team,
            from,
            to,
            speed,
            damage,
            splash: Fp::ZERO,
            discharge: None,
            missile: None,
            homing: None,
            bomb: None,
            spread: Fp::ZERO,
            underwater: false,
            stun: 0,
            lead: None,
            fused: false,
            flak: false,
            lobbed: None,
            pierces: false,
            rings: Rings::default(),
        }
    }
}

fn raw_point(x: i32, y: i32, z: i32) -> Vec3Fp {
    Vec3Fp::new(Fp::from_bits(x), Fp::from_bits(y), Fp::from_bits(z))
}

/// The least of the candidates offered to it, for a search whose order means nothing.
fn keep_least<T: Ord + Copy>(best: &mut Option<T>, candidate: T) {
    if best.is_none_or(|current| candidate < current) {
        *best = Some(candidate);
    }
}

/// What a unit's main weapon is, worked out once a tick.
#[derive(Copy, Clone)]
struct MainGun {
    hits: Hits,
    range: i64,
    /// Artillery cannot hit what is closer than its least range.
    least: i64,
    speed: Fp,
    splash: Fp,
    flak: bool,
    /// Its shots at aircraft steer themselves.
    guided: bool,
    missile: Option<MissileShot>,
    /// Holds what it lifts, rather than firing a shot.
    tractor: bool,
    bombs: bool,
    artillery: bool,
    /// Comes down on its aim from above, as a battleship's shells do.
    high_arc: bool,
    /// How high its shells lob, if they do.
    lobbed: Option<u16>,
    /// No dome stops its shells.
    pierces: bool,
    /// The rings its shells land in, if it fires more than one at once.
    rings: Rings,
    /// The arc of a gun fixed to the nose.
    nose_arc: Option<Fp>,
    stun: u32,
    spread: Fp,
}

impl MainGun {
    fn can_hit(&self, entry: &GridEntry) -> bool {
        // A tractor beam lifts only what moves on land.
        if self.tractor {
            return !entry.is_structure && !entry.is_air && !entry.is_sub && !entry.is_naval;
        }
        self.hits.can_hit(entry)
    }

    fn far_enough(&self, distance: i64) -> bool {
        distance >= self.least * self.least
    }

    /// Range reaches the edge of a target, so that large structures can be hit from their range.
    fn can_engage(&self, shooter: &Shooter, entry: &GridEntry) -> bool {
        let reach = self.range + i64::from(entry.radius);
        shooter.reach_distance(entry) <= reach * reach
            && self.far_enough(shooter.squared_distance(entry.x, entry.y))
            && self.can_hit(entry)
            && shooter.sensed(entry)
            && !shooter.hidden(entry.id)
    }

    fn can_engage_id(&self, shooter: &Shooter, target: SimId) -> bool {
        shooter.field.locate(target).is_some_and(|entry| self.can_engage(shooter, entry))
    }

    fn spot_in_reach(&self, shooter: &Shooter, spot: Vec2Fp) -> bool {
        let distance = shooter.squared_distance_to(spot);
        distance <= self.range * self.range && self.far_enough(distance)
    }

    /// Whether a shot at an aircraft flies straight to where it will be, and bursts there.
    fn fused_at(&self, entry: &GridEntry) -> bool {
        entry.is_air && !self.guided && !self.hits.torpedo
    }

    /// Whether a shot steers itself to its target.
    fn homes_on(&self, entry: &GridEntry) -> bool {
        (entry.is_air && self.guided) || self.hits.torpedo
    }
}

/// The parts of a bomber's run that decide when its bombs go.
#[derive(Copy, Clone)]
struct BombRun {
    /// The aircraft's velocity, which its bombs keep as they fall.
    velocity: Vec3Fp,
    facing: Vec2Fp,
    speed: Fp,
    /// A dive bomber's (`Flight::dive`).
    dives: bool,
}

/// What a unit's weapons add to as they fire.
struct Outcome<'a> {
    shots: &'a mut Vec<PendingShot>,
    grabs: &'a mut Vec<(SimId, SimId)>,
    economies: &'a mut [Economy],
    after: &'a mut Aftermath,
}

/// Where the main weapon points this tick.
struct Laid {
    gun: (i32, i32),
    aimed: bool,
    /// What a nose gun fires at in passing, with its own target outside its arc.
    snap: Option<SimId>,
}

/// One unit's turn in the combat step: its weapons, and what they add to.
struct Gunner<'a, 'q, 'o, 's> {
    shooter: Shooter<'a>,
    main: MainGun,
    combat: &'q mut Combat,
    turret: Option<&'q mut Turret>,
    discharge: Option<&'q mut DischargeWeapon>,
    discharge_target: Option<SimId>,
    launcher: Option<&'q mut Launcher>,
    salvo: Option<&'q mut Salvo>,
    extras: Option<&'q mut ExtraWeapons>,
    flight: Option<&'q Flight>,
    artillery: Option<&'q Artillery>,
    adjacency: Option<&'q Adjacency>,
    order: &'q Order,
    builder: Option<&'q Builder>,
    bomb_run: Option<BombRun>,
    /// Whether its weapons that set up have.
    set_up: bool,
    /// Whether the main weapon has something to fire: a missile built, or a beam holding nothing.
    loaded: bool,
    /// Under the water, only torpedoes and missiles can be fired.
    can_fire: bool,
    out: &'o mut Outcome<'s>,
}

impl SimWorld {
    pub fn step_combat(&mut self) {
        self.launched.clear();
        let mut after = Aftermath::default();
        self.fire_weapons(&mut after);
        self.settle_orders(after);
        self.step_silo_launches();
        for shot in std::mem::take(&mut self.pending_shots) {
            self.spawn_shot(shot);
        }
    }

    /// Every unit, in `SimId` order, picks its targets, aims, and fires what is ready.
    fn fire_weapons(&mut self, after: &mut Aftermath) {
        let courses = self
            .units
            .iter()
            .map(|&(_, entity)| {
                let velocity = self.ecs.get::<&Velocity>(entity).map_or(Vec3Fp::ZERO, |velocity| velocity.0);
                let turn = self.ecs.get::<&Flight>(entity).map_or(Vec2Fp::new(Fp::ONE, Fp::ZERO), |flight| flight.turn);
                (velocity, turn)
            })
            .collect();
        let field = Field {
            tick: self.current_tick,
            fog: self.config.fog_of_war,
            units: &self.units,
            grid: &self.spatial_grid,
            terrain: &self.terrain,
            visibility: &self.visibility,
            concealed: &self.concealed,
            detected: &self.detected,
            known: &self.known_structures,
            disabled: &self.disabled,
            patrols: &self.patrols,
            order_queues: &self.order_queues,
            courses,
            max_mobile: self.max_mobile_radius,
            max_structure: self.max_structure_radius,
        };
        let tick = field.tick;
        self.pending_shots.clear();
        self.pending_grabs.clear();
        let mut out = Outcome { shots: &mut self.pending_shots, grabs: &mut self.pending_grabs, economies: &mut self.economies, after };
        let mut query = self.ecs.query_mut::<(
            &UnitStats,
            &mut Combat,
            Option<&mut Turret>,
            Option<&Turning>,
            Option<&mut DischargeWeapon>,
            Option<&DischargeOrder>,
            Option<&mut Launcher>,
            Option<&AntiAir>,
            Option<&BombBay>,
            Option<&Flight>,
            Option<&Artillery>,
            Option<&Adjacency>,
            Option<&mut ExtraWeapons>,
            Option<&Torpedo>,
            (Option<&TractorBeam>, Option<&StunWeapon>, &Order, Option<&Builder>, Option<&Scatter>, (Option<&mut Setup>, &Velocity, Option<&NoseGun>, Option<&mut Salvo>, Option<&HighArc>, Option<&Intel>)),
        )>();
        let mut view = query.view();
        for (index, &(id, entity)) in field.units.iter().enumerate() {
            let (stats, combat, turret, turning, mut discharge, discharge_order, launcher, anti_air, bomb_bay, flight, artillery, adjacency, extras, torpedo, (tractor, stun, order, builder, scatter, (setup, velocity, nose_gun, mut salvo, high_arc, intel))) =
                view.get_mut(entity).expect("unit list only holds live units");
            // Artillery that runs on upkeep loads only while it is paid for.
            let powered = artillery.is_none() || intel.is_none_or(|intel| intel.running);
            if powered {
                combat.ticks_until_ready = combat.ticks_until_ready.saturating_sub(1);
                if let Some(salvo) = salvo.as_mut() {
                    salvo.tick();
                }
            }
            // Artillery that sets up counts down only while it stands still. Its velocity is its
            // own steering, eased, so a unit coming to a stop is moving until it is below an
            // eighth of its speed, and a push from a neighbour does not pack it up.
            let set_up = setup.is_none_or(|setup| {
                let speed = i128::from(velocity.0.x.to_bits()).pow(2) + i128::from(velocity.0.y.to_bits()).pow(2);
                setup.tick(speed * 64 > i128::from(stats.max_speed.to_bits()).pow(2))
            });
            if let Some(weapon) = discharge.as_mut() {
                weapon.ticks_until_ready = weapon.ticks_until_ready.saturating_sub(1);
            }
            if !combat.enabled || combat.range == Fp::ZERO {
                continue;
            }
            // Stunned, or held in a tractor beam, it cannot fire.
            if !field.disabled.is_empty() && field.disabled.binary_search_by_key(&id, |unit| unit.0).is_ok() {
                continue;
            }
            let me = field.grid.entry(index);
            let shooter = Shooter {
                field: &field,
                id,
                stats,
                me,
                muzzle: me.z.saturating_add(me.radius),
                front: turning.map(|turning| turning.facing),
                aloft: flight.is_none_or(Flight::at_firing_height),
                patrolling: field.patrols.binary_search_by_key(&id, |patrol| patrol.0).is_ok(),
                searches: stats.phase.wrapping_add(tick).is_multiple_of(TARGET_SEARCH_INTERVAL),
            };
            let missile = launcher.as_ref().map(|launcher| MissileShot {
                cruise_height: launcher.cruise_height,
                strategic: launcher.strategic,
                inner_radius: launcher.inner_radius,
                inner_damage: launcher.inner_damage,
            });
            let main = MainGun {
                hits: Hits {
                    air: anti_air.is_some() && torpedo.is_none(),
                    ground: anti_air.is_none_or(|anti_air| anti_air.also_ground) && torpedo.is_none(),
                    torpedo: torpedo.is_some(),
                    submarines_only: torpedo.is_some_and(|torpedo| torpedo.submarines_only),
                },
                range: i64::from(combat.range.to_bits()),
                least: artillery.map_or(0, |artillery| i64::from(artillery.min_range.to_bits())),
                speed: combat.projectile_speed,
                splash: combat.projectile_splash,
                flak: anti_air.is_some_and(|anti_air| anti_air.flak),
                guided: anti_air.is_some_and(|anti_air| anti_air.homing),
                missile,
                tractor: tractor.is_some(),
                bombs: bomb_bay.is_some(),
                artillery: artillery.is_some(),
                high_arc: high_arc.is_some(),
                lobbed: ((artillery.is_some() || high_arc.is_some()) && missile.is_none()).then_some(artillery.map_or(ARC_PERMILLE, |artillery| artillery.arc_permille)),
                pierces: artillery.is_some_and(|artillery| artillery.pierces_shields),
                rings: artillery.map_or_else(Rings::default, |artillery| artillery.rings),
                nose_arc: nose_gun.map(|arc| arc.0),
                stun: stun.map_or(0, |weapon| weapon.0),
                spread: artillery.map_or_else(|| scatter.map_or(Fp::ZERO, |scatter| scatter.0), |artillery| artillery.spread),
            };
            let bomb_run = bomb_bay.and(turning).map(|turning| {
                let speed = flight.map_or(stats.max_speed, |flight| flight.speed);
                let step = turning.facing.scaled(speed);
                BombRun { velocity: Vec3Fp::new(step.x, step.y, Fp::ZERO), facing: turning.facing, speed, dives: flight.is_some_and(|flight| flight.dive > Fp::ZERO) }
            });
            Gunner {
                shooter,
                main,
                can_fire: !me.is_sub || torpedo.is_some() || launcher.is_some(),
                loaded: powered && launcher.as_ref().is_none_or(|launcher| launcher.automatic || launcher.stock > 0) && tractor.is_none_or(|beam| beam.holding.is_none()),
                combat,
                turret,
                discharge,
                discharge_target: discharge_order.map(|order| order.target),
                launcher,
                salvo,
                extras,
                flight,
                artillery,
                adjacency,
                order,
                builder,
                bomb_run,
                set_up,
                out: &mut out,
            }
            .take_turn();
        }
    }

    /// Ends the orders that are done, and starts the attacks that units began themselves.
    fn settle_orders(&mut self, after: Aftermath) {
        for id in after.finished_attacks {
            self.set_order(id, Order::IDLE);
        }
        self.start_scrambles(after.scrambles);
        self.start_chases(after.patrol_chases);
        // Each order to fire a nuclear missile fires one.
        for id in after.fired_nukes {
            let (_, entity) = self.find_unit(id).expect("it just fired");
            let owner = self.ecs.get::<&UnitStats>(entity).expect("units have stats").owner;
            if let Some(tally) = self.tallies.get_mut(owner.index()) {
                tally.missiles += 1;
            }
            let mut combat = self.ecs.get::<&mut Combat>(entity).expect("units have combat");
            (combat.ground_target, combat.forced_target, combat.target) = (None, None, None);
            drop(combat);
            self.set_order(id, Order::IDLE);
        }
        for id in after.finished_discharges {
            let (_, entity) = self.find_unit(id).expect("it just fired");
            let _ = self.ecs.remove_one::<DischargeOrder>(entity);
            self.set_order(id, Order::IDLE);
        }
    }
}

impl Gunner<'_, '_, '_, '_> {
    fn take_turn(mut self) {
        let ground = self.combat.ground_target;
        // The spot of a ground attack is nothing to a main weapon that cannot hit the ground: told
        // to shell a spot along with the tanks beside it, anti-air held its fire at every plane.
        let spot = ground.filter(|_| self.main.hits.ground && !self.main.tractor);
        let (may_pick, swap_kept) = self.follow_orders(spot);
        if (self.combat.target.is_none() || swap_kept) && may_pick && self.can_fire && self.shooter.searches {
            self.search();
        }
        // Looked at before the extra weapons, and before firing, which can drop the main target.
        let free_to_chase = self.free_to_chase(ground);
        self.scramble(ground);
        // A Discharge order takes over the gun, until it fires or its target is gone.
        if self.discharge_target.is_some_and(|target| self.shooter.field.locate(target).is_none()) {
            self.out.after.finished_discharges.push(self.shooter.id);
        }
        let laid = self.aim(spot);
        self.fire_discharge(&laid);
        let mut fired = self.fire_at_target(&laid);
        if let Some(spot) = spot {
            fired |= self.fire_at_ground(&laid, spot);
        }
        self.fire_extras(ground, fired, free_to_chase);
    }

    /// A unit follows its orders, but no weapon of it holds fire while it has something it
    /// could hit (the design owner, 2026-11-28): a ground attack's spot, or the target of
    /// an attack, is what the main weapon fires at while it is within reach; while it is
    /// not, the weapon fires at what else it can reach, and the order still decides where
    /// the unit goes.
    ///
    /// Returns whether it may pick a target of its own, and whether one it keeps may be swapped for
    /// one within reach.
    fn follow_orders(&mut self, ground: Option<Vec2Fp>) -> (bool, bool) {
        let Self { shooter, main, .. } = *self;
        let field = shooter.field;
        let combat = &mut *self.combat;
        if ground.is_none() && combat.forced_target.is_none() {
            (combat.line_blocked, combat.closing) = (false, None);
        }
        combat.blocked.expire(field.tick);
        let bombing = main.bombs || (main.hits.torpedo && self.flight.is_some());
        // A missile launcher picks no targets itself, and fires only the missiles it has built.
        let picks_targets = self.launcher.as_ref().is_none_or(|launcher| launcher.automatic);
        if let Some(spot) = ground {
            if main.bombs || main.spot_in_reach(&shooter, spot) {
                combat.target = None;
                return (false, false);
            }
            combat.target = combat.target.filter(|&target| main.can_engage_id(&shooter, target));
            return (picks_targets, false);
        }
        if let Some(forced) = combat.forced_target {
            // A fighter that went after an aircraft by itself gives up once its team loses
            // sight of it, and goes back to what it was doing. So does a unit on patrol that
            // went after an intruder: it goes back to its patrol.
            let scrambled = combat.chasing && (self.flight.is_some() || shooter.patrolling);
            let entry = field.locate(forced).filter(|entry| {
                // An automatic bombing run may pass outside sight before turning back.
                let bombing_run = !shooter.patrolling && !entry.is_air && bombing;
                !scrambled || (!shooter.hidden(entry.id) && (bombing_run || shooter.sensed(entry)))
            });
            return match entry {
                Some(entry) if main.can_engage(&shooter, entry) => {
                    combat.target = Some(forced);
                    (false, false)
                }
                Some(_) => {
                    (combat.line_blocked, combat.closing) = (false, None);
                    let blocked = combat.blocked;
                    combat.target = combat.target.filter(|&target| target != forced && main.can_engage_id(&shooter, target) && !blocked.contains(target));
                    (picks_targets, false)
                }
                None => {
                    (combat.forced_target, combat.chasing, combat.target) = (None, false, None);
                    self.out.after.finished_attacks.push(shooter.id);
                    (false, false)
                }
            };
        }
        // Drop a target that has died, moved out of range, or gone out of sight. On an
        // attack-move, a unit keeps its target until it dies, out of range or sight, as if
        // told to attack it, and goes after it, unless there is another within reach
        // to fire at. A bomber on an attack-move keeps its target between passes, too.
        // On a plain move or while idle, a fire-control target must be in reach; an idle
        // aircraft that wants to pursue one gets a real attack order below.
        // Movement does the chasing. Builders are left out, since their walks are among
        // their tasks, except one on patrol with nothing in hand. On patrol, a unit gives
        // up a target its team has lost sight of, and goes back to its patrol.
        let Some(target) = combat.target else { return (picks_targets, false) };
        let free_builder = self.builder.is_none_or(|builder| builder.tasks.is_empty() && shooter.patrolling);
        let sticky = self.order.kind == OrderKind::AttackMove && free_builder;
        // Not one too close for artillery, which could neither fire nor chase it.
        let in_reach = main.can_engage_id(&shooter, target);
        let keep = in_reach
            || field.locate(target).is_some_and(|entry| {
                sticky && main.can_hit(entry) && !shooter.hidden(entry.id) && main.far_enough(shooter.squared_distance(entry.x, entry.y)) && (!shooter.patrolling || shooter.sensed(entry))
            });
        // Nor one it cannot fire at now: a commander walking the seabed on an
        // attack-move stopped for a target it could never shoot, and stood there
        // under the water for the rest of the match.
        if !keep || !self.can_fire {
            combat.target = None;
        }
        (picks_targets, !in_reach && !bombing)
    }

    /// Looks for the main weapon's target. Rings grow outward, so units at the front of a battle stop
    /// early with the nearest enemy. Mobile units come first.
    fn search(&mut self) {
        let Self { shooter, main, .. } = *self;
        let field = shooter.field;
        let blocked: Blocked = self.combat.blocked;
        // A missile flies to where its target was, so a launcher picking its own looks over
        // its whole reach at once, for structures first, then what has stopped, and only
        // then what is moving, which it would miss.
        let mut ring = if main.missile.is_some() { main.range } else { (8i64 << FP_FRAC_BITS).max(main.range / 8) };
        // A shell or beam the ground would stop is not fired, and its target passed over
        // for a while; that is found here too, before it is picked, as the shot would go,
        // or a unit with more such targets in reach than it can pass over at once turned to
        // each in turn and never fired at the one it could hit (the nightly soak,
        // 2026-12-19: destroyers below a bank, walkers behind a rise).
        let direct = main.missile.is_none() && !main.bombs && !main.tractor && !main.high_arc && !main.hits.torpedo;
        let gun = shooter.gun_position(self.turret.as_deref());
        let from = raw_point(gun.0, gun.1, shooter.muzzle);
        // The targets within reach, nearest first, as `(rank, distance, id)` and where each is, so
        // that one the ground hides can be passed over for the next.
        let mut picks: Vec<((u8, i64, SimId), Vec3Fp, bool)> = Vec::new();
        loop {
            let radius = ring.min(main.range);
            shooter.for_each_enemy(main.hits, radius as i32, |other| {
                let distance = shooter.reach_distance(other);
                let reach = radius + i64::from(other.radius);
                if distance <= reach * reach && main.far_enough(distance) && shooter.sensed(other) && !shooter.hidden(other.id) && !blocked.contains(other.id) && main.can_hit(other) {
                    let rank = if main.missile.is_none() {
                        u8::from(other.is_structure)
                    } else if other.is_structure {
                        0
                    } else {
                        let (vx, vy) = (i64::from(other.velocity[0]), i64::from(other.velocity[1]));
                        1 + u8::from(vx * vx + vy * vy > MISSILE_STILL_SPEED_RAW * MISSILE_STILL_SPEED_RAW)
                    };
                    picks.push(((rank, distance, other.id), raw_point(other.x, other.y, other.z), other.is_air));
                }
            });
            picks.sort_unstable_by_key(|pick| pick.0);
            let found = picks.iter().find(|&&(_, to, air)| !direct || air || shot_is_clear(field.terrain, from, to, main.speed));
            if let Some(&((_, _, found), _, _)) = found {
                self.combat.target = Some(found);
                break;
            }
            if radius >= main.range {
                break;
            }
            picks.clear();
            ring *= 2;
        }
    }

    /// On patrol, an enemy within reach of any of its weapons is fought and chased, not only
    /// one its main weapon can hit: a fighter-bomber goes after an interceptor in its gun's
    /// reach, wherever it is from its nose, as if told to attack it (the design owner,
    /// 2026-11-28). Its main weapon's own targets come first, and its attack-move chases
    /// those. Its other weapons look in `fire_extras`, where this says they may.
    fn free_to_chase(&self, ground: Option<Vec2Fp>) -> bool {
        self.shooter.patrolling
            && self.order.kind == OrderKind::AttackMove
            && self.combat.target.is_none()
            && self.combat.forced_target.is_none()
            && ground.is_none()
            && self.discharge_target.is_none()
            && self.builder.is_none_or(|builder| builder.tasks.is_empty())
            && self.flight.is_none_or(|flight| flight.refit.is_none())
            && self.shooter.searches
    }

    /// An idle fighter, landed or circling, takes off after an enemy aircraft that comes
    /// within its gun's reach across the ground, as if told to attack it (the design
    /// owner, 2026-11-27). Other armed aircraft also take off after enemies in reach of their
    /// main weapon.
    fn scramble(&mut self, ground: Option<Vec2Fp>) {
        let Self { shooter, main, .. } = *self;
        let idle_aircraft = self.flight.is_some_and(|flight| flight.refit.is_none())
            && self.order.kind == OrderKind::Idle
            && self.combat.forced_target.is_none()
            && ground.is_none()
            && !shooter.patrolling
            && shooter.field.order_queues.binary_search_by_key(&shooter.id, |queue| queue.0).is_err();
        if !idle_aircraft {
            return;
        }
        // A fighter, whose anti-air is fixed to its nose: the reach of that gun.
        let nose_reach = (main.nose_arc.is_some() && main.hits.air)
            .then_some(self.combat.range)
            .or_else(|| self.extras.as_deref().and_then(|extras| extras.0.iter().find(|weapon| weapon.arc.is_some() && weapon.hits_air).map(|weapon| weapon.range)));
        let mut best: Option<(i64, SimId)> = None;
        if let Some(reach) = nose_reach.filter(|_| shooter.searches) {
            let reach = i64::from(reach.to_bits());
            let aircraft = Hits { air: true, ground: false, torpedo: false, submarines_only: false };
            shooter.for_each_enemy(aircraft, reach as i32, |other| {
                let distance = shooter.squared_distance(other.x, other.y);
                let within = reach + i64::from(other.radius);
                if other.is_air && distance <= within * within && shooter.sensed(other) && !shooter.hidden(other.id) {
                    keep_least(&mut best, (distance, other.id));
                }
            });
        }
        let target = best.map(|(_, found)| found).or_else(|| self.combat.target.filter(|&target| main.can_engage_id(&shooter, target)));
        if let Some(target) = target {
            self.out.after.scrambles.push((target, shooter.id));
        }
    }

    /// Turns the main weapon to what it will fire at, and finds whether it points there.
    fn aim(&mut self, ground: Option<Vec2Fp>) -> Laid {
        let Self { shooter, main, .. } = *self;
        let field = shooter.field;
        let target = self.discharge_target.and_then(|target| field.locate(target)).or_else(|| self.combat.target.and_then(|target| field.locate(target)));
        // On its way to a spot out of reach, it aims at what it fires at meanwhile (`follow_orders`).
        let ground = ground.filter(|&spot| main.bombs || target.is_none() || main.spot_in_reach(&shooter, spot));
        // A gun on a turret aims and fires from where the turret sits on the hull.
        let gun = shooter.gun_position(self.turret.as_deref());
        let turreted = self.turret.is_some();
        // A turret swivels to its target, or back to where it rests without one, and only fires once it points there.
        let aimed = match self.turret.as_deref_mut() {
            // A gun fixed to the nose fires only at what is within its arc of straight ahead.
            None => main.nose_arc.filter(|_| shooter.front.is_some()).is_none_or(|arc| {
                let at = match ground {
                    Some(spot) => Some((spot.x.to_bits(), spot.y.to_bits())),
                    None => target.map(|entry| (entry.x, entry.y)),
                };
                at.is_some_and(|at| shooter.within_arc(arc, gun, at))
            }),
            Some(turret) => {
                // It lays its barrels along the shot it would fire: at where its target will
                // be, on the arc the shell will fly, as `PendingShot` resolves it.
                let from = shooter.leaves_from(gun, main.hits.torpedo);
                let laid = match (ground, target) {
                    (Some(spot), _) => Some(field.launch(from, field.ground_aim(spot), main.speed, None, false, main.lobbed)),
                    (None, Some(entry)) => {
                        let to = raw_point(entry.x, entry.y, entry.z);
                        let discharging = self.discharge_target == Some(entry.id);
                        Some(if main.missile.is_some() || (!discharging && main.homes_on(entry)) {
                            to - from
                        } else {
                            field.launch(from, to, main.speed, Some(entry), !discharging && main.fused_at(entry), main.lobbed.filter(|_| !discharging))
                        })
                    }
                    (None, None) => None,
                };
                lay_turret(turret, laid, shooter.front)
            }
        };
        // A broadside goes off all at once: the main weapon waits until each of its guns that
        // has a target points at it (as they did last tick), so that the first volley is whole.
        let aimed = aimed && self.extras.as_deref().is_none_or(|extras| extras.0.iter().all(|weapon| !weapon.broadside || weapon.aimed || weapon.target.is_none()));
        let snap = if aimed || turreted || ground.is_some() || self.discharge_target.is_some() { None } else { self.snap(gun) };
        Laid { gun, aimed: aimed || snap.is_some(), snap }
    }

    /// A gun fixed to the nose never lets a shot go by: ready, with its own target outside
    /// its arc or none at all, it fires at the nearest it can hit inside the arc, and keeps
    /// steering for its own (the design owner, 2026-11-26).
    fn snap(&self, gun: (i32, i32)) -> Option<SimId> {
        let Self { shooter, main, .. } = *self;
        let arc = main.nose_arc?;
        if !shooter.aloft || !self.can_fire || self.combat.ticks_until_ready > 0 {
            return None;
        }
        let mut best: Option<(i64, SimId)> = None;
        // Not under the water: a torpedo never goes off in passing.
        shooter.for_each_enemy(Hits { torpedo: false, ..main.hits }, main.range as i32, |other| {
            // The arc last: it takes a square root, and most enemies the search finds are out of range.
            if main.can_engage(&shooter, other) && shooter.within_arc(arc, gun, (other.x, other.y)) {
                keep_least(&mut best, (shooter.reach_distance(other), other.id));
            }
        });
        best.map(|(_, found)| found)
    }

    /// Discharge fires in range, once aimed and reloaded, if the team has the energy stored. By the
    /// inspiration's rule, nothing is spent until the shell lands.
    fn fire_discharge(&mut self, laid: &Laid) {
        let shooter = self.shooter;
        let (Some(target), Some(weapon), true) = (self.discharge_target, self.discharge.as_deref_mut(), self.can_fire && shooter.aloft) else { return };
        let Some(entry) = shooter.field.locate(target).filter(|entry| self.main.can_engage(&shooter, entry)) else { return };
        let energy = self.out.economies[shooter.stats.owner.index()].energy;
        if laid.aimed && weapon.ticks_until_ready == 0 && energy >= weapon.def.energy_required {
            self.out.shots.push(PendingShot {
                discharge: Some(weapon.def),
                lead: Some(entry.entity),
                ..shooter.shot(raw_point(laid.gun.0, laid.gun.1, shooter.muzzle), raw_point(entry.x, entry.y, entry.z), self.main.speed, weapon.def.max_damage)
            });
            weapon.ticks_until_ready = weapon.def.reload_ticks;
            self.out.after.finished_discharges.push(shooter.id);
        }
    }

    /// The energy a shot of the main weapon needs: artillery's, less beside generators.
    fn weapon_energy(&self) -> Res {
        self.artillery.map_or(Res::ZERO, |artillery| Adjacency::less(artillery.energy_per_shot, self.adjacency.map_or(0, |adjacency| adjacency.weapon_energy_discount)))
    }

    /// The main weapon's reload: artillery's is faster beside generators.
    fn reload(&self) -> u32 {
        match (self.artillery, self.adjacency) {
            (Some(_), Some(adjacency)) => {
                let ticks = i64::from(self.combat.reload_ticks) * (ADJACENCY_SCALE - i64::from(adjacency.reload_discount)) / ADJACENCY_SCALE;
                ticks.max(1) as u32
            }
            _ => self.combat.reload_ticks,
        }
    }

    /// Whether the main weapon could fire this tick, wherever its target is.
    fn ready(&self, laid: &Laid) -> bool {
        let charged = self.out.economies[self.shooter.stats.owner.index()].energy >= self.weapon_energy();
        self.combat.ticks_until_ready == 0 && laid.aimed && self.loaded && charged && self.can_fire && self.set_up && self.shooter.aloft
    }

    /// Whether a bomb let go now would land on something `radius` wide at `to`. It falls to the
    /// ground, or over the sea to the water's surface, where it bursts. A bomber bombs only from the
    /// height it is flying at, half its elevation out of fuel, not while taking off or landing.
    fn bomb_lands(&self, run: BombRun, to: Vec3Fp, radius: i32, velocity: [i32; 2]) -> bool {
        let Shooter { me, muzzle, aloft, .. } = self.shooter;
        let reach = (self.main.splash + Fp::from_bits(radius)) / 2;
        // A dive bomber's small blast leaves a window shorter than the two close in a tick, which it
        // could step over pass after pass: it lets go wherever the blast still touches the target, or
        // within half a tick of the best moment.
        let closing = run.speed + Fp::from_bits(velocity[0].abs().saturating_add(velocity[1].abs()));
        let reach = if run.dives { (reach * 2).max(closing / 2 + Fp::ONE) } else { reach };
        aloft && bomb_lands_on(raw_point(me.x, me.y, muzzle), run.facing, run.speed, to, velocity, reach)
    }

    /// Fires the main weapon at its target, or a nose gun's passing one. Returns whether it fired,
    /// which sets off its broadside.
    fn fire_at_target(&mut self, laid: &Laid) -> bool {
        let Self { shooter, main, bomb_run, .. } = *self;
        let field = shooter.field;
        // While aiming a Discharge elsewhere, the gun does not fire at anything else.
        let gun_free = self.discharge_target.is_none_or(|target| self.combat.target == Some(target));
        let Some(target) = laid.snap.or(self.combat.target).filter(|_| gun_free && self.ready(laid)) else { return false };
        let entry = field.locate(target).expect("target was just validated or found");
        let (from, to) = (shooter.leaves_from(laid.gun, main.hits.torpedo), raw_point(entry.x, entry.y, entry.z));
        // Missiles at aircraft steer themselves to them; guns' and flak's shells fly
        // straight to where the aircraft will be.
        let fused = main.fused_at(entry);
        let homing = main.homes_on(entry).then_some(target);
        // Missiles, bombs and shots at aircraft are never blocked by the ground, and
        // a high arc, as a battleship's, comes down on its aim from above.
        let direct = main.missile.is_none() && homing.is_none() && bomb_run.is_none() && !main.tractor && !fused && !main.high_arc;
        let clear = !direct || shot_is_clear(field.terrain, from, to, main.speed);
        let ordered = self.combat.forced_target == Some(target);
        // A target the player ordered is walked closer to until the shot is clear, rather
        // than shelling the ground in the way. Artillery lobs over most of it, and fires.
        if ordered {
            self.combat.line_blocked = !clear && !main.artillery && self.combat.still_closing([shooter.me.x, shooter.me.y], field.tick);
            if clear {
                self.combat.closing = None;
            }
        }
        // A stick of bombs (a bomber's `salvo`) starts on its target and walks on
        // from it, a bomb each time one is ready, along the bomber's course.
        let stick_started = self.salvo.as_ref().is_some_and(|salvo| salvo.fired > 0);
        if bomb_run.is_some_and(|run| !stick_started && !self.bomb_lands(run, Vec3Fp::new(to.x, to.y, field.surface(to.xy())), entry.radius, entry.velocity)) {
            return false; // Not over it yet.
        }
        if !clear && !ordered {
            // A target picked by the unit itself is passed over for a while.
            self.combat.blocked.add(target, field.tick + BLOCKED_TARGET_TICKS);
            self.combat.target = None;
            return false;
        }
        if self.combat.line_blocked {
            return false; // Walking closer: no shot yet.
        }
        if main.tractor {
            // It takes hold, once the cleanup has checked the unit can be lifted.
            self.out.grabs.push((shooter.id, target));
            self.combat.ticks_until_ready = self.reload();
            return false;
        }
        self.fire_main(PendingShot {
            homing,
            underwater: main.hits.torpedo,
            // Every shell leads, artillery's too. Bombs, shots that home, and cruise missiles, which fly to
            // where the target was at launch, do not.
            lead: (main.missile.is_none() && homing.is_none() && bomb_run.is_none()).then_some(entry.entity),
            fused,
            flak: fused && main.flak,
            ..shooter.shot(from, to, main.speed, self.combat.projectile_damage)
        });
        true
    }

    /// Fires the main weapon at the spot of a ground attack. Returns whether it fired.
    fn fire_at_ground(&mut self, laid: &Laid, spot: Vec2Fp) -> bool {
        let Self { shooter, main, bomb_run, .. } = *self;
        let field = shooter.field;
        let in_reach = match bomb_run {
            Some(run) => self.bomb_lands(run, Vec3Fp::new(spot.x, spot.y, field.surface(spot)), 0, [0, 0]),
            None => main.spot_in_reach(&shooter, spot),
        };
        if !in_reach {
            (self.combat.line_blocked, self.combat.closing) = (false, None);
            return false;
        }
        let (from, to) = (shooter.leaves_from(laid.gun, main.hits.torpedo), field.ground_aim(spot));
        // A shell that would come down on a rise in between, or short on a slope, is not
        // fired: the unit walks closer. Bombs, missiles and artillery go over.
        if self.combat.ticks_until_ready == 0 && laid.aimed && self.loaded && bomb_run.is_none() && main.missile.is_none() && !main.artillery && !main.high_arc {
            let lands = shot_lands_near(field.terrain, from, to, main.speed, main.splash.max(fp_int(GROUND_SHOT_REACH_UNITS)));
            self.combat.line_blocked = !lands && self.combat.still_closing([shooter.me.x, shooter.me.y], field.tick);
            if lands {
                self.combat.closing = None;
            }
        }
        if !self.ready(laid) || self.combat.line_blocked {
            return false;
        }
        self.fire_main(shooter.shot(from, to, main.speed, self.combat.projectile_damage));
        true
    }

    /// Lets a shot of the main weapon go, with what every one of its shots carries, and spends its
    /// energy, its reload, and its missile.
    fn fire_main(&mut self, shot: PendingShot) {
        let main = self.main;
        self.out.shots.push(PendingShot { splash: main.splash, missile: main.missile, bomb: self.bomb_run.map(|run| run.velocity), spread: main.spread, stun: main.stun, lobbed: main.lobbed, pierces: main.pierces, rings: main.rings, ..shot });
        let (energy, reload) = (self.weapon_energy(), self.reload());
        self.out.economies[self.shooter.stats.owner.index()].energy -= energy;
        self.combat.ticks_until_ready = self.salvo.as_mut().map_or(reload, |salvo| salvo.fire(reload));
        if let Some(launcher) = self.launcher.as_mut() {
            launcher.stock = launcher.stock.saturating_sub(1);
            if launcher.strategic {
                self.out.after.fired_nukes.push(self.shooter.id);
            }
        }
    }

    /// Each extra weapon picks its own target: the ordered one if it can hit it, or else
    /// the nearest it can, mobile units first. A ground attack takes over those that hit the ground.
    fn fire_extras(&mut self, ground: Option<Vec2Fp>, main_fired: bool, mut free_to_chase: bool) {
        let shooter = self.shooter;
        let field = shooter.field;
        let Some(extras) = self.extras.as_deref_mut() else { return };
        // A broadside's guns fire only with the main weapon: each time it fires, they are
        // due once more, in turn after it, a ripple apart, so that they land as one volley.
        let mut in_turn = 0;
        // What the unit's weapons already have, for an experimental's turrets to pass over.
        let mut taken: Vec<SimId> = self.combat.target.into_iter().chain(extras.0.iter().filter_map(|weapon| weapon.target)).collect();
        for weapon in &mut extras.0 {
            if main_fired && weapon.broadside {
                in_turn += 1;
                weapon.due = true;
                weapon.ticks_until_ready = in_turn * BROADSIDE_RIPPLE_TICKS + 1;
            }
            weapon.ticks_until_ready = weapon.ticks_until_ready.saturating_sub(1);
            if let Some(salvo) = weapon.salvo.as_mut() {
                salvo.tick();
            }
            weapon.blocked.expire(field.tick);
            let reach = i64::from(weapon.range.to_bits());
            let spot = ground.filter(|&spot| weapon.hits_ground && shooter.squared_distance_to(spot) <= reach * reach);
            pick_extra_target(&shooter, weapon, spot, self.combat.forced_target, &mut taken);
            // On patrol, the nearest enemy in its reach, ahead or not, is one to go after.
            if free_to_chase {
                let mut best: Option<(bool, i64, SimId)> = None;
                shooter.for_each_enemy(Hits::of(weapon), reach as i32, |other| {
                    if extra_reaches(&shooter, weapon, other) {
                        keep_least(&mut best, (other.is_structure, shooter.squared_distance(other.x, other.y), other.id));
                    }
                });
                if let Some((_, _, found)) = best {
                    self.out.after.patrol_chases.push((found, shooter.id));
                    free_to_chase = false;
                }
            }
            let gun = shooter.gun_position(weapon.turret.as_ref());
            aim_extra(&shooter, weapon, gun, spot);
            let ready = shooter.aloft && weapon.ticks_until_ready == 0 && weapon.aimed && (!weapon.broadside || weapon.due) && (!weapon.sets_up || self.set_up);
            if ready && (!shooter.me.is_sub || weapon.torpedo || weapon.missile_height.is_some()) {
                self.out.shots.extend(fire_extra(&shooter, weapon, gun, spot));
            }
        }
    }
}

/// Points a turret along a shot, or back to where it rests without one. Returns whether it points
/// there.
fn lay_turret(turret: &mut Turret, shot: Option<Vec3Fp>, front: Option<Vec2Fp>) -> bool {
    match (shot, front) {
        (Some(velocity), _) => turret.lay(velocity),
        (None, Some(front)) => {
            turret.stand_down(front);
            false
        }
        (None, None) => false,
    }
}

/// Whether an extra weapon could hit an enemy its team senses, from where the unit stands, whichever
/// way it faces. Artillery turrets cannot hit what is closer than their least range.
fn extra_reaches(shooter: &Shooter, weapon: &ExtraWeapon, entry: &GridEntry) -> bool {
    let within = i64::from(weapon.range.to_bits()) + i64::from(entry.radius);
    let least = i64::from(weapon.min_range.to_bits());
    shooter.reach_distance(entry) <= within * within
        && shooter.squared_distance(entry.x, entry.y) >= least * least
        && Hits::of(weapon).can_hit(entry)
        && shooter.sensed(entry)
        && !shooter.hidden(entry.id)
}

/// Whether an extra weapon could fire at an enemy now. A gun fixed to the nose, as a
/// fighter-bomber's, hits only what is within its arc of straight ahead, so the aircraft must turn
/// to aim it. With its target outside the arc, it fires at the nearest it can hit inside, as a nose
/// gun does.
fn extra_can_use(shooter: &Shooter, weapon: &ExtraWeapon, entry: &GridEntry) -> bool {
    extra_reaches(shooter, weapon, entry) && weapon.arc.is_none_or(|arc| shooter.within_arc(arc, (shooter.me.x, shooter.me.y), (entry.x, entry.y))) && !weapon.blocked.contains(entry.id)
}

/// Picks an extra weapon's target. `spot` is the ground attack's, if it takes the weapon over, and
/// `taken` what the unit's weapons are already firing at.
fn pick_extra_target(shooter: &Shooter, weapon: &mut ExtraWeapon, spot: Option<Vec2Fp>, forced: Option<SimId>, taken: &mut Vec<SimId>) {
    let field = shooter.field;
    if spot.is_some() {
        weapon.target = None;
        return;
    }
    if let Some(forced) = forced.filter(|&forced| field.locate(forced).is_some_and(|entry| extra_can_use(shooter, weapon, entry))) {
        weapon.target = Some(forced);
        return;
    }
    let keeps = weapon.target.and_then(|target| field.locate(target)).is_some_and(|entry| extra_can_use(shooter, weapon, entry));
    let shared = weapon.spreads && weapon.ticks_until_ready == 0 && weapon.target.is_some_and(|held| taken.iter().filter(|&&other| other == held).count() > 1);
    if keeps && !shared {
        return;
    }
    if let Some(index) = weapon.target.and_then(|held| taken.iter().position(|&other| other == held)) {
        taken.swap_remove(index);
    }
    weapon.target = None;
    // A nose gun looks every tick it is ready, as its target comes and goes from
    // its arc, and so does an experimental's turret, as its targets fall.
    if !((weapon.arc.is_some() || weapon.spreads) && weapon.ticks_until_ready == 0 && shooter.aloft) && !shooter.searches {
        return;
    }
    // As the main gun's search, it passes over what the ground hides before picking it: with more
    // such targets nearer than it can pass over at once, it went round them for good and never
    // fired at the one it could hit (issue 302: a destroyer below a bank, five walkers behind it).
    let direct = weapon.missile_height.is_none() && !weapon.torpedo && !weapon.lobbed;
    let from = shooter.leaves_from(shooter.gun_position(weapon.turret.as_ref()), weapon.torpedo);
    // Each with where it is, if the ground could stop a shot at it.
    let mut picks: Vec<((u8, i64, SimId), Option<Vec3Fp>)> = Vec::new();
    shooter.for_each_enemy(Hits::of(weapon), weapon.range.to_bits(), |other| {
        if extra_can_use(shooter, weapon, other) {
            let rank = 2 * u8::from(weapon.spreads && taken.contains(&other.id)) + u8::from(other.is_structure);
            picks.push(((rank, shooter.squared_distance(other.x, other.y), other.id), (direct && !other.is_air).then(|| raw_point(other.x, other.y, other.z))));
        }
    });
    picks.sort_unstable_by_key(|pick| pick.0);
    let found = picks.iter().find(|(_, to)| to.is_none_or(|to| shot_is_clear(field.terrain, from, to, weapon.projectile_speed)));
    weapon.target = found.map(|&((_, _, found), _)| found);
    taken.extend(weapon.target);
}

/// Turns an extra weapon's turret to its target. Its barrels follow the shot it would fire, as the
/// main gun's do.
fn aim_extra(shooter: &Shooter, weapon: &mut ExtraWeapon, gun: (i32, i32), spot: Option<Vec2Fp>) {
    let field = shooter.field;
    let target = weapon.target.and_then(|target| field.locate(target));
    let from = shooter.leaves_from(gun, weapon.torpedo);
    let (speed, lobbed) = (weapon.projectile_speed, weapon.lobbed.then_some(ARC_PERMILLE));
    let Some(turret) = weapon.turret.as_mut() else {
        weapon.aimed = true;
        return;
    };
    let shot = match (spot, target) {
        (Some(spot), _) => Some(field.launch(from, field.ground_aim(spot), speed, None, false, lobbed)),
        (None, Some(entry)) => {
            let to = raw_point(entry.x, entry.y, entry.z);
            let fused = !weapon.homing && !weapon.torpedo && entry.is_air;
            Some(if weapon.missile_height.is_some() || (entry.is_air && weapon.homing) || weapon.torpedo { to - from } else { field.launch(from, to, speed, Some(entry), fused, lobbed.filter(|_| !fused)) })
        }
        (None, None) => None,
    };
    weapon.aimed = lay_turret(turret, shot, shooter.front);
}

/// Fires an extra weapon that is ready, unless it has no target or the ground is in the way.
fn fire_extra(shooter: &Shooter, weapon: &mut ExtraWeapon, gun: (i32, i32), spot: Option<Vec2Fp>) -> Option<PendingShot> {
    let field = shooter.field;
    let target = weapon.target.and_then(|target| field.locate(target)).filter(|_| spot.is_none());
    let from = shooter.leaves_from(gun, weapon.torpedo);
    let to = match (spot, target) {
        (Some(spot), _) => field.ground_aim(spot),
        (None, Some(entry)) => raw_point(entry.x, entry.y, entry.z),
        (None, None) => return None,
    };
    let missile = weapon.missile_height.map(|cruise_height| MissileShot { cruise_height, strategic: false, inner_radius: Fp::ZERO, inner_damage: Fp::ZERO });
    let homing = target.filter(|entry| missile.is_none() && ((entry.is_air && weapon.homing) || weapon.torpedo)).map(|entry| entry.id);
    let fused = !weapon.homing && !weapon.torpedo && missile.is_none() && target.is_some_and(|entry| entry.is_air);
    // Missiles fly over the ground. A shell the ground would stop is not fired, and
    // the weapon looks again.
    if let Some(entry) = target.filter(|_| missile.is_none() && homing.is_none() && !fused && !weapon.lobbed && !shot_is_clear(field.terrain, from, to, weapon.projectile_speed)) {
        // Passed over for a while, the ordered target too: an extra weapon does
        // not walk its unit closer, so it fires at what it can hit meanwhile.
        weapon.blocked.add(entry.id, field.tick + BLOCKED_TARGET_TICKS);
        weapon.target = None;
        return None;
    }
    weapon.ticks_until_ready = weapon.fired();
    weapon.due = false;
    Some(PendingShot {
        splash: weapon.splash,
        missile,
        homing,
        spread: weapon.spread,
        underwater: weapon.torpedo,
        stun: weapon.stun_ticks,
        lead: target.filter(|_| missile.is_none() && homing.is_none()).map(|entry| entry.entity),
        fused,
        flak: fused && weapon.flak,
        lobbed: (weapon.lobbed && missile.is_none() && homing.is_none() && !fused).then_some(ARC_PERMILLE),
        ..shooter.shot(from, to, weapon.projectile_speed, weapon.damage)
    })
}

/// Turning what was fired into projectiles.
impl SimWorld {
    fn spawn_shot(&mut self, shot: PendingShot) {
        if let Some(missile) = shot.missile {
            // A nuclear missile waits for its silo's doors to open.
            if missile.strategic {
                self.silo_launches.push(SiloLaunch { shot, ticks: 0 });
            } else {
                self.spawn_missile(shot, missile);
            }
        } else if let Some(target) = shot.homing {
            self.spawn_homing(shot, target);
        } else if let Some(velocity) = shot.bomb {
            self.spawn_bomb(shot, velocity);
        } else if is_beam(shot.speed) {
            self.spawn_beam(shot);
        } else {
            self.spawn_shell(shot);
        }
    }

    /// Spawns a shot's projectile, flying at `velocity` for `lifetime_ticks` and passing its own side
    /// by for `allied_safe_ticks`, with the component that makes it what it is.
    fn launch_shot(&mut self, shot: &PendingShot, velocity: Vec3Fp, lifetime_ticks: u32, allied_safe_ticks: u32) -> (SimId, hecs::Entity) {
        let projectile = Projectile { velocity, damage: shot.damage, source: shot.source, source_team: shot.team, lifetime_ticks, splash_radius: shot.splash, allied_safe_ticks };
        let id = self.spawn_projectile(shot.from, projectile);
        let spawned = *self.projectiles.last().filter(|last| last.0 == id).expect("just spawned");
        if shot.stun > 0 {
            self.ecs.insert_one(spawned.1, Stunning(shot.stun)).expect("just spawned");
        }
        spawned
    }

    fn mark(&mut self, projectile: hecs::Entity, component: impl hecs::Component) {
        self.ecs.insert_one(projectile, component).expect("just spawned");
    }

    /// A cruise missile, with plenty of time for the climb, the cruise, and the dive. It never hits a
    /// friend.
    fn spawn_missile(&mut self, shot: PendingShot, MissileShot { cruise_height, strategic, inner_radius, inner_damage }: MissileShot) {
        let distance = sqrt_wide((shot.to - shot.from).xy().length_squared());
        let lifetime = (distance / shot.speed.max(Fp::ONE)).to_num::<u32>() * 2 + 100;
        let (id, entity) = self.launch_shot(&shot, Vec3Fp::ZERO, lifetime, lifetime);
        self.mark(entity, Missile { target: shot.to.xy(), speed: shot.speed, cruise_height, strategic, inner_radius, inner_damage });
        self.missiles.push((id, entity));
    }

    /// An anti-air missile or a torpedo, which steers itself to its target.
    fn spawn_homing(&mut self, shot: PendingShot, target: SimId) {
        let distance = sqrt_wide(shot.from.distance_squared(&shot.to));
        // A torpedo only keeps up with a ship sailing away while it gathers speed, so it is
        // given that time on top.
        let speeding_up = if shot.underwater { TORPEDO_SPEED_UP_TICKS as u32 } else { 0 };
        let lifetime = (distance / shot.speed.max(Fp::ONE)).to_num::<u32>() * 3 + 10 + speeding_up;
        let (_, entity) = self.launch_shot(&shot, Vec3Fp::ZERO, lifetime, 0);
        let speed = if shot.underwater { shot.speed / fp_int(TORPEDO_LAUNCH_SHARE) } else { shot.speed };
        self.mark(entity, Homing { target, speed, top_speed: shot.speed, underwater: shot.underwater, lure: None });
    }

    fn spawn_bomb(&mut self, shot: PendingShot, velocity: Vec3Fp) {
        let safe = if self.config.friendly_fire { BOMB_LIFETIME_TICKS } else { 0 };
        let (_, entity) = self.launch_shot(&shot, velocity, BOMB_LIFETIME_TICKS, safe);
        self.mark(entity, Falling);
    }

    /// A beam crosses to where it was aimed within this tick, in a straight line, and is
    /// spent: the projectile step takes it there, and it strikes the first enemy, dome, or
    /// rise in the ground on the way. It never hits a friend.
    fn spawn_beam(&mut self, shot: PendingShot) {
        let beam = PendingShot { splash: Fp::ZERO, stun: 0, ..shot };
        let (_, entity) = self.launch_shot(&beam, shot.to - shot.from, 1, 1);
        self.mark(entity, Beam { from: shot.from });
    }

    /// A gun's, artillery's or flak's shell, aimed where its target will be when it arrives.
    fn spawn_shell(&mut self, shot: PendingShot) {
        let target_velocity = shot.lead.and_then(|target| self.ecs.get::<&Velocity>(target).ok().map(|velocity| velocity.0));
        // Guns and flak aim along the aircraft's course and its steady turn.
        let turn = shot.lead.and_then(|target| self.ecs.get::<&Flight>(target).ok().map(|flight| flight.turn)).unwrap_or(Vec2Fp::new(Fp::ONE, Fp::ZERO));
        let terrain = &self.terrain;
        let Aim { to: aim, least_ticks, flak_ticks } = lead_aim(shot.from, shot.to, shot.speed, shot.fused, target_velocity, turn, |at| terrain.height_at(at).max(terrain.water_level()));
        // Flak and anti-air guns scatter the more, the faster the aircraft and the longer the
        // shell is in the air: the guess at where it will be is only as good as its course is
        // steady.
        let spread = match (flak_ticks, target_velocity) {
            (Some(ticks), Some(velocity)) => {
                let speed = sqrt_wide(velocity.xy().length_squared());
                shot.spread + speed * i32::try_from(ticks).unwrap_or(i32::MAX) / if shot.flak { FLAK_LEAD_ERROR } else { GUN_LEAD_ERROR }
            }
            _ => shot.spread,
        };
        if !shot.rings.is_empty() {
            self.spawn_rings(&shot, aim, least_ticks);
            return;
        }
        let to = self.scatter(shot.team, aim, spread);
        // Flak flies straight, in three dimensions, to where it was aimed, and bursts there.
        if let Some(ticks) = flak_ticks {
            let offset = to - shot.from;
            let ticks = i32::try_from(ticks).unwrap_or(1).max(1);
            let velocity = Vec3Fp::new(offset.x / ticks, offset.y / ticks, offset.z / ticks);
            let (_, entity) = self.launch_shot(&PendingShot { stun: 0, ..shot }, velocity, ticks as u32, 0);
            self.mark(entity, Fused);
            return;
        }
        // An artillery shell takes as long as a flat one would, so it leads the same, but
        // falls under a gravity of its own that sends it up in a high arc and down on its aim.
        let (solution, lobbed) = if let Some(arc) = shot.lobbed {
            let (solution, gravity) = lobbed_solution(shot.from, to, shot.speed, least_ticks, arc);
            (solution, Some(gravity))
        } else {
            (firing_solution_within(shot.from, to, shot.speed, least_ticks), None)
        };
        let safe = if self.config.friendly_fire { solution.flight_ticks } else { 0 };
        // Long enough to fly past a dodging target and reach the ground.
        let (_, entity) = self.launch_shot(&shot, solution.velocity, solution.flight_ticks + solution.flight_ticks / 2 + 10, safe);
        if let Some(def) = shot.discharge {
            self.mark(entity, Discharged { def });
        }
        if let Some(gravity) = lobbed {
            self.mark(entity, Lobbed(gravity));
        }
        if shot.pierces {
            self.mark(entity, Piercing);
        }
    }

    /// Every shell of a volley of rings (`WeaponDef::rings`), each to its own place round the aim. All
    /// leave together, and each takes as long as its ring needs to land as one: the widest as soon as
    /// its farthest shell can be there, and each closer in `RING_TICKS` after the one outside it.
    fn spawn_rings(&mut self, shot: &PendingShot, aim: Vec3Fp, least_ticks: u32) {
        let arc = shot.lobbed.unwrap_or(ARC_PERMILLE);
        let farthest = sqrt_wide((aim - shot.from).xy().length_squared()) + shot.rings.reach();
        let soonest = (farthest / shot.speed.max(Fp::ONE)).to_num::<u32>() + 1;
        for (index, ring) in shot.rings.iter().enumerate() {
            let ticks = soonest.max(least_ticks) + index as u32 * RING_TICKS;
            for shell in 0..ring.shells {
                let (x, y) = round_a_circle(shell, ring.shells);
                // A half turn for the other side, so that a mirrored match stays one.
                let radius = if shot.team == Team::Red { -ring.radius } else { ring.radius };
                let spot = Vec2Fp::new(aim.x + x * radius, aim.y + y * radius);
                // Just under the ground, so that rounding never leaves a shell a step above it, to
                // land a tick late and far beyond.
                let ground = self.terrain.height_at(spot).max(self.terrain.water_level()) - fp_int(2);
                let (solution, gravity) = lobbed_solution(shot.from, Vec3Fp::new(spot.x, spot.y, ground), shot.speed, ticks, arc);
                let safe = if self.config.friendly_fire { solution.flight_ticks } else { 0 };
                let (_, entity) = self.launch_shot(shot, solution.velocity, solution.flight_ticks + solution.flight_ticks / 2 + 10, safe);
                self.mark(entity, Lobbed(gravity));
                if shot.pierces {
                    self.mark(entity, Piercing);
                }
            }
        }
    }

    /// Where a shell with a spread, artillery's or a scattering gun's, lands: somewhere within it of
    /// where it was aimed.
    fn scatter(&mut self, team: Team, aim: Vec3Fp, spread: Fp) -> Vec3Fp {
        if spread <= Fp::ZERO {
            return aim;
        }
        let stream = &mut self.scatter_rngs[team.index()];
        loop {
            let (x, y) = (stream.range_fp(-spread, spread), stream.range_fp(-spread, spread));
            if wide_mul(x, x) + wide_mul(y, y) <= wide_mul(spread, spread) {
                let (x, y) = if team == Team::Red { (-x, -y) } else { (x, y) };
                return Vec3Fp::new(aim.x + x, aim.y + y, aim.z);
            }
        }
    }
}

/// The direction of place `index` of `count` evenly round a circle, from straight right.
fn round_a_circle(index: u32, count: u32) -> (Fp, Fp) {
    let tenths = index * 3_600 / count;
    let (cos, sin) = crate::math::fp::cos_sin_tenths_of_degree(tenths % 900);
    match tenths / 900 {
        0 => (cos, sin),
        1 => (-sin, cos),
        2 => (-cos, -sin),
        _ => (sin, -cos),
    }
}
