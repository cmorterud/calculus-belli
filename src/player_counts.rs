//! Player counts: how far a match gets, for the site's daily sums of how many people start one, get
//! going and finish it, which show where the game loses them (server/src/counts.ts). In the
//! browser only: the game says what happened to the page, and assets/web/player-counts.js sends it,
//! or does not, where the player has turned it off. Nothing about the player goes with it.
//!
//! Presentation only: it reads snapshots, and nothing here can change a match.

use std::collections::BTreeSet;

use crate::ai::Difficulty;
use crate::sim::components::{SimId, Team};
use crate::sim::world::{MatchResult, SimSnapshot, UnitView};

/// The minutes of play counted as reached, with the ticks in one.
const MINUTES: [u32; 10] = [1, 2, 3, 5, 10, 15, 20, 30, 45, 60];
const TICKS_PER_MINUTE: u32 = 600;

/// Something that happened in a match, and what more there is to say of it.
pub type Happened = (&'static str, String);

/// How far one match has got.
pub struct MatchCounts {
    team: Team,
    /// The player's place among the match's players.
    slot: usize,
    /// The AI played against, where there is one to choose.
    difficulty: Option<Difficulty>,
    /// What the player had as the match began: a campaign level starts with a base.
    begun_with: Option<BTreeSet<SimId>>,
    structure: bool,
    unit: bool,
    fight: bool,
    /// What had been destroyed on either side of the player's fights, to tell when more is.
    destroyed: u64,
    minutes: usize,
    step: usize,
    ended: bool,
}

impl MatchCounts {
    pub fn new(team: Team, slot: usize, difficulty: Option<Difficulty>) -> Self {
        Self { team, slot, difficulty, begun_with: None, structure: false, unit: false, fight: false, destroyed: 0, minutes: 0, step: 0, ended: false }
    }

    /// For a saved match gone on with at `ticks`, and at this step of the guide, from 0: what it had
    /// reached by then was counted before it was saved.
    pub fn going_on(self, ticks: u32, guide_step: Option<usize>) -> Self {
        let minutes = MINUTES.iter().filter(|&&minute| ticks >= minute * TICKS_PER_MINUTE).count();
        Self { begun_with: Some(BTreeSet::new()), structure: true, unit: true, fight: true, minutes, step: guide_step.map_or(0, |step| step + 1), ..self }
    }

    /// What is new in this snapshot. `step` is the guide's step, from 1, or 0 with no guide.
    pub fn note(&mut self, snapshot: &SimSnapshot, step: usize) -> Vec<Happened> {
        let mut happened = Vec::new();
        // A match has begun once its clock runs: before that is its opening, or its briefing.
        if self.ended || snapshot.tick == 0 {
            return happened;
        }
        let mut say = |event: &'static str, detail: String| happened.push((event, detail));
        if self.begun_with.is_none() {
            self.begun_with = Some(self.own(snapshot).map(|unit| unit.id).collect());
            say("start", String::new());
        }
        if step != self.step {
            self.step = step;
            say("step", step.to_string());
        }
        if !self.structure || !self.unit {
            let begun_with = self.begun_with.as_ref().expect("set above");
            let (mut structure, mut unit) = (false, false);
            for made in self.own(snapshot).filter(|made| made.built_permille >= 1000 && !begun_with.contains(&made.id)) {
                structure |= made.is_structure;
                unit |= !made.is_structure;
            }
            if structure && !self.structure {
                self.structure = true;
                say("structure", String::new());
            }
            if unit && !self.unit {
                self.unit = true;
                say("unit", String::new());
            }
        }
        // Something of theirs destroyed, or that they destroyed: the first is counted, and any says
        // that they are fighting now.
        let destroyed = snapshot.player_stats.get(self.slot).map_or(0, |stats| u64::from(stats.tally.kills) + u64::from(stats.tally.losses));
        if destroyed > self.destroyed {
            self.destroyed = destroyed;
            if !self.fight {
                self.fight = true;
                say("fight", String::new());
            }
            say("fighting", String::new());
        }
        while MINUTES.get(self.minutes).is_some_and(|minute| snapshot.tick >= minute * TICKS_PER_MINUTE) {
            say("minute", MINUTES[self.minutes].to_string());
            self.minutes += 1;
        }
        if let Some(result) = snapshot.match_result {
            self.ended = true;
            let result = match result {
                MatchResult::Winner(team) if team == self.team => "won",
                MatchResult::Winner(_) => "lost",
                MatchResult::Draw => "draw",
            };
            say("end", self.difficulty.map_or_else(|| result.to_string(), |difficulty| format!("{result}:{}", name_of(difficulty))));
        }
        happened
    }

    fn own<'a>(&self, snapshot: &'a SimSnapshot) -> impl Iterator<Item = &'a UnitView> + use<'a> {
        let team = self.team;
        snapshot.units.iter().filter(move |unit| unit.team == team && !unit.ally && !unit.remembered)
    }
}

const fn name_of(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Beginner => "beginner",
        Difficulty::Easy => "easy",
        Difficulty::Normal => "normal",
        Difficulty::Hard => "hard",
        Difficulty::Expert => "expert",
    }
}

