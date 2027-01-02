//! What the game was started with: the command line on the desktop, the page's address in the
//! browser.

use std::path::PathBuf;

use sim_engine::ai::Difficulty;
use sim_engine::ai_strategy::Strategy;
use sim_engine::render::pipeline::Quality;
use sim_engine::replay::MapRef;
use sim_engine::seats::{read_starts, SeatPlan};
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::components::Team;

pub const DEFAULT_SEED: u64 = 0x5EED_2026;

/// `--ai`'s value: a difficulty, and "turtle" for Normal playing the Turtle strategy, as it was
/// once a difficulty of its own.
fn parse_opponent(name: &str) -> Option<(Difficulty, Option<String>)> {
    match name {
        "turtle" => Some((Difficulty::Normal, Some("turtle".to_string()))),
        _ => Difficulty::from_name(name).map(|difficulty| (difficulty, None)),
    }
}

/// `--teams`' value, as players a side: "2v2" is 2.
fn parse_teams(name: &str) -> Option<usize> {
    let (a, b) = name.split_once('v')?;
    let (a, b): (usize, usize) = (a.parse().ok()?, b.parse().ok()?);
    (a == b && [1, 2, 3, 4, 6].contains(&a)).then_some(a)
}

/// Whether `--strategy` may be this: a strategy's id, or "random".
fn is_strategy(name: &str) -> bool {
    name == "random" || Strategy::named(name).is_some()
}

/// The strategies' ids, for messages.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn strategy_names() -> String {
    Strategy::all().iter().map(|strategy| strategy.id.as_str()).collect::<Vec<_>>().join(", ")
}

