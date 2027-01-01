#![allow(clippy::disallowed_types)]
// How many a T4's shell strikes in the fight its strength is solved by.
use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Combat, Health, Team};
use sim_core::sim::config::SimConfig;
use sim_core::sim::grounds::Ground;
use sim_core::sim::world::SimWorld;
fn main() {
    for (key, foe) in [("drophammer", "t3_heavy_walker"), ("drophammer", "t2_heavy_tank"), ("courser", "t3_heavy_walker"), ("courser", "t2_heavy_tank"), ("cleaver", "t3_heavy_walker"), ("isobath", "t3_heavy_walker"), ("rampart", "t3_heavy_walker")] {
        let mut world: SimWorld = Ground::Land.world(SimConfig::default(), 0);
        let (a, b) = (world.blueprints.id(key), world.blueprints.id(foe));
        let m = |id| world.blueprints.get(id).mass.to_num::<f64>();
        let n = (m(a) / m(b)).round() as i32;
        let r = world.blueprints.get(b).radius.to_num::<i32>();
        world.log_hits();
        let me = world.spawn_mobile(a, Team::Blue, Vec2Fp::new(fp_int(1000), fp_int(2048)));
        let foes: Vec<_> = (0..n).map(|i| world.spawn_mobile(b, Team::Red, Vec2Fp::new(fp_int(3000 + i / 5 * r * 3), fp_int(2048 + (i % 5 - 2) * r * 3)))).collect();
        world.advance_tick(&[SimCommand::AttackMove { units: vec![me], goal: Vec2Fp::new(fp_int(3000), fp_int(2048)) }, SimCommand::AttackMove { units: foes.clone(), goal: Vec2Fp::new(fp_int(1000), fp_int(2048)) }]);
        let (mut shots, mut hits, mut taken, mut ready, mut first, mut last) = (0, 0, 0.0, 0, 0, 0);
        while world.current_tick < 6000 {
            world.advance_tick(&[]);
            for h in world.hits() {
                if h.by == Some(me) { hits += 1; taken += h.taken.to_num::<f64>(); last = world.current_tick; if first == 0 { first = last } }
            }
            let Some(e) = world.unit_entity(me) else { break };
            let c = world.ecs.get::<&Combat>(e).unwrap();
            if c.ticks_until_ready > ready { shots += 1 }
            ready = c.ticks_until_ready;
            if foes.iter().all(|f| world.unit_entity(*f).is_none()) { break }
        }
        let left = world.unit_entity(me).map_or(0.0, |e| { let h = world.ecs.get::<&Health>(e).unwrap(); h.current.to_num::<f64>() / h.max.to_num::<f64>() });
        let d = world.blueprints.get(a).weapon.unwrap().damage.to_num::<f64>();
        println!("{key:11} v {n:3} {foe:16} left {left:.2} shots {shots:3} hits/shot {:.2} health taken/shot {:.2} of one shell's damage, {:.0} s", f64::from(hits) / f64::from(shots), taken / f64::from(shots) / d, f64::from(last - first) / 10.0);
    }
}
