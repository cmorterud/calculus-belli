//! How hard the AI plays: what each difficulty changes, and how a strategy shapes it.

use super::*;

/// The AI decides once per second. Both teams decide on the same tick, from the same world:
/// a team that always decided later would always be that far behind.
const THINK_INTERVAL: u32 = 10;
/// After 35 minutes, the commander goes with full-size waves.
const COMMANDER_PUSH_TICKS: u32 = 21_000;
/// When Normal starts to build T4 units, and the T1 to T3 land units that only its faction fields:
/// 25 minutes, so that a player who is still learning meets them late in a match, not in place of
/// its first armies (2026-12-27, the design owner's pick). Hard does from the start.
const NORMAL_OWN_UNITS_TICKS: u32 = 15_000;
const FIRST_WAVE: usize = 10;
const LARGEST_WAVE: usize = 50;
const MAX_ENGINEERS: usize = 10;
const MAX_FACTORIES: usize = 6;
/// How many higher-tier engineers it keeps, once its factories can build them.
const T2_ENGINEERS: usize = 3;
/// Strike aircraft set out in groups that start at this size and grow to the largest.
const FIRST_AIR_WAVE: usize = 6;
const LARGEST_AIR_WAVE: usize = 16;
const HARD_LARGEST_AIR_WAVE: usize = 10;
const T3_ENGINEERS: usize = 2;
/// Mass income at which it starts upgrading extractors to T2, and how much of it pays for one more
/// upgrade at once.
const EXTRACTOR_T2_INCOME: i64 = 10;
const INCOME_AN_UPGRADE: usize = 25;
/// Mass income at which it builds its first air factory, without a T2 land headquarters.
const AIR_FACTORY_INCOME: i64 = 15;
/// Mass income at which its land factory upgrades to T3.
const T3_INCOME: i64 = 50;
/// Mass income from which it keeps a guard against enemy T4 units, by when an enemy could be near
/// one, seen or not.
const GUARD_INCOME: i64 = 150;
/// Expert's own, each from matches with it set higher and lower (2027-01-02): it starts on upgrades
/// later and does fewer at once, which leaves more for its army, and has T3 aircraft far sooner.
const EXPERT_EXTRACTOR_T2_INCOME: i64 = 25;
const EXPERT_INCOME_AN_UPGRADE: usize = 50;
const EXPERT_AIR_FACTORY_INCOME: i64 = 8;
const EXPERT_T3_INCOME: i64 = 65;
const EXPERT_GUARD_INCOME: i64 = 50;
const MAX_POINT_DEFENSES: usize = 4;

/// How hard the AI plays. The player's opponent is easy unless asked otherwise. AI-vs-AI
/// matches, the soak among them, play normally unless a soak asks otherwise (`--difficulties`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Difficulty {
    /// For someone's first match: Easy, with half its army, one factory of each kind, nothing
    /// above T1, and only a few units at a time sent to attack, from fifteen minutes in. An army of
    /// T1 tanks sent all together beats it, which is all the tutorial teaches
    /// (`tests/tutorial_test.rs`).
    Beginner,
    /// A small economy and a small army, slow to react and to climb the tech tree, waiting
    /// twelve minutes before it attacks and then in small waves, and without missiles,
    /// discharge, or its commander in the fight.
    Easy,
    /// Everything it knows.
    Normal,
    /// Normal, by the same rules and with nothing extra, playing a finer game (`ai/tactics.rs`).
    Hard,
    /// Hard, by the same rules and with nothing extra: it scouts, raids, and goes for
    /// the enemy commander with bombers (`ai/expert.rs`).
    Expert,
}

/// Easy's army grows by one unit every 45 seconds from ten minutes in, so that an opponent left
/// alone does not stand still for the rest of the match (2026-12-31, the design owner's pick).
const EASY_ARMY_GROWTH: (u32, u32) = (6_000, 450);

/// An income percentage no income reaches (`Skill::tech_percent`).
const NEVER_PERCENT: i64 = 1_000_000;

/// From when an Easy AI beside a person attacks by itself: an opponent's waits for twelve minutes.
const ALLY_ATTACK_TICKS: u32 = 4_800;

