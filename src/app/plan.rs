//! What is played and how, worked out from the options before any window opens: a match against
//! the AI, a watched one, a replay, a campaign level, a lesson, a scenario or the stress test.

use sim_engine::ai::Difficulty;
use sim_engine::ai_strategy::Strategy;
use sim_engine::driver::{CommandSource, DriverOptions};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::saves::Settings;
use sim_engine::seats::{AiSeat, SeatPlan, Seats};
use sim_engine::sim::blueprints::{BlueprintDb, FactionId};
use sim_engine::sim::components::{PlayerId, Team};
use sim_engine::sim::scenario::{MapSource, Scenario};
use sim_engine::sim_worker::MatchRecipe;

use super::headless::make_scenario;
use super::map_info::display_name;
use super::online::tally_server;
use super::options::{Options, resolve_factions};
use super::session::{RecordAs, player_team, watch_source};

pub struct Plan {
    pub options: Options,
    pub seed: u64,
    pub map_source: MapSource,
    map_ref: MapRef,
    pub map_name: String,
    /// The replay watched, which plays with its own fog setting.
    pub replay: Option<&'static Replay>,
    online: bool,
    /// Watching plays the soak's match for the seed, with no player, seen from any side.
    pub watching: bool,
    /// Not the stress test's scripted battle.
    pub is_match: bool,
    /// Whether it goes on from a saved match (`saves`), which a person played, whoever tests it.
    pub going_on: bool,
    /// The campaign level played, by its position. Not for a replay of a level, which plays the
    /// recording back as any replay does.
    pub level: Option<usize>,
    /// The lesson the tutorial starts with, by its position.
    pub lesson: Option<usize>,
    /// A playtest scenario's materiel on each side at the start, at its tier's prices, and the
    /// tier, for its score.
    pub scenario_start: Option<(f64, f64, u8)>,
    pub fog: bool,
    /// Whether the guide through a first match shows: only in a match against the AI.
    pub guide: bool,
    /// Each player's faction, where they were chosen (`--factions`, `--seats`). Otherwise each
    /// side is what its map makes it: a campaign level's own factions, or the Garrison Corps.
    factions: Option<Vec<FactionId>>,
    /// Who plays each seat, in a match against the AI.
    seats: Seats,
    /// Whether they were chosen seat by seat (`--seats`), which a save then keeps.
    seat_plan: Option<SeatPlan>,
    /// The AI's, or the best enemy AI's where they were chosen seat by seat.
    difficulty: Difficulty,
    strategy: &'static Strategy,
}

