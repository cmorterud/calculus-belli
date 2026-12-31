# Match-wide rules and the order fuzzer

Bugs that reach play are usually a rule broken in a way no unit test looked for: the Strategic
Missile Submarine replacing the dock that built it, bombers stuck past the map's edge, guns holding
fire with an enemy in reach. Two tools look for them systematically.

## The rules (`crates/sim-core/src/invariants.rs`)

`Invariants::check(&world)` runs after a tick and reports every rule broken, with the tick and the
unit. It only reads the world, so a match plays exactly the same with the checks on. Today's rules:

| Rule | What must hold |
| :-- | :-- |
| `unit-list`, `index-lists` | The unit list, and the factory, structure and silo lists, are sorted and hold only live units |
| `fresh-ids` | A new unit's id is higher than any before it |
| `health` | Every live unit has health above zero and at most its maximum |
| `economy` | Mass and energy stay between zero and storage; demand met between 0 and 1 |
| `progress` | Construction and upgrade progress stay between 0 and 1 |
| `in-play` | Nothing is past the outer margin; nothing but aircraft is off the map |
| `aircraft-off-map` | No aircraft stays off the map for 60 s |
| `blueprint-change` | A unit only turns into what it upgrades to, never a structure into a unit |
| `ownership` | A unit changes hands only by being captured, and is on its owner's team |
| `commanders` | A player still in the match has a live commander of theirs |
| `weapon-idle` | No weapon sits loaded for 20 s with an enemy it can certainly hit within 3/4 of its reach (weapons never idle, 2026-11-28) |
| `books` | Every tenth tick: the world's own lists (carried units, patrols, guards, factories, fields, footprints and routes) agree with the units themselves (`sim/consistency.rs`) |
| `match-result` | A result, once decided, does not change |

The weapon check is careful to count only targets any weapon of the right kind can hit: seen,
finished, not cloaked, not under the water, aircraft only while airborne at height (anti-air) or
landed (ground guns). It leaves out aircraft, artillery, missiles fired on order, broadside guns,
and, for now, a commander with a Discharge order (the Discharge holds the gun by design).

To add a rule: add a `Rule` variant with its name, check it in `Invariants::check`, and add a test
in `crates/sim-core/tests/invariants_test.rs` that breaks it on purpose and sees it caught.

## Where the rules run

- **Every soak match**, every tick (`--soak`, the pull-request soak and the nightly soak). A match
  that breaks a rule fails the soak, and the log names the seed, tick and rule. The CI summary
  table has a "Rules broken" column.
- **The order fuzzer**, below.
- **Tests**: `an_ai_match_keeps_every_rule` and `a_fuzzed_match_keeps_every_rule_and_replays`.

## The order fuzzer (`crates/sim-core/src/fuzz.rs`)

An AI-vs-AI match, with random orders mixed into each player's own: about 12 a minute a player,
after the first two minutes. The orders are ones a player could give, to their own units: moves,
attack-moves, formation and faced moves, patrols, builds near builders, factory queues, cancels,
upgrades, Discharge, enhancements, transports loading and unloading, teleports, missiles,
self-destruct (rarely, and the commander almost never). Three things more happen in the command
line's matches (`FuzzSettings`): the players' factions and the AIs' difficulties and strategies are drawn
from the seed (`mixed`), one tick in a hundred brings an order no interface gives, as a broken or altered copy of the game could
send online, with units that are not there or places off the map (`hostile_permille`), and the
match is looked at as the game looks at it, its snapshots made for each side (`look_every`), so
that a panic there is found too. They draw from a generator of their own
seeded from the match seed, so a fuzzed match is as deterministic as any other.

Each match fails on a broken rule, a panic in the simulation, or a replay that plays differently.

```
sim-engine --fuzz 40 --seed 1                       # 40 matches on the skirmish map
sim-engine --map stillwater --fuzz 12 --seed 1
sim-engine --map saddleback --teams 2v2 --fuzz 8
sim-engine --fuzz 1 --seed 6 --fuzz-ticks 30000     # one match, longer
```

A failure prints the seed, tick and rule, the command that plays the same match again, and saves
the replay to `fuzz-failures/`, which the game opens with `--replay <file>` to watch it happen.

CI runs it with the soak: 8 matches on a pull request, and at night 60 on the skirmish map, 15 on
each bundled map and 8 Saddleback 2v2s, from a seed that moves with the date. By hand:
`gh workflow run ci.yml -f run=fuzz -f fuzz_matches=120`.

## Units that get nowhere (`crates/sim-core/src/stuck.rs`)

No rule is broken when a unit has an order and never carries it out, so `StuckWatch` looks for that:
units on the ground or the water that mean to go somewhere and stay within 30 units of one spot for
30 s, and any unit that stays in one small part of the map for 90 s on its way. It is a tool to
look with, not a check that fails a build: a unit may wait for a good reason, as a formation does
for a member still on its way.

```
cargo run --release -p sim-balance --example stuck_units -- highland,caldera 1 1 4 15000 30
```

plays seeds 1 to 4 of each map, 1v1, for 15,000 ticks, with random orders on 30 ticks in a thousand (0 for the AI's
own only), and lists what it found by kind, with the seed, tick and unit.

## What they have found

- 2026-12-09: units given a queued move while walking to a transport came off it with an empty
  order queue, and the next tick panicked (fixed in `transport.rs`, test
  `a_move_queued_before_boarding_does_not_come_off_the_transport`).
- 2026-12-09 (first pull-request soak with the rules on): a ship's extra guns, its unit ordered
  onto a target behind a cliff, kept taking that target, found the shot blocked, and never fired
  at the enemies beside it (Scattered Isles seed 3). Fixed: an extra weapon passes over a blocked
  target for 5 s, as the main weapon already did (`ExtraWeapon::blocked`).
- 2026-12-09: a commander with a Discharge order its team cannot afford walks past enemies without
  firing its gun, possibly forever (open question for the design owner).
- 2026-12-27 (a nightly run, issue 312): a unit told to attack the ground stopped firing the guns
  that cannot hit the ground, with aircraft overhead. Fixed in `world/firing.rs`.
- 2026-12-27, from the `books` rule and the orders no interface gives: an order with units that are
  not there, a place off the map or the same unit twice could stop an online match for everyone,
  and `sensible()` now drops or cleans such orders; a unit boarding a transport when it was given
  another order, and a transport ordered to load while it had plans, were left on both lists; a
  player who went out left their units aboard an ally's transport.
- 2026-12-31, from the watch for units that get nowhere (`stuck_test.rs`): gunships and planes went
  round the spot they were to land on for good; groups went back and forth when a place of theirs
  was behind a structure; units stood against the corners of thin cliffs; formations waited out a
  match on a fight that did no harm, and their members circled their places meanwhile; builders and
  attackers kept orders they could never get in reach of; a transport and those waiting to board it
  each waited for the other; the AI's submarines were told to shell the shore from under the water.
