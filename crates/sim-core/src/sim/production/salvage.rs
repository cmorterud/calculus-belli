//! Builders reclaiming their own player's units and structures (the design owner, 2027-01-02),
//! mostly to undo a structure begun by mistake. A site gives back all that was spent on it, as its
//! progress runs backwards. A finished unit gives back what its debris would hold, as its health
//! runs out, and is then gone, with no blast and no debris.

use super::super::components::Salvaged;
use super::*;

impl SimWorld {
    /// Whether `player`'s builders may reclaim a unit: one of their own, other than a commander,
    /// which would put them out of the match, or a transport with others aboard.
    pub(super) fn salvageable(&self, entity: hecs::Entity, player: PlayerId) -> bool {
        let commander = self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).is_commander());
        let loaded = self.ecs.get::<&super::super::components::Transport>(entity).is_ok_and(|transport| !transport.cargo.is_empty());
        self.owner_of(entity) == player && self.ecs.get::<&Blueprinted>(entity).is_ok() && !commander && !loaded
    }

    /// A builder with this much build power takes a tick's worth out of a unit, as fast as it
    /// would out of a wreck holding as much. Returns the materiel and energy that gives.
    pub(super) fn salvage(&mut self, id: SimId, entity: hecs::Entity, power: Fp) -> (Res, Res) {
        let blueprint = self.ecs.get::<&Blueprinted>(entity).expect("only units with blueprints are salvageable").0;
        let unit = self.blueprints.get(blueprint);
        let site = self.ecs.get::<&Construction>(entity).ok().map(|construction| construction.progress);
        let (mass, energy) = if site.is_some() { (unit.mass, unit.energy) } else { (unit.debris_mass(), Res::ZERO) };
        // The share of it taken in a tick, by whichever of the two takes longer.
        let share = |rate: i64, held: Res| if held > Res::ZERO { (fp_to_res(power) * rate / TICKS_PER_SECOND / held).min(Res::ONE) } else { Res::ONE };
        let step = share(RECLAIM_MASS_PER_POWER, mass).min(share(RECLAIM_ENERGY_PER_POWER, energy));
        let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
        let drained = health.current.saturating_sub(Fp::from_bits(((i64::from(health.max.to_bits()) * step.to_bits()) >> 24) as i32));
        let (taken, gone) = match site {
            Some(progress) => {
                let taken = step.min(progress);
                health.current = drained.max(Fp::from_bits(1));
                drop(health);
                self.ecs.get::<&mut Construction>(entity).expect("just read").progress = progress - taken;
                (taken, progress <= step)
            }
            None => {
                let whole = Res::from_num(health.current) / Res::from_num(health.max);
                health.current = drained;
                drop(health);
                let gone = whole <= step || drained <= Fp::ZERO;
                // What was taken before is not there to take again, though the unit was mended since.
                let left = self.ecs.get::<&Salvaged>(entity).map_or(Res::ONE, |salvaged| salvaged.left);
                let taken = step.min(whole).min(left);
                self.ecs.insert_one(entity, Salvaged { left: left - taken }).expect("the unit is live");
                (taken, gone)
            }
        };
        if gone {
            self.ecs.get::<&mut Health>(entity).expect("units have health").current = Fp::ZERO;
            self.taken_apart.push(id);
        }
        (mass * taken, energy * taken)
    }

    /// Notes what a unit just made, or a structure just upgraded, was paid for at a discount from
    /// its neighbors, so that reclaiming it gives back no more than the same share. Without it, a
    /// factory among fabricators would make units for less than they were reclaimed for.
    pub(super) fn note_discount(&mut self, entity: hecs::Entity, discount: i32) {
        if discount > 0 {
            self.ecs.insert_one(entity, Salvaged { left: Adjacency::less(Res::ONE, discount) }).expect("the unit is live");
        } else {
            let _ = self.ecs.remove_one::<Salvaged>(entity);
        }
    }
}