impl Plan {
    /// Works out what is played, or why it cannot be.
    pub fn new(seed: u64, mut options: Options, map_source: MapSource, map_ref: MapRef, replay: Option<&'static Replay>, online: bool) -> Result<Self, String> {
        // A replay is watched like an AI match, with its own fog setting.
        if let Some(replay) = replay {
            options.watch = true;
            options.battle = false;
            options.no_fog = !replay.header.fog;
        }
        if options.spectate.is_some() {
            options.watch = true;
            options.battle = false;
        }
        let map_name = match &map_source {
            MapSource::Skirmish | MapSource::SkirmishSwapped => "Skirmish".to_string(),
            MapSource::Map(map) => display_name(&map.name),
            MapSource::Teams(map, per_team) => format!("{} ({per_team}v{per_team})", display_name(&map.name)),
            MapSource::Playtest => "Playtest".to_string(),
            MapSource::Scenario(scenario) => scenario.title.clone(),
            MapSource::Lesson(_) => "Tutorial".to_string(),
            MapSource::Campaign(level, _) => sim_engine::sim::campaign::all()[*level].title.clone(),
        };
        let level = match &map_source {
            MapSource::Campaign(level, _) if replay.is_none() => Some(*level),
            _ => None,
        };
        let lesson = match &map_source {
            MapSource::Lesson(lesson) => Some(sim_engine::sim::lessons::all().iter().position(|other| other.id == lesson.id).unwrap_or(0)),
            _ => None,
        };
        let scenario_start = match &map_source {
            MapSource::Scenario(scenario) => {
                let db = BlueprintDb::standard();
                let tier = scenario.tier(&db);
                Some((sim_engine::scenario_page::side_materiel(&db, &scenario.blue, tier), sim_engine::scenario_page::side_materiel(&db, &scenario.red, tier), tier))
            }
            _ => None,
        };
        // The playtest sandbox is played against a turtle unless asked otherwise.
        let playtest = matches!(map_source, MapSource::Playtest);
        let strategy = match options.strategy.as_deref() {
            Some("random") => Strategy::random(seed, 1),
            Some(name) => Strategy::named(name).expect("checked when read"),
            None if playtest => Strategy::named("turtle").expect("data/ai_strategies.toml has turtle"),
            None => Strategy::balanced(),
        };
        // Seats are for a match against the AI, and only one on a map that has as many.
        let seated = !options.watch && !options.battle && !online && level.is_none() && lesson.is_none() && scenario_start.is_none();
        let seat_plan = options.seats.as_deref().filter(|_| seated).map(|text| SeatPlan::read(text, seed)).transpose()?;
        if let Some(plan) = seat_plan.as_ref().filter(|plan| plan.per_team() != map_source.per_team()) {
            return Err(format!("{0} seats are for a {1}v{1}, and this match is a {2}v{2}", plan.factions.len(), plan.per_team(), map_source.per_team()));
        }
        let guide = options.guide && !options.watch && !options.battle && !online && level.is_none() && lesson.is_none() && scenario_start.is_none();
        let difficulty = match options.difficulty {
            Some(difficulty) => difficulty,
            None if playtest => Difficulty::Normal,
            None if guide => Difficulty::Beginner,
            None => Difficulty::Easy,
        };
        let (difficulty, strategy) = seat_plan.as_ref().map_or((difficulty, strategy), |plan| {
            let hardest = plan.hardest_enemy();
            (hardest.difficulty, hardest.strategy)
        });
        let factions = match &seat_plan {
            Some(plan) => Some(plan.factions.clone()),
            // Each side's first half of the players, and the rest.
            None => options.factions.as_ref().map(|keys| resolve_factions(Some(keys))).transpose()?.map(|sides| sides.into_iter().flat_map(|side| vec![side; map_source.per_team()]).collect()),
        };
        Ok(Self {
            seed,
            map_ref,
            map_name,
            replay,
            online,
            watching: options.watch && !options.battle,
            is_match: !options.battle,
            going_on: false,
            level,
            lesson,
            scenario_start,
            // A lesson shows everything, as its steps talk about what is there.
            fog: !options.no_fog && lesson.is_none(),
            factions,
            seats: seat_plan.as_ref().map_or_else(|| Seats::against(AiSeat { difficulty, strategy }), |plan| plan.seats),
            seat_plan,
            guide,
            difficulty,
            strategy,
            map_source,
            options,
        })
    }

    /// The world at the start of the match, the same each time it starts again. An online
    /// match's comes from the host's settings instead.
    pub fn scenario(&self) -> Scenario {
        if let Some(replay) = self.replay {
            return replay.scenario().expect("checked when opened");
        }
        let scenario = make_scenario(self.seed, self.options.battle, &self.map_source, self.fog);
        match &self.factions {
            Some(factions) if self.is_match => scenario.with_player_factions(factions),
            _ => scenario,
        }
    }

    /// Whether this is someone else's online match, watched as it is played (`net::watch`).
    pub const fn spectates(&self) -> bool {
        self.online && self.watching
    }

    /// The seat of the person at this machine, in a match that is not online.
    pub const fn seat(&self) -> PlayerId {
        self.seats.human()
    }

    /// Who commands each side.
    pub fn source(&self) -> CommandSource {
        let seed = self.seed;
        if let Some(replay) = self.replay {
            return CommandSource::Replay(replay);
        }
        let test_ticks = self.options.autotest_seconds.filter(|_| !self.going_on).map(|seconds| self.options.fast_forward + seconds * 10);
        match (test_ticks, self.is_match) {
            // Playtest captures use the same opening orders as interactive play.
            (_, true) if self.scenario_start.is_some() || self.lesson.is_some() => CommandSource::Player,
            (_, true) if self.level.is_some() => CommandSource::Campaign(self.level.expect("just checked")),
            (Some(ticks), false) => CommandSource::Script { seed, ticks },
            (Some(ticks), true) => CommandSource::AiVsAi { seed, ticks },
            (None, false) => CommandSource::Player,
            (None, true) if self.watching => watch_source(seed, self.map_source.per_team(), self.map_source.map_units()),
            (None, true) => CommandSource::PlayerVsAi { seed, seats: self.seats },
        }
    }

