//! Who plays each seat of a match against the AI: one person, and for every other seat an AI with
//! a level and a strategy of its own. Seats are the match's players in order, the first half
//! Blue's and the rest Red's (`sim::scenario::from_map_teams`).
//!
//! A `SeatPlan` is the same with each seat's faction, as `--seats` and `?seats=` give it: a seat
//! after another with a comma between, the person's as its faction and an AI's as
//! `faction.level.strategy`, such as `garrison,breakers.hard.rush`.

use std::fmt;

use crate::ai::Difficulty;
use crate::ai_strategy::Strategy;
use crate::sim::blueprints::{BlueprintDb, FactionId};
use crate::sim::components::PlayerId;

/// The most seats a match has: a 6v6.
pub const MOST_SEATS: usize = 12;

/// The numbers of the players' starts (`MapSource::at_starts`), as `--starts` and `?starts=` give
/// them: `4,1,2,3`. Whether the map has them is for the map to say.
pub fn read_starts(text: &str) -> Result<Vec<u8>, String> {
    let starts = text.split(',').map(|number| number.trim().parse().map_err(|_| format!("{number:?} is not the number of a start"))).collect::<Result<Vec<u8>, _>>()?;
    if starts.len() > MOST_SEATS { Err(format!("a match has at most {MOST_SEATS} players")) } else { Ok(starts) }
}

/// As `read_starts` reads it.
pub fn starts_text(starts: &[u8]) -> String {
    starts.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
}

/// How well an AI plays, and what.
#[derive(Copy, Clone, Debug)]
pub struct AiSeat {
    pub difficulty: Difficulty,
    pub strategy: &'static Strategy,
}

impl PartialEq for AiSeat {
    fn eq(&self, other: &Self) -> bool {
        self.difficulty == other.difficulty && self.strategy.id == other.strategy.id
    }
}

impl AiSeat {
    /// By the level's and the strategy's names; "random" is one picked by the seed, for this seat.
    pub fn named(level: &str, strategy: &str, seed: u64, seat: usize) -> Option<Self> {
        let strategy = if strategy == "random" { Strategy::random(seed, seat as u64) } else { Strategy::named(strategy)? };
        Some(Self { difficulty: Difficulty::from_name(level)?, strategy })
    }
}

/// Who plays each seat. The person's holds an AI too, which never gives an order.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Seats {
    human: PlayerId,
    ais: [AiSeat; MOST_SEATS],
}

impl Seats {
    /// The person in the first seat, and the same AI in every other.
    pub const fn against(ai: AiSeat) -> Self {
        Self { human: PlayerId(0), ais: [ai; MOST_SEATS] }
    }

    /// The person in this seat, and in each of the others the AI at its place in `ais`.
    pub fn new(human: PlayerId, ais: &[AiSeat]) -> Option<Self> {
        let first = *ais.first()?;
        let mut seats = Self { human, ais: [first; MOST_SEATS] };
        seats.ais.get_mut(..ais.len())?.copy_from_slice(ais);
        (human.index() < ais.len()).then_some(seats)
    }

    pub const fn human(&self) -> PlayerId {
        self.human
    }

    pub fn ai(&self, player: PlayerId) -> AiSeat {
        self.ais[player.index()]
    }

    pub const fn ais(&self) -> &[AiSeat; MOST_SEATS] {
        &self.ais
    }
}

/// Every seat of a match: its faction, and who plays it.
#[derive(Clone, Debug, PartialEq)]
pub struct SeatPlan {
    pub factions: Vec<FactionId>,
    pub seats: Seats,
}

