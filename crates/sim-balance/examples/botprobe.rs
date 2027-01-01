use std::sync::Arc;
use sim_balance::{balance::*, experimentals as ex};
use sim_core::sim::blueprints::{BlueprintDb, STANDARD_DATA};
use sim_core::sim::grounds::Ground;
// botprobe id key=value ... : re-derives a T4 with its ground weapon or its entry changed, and fights it.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut spec = ex::standard().experimental.into_iter().find(|s| s.id == a[0]).unwrap();
    for c in &a[1..] {
        let (k, v) = c.split_once('=').unwrap();
        let n = || v.parse::<f64>().unwrap();
        let w = &mut spec.weapons[0];
        match k {
            "blast" => w.blast = if n() > 0.0 { Some(n()) } else { None },
            "guns" => w.guns = Some(n() as usize),
            "reload" => w.reload_seconds = Some(n()),
            "reach" => w.reach_over_rule = Some(n()),
            "strength" => spec.strength_over_rule = Some(n()),
            "speed" => spec.speed_over_line = n(),
            "setup" => spec.setup_seconds = if n() > 0.0 { Some(n()) } else { None },
            "cost" => spec.cost = n(),
            "share" => { w.share = n(); spec.weapons[1].share = 1.0 - n() }
            "answer" => spec.answer = v.into(),
            _ => panic!("{k}"),
        }
    }
    let name = a.join(" ");
    let d = match ex::derive(STANDARD_DATA, &spec) { Ok(d) => d, Err(e) => { println!("{name} ERR {e}"); return } };
    let db = Arc::new(BlueprintDb::parse(&ex::with_block(STANDARD_DATA, &spec.id, &d.block)).unwrap());
    let id = db.id(&spec.id);
    let u = db.get(id);
    let w = u.weapon.unwrap();
    print!("{name}: strength {:.3} health {:.0} shot {:.0} reload {} reach {:.0} line {:+.2} answer {} {:+.2} |", d.strength, u.health.to_num::<f64>(), w.damage.to_num::<f64>(), w.reload_ticks, w.range.to_num::<f64>(), d.score_against_line, spec.answer, d.answer_score);
    let budget = cost_at(u, 4);
    for o in ["t3_heavy_walker","t3_siege_walker","t3_maul","t2_heavy_tank","t1_medium_tank","rampart","drophammer","cleaver","courser","isobath","t3_mobile_artillery","t3_heavy_gunship","t3_strategic_bomber","t3_adze","t3_heavy_point_defense"] {
        let Some(oid) = db.find(o) else { continue };
        let x = squadrons(&db, &[(id, 1)], budget, 4, Tactics::AttackMove);
        let y = squadrons(&db, &[(oid, 1)], budget, 4, Tactics::AttackMove);
        let r = mirrored_on(&db, Field::new(Ground::Land, 4), &x, &y, 1.0);
        print!(" {} {:+.2}", o.trim_start_matches("t3_").trim_start_matches("t2_").trim_start_matches("t1_"), r.score);
    }
    println!();
    if std::env::var("BLOCK").is_ok() { println!("{}", d.block) }
}
