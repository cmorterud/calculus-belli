//! Where the ground stops a gun's shells, for showing on the map what a range ring alone does not:
//! a frigate below a bank has an extractor in range and no shot at it (the design owner,
//! 2027-01-02). It flies each shot as the simulation would before firing it
//! (`combat::shot_is_clear`), in the input layer only, so nothing here changes what a unit does.

use crate::math::fp::{fp_int, Fp, Vec2Fp, Vec3Fp};
use crate::sim::blueprints::{Blueprint, BlueprintDb, Targets, WeaponDef, WeaponKind};
use crate::sim::combat::shot_is_clear;
use crate::sim::components::SimId;
use crate::sim::terrain::Terrain;
use crate::sim::world::UnitView;

/// How far over the ground a shot is aimed: the middle of an extractor or a tank.
const AIM_HEIGHT_UNITS: i32 = 10;

/// The ground is looked at every this many units, or further apart where that would fly more than
/// `MOST_SHOTS` shots, as for a big group: every gun is tried at a spot until one has a shot.
const SPACING_UNITS: f64 = 20.0;
const MOST_SHOTS: f64 = 12_000.0;

/// How far apart the hatching's lines are, along the map's axes.
const HATCH_UNITS: f64 = 60.0;

/// Whether the ground can stop a weapon's shot at the ground. Missiles, bombs, and shells that go
/// up in a high arc come down on their aim; an aircraft fires from over the hills.
pub fn fires_flat(def: &Blueprint, weapon: &WeaponDef) -> bool {
    matches!(weapon.kind, WeaponKind::Shell | WeaponKind::Laser) && !weapon.artillery && !weapon.lobbed && !weapon.targets.is_torpedo() && !def.is_air()
}

pub fn hits_ground(weapon: &WeaponDef) -> bool {
    matches!(weapon.targets, Targets::Ground | Targets::Both)
}

/// A weapon that fires at the ground, where it is.
struct Gun {
    at: [f64; 2],
    muzzle: Vec3Fp,
    range: f64,
    /// How fast its shells go if they fly flat, or nothing for one that fires over the ground.
    flat: Option<Fp>,
}

/// The ground in a group's reach that none of its guns can hit, for what rises in between.
pub struct CoveredGround {
    /// Spots across the ground in rows, `spacing` apart from `corner`, and whether each is covered.
    pub corner: [f64; 2],
    pub spacing: f64,
    pub across: usize,
    pub covered: Vec<bool>,
    guns: Vec<Gun>,
}

impl CoveredGround {
    /// For the selected units, or `None` where the ground hides nothing from them.
    pub fn of(units: &[UnitView], selected: &[SimId], db: &BlueprintDb, terrain: &Terrain) -> Option<Self> {
        let raw = |value: i32| f64::from(value) / 4096.0;
        let mut guns = Vec::new();
        for unit in selected.iter().filter_map(|id| units.binary_search_by_key(id, |unit| unit.id).ok().map(|index| &units[index])).filter(|unit| unit.blueprint != u16::MAX) {
            let def = db.fielded(unit.blueprint, unit.faction);
            for weapon in def.weapon.iter().chain(&def.extra_weapons).filter(|weapon| hits_ground(weapon)) {
                guns.push(Gun {
                    at: [raw(unit.x), raw(unit.y)],
                    muzzle: Vec3Fp::new(Fp::from_bits(unit.x), Fp::from_bits(unit.y), Fp::from_bits(unit.z.saturating_add(unit.radius))),
                    range: weapon.range.to_num(),
                    flat: fires_flat(def, weapon).then_some(weapon.projectile_speed),
                });
            }
        }
        if guns.iter().all(|gun| gun.flat.is_none()) {
            return None;
        }
        let edge = |axis: usize, way: f64| guns.iter().map(|gun| way * gun.at[axis] + gun.range).fold(f64::MIN, f64::max) * way;
        let (low, high) = ([edge(0, -1.0), edge(1, -1.0)], [edge(0, 1.0), edge(1, 1.0)]);
        let extent = (high[0] - low[0]).max(high[1] - low[1]);
        let area: f64 = guns.iter().map(|gun| std::f64::consts::PI * gun.range * gun.range).sum();
        let spacing = SPACING_UNITS.max((area / MOST_SHOTS).sqrt());
        // On whole multiples of the spacing, so that the hatching stays put as a unit moves over it.
        let corner = low.map(|value| (value / spacing).floor() * spacing);
        let across = (extent / spacing).ceil() as usize + 2;
        let mut ground = Self { corner, spacing, across, covered: Vec::new(), guns };
        ground.covered = (0..across * across).map(|index| ground.covers(ground.spot(index), terrain)).collect();
        ground.covered.contains(&true).then_some(ground)
    }

    /// Lines across the covered ground, for hatching it: each from a covered spot to the next one
    /// north-east. They are on the same lines wherever the group stands.
    pub fn hatching(&self) -> Vec<[[f64; 2]; 2]> {
        let apart = (HATCH_UNITS / self.spacing).round().max(1.0) as i64;
        let first = self.corner.map(|value| (value / self.spacing).round() as i64);
        (0..self.across * (self.across - 1))
            .filter(|&index| {
                let (column, row) = ((index % self.across) as i64, (index / self.across) as i64);
                (first[0] + column - first[1] - row).rem_euclid(apart) == 0 && index % self.across + 1 < self.across
            })
            .filter(|&index| self.covered[index] && self.covered[index + self.across + 1])
            .map(|index| [self.spot(index), self.spot(index + self.across + 1)])
            .collect()
    }

