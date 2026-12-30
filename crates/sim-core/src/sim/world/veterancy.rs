//! Veteran ranks: what they take to reach, and what they give.

use super::*;

/// The highest veteran rank. These veterancy rules are the design owner's, written down in
/// `[constants.veterancy]` (data/balance_targets.toml, 2026-11-27; tests/constants_test.rs), with
/// the mass a rank by tier a rule since 2026-11-29 (Pass 9, tests/inherited_rules_test.rs).
pub const MAX_RANK: u8 = 5;
/// Each rank adds this share of a unit's base health: 10% a level, the design owner's.
pub const RANK_HEALTH_PERMILLE: i64 = 100;
/// Reaching a rank heals this share of the unit's base health at once: 10%, the design owner's.
/// The commander heals more at each level, a tenth a rank.
pub const PROMOTION_HEAL_PERMILLE: i64 = 100;
pub const COMMANDER_PROMOTION_HEAL_PERMILLE: [i64; 5] = [100, 200, 300, 400, 500];
/// The mass a level, as a multiple of the unit's own cost, in thousandths, by tech level: a rank n
/// unit has destroyed n times that. T1's twice its own mass is the anchor, and each tier takes one
/// multiple more, through T3's 1.25 times (`[constants.veterancy]` mass_permille_t1 and
/// mass_permille_tier_multiple). Field rigs take T1's. The commander has its own steps instead.
pub const VET_MASS_PERMILLE_BY_TIER: [i64; 3] = [2_000, 1_581, 1_250];
pub const VET_MASS_PERMILLE_SUPPORT: i64 = 2_000;
pub const COMMANDER_VET_MASS: [i64; 5] = [1_000, 2_250, 4_000, 6_500, 10_000];
/// Regeneration a second for each rank, the design owner's, by tech row: T1, T2, T3 and commanders,
/// support commanders, experimentals. Ships, below experimental, take the row above their tier.
pub const VET_REGEN_ROWS: [i64; 5] = [1, 3, 6, 9, 25];

/// The mass a unit must have destroyed to reach a rank, the inspiration's veterancy thresholds.
pub fn vet_threshold(unit: &super::super::blueprints::Blueprint, rank: u8) -> Res {
    if rank == 0 {
        return Res::ZERO;
    }
    let rank = rank.min(MAX_RANK);
    if unit.is_commander() {
        return Res::from_num(COMMANDER_VET_MASS[usize::from(rank) - 1]);
    }
    let permille = if unit.class == super::super::blueprints::UnitClass::FieldRig {
        VET_MASS_PERMILLE_SUPPORT
    } else {
        VET_MASS_PERMILLE_BY_TIER[usize::from(unit.tier.clamp(1, 3)) - 1]
    };
    unit.mass * i64::from(rank) * permille / 1_000
}

/// What a veteran of a rank regenerates a second, the inspiration's flat amounts.
pub fn vet_regen_per_second(unit: &super::super::blueprints::Blueprint, rank: u8) -> i64 {
    let row = if unit.is_commander() {
        2
    } else if unit.class == super::super::blueprints::UnitClass::FieldRig {
        3
    } else if unit.tier >= 4 {
        4
    } else {
        let naval = matches!(unit.movement, MoveClass::Naval | MoveClass::Submarine);
        usize::from(unit.tier.clamp(1, 3)) - 1 + usize::from(naval)
    };
    VET_REGEN_ROWS[row] * i64::from(rank)
}

impl SimWorld {
    /// Gives a unit its share of the mass of an enemy it helped destroy, at most one rank's worth
    /// at a time as in the inspiration, and promotes it at the inspiration's thresholds
    /// (`vet_threshold`). Units without a blueprint have no mass, so they earn nothing, and nobody
    /// earns anything for destroying their own side.
    pub(super) fn award_experience(&mut self, killer: SimId, victim_team: Team, mass: Res) {
        let Some((_, entity)) = self.find_unit(killer) else {
            return;
        };
        let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
            return;
        };
        let (team, alive) = (self.ecs.get::<&UnitStats>(entity).expect("units have stats").team, self.ecs.get::<&Health>(entity).expect("units have health").current > Fp::ZERO);
        let unit = self.blueprints.get(blueprint);
        if team == victim_team || !alive || unit.mass <= Res::ZERO {
            return;
        }
        let before = self.ecs.get::<&Veterancy>(entity).map_or(Veterancy { experience: Res::ZERO, rank: 0 }, |veterancy| *veterancy);
        if before.rank >= MAX_RANK {
            return;
        }
        // No more than the width of the rank it is working toward.
        let step = vet_threshold(unit, before.rank + 1) - vet_threshold(unit, before.rank);
        let experience = before.experience + mass.min(step);
        let earned = (1..=MAX_RANK).take_while(|&rank| experience >= vet_threshold(unit, rank)).last().unwrap_or(0);
        let rank = before.rank.max(earned);
        if self.ecs.get::<&Veterancy>(entity).is_err() {
            self.ecs.insert_one(entity, Veterancy { experience, rank }).expect("unit is live");
        } else {
            *self.ecs.get::<&mut Veterancy>(entity).expect("just checked") = Veterancy { experience, rank };
        }
        if rank > before.rank {
            if before.rank == 0 {
                let at = self.veterans.partition_point(|veteran| veteran.0 < killer);
                self.veterans.insert(at, (killer, entity));
            }
            let base = i64::from((unit.health + self.enhancement_effects(entity).health).to_bits());
            let new_max = Fp::from_bits((base * (1_000 + RANK_HEALTH_PERMILLE * i64::from(rank)) / 1_000) as i32);
            let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
            let gained = new_max - health.max;
            let heal_permille = if unit.is_commander() { COMMANDER_PROMOTION_HEAL_PERMILLE[usize::from(rank) - 1] } else { PROMOTION_HEAL_PERMILLE };
            let heal = Fp::from_bits((base * heal_permille / 1_000) as i32);
            health.max = new_max;
            health.current = (health.current + gained + heal).min(new_max);
        }
    }

    /// Veterans heal a little every tick, more for each rank, by the inspiration's flat amounts.
    pub(super) fn regenerate_veterans(&mut self) {
        for &(_, entity) in &self.veterans {
            let rank = self.ecs.get::<&Veterancy>(entity).map_or(0, |veterancy| veterancy.rank);
            let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
                continue;
            };
            let per_second = vet_regen_per_second(self.blueprints.get(blueprint), rank);
            let mut health = self.ecs.get::<&mut Health>(entity).expect("veterans are live units");
            if health.current <= Fp::ZERO {
                continue;
            }
            let per_tick = Fp::from_bits(((per_second << FP_FRAC_BITS) / super::super::blueprints::TICKS_PER_SECOND) as i32);
            health.current = (health.current + per_tick).min(health.max);
        }
    }
}