impl Difficulty {
    /// From its name, as given on the command line or in the page address.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "beginner" => Some(Self::Beginner),
            "easy" => Some(Self::Easy),
            "normal" => Some(Self::Normal),
            "hard" => Some(Self::Hard),
            "expert" => Some(Self::Expert),
            _ => None,
        }
    }

    /// The name `from_name` reads.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Beginner => "beginner",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
            Self::Expert => "expert",
        }
    }

    pub(super) const fn skill(self) -> Skill {
        match self {
            Self::Beginner => Skill {
                max_engineers: 2,
                max_factories: 1,
                max_air_factories: 0,
                max_point_defenses: 0,
                first_wave: 3,
                largest_wave: 5,
                max_army: 7,
                army_growth: None,
                spares_generators: false,
                max_aircraft: 0,
                max_fleet: 2,
                first_attack_tick: 9_000,
                // It never climbs the tech tree.
                tech_percent: NEVER_PERCENT,
                first_upgrade_tick: u32::MAX,
                ..Self::Easy.skill()
            },
            Self::Easy => Skill {
                think_interval: THINK_INTERVAL * 3,
                income_share: (1, 2),
                max_engineers: 3,
                // None: its engineers stay within the 3, and replacements come at the factory's tier.
                tier_engineers: (0, 0),
                max_factories: 2,
                max_point_defenses: 1,
                first_wave: 6,
                largest_wave: 12,
                max_army: 15,
                army_growth: Some(EASY_ARMY_GROWTH),
                max_aircraft: 4,
                max_fleet: 3,
                first_attack_tick: 7_200,
                commander_push_ticks: u32::MAX,
                missiles: false,
                discharge: false,
                enhancements: false,
                transports: false,
                attacks: true,
                tech_percent: 100,
                air_percent: 100,
                naval_percent: 100,
                max_air_factories: 2,
                first_air_wave: FIRST_AIR_WAVE,
                largest_air_wave: LARGEST_AIR_WAVE,
                land_percent: 100,
                favours: Favours::Economy,
                upgrade_alone: false,
                first_upgrade_tick: 0,
                finer: false,
                expert: false,
                backs_allies: false,
                spares_generators: true,
                own_units_tick: None,
                extractor_t2_income: EXTRACTOR_T2_INCOME,
                income_an_upgrade: INCOME_AN_UPGRADE,
                air_factory_income: AIR_FACTORY_INCOME,
                t3_income: T3_INCOME,
                guard_income: GUARD_INCOME,
                tactical_launcher: true,
            },
            Self::Normal => Skill {
                think_interval: THINK_INTERVAL,
                income_share: (1, 1),
                max_engineers: MAX_ENGINEERS,
                tier_engineers: (T2_ENGINEERS, T3_ENGINEERS),
                max_factories: MAX_FACTORIES,
                max_point_defenses: MAX_POINT_DEFENSES,
                first_wave: FIRST_WAVE,
                largest_wave: LARGEST_WAVE,
                max_army: usize::MAX,
                army_growth: None,
                max_aircraft: usize::MAX,
                max_fleet: usize::MAX,
                first_attack_tick: 0,
                commander_push_ticks: COMMANDER_PUSH_TICKS,
                missiles: true,
                discharge: true,
                enhancements: true,
                transports: true,
                attacks: true,
                tech_percent: 100,
                air_percent: 100,
                naval_percent: 100,
                max_air_factories: 2,
                first_air_wave: FIRST_AIR_WAVE,
                largest_air_wave: LARGEST_AIR_WAVE,
                land_percent: 100,
                favours: Favours::Economy,
                upgrade_alone: false,
                first_upgrade_tick: 0,
                finer: false,
                expert: false,
                backs_allies: false,
                spares_generators: false,
                own_units_tick: Some(NORMAL_OWN_UNITS_TICKS),
                extractor_t2_income: EXTRACTOR_T2_INCOME,
                income_an_upgrade: INCOME_AN_UPGRADE,
                air_factory_income: AIR_FACTORY_INCOME,
                t3_income: T3_INCOME,
                guard_income: GUARD_INCOME,
                tactical_launcher: true,
            },
            // Normal's numbers, but for strike aircraft in smaller groups, sooner; the rest of the
            // difference is how it plays (`tactics`).
            Self::Hard => Skill { largest_air_wave: HARD_LARGEST_AIR_WAVE, finer: true, own_units_tick: Some(0), ..Self::Normal.skill() },
            Self::Expert => Skill {
                expert: true,
                extractor_t2_income: EXPERT_EXTRACTOR_T2_INCOME,
                income_an_upgrade: EXPERT_INCOME_AN_UPGRADE,
                air_factory_income: EXPERT_AIR_FACTORY_INCOME,
                t3_income: EXPERT_T3_INCOME,
                guard_income: EXPERT_GUARD_INCOME,
                tactical_launcher: false,
                ..Self::Hard.skill()
            },
        }
    }
}