    /// Whether a win should lead on to the Easy AI: after a match against the Beginner one.
    pub fn easy_is_next(&self) -> bool {
        self.difficulty == Difficulty::Beginner && matches!(self.source(), CommandSource::PlayerVsAi { .. }) && !self.online
    }

    /// Whether this is a test run of a playtest scenario, which waits for its first frame.
    pub fn testing_scenario(&self) -> bool {
        self.options.autotest_seconds.is_some() && self.scenario_start.is_some()
    }

    /// Whether the match opens with planetfall (`render::planetfall`): not a lesson, which starts
    /// over what it teaches, nor a scenario, nor one joined part way through, nor a test run,
    /// unless asked.
    pub fn has_opening(&self) -> bool {
        let asked = self.options.entrance.unwrap_or(self.options.autotest_seconds.is_none() || self.options.entrance_capture.is_some());
        self.is_match && self.lesson.is_none() && self.scenario_start.is_none() && self.options.fast_forward == 0 && !self.spectates() && asked
    }

    /// Whether the match waits for its opening, so that nobody loses a moment of play. Online,
    /// the relay keeps the time, and the pods come down as the match begins.
    pub fn waits_for_opening(&self) -> bool {
        self.has_opening() && !self.online
    }

    /// How the match runs, seen first as `viewer` sees it.
    pub fn driver_options(&self, viewer: Option<Team>) -> DriverOptions {
        let tested = self.options.autotest_seconds.is_some();
        // A campaign level waits behind its briefing.
        let briefing = self.level.is_some() && (!tested || self.options.fast_forward == 0);
        DriverOptions {
            viewer,
            fast_forward_ticks: self.options.fast_forward,
            start_paused: self.testing_scenario() || briefing || self.waits_for_opening(),
            linger: self.watching && !tested,
        }
    }

    /// Whose eyes the match opens in, when `watched` is what a watcher asked to see.
    pub fn viewer(&self, watched: Option<Team>) -> Option<Team> {
        if self.watching { watched } else { self.is_match.then(player_team) }
    }

    /// Every match and watched AI match is recorded, for saving as a replay; a replay itself,
    /// the battle and the playtest scenarios are not.
    pub fn record(&self) -> Option<RecordAs> {
        let recorded = self.is_match && self.replay.is_none() && !self.online && self.scenario_start.is_none() && self.lesson.is_none();
        recorded.then(|| RecordAs { map: self.map_ref.clone(), seed: self.seed, per_team: self.map_source.per_team(), starts: self.options.starts.clone(), human: (!self.watching).then(|| self.seat().index()), map_name: self.map_name.clone() })
    }

    /// Whether the match can be saved, to go on with later: one a person plays against the AI, or
    /// a campaign level. Online, the match is everyone's.
    pub fn can_be_saved(&self) -> bool {
        self.record().is_some_and(|record| record.human.is_some()) && (self.options.autotest_seconds.is_none() || self.going_on)
    }

    /// The settings to save with it.
    pub fn settings(&self) -> Settings {
        Settings {
            seed: self.seed,
            map: self.map_ref.clone(),
            per_team: self.map_source.per_team(),
            fog: self.fog,
            factions: self.options.factions.clone(),
            difficulty: self.difficulty,
            strategy: self.strategy.id.clone(),
            guide: self.guide,
            seats: self.seat_plan.as_ref().map(SeatPlan::to_string),
            starts: self.options.starts.clone(),
        }
    }

    /// What is played, for the list of saved matches.
    pub fn kind(&self) -> String {
        match self.level {
            Some(level) => format!("Campaign, mission {}", level + 1),
            None => {
                let level = match self.difficulty {
                    Difficulty::Beginner => "Beginner",
                    Difficulty::Easy => "Easy",
                    Difficulty::Normal => "Normal",
                    Difficulty::Hard => "Hard",
                    Difficulty::Expert => "Expert",
                };
                format!("Against the {level} AI")
            }
        }
    }

