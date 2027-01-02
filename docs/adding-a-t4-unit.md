# Adding a T4 unit

A T4 unit is designed in a few lines and gets every other stat from the model. You choose what it is; the model works out how tough it is, how hard it hits, how far it reaches, how big it is, and so on, by the same rules every other unit follows, carried one tier on. [How balance works](how-balance-works.md) explains those rules.

## 1. Write its entry

Add it to [`data/experimentals.toml`](../data/experimentals.toml):

```toml
[[experimental]]
id = "my_walker"             # its key in the unit data
name = "My Walker"
domain = "land"              # land, navy or air
movement = "land"            # land: land, hover or seabed; navy: naval or submarine
role = "heavy"               # line, heavy or artillery; in the air, bomber
cost = 7200                  # materiel
speed_over_line = 0.5        # its top speed over its domain's T3 line unit's
answer = "t3_strategic_bomber" # the unit that should beat it at equal cost
weapons = [
    { job = "surface", kind = "gun", share = 0.8 },   # gun, laser or artillery
    { job = "air", kind = "gun", share = 0.2 },       # at aircraft: gun or flak
]
factions = ["garrison"]      # who fields it; every faction if left out
```

What you choose, and what each choice does:

| Field | What it sets |
| --- | --- |
| `domain`, `movement` | Who its line is (the Heavy Walker on land, the Battleship at sea), and where it can go. |
| `role` | How its strength splits between health and damage: `heavy` is tougher for its damage than `line`, `artillery` outranges by the artillery multiple. |
| `cost` | Its materiel. Energy and build time follow from it. A bomber's is what a land T4 unit of that materiel costs at T4's prices, split between materiel and energy as the Strategic Bomber's is (aircraft are mostly energy). |
| `speed_over_line` | Its speed. On land its reach grows with it: a faster unit closes faster, so it reaches further. At sea its reach does not depend on speed: its guns reach the Battleship's carried one tier on (about 3,400 for a line role, 14% past the Battleship's 2,990), and its anti-air the Battleship's anti-air the same way. |
| `weapons` | What its damage is for and how it is split. Shares add to 1. |
| `guns`, `blast` (on artillery, or a `gun` at the surface) | How many guns carry it, and how far its shells' blast reaches. Left out, its shells are the T3 artillery's, with as many guns as its strength needs, and so is its blast. Fewer guns fire heavier shells. A wider blast makes it stronger, so the model gives it less damage and health. Rampart has 6 guns and a blast of 50. A gun with a blast is priced for the units each shell catches: the Courser's four burst 30 wide and the Drophammer's one 60, so they crush massed tanks. |
| `reload_seconds` (a `gun` at the surface only) | The seconds between its shots. Left out, it is the T3 line's reload. A longer one makes each shot heavier for the same damage over time: the Cleaver's two guns fire once in 3 s, so a shot kills a big unit and is wasted on a small one. |
| `reach_over_rule` (a `gun` at the surface only) | Its reach over what the rule gives a unit of its speed: 0.8 for the Courser, 1.3 for the Cleaver. Its strength is solved with it, so a longer reach costs damage and health. |
| `volley`, `guns`, `shell_of` (on a ship's gun) | A `volley` is how many shots each of its `guns` fires together before it reloads: Dreadnought has 2 turrets of 4. `shell_of` names the ship whose shell a gun fires, with its blast, spread and high arc; all the guns' volleys together do what that ship's broadside does, and it reloads as fast as its strength needs. |
| `answer` | The unit you intend to beat it. The model checks that it does. |
| `factions` | Which factions field it, by their keys in `data/factions.toml`. Leave it out and every faction does. |
| A bomber (`domain = "air"`, `role = "bomber"`, one weapon `{ job = "surface", kind = "bomb", share = 1.0 }`) | The Strategic Bomber carried a tier on: its speed is `speed_over_line` times the bomber's, its size grows with the square root of its cost, and it flies, sees and builds as the bomber does. Its strength is the least with which its cost breaks the T3 position with a T3 SAM beside each point defense within the siege time, flying through their fire. Its bombs are the bomber's, as many as its strength needs, dropped one a tick in a stick from where the first lands on its target. Ecliptic carries 5. |
| `length` | How long its model is. In the air it only sets how wide the ground it is raised on is (Ecliptic: 210), and its radius is the rule's, below. On land and at sea its radius is half that, as the Battleship's is, so it moves, blocks and is hit as large as it is drawn: Dreadnought is 226 long, Meridian 210, Rampart 160, Courser, Cleaver and Drophammer 180, Isobath 156. On land keep it to 180 or less: a wider unit cannot cross Sunken Road or Lantern Atoll. Leave it out and its radius is the rule's, below. |
| `strength_over_rule` | Its strength over the one the model solves, in health and damage alike. Left out, it is 1. It is for a unit that whole matches show does less for its cost than its test fight says, or more: the Drophammer's is 1.75, because its shell strikes seven walkers in that fight and two in a match, Rampart's is 2, and the Isobath's is 0.9. See [Check it](#4-check-it). |
| `setup_seconds` (artillery only) | The seconds it must stand still setting up before its guns fire. Its siege counts them, and its strength gains sqrt(1 / (1 - setup / time to kill)) for the share of each fight it holds its fire: Rampart's 5 s adds 12.8%. |

## 2. Run the model

From the repository:

```
cargo run --release -- --balance-derive experimental my_walker
```

It prints a card, every stat with the rule behind it, and writes the unit into `data/units.toml` between `# experimental begin: my_walker` and `# experimental end: my_walker`. Run it again after any change to the entry or to the targets; it replaces the block.

Its strength is solved, not chosen: it is as strong as it needs to be to beat an equal cost of its domain's T3 line unit keeping 40% of its own materiel (the bottom of `[counters] winner_survivors`). The card says how it does against its answer. If the answer does not win, the card warns you: pick another answer or change the design.

A siege T4 unit (`role = "artillery"`) is solved differently, because artillery is for breaking defended positions, not winning field fights: it is as strong as it needs to be for its cost to break the T3 position (three Heavy Point Defenses under a Heavy Shield, shields kept up) as fast as an equal cost of artillery must, within `[siege] seconds_max` at T3 (120 s) scaled by the position's cost over its own. It outranges that position, so it loses nothing doing it; give it an answer that catches it in the open, such as `t3_heavy_gunship`. That siege asks little of a gun nothing there can reach, so on its own it can leave the unit weaker for its cost than the T3 artillery: Rampart's `strength_over_rule` makes up for it.

## 3. Let engineers build it

A T4 unit is too large for any factory, so engineers raise it where it will stand, and a ship on the water it will sail (the hovering T3 engineers reach it there). A submarine whose guns are not torpedoes or missiles, as the Meridian, comes out on the surface, where they fire, and dives only on order. The block the model writes says `field_built = true`; add the unit's id to the `builds` list of each builder that should raise it (Rampart, Drophammer, Courser, Cleaver and Isobath are on `command_rig` and `t3_engineer`). Only T3 builders and the commander can start one. It shows on the builder bar under **T** (T4 units).

While it is being raised it is a site: it cannot move or fire, it blocks the ground under it like a structure (a square as wide as the unit), and it can be shot. It can only be raised where it can drive off once finished: not in a clearing among cliffs or water that is too narrow for it to leave (`Terrain::has_way_off_site`). Once finished, the ground is freed and it takes orders like any unit.

## 4. Check it

`tests/experimentals_test.rs` fails if a block in `data/units.toml` is not what the model works out today, so a T4 unit can never drift from its entry.

Then see what it does in whole matches, where armies are spread out, mixed and under aircraft as no test fight is:

```
cargo run --release -p sim-balance --example roster_trial -- --difficulties hard,hard --t4 --seeds 1-2 > trial.tsv
python3 scripts/t4_record.py trial.tsv --killers
```

It prints, for each T4 unit, the mass its hits took for each mass spent on it. A Heavy Walker takes about its own, and the T4 land units 0.5 to 1.6. `--spec my_walker.strength_over_rule=1.5` plays the same matches with an entry changed, and nothing written. A few matches say little: on GitHub, 192 to 288 of them place a unit within about 0.15 to 0.2.

## What the model does for it

- **Spread fire.** Its guns fire at the T3 line's reload from as many turrets as keep every shot to a Medium Tank's health, and each turret picks a target its others are not already shooting. A swarm of cheap units does not waste its fire.
- **Siege guns.** Artillery fires the Mobile Heavy Artillery's shell, reload, blast, spread and least range (a quarter of its reach) from as many turrets as its damage needs, so it hits structures hard and cannot hit what gets close.
- **Flak.** Anti-air can be `flak` instead of `gun`: it reaches as far as gun anti-air would, and bursts and spreads as the Mobile Flak's shells do (80 wide), so it thins a massed air attack. On a 9,000-materiel test ship at sea, torpedo bombers at equal cost still won with flak, keeping 0.73 against 0.97 with gun anti-air.
- **Size.** Its radius is the ground an equal cost of its T3 line units would stand on, or half its `length` if it has one. Units wider than the battleship path around gaps too narrow for them.
- **Veterancy.** It ranks up and regenerates at the T4 rates.

## Limits for now

- In the air, only bombers, with bombs alone.
- Weapons are guns, lasers, artillery and anti-air flak; missiles, ground blasts and shields come later.
- The simulation holds numbers up to 524,287, so a very tough T4 unit tops out around 12,000 materiel.
- Every weapon needs a barrel to be seen firing. Give each a turret or a muzzle of its own; `every_weapon_has_a_muzzle_drawn` fails for one left out.
- Until it has a model of its own, it is drawn as a placeholder (a walker's body on heavy legs on land, a battleship's hull at sea, glowing red) at its own size, with its kind's map icon under four red tech bars. Rampart, Drophammer, Courser, Cleaver, Isobath, Dreadnought, Meridian and Ecliptic have their own (a function each in `src/render/meshes/`, by faction and kind, and a line in `build_shape`; their looks in `src/render/instances.rs`). Its button shows a portrait of what it is drawn as: run `cargo run --release --example portrait_sheet` (and again with `-- --faction directorate` and `-- --faction breakers`) after adding one, as for any change to a look.

## T4 artillery

The Bombard, the Isochrone and the Riveter are structures, not units raised in the field, and do not come from this model, which prices a T4 unit against armies. Each is a block in `data/units.toml` whose numbers answer to `[game_enders]` in `data/balance_targets.toml`: its cost, its reach, the power it needs, and how long it takes to clear a shielded T3 base alone. `crates/sim-balance/tests/game_enders_test.rs` checks them.