// The browser build takes its options from the page address instead.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const USAGE: &str = "\
Usage: sim-engine [options]

  (no options)         Play a skirmish against the scripted AI
  --battle             Use the 5,000-unit stress test scenario instead of a skirmish
  --headless <ticks>   Run with no window, with AI or scripted orders, and print the checksum
  --autotest <secs>    Run the same thing in a window, sweep the zoom, print frame times,
                       and print the checksum
  --fast-forward <n>   With --autotest, run n ticks at full speed first, to test a later match
  --capture <dir>      With --autotest, save screenshots at several zoom levels
  --look-at <x>,<y>,<altitude>
                       With --autotest, hold the camera over this point at this altitude
                       instead of sweeping the zoom, and --capture a picture of the world
                       alone, without the interface, every twentieth of the run, named by
                       its tick
  --capture-ui         With --look-at, keep the interface in the pictures, as for a
                       campaign level's objectives and markers
  --soak <matches>     Play and replay AI-vs-AI matches, and report on the exit criteria
  --threads <n>        Threads for --soak and --fuzz (default 6)
  --fuzz <matches>     Play AI-vs-AI matches with random orders mixed into each player's,
                       checking every match-wide rule after every tick (docs/fuzzing.md),
                       from --seed, on --map and --teams. A failure prints the seed, tick
                       and rule, and saves a replay that plays the match to there
  --fuzz-ticks <n>     With --fuzz, the longest a match runs (default 18000, 30 minutes)
  --fuzz-out <dir>     With --fuzz, where failures' replays go (default fuzz-failures)
  --difficulties <blue>,<red>
                       With --soak, how well Blue and Red play (default
                       normal,normal)
  --strategies <blue>,<red>
                       With --soak, the strategies Blue and Red play (default
                       balanced,balanced)
  --factions <blue>,<red>
                       The factions Blue's and Red's players are, in a match or a
                       --soak, by their ids in data/factions.toml (default
                       garrison,garrison)
  --balance            Measure the unit data with the balance harness's duels (BALANCE.md)
  --balance-derive <t1|t2|t3|t1-air|air-bases|counters|missile-cruiser|swaps|factions|own-weapons|quality|structures|battle-line|domains|list|enhancements|factories|sources|stat-sources|family <name>|unit <key>|experimental <key>>
                       Derive a tier of land units' numbers, or T1 air's, from
                       data/balance_targets.toml, priced by duels against the tiers below as
                       the unit data has them; with air-bases, the Mobile Flak's gun from
                       the escort rule at T2; with counters, the Torpedo Boat's and Torpedo
                       Bomber's costs from the duels they win; with structures, the closing
                       share a structure's reach is priced at, from the T3 point defense's
                       hold, and the point defenses' prices by it; with battle-line, the T3
                       air base and the navy base from the battle line; or, with domains, measure the
                       fights between land, air, navy, and hovercraft against [domains];
                       with list, print every unit's price by the ability price list against
                       its cost; with unit <key>, one unit's price, job by job; with
                       stat-sources, what sets each family of each unit's stats
                       (data/stat_sources.toml), and with family <name>, one family's sources
  --no-tick-gate       With --soak, report tick times without failing on them, for
                       shared machines such as CI runners
  --seed <number>      Scenario seed
  --sound-check        Play each sound in turn, and exit
  --teams <1v1|2v2|3v3|4v4|6v6>
                       Players a side (default 1v1): 2v2 puts an AI ally beside you, against
                       two AIs, on a map with team starts: highland, saddleback, stillwater,
                       caldera or dovetail, which also hold 3v3; sunken_road or
                       hoarfrost_sound, 3v3 and 4v4; scattered_isles or lantern_atoll, 4v4;
                       or saltreach, 4v4 and 6v6
  --map <name>         Play on a map that comes with the game: highland, twin_passes, saddleback,
                       stillwater, scattered_isles, or the hand-shaped caldera, sunken_road,
                       lantern_atoll, whetstone, dovetail, hoarfrost_sound, or saltreach,
                       for any of the modes above, or playtest: a sandbox with 5 of every
                       unit and no commander, against two coastal bases that a turtling
                       AI holds; or a map file of your own, a path ending in .toml laid
                       out as data/maps' files are (docs/map-files.md)
  --generate <kind>    Play on a map made for the match: passes (a mountain range crossed by
                       valleys), central_lake (a lake ringed by land), or islands (a home
                       island each, and no land route). The same settings and map seed
                       always make the same map. Its settings, each optional:
                         --map-size <5|10|15|20>      km across (default 10)
                         --map-players <2|4|6|8>      starts: up to 2 at 5 km, 6 at 10 km,
                                                      8 at 15 and 20 km (default: up to 4)
                         --resources <sparse|normal|rich>
                         --reclaim <none|some|lots>   rock fields and woods
                         --terrain <flat|hilly|rugged>
                         --water <some|lots>          not for passes, which has none
                         --map-seed <number>          (default 1)
  --ai <beginner|easy|normal|hard|expert>
                       How well the AI opponent plays (default easy; normal in the
                       playtest). --ai turtle is normal with --strategy turtle
  --guide              Show a new player what to do, step by step, through a match against
                       the AI (data/tutorial.toml): Beginner unless --ai says otherwise
  --strategy <name>    What the AI opponent plays (data/ai_strategies.toml): balanced
                       (the default; turtle in the playtest), rush, tech, air, naval,
                       turtle, which builds up and defends and never attacks, or random
  --seats <list>       Who plays each seat of a match against the AI, Blue's first, with commas
                       between: your own as the faction you play, and each AI's as
                       faction.level.strategy. garrison,breakers.hard.rush is a 1v1. It takes
                       the place of --teams, --factions, --ai and --strategy
  --starts <list>      Where each player starts, Blue's first, with commas between: any of the
                       map's starts by its number, counted from north to south, and from west to
                       east in a row. --teams 2v2 --starts 1,4,2,3 puts each team's players in
                       opposite corners of a map with a start in each
  --watch              Watch the AI-vs-AI match the soak plays for --map and --seed,
                       seeing everything. V switches to Blue's or Red's sight, - and =
                       change the speed, a tap of Space pauses, and Space held
                       with the mouse turns the camera
  --view <all|blue|red>  With --watch, whose sight to start with (default all)
  --online <address>   Play another person through the relay at this address
                       (server/README.md), with --host to make a match on --map,
                       --seed, --teams and --fog and wait for them, or --join <id>
                       to join theirs. --name <name> is what they see you as, and
                       --faction <id> the faction you play (default garrison)
  --spectate <id>      Watch the online match with this id as it is played, about 3
                       minutes behind the players, or one that is over, which is kept
                       for 30 days: on the published site, or the --online <address>.
                       --from-start begins at its first moment instead of the latest
  --replay <file>      Watch a saved replay (.simreplay). Every match you play is kept in
                       replays/ (Esc, Replays lists them); Ctrl+S stars it, or keeps a
                       watched match. With --headless, play it without a window and
                       check its checksums
  --resume <file>      Go on with a saved match (.simsave). Save match in the menu (Esc) puts
                       them in saves/, and Saved matches lists them. The match you are
                       playing is also kept there every two minutes, and as you leave it
  --record <file>      With --headless, save the AI match as a replay
  --fog <on|off>       Fog of war, for every team and the AI too (default on)
  --quality <low|high> How much the land and sea draw (default high; low in the browser)
  --bloom <on|off|both>     A soft glow around the brightest light: sun glints, fire, engine
                       lights. Costs the graphics card more (default off). F8 in the game.
                       --bloom both saves each picture of --landscape or --capture twice,
                       without it and with it (as name_bloom.bmp)
  --entrance <on|off>  The match's opening, planetfall: each commander comes down from orbit
                       in a drop pod while the camera follows. Any key or click skips it
                       (default on; off in test runs)
  --entrance-capture <dir>  Save every frame of the opening here, a fifteenth of a second
                       apart, then exit: for pictures of it
  --landscape <dir>    Save pictures of the map's land and sea, with no units or interface,
                       from fixed views picked from its heights, then exit
  --landscape-frames <n>  With --landscape or --polish, also draw each view n more times and
                       print how long each frame took, waited for, and each pass's time on
                       the graphics card where the adapter can tell
  --polish <dir>       Save pictures of the fixed polish views in data/polish_views.toml:
                       the same moments of the same fights, bases and scenery every run, with
                       units and effects but no interface, for comparing how the game looks
                       before and after a change (scripts/polish_pairs.py), then exit
  --polish-only <names>  With --polish, only these views, comma-separated
  --set-pieces <dir>   Save the frames of the set pieces in data/set_pieces.toml: staged
                       fights filmed along a fixed camera path, the same every run, for the
                       README's animations (scripts/set_pieces.sh), then exit
  --set-pieces-file <file>  With --set-pieces, the pieces in this file instead, such as the
                       launch trailer's shots, data/trailer.toml (docs/launch-media.md)
  --set-pieces-only <names>  With --set-pieces, only these, comma-separated
  --set-pieces-fps <n> With --set-pieces, frames a second of animation (20 if not given); a
                       low number gives a few stills along the path
  --set-pieces-size <w>x<h>  With --set-pieces, the frames' size in pixels (1440x900 if not
                       given); the camera frames the same view at any size of the same shape
  --set-pieces-still <tick>  With --set-pieces, one picture of each piece, at this tick, in
                       place of its frames (scripts/screenshots.py)
  --set-pieces-sound   With --set-pieces, only each piece's sound, with nothing drawn, for when
                       the sounds changed and the pictures didn't (docs/launch-media.md)
  --profile            With --polish, also time each view's parts (terrain, shadows, units,
                       water, wakes, smoke, domes) and costly features by the clock, on any graphics
                       card, and print one table at the end (docs/frame-budget.md); draws
                       each way --landscape-frames times, 20 if not given
  --no-window <w>x<h>  With --polish, draw pictures this many pixels across and down without
                       opening a window, for a machine with a graphics card but no screen
  --scenario <id>      Play a playtest scenario from data/scenarios.toml: a balance fight,
                       with Blue's units yours and Red's scripted (README, Playtest scenarios)
  --tutorial           Play the tutorial (data/tutorial.toml): short lessons on the controls,
                       the economy, what things cost, and counters
  --lesson <id>        With --tutorial, start at this lesson instead of the first
  --campaign           Play the campaign (data/campaign.toml): missions against a scripted
                       enemy, each with a base already standing on both sides
  --level <id>         With --campaign, play this level instead of the first