    /// Where a spot is.
    pub fn spot(&self, index: usize) -> [f64; 2] {
        [self.corner[0] + (index % self.across) as f64 * self.spacing, self.corner[1] + (index / self.across) as f64 * self.spacing]
    }

    /// Whether a place is in reach, and the ground stops every gun that reaches it.
    pub fn covers(&self, at: [f64; 2], terrain: &Terrain) -> bool {
        let point = Vec2Fp::new(Fp::from_num(at[0]), Fp::from_num(at[1]));
        if !terrain.in_bounds(point) {
            return false;
        }
        // A hair over the range, for a place on the ring itself.
        let reaching = || self.guns.iter().filter(|gun| (gun.at[0] - at[0]).hypot(gun.at[1] - at[1]) <= gun.range + 0.5);
        if reaching().next().is_none() || reaching().any(|gun| gun.flat.is_none()) {
            return false;
        }
        let aim = Vec3Fp::new(point.x, point.y, terrain.height_at(point).max(terrain.water_level()) + fp_int(AIM_HEIGHT_UNITS));
        reaching().all(|gun| gun.flat.is_some_and(|speed| !shot_is_clear(terrain, gun.muzzle, aim, speed)))
    }
}

/// Whether a unit standing where it is has a clear shot at a target in the reach of one of its
/// weapons: for a structure with guns, which cannot go anywhere better.
pub fn clear_from_here(unit: &UnitView, def: &Blueprint, target: &UnitView, terrain: &Terrain) -> bool {
    let from = Vec3Fp::new(Fp::from_bits(unit.x), Fp::from_bits(unit.y), Fp::from_bits(unit.z.saturating_add(unit.radius)));
    let to = middle(target);
    let raw = |value: i32| f64::from(value) / 4096.0;
    let apart = raw(unit.x - target.x).hypot(raw(unit.y - target.y)) - raw(target.radius);
    def.weapon.iter().chain(&def.extra_weapons).filter(|weapon| hits_ground(weapon) && weapon.range.to_num::<f64>() >= apart).any(|weapon| !fires_flat(def, weapon) || shot_is_clear(terrain, from, to, weapon.projectile_speed))
}

/// A target's middle, which is what a gun aims at.
pub fn middle(target: &UnitView) -> Vec3Fp {
    Vec3Fp::new(Fp::from_bits(target.x), Fp::from_bits(target.y), Fp::from_bits(target.z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::components::Team;
    use crate::sim::scenario::from_map;

    fn at(x: i32, y: i32) -> Vec2Fp {
        Vec2Fp::new(fp_int(x), fp_int(y))
    }

    /// The frigate of the design owner's picture (2027-01-02), off an islet of Lantern Atoll: the
    /// top of the islet is covered, and the beach and the open water are not. A battleship beside
    /// it lobs its shells over the bank, so that nothing is covered for the two together.
    #[test]
    fn a_bank_covers_what_stands_on_top_of_it() {
        let map = crate::sim::maps::bundled("lantern_atoll").expect("it comes with the game");
        let mut world = from_map(&map, 1).world;
        let db = std::sync::Arc::clone(&world.blueprints);
        let frigate = world.spawn_mobile(db.id("t1_frigate"), Team::Blue, at(13_305, 4_311));
        let battleship = world.spawn_mobile(db.id("t3_battleship"), Team::Blue, at(13_400, 4_500));
        let units = world.snapshot_for(None).units;
        let ground = CoveredGround::of(&units, &[frigate], &db, &world.terrain).expect("the bank hides the islet's top");
        assert!(ground.covers([12_710.0, 4_350.0], &world.terrain), "the extractor");
        assert!(!ground.covers([13_600.0, 4_311.0], &world.terrain), "open water");
        assert!(!ground.covers([13_200.0, 4_311.0], &world.terrain), "the foot of the bank");
        assert!(!ground.covers([12_000.0, 4_311.0], &world.terrain), "out of range");
        for (index, &covered) in ground.covered.iter().enumerate().step_by(7) {
            assert_eq!(covered, ground.covers(ground.spot(index), &world.terrain));
        }
        let both = CoveredGround::of(&units, &[frigate, battleship], &db, &world.terrain);
        assert!(both.is_none_or(|both| !both.covers([12_710.0, 4_350.0], &world.terrain)));
        assert!(CoveredGround::of(&units, &[battleship], &db, &world.terrain).is_none_or(|ground| !ground.covers([12_710.0, 4_350.0], &world.terrain)));
    }

    /// On flat land nothing is covered, however many tanks look.
    #[test]
    fn flat_ground_covers_nothing() {
        let config = crate::sim::config::SimConfig { terrain: crate::sim::config::TerrainStyle::Flat, ..Default::default() };
        let mut world = crate::sim::world::SimWorld::new(config, 1);
        let db = std::sync::Arc::clone(&world.blueprints);
        let tanks: Vec<SimId> = (0..20).map(|index| world.spawn_mobile(db.id("t1_medium_tank"), Team::Blue, at(2_000 + index * 30, 2_000))).collect();
        assert!(CoveredGround::of(&world.snapshot_for(None).units, &tanks, &db, &world.terrain).is_none());
    }
}
