//! The Garrison Corps' Rampart, its T4 siege gun, in the field. It is solved by a siege and then made
//! twice as strong (`strength_over_rule`, 2027-01-01), because in AI matches it paid for less than half
//! of itself. Like all artillery it must still lose to an army that spreads out, and to what closes on
//! it from above.

use std::sync::Arc;

use sim_balance::balance::{cost_at, mirrored, one, Side, Tactics};
use sim_core::sim::blueprints::BlueprintDb;

/// At equal cost, at what energy is worth at T4.
#[test]
fn it_beats_a_block_of_walkers_and_loses_to_them_spread_out_and_to_aircraft() {
    let db = Arc::new(BlueprintDb::standard());
    let against = |key: &str, tactics: Tactics| {
        let enemy = one(&db, key);
        let count = (cost_at(db.get(db.id("rampart")), 4) / cost_at(db.get(enemy.unit), 4)).round().max(1.0) as u32;
        let result = mirrored(&db, one(&db, "rampart"), Side { count, tactics, ..enemy }, 1.0);
        println!("against {count} {key}, {tactics:?}: {:+.2} in {:.0} s", result.score, result.seconds);
        result.score
    };
    assert!(against("t3_heavy_walker", Tactics::AttackMove) > 0.2, "a block walks into its shells");
    assert!(against("t3_heavy_walker", Tactics::Micro) < -0.3, "spread out, they get under its guns");
    for answer in ["t1_medium_tank", "cleaver", "t3_heavy_gunship", "t3_strategic_bomber"] {
        assert!(against(answer, Tactics::AttackMove) < -0.3, "{answer}");
    }
}