Controls:
  Left-drag or click   Select your units. A box over fighting units and engineers or
                       structures selects only the fighting units. The commander is left
                       out when other fighting units are in the box: click it, or box
                       it alone (or with only engineers), to select it
  Double-click         Select all your units of that type on screen
  Ctrl + Z             Select all your units, anywhere, of the types selected
  Ctrl + B             Select all your engineers
  . and /              Go to the next engineer, or the next factory, with nothing to do.
                       With Shift, select them all
  Shift + click        Add a unit to the selection, or remove it
  Shift (hold)         Show every unit's pending orders
  Shift + drag         Add a box of units to the selection
  Right-click          Attack an enemy, assist or repair a friend, reclaim a wreck,
                       tree, or rock, move to the ground, or set a factory's rally point.
                       Builders assist what builds or upgrades (factories, silos,
                       extractors, radars) and repair everything else. With nothing
                       selected, centers the view on the spot, at the same zoom
  Shift + a factory unit  Queue 5 at a time, by button or key. Right-click takes
                       one off the queue, and with Shift, 5
  Shift + drag an icon Move an order or rally point somewhere else
  Shift + T            With builders selected, take up a build template, or the next; click to
                       place it, R turns it. With only buildings selected, save them as one
  With a factory       Right-click sets its rally point, Shift adds a stop, Alt has new units
                       attack-move there, and P then a click has them patrol
  Shift + right-click  Queue the order after what the selection is already doing
  Hold right-click     On a move, hold the button: after a moment each unit's end spot shows,
                       lightly shaded. Drag the way the group should face there; it lines
                       up across that way and turns to face it. Let go to give the move,
                       or press Esc to drop it. Works for M, F and J clicks too
  Left-drag, placing   Build a row of structures
  Shift + left-click   Queue a structure, and keep placing
  Shift + left-drag    Queue a row of structures, and keep placing
  M, then left-click   Move there, whatever is under the cursor
  F, then left-click   Attack-move
  Y, then left-click   Assist a friendly unit: stay with it and protect it
  Alt + right-click    Attack-move
  Ctrl + right-click   Formation move: travel together at the slowest unit's pace.
                       Add Alt to attack-move. Command works too
  J, then left-click   Formation move. Hold Alt when clicking to attack-move
  I, then left-click   Attack ground: keep firing at a spot, even out of sight.
                       Shells that land on debris destroy it, and its materiel
  P, then left-click   Patrol there, from where the units are. Shift queues it after their
                       orders, and each further Shift-click adds a point to the loop
  P + right-click      Hold P: the first right-click patrols, the rest add points
  X                    Stop
  L, then left-click   Discharge an enemy with the commander
  L, then left-click   With missile launchers: launch at an enemy or a spot on the ground.
                       The button shows the missiles stowed and how many fit, as 2/5.
                       Right-clicking an enemy launches too
  O                    Pause or resume the selected factories and construction sites,
                       or switch a cloak on and off
  R, then click        Repair: the selected builders help finish what a friendly unit or
                       structure is building, upgrading or mending now, then stop
  G, then click        Reclaim a wreck, tree or rock, or one of your own units or structures
                       with the selected builders. An unfinished structure gives back all
                       that was spent on it. Shift queues more
  Ctrl + C, then click Capture an enemy unit or structure with the selected builders.
                       Right-clicking an enemy with engineers alone does it too
  Ctrl + T, then click Teleport a commander with a teleporter. Command works too
  Ctrl + K             Self-destruct the selection in 5 seconds, or stop counting.
                       Command works too
  Ctrl + 1 to 0        Save the selection as a group, or clear it if nothing is selected.
                       Command works too
  1 to 0               Select that group, and press again quickly to jump the camera to it.
                       With Shift, add it to the selection
  W E S D A Z C V     With builders: place a structure. Related ones share a key, and
                       pressing it again moves on to the next: W factories, E materiel,
                       S energy, D defenses and anti-air, A artillery and missiles,
                       Z radar and sonar, C shields and missile defense, V support
  Enter                Online: chat, to your team or, with Shift, to everyone. Tab
                       switches while typing, and Esc closes it
  H                    Online: ping the spot under the pointer, on the map or the
                       minimap, for your team, or your opponent in a 1v1. With Alt it
                       says attack here, and with Shift, help here
  N                    Mute or unmute
  F8                   Bloom on or off
  F9                   In a team match: each ally in their own color, or all
                       allies in one shared ally color
  - and =              Sound quieter and louder
  Alt + = and -        Against the AI: run the match 2 or 4 times as fast, and back. The
                       number pad's + and - do the same
  Alt + R              Show what debris and rocks are worth to reclaim
  Space, or ,          Tap: jump to your commander. Hold and move the mouse:
                       turn the camera round the middle of the view; let go
                       and it looks as usual again
  Right-click a transport  With land units selected, board it; with factories
                       selected, ferry the land units they make aboard it
  Right-click a land unit  With a transport selected, pick it up
  Ctrl + L             Load: land units board the transport you click next, or the
                       selected transport picks up the land unit you click next; with
                       both selected, they board at once
  Ctrl + U             Unload the selected transports where you click next
  Ctrl + A             Select all your units that fight, or all your units if none do
  Ctrl + P             Pause or resume the game. Orders given while paused wait for
                       it to resume. Command works too, and so does the Pause button
  Scroll               Zoom, towards the cursor
  Middle-drag          Move the view, holding the map under the pointer
  Arrow keys           Pan
  Esc                  Cancel placement or attack-move, or clear the selection; with
                       nothing to cancel, open the menu (save match, settings, replays, leave)
  F10                  Open the menu

