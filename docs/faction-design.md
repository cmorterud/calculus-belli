# How each faction looks and fires

One idea runs through everything a faction builds and everything it shoots. It is a shape before it
is a color, so that it still reads zoomed out, in fog, on any ground, and to a player who does not
tell the colors apart. Everything here is drawing only: no unit's numbers follow from it.

| | Garrison Corps | Survey Directorate | Breakers' Union |
| --- | --- | --- | --- |
| **The idea** | **The block**: one hard, heavy thing | **The ring**: sealed, round, level, floating | **The pair**: two halves about a lit slot |
| In a word | Blunt | Clean | Split |
| Outline from above | Flat plates and square corners | Circles, eggs and domes | Two prongs, a gap, points raked forward |
| Body | Dark gunmetal, seams and bolts | White ceramic, no seams, gold foil, black glass | Bare titanium, gunmetal trusses |
| Light | Little: lamps and vents | Survey-white halo over each unit | Pink drive cores and charged rails |
| Color of its fire | Orange | Blue-white | Pink |
| What its fire leaves | Thick black smoke, thrown earth | A thin pale mist | Sparks and a thin haze |

## Its units

| Part | Garrison Corps | Survey Directorate | Breakers' Union |
| --- | --- | --- | --- |
| Vehicles | A slab on tracks | A pebble over hidden tracks, gliding, one band of team color round its waist | Two raked prongs joined by an open truss |
| Turrets and guns | Plated gun house, one tube | Dome, one ringed tube | Open cradle, two rails with the charge lit between |
| Commander and field rig | Two legs: a keep, a crane | Three legs, under a flat ring or an upright hoop | Four legs: a crab, stilts |
| Ships | Sharp bow, square decks | Round bow and stern, outriggers | One hull with its bow split |
| Aircraft | Straight or swept wings, plated body | Smooth delta or flying disc | Twin booms, wings swept forward |
| Structures | Square, buttressed, bolted down | Round, in tiers, under rings and domes | Two halves leaning in on a lit core |
| Going up | Scaffolding | Rises whole through a ring of light | Scaffolding |

## Its weapons

| | Garrison Corps: one blow | Survey Directorate: rings | Breakers' Union: pairs |
| --- | --- | --- | --- |
| Gun's round | One orange streak | A pearl of light in a level ring | Two needles side by side |
| Artillery, bombs, flak shells | One dark slug, its base alight | A glowing pearl in a ring, small rings behind | Two slugs side by side, two wakes of light |
| Missiles | A finned dart on a rope of smoke | A smooth pod with a ring for a tail, a string of rings behind | Two darts braced together, two exhausts, two lines |
| Torpedo's bubbles | One close line | Wide rings, far apart | Two lines |
| Laser | One thick bar | A thread through a row of rings | Two thin bars |
| At the muzzle | A burst of flame and gunsmoke | A thin lance and a ring opening | A lance and an arc off each rail |
| A blast | Rolling fire, embers, black smoke, earth | One smooth ball of light, a ring running out to the edge of the damage | A cut: one line of white light slashed across the damage, shards flying out along it, no ball of fire |
| Flak | A black puff | Two crossed rings | A star of shards about one long cut |
| A nuclear blast | One mushroom cloud | One cloud, ringed up its column | One pink-lit cloud, standing on a cut across the ground |
| A unit blowing up | As its blasts | As its blasts | As its blasts |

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

- Rings lie level (`LEVEL` in `src/render/instances.rs`), as halos do. From the camera overhead a ring
  facing the way its shot flies is only a line.
- What a shot is in flight is in `build_projectile_instances` (`src/render/instances.rs`), by
  `Gunnery`; its muzzle, wake, blast and colors (`Burn`) are in `src/render/effects.rs`; its shapes are
  in `src/render/meshes/scenery.rs`. Models are in `src/render/meshes/`, a folder a faction.
- A shot knows its faction from the simulation (`ProjectileView::faction`), so one from a gun out of
  sight still looks its own.
- Tests hold it: `every_unit_has_a_model_of_its_own` and those after it for models,
  `every_kind_of_shot_is_its_factions_own` and `each_factions_laser_is_its_own` for fire.
- Look at it: `cargo run --release --example effect_sheet` draws every weapon's shot and blast for the
  three side by side, and the polish views `army_close`, `directorate_fight`, `breakers_fight` and
  `faction_fire` show them in a fight.

![Every weapon in flight and landing: the Garrison Corps, the Survey Directorate and the Breakers' Union, left to right](media/faction_fire.jpg)
