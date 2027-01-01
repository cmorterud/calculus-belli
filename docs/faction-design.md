# How each faction looks and fires

One idea runs through everything a faction builds and everything it shoots. It is a shape before it
is a color, so that it still reads zoomed out, in fog, on any ground, and to a player who does not
tell the colors apart. Everything here is drawing and sound only: no unit's numbers follow from it.

| | Garrison Corps | Survey Directorate | Breakers' Union |
| --- | --- | --- | --- |
| **The idea** | **The block**: one hard, heavy thing | **The ring**: sealed, round, level, floating | **The pair**: two halves about a lit slot |
| In a word | Blunt | Clean | Split |
| Outline from above | Flat plates and square corners | Circles, eggs and domes | Two prongs, a gap, points raked forward |
| Body | Pale steel on top, dark gunmetal down the sides, seams and bolts | White ceramic, no seams, gold foil, black glass | Pale titanium on top, dark plum down the sides, gunmetal trusses |
| Second color, on hatches, vents and insets | Copper | Gold | Plum |
| Light | Little: lamps and vents | Survey-white halo over each unit | Pink drive cores and charged rails |
| Color of its fire | Orange | Blue-white | Pink |
| What its fire leaves | Thick black smoke, thrown earth | A thin pale mist | Sparks and a thin haze |

The top of a hull is most of what the camera sees, so it is pale and the sides dark: a unit stands off
the ground from far away. A second color is always darker than any player's, so that it never says
whose a unit is (`liveries_are_darker_than_every_players_color`). They are in `shaders.wgsl`.

## Its units

| Part | Garrison Corps | Survey Directorate | Breakers' Union |
| --- | --- | --- | --- |
| Vehicles | A slab on tracks | A pebble over hidden tracks, gliding, one band of team color round its waist | Two halves closed on one plated bow with a lit seam, open trusses astern; never two prongs in front, which look like pincers |
| Turrets and guns | Plated gun house, one square tube | Dome, one round tube ringed with collars | Open cradle, two rails with the charge lit between |
| Missile defense | An armored block on a column | An egg on a column, held in a level ring | Two blades on a column, leaning in on a lit core |
| Radar and arrays | A flat panel | An oval of black glass in a ring | A panel split in two |
| Commander and field rig | Two legs: a keep, a crane | Three legs, under a flat ring or an upright hoop | Four legs: a crab, stilts |
| Ships | Sharp bow, square decks | One sealed hull, round at bow and stern (outriggers on the T4 alone) | One hull with its bow split |
| Aircraft | Straight or swept wings, one plated body, never two booms | Smooth delta, or an egg in a ring; the Strategic Bomber is a round-bodied jet that carries a halo, and the T4 Ecliptic a black scythe about a black sun in a ring of light | Twin booms, wings swept forward |
| Structures | Square, buttressed, bolted down | Round, in tiers, under rings and domes | Two halves leaning in on a lit core |
| T2 artillery | A square barrel between two slabs of sloped armor, on a bastion | One egg laid along its collared barrel, over a level ring | Two rails between two tall cheeks |
| Point defenses | T1 one square tube on a ring; T2 a square bastion, two thick tubes; T3 a keep with four corner towers, four barrels two over two | T1 a small dome; T2 a drum and a dome nearly as wide as its plot, two collared tubes; T3 a tower in tiers under a halo, one great gun through three hoops | T1 a pair of rails in a split ring; T2 two deep crescents, a pair a side; T3 a tower split on a lit core, two pairs of rails, one over the other |
| T4 artillery | The Bombard: a keep between four furnaces, one square barrel as thick as a house | The Isochrone: a black glass eye on terraces, under a halo, its barrel run through five great rings | The Riveter: two halves of a foundry, two rails clamped into one down to the muzzle |
| Going up | Scaffolding | Rises whole through a ring of light | Scaffolding |

## Its weapons

| | Garrison Corps: one blow | Survey Directorate: rings | Breakers' Union: pairs |
| --- | --- | --- | --- |
| Gun's round | One orange streak, a comet with a long tail | A pearl of light in a level ring, its tail short | Two needles side by side, a comet each |
| Artillery, bombs, flak shells | One dark slug, its base alight | A glowing pearl in a ring, small rings behind | Two slugs side by side, two wakes of light |
| Missiles | A finned dart on a rope of smoke | A smooth pod with a ring for a tail, a string of rings behind | Two darts braced together, two exhausts, two lines |
| Torpedo's bubbles | One close line | Wide rings, far apart | Two lines |
| Laser | One thick bar, aglow | A thread through a row of rings, aglow | Two thin bars, aglow |
| At the muzzle | A burst of flame and gunsmoke | A thin lance and a ring opening | A lance and an arc off each rail |
| A blast | Fire rolling up taller than it is wide, embers, black smoke, earth | One smooth ball of light, a ring running out to the edge of the damage | A cut: one line of white light slashed across the damage, shards flying out along it, no ball of fire |
| Flak | A black puff | Two crossed rings | A star of shards about one long cut |
| A nuclear blast | One mushroom cloud | One cloud, ringed up its column | One mushroom cloud, its cap pink |
| A unit blowing up | As its blasts, burning pieces trailing smoke, and a column of black smoke that stands over it | As its blasts | As its blasts |

The Breakers' Union also fires more, smaller shots than the Garrison Corps does from the same unit: its
Cruiser has flak guns where the others' has missiles, its Battleship fires four small shells for each
great one, and its Attack Bomber drops a stick of four bombs for one (`own` in `data/units.toml`; the
balance of it is in `docs/how-balance-works.md`). Its Gunship hovers closer in and hits harder,
and its Frigate has a quick twin gun that scatters.