A marker and a line of text confirm each order. A click that shows nothing never reached
the game.";

#[derive(Default)]
pub struct Options {
    /// The relay to play an online match through, and whether to host one or which to join.
    pub online: Option<String>,
    pub host: bool,
    pub join: Option<String>,
    /// The online match to watch, a few minutes behind its players (`--spectate`, `?spectate=`),
    /// and whether from its start rather than from the latest there is.
    pub spectate: Option<String>,
    pub from_start: bool,
    pub name: Option<String>,
    pub battle: bool,
    pub headless_ticks: Option<u32>,
    pub autotest_seconds: Option<u32>,
    pub fast_forward: u32,
    pub capture_dir: Option<PathBuf>,
    /// With --autotest, a fixed view to hold instead of the zoom sweep: where, and how high.
    pub look_at: Option<[f64; 3]>,
    /// With --look-at, keep the interface in the pictures.
    pub capture_ui: bool,
    pub soak: Option<u64>,
    /// Fuzzed matches to play (`sim_core::fuzz`), how long each may run, and where failures go.
    pub fuzz: Option<u64>,
    pub fuzz_ticks: Option<u32>,
    pub fuzz_out: Option<PathBuf>,
    /// Print the balance harness's measurements of today's unit data (BALANCE.md).
    pub balance: bool,
    /// Print T1 land's first-pass numbers, derived from the balance targets.
    pub balance_derive: Option<String>,
    pub threads: Option<usize>,
    pub no_tick_gate: bool,
    pub seed: Option<u64>,
    pub sound_check: bool,
    pub map: Option<PathBuf>,
    /// A map made for the match from these choices, instead of one that comes with the game.
    pub generate: Option<sim_engine::sim::maps::Choices>,
    /// How hard the AI opponent plays: easy unless asked otherwise.
    pub difficulty: Option<Difficulty>,
    /// Show the guide through a first match (`sim_engine::guide`).
    pub guide: bool,
    /// What it plays, by its id in data/ai_strategies.toml, or "random": balanced unless asked.
    pub strategy: Option<String>,
    /// How well Blue and Red play in a soak.
    pub soak_difficulties: Option<[Difficulty; 2]>,
    /// What Blue and Red play in a soak.
    pub soak_strategies: Option<[&'static Strategy; 2]>,
    /// Blue's and Red's factions (`--factions`, `?factions=`), by their keys in
    /// data/factions.toml: for a match against the AI, a watched match, or a soak.
    pub factions: Option<[String; 2]>,
    /// Who plays each seat of a match against the AI, and as what (`--seats`, `?seats=`), as
    /// `sim_engine::seats` reads it, in place of the players a side, the factions and the AI.
    pub seats: Option<String>,
    /// The number of each player's start, Blue's first (`--starts`, `?starts=`), as
    /// `MapSource::at_starts` takes them. Empty for the map's own.
    pub starts: Vec<u8>,
    /// Host the match from the page's lobby (`?lobby`), where it can be changed until it starts.
    pub lobby: bool,
    /// The faction this player is in an online match (`--faction`, `?faction=`), by its key.
    pub faction: Option<String>,
    /// Players a side: 1, a 1v1, unless asked for a team match on a map with the starts for it.
    pub per_team: usize,
    /// Watch the soak's AI-vs-AI match for the map and seed instead of playing.
    pub watch: bool,
    /// Whose sight a watched match starts in: `None` for everything.
    pub view: Option<Team>,
    /// Play with fog of war turned off, for every team. It is on unless asked otherwise.
    pub no_fog: bool,
    /// Play a playtest scenario from data/scenarios.toml instead of a match.
    pub scenario: Option<String>,
    /// Watch a saved replay: a file on the desktop; in the browser, `upload` for the one the
    /// page was given, or the address of one.
    pub replay: Option<String>,
    /// Go on with a saved match (`sim_engine::saves`): a file on the desktop; in the browser, its
    /// id in the page's store.
    pub resume: Option<String>,
    /// With --headless, save the match as a replay here.
    pub record: Option<PathBuf>,
    /// Play the tutorial (data/tutorial.toml) instead of a match, from this lesson, or the first.
    pub tutorial: Option<Option<String>>,
    /// Play the campaign (data/campaign.toml) instead of a match, this level, or the first.
    pub campaign: Option<Option<String>>,
    /// How much the land and sea draw, if not the platform's default.
    pub quality: Option<Quality>,
    /// Whether a match opens with planetfall (`render::planetfall`), if said.
    pub entrance: Option<bool>,
    /// Save each frame of the opening here, then exit. Not in the browser.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub entrance_capture: Option<PathBuf>,
    /// Draw with bloom, which is off unless asked for (render/bloom.rs).
    /// In the browser, keep the simulation on the page's thread instead of in a worker.
    pub no_worker: bool,
    pub bloom: bool,
    /// Whether bloom was asked for or against (`--bloom`, `?bloom=`), rather than left to the
    /// player's settings.
    pub bloom_given: bool,
    /// Save each picture twice, without bloom and with it, for comparing (--bloom both).
    pub bloom_both: bool,
    /// Save pictures of the land and sea here, then exit. Not in the browser.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub landscape_dir: Option<PathBuf>,
    /// With `landscape_dir`, how many more times to draw each view to time it.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub landscape_frames: u32,
    /// Where to save the polish views (`run_polish`), and which of them, if not all. The
    /// browser has no files to save them to.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub polish_dir: Option<PathBuf>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub polish_only: Option<Vec<String>>,
    /// Where to save the set pieces' frames (`run_set_pieces`), which of them, and how many
    /// frames a second.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_dir: Option<PathBuf>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_file: Option<PathBuf>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_only: Option<Vec<String>>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_fps: Option<f64>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_size: Option<[u32; 2]>,
    /// The tick to take one picture of each set piece at, in place of its frames.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_still: Option<u32>,
    /// Save only the set pieces' sounds, and draw nothing.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub set_pieces_sound: bool,
    /// With `polish_dir`, also profile each view: what each part of the scene and each costly
    /// feature costs, by the clock, in one table at the end.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub profile: bool,
    /// With `polish_dir`, the size to draw at with no window open.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub no_window: Option<[u32; 2]>,
}

/// On or off, for --fog and ?fog=.
fn parse_switch(name: &str) -> Option<bool> {
    match name {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// A picture's size in pixels, such as 1920x1080.
#[cfg(not(target_arch = "wasm32"))]
fn parse_size(given: &str) -> Option<[u32; 2]> {
    let (width, height) = given.split_once('x')?;
    Some([width.parse().ok()?, height.parse().ok()?]).filter(|size: &[u32; 2]| size.iter().all(|side| (64..=8192).contains(side)))
}

/// A view by name, for --view and ?view=: everything, or one team's sight.
fn parse_view(name: &str) -> Option<Option<Team>> {
    match name {
        "all" => Some(None),
        "blue" => Some(Some(Team::Blue)),
        "red" => Some(Some(Team::Red)),
        _ => None,
    }
}

/// In the browser, options come from the page's address instead (`options_from`). An address
/// without options shows the page's map choice (index.html), so the game waits.
#[cfg(target_arch = "wasm32")]
pub fn parse_options() -> Result<Option<Options>, String> {
    let search = web_sys::window().and_then(|window| window.location().search().ok()).unwrap_or_default();
    if search.trim_start_matches('?').is_empty() {
        return Ok(None);
    }
    let params = web_sys::UrlSearchParams::new_with_str(&search).map_err(|_| "the page address cannot be read".to_string())?;
    Ok(Some(options_from(|name| params.get(name))))
}

/// The options in a page's address: `?map=highland`, `?seed=7`, `?battle` for the stress test,
/// and `?watch` with `&view=blue` to watch an AI match. `map=skirmish` is the generated map, as
/// no map is. `get` gives an option's text, empty for one with no value. An address is easy to
/// mistype, so what cannot be read is left out rather than refused.
#[cfg(any(target_arch = "wasm32", test))]
fn options_from(get: impl Fn(&str) -> Option<String>) -> Options {
    let has = |name: &str| get(name).is_some();
    let mut options = Options { map: get("map").filter(|name| name != "skirmish").map(PathBuf::from), ..Options::default() };
    if get("map").as_deref() == Some("generate") {
        options.map = None;
        options.generate = Some(sim_engine::sim::maps::Choices {
            kind: get("kind").unwrap_or_default(),
            size_km: get("size").and_then(|size| size.parse().ok()),
            players: get("players").and_then(|players| players.parse().ok()),
            resources: get("resources"),
            reclaim: get("reclaim"),
            terrain: get("terrain"),
            water: get("water"),
            seed: get("mapseed").and_then(|seed| seed.parse().ok()),
        });
    }
    options.seed = get("seed").and_then(|seed| seed.parse().ok());
    options.battle = has("battle");
    if let Some(name) = get("ai") {
        (options.difficulty, options.strategy) = parse_opponent(&name).map_or((None, None), |(difficulty, strategy)| (Some(difficulty), strategy));
    }
    options.strategy = get("strategy").filter(|name| is_strategy(name)).or(options.strategy);
    options.guide = get("guide").and_then(|name| parse_switch(&name)) == Some(true);
    options.per_team = get("teams").and_then(|name| parse_teams(&name)).unwrap_or(1);
    // Blue's and Red's factions, as `--factions`: a key that is not a faction leaves both the
    // Garrison Corps.
    options.factions = get("factions").and_then(|names| match names.split(',').collect::<Vec<_>>().as_slice() {
        [blue, red] if resolve_factions(Some(&[blue.to_string(), red.to_string()])).is_ok() => Some([blue.to_string(), red.to_string()]),
        _ => None,
    });
    options.seats = get("seats").filter(|text| SeatPlan::read(text, 0).is_ok());
    if let Some(plan) = options.seats.as_ref().and_then(|text| SeatPlan::read(text, 0).ok()) {
        options.per_team = plan.per_team();
    }
    options.starts = get("starts").and_then(|text| read_starts(&text).ok()).unwrap_or_default();
    options.faction = get("faction").filter(|key| BlueprintDb::standard().find_faction(key).is_some());
    options.watch = has("watch");
    options.online = get("online").filter(|address| !address.is_empty());
    options.host = has("host");
    options.lobby = has("lobby");
    options.join = get("join").filter(|id| !id.is_empty());
    options.spectate = get("spectate").filter(|id| !id.is_empty());
    options.from_start = get("begin").as_deref() == Some("start");
    options.name = get("name");
    options.view = get("view").and_then(|name| parse_view(&name)).flatten();
    options.no_fog = get("fog").and_then(|name| parse_switch(&name)) == Some(false);
    options.scenario = get("scenario");
    options.replay = get("replay");
    options.resume = get("save").filter(|id| !id.is_empty());
    // `?tutorial` starts at the first lesson, and `?tutorial=<id>` at that one.
    options.tutorial = has("tutorial").then(|| get("tutorial").filter(|id| !id.is_empty()));
    // `?campaign` starts at the first level, and `?campaign=<id>` at that one.
    options.campaign = has("campaign").then(|| get("campaign").filter(|id| !id.is_empty()));
    options.quality = get("quality").and_then(|name| Quality::parse(&name));
    options.bloom = get("bloom").and_then(|name| parse_switch(&name)) == Some(true);
    options.bloom_given = get("bloom").and_then(|name| parse_switch(&name)).is_some();
    options.entrance = get("entrance").and_then(|name| parse_switch(&name));
    options.no_worker = get("worker").and_then(|name| parse_switch(&name)) == Some(false);
    options
}

#[cfg(not(target_arch = "wasm32"))]
pub fn parse_options() -> Result<Option<Options>, String> {
    parse_arguments(std::env::args().skip(1)).map(Some)
}

/// The options in a command line, without the program's own name.
#[cfg(not(target_arch = "wasm32"))]
fn parse_arguments(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        let number = |name: &str, text: String| text.parse::<u64>().map_err(|_| format!("{name} needs a number"));
        match arg.as_str() {
            "--battle" => options.battle = true,
            "--headless" => options.headless_ticks = Some(number("--headless", value("--headless")?)? as u32),
            "--autotest" => options.autotest_seconds = Some(number("--autotest", value("--autotest")?)? as u32),
            "--fast-forward" => options.fast_forward = number("--fast-forward", value("--fast-forward")?)? as u32,
            "--capture" => options.capture_dir = Some(PathBuf::from(value("--capture")?)),
            "--capture-ui" => options.capture_ui = true,
            "--look-at" => {
                let given = value("--look-at")?;
                let numbers: Vec<f64> = given.split(',').map(|part| part.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| format!("--look-at takes x,y,altitude, not {given}"))?;
                let [x, y, altitude] = numbers[..] else {
                    return Err(format!("--look-at takes x,y,altitude, not {given}"));
                };
                options.look_at = Some([x, y, altitude]);
            }
            "--soak" => options.soak = Some(number("--soak", value("--soak")?)?),
            "--fuzz" => options.fuzz = Some(number("--fuzz", value("--fuzz")?)?),
            "--fuzz-ticks" => options.fuzz_ticks = Some(u32::try_from(number("--fuzz-ticks", value("--fuzz-ticks")?)?).map_err(|_| "--fuzz-ticks is too large".to_string())?),
            "--fuzz-out" => options.fuzz_out = Some(PathBuf::from(value("--fuzz-out")?)),
            "--balance" => options.balance = true,
            "--balance-derive" => {
                let what = value("--balance-derive")?;
                options.balance_derive = Some(match what.as_str() {
                    "unit" => format!("unit {}", value("--balance-derive unit")?),
                    "family" => format!("family {}", value("--balance-derive family")?),
                    "experimental" => format!("experimental {}", value("--balance-derive experimental")?),
                    _ => what,
                });
            }
            "--threads" => options.threads = Some(number("--threads", value("--threads")?)? as usize),
            "--no-tick-gate" => options.no_tick_gate = true,
            "--seed" => options.seed = Some(number("--seed", value("--seed")?)?),
            "--sound-check" => options.sound_check = true,
            "--map" => options.map = Some(PathBuf::from(value("--map")?)),
            "--generate" => options.generate.get_or_insert_default().kind = value("--generate")?,
            "--map-size" => options.generate.get_or_insert_default().size_km = Some(number("--map-size", value("--map-size")?)? as u32),
            "--map-players" => options.generate.get_or_insert_default().players = Some(number("--map-players", value("--map-players")?)? as u32),
            "--map-seed" => options.generate.get_or_insert_default().seed = Some(number("--map-seed", value("--map-seed")?)?),
            "--resources" => options.generate.get_or_insert_default().resources = Some(value("--resources")?),
            "--reclaim" => options.generate.get_or_insert_default().reclaim = Some(value("--reclaim")?),
            "--terrain" => options.generate.get_or_insert_default().terrain = Some(value("--terrain")?),
            "--water" => options.generate.get_or_insert_default().water = Some(value("--water")?),
            "--ai" => {
                let (difficulty, strategy) = parse_opponent(&value("--ai")?).ok_or("--ai needs beginner, easy, normal, hard or expert, or turtle")?;
                options.difficulty = Some(difficulty);
                options.strategy = strategy.or(options.strategy.take());
            }
            "--guide" => options.guide = true,
            "--teams" => {
                options.per_team = parse_teams(&value("--teams")?).ok_or("--teams needs 1v1, 2v2, 3v3, 4v4, or 6v6")?;
            }
            "--difficulties" => {
                let names = value("--difficulties")?;
                let pair: Vec<Option<Difficulty>> = names.split(',').map(Difficulty::from_name).collect();
                match pair.as_slice() {
                    [Some(blue), Some(red)] => options.soak_difficulties = Some([*blue, *red]),
                    _ => return Err("--difficulties needs two of beginner, easy, normal, hard and expert, with a comma between".to_string()),
                }
            }
            "--strategies" => {
                let names = value("--strategies")?;
                let pair: Vec<Option<&'static Strategy>> = names.split(',').map(Strategy::named).collect();
                match pair.as_slice() {
                    [Some(blue), Some(red)] => options.soak_strategies = Some([blue, red]),
                    _ => return Err(format!("--strategies needs two of {}, with a comma between", strategy_names())),
                }
            }
            "--factions" => {
                let names = value("--factions")?;
                match names.split(',').collect::<Vec<_>>().as_slice() {
                    [blue, red] => options.factions = Some([blue.to_string(), red.to_string()]),
                    _ => return Err("--factions needs two factions from data/factions.toml, with a comma between, such as breakers,garrison".to_string()),
                }
            }
            "--seats" => {
                let text = value("--seats")?;
                options.per_team = SeatPlan::read(&text, 0).map_err(|error| format!("--seats: {error}"))?.per_team();
                options.seats = Some(text);
            }
            "--starts" => options.starts = read_starts(&value("--starts")?).map_err(|error| format!("--starts: {error}"))?,
            "--faction" => {
                let key = value("--faction")?;
                if BlueprintDb::standard().find_faction(&key).is_none() {
                    return Err(format!("--faction: no faction {key:?} in data/factions.toml"));
                }
                options.faction = Some(key);
            }
            "--strategy" => {
                let name = value("--strategy")?;
                if !is_strategy(&name) {
                    return Err(format!("--strategy needs one of {}, or random", strategy_names()));
                }
                options.strategy = Some(name);
            }
            "--watch" => options.watch = true,
            "--online" => options.online = Some(value("--online")?),
            "--host" => options.host = true,
            "--join" => options.join = Some(value("--join")?),
            "--spectate" => options.spectate = Some(value("--spectate")?),
            "--from-start" => options.from_start = true,
            "--name" => options.name = Some(value("--name")?),
            "--view" => options.view = parse_view(&value("--view")?).ok_or("--view needs all, blue, or red")?,
            "--bloom" => match value("--bloom")?.as_str() {
                "both" => (options.bloom, options.bloom_both, options.bloom_given) = (true, true, true),
                name => (options.bloom, options.bloom_given) = (parse_switch(name).ok_or("--bloom needs on, off, or both")?, true),
            },
            "--fog" => options.no_fog = !parse_switch(&value("--fog")?).ok_or("--fog needs on or off")?,
            "--entrance" => options.entrance = Some(parse_switch(&value("--entrance")?).ok_or("--entrance needs on or off")?),
            "--entrance-capture" => options.entrance_capture = Some(PathBuf::from(value("--entrance-capture")?)),
            "--landscape" => options.landscape_dir = Some(PathBuf::from(value("--landscape")?)),
            "--polish" => options.polish_dir = Some(PathBuf::from(value("--polish")?)),
            "--profile" => options.profile = true,
            "--polish-only" => options.polish_only = Some(value("--polish-only")?.split(',').map(str::to_string).collect()),
            "--set-pieces" => options.set_pieces_dir = Some(PathBuf::from(value("--set-pieces")?)),
            "--set-pieces-file" => options.set_pieces_file = Some(PathBuf::from(value("--set-pieces-file")?)),
            "--set-pieces-only" => options.set_pieces_only = Some(value("--set-pieces-only")?.split(',').map(str::to_string).collect()),
            "--set-pieces-still" => options.set_pieces_still = Some(number("--set-pieces-still", value("--set-pieces-still")?)? as u32),
            "--set-pieces-sound" => options.set_pieces_sound = true,
            "--set-pieces-size" => {
                options.set_pieces_size = Some(parse_size(&value("--set-pieces-size")?).ok_or("--set-pieces-size needs a size like 1920x1200")?);
            }
            "--no-window" => options.no_window = Some(parse_size(&value("--no-window")?).ok_or("--no-window needs a size like 1920x1080")?),
            "--set-pieces-fps" => options.set_pieces_fps = Some(value("--set-pieces-fps")?.parse::<f64>().ok().filter(|fps| *fps > 0.0).ok_or("--set-pieces-fps needs a number above 0")?),
            "--landscape-frames" => options.landscape_frames = number("--landscape-frames", value("--landscape-frames")?)? as u32,
            "--quality" => options.quality = Some(Quality::parse(&value("--quality")?).ok_or("--quality needs low or high")?),
            "--scenario" => options.scenario = Some(value("--scenario")?),
            "--replay" => options.replay = Some(value("--replay")?),
            "--resume" => options.resume = Some(value("--resume")?),
            "--record" => options.record = Some(PathBuf::from(value("--record")?)),
            "--tutorial" => options.tutorial = Some(options.tutorial.flatten()),
            "--lesson" => options.tutorial = Some(Some(value("--lesson")?)),
            "--campaign" => options.campaign = Some(options.campaign.flatten()),
            "--level" => options.campaign = Some(Some(value("--level")?)),
            "--help" | "-h" => return Err(USAGE.to_string()),
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        }
    }
    Ok(options)
}

/// The text of a map file (`MapSettings::from_file`), where `--map` names one: a path ending
/// in `.toml`. Nothing where it names a map that comes with the game.
#[cfg(not(target_arch = "wasm32"))]
pub fn map_file_text(name: &std::path::Path) -> Option<Result<String, String>> {
    let is_file = name.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("toml"));
    is_file.then(|| std::fs::read_to_string(name).map_err(|error| format!("the map file {} cannot be read: {error}", name.display())))
}

/// The storage key the page keeps a picked map file under.
#[cfg(target_arch = "wasm32")]
const MAP_FILE_KEY: &str = "sim-engine-map-file";

/// In the browser, `?map=file` plays the map file the player picked on the page, which keeps
/// it in the browser's storage (index.html), so that reloading plays it again.
#[cfg(target_arch = "wasm32")]
pub fn map_file_text(name: &std::path::Path) -> Option<Result<String, String>> {
    (name.to_str() == Some("file")).then(|| {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .and_then(|storage| storage.get_item(MAP_FILE_KEY).ok().flatten())
            .ok_or_else(|| "no map file was picked: pick one on the setup page".to_string())
    })
}

/// The map the options choose, as settings that make it again, for a replay. A map file's
/// text goes in whole, so that the replay plays without the file. Options that do not make a
/// map, a bad map file among them, come out as the skirmish map; `main` has refused them already.
pub fn map_ref_of(options: &Options) -> MapRef {
    if let Some(level) = &options.campaign {
        let id = level.clone().unwrap_or_else(|| sim_engine::sim::campaign::all()[0].id.clone());
        return MapRef::Campaign { id };
    }
    match (&options.scenario, &options.generate, options.map.as_deref()) {
        (Some(id), _, _) => MapRef::Scenario { id: id.clone() },
        (None, Some(choices), _) => MapRef::Generated { choices: choices.clone() },
        (None, None, None) => MapRef::Skirmish,
        (None, None, Some(name)) if name.to_str() == Some("playtest") => MapRef::Playtest,
        (None, None, Some(name)) => match map_file_text(name) {
            Some(Ok(toml)) => MapRef::Custom { toml },
            Some(Err(_)) => MapRef::Skirmish,
            None => MapRef::Bundled { name: name.to_string_lossy().into_owned() },
        },
    }
}

/// Blue's and Red's factions from their keys in data/factions.toml: the Garrison Corps for both
/// when none are given.
pub fn resolve_factions(keys: Option<&[String; 2]>) -> Result<[sim_engine::sim::blueprints::FactionId; 2], String> {
    let Some(keys) = keys else { return Ok([sim_engine::sim::blueprints::FactionId::GARRISON; 2]) };
    let db = BlueprintDb::standard();
    let find = |key: &String| db.find_faction(key).ok_or_else(|| format!("--factions: no faction {key:?} in data/factions.toml"));
    Ok([find(&keys[0])?, find(&keys[1])?])
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn command_line(text: &str) -> Result<Options, String> {
        parse_arguments(text.split_whitespace().map(str::to_string))
    }

    /// An address's options, read as the browser reads them, less the escapes.
    fn address(text: &str) -> Options {
        options_from(|wanted| text.split('&').map(|pair| pair.split_once('=').unwrap_or((pair, ""))).find(|(name, _)| *name == wanted).map(|(_, value)| value.to_string()))
    }

    #[test]
    fn nothing_asked_for_is_the_skirmish() {
        let options = command_line("").expect("an empty command line is fine");
        assert!(!options.battle && !options.watch && !options.no_fog && options.seed.is_none());
        assert!(matches!(map_ref_of(&options), MapRef::Skirmish));
    }

    #[test]
    fn the_command_line_and_the_address_ask_for_the_same_match() {
        let pairs = [
            ("--map highland --seed 7", "map=highland&seed=7"),
            ("--watch --view blue --fog off", "watch&view=blue&fog=off"),
            ("--ai normal --teams 2v2", "ai=normal&teams=2v2"),
            ("--ai hard", "ai=hard"),
            ("--ai beginner --guide", "ai=beginner&guide=on"),
            ("--ai turtle", "ai=turtle"),
            ("--strategy random", "strategy=random"),
            ("--seats breakers.easy.rush,garrison", "seats=breakers.easy.rush,garrison"),
            ("--teams 2v2 --starts 4,1,2,3", "teams=2v2&starts=4,1,2,3"),
            ("--scenario torpedo_swarm", "scenario=torpedo_swarm"),
            ("--tutorial", "tutorial"),
            ("--campaign", "campaign"),
            ("--level the_narrows", "campaign=the_narrows"),
            ("--quality low --bloom on", "quality=low&bloom=on"),
            ("--battle", "battle"),
        ];
        for (line, page) in pairs {
            let (line_options, page_options) = (command_line(line).unwrap_or_else(|error| panic!("{line}: {error}")), address(page));
            assert_eq!(shown(&line_options), shown(&page_options), "{line} against ?{page}");
        }
    }

    /// What the two ways of asking share, to compare.
    fn shown(options: &Options) -> String {
        format!(
            "{:?}",
            (
                (&options.map, options.seed, options.watch, options.view, options.no_fog, options.battle),
                (options.difficulty, &options.strategy, options.per_team.max(1), &options.scenario, &options.tutorial, &options.campaign),
                (options.quality, options.bloom, options.bloom_given, options.guide, &options.seats, &options.starts),
            )
        )
    }

    #[test]
    fn a_bad_command_line_says_what_is_wrong() {
        for (line, about) in [
            ("--seed", "--seed needs a value"),
            ("--seed seven", "--seed needs a number"),
            ("--look-at 1,2", "x,y,altitude"),
            ("--quality best", "low or high"),
            ("--teams 2v3", "--teams"),
            ("--teams 5v5", "--teams"),
            ("--seats garrison,garrison", "--seats: one seat"),
            ("--starts 1,north", "--starts: \"north\" is not the number"),
            ("--marathon", "unknown option --marathon"),
        ] {
            let error = command_line(line).err().unwrap_or_else(|| panic!("{line} was taken"));
            assert!(error.contains(about), "{line}: {error}");
        }
    }

    #[test]
    fn a_mistyped_address_still_starts_a_match() {
        let options = address("seed=seven&ai=impossible&seats=me,you&teams=2v3&view=green&factions=nobody,garrison&quality=best");
        assert_eq!(shown(&options), shown(&address("watching")));
        assert!(options.factions.is_none());
    }

    #[test]
    fn a_generated_map_is_kept_as_its_choices() {
        let options = address("map=generate&kind=islands&size=5&players=4&mapseed=12");
        assert!(options.map.is_none());
        let MapRef::Generated { choices } = map_ref_of(&options) else { panic!("not a generated map") };
        assert_eq!((choices.kind.as_str(), choices.size_km, choices.players, choices.seed), ("islands", Some(5), Some(4), Some(12)));
    }

    #[test]
    fn every_option_in_the_help_is_known() {
        for word in USAGE.split(|letter: char| letter.is_whitespace() || "[](),.;:|`'\"".contains(letter)).filter(|word| word.starts_with("--") && word.len() > 2) {
            let error = command_line(word).err().unwrap_or_default();
            assert!(!error.starts_with("unknown option"), "the help names {word}, which nothing reads");
        }
    }
}