    /// The options that play on the same ground again with the same sides, for a match that was
    /// not started with them, but from a save.
    pub fn same_ground(&self) -> Vec<(&'static str, String)> {
        let mut options = Vec::new();
        if !self.going_on {
            return options;
        }
        if let MapRef::Bundled { name } = &self.map_ref {
            options.push(("map", name.clone()));
            options.push(("teams", format!("{0}v{0}", self.map_source.per_team())));
            if !self.options.starts.is_empty() {
                options.push(("starts", sim_engine::seats::starts_text(&self.options.starts)));
            }
        }
        let sides = self.seat_plan.as_ref().map(|plan| {
            let key = |seat: usize| BlueprintDb::standard().faction(plan.factions[seat]).key.clone();
            let mine = self.seat().index();
            [key(mine), key((mine + plan.per_team()) % plan.factions.len())]
        });
        options.extend(sides.or_else(|| self.options.factions.clone()).map(|keys| ("factions", keys.join(","))));
        options
    }

    /// What built the match, to build it again in a worker in the browser. Not for test runs,
    /// which report the world's own checksum, nor the tutorial or a campaign level, whose
    /// scripts run on the page, nor online play, whose ticks come from the relay, nor where the
    /// page is asked to keep it (`?worker=off`).
    pub fn recipe(&self) -> Option<MatchRecipe> {
        let elsewhere = self.options.autotest_seconds.is_none() && self.lesson.is_none() && self.level.is_none() && !self.online && !self.options.no_worker;
        elsewhere.then(|| MatchRecipe { map: self.map_ref.clone(), seed: self.seed, per_team: self.map_source.per_team(), starts: self.options.starts.clone(), fog: self.fog, battle: self.options.battle, factions: self.factions.clone().unwrap_or_default() })
    }

    /// Whether the match adds to the world tally: a person's match against the AI, a campaign
    /// level, or an online match, not a watched match, a replay, the tutorial, a playtest
    /// scenario, the battle, or a test run.
    pub fn counts_in_tally(&self) -> bool {
        self.is_match && !self.watching && self.replay.is_none() && self.lesson.is_none() && self.scenario_start.is_none() && self.options.autotest_seconds.is_none() && self.options.fast_forward == 0
    }

    /// The count of how far a match gets, for the site's page in the browser: of the same
    /// matches as the tally. `slot` is the player's place among its players.
    pub fn counts(&self, slot: usize) -> Option<sim_engine::player_counts::MatchCounts> {
        let chosen = matches!(self.source(), CommandSource::PlayerVsAi { .. }) && !self.online;
        (cfg!(target_arch = "wasm32") && self.counts_in_tally()).then(|| sim_engine::player_counts::MatchCounts::new(player_team(), slot, chosen.then_some(self.difficulty)))
    }