Its two T4 land units are opposites, and look it. The Courser hovers low and wide and rolls out bursting
shells from four guns; the Cleaver stands tall on two legs, a rail gun for each arm, and lands two great
blows every three seconds. A direct shot that does more than 600 damage, as the Cleaver's do, is drawn
bigger the more it does, goes off with a blast, strikes with a fire of its own, and is heard as an
installation's (`great_shot` in `src/render/instances.rs`). That holds for any faction's.

The Garrison Corps' T4 bot is the same idea on its feet: the Drophammer is one block of a body with one
colossal gun over its shoulder, a slab of armor on the other arm, and one blow every three seconds.

The three point defenses share a one-cell plot, so their size says which is which: a T2's model takes up
about four times the room of a T1's, and a T3's is bigger again (`bigger_point_defenses_are_far_bulkier`).
The Heavy Point Defense's shots are light and quick, but it is the greatest direct gun a base has, and it
should be plain that one is firing (the design owner, 2026-12-31): it fires a volley nothing else does, four bolts from the
Garrison's barrels, a great pearl trailing three rings, or a pair over a pair of needles, whose light
hangs along the way they flew for half a second (`has_great_gun`, `Afterglow`). That light is in the
color of the faction's fire, not the team's, so it is not a laser.

At sea, two have a T4 ship. The Garrison Corps' Dreadnought fires eight heavy shells as one blow; the
Survey Directorate's Meridian dives, and comes up to fire two lasers. The Breakers' Union has none.

The Survey Directorate's Medium and Heavy Tanks fire lasers where the others' fire shells: thinner and
softer than a ship's, from an emitter ringed with lit coils that never kicks. Its Plumb, in the place of the
others' Fighter-Bomber, dives to put one bomb on one target.
Its Attack Submarine fires one heavy torpedo at a time, from further off.

## Its sounds

The same idea, heard: a blow, a note with more after it, or two just apart.

| | Garrison Corps: one blow | Survey Directorate: rings | Breakers' Union: pairs |
| --- | --- | --- | --- |
| Gun | A thump and a puff of powder | A snap and a falling chirp | A dry crack and a rising zip |
| Missile leaving | A whoosh over a rumble | Two notes gliding up, beating as its rings go by | Two motors catching, one after the other, rough |
| Artillery installation | A hard report, a boom, its echo rolling back | One deep, round note, and four more after it, evenly spaced | Two cracks, two thuds, the rails humming down |
| Laser | A soft, falling "fsss" | An airy, falling note in quick beads | Two dry zaps |
| A blast | A dropping thump and a dull burst | A round thump and a note sliding down as its ring spreads | One crack and a tear, then shards ticking down |
| A unit blowing up | A crunching boom | As its blast, with a second ring, its field running down | As its blast, its hull rattling apart |
| A commander blowing up | A roar that darkens | A smoother roar, and four deep rings | One great tear, and shards for two seconds |
| A nuclear blast | A roar that swells open | Six slow swells, climbing | A roar that beats like their drives |

A great explosion keeps the same thump and rumble whoever's it is, and every sound is about as loud and
as long as the others' of its kind, so that no side's fire is easier to hear. Torpedoes, shields, the
launch warning and the interface sound the same for everyone. The guns and the Garrison's are in
`src/audio/voices.rs`, the other two factions' in `src/audio/arms.rs`.

## What does not change

Three things do not change with the faction:

- **A laser's bar is in its team's color**, and a shield is its side's: what they say is whose.
- **A blast is as wide as the damage it does**, whoever's it is.
- **A nuclear missile's body is marked yellow** and is drawn as large, whoever's it is.

The Breakers' pair is what flies and what fires it. Where the pair lands it strikes as one: a blast in
two halves read as two pink bubbles, which said nothing (the design owner, 2026-12-28).

## Adding to it

A new unit, or a new kind of weapon, needs an answer in each column it can appear in. Ask of a
Garrison one "is it one solid thing?", of a Directorate one "where is its ring?" and of a Breakers' one
"what are its two halves?". If two factions' would look the same in one color, it is not done.

- No model of one faction is another's repainted: a part all three carry, such as a missile defense, says what
  it does by where it stands and how large it is, and whose it is by its shape.
- Rings lie level (`LEVEL` in `src/render/instances.rs`), as halos do. From the camera overhead a ring
  facing the way its shot flies is only a line.
- What a shot is in flight is in `build_projectile_instances` (`src/render/instances.rs`), by
  `Gunnery`; its muzzle, wake, blast and colors (`Burn`) are in `src/render/effects.rs`; its shapes are
  in `src/render/meshes/scenery.rs`. Models are in `src/render/meshes/`, a folder a faction.
- A shot knows its faction from the simulation (`ProjectileView::faction`), so one from a gun out of
  sight still looks its own.
- Tests hold it: `every_unit_has_a_model_of_its_own` and those after it for models,
  `every_kind_of_shot_is_its_factions_own` and `each_factions_laser_is_its_own` for fire, and
  `every_factions_fire_sounds_its_own_and_as_loud_as_the_others` for sound.
- Look at it: `cargo run --release --example effect_sheet` draws every weapon's shot and blast for the
  three side by side, and the polish views `army_close`, `directorate_fight`, `breakers_fight` and
  `faction_fire` show them in a fight.

- Listen to it: `cargo run --release --example sound_preview -- <folder>` writes each kind of fire as the
  three make it, one after the other (`41-` to `47-`).

![Every weapon in flight and landing: the Garrison Corps, the Survey Directorate and the Breakers' Union, left to right](media/faction_fire.jpg)