/// What a difficulty changes.
#[derive(Copy, Clone, Debug)]
pub(super) struct Skill {
    /// How often it decides anything, in ticks.
    pub(super) think_interval: u32,
    /// The share of its real income it plans as if it had, as a fraction: less makes it slower
    /// to expand and to climb the tech tree.
    pub(super) income_share: (i64, i64),
    pub(super) max_engineers: usize,
    /// Higher-tier engineers it keeps on top of `max_engineers`, at T2 or above and at T3.
    pub(super) tier_engineers: (usize, usize),
    pub(super) max_factories: usize,
    pub(super) max_point_defenses: usize,
    pub(super) first_wave: usize,
    pub(super) largest_wave: usize,
    /// The most land combat units, aircraft, and ships it keeps.
    pub(super) max_army: usize,
    /// From when the most land combat units grows, and every how many ticks by one.
    pub(super) army_growth: Option<(u32, u32)>,
    pub(super) max_aircraft: usize,
    pub(super) max_fleet: usize,
    /// It defends from the start, but sets out to attack only from this tick.
    pub(super) first_attack_tick: u32,
    /// When its commander starts joining full-size waves.
    pub(super) commander_push_ticks: u32,
    pub(super) missiles: bool,
    pub(super) discharge: bool,
    /// Whether its commander takes enhancements.
    pub(super) enhancements: bool,
    /// Whether it drops raiders by transport.
    pub(super) transports: bool,
    /// Whether it ever sends its army, fleet, or bombers at the enemy, beyond meeting what comes
    /// near home.
    pub(super) attacks: bool,
    /// Percentages of the incomes at which it climbs the tech tree (upgrading factories of every
    /// kind, and extractors), and builds air and naval factories.
    pub(super) tech_percent: i64,
    pub(super) air_percent: i64,
    pub(super) naval_percent: i64,
    pub(super) max_air_factories: usize,
    pub(super) first_air_wave: usize,
    pub(super) largest_air_wave: usize,
    /// The percentage of the land factories it wants for its income.
    pub(super) land_percent: i64,
    /// Which factories it builds before taking more deposits.
    pub(super) favours: Favours,
    /// Whether a factory may upgrade with no other factory still making units.
    pub(super) upgrade_alone: bool,
    /// No factory upgrades before this tick.
    pub(super) first_upgrade_tick: u32,
    /// Whether it does what only Hard does (`tactics`): balances energy against materiel, keeps its
    /// commander safe, and joins its allies' attacks.
    pub(super) finer: bool,
    /// Whether it does what only Expert does (`expert`).
    pub(super) expert: bool,
    /// Whether it sets out with an attack a person on its team makes (`Skill::beside_a_person`).
    pub(super) backs_allies: bool,
    /// Whether it leaves off generators while its energy is full and well ahead of what it spends.
    pub(super) spares_generators: bool,
    /// From when it builds its faction's own units and T4 ones, if it ever does.
    pub(super) own_units_tick: Option<u32>,
    pub(super) extractor_t2_income: i64,
    /// One more extractor upgrades at once for each this much mass income.
    pub(super) income_an_upgrade: usize,
    pub(super) air_factory_income: i64,
    pub(super) t3_income: i64,
    pub(super) guard_income: i64,
    /// Whether it builds a tactical missile launcher, which Expert's materiel does better without.
    pub(super) tactical_launcher: bool,
}

impl Skill {
    /// An Easy AI on a person's own side: it keeps building and attacks with them. With an
    /// opponent's limits, two of them made 12 of their team's 224 kills in the design owner's match
    /// (2026-12-31). It still thinks and climbs the tech tree as Easy does.
    pub(super) fn beside_a_person(self) -> Self {
        Self { max_engineers: 5, max_factories: self.max_factories * 2, max_army: 40, largest_wave: self.largest_wave * 2, first_attack_tick: self.first_attack_tick.min(ALLY_ATTACK_TICKS), backs_allies: true, ..self }
    }

    /// The most land combat units it keeps at `tick`.
    pub(super) fn most_army(&self, tick: u32) -> usize {
        let grown = self.army_growth.map_or(0, |(from, every)| tick.saturating_sub(from) / every);
        self.max_army.saturating_add(grown as usize)
    }
}