    /// The report of a match on this machine to the world tally, where it counts: under `key`, for
    /// a saved match gone on with.
    pub fn local_tally(&self, key: Option<&str>) -> Option<sim_engine::world_tally::Reporter> {
        use sim_engine::world_tally::Reporter;
        self.counts_in_tally().then(|| {
            let server = self.options.online.clone().unwrap_or_else(tally_server);
            key.map_or_else(|| Reporter::local(&server), |key| Reporter::resumed(&server, key))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::map_choice::map_choice;
    use super::super::options::map_ref_of;
    use super::*;

    fn plan(options: Options) -> Plan {
        let map = map_choice(&options).unwrap_or_else(|error| panic!("{error}"));
        let map_ref = map_ref_of(&options);
        Plan::new(7, options, map, map_ref, None, false).unwrap_or_else(|error| panic!("{error}"))
    }

    fn scenario_id() -> String {
        sim_engine::sim::playtest_scenarios::all()[0].id.clone()
    }

    #[test]
    fn a_skirmish_is_recorded_counted_and_opened() {
        let plan = plan(Options::default());
        assert!(matches!(plan.source(), CommandSource::PlayerVsAi { seed: 7, seats } if seats.ai(PlayerId(1)).difficulty == Difficulty::Easy));
        assert!(plan.fog && plan.has_opening() && plan.waits_for_opening() && plan.counts_in_tally());
        assert!(plan.record().is_some_and(|record| record.human == Some(0)) && plan.recipe().is_some());
        assert!(plan.driver_options(None).start_paused, "the match waits for its opening");
    }

    #[test]
    fn a_guided_match_is_against_the_beginner_ai_unless_asked() {
        let guided = plan(Options { guide: true, ..Options::default() });
        assert!(guided.guide && guided.easy_is_next() && guided.has_opening() && guided.record().is_some());
        assert!(matches!(guided.source(), CommandSource::PlayerVsAi { seats, .. } if seats.ai(PlayerId(1)).difficulty == Difficulty::Beginner));
        let harder = plan(Options { guide: true, difficulty: Some(Difficulty::Normal), ..Options::default() });
        assert!(harder.guide && !harder.easy_is_next());
        assert!(!plan(Options { guide: true, watch: true, ..Options::default() }).guide, "there is nobody to guide");
        assert!(!plan(Options { guide: true, tutorial: Some(None), ..Options::default() }).guide, "a lesson has its own steps");
    }

    #[test]
    fn a_watched_match_has_no_player() {
        let plan = plan(Options { watch: true, ..Options::default() });
        assert!(matches!(plan.source(), CommandSource::AiVsAi { seed: 7, .. }));
        assert!(plan.watching && !plan.counts_in_tally());
        assert!(plan.record().is_some_and(|record| record.human.is_none()));
        assert_eq!(plan.viewer(None), None);
        assert_eq!(plan.viewer(Some(Team::Red)), Some(Team::Red));
        assert!(plan.driver_options(None).linger, "a watcher can look over the end");
    }

    #[test]
    fn a_lesson_shows_everything_and_starts_at_once() {
        let plan = plan(Options { tutorial: Some(None), ..Options::default() });
        assert_eq!(plan.lesson, Some(0));
        assert!(matches!(plan.source(), CommandSource::Player));
        assert!(!plan.fog && !plan.has_opening() && plan.record().is_none() && plan.recipe().is_none());
        assert!(!plan.driver_options(None).start_paused);
    }

    #[test]
    fn a_campaign_level_waits_behind_its_briefing() {
        let plan = plan(Options { campaign: Some(None), ..Options::default() });
        assert!(matches!(plan.source(), CommandSource::Campaign(0)));
        assert!(plan.driver_options(None).start_paused && plan.counts_in_tally());
        assert!(plan.recipe().is_none(), "a level's script runs on the page");
    }

    #[test]
    fn a_scenario_is_played_by_its_own_orders() {
        let plan = plan(Options { scenario: Some(scenario_id()), ..Options::default() });
        assert!(matches!(plan.source(), CommandSource::Player));
        assert!(plan.scenario_start.is_some() && plan.record().is_none() && !plan.counts_in_tally());
    }

    #[test]
    fn a_test_run_ends_by_itself_and_leaves_no_trace() {
        let plan = plan(Options { autotest_seconds: Some(30), fast_forward: 100, ..Options::default() });
        assert!(matches!(plan.source(), CommandSource::AiVsAi { ticks: 400, .. }));
        assert!(!plan.has_opening() && !plan.counts_in_tally() && plan.recipe().is_none());
    }

    #[test]
    fn what_a_person_plays_can_be_saved_and_is_named() {
        let skirmish = plan(Options { difficulty: Some(Difficulty::Hard), ..Options::default() });
        assert!(skirmish.can_be_saved());
        assert_eq!(skirmish.kind(), "Against the Hard AI");
        let mission = plan(Options { campaign: Some(None), ..Options::default() });
        assert!(mission.can_be_saved());
        assert_eq!(mission.kind(), "Campaign, mission 1");
        for other in [Options { watch: true, ..Options::default() }, Options { tutorial: Some(None), ..Options::default() }, Options { scenario: Some(scenario_id()), ..Options::default() }, Options { battle: true, ..Options::default() }, Options { autotest_seconds: Some(3), ..Options::default() }] {
            assert!(!plan(other).can_be_saved());
        }
    }

    #[test]
    fn a_saved_matchs_settings_make_the_same_plan() {
        let factions = Some(["directorate".to_string(), "breakers".to_string()]);
        let options = Options { map: Some("highland".into()), difficulty: Some(Difficulty::Hard), strategy: Some("random".into()), factions, no_fog: true, guide: true, ..Options::default() };
        let mut first = plan(options);
        first.going_on = true;
        let settings = first.settings();
        let entry = sim_engine::saves::Entry { id: "a".into(), saved_at: 0, map: String::new(), kind: String::new(), ticks: 900, automatic: false, game_version: sim_engine::VERSION.into(), replay: None };
        let saved = sim_engine::saves::SavedMatch::new(entry, settings.clone(), sim_engine::saves::View::default(), Vec::new(), None);
        // Whatever else the game was started with gives way to the save.
        let mut options = Options { watch: true, battle: true, tutorial: Some(None), ..Options::default() };
        let (_, source) = super::super::saves::Resume::open(saved, None, &mut options).unwrap();
        let again = Plan::new(settings.seed, options, source, settings.map.clone(), None, false).unwrap();
        assert_eq!(again.settings(), settings);
        assert_eq!(again.scenario().world.compute_checksum(), first.scenario().world.compute_checksum());
        assert_eq!(first.same_ground(), [("map", "highland".to_string()), ("teams", "1v1".to_string()), ("factions", "directorate,breakers".to_string())]);
    }

    #[test]
    fn a_match_set_up_seat_by_seat_is_played_and_saved_that_way() {
        let text = "garrison.easy.turtle,garrison.normal.air,directorate.hard.rush,breakers";
        let options = Options { map: Some("stillwater".into()), per_team: 2, seats: Some(text.into()), starts: vec![6, 1, 2, 5], guide: true, ..Options::default() };
        let plan = plan(options);
        assert_eq!((plan.seat(), plan.record().unwrap().human, plan.kind()), (PlayerId(3), Some(3), "Against the Normal AI".to_string()), "the ally's level is not the enemies'");
        let world = plan.scenario().world;
        let keys: Vec<&str> = world.factions.iter().map(|&faction| world.blueprints.faction(faction).key.as_str()).collect();
        assert_eq!(keys, ["garrison", "garrison", "directorate", "breakers"]);
        assert_eq!(plan.recipe().unwrap().scenario().unwrap().world.compute_checksum(), world.compute_checksum(), "the worker plays the same match");
        let CommandSource::PlayerVsAi { seats, .. } = plan.source() else { panic!("against the AI") };
        assert_eq!((seats.ai(PlayerId(0)).strategy.id.as_str(), seats.ai(PlayerId(2)).difficulty), ("turtle", Difficulty::Hard));
        assert_eq!(plan.settings().seats.as_deref(), Some(text));
        assert_eq!(world.start_of(PlayerId(0)), plan.map_source.every_start()[5], "the person starts where they chose");
        assert_eq!((plan.settings().starts, plan.record().unwrap().starts), (vec![6, 1, 2, 5], vec![6, 1, 2, 5]));
        let wrong = Options { seats: Some(text.into()), ..Options::default() };
        assert!(Plan::new(7, wrong, MapSource::Skirmish, MapRef::Skirmish, None, false).is_err(), "four seats on a map for two");
    }

    /// Blue's first player's faction, and Red's.
    fn factions_of(scenario: &Scenario) -> [FactionId; 2] {
        [Team::Blue, Team::Red].map(|team| scenario.world.faction_of(scenario.world.first_player(team)))
    }

    #[test]
    fn a_campaign_level_keeps_its_own_factions() {
        for level in sim_engine::sim::campaign::all() {
            let plan = plan(Options { campaign: Some(Some(level.id.clone())), ..Options::default() });
            let written = [&level.blue, &level.red].map(|side| side.faction.as_ref().map_or(FactionId::GARRISON, |key| BlueprintDb::standard().find_faction(key).expect("checked by the campaign's tests")));
            assert_eq!(factions_of(&plan.scenario()), written, "{}", level.id);
        }
    }

    #[test]
    fn a_match_started_again_keeps_the_factions_picked() {
        let factions = ["directorate".to_string(), "garrison".to_string()];
        let plan = plan(Options { factions: Some(factions.clone()), ..Options::default() });
        let wanted = resolve_factions(Some(&factions)).expect("both are factions");
        assert_ne!(wanted[0], wanted[1]);
        // `scenario` is what the match starts from, the first time and again.
        assert_eq!(factions_of(&plan.scenario()), wanted);
        assert_eq!(plan.recipe().expect("a skirmish can run in the worker").factions, wanted);
    }
}