/// Tells the page that the player gave an order: it counts whether they do, never which.
#[cfg(target_arch = "wasm32")]
pub fn ordered() {
    tell(&[("order", String::new())]);
}

/// Tells the page what happened (`simCount`).
#[cfg(target_arch = "wasm32")]
pub fn tell(happened: &[Happened]) {
    use wasm_bindgen::JsCast;
    if happened.is_empty() {
        return;
    }
    let Some(count) = js_sys::Reflect::get(&js_sys::global(), &"simCount".into()).ok().and_then(|hook| hook.dyn_into::<js_sys::Function>().ok()) else {
        return;
    };
    for (event, detail) in happened {
        let _ = count.call2(&wasm_bindgen::JsValue::NULL, &(*event).into(), &detail.as_str().into());
    }
}

/// A page of the site to go to next, taking along how many matches this visit has had
/// (`simCountCarry`), so that a second one is known for that.
#[cfg(target_arch = "wasm32")]
pub fn carried(href: &str) -> String {
    use wasm_bindgen::JsCast;
    js_sys::Reflect::get(&js_sys::global(), &"simCountCarry".into())
        .ok()
        .and_then(|hook| hook.dyn_into::<js_sys::Function>().ok())
        .and_then(|carry| carry.call1(&wasm_bindgen::JsValue::NULL, &href.into()).ok())
        .and_then(|to| to.as_string())
        .unwrap_or_else(|| href.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(happened: &[Happened]) -> Vec<String> {
        happened.iter().map(|(event, detail)| if detail.is_empty() { (*event).to_string() } else { format!("{event} {detail}") }).collect()
    }

    fn opening() -> SimSnapshot {
        let mut scenario = crate::sim::scenario::skirmish(7);
        scenario.world.advance_tick(&[]);
        scenario.world.snapshot()
    }

    #[test]
    fn each_step_of_a_match_is_told_once() {
        let mut snapshot = opening();
        let mut counts = MatchCounts::new(Team::Blue, 0, Some(Difficulty::Easy));
        snapshot.tick = 0;
        assert!(counts.note(&snapshot, 1).is_empty(), "the opening is not the match");
        snapshot.tick = 1;
        assert_eq!(names(&counts.note(&snapshot, 1)), ["start", "step 1"]);
        // What the enemy finishes is not the player's.
        let mut made = *snapshot.units.iter().find(|unit| unit.team == Team::Blue).expect("a commander");
        made.id = SimId(9_001);
        made.is_structure = true;
        made.built_permille = 400;
        snapshot.units.push(made);
        assert!(counts.note(&snapshot, 1).is_empty(), "still being built");
        snapshot.units.last_mut().expect("just added").team = Team::Red;
        snapshot.units.last_mut().expect("just added").built_permille = 1000;
        assert!(counts.note(&snapshot, 1).is_empty(), "the enemy's");
        snapshot.units.last_mut().expect("just added").team = Team::Blue;
        assert_eq!(names(&counts.note(&snapshot, 2)), ["step 2", "structure"]);
        made.id = SimId(9_002);
        made.is_structure = false;
        made.built_permille = 1000;
        snapshot.units.push(made);
        assert_eq!(names(&counts.note(&snapshot, 2)), ["unit"]);
        snapshot.player_stats[0].tally.losses = 1;
        snapshot.tick = 1250;
        assert_eq!(names(&counts.note(&snapshot, 2)), ["fight", "fighting", "minute 1", "minute 2"]);
        assert!(counts.note(&snapshot, 2).is_empty(), "nothing more destroyed");
        snapshot.player_stats[0].tally.kills = 1;
        assert_eq!(names(&counts.note(&snapshot, 2)), ["fighting"], "the first fight counts once");
        snapshot.match_result = Some(MatchResult::Winner(Team::Red));
        assert_eq!(names(&counts.note(&snapshot, 2)), ["end lost:easy"]);
        assert!(counts.note(&snapshot, 2).is_empty(), "nothing after the end");
    }

    #[test]
    fn a_saved_match_gone_on_with_counts_only_what_comes_after() {
        let snapshot = SimSnapshot { tick: 1_300, ..SimSnapshot::default() };
        let mut counts = MatchCounts::new(Team::Blue, 0, None).going_on(1_300, Some(2));
        assert!(counts.note(&snapshot, 3).is_empty(), "its start and its minutes were counted before");
        assert_eq!(names(&counts.note(&SimSnapshot { tick: 1_800, ..snapshot }, 4)), ["step 4", "minute 3"]);
    }

    #[test]
    fn everything_told_is_something_the_server_counts() {
        let server = include_str!("../server/src/counts.ts");
        for event in ["start", "order", "structure", "unit", "fight", "minute", "end"] {
            assert!(server.contains(&format!("\n  {event}: /")), "EVENTS in server/src/counts.ts needs {event}");
        }
        let minutes = MINUTES.map(|minute| minute.to_string()).join("|");
        assert!(server.contains(&format!("minute: /^({minutes})$/")) && server.contains(&format!("left: /^(0|{minutes})$/")));
        let difficulties = [Difficulty::Beginner, Difficulty::Easy, Difficulty::Normal, Difficulty::Hard, Difficulty::Expert].map(name_of).join("|");
        assert!(server.contains(&format!("(:({difficulties}))?$/")));
    }
}
