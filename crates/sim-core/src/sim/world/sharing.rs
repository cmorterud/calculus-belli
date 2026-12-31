//! Sharing with allies (GAME_SPECIFICATION.md §16): a player sends an ally some of what they have
//! stored, or gives them units and structures for good.

use super::*;
use super::super::components::{Enhancing, SelfDestructing};

/// How long a gift is told of, in ticks: long enough that a game slow to draw, or one that takes
/// in many ticks at once, still says so. `Gift::tick` keeps one from being said twice.
const GIFT_NEWS_TICKS: u32 = 50;

/// What one player gave an ally on one tick, for telling the two of them.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gift {
    /// The tick of the first snapshot that shows it done.
    pub tick: u32,
    pub from: PlayerId,
    pub to: PlayerId,
    /// What was sent, in whole units: what arrived, which can be less than was asked.
    pub mass: i64,
    pub energy: i64,
    /// How many units and structures, and where the first of them is, as raw `Fp` bits.
    pub units: u32,
    pub at: Option<[i32; 2]>,
}

impl SimWorld {
    /// Whether one player may give another anything: two players of one team, both still in.
    fn may_share(&self, from: PlayerId, to: PlayerId) -> bool {
        let playing = |player: PlayerId| self.players.get(player.index()).copied().filter(|_| !self.eliminated[player.index()]);
        from != to && playing(from).is_some() && playing(from) == playing(to)
    }

    /// Moves what `from` has, up to what was asked, into the room `to` has for it: what does not
    /// fit stays with whoever sent it, so nothing is lost on the way.
    pub(super) fn send_resources(&mut self, from: PlayerId, to: PlayerId, mass: u32, energy: u32) {
        if !self.may_share(from, to) {
            return;
        }
        let (giver, taker) = (self.economies[from.index()], self.economies[to.index()]);
        // Whole units, so that what is said to have been sent is what was.
        let moved = |asked: u32, has: Res, held: Res, room: Res| Res::from_num(asked).min(has).min(room - held).max(Res::ZERO).floor();
        let mass = moved(mass, giver.mass, taker.mass, taker.mass_capacity);
        let energy = moved(energy, giver.energy, taker.energy, taker.energy_capacity);
        if mass == Res::ZERO && energy == Res::ZERO {
            return;
        }
        self.economies[from.index()].mass -= mass;
        self.economies[from.index()].energy -= energy;
        self.economies[to.index()].mass += mass;
        self.economies[to.index()].energy += energy;
        self.gifts.push(Gift { tick: self.current_tick + 1, from, to, mass: mass.to_num(), energy: energy.to_num(), units: 0, at: None });
    }

    /// Whether a unit can be given away: finished, and not a commander, whose loss is its own
    /// player's (§16).
    pub fn can_be_given(&self, id: SimId) -> bool {
        self.unit_entity(id).is_some_and(|entity| self.ecs.get::<&Construction>(entity).is_err() && self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| !self.blueprints.get(unit.0).is_commander()))
    }

    /// Gives units to an ally, as they are: with their damage, rank, enhancements and missiles, and
    /// what a transport of theirs carries. What a structure is making or upgrading to goes on, at
    /// its new owner's cost.
    pub(super) fn give_units(&mut self, units: &[SimId], to: PlayerId) {
        // One gift for each player whose they were: one, for any order a player can give.
        let mut gifts: BTreeMap<PlayerId, Gift> = BTreeMap::new();
        for &id in units {
            let Some((_, entity)) = self.find_unit(id) else { continue };
            let from = self.ecs.get::<&UnitStats>(entity).expect("units have stats").owner;
            if !self.may_share(from, to) || !self.can_be_given(id) {
                continue;
            }
            self.give_unit(id, entity, from, to);
            let at = self.unit_position(id).expect("just found");
            let gift = gifts.entry(from).or_insert(Gift { tick: self.current_tick + 1, from, to, mass: 0, energy: 0, units: 0, at: Some([at.x.to_bits(), at.y.to_bits()]) });
            gift.units += 1;
        }
        self.gifts.extend(gifts.into_values());
    }

    fn give_unit(&mut self, id: SimId, entity: hecs::Entity, from: PlayerId, to: PlayerId) {
        // An upgrade or an enhancement under way goes on. A new order would cancel it, and what was
        // spent on it, so it is set aside while the old owner's orders are dropped.
        let upgrading = self.ecs.remove_one::<Upgrading>(entity).ok();
        let enhancing = self.ecs.remove_one::<Enhancing>(entity).ok();
        self.drop_orders_of_old_owner(id, entity);
        if let Some(upgrading) = upgrading {
            self.ecs.insert_one(entity, upgrading).expect("unit is live");
        }
        if let Some(enhancing) = enhancing {
            self.ecs.insert_one(entity, enhancing).expect("unit is live");
        }
        self.ecs.get::<&mut UnitStats>(entity).expect("units have stats").owner = to;
        // Only what its new owner's faction fields can come out of a factory of theirs: anything
        // else would wait at the head of its queue for good.
        let faction = self.faction_of(to);
        if let Ok(mut factory) = self.ecs.get::<&mut Factory>(entity) {
            let fielded = |item: super::super::blueprints::BlueprintId| self.blueprints.get(item).fielded_by(faction);
            if factory.queue.first().is_some_and(|&first| !fielded(first)) {
                factory.progress = Res::ZERO;
            }
            factory.queue.retain(|&item| fielded(item));
        }
        let cargo = self.ecs.get::<&Transport>(entity).map(|transport| transport.cargo.clone()).unwrap_or_default();
        for aboard in cargo {
            // An ally's units aboard stay theirs.
            if let Ok(index) = self.carried.binary_search_by_key(&aboard, |unit| unit.0) {
                let mut stats = self.ecs.get::<&mut UnitStats>(self.carried[index].1).expect("units have stats");
                if stats.owner == from {
                    stats.owner = to;
                }
            }
        }
        self.economy_dirty = true;
    }

    /// Clears what a unit's last owner told it, as it changes hands: its orders, where a factory
    /// sends what it makes, a pause, and a countdown to blowing up.
    pub(in crate::sim) fn drop_orders_of_old_owner(&mut self, id: SimId, entity: hecs::Entity) {
        self.clear_unit_plans(&[id]);
        self.set_order(id, Order::IDLE);
        let _ = self.ecs.remove_one::<Paused>(entity);
        if self.ecs.remove_one::<SelfDestructing>(entity).is_ok() {
            self.self_destructing.retain(|unit| unit.0 != id);
        }
        if let Ok(mut factory) = self.ecs.get::<&mut Factory>(entity) {
            factory.repeat = false;
            factory.rally = None;
            factory.rally_route.clear();
            factory.ferry = None;
        }
        // One still on its way out of its factory stops outside it.
        if let Ok(mut leaving) = self.ecs.get::<&mut LeavingFactory>(entity) {
            leaving.rally = None;
            leaving.route.clear();
            leaving.ferry = None;
        }
    }

    pub(super) fn forget_old_gifts(&mut self) {
        let tick = self.current_tick;
        self.gifts.retain(|gift| gift.tick + GIFT_NEWS_TICKS > tick);
    }
}