impl SeatPlan {
    /// Reads the seats as they are written (see above), or says what is wrong with them. `seed`
    /// is the match's, by which a random strategy is picked.
    pub fn read(text: &str, seed: u64) -> Result<Self, String> {
        let db = BlueprintDb::standard();
        let (mut factions, mut ais, mut human) = (Vec::new(), Vec::new(), None);
        for (index, seat) in text.split(',').enumerate() {
            let parts: Vec<&str> = seat.split('.').collect();
            factions.push(db.find_faction(parts[0]).ok_or_else(|| format!("no faction {:?} in data/factions.toml", parts[0]))?);
            ais.push(match parts.as_slice() {
                [_] if human.is_none() => {
                    human = Some(PlayerId(index as u8));
                    AiSeat { difficulty: Difficulty::Normal, strategy: Strategy::balanced() }
                }
                [_] => return Err("one seat is a person's, and the others are AIs'".into()),
                [_, level, strategy] => AiSeat::named(level, strategy, seed, index).ok_or_else(|| format!("{seat:?} is not faction.level.strategy, such as garrison.normal.balanced"))?,
                _ => return Err(format!("{seat:?} is neither a faction nor faction.level.strategy")),
            });
        }
        if ![2, 4, 6, 8, MOST_SEATS].contains(&ais.len()) {
            return Err(format!("a match has 2, 4, 6, 8 or {MOST_SEATS} seats, not {}", ais.len()));
        }
        let seats = human.and_then(|human| Seats::new(human, &ais)).ok_or("one seat must be a person's: a faction with no level")?;
        Ok(Self { factions, seats })
    }

    /// Players a side.
    pub fn per_team(&self) -> usize {
        self.factions.len() / 2
    }

    /// The best of the AIs on the other side from the person.
    pub fn hardest_enemy(&self) -> AiSeat {
        let side = |seat: usize| seat < self.per_team();
        let rank = |ai: &AiSeat| ai.difficulty as u8;
        (0..self.factions.len()).filter(|&seat| side(seat) != side(self.seats.human.index())).map(|seat| self.seats.ais[seat]).max_by_key(rank).expect("each side has a seat")
    }
}

/// As `SeatPlan::read` reads it.
impl fmt::Display for SeatPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let db = BlueprintDb::standard();
        for (index, &faction) in self.factions.iter().enumerate() {
            let comma = if index > 0 { "," } else { "" };
            write!(f, "{comma}{}", db.faction(faction).key)?;
            if index != self.seats.human.index() {
                let ai = self.seats.ais[index];
                write!(f, ".{}.{}", ai.difficulty.name(), ai.strategy.id)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats_read_as_they_are_written() {
        let text = "garrison.easy.turtle,breakers,directorate.hard.rush,garrison.normal.balanced";
        let plan = SeatPlan::read(text, 7).unwrap();
        assert_eq!((plan.per_team(), plan.seats.human()), (2, PlayerId(1)));
        assert_eq!(plan.seats.ai(PlayerId(2)), AiSeat { difficulty: Difficulty::Hard, strategy: Strategy::named("rush").unwrap() });
        assert_eq!(plan.hardest_enemy().difficulty, Difficulty::Hard);
        assert_eq!(plan.to_string(), text);
        // A random strategy is settled by the seed, so that a match saved and opened again keeps it.
        let random = SeatPlan::read("garrison,breakers.hard.random", 7).unwrap();
        assert_eq!(SeatPlan::read(&random.to_string(), 8).unwrap(), random);
    }

    #[test]
    fn seats_that_make_no_match_are_refused() {
        for (text, about) in [
            ("garrison", "seats"),
            ("garrison,breakers", "one seat is a person's"),
            ("garrison.easy.rush,breakers.easy.rush", "must be a person's"),
            ("garrison,breakers.easy.rush,garrison.easy.rush", "not 3"),
            ("garrison,nobody.easy.rush", "no faction"),
            ("garrison,breakers.fierce.rush", "faction.level.strategy"),
            ("garrison,breakers.easy", "neither"),
            ("", "no faction"),
        ] {
            let error = SeatPlan::read(text, 1).unwrap_err();
            assert!(error.contains(about), "{text}: {error}");
        }
    }
}
