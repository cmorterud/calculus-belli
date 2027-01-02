# Calculus Belli: the design document

This document explains how the whole game works, in plain English, for people. It covers every mechanic and every algorithm at a level from which you could build the game again without reading its source: the simulation, the economy, movement, combat, the units and factions, the maps, the AI, the campaign, the interface, drawing, sound, online play, saved matches and testing.

## Contents

- [1. The game in two minutes](#1-the-game-in-two-minutes)
- [2. About this document](#2-about-this-document)

**[Part I. Foundations](#part-i-foundations)**

- [3. How the program is put together](#3-how-the-program-is-put-together)
- [4. Numbers and randomness](#4-numbers-and-randomness)
- [5. The world](#5-the-world)
- [6. The tick](#6-the-tick)

**[Part II. Economy and construction](#part-ii-economy-and-construction)**

- [7. Materiel and energy](#7-materiel-and-energy)
- [8. Building](#8-building)
- [9. Adjacency](#9-adjacency)
- [10. Factories](#10-factories)
- [11. The commander, field rigs and enhancements](#11-the-commander-field-rigs-and-enhancements)
- [12. Reclaim, wrecks and capture](#12-reclaim-wrecks-and-capture)

**[Part III. Movement](#part-iii-movement)**

- [13. Finding a way: flow fields](#13-finding-a-way-flow-fields)
- [14. Moving on the ground and the water](#14-moving-on-the-ground-and-the-water)
- [15. Aircraft](#15-aircraft)
- [16. On and under the water](#16-on-and-under-the-water)

**[Part IV. Combat](#part-iv-combat)**

- [17. Choosing, aiming and firing](#17-choosing-aiming-and-firing)
- [18. Projectiles and damage](#18-projectiles-and-damage)
- [19. Shields](#19-shields)
- [20. Missiles](#20-missiles)
- [21. Special weapons and abilities](#21-special-weapons-and-abilities)
- [22. Sight and sensors](#22-sight-and-sensors)
- [23. How a match ends](#23-how-a-match-ends)

**[Part V. Content](#part-v-content)**

- [24. The roster](#24-the-roster)
- [25. Factions](#25-factions)
- [26. Maps](#26-maps)

**[Part VI. The AI, the campaign and balance](#part-vi-the-ai-the-campaign-and-balance)**

- [27. The AI player](#27-the-ai-player)
- [28. Strategies](#28-strategies)
- [29. Campaign, tutorial and staged battles](#29-campaign-tutorial-and-staged-battles)
- [30. The balance model](#30-the-balance-model)

**[Part VII. The game around the simulation](#part-vii-the-game-around-the-simulation)**

- [31. Running and showing a match](#31-running-and-showing-a-match)
- [32. The camera](#32-the-camera)
- [33. Selecting and giving orders](#33-selecting-and-giving-orders)
- [34. What the player is told](#34-what-the-player-is-told)
- [35. Drawing](#35-drawing)
- [36. Sound and music](#36-sound-and-music)

**[Part VIII. Online, storage and testing](#part-viii-online-storage-and-testing)**

- [37. Online play](#37-online-play)
- [38. Replays and saved matches](#38-replays-and-saved-matches)
- [39. The website and its server](#39-the-website-and-its-server)
- [40. Testing](#40-testing)

**[Appendices](#appendices)**

- [Appendix A: Unit tables](#appendix-a-unit-tables)
- [Appendix B: Constants](#appendix-b-constants)
- [Appendix C: Glossary](#appendix-c-glossary)

## 1. The game in two minutes

Calculus Belli is a real-time strategy game for one to twelve players, played on a computer or in a browser. Two sides, Blue and Red, each of one to six players, fight on a map of land and sea that may be 5 to 20 kilometers across.

Each player starts with one unit, the **commander**: a walking machine that can build, and fight, and must not die. **When your commander is destroyed you are out, and everything you own goes with it.** The last side with a commander wins.

The commander puts up the first structures. *Extractors* on deposits bring in **materiel**, *generators* make **energy**, and *factories* turn both into units. Costs are paid bit by bit as things are built, so an economy is a pair of flows to keep in balance, not a purse to fill. Engineers from the factories build more, and can help with anything else that is being built.

Armies fight on land, on and under the sea, and in the air, all on one map and at one time. Shots are real objects that fly, miss, hit hills, and hit friends. You see only what your units see, and radar shows the rest as dots. Everything destroyed leaves a wreck worth reclaiming, so a failed attack feeds the defender.

Three tiers of technology lie above one another, and a fourth of single giant units. A higher tier is stronger for its size, and only a little stronger for its cost, so the choice between more now and better later is always open. Late in a match come long-range artillery, shields, and strategic missiles that only an interceptor can stop.

A usual match lasts about 30 minutes.

**What the design is for.** Five ideas settle most questions about what the game should do:

1. **Scale.** Hundreds or thousands of units, and one camera that goes from a single tank to the whole war. Nothing should need looking after one unit at a time.
2. **Simulated, not scripted.** Outcomes come from motion, range and numbers, never from a roll of dice or a hidden bonus.
3. **Weapons never sit idle.** A unit fires at anything it can hit while it follows its orders.
4. **Every number has a reason.** Stats come from a small model and a few stated targets ([§30](#30-the-balance-model)).
5. **Exactly repeatable.** The same orders give the same match on every computer. Online play, replays and testing all stand on this ([§3](#3-how-the-program-is-put-together)).

### 1.1 How a match goes

| Time | What usually happens |
| --- | --- |
| 0 to 2 minutes | A land factory, generators, and extractors on the nearest deposits. The first engineers set out |
| 2 to 8 | Expansion to further deposits. Raids and small fights over them with T1 units |
| 7 to 10 | The first T2 factory: stronger tanks, shields, flak, gunships, destroyers |
| 16 to 22 | T3: heavy units, strategic bombers, battleships, big reactors |
| 28 to 38 | The first T4 unit, strategic missiles, heavy artillery |
| After that | Something breaks through to a commander |

## 2. About this document

### 2.1 How to read it

- **Parts I to IV** are the rules of the simulation. They must be followed closely to get the same game.
- **Part V** is the content: units, factions and maps.
- **Part VI** is the AI, the campaign, and the model behind the numbers.
- **Part VII** is everything the player sees and hears. None of it can change a match, so it can be done differently.
- **Part VIII** is online play, storage and testing.
- **The appendices** hold every unit's numbers, the constants, and a glossary.

To build the game from nothing, go in this order: the tick and the fixed-point numbers (Part I); units that move in a straight line, drawn as boxes; the economy and factories (Part II); guns and damage (Part IV); pathfinding (Part III); fog, air and sea; then the AI, which is what makes it possible to test the rest by the thousand matches. Write the checksum and the replay test on the first day. Determinism is easy to keep and very hard to add.

### 2.2 Conventions

- **Distances** are in *units*, about a meter each. **Time** is in seconds or in *ticks*, ten to a second.
- **T1 to T4** are tiers. **Cost** alone means materiel.
- Numbers in the text are today's, and some are rounded. The exact ones are in the appendices.
- Code blocks are pseudocode: they show the method, not the source.
- "You" is the reader or the player. "The player" may also be an AI.

### 2.3 Keeping it up to date

The code and the files in `data/` are the truth. Where this document differs from them, it is wrong and should be corrected.

- **A change to a rule** changes its section here, in the same pull request.
- **A change to a number** in the unit data, or to one of the constants listed, needs only this, which rewrites Appendix A and B:

  ```bash
  python3 scripts/design_tables.py
  ```

  Numbers quoted in the text have to be changed by hand. Search for the old one.

- **What is planned** does not belong here. This document says what the game does now.

Other documents go deeper into one subject each, and are linked where they apply. `GAME_SPECIFICATION.md` and `SPECIFICATION.md` are the original requirements, with the reasons for many decisions. They are written for whoever builds the game, and in places the game has since moved on.

# Part I. Foundations

## 3. How the program is put together

The program is three layers, and the boundary between the first and the rest is the most important line in the design.

| Layer | What it does | What it may not do |
| --- | --- | --- |
| **Simulation** | Holds the whole state of a match and moves it forward one tick at a time. Includes the AI players, the campaign script and replays. | Draw, play sound, read a clock, use floating-point numbers, or depend on how fast the computer is. |
| **Driver** | Owns the simulation, runs it ten times a second on a thread of its own, feeds it commands, and hands out a *snapshot* after each tick. | Change the simulation in any way other than by commands. |
| **Presentation** | Draws snapshots, plays sound, reads the mouse and keyboard, and turns what the player does into commands. | Change anything in the simulation directly. |

Everything a player or an AI can do is a **command**: a small piece of data such as "these units move to this point" or "this factory adds three tanks to its queue". The simulation is a function:

```
next_state = advance_tick(state, commands)
```

Given the same starting state and the same commands on the same ticks, every copy of the simulation, on any computer, reaches exactly the same state. Five features follow from that one property, almost for free:

- **Online play** sends only commands. Every player's computer runs the whole match ([§37](#37-online-play)).
- **Replays** are the match's settings and its list of commands ([§38](#38-replays-and-saved-matches)).
- **The AI** is just another source of commands.
- **Balance tests** play thousands of matches with no window open and get the same answer each time ([§30](#30-the-balance-model)).
- **Bugs reproduce.** A replay of a broken match breaks the same way every time.

### 3.1 What determinism demands

1. **No floating-point numbers in the simulation.** All quantities are fixed-point ([§4](#4-numbers-and-randomness)).
2. **No unordered collections.** Hash maps and hash sets are banned, because their order differs from run to run. Use sorted maps, or vectors kept sorted.
3. **No clocks.** Any limit on work is a count ("build at most 8 flow fields a tick"), never a time.
4. **One source of randomness**, seeded at the start of the match.
5. **A stable order of everything.** Every unit, shell and wreck gets a number, its *id*, from one counter that only goes up, and numbers are never reused. Lists are kept sorted by id, and every loop whose order could matter walks such a list. Every tie is broken by a rule, and the last rule is always "the lowest id".
6. **The same state can be compared.** A 64-bit checksum ([§4.4](#44-the-checksum)) covers every value that can change a later tick.

### 3.2 Mirror fairness

Most maps are symmetric: turn the map half way round and one side's start lies on the other's. Two identical AIs should then play a perfect mirror of each other, and a match between them should be a draw. Any difference is a hidden advantage for one side, so the design treats it as a bug. These are the traps, and the rules that avoid them:

| Trap | Rule |
| --- | --- |
| Fixed-point multiplication rounds down, so a unit heading west moves a hair further than its twin heading east. | Scale directions with a multiplication that rounds **toward zero**. |
| "Ties go to the first neighbor" favors one corner of the map. | In pathfinding, ties go to the cell nearer the **center of the map**, and then to the one that is counterclockwise about it. A half turn leaves both rules unchanged. |
| A point exactly on the line between two cells belongs to the cell on its right. | For movement, a point within a few raw bits of a line belongs to the cell nearer the map's center. |
| The mean of several positions rounds toward the corner. | Work out means as offsets from a point that is itself mirrored, such as the group's goal. |
| Work spread over ticks by id gives the lower-numbered side an earlier turn. | Spread work by a unit's **phase**: how many units *its player* had before it. Twins have the same phase. |
| Shells scattered from one random stream go to whichever side fired first. | Each side has its own scatter stream with the same seed, and one side's offsets are turned half way round. |

## 4. Numbers and randomness

### 4.1 Fixed-point numbers

| Type | Layout | Used for |
| --- | --- | --- |
| `Fp` | 32 bits, signed: 20 for the whole part and 12 for the fraction. Steps of 1/4096, up to about ±524,288. | Positions, speeds, health, damage |
| `FpWide` | 64 bits, signed: 40 and 24. The exact product of two `Fp`. | Squared distances and dot products. Also materiel, energy and progress from 0 to 1, which can be larger than `Fp` holds |

A squared distance overflows `Fp` beyond about 724, so **every** square and dot product uses the wide type. The square root of a wide number is an integer square root of its raw bits, which comes out as the raw bits of an `Fp`. Distances are usually compared squared, without a root.

Sines and cosines come from a short Taylor series in wide fixed-point, good for angles from 0 to 90 degrees. Most of the simulation avoids angles: a facing is a unit vector, turning is a rotation by a small fixed angle, and "within 6 degrees" is a comparison of a dot product with a constant.

### 4.2 Units of measure

| Quantity | Unit |
| --- | --- |
| Distance | One **unit** is about one meter. |
| Time | One **tick** is 0.1 seconds. There are 10 ticks in a second. |
| Speed | Units a tick inside the simulation. This document says "a second" or "a tick" each time. |
| Map size | In units. A "10 km map" is 10,240 units across; the largest allowed is 81,920. |
| Gravity | 401/4096, about 0.098 units a tick², which is 9.8 m/s². |

### 4.3 Random numbers

The generator is SplitMix64: a 64-bit counter that goes up by a constant, whose value is then mixed.

```
state += 0x9E3779B97F4A7C15
z = state
z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9
z = (z ^ (z >> 27)) * 0x94D049BB133111EB
return z ^ (z >> 31)
```

`below(n)` is the top 32 bits times `n`, shifted down by 32. The world has one general stream and one **scatter stream for each side**, which decides where inaccurate shots land. Very little else in the rules is random: where a match is decided, it is decided by orders.

### 4.4 The checksum

`compute_checksum` runs a 64-bit xxHash over every value that can affect a later tick, in a fixed order, as little-endian bytes: the tick, the id counter, the random streams, the terrain's own hash, the unit data's hash, each economy, every unit with all its components, every shell, wreck, storm and formation, each side's fog of war, and the state of pathfinding, including which flow fields exist, since a unit waits for one that does not. It leaves out what is worked out again from hashed state, such as the spatial grid, and what is only for drawing.

A new field that can affect play must go into the checksum, and a test changes each field and checks that the checksum changes.

## 5. The world

### 5.1 Terrain

The map is a square of **cells**, each 20 units across. The side must be a whole number of **sectors**, which are 64 × 64 cells (1,280 units).

- **Heights** are stored at the corners of cells, in sixteenths of a unit. The height at any point is the bilinear blend of its cell's four corners, computed with one rounding so that mirrored points stand at exactly the same height.
- **Water** has one level for the whole map. A map with no sea puts it far below the ground. The open sea's floor lies 50 units below the water everywhere.
- **Cost grids** say where each kind of unit can go: 1 for an open cell and 255 for a closed one. There are three:

| Grid | Open where | Used by |
| --- | --- | --- |
| Land | The map says the slope can be walked and the ground is not too deep under water | Land units |
| Naval | The *highest* corner of the cell is at least 10 units under water | Ships, submarines |
| Amphibious | The land grid is open, or any corner is under water | Hovercraft, and walkers that cross the sea floor |

Aircraft ignore all three. A structure closes its cells in every grid, and when it is gone they return to what the bare map had.

### 5.2 Movement classes

| Class | Moves on | Height it stands at |
| --- | --- | --- |
| Land | Land | The ground |
| Hover | Land and the water's surface | The ground, or the water where that is higher |
| Seabed | Land and the sea floor | The ground, under water or not |
| Naval | Deep water | The water |
| Submarine | Deep water | Just under the water (its radius deep), or on it when surfaced |
| Air | Anywhere | Its own flying height above the ground or the water |

Commanders, field rigs and the T4 Isobath are *seabed* units. Engineers of all three tiers and the Assault Hovercraft are *hover* units. Water does not stop any of them. The Combat Engineer is a *land* unit.

### 5.3 What is in a match

- **Two teams**, Blue and Red. A team shares sight and wins or loses together.
- **Players**, each on one team, from one to six a side. A player has one commander, one economy, one faction, and owns units. In a one-on-one match, a player and a team are the same thing.
- **Units**. Everything a player owns is a unit, structures included. A structure is a unit that does not move and has a footprint on the cell grid.
- **Projectiles**: shells, bombs, torpedoes, missiles and beams in flight.
- **Wrecks**: debris, and also the map's trees and rocks. Builders can reclaim all three.
- **Deposits and vents**: the spots on the map where materiel extractors and geothermal plants may stand.

A unit's state is a set of **components** attached to its id. Every unit has a position, velocity, stats (top speed, radius, team, owner, movement class, sight), health, a weapon and an order. Others are added as the unit needs them: a hull that turns, a turret, extra weapons, a builder, a factory queue, a shield, a flight model, a cloak, a veteran rank, and so on.

A unit's shape, for every rule, is a **circle** of its radius (a sphere for shells). Its model is drawn to match.

### 5.4 The spatial grid

Almost every rule asks "what is near this point?". The answer comes from a sparse grid with 8-unit cells, rebuilt from nothing twice a tick.

- There are eight lists, one for each side and each **layer**: units on the ground or the water, structures, aircraft in flight, and submerged units. Layers let a query skip what it cannot affect: a shell never looks at aircraft in flight, and a crowd of tanks pushing past each other never looks at factories.
- Each list is sorted by row, then column, then id, with an index of where each row starts. A query binary-searches each row it covers.
- Entries carry position, radius, velocity and a few flags, so a query reads nothing else.
- A query wider than 512 units reads the whole list instead of walking rows.
- Results come in a fixed order, and they are the positions *before* this tick's moves, so it does not matter which unit moves first.

## 6. The tick

Each tick runs these steps in this order. Two players' commands within one tick are applied in the order of the list, which is the same everywhere.

```
advance_tick(commands):
    1  apply commands; start the next queued order of each idle unit
    2  rebuild the spatial grid
    3  move everything: formations, ground and sea units, then aircraft
    4  transports: board, carry, set down
    5  rebuild the spatial grid
    6  sight, radar, sonar; what each side can see and remembers
    7  weapons: choose targets, aim, fire
    8  projectiles: move, hit, burst; missile and torpedo defenses
    9  settle the commanders' Discharge shots that landed
    10 economy and construction: income, upkeep, building, repair, reclaim
    11 clean up: apply damage, blasts, deaths, wrecks, promotions; check for the end
    tick += 1
```

Hits and blasts are collected through the tick and applied together at the end. Two units that destroy each other on the same tick both die, whichever comes first in the list.

### 6.1 Commands and orders

A **command** comes from a player. It is cleaned before use: places off the map are moved onto it, duplicate units are dropped, and a command that names something that does not exist is ignored. Online, a command is whatever another computer sent, so nothing in it is trusted.

An **order** is what one unit is doing now. There are few kinds:

| Order | The unit |
| --- | --- |
| Idle | Stands, and fires at anything in reach |
| Move | Goes to its goal and does not stop, firing at anything in reach on the way |
| Attack-move | Goes to its goal, but stops to fight what comes in reach, and chases what leaves it |
| Attack | Closes on one enemy until it is in reach, and prefers it over every other target |
| Refit | (Aircraft, queued only) goes to an airfield to refuel and be repaired |

Some things a unit does sit beside its order: a patrol route, a spot of ground to shell, a builder's list of tasks, a transport's cargo, a trip to an airfield, or a boarding.

Units other than builders hold queued orders in a list. Builders hold theirs as tasks, with walks among them. A new, unqueued order clears everything: the queue, the patrol, the tasks, the forced target, an upgrade or enhancement under way (and what was spent on it), a boarding, and a trip to an airfield.

The commands are: move, attack-move, spread attack-move, formation move (each queued or not, and the first two optionally with a facing), follow, stop, attack, attack ground, patrol, build, assist, repair, finish, reclaim, capture, upgrade, enhance, Discharge, teleport, self-destruct, cloak, surface and dive, load, unload, dock, pause, missile building, factory queue changes, repeat, rally points and ferry. Two more edit orders already given: move a queued order's goal, and move a planned building.

# Part II. Economy and construction

## 7. Materiel and energy

There are two resources. **Materiel** is the scarce one: it comes mainly from fixed spots on the map, so an economy grows by taking ground. **Energy** can be made anywhere by building generators, so it costs space and materiel. In the code, materiel is called `mass`.

Both are *flows*. Nothing is paid for at the start of a job. A job draws its cost evenly over the time it takes, and if the player cannot keep up, everything they are paying for slows down together.

### 7.1 Where they come from

| Source | Gives |
| --- | --- |
| Commander | 1 materiel and 20 energy a second, always |
| Materiel extractor (T1, T2, T3) | Materiel, for a running cost in energy. Stands only on a deposit |
| Power generator (T1, T2, T3), geothermal plant | Energy. A geothermal plant stands only on a vent |
| Materiel fabricator | Turns a lot of energy into a little materiel |
| Reclaim | What is left in wrecks, trees and rocks ([§12](#12-reclaim-wrecks-and-capture)) |

A standard match starts each player with a commander, 650 materiel and 4,000 energy, which is also exactly what the commander can store. Storage structures, and some others, add to the limit. Anything above it is lost.

### 7.2 One tick of an economy

Each player has an economy of their own, team mates included.

```
supply_energy  = stored + income + reclaimed
pay upkeep first, out of supply_energy, in this order:
    shields, then sensors, cloaks and powered guns, then charging teleports
    (each in id order; what cannot be paid for in full switches off)
supply_energy -= upkeep

energy_wanted  = extractors' running cost + what all work would use at full speed
energy_share   = min(1, supply_energy / energy_wanted)

extractors make energy_share of their materiel, and use energy_share of their energy

supply_materiel  = stored + income + reclaimed
materiel_share   = min(1, supply_materiel / what all work would use at full speed)

satisfaction = min(energy_share, materiel_share)      # energy_share counts only if work uses energy
every job advances by satisfaction × its full speed, and pays satisfaction × its full cost
stored = clamp(what is left, 0, storage)
```

Three properties matter.

- **One number slows everything.** A player short of either resource sees every factory and builder slow by the same share. Both resources are spent in step, so nothing is half paid for.
- **Extractors stall with the rest.** They are not paid for first. If they were, a player whose generators were destroyed would spend all their energy on extractors and could never afford new generators.
- **Upkeep does not stall, it switches off.** A shield that cannot be paid for collapses. This makes an energy crash dangerous at once.

The last step of a job is charged only for the part that was left, so a 40-materiel tank costs 40.

## 8. Building

### 8.1 Build power

Every structure and unit has a cost in materiel and energy and a **build time**, which is an amount of work. Every builder and factory has a **build power**, the work it does in a second.

```
progress each tick = total build power on it / (build time × 10)      × satisfaction
cost each tick     = (materiel, energy) × progress
```

So two engineers build twice as fast and spend twice as fast, and the total is the same. A Medium Tank costs 40 materiel, 200 energy and 240 build time; a T1 factory has build power 20, so it takes 12 seconds.

### 8.2 Builders

Builders are the commander, engineers of three tiers, the armed Combat Engineer, and field rigs. Each has a list of structures it may build, a build power and a reach. T1 engineers build T1 structures, and so on. T4 units need a T3 builder.

A builder works through a list of **tasks**:

| Task | What it does |
| --- | --- |
| Build | Goes within reach of the spot, reclaims anything lying on it, starts the site (or joins it, if a friend already has), and works until it is finished |
| Assist | Stays with a target and adds its build power to whatever that is doing: a site, a factory's current item, a silo's missile, an upgrade, an enhancement, or another builder's site |
| Repair | Restores health until it is full |
| Finish | Helps complete the one thing the target is doing now, then stops |
| Reclaim | Takes the resources out of a wreck, tree or rock, or out of one of its player's own units or structures ([§12.2](#122-reclaiming)) |
| Capture | Takes over an enemy unit |
| Walk | Any move, kept in the same list so that orders queue in one line |

Assisting a factory never ends by itself, so if another task is queued behind it, it is treated as done and skipped. Assisting a site ends when the site does.

**Reach** is measured from the builder to the near edge of the thing. An engineer must stop to work, and its arms take half a second to unfold before the work begins. Folding back happens as it drives off, so it pays this only once for a group of jobs within reach. The commander has no such delay.

**Posts.** When several builders go to work on one structure, each claims a place around it, so that a crowd does not push and shove. Posts are on rings round the structure. The first ring is clear of its corners, rings and posts are three builder radii apart, and every other ring is shifted by half a place. A builder takes the nearest free, open post on the innermost ring that has one, and may work from it even when that is beyond its normal reach. If its walk ends short of its post, it works from where it stands if it can, and otherwise goes closer. A builder that has walked as near as it can and still cannot reach gives the task up.

**Repair** costs the same share of the unit's price as the share of its health that is restored. It is exactly building, run on a finished unit.

### 8.3 Sites

A structure occupies a square of cells. It may start only where every cell:

- is open ground (or deep water, for a naval structure),
- has nothing built on it, and
- is not a deposit or a vent, unless it is the structure that needs one.

The site takes its ground at once and begins with 1% of its health. Health grows with progress, and damage done meanwhile stays. It does nothing until it is finished. Any unit standing on the ground is moved off the nearest side.

**Wreckage is cleared first.** A builder told to build on debris, trees or rocks reclaims what would touch the structure, nearest first, and then builds.

A new structure changes the terrain's cost grids, so flow fields that cross its sector are thrown away ([§13](#13-finding-a-way-flow-fields)).

**T4 units are built in the field.** No factory is big enough. A builder places one like a structure, on a square that fits it, and only where there is a way off for something that wide. It stands there, still and unarmed, until it is done. Then the ground reopens and it walks away.

### 8.4 Commanders, helpers and mixed groups

If a group is told to build something only some of it can build, those start it and the rest assist the first of them.

Builders on **patrol** look for work every second within 300 units: first the nearest wreck, and if there is none, the nearest unfinished site or damaged friend. Unarmed builders on an **attack-move** reclaim whatever they come across on the way, except in formations.

## 9. Adjacency

A structure gives a bonus to each structure of the same player whose edge it touches. Corners do not count. This makes the layout of a base matter: generators around a factory, storage around an extractor.

Each kind of giver has one **anchor** for each effect, the bonus it gives to a neighbor no bigger than itself. A bigger neighbor gets the share of its side that the giver covers:

```
bonus = anchor × min(giver's size, neighbor's size) / neighbor's size
```

So a full ring of generators gives about the same total whatever it surrounds. Bonuses from different neighbors add up, and no discount goes beyond 90%.

| Giver | Size | Effect on its neighbor | Anchor |
| --- | --- | --- | --- |
| T1 generator | 1 | Less energy to build and to run | 6.25% |
| T2 generator, geothermal plant | 3 | The same | 12.5% |
| T3 generator | 4 | The same | 18.75% |
| Generators T1 / T2 / T3 | 1 / 3 / 4 | Artillery: less energy a shot | 2.5 / 5 / 7.5% |
| Generators T1 / T2 / T3 | 1 / 3 / 4 | Artillery: shorter reload | 4 / 6.25 / 10% |
| Extractors T1 / T2 / T3 | 1 | Less materiel to build | 10 / 15 / 20% |
| Fabricators T1 / T3 | 1 / 3 | Less materiel to build | 2.5 / 20% |
| Materiel storage | 1 | Extractors and fabricators make more | 12.5% |
| Energy storage | 1 | Generators make more | 25% |

"To build" means what the neighbor itself builds or upgrades to: a factory's units, a silo's missiles, an extractor's next tier. A structure's size here is its width in cells, except that every land, air and naval factory counts as 4 and a Rig Yard as 5.

## 10. Factories

### 10.1 Queues

A factory builds a queue of units, one at a time. On **repeat**, each finished unit goes back on the end. Builders can assist it. Pausing it stops its spending but keeps its progress.

A factory can be told to **assist another factory**. When it has nothing of its own to build, it takes the next item from the other's queue that has not been started and that it can build. If that factory repeats, a copy goes to the back of its queue, so the cycle goes on. If factory B helps A and C helps B, C also finds work in A's queue. While it helps, everything it makes goes to the rally point of the factory at the head of that line (A), not its own. If A has none, the next one back along the line that has one is used. Factories that help each other in a ring each keep their own.

### 10.2 Tiers, headquarters and support

There are three kinds of factory (land, air, naval) and three tiers. A T1 factory can **upgrade** to T2, and that to T3. The upgrade is an item in its queue, paid for like a unit. Nothing else comes out while it is being built, but units of the new tier can be queued behind it. A factory upgraded this way is a **headquarters**.

Upgrading every factory is expensive, so there is a cheaper way for the rest. Once a team has a T2 headquarters of a kind, its builders may build T2 **support factories** of that kind directly, for a third to a half of the price of the upgrade. A T2 support factory can later upgrade to T3 support, once there is a T3 headquarters. Support factories depend on their headquarters: they build nothing above the highest tier of headquarters of that kind that the team still has, and wait at no cost until it has one again. Destroying the headquarters is a way to cut off an enemy's tier.

### 10.3 The bay

A unit is built inside its factory and leaves by a door. Land factories open to the east and west, naval factories to the north and south, and aircraft lift off. It takes the door that faces its rally point, or the other if that one is blocked.

The outer column of cells at each of a land factory's doors is an **apron**: nothing can be built there, but anything can drive over it. So two factories side by side still have a lane between them. A unit that leaves is not blocked by others until it is clear of the door, then goes on along the rally points ([§14.6](#146-leaving-a-factory-and-rallying)).

### 10.4 Other upgrades

Extractors, radar and sonar upgrade in place to the next tier with their own build power, and can be assisted. They keep working meanwhile. A structure that has upgraded keeps the share of health it had.

### 10.5 Silos

A silo builds missiles, which are very expensive, on a queue of its own and keeps them until they are fired or used. Tactical missile launchers hold 6, strategic launchers 5 and strategic defenses 7. A full silo stops building and spending. Ships and mobile launchers that fire tactical missiles do not use silos: their missiles are free shots.

## 11. The commander, field rigs and enhancements

### 11.1 The commander

The commander (the *Command Rig*) is the most important unit in the game. It is the only unit at the start, it can build, it fights well at T1, and when it is destroyed its player is out of the match.

- 18,000 health, a 440-range gun doing 100 damage a second, and build power 10.
- It walks on land and on the sea floor.
- A short-range *deep scan* (480) built in, which reveals cloaked units.
- **Discharge**, a shot that turns stored energy into damage ([§21.1](#211-discharge)).
- On death, its reactor explodes: 18,000 damage within 300 units, enough to destroy another full-health commander.

### 11.2 Field rigs

A **field rig** is a smaller commander, built at a Rig Yard from T3. It builds, fights and takes enhancements of its own. When it is destroyed it explodes too (16,013 damage within 200 units), but its player fights on.

### 11.3 Enhancements

Commanders and field rigs have three slots: **weapons, fabrication and systems**. Each holds one enhancement.

- An enhancement costs materiel, energy and build time like a structure. The unit builds it on itself with its own build power, standing still, and others can assist.
- Starting one first removes what is in the slot, unless the new one *requires* the old one. In that case the old one stays until the new one is finished.
- An enhancement's values are totals, not additions to the one before it. Only added health, regeneration and income add to the unit's own.
- Cancelling loses what was spent. Only an explicit stop cancels one.
- A builder being fitted with a fabrication pack can already queue structures of the tier it will unlock.

| For | Slot | Enhancement | Effect |
| --- | --- | --- | --- |
| Commander | Weapons | Heavy Cannon | Double damage, range 600 |
| Commander | Fabrication | T2 then T3 Fabrication Pack | Builds T2, then T3. Build power 42, then 90. More health and regeneration |
| Commander | Systems | Damage Control | +1,500 health, 40 health a second |
| Commander | Systems | Field Shield | A close shield of 19,000 |
| Commander | Systems | Area Shield | A dome of 200 radius, 5,000 health |
| Commander | Systems | Signature Suppression | Hidden from radar and sonar, +2,000 health |
| Commander | Systems | Onboard Reactor | 14 materiel and 2,500 energy a second |
| Field rig | Weapons | Long Barrel | Range 700 and a blast of 40 |
| Field rig | Weapons | Capacitor Bank | Fires faster |
| Field rig | Fabrication | Rapid Fabricator | Build power 90 |
| Field rig | Systems | Sensor Mast | Sight 900, deep scan 1,600 |
| Field rig | Systems | Field Shield then Area Shield | 26,000, then a 200-radius dome of 52,000 |
| Field rig | Systems | Onboard Reactor | 10 materiel and 1,000 energy a second |

The engine also supports enhancements that no unit uses at present: cloaks, jammers and teleporters. They are described in [§21](#21-special-weapons-and-abilities).

## 12. Reclaim, wrecks and capture

### 12.1 Wrecks

A destroyed unit leaves debris that holds part of its materiel, so a battle leaves a prize for whoever holds the ground.

```
materiel in a wreck = cost × 90% × share for its tier × 60% if it lies under water
share for its tier  = 90% (T1, commanders, field rigs), 80% (T2), 70% (T3), 60% (T4)
```

An unfinished unit leaves as much as had been built, and nothing if it was less than half done. An unfinished structure leaves nothing. So does a unit that destroyed itself.

- A downed **aircraft** falls like a bomb, keeping 15/16 of its forward speed each tick, and lands well ahead of where it was hit. Its debris harms nothing. It cannot be reclaimed until it is down.
- A **ship** sinks slowly to the sea floor. It can be reclaimed on the way down and on the floor, as reach is measured across the map and ignores depth.
- Debris has 90% of the unit's health. Blasts and stray shells wear it down, and its materiel goes with its health. Wrecks do not block movement or shots.

**Trees** hold 1 materiel and 20 energy. **Rocks** hold 5 materiel for each unit of radius, and are 5 to 10 in radius. Neither can be damaged.

### 12.2 Reclaiming

A builder takes 2 materiel and 10 energy a second for each point of build power. Reclaim costs nothing and never slows down in a stall, so it is the way out of one.

**A player's own units and structures** can be reclaimed too, mainly to undo a structure begun by mistake. The builder works as fast as on a wreck holding as much.

- **A site** loses progress, and gives back all the materiel and energy that was spent on that progress. At zero it is gone and its ground is free. Stopped before then, it can still be finished.
- **A finished unit** loses health, and gives back the materiel its wreck would hold (above), so a damaged one gives less. At zero it is gone, with no wreck and no blast, and does not count as a loss.
- **Nothing is given twice.** What was taken stays taken, even if the unit is mended. A unit that adjacency made cheaper gives back less by the same share, or a factory among fabricators would turn a profit.
- While something is being reclaimed, nobody else's work on it counts.
- Commanders, loaded transports and allies' units cannot be reclaimed. An aircraft has to land first.

### 12.3 Capture

A builder can capture a finished enemy unit by working on it. It takes **half the unit's build time** and costs the unit's **full energy price**. Commanders, field rigs and aircraft cannot be captured. Several builders can share a capture. If nobody works on it for one tick, the progress is lost. The unit goes to the player whose builder was first by id, in the state it is in, with its queues and orders cleared. Both sides' weapons stop firing at what are now friends.

# Part III. Movement

## 13. Finding a way: flow fields

Many units often go to one place. So the game does not find a path for each unit: it works out, once for each *destination*, which way to step from every cell, and every unit going there reads the arrow under its feet. That map of arrows is a **flow field**.

One field over a whole large map would be far too big, so the work is split in two levels.

### 13.1 The portal graph

The map is divided into sectors of 64 × 64 cells. Wherever two neighboring sectors share a run of cells that are open on both sides, that run is a **portal**. Within each sector, portals that can reach each other are linked, and a link's cost is the walking distance between the portals' middles. Steps cost 10 straight and 14 diagonally, times the cell's cost, and a step to another sector costs 10 more.

In an open sector with a uniform cost, which most are, the distance has a closed form and no search is needed: `10 × max(dx, dy) + 4 × min(dx, dy)`. In others, a Dijkstra search within the sector finds it. Distances are kept until something in that sector changes. When a structure goes up or comes down, only the sectors it touches measure again, but the graph and every route are then rebuilt from those distances.

### 13.2 A route

A **route** is a goal, and, for every portal on the map, the distance from it to the goal and which sector to continue into from it. One Dijkstra search outward from the goal over the portal graph finds all of them. A group scattered over the whole map shares it. Routes count how many orders use them and are freed at zero.

If the goal's own cell is closed, the route ends at the nearest open cell, found by looking at square rings outward.

A route can **follow** a unit. It is then worked out again when the target changes cells, but no more than once every 10 ticks.

### 13.3 Sector fields

The arrows for one sector are made only when a unit on the route is in that sector, or the route is about to enter it.

```
build_field(route, sector):
    seeds = {}
    if the goal is in this sector: seed the goal's cell with 0
    for each portal of the sector that the route leaves by:
        for each cell along it:
            seed the cell with (distance to the goal from just over the border), arrow = out
    run Dijkstra inward from the seeds over the sector's 4,096 cells
    each cell's arrow points at the neighbor it was reached from
```

Details that matter:

- A portal guides units only **out of** the sector it does not continue into. Seeding both sides would make units bounce back and forth across it.
- Each cell of a portal is seeded with its own distance, looking one step into the next sector, so units cross a border at a slant instead of walking in staircases. If the next sector has walls that make some crossing cells much worse than others (8 cells of walking or more), real walking distances are used instead of straight-line ones.
- A diagonal step may not cut the corner of a closed cell.
- Equal choices go to the cell nearer the map's center ([§3.2](#32-mirror-fairness)).
- Each **player** may have at most **8 fields built a tick**, in the order they were asked for. A unit whose field is not ready keeps going as it was. When a goal moves, the old field stays in use until the new one is ready.
- At most 4,096 fields are kept. The one unused for longest is dropped first.

If a field is up to date and a unit's cell has no arrow, there is no way there, and the order is cancelled.

There are separate graphs for land, sea and amphibious movement. Aircraft fly straight and use a route only to hold their goal.

### 13.4 Wide units

Units up to 46 in radius path as if they were points. Wider ones (the T4 units) need room. Such a unit has a **clearance** of *k* cells, the least for which `(k + 1/2) × 20 ≥ radius`. It paths over a copy of the cost grid in which every cell within *k* cells of a closed one, or of the map's edge, is closed too. Each clearance in use has its own graph, made the first time it is needed.

## 14. Moving on the ground and the water

Each tick, every ground or sea unit decides where it *wants* to go, turns toward it as far as it can, pushes off whatever it touches, and takes the step if the ground allows.

```
for each mobile unit that is not an aircraft, in id order:
    if stunned or held by a tractor beam: stand still
    if leaving a factory: drive straight out of its door; continue
    if standing on closed ground (a structure went up here): walk to the nearest open cell; continue
    desired = where the order says to go (§14.1)
    desired = look ahead for friends (§14.2)
    desired = turn the hull toward it, and limit it to the way the hull faces (§14.3)
    velocity = halfway between the old velocity and desired
    step = velocity + push from what it touches + slide past slower friends (§14.4)
    apply the step along x, then along y, skipping an axis whose new cell is closed
    height = the surface it moves on
```

Moving one axis at a time makes units slide along walls. A unit pushed straight into a wall is moved sideways along it instead. A wide unit that fits where it stands is kept to cells where it fits.

### 14.1 Where it wants to go

1. **Chasing.** On an attack-move, a target that has left weapon range is walked at directly if it is within 400 units beyond range and the next step is open. Otherwise the unit is given an attack order on it, with a route, and its interrupted move waits at the front of its queue.
2. **Getting a clear shot.** If the ground hides an ordered target, the unit walks straight at it until the shot is clear ([§17.4](#174-when-the-ground-is-in-the-way)).
3. **Going straight.** Every 16 ticks (every 64 once it is so), a unit checks whether the straight line to its goal is open along its whole width. If it is, and it is facing the goal or still far from it, it walks straight rather than by the arrows, which only point eight ways.
4. **Its route's arrow** otherwise.

A unit on an attack-move stops while it has a target in range. So does a unit attacking, once any of its weapons is firing at what it was told to attack. A unit on a plain move never stops.

**Arriving.** Each route has an arrival distance: about `radius × √(group size) × 1.2` for a unit with no spot of its own, or the formation's approach distance. Inside it, a unit leaves the route and walks to its own spot, and its order ends within half its radius of it. It has a time limit for that last walk, so that a blocked spot does not hold it for good. If a wall stands between it and its spot, it gets a route of its own there.

**Crowds.** A unit with no spot of its own that touches an idle friend within 30 of its own radii of the goal has arrived too. Without this, the last units sent to a rally point would push forever.

### 14.2 Looking ahead

On a plain move with nothing to shoot at, a unit looks up to 20 ticks ahead for friends whose paths will cross its own. For each friend, assuming both keep their present velocity:

```
t = time of closest approach; skip if it is past, or more than 20 ticks away, or after arriving
miss = distance between the two at t
berth = both radii + half of this unit's radius
if miss < berth:
    bend away from where the friend will be,
    by speed × (berth − miss)/berth × (horizon − t)/horizon
```

The bends are added up, the unit keeps its speed, and two units meeting head-on both bear right. Units in a fight or on an attack-move do not do this: it spread crowds out, which weakened splash weapons and shifted the balance.

### 14.3 Turning

A unit only moves the way it faces. There are two kinds:

- **Walkers** have no turning circle. Facing well away from the goal, they stop and turn on the spot. Otherwise they walk while turning, at a speed scaled by how nearly they face the goal.
- **Vehicles and ships** have a smallest turning radius. They turn only while moving, in an arc no tighter than that radius, slowing to half speed at worst. If the goal is *inside* the circle they would turn in, they could only go round it forever, so they pivot on the spot at half their turn rate instead.

Both slow down when the circle they would drive at full speed cannot reach the goal: `speed ≤ turn rate × distance / (2 × sine of the angle to it)`.

If the player dragged out a facing with the order, the unit turns to it on the spot after arriving, once it has nothing to shoot at.

### 14.4 Touching

Two units overlap when their centers are closer than the sum of their radii. Each is pushed away from the other along the line between them. The push is a third of the sum of its overlaps, capped at the larger of half its radius and its own speed, so a crowd spreads out softly and a fast unit cannot barge through. It applies to friends and enemies alike. Two units on exactly the same spot part along the line from the map's center.

A moving unit with a friend ahead that is stopped, or going less than half as fast the same way, also **slides** sideways past it, at up to its own speed, rather than shoving it along.

Parked aircraft are passed through by ground units and hold their place.

### 14.5 Formations

When two or more units are sent to a place, they end up in a grid there, not in a heap.

```
plan_formation(units, goal):
    forward = direction from the group's center to the goal, or the way the player dragged
    columns = ceil(sqrt(2 × count))          # about twice as wide as it is deep
    sort units front to back; cut into rows of `columns`
    sort each row from left to right
    spacing = 2.5 × the largest unit's room
    give the units in order the grid's spots, centered on the goal
```

Sorting by where units already stand means paths rarely cross. Spots on closed ground move to the nearest open cell. Land, amphibious and sea units get separate routes, as does each clearance, and each such part has its own grid, unless the player dragged a facing, in which case all ground units share one. Aircraft have a grid of their own with a spacing of 3 rooms. A unit's *room* is half the length it is drawn, where that is more than its radius.

A **formation move** keeps the grid all the way. An invisible leader walks the route at 90% of the slowest member's speed, and the grid turns with it, slowly enough (6 degrees a tick at most) that its outer spots do not outrun anyone. Members walk to their moving spots. The leader waits:

- while any member is still finishing an earlier order;
- on an attack-move, while any member is firing at something in range, but no more than 60 seconds after that fire last did any harm;
- for up to 10 seconds, while more than a quarter of the members are more than 4 spacings from their spots.

A member more than 12 spacings behind follows the route on its own to catch up.

A **spread attack-move** fans the group out into up to 12 lanes, left to right as the units already stand, so that it strikes from across an arc in ragged waves instead of as one block. Each lane attack-moves first to a point on an arc half way to the target, and then on to the goal. Within a lane, units are nudged sideways and in depth by a fixed hash of their ids. Aircraft fan wider than ground units. When a player gives aircraft an ordinary attack-move, this is what they get.

### 14.6 Leaving a factory and rallying

A new unit appears in the middle of its factory's bay and drives straight out through the open end, ignoring collisions, before it follows orders. It then goes to the factory's rally point, where units fill a grid five wide: front row first, each row from the middle outwards, later rows nearer the factory. The spacing is 3 radii. A spot is taken if a unit stands on it or is on its way to it. A rally can have up to 16 stops, each a move, an attack-move or a point of a patrol.

### 14.7 Shut in

A base packed tightly leaves gaps that nothing can leave. A patch of open ground of **256 cells or fewer** with no way out is a *pocket*. A unit whose route has no way on, and that is in a pocket, drives straight out over its own side's structures to the nearest open ground outside, and then continues its order. It never crosses cliffs or enemy structures this way. Goals and rally spots inside pockets, and on the strip in front of a land factory's doors, are moved outside.

## 15. Aircraft

Aircraft need no pathfinding: they fly straight toward their goal at their own height above whatever is below, over cliffs, water and each other. In flight they pass through one another. On the ground they never overlap.

### 15.1 Flight

Each aircraft has a flying height, a top speed, a slowest speed, and a turn rate given at top speed.

**Turning is a fixed sideways pull.** An aircraft's `speed × turn rate` is constant, so at half speed it turns twice as fast, on a circle a quarter as wide. It never turns faster than it would at its slowest speed. Gunships and transports can hover, and turn on the spot at one rate.

**Choosing a speed for a turn.** When an aircraft is not facing its goal, it tries five speeds from its slowest to its fastest. For each it works out, by stepping the flight forward (up to 150 ticks), how long it would take to come round and then fly straight to the goal while speeding back up. It uses the quickest. So it takes a wide fast arc toward a distant goal and brakes hard for a near one.

It gains or loses speed and height at a rate that takes it from nothing to full in **30 ticks**.

A goal inside the circle it is turning in cannot be reached by turning, so it flies straight on until it can.

### 15.2 Attack runs

| Kind | How it attacks |
| --- | --- |
| **Fighters** | Their guns are fixed to the nose and fire only within a small angle of straight ahead. They fly at the target. Within three quarters of range behind a slower aircraft, they ease to its speed to stay on its tail. Having passed a target, they fly on for a set distance (the *break-off*) and turn for another pass. |
| **Bombers** | Head for where the target *will be* when the bomb lands. The bomb keeps the aircraft's speed as it falls, so it is let go short of the target. |
| **Dive bombers** | The same, but come down steeply (three units down for every four forward) to a low release height just before letting go, then climb away. |
| **Torpedo bombers** | Make bomber's runs at ships, and let go anywhere within reach when the target is within a few degrees of the nose. The torpedoes home. |
| **Gunships** | Stop at three quarters of their range, turn to face the target, and drift back and forth so that a group is a loose cloud. Those hovering push gently apart. |

A bomber's break-off distance is the larger of half its listed distance and what it physically needs: how far its bomb is thrown, plus one turning circle, plus a little. It does not fly further just to wait for its bomb to reload, except a dive bomber. Whatever its reason, it turns back after flying twice that distance, or at the outer margin of the map.

```
bomb fall time n: the least n with  g_bomb × n × (n−1) / 2  ≥  height      g_bomb = 0.98 units/tick²
throw = speed × n
release when the point `throw` ahead is within the bomb's reach of (target + target velocity × n)
```

Aircraft may fly past the map's edge, up to half the map's width, and turn back on their own. No order can send them there.

### 15.3 Landing and idling

An aircraft with nothing to do lands. It picks a free spot near where its move ended or where it would glide to a stop: open ground, on no structure, and clear of every other landed aircraft's spot by both radii and 4 units. It looks over a grid with a spacing of three radii, up to six spots out. Over water, cliffs or a crowd with no free spot, it circles.

Aircraft sent to a place together land in a grid there. A short hop from rest is made low and slow: it rises a little, turns on the spot and slides over.

**On the ground**, an aircraft is a ground target. Anti-air cannot hit it, ground weapons can, and **it cannot fire anything**. It must climb to its firing height first. An idle fighter with an enemy aircraft in reach takes off and attacks it, and an idle bomber or gunship does the same for a target its main weapon can hit. It goes idle again when the target is destroyed or lost from sight.

### 15.4 Fuel and airfields

Flying burns one tick of fuel a tick. With none left, an aircraft flies at half speed and half height, but still fights. On the ground it regains 5 ticks of fuel a tick.

An **airfield** has four pads and room for four T1 aircraft; a T2 takes two pads and a T3 all four. On a pad, an aircraft regains 250 ticks of fuel a tick and is repaired for energy, and leaves when it is full and whole. Aircraft waiting for a pad circle overhead and land strictly in the order they arrived: a small one does not jump ahead of a large one, even if a pad is free for it. Aircraft on patrol go to the nearest airfield by themselves below 20% fuel. Others go when ordered, and the order can be queued.

### 15.5 Transports

A transport carries T1 to T3 land units, hovercraft, engineers and field rigs. It cannot carry commanders, ships, aircraft or T4 units. Its room is given as three numbers: how many small (T1), medium (T2) or large (T3 and field rigs) units fill it. A mixed load fits if the shares add up to no more than one:

```
small/most_small + medium/most_medium + large/most_large ≤ 1
```

- **Loading.** The units walk to the transport and it flies to the middle of them. A unit boards within 40 units of touching it. If a unit cannot reach it, over water for example, the transport goes to fetch it.
- **On board**, units are off the map: unseen, out of reach, and neither firing nor moving. They ride at the transport's position, and if it is shot down they die with it.
- **Unloading.** Within 80 units of the drop point, everything is set down at once, each unit on the nearest free cell it can stand on, up to 12 cells out.
- **Ferry.** A factory can be told to fill a transport: each land unit it makes boards while there is room, and the rest go to the rally point.

## 16. On and under the water

| Unit | On land | At sea |
| --- | --- | --- |
| Ships | No | Float. Need water at least 10 units deep |
| Submarines | No | Travel just under the surface, or on it |
| Hovercraft, T1 to T3 engineers | Yes | Ride on the surface. Guns can hit them and torpedoes cannot |
| Commander, field rig, Isobath | Yes | Walk on the sea floor |

**Submerged** units are a layer of their own. They are hidden from sight and radar, only sonar finds them, and only torpedoes reach them. In return they can fire only torpedoes and missiles. A submarine can be ordered to **surface**: it then counts as a ship in every way, can be seen and hit by guns, and can use its own deck gun. A submarine whose weapons cannot fire under water comes out of the factory surfaced.

A walker on the sea floor is submerged when the top of it is under the water. In shallows it is not, and can be shot. A T4 walker is taller than any sea is deep, so it folds its legs as it wades in and counts as 45 units tall there. A commander under water is well hidden, but it cannot fire or be defended by most of its army.

# Part IV. Combat

Combat has no dice for hit or miss. A shot is an object that flies through the world. It hits what is in its path, so a fast target can dodge a slow shell, a hill can stop one, and a stray one can hit a friend. Most of the rules below are about deciding where to point.

## 17. Choosing, aiming and firing

A unit has at most one **main weapon** and any number of **extra weapons**. The main weapon is what orders are about: a unit told to attack closes until its main weapon reaches. Extra weapons each choose their own targets.

The rule above all others is that **no weapon is idle while it could hit something**. Orders decide where a unit goes and what it prefers to shoot. They never make it hold fire.

### 17.1 What a weapon can hit

A weapon can engage a target if all of these are true:

- **Its kind allows it.** Guns hit what is on the ground or the water. Anti-air hits aircraft in flight. Torpedoes hit ships and submerged units. Some weapons hit both ground and air.
- **It is in range**, measured across the ground to the target's near edge. For an aircraft in flight the height counts too, so high flyers are out of reach sooner. Artillery also has a least range.
- **The team senses it**: it is in sight, or on radar, sonar or deep scan, or is a structure the team has seen before and not seen gone.
- **It is not hidden** from the team by a cloak or by water.

### 17.2 Choosing a target

Each weapon looks for a target every 5 ticks, units taking turns by phase. Once it has one, it keeps it until the target dies or cannot be engaged any more.

```
search(weapon):
    for radius in range/8, range/4, range/2, range:        # never less than 8 units
        candidates = enemies the weapon can engage within radius
        sort by (structure last, distance, id)
        take the first that the ground does not hide (§17.4)
        if there is one: stop
```

Searching outward means that units at the front, which have enemies close by, stop early.

Exceptions:

- **An ordered target** comes first whenever it is in reach. While it is not, the weapon shoots at other things on the way.
- **On an attack-move**, a unit holds on to its target after it leaves range and goes after it, unless something else is in reach.
- **Missile launchers that pick their own targets** prefer structures, then units standing still, then moving units, because their missiles do not follow a target.
- **T4 units' extra weapons** prefer targets that no other weapon of the unit already has, and look again each time they are ready. One huge unit facing a swarm spreads its fire.
- **Fixed nose guns** fire at anything that crosses their narrow arc while they steer for their real target.
- **Silo missiles** are fired only by order.

### 17.3 Turrets and aiming

A turret has a facing and an elevation. Each tick it turns and raises its barrels toward the exact direction the shot would leave in, each by no more than its turn rate (never more than 90° a tick). It may fire when it is within about **6 degrees** of that in three dimensions. With nothing to shoot at it returns to rest, facing the bow or, for aft guns, the stern. Shots leave from where the turret sits on the hull. A weapon without a turret fires in any direction at once.

**Leading.** A shell takes time to arrive, so it is aimed at where the target will be if it keeps going as it is.

```
lead(from, target, velocity, speed):
    t = the least whole number of ticks such that
        | target + velocity × (t − 1) − from |  ≤  speed × t
    aim at target + velocity × (t − 1), on the ground there
    the shell takes t ticks, a little slower than it could if the target is approaching
```

Against aircraft the same search is done in three dimensions, and includes the aircraft's steady turn: each step turns its velocity by its current turn rate. It looks at most 60 ticks ahead. So a target moving steadily is hit, and one that changes course is missed. That is what makes dodging worth doing, especially at long range.

Missiles, bombs and homing shots do not lead. Beams do not need to.

**Volleys.** A weapon with a *salvo* fires several shots spread over a few ticks. Its reload runs from the first shot, and a volley cut short is not resumed after the reload is up. A **broadside** is several turrets that fire as one: the main gun waits until every turret with a target is aimed, then they fire 3 ticks apart.

**Setting up.** Some artillery must stand still for a time (5 seconds for the heaviest) before it can fire, and has to do so again after any move.

### 17.4 When the ground is in the way

Before firing a flat shell or a beam, the unit checks the flight. It steps the real arc tick by tick and compares it with the height of the ground at every cell.

- If a target the unit picked is hidden, it is **passed over** for 5 seconds. A unit remembers up to four such targets. The check is also made while searching, so that a unit with many hidden enemies near it finds the one it can hit.
- If the player ordered the target, the unit **walks closer** until the shot is clear, as long as it is getting closer. If it stops getting closer for 2 seconds it fires anyway.
- A shot at a spot of ground must land within 8 units of it, or within its blast.
- Artillery, missiles, bombs and anti-air do not check.

### 17.5 What a unit does on its own

- **Idle** units fire at what is in reach and stay where they are. Idle aircraft take off and attack.
- **On patrol**, each leg is an attack-move. Any weapon's target is chased, until it is destroyed or lost from sight.
- **A holding player's order is respected**: a unit told to move keeps moving, firing as it goes.

## 18. Projectiles and damage

### 18.1 Kinds of shot

| Shot | Flight | What it hits |
| --- | --- | --- |
| **Shell** | An arc under gravity at a fixed speed across the ground | The first thing in its path |
| **Artillery shell** (and battleship shells) | The same time in the air as a flat shell, but thrown high: the arc rises 40% of the distance, up to 3,000 units. Heavy artillery throws higher, 62.5% | Comes down on its aim |
| **Beam** (laser) | Crosses to its target within the tick, in a straight line | The first enemy, shield or hill on the way. Never friends, and never a blast |
| **Anti-air shell** | Straight to where the aircraft will be | The nearest aircraft within 24 units of the end |
| **Flak** | The same, then bursts | Every enemy aircraft within its blast |
| **Anti-air missile** | Steers to its target | That aircraft |
| **Bomb** | Falls with the aircraft's own speed, under ten times the gravity of a shell | The ground, or the water's surface |
| **Torpedo** | Steers to its target under water. Leaves at a third of its top speed and takes 2 seconds to reach it | That ship or submarine |
| **Tactical missile** | See [§20](#20-missiles) | The spot its target was on when it was fired |
| **Strategic missile** | See [§20](#20-missiles) | The ground at its target |

A flat shell's launch needs no trigonometry. Each tick a shell moves and then loses `g` from its vertical speed, so:

```
ticks = ceil(distance / speed)
horizontal velocity = offset / ticks
vertical velocity   = height difference / ticks + g × (ticks − 1) / 2
```

An artillery shell is the same with its own gravity, `8 × arc height / ticks²`, so that it rises to the arc height and arrives in the same number of ticks.

### 18.2 What stops a shot

Each tick, a shot sweeps the line from where it was to where it will be. Along that line it looks for the nearest of:

1. an enemy **shield** it is entering from outside,
2. a **unit**, as a sphere of its radius,
3. the **ground**.

Nearest wins, and a tie between units goes to the lowest id. Friendly fire is on: a shell can hit its own side after it has flown past the point where it was aimed. Until then, it passes through friends, so that rows of tanks can fire through each other.

### 18.3 Damage

Damage is a number taken from health. There is no armor and there are no damage types. What makes weapons differ is range, shot speed, blast, reload and what they can hit.

**Splash.** A shot with a blast radius does its full damage to everything it reaches: every unit whose edge is within the radius, **friend or foe**. There is no falloff with distance.

A unit's damage arrives all at once at the end of the tick. Blasts from units that die can kill others, which may explode in turn. That is repeated until nothing new dies, all within one tick. Units that explode: commanders, field rigs, T2 and T3 generators, and fabricators while they are running.

### 18.4 Scatter

Some weapons have a **spread**: each shot lands at a random point within that radius of its aim. Two rules add to it for shots at aircraft:

- flak: one eighth of the distance the aircraft travels while the shell is in the air,
- anti-air guns: one fifth of it.

So fast, distant aircraft are harder to hit.

### 18.5 Rings

One T4 artillery piece fires 24 shells at once, in rings of 9, 7, 5 and 3 shells round its aim. The widest ring lands first and each ring inside it lands a second later, closing on the center.

### 18.6 Torpedo defense

Some ships carry **anti-torpedo charges**. When one is ready and an enemy torpedo is in range, it drops a decoy in the water, up to 120 units out toward the torpedo. The torpedo turns to the decoy and is wasted. One charge stops one torpedo, then reloads.

## 19. Shields

A shield is a dome of energy centered on its generator's base. It has a radius, a height (the same unless the data flattens it), health, and an upkeep.

- It stops **enemy shots coming in from outside**: shells, bombs, beams, tactical missiles and torpedoes. The shot's damage comes off the shield's health.
- It does **not** stop shots fired from inside it, friendly shots, or units. An enemy that walks inside can shoot what is there.
- Strategic missiles and one T4 artillery piece pass through.
- A shot with a blast that bursts on one dome also damages every other enemy dome within its blast. Overlapping domes are not free protection.
- A blast that begins inside a dome, or next to it on the ground, reaches what is under it.

It heals while it is up. When its health runs out, or its player cannot pay its upkeep, it **collapses** and returns at full strength after its recharge time, 20 seconds for all of today's shields. Since damage beyond what is left is lost, the last shot before a collapse is absorbed in full.

Mobile shields and a ship with a shield work the same way and move with their unit. A ship's dome reaches as far under the water as above it.

## 20. Missiles

### 20.1 Tactical missiles

A tactical missile flies to the place its target was when it was fired. It does not follow. It climbs to its cruising height above the ground (at up to 45 degrees), flies level over hills, and over the last three cruising heights descends in a straight line to the target. All tactical missiles fly at one speed, 32 units a tick.

They are good against structures and bad against anything that moves. The structure that fires them holds up to six, built one at a time.

**Tactical missile defenses** destroy them in flight. Each mount is separate. When ready, it destroys the nearest enemy missile in range at once, and then reloads. No two mounts ever choose the same missile. So a defense stops a steady trickle completely, and is beaten by many at once.

### 20.2 Strategic missiles

A strategic (nuclear) missile costs more than an army. Its flight:

1. The silo's doors open over 3 seconds. If the silo is destroyed in that time there is no launch.
2. It rises slowly out of the silo for 60 units, then climbs at full speed (25 units a tick) to at least 2,000 above the ground.
3. It turns a quarter circle, flies level over everything, turns down a quarter circle and dives.
4. It bursts on the ground. Shields, units and hills do nothing to stop it.

There are two blasts: the inner 600 units take 90,314 damage, and everything within 800 takes 615 more. Every player is warned at launch.

**Strategic defenses** are the only answer. A defense holds interceptors, each costing nearly a third of a missile. When an enemy strategic missile comes within its range (measured across the ground), it sends one interceptor, which meets and destroys it at most 3 seconds later. No missile is ever given two. So each interceptor stops exactly one missile, and a defense that runs out stops none.

## 21. Special weapons and abilities

### 21.1 Discharge

The commander's second weapon. It is a slow-firing shot that spends stored energy, and destroys almost anything that is not a commander.

- It fires on order at a unit in range, if the player has at least 7,500 energy stored. Nothing is spent until it lands.
- On landing it looks for the toughest enemy within 54 units and aims to do just enough to destroy it:

```
affordable = min(15,000, 90% of stored energy / shots in flight / 6)    # 6 energy a point of damage
damage     = max(1,250, min(affordable, health and shield of the toughest enemy there))
             or just `affordable`, if the store has fallen below 7,500 since firing
spend 6 × damage energy
everything hostile within 50 units takes the damage,
    but a commander takes at most 400 and a structure at most 800
```

So it is a counter to big single units and close groups, and no way to end a match. Hitting a mobile unit's shield, it does enough to break the shield.

### 21.2 Veterancy

Units that destroy enemies get better. Every attacker that damaged a destroyed unit shares its materiel cost in proportion to the damage each did. No one victim counts for more than the gap to the next rank.

There are five ranks. Rank `n` needs `n × cost × factor` of enemy materiel destroyed, with a factor of 2 for T1 and field rigs, 1.581 for T2 and 1.25 for T3 and T4. The commander's steps are fixed: 1,000, 2,250, 4,000, 6,500 and 10,000.

| Each rank gives | |
| --- | --- |
| Health | +10% of the base maximum |
| A heal on promotion | 10% of the base maximum. A commander gets 10, 20, 30, 40 and 50% |
| Regeneration a second, times the rank | 1 (T1), 3 (T2), 6 (T3 and commanders), 9 (field rigs), 25 (T4). Ships take the next row up |

Ranks give no damage. Shields, structures without weapons and allies' losses earn nothing.

### 21.3 Self-destruct

Any unit can be told to destroy itself. It happens after five seconds, and a second order cancels it. It leaves no wreck. A commander's reactor explodes as usual, and its player is out.

### 21.4 Mechanics with no unit at present

These are built and tested, and the data can use them, but no unit does today. Someone reproducing the current game can leave them out.

| Mechanic | Rule |
| --- | --- |
| **Cloak** | While its upkeep is paid, hides a unit from sight and sensors. An enemy unit within 100 units, or deep scan, reveals it |
| **Stun** | What is hit cannot move, fire or use its shield or sensors for a time. Stuns do not add up, the longest counts. Aircraft are immune |
| **Tractor beam** | Lifts one land unit below T4, draws it in, and crushes it when the time is up. Destroying the holder frees it |
| **Storm** | Left where a unit dies. Drifts toward the nearest enemy and damages all enemies under it until it blows out |
| **Teleport** | Charges, then jumps to a place the team can sense, destroying enemy units that stand there. Cost and time grow with distance: `flat energy + d^2.1 / 2` for d in cells, each with a limit. Aborts if the energy runs out |

## 22. Sight and sensors

Each team sees what its units see. Everything else is under the **fog of war**. The terrain is always known.

### 22.1 The grid

Fog is a grid of cells 80 units wide. For each team and each kind of sensing (sight, radar, sonar, deep scan), a cell holds the last tick on which a unit covered it. Every unit stamps a disc of cells every 5 ticks, in turns by phase. A cell counts as covered if its stamp is no older than that. Hills do not block sight.

### 22.2 What each sense finds

| Sense | Finds |
| --- | --- |
| **Sight** | Everything not cloaked or submerged, and what it is |
| **Radar** | Everything not submerged, as a **blip**: a dot with no name that shows only whether it flies, floats, walks or is built |
| **Sonar** | Submerged units and nothing else |
| **Deep scan** | As radar, and also sees through cloaks, stealth and decoys |

**Anything sensed can be fired at.** Radar therefore lets long-range guns reach their full range, and is worth a great deal.

Radars, sonars and deep scan arrays have an upkeep, and stop working when it is not paid.

### 22.3 Hiding

- A **Stealth Field Generator** hides every friendly unit within 480 units from radar and sonar. It also jams: it shows enemy radar 8 false blips within 620 units, which move every 5 seconds. Players cannot tell them from real ones, and an attack on one finds nothing.
- **Signature Suppression** hides a commander from radar and sonar.
- **Water** hides what is under it from everything but sonar.

Deep scan sees through the first two. None of them hides a unit that is in plain sight, except water.

### 22.4 Remembered structures

A structure the team has seen stays on its map as it last looked, greyed out, and can be attacked as if it were in sight. The player is not told if it is destroyed out of sight, by an ally for example: units sent to attack it go and look. One found only by radar stays as an unknown blip. When the team next sees the place and nothing stands there, it is forgotten, and attacks on it end.

## 23. How a match ends

A player is out when their commander is destroyed. Everything they own is destroyed with it, in the same tick, and leaves wrecks. A team loses when all its players are out. If both teams lose on the same tick, the match is a **draw**. That is not rare: commanders that fight each other die in each other's explosions.

There is no time limit and there are no points. The AI makes sure its matches end, by becoming more and more aggressive ([§27](#27-the-ai-player)).

The simulation keeps a **tally** for each player for the summary screen: units built, lost and destroyed, materiel lost and destroyed, missiles fired, and commanders lost.

# Part V. Content

## 24. The roster

There are 119 blueprints. Three of them are ammunition (the tactical missile, the strategic missile and the strategic interceptor are built like units but live in a silo's stock), about half are structures, and the rest move. Every number of every one is in `data/units.toml`, and the main ones are in [Appendix A](#appendix-a-unit-tables). This chapter says what each is *for*, which is what you would need to invent equivalent numbers.

**Size shows tier.** On land, at sea and in the air, every unit of a tier is drawn longer than any unit of the tier below:

| Drawn length | T1 | T2 | T3 | T4 |
| --- | --- | --- | --- | --- |
| Land | 11 to 22 | 25 to 33 | 35 to 46 | 136 to 180 |
| Sea | 33 to 40 | 42 to 62 | 69 to 92 | 210 to 226 |
| Air | 20 | 30 to 32 | 40 to 62 | 210 |

Transports are as big as what they carry, and the Command Rig is a commander, so neither follows it. Structures keep one footprint a job, whatever their tier. Groups stand apart by the drawn size (the *room*), while shots, blasts and paths go by the radius.

### 24.1 The shape of the roster

- **Four tiers.** T1 is cheap and weak; each tier costs 2.5 to 3.5 times as much a unit as the one below it, and is only slightly better for its cost (up to 15%), so numbers of an old tier never become worthless. What a higher tier mainly gives is concentration: more strength in the same space, more reach, and new jobs.
- **Every domain.** Land, sea surface, under the sea, and air, with hovercraft that treat water as land and a few units that walk across the sea bed.
- **Roles.** A unit is one of a few archetypes, described by how its strength is split:

| Role | How it differs from the line unit of its tier | It is for |
| --- | --- | --- |
| Line | The standard: balanced health and damage | Holding and taking ground |
| Raider | 0.3 to 0.5 of the line's time to kill, 1.8 times its speed, 0.6 of its reach and cost | Undefended economy, artillery, stragglers |
| Scout | Nearly no health or damage, very fast, sees 1.5 times as far as it shoots or more | Finding things |
| Heavy or assault | 1.6 to 2.2 times the line's time to kill, slower | Taking fire, breaking a line |
| Artillery | Long reach, splash, a minimum range, slow lobbed shells | Structures and massed slow units |
| Support | Little or no gun | Shields, anti-air, building, missile defense |

### 24.2 Land units

| Unit | Tier | Job |
| --- | --- | --- |
| Engineer | 1, 2, 3 | Builds its tier's structures and below. Hovers, so it can cross water. |
| Land Scout | 1 | Fast eyes. |
| Light Walker | 1 | Raider. |
| Medium Tank | 1 | The line unit, and the anchor of the whole balance model. |
| Light Artillery | 1 | Outranges the T1 line; weak alone. |
| Mobile Anti-Air | 1 | Gun against aircraft only. |
| Heavy Tank | 2 | The T2 line unit. |
| Grenadier Walker | 2 | Slow shells with splash and a little more reach: beats tanks that walk straight in, loses to ones that dodge. |
| Assault Hovercraft | 2 | A tank that crosses water, 65 to 85% as strong for its cost as the Heavy Tank. |
| Mobile Missile Launcher | 2 | Unguided tactical missiles that outrange T2 point defenses. |
| Mobile Flak | 2 | Area anti-air. |
| Mobile Shield Generator | 2 | A dome that moves with the army. |
| Combat Engineer | 2 | A builder with more build power, a gun and a radar. |
| Mallet | 2, Garrison | Assault gun: one very heavy shell every six seconds. |
| Heavy Walker | 3, Garrison and Directorate | The T3 line unit, with a personal shield. |
| Maul | 3, Breakers | The T3 line's job as a tank: one hard shot every 1.4 seconds, no shield. |
| Siege Walker | 3 | Slow, very tough, heavy splashing shell. |
| Mobile Heavy Artillery | 3 | Sets up for a second, then outranges the T3 point defense. |
| Azimuth | 3, Directorate | The same job with a salvo of four unguided tactical missiles; missile defense can stop some. |
| Shear | 3, Breakers | A T3 raider. |
| Sextant | 3, Directorate | Anti-air with one long, exact, heavy shot at a time: for big aircraft, poor against swarms. |
| Bulwark | 3, Garrison | The mobile shield a tier up. |
| Field Rig | 3 | A smaller commander that can be built many times ([§11](#11-the-commander-field-rigs-and-enhancements)). |

### 24.3 Ships and submarines

| Unit | Tier | Job |
| --- | --- | --- |
| Frigate | 1 | The cheap surface ship: gun, light anti-air, sonar. |
| Attack Submarine | 1 | Torpedoes; hidden from everything without sonar. Six of them sink a destroyer that costs about the same. |
| Destroyer | 2 | The navy's line unit: guns, torpedoes, anti-air, and decoys against torpedoes. |
| Cruiser | 2 | Support: fires tactical missiles by itself at long range, strong anti-air, missile defense. Weak in a gun fight. |
| Torpedo Boat | 2, Garrison and Breakers | Submarine hunter with good sonar and many decoys. |
| Fathom | 2, Directorate | Submarine hunter that is itself a submarine; hits nothing on the surface. |
| Escort Corvette | 2, Garrison | A floating shield generator. |
| Cutter | 2, Breakers | Raider at sea. |
| Battleship | 3 | Three turrets fired as one broadside of lobbed shells. Two broadsides kill a commander. |
| Battlecruiser | 3 | Two heavy lasers at shorter reach, half again the battleship's speed. |
| Strategic Missile Submarine | 3 | Carries up to three strategic missiles to within reach of anything; also tactical missiles. |
| Zenith | 3, Directorate | A missile cruiser: eight missiles a volley, further than any gun afloat, nearly no anti-air. |

### 24.4 Aircraft

| Unit | Tier | Job |
| --- | --- | --- |
| Air Scout, Spy Plane | 1, 3 | Vision. The Spy Plane is fast and high enough that much anti-air misses it. |
| Interceptor | 1 | Fighter: fires only ahead of itself and only at aircraft. |
| Attack Bomber | 1 | One bomb a pass. |
| Gunship | 2 | Hovers near its target and fires continuously; also picks off slow aircraft. |
| Torpedo Bomber | 2 | Five torpedoes a pass, at ships only. |
| Fighter-Bomber | 2, Garrison and Breakers | A bomb for the ground and a light gun for aircraft. |
| Plumb | 2, Directorate | Dive bomber: one exact bomb for one target, no gun. |
| Air Superiority Fighter | 3 | Kills bombers in about ten seconds; beats its cost in interceptors. |
| Strategic Bomber | 3 | One great bomb a pass: two kill a T2 artillery piece, four a commander. |
| Heavy Gunship | 3, Garrison and Directorate | Slow, very tough, with its own anti-air. |
| Adze | 3, Breakers | Strafes with two fixed rails in quick passes; a quarter of the Heavy Gunship's health. |
| Transports | 1, 2, 3 | Carry 6, 14 or 28 small units ([§15](#15-aircraft)). |

### 24.5 Structures

| Group | What is in it |
| --- | --- |
| Economy | Materiel extractors T1 to T3 (on deposits only), power generators T1 to T3, geothermal plant (on vents only), materiel fabricators T2 and T3 (turn energy into materiel), materiel and energy storage |
| Factories | Land, air and naval, T1 to T3, each higher tier as a headquarters or a cheaper support factory; the Rig Yard |
| Intelligence | Radar T1 and T2, the T3 Deep Scan Array, sonar T1 to T3, the Stealth Field Generator |
| Point defense | T1 (496 reach), T2 (double that), T3 Heavy (nearly triple), wall sections |
| Anti-air | T1 gun turret, T2 flak, T3 missile launcher |
| Against ships | Torpedo launchers T1 and T2 |
| Shields | T2 generator, T3 heavy generator |
| Missiles | Tactical launcher and its defense; strategic launcher and its defense |
| Artillery | T2 installation (2,300 reach), T3 heavy installation (16,500), and one T4 piece a faction |
| Support | Airfield |

### 24.6 T4 units and T4 artillery

T4 units are too large for a factory. An engineer raises each where it will stand, and while it is being raised it is a building site that blocks the ground and can be shot. Each costs 7,200 to 9,000 materiel, except the Ecliptic, which costs 4,662 and, like all aircraft, a great deal more energy (478,850 against about 40,000).

Each starts from a strength solved in a test fight: a fighting one beats an equal cost of T3 line units with 40% of itself to spare, and artillery or a bomber breaks a T3 position in the time a siege may take. Where AI matches then showed a unit destroying far more or less for its cost than the others, its health and damage were both scaled: the Rampart by 2, the Drophammer by 1.75, the Isobath by 0.9 and the Courser by 0.85. Each also has a stated *answer*: something that beats it at equal cost.

| T4 unit | Faction | What it is | Its intended answer |
| --- | --- | --- | --- |
| Rampart | Garrison | Six heavy artillery barrels and flak on tracks; must stand still 5 seconds before firing | Heavy Gunships |
| Drophammer | Garrison | A walker with one colossal gun, a wide blast every three seconds | Strategic Bombers |
| Dreadnought | Garrison | A battleship a tier up: two turrets of four barrels | Torpedo Bombers |
| Meridian | Directorate | A submarine that surfaces to fire two great lasers | Attack Submarines |
| Ecliptic | Directorate | A flying wing that drops a stick of five strategic bombs | Air Superiority Fighters |
| Isobath | Directorate | A laser walker that crosses the sea bed | Strategic Bombers |
| Courser | Breakers | A fast hovering gun platform with four bursting guns | Heavy Gunships |
| Cleaver | Breakers | A tall walker with two slow rail guns that kill one big thing at a time | Massed Heavy Tanks |

Each faction also has one piece of **T4 artillery**, which costs 120,000 materiel, reaches from corner to corner of the largest map (29,000), and is meant to end a game nobody else has ended. It stands on an 8 by 8 cell plot, and loads only while its upkeep of 10,296 energy a second, the output of three T3 generators, is paid. Everyone is told when one is begun and when it is finished. Alone, it clears a shielded T3 base in 3.5 to 5 minutes. Bombers, landings and strategic missiles answer it.

| | Fires | Every |
| --- | --- | --- |
| Bombard (Garrison) | One shell of 17,000 damage over a 250 blast, which no shield stops | 60 s |
| Isochrone (Directorate) | 24 shells that land in four rings, each ring at one instant, closing on the aim | 60 s |
| Riveter (Breakers) | Two shells of 7,000 one after the other | 4 s |

## 25. Factions

There are three playable factions. They share most blueprints, all rules and the whole economy. A player picks one before the match, and the two sides may pick the same.

**The setting.** Colonies were planted far beyond any supply line, so each came with a garrison that could build itself, with a command rig at its heart that carries the design library and the tools for a whole army. On the frontier world of Halvard, the colonial government split over its founding charter and the Garrison Corps split with it, into the Charter and the Accord. The Survey Directorate is the colony's old mapping corps, which sided with the Accord. The Breakers' Union cuts the wrecks of every battle for scrap. The tone is grounded and military, with functional names and nothing mystical.

### 25.1 Tempo

One number, the *tempo* t, makes a faction quick or slow without making it stronger. It is applied to every mobile fighting unit when the match's blueprints are loaded:

```
health            = health × √t
damage a shot     = damage ÷ √t
top speed         = speed ÷ t      (ground and sea units only)
```

| Faction | t | In play |
| --- | --- | --- |
| Garrison Corps | 1.0 | The baseline |
| Breakers' Union | 0.9 | Faster, hits harder, dies sooner |
| Survey Directorate | 1.1 | Slower, tougher, hits softer |

Because health × damage does not change, two copies of a unit from different factions kill each other in the same time. Only speed and the length of a mirror fight differ. Tempo is the same at every tier, so no faction is the one that is good early or good late. It is capped at 0.10 either side of 1.

Tempo does not apply to commanders, field rigs, engineers, missiles, structures, or anything that builds, so that building, defense and commander balance hold for everyone. Aircraft keep the baseline's speed.

### 25.2 Rosters

Some blueprints belong to only some factions. Roughly equal jobs are filled in different ways:

| Job | Garrison Corps | Survey Directorate | Breakers' Union |
| --- | --- | --- | --- |
| T3 line | Heavy Walker | Heavy Walker | Maul |
| T2 extra land | Mallet | none | none |
| T3 extra land | Bulwark | Azimuth, Sextant | Shear |
| T2 strike aircraft | Fighter-Bomber | Plumb | Fighter-Bomber |
| T3 heavy attack aircraft | Heavy Gunship | Heavy Gunship | Adze |
| Submarine hunter | Torpedo Boat | Fathom | Torpedo Boat |
| T2 extra ship | Escort Corvette | none | Cutter |
| T3 extra ship | none | Zenith | none |
| T4 on land | Rampart, Drophammer | Isobath | Courser, Cleaver |
| T4 elsewhere | Dreadnought (sea) | Meridian (sea), Ecliptic (air) | none |
| T4 artillery | Bombard | Isochrone | Riveter |

### 25.3 Shared units with their own weapons

Eight shared blueprints carry a different weapon for one faction:

| Unit | Faction | Difference |
| --- | --- | --- |
| Medium Tank, Heavy Tank | Directorate | A laser: never misses, 93% and 90% of the shell gun's damage a second |
| Attack Submarine | Directorate | One heavier torpedo every 6 seconds from 500 away, where others fire every 4 seconds from 404 |
| Cruiser | Breakers | Flak guns for anti-air in place of missiles |
| Battleship | Breakers | Four small shells for each large one |
| Attack Bomber | Breakers | A stick of four small bombs for one |
| Frigate | Breakers | A quick twin gun: 20% more damage a second, less reach (540 against 607), more scatter |
| Gunship | Breakers | Shorter reach (330 against 448), a third more damage |

### 25.4 Look and sound

Each faction's appearance follows one shape, so that a player can tell them apart zoomed out, in fog, or without seeing color:

| | Garrison Corps | Survey Directorate | Breakers' Union |
| --- | --- | --- | --- |
| The idea | **The block**: one hard, heavy thing | **The ring**: sealed, round, floating | **The pair**: two halves about a lit slot |
| Body | Pale steel over dark gunmetal, copper details | White ceramic, gold, black glass | Pale titanium over dark plum, trusses |
| Its fire | Orange, one streak, thick black smoke | Blue-white, pearls in rings, pale mist | Pink, two needles side by side, sparks |
| A blast | A rolling fireball with thrown earth | A smooth ball of light and a spreading ring | A slash of white light with flying shards |
| Its sounds | One blow | A note with more after it | Two just apart |

Three things never change with faction: lasers and shields are in the *player's* color, a blast is drawn as wide as the damage it does, and a strategic missile is marked yellow. [faction-design.md](faction-design.md) has the full tables for every unit part, weapon and sound.

## 26. Maps

### 26.1 What a map is

A map is data, produced by a deterministic generator from a short file:

```
size in units, always 1,024 to a kilometer
heights:   one 16-bit height for each corner of a 20-unit cell (1/16 of a unit a step)
blocked:   one flag a cell: land units may not stand here
water level (−1,000 on a dry map)
deposits, geothermal vents:   cell positions
1v1 starts, and one list of starts for each size of team match
scenery:   trees and rocks, with positions
climate and landmarks:   for drawing only
```

A cell is blocked for land units if its corners differ by more than 15 units (steeper than 3 in 4) or if all of it is under water. The sea floor is always 50 units below the surface.

### 26.2 Fairness

Every map is symmetric, so no start is better than its opposite. All maps turn into themselves about the center. The generated kinds other than Highland and Twin Passes are also mirrored across both middle lines, which makes all four starts of a 2v2 alike.

The generator makes each mark together with its images and averages the random hills with their images. Averaging matters: copying one half onto the other would leave a false cliff down the middle. Starts sit at the center of a cell, never on a line between two, because a unit on a line has two equally near cells and both sides would then pick the same one and stop being mirror images.

### 26.3 The generator's toolbox

Everything uses whole numbers and the map's own seeded random generator.

- **Hills.** Value noise: random heights on a coarse lattice, blended with smoothstep (3t² − 2t³). Three layers are added, 80, 24 and 8 cells apart. How high each is depends on the map's `terrain` setting:

| Terrain | Broad | Middling | Fine |
| --- | --- | --- | --- |
| flat | 20 | 6 | 2 |
| hilly | 60 | 18 | 5 |
| rugged | 110 | 30 | 8 |

- **Disc.** Raise or lower the ground within a radius, fading across an edge. A short edge makes a cliff.
- **Flatten.** Pull the ground round a start toward one height, fully out to two thirds of the radius and then easing back.
- **Wandering line.** A smooth random offset along a shore or a ridge, limited so that it never swings more than about 40% as far as it runs, which would make impassable wedges.
- **Deposits** are put only on open, level ground, in mirrored sets, and kept apart from each other. **Vents** need a clear 5 by 5 area. **Scenery** is scattered in clumps clear of starts, deposits and cliffs.

The base ground is at height 300. Water on generated maps is at 140.

### 26.4 The generated kinds

Sizes here are for a 10 km map (512 cells) except Islands (20 km, 1,024 cells), and scale with the map.

**Passes.** A mountain range across the middle, 220 high and about 72 cells thick, that land units cannot cross except through an odd number of valleys.

```
1. hills
2. range: a band whose edges wander
3. valleys: one in the center (half-width 30 at the mouths, 10 at the choke), the others
   narrower (15 and 5), spread evenly toward the flanks. Each is an hourglass.
   Its floor rises only 10 toward the middle, so that guns at one end can see the other.
4. up to 24 peaks on the range, away from the valleys
5. flatten each start
6. mark the whole range as blocked, its top as well
7. four deposits at each base, the richest ones inside the valleys' mouths,
   6, 9 or 14 expansions by the `resources` setting, a vent near each base
8. rocks at the foot of the range, woods further out
9. turn the map a quarter turn, so that the sides face each other west and east
```

**Central lake.** A round lake in the middle (radius 27% or 34% of the map by the `water` setting) in a ring of land. Starts are in the corners. One island sits in the middle and one in each quarter of the lake, and each holds deposits that only ships, hovercraft and aircraft can reach. The narrow necks of land north and south of the lake have rich deposits. Each shore takes 26 cells to fall from land to the sea floor, so that it can be walked.

**Islands.** Two long home islands, one for each side, each about a fifth of the map, with up to 4 or 7 small islands (by `water`) and a larger central one in the sea between them. There is no land route, so the match is decided by sea, air and transport. Up to four starts stand along each home island.

**Highland** and **Twin Passes** are older maps with generators of their own. Highland is rolling hills with 16 steep outcrops or short ridges. Twin Passes is a 20 km map with a sea down the middle and two land bridges, at 32% and 68% of its length.

**Skirmish** is the plain map used by tests and the simplest matches: 10,240 units wide, with starts 1,610 from opposite corners, 12 deposits a side and two walls of rock.

### 26.5 Hand-shaped maps

A file of kind `shaped` lists strokes, made in this order, each together with its image:

| Stroke | What it does |
| --- | --- |
| `sea` | Blends the ground down to the sea floor along a line |
| `raise` | Adds a height along a line: `flat` tops for tables and canyons (negative heights), `round` for ridges. May add craggy noise. |
| `crater` | A bowl with a raised rim |
| `level` | Sets the ground to a height along a line, or a ramp between two heights, or from the ground at one end to the ground at the other |

Each stroke is a line of up to 64 points with a width (or one at each point) and an edge to fade over. How strongly it acts at a place depends on how far outside its full width the place is, eased with smoothstep. Where a stroke overlaps its own image, the stronger of the two wins, and ties are averaged. This is what keeps the map symmetric whatever the order of work.

The file then lists starts, deposits, vents, woods, rocks and named landmarks. Each base gets flat ground 30 cells across in every direction and 3, 4 or 6 deposits by the `resources` setting. The generator refuses a map whose starts are too close, or whose starts or deposits fall on blocked ground, and says where. The website has a map editor that runs this same generator.

### 26.6 The maps that come with the game

| Map | Kind | Size | Most players | Character |
| --- | --- | --- | --- | --- |
| Highland | own | 10 km | 6 | Open plateau with rocky outcrops |
| Twin Passes | own | 20 km | 2 | A central sea with two land bridges |
| Saddleback | passes | 10 km | 6 | A mountain range with three valleys |
| Stillwater | central lake | 10 km | 6 | Armies go round, ships go across |
| Scattered Isles | islands | 20 km | 8 | No land route at all |
| Caldera | shaped | 10 km | 6 | A crater with a rock plug in its middle and four gates |
| Dovetail | shaped | 10 km | 6 | The teams' bases interlock, so each player's nearest neighbor is an enemy |
| Hoarfrost Sound | shaped | 15 km | 8 | A slanting sound with fjords cut into each side's land |
| Lantern Atoll | shaped | 20 km | 8 | Two coasts joined by causeways to a ring of land around a lagoon |
| Saltreach | shaped | 20 km | 12 | A dead-level salt pan below two uplands, each with four ways down |
| Sunken Road | shaped | 15 km | 8 | A canyon across the map with fords |
| Whetstone | shaped | 5 km | 2 | One sheer-sided table between two close bases |

### 26.7 Setting up a match

Each player has a commander, an economy, a faction and a start of their own, even in a team match. Starts are numbered from north to south and then west to east, and players may choose theirs; otherwise they are dealt in order. Everyone starts with 650 materiel and 4,000 energy and a commander, and nothing else. Fog of war is on, and so is friendly fire: a blast hurts whoever is in it.

# Part VI. The AI, the campaign and balance

## 27. The AI player

### 27.1 What kind of AI it is

The AI is a set of hand-written rules that runs once a second. It does not learn or search. It plays by the player's rules in three ways:

- **It acts only by giving orders.** It produces the same commands a mouse does ([§6.1](#61-commands-and-orders)), so a replay needs only the commands, not the AI.
- **It sees only what its team sees.** Its list of enemies is what is visible now, plus structures it has seen before. Hidden submarines and cloaked units are left out.
- **It gets no extra income,** at any difficulty.

What it is told beyond its sight is what every player is told (an enemy strategic missile was launched, an enemy has begun T4 artillery) and the public facts of the map (every start and every deposit). There is one exception: in sudden death it knows where the enemy commander is, so that matches between AIs end.

Everything in it is fixed-point and ordered, with its own seeded random generator. Ties are broken by position *as seen from its own side of the map*, never by list order, so that two AIs on a mirrored map make mirrored choices. This matters more than it sounds: almost every early fairness bug was a tie broken the same way for both sides.

### 27.2 One turn

```
every 10 ticks (30 for Beginner and Easy):
    survey: count my units by kind, find idle ones, find sites and damaged factories
    sightings: what my team can see
    if the enemy I was going for is out of the match: pick the nearest one still in it

    manage energy
    give every idle builder something to do
    queue a unit or an upgrade at every empty factory (land, air, naval)
    upgrade extractors and radar
    commander enhancements
    transport drops
    scout, raids, the strike at the enemy commander (Expert)
    army        air        fleet
    guard the commander (Hard and Expert)
    missiles
    Discharge
```

Later steps see only the world at the start of the turn, so they keep their own small tallies (planned sites, engineers on order) to avoid two builders doing the same thing.

On its first turn it also studies the map once: whether land units can walk from its start to the enemy's, where naval factories fit, and for every cell how far it is from water its ships can reach.

### 27.3 What builders do

For each idle builder, the first of these that applies:

1. In an *energy crisis*, help the one generator under way, or start it. A crisis is a store below 5% with less coming in than running structures cost. Its factories, extractors, shields and radar are paused until the store is half full again.
2. If it has no finished land factory, finish the one it began.
3. Repair a badly damaged factory within 2,000 units (two builders at most each).
4. (Hard and Expert) Put 80% of its engineers' build power on a T4 unit or T4 artillery it has begun.
5. Start the next structure from the list below.
6. Help the nearest large unfinished site, then any unfinished one.
7. Reclaim the nearest wreck on its own side.
8. Help an extractor that is upgrading, then a busy factory.

**The next structure** is the first thing in this list that is wanted, allowed and affordable. Incomes are per second.

| Order | Structure | When |
| --- | --- | --- |
| 1 | Land factory | It has none |
| 2 | Geothermal plant on a near vent, or a generator | Energy is low, or energy income is under 12 times materiel income (20 times once it has aircraft). T2 generators from 15 materiel, T3 from 45. |
| 3 | The factory its strategy favors | See [§28](#28-strategies) |
| 4 | Extractor on the nearest free deposit on its own half | There is one. The commander stays within 900 of home. |
| 5 | Strategic missile defense, storage round T3 extractors | Hard and Expert only |
| 6 | T4 unit, T4 artillery | From minute 25 on Normal, always on Hard and Expert, when income can pay for it in 40 and 400 seconds |
| 7 | More land factories | One, plus one for each 10 materiel, up to 6 |
| 8 | Air factory, then naval factory on a map with water | At T2, or at 15 and 20 materiel; second ones at 50 and 60. If land units cannot reach the enemy, both come before step 7. |
| 9 | Anti-air | Enemy aircraft seen in the last 5 minutes: 2, plus one for each 20 materiel, up to 6 |
| 10 | Airfield, radar | With 6 aircraft; with 2 factories |
| 11 | Shields, tactical missile defense, tactical launcher | From 20, 20 and 25 materiel |
| 12 | Strategic missile defense, strategic launcher | Once an enemy launcher is seen; at 100 materiel and 4,000 energy |
| 13 | Energy storage for Discharge | At 300 energy |
| 14 | Storage beside extractors, then T1 point defenses | Materiel store over 70% full |

**Where it goes.** The AI draws its base on a *plan* as seen from Blue's corner. Red's plan is the same turned by half a turn. It searches square rings outward from home for a spot with one clear cell all round, so that it never walls itself in. Small generators go along the east and west sides of factories for the adjacency bonus, leaving north and south for units to come out. Storage goes against extractors. Anti-air, radar and point defenses are placed from a point 400 units toward the enemy.

### 27.4 What factories do

For each finished factory with an empty queue, unless resources are badly stalled:

1. Engineers, up to 2 plus one for each 5 materiel income (10 at most), then 3 of T2 and 2 of T3.
2. An upgrade, if its income is high enough, energy is healthy, no other factory of that kind is upgrading, and another factory goes on producing. Land: T2 at 8 materiel, T3 at 50. Air: 25 and 60. Naval: 30 and 70, and only with a few ships already out.
3. Otherwise the next unit in its strategy's list for the factory's tier. Against seen aircraft every fourth land unit is anti-air. Mobile shields are limited to two.

Air factories make one fighter for every two strike aircraft, or two for one while enemy aircraft are about. Naval factories follow fixed fleet orders in which, at T3, about 70% of the cost is escorts, because capital ships without them are lost to torpedo bombers.

Extractors upgrade nearest first, T2 from 10 materiel and T3 from 40, a few at a time. The commander takes its T2 Fabrication Pack at 40 materiel, the Heavy Cannon at 60 and the T3 pack at 80, only while idle, at home and with no enemy near.

If land units cannot reach the enemy, land factories keep 12 units as a home guard and otherwise build only hovercraft, which cross water.

### 27.5 The army

Idle units gather at a rally point a little way from home toward the enemy. Each turn:

```
if an enemy is within 1,400 of my start or an ally's: everyone idle attack-moves to it
else if radar shows something on the ground that close: the same
else if it is too early to attack, or my strategy never does: wait
else if there are fewer idle units than the wave size,
        and the number has grown in the last minute: wait
else send the wave:
    at the enemy commander if seen, else the nearest structure seen,
    else a guess: the enemy's start (1 in 4) or an outlying deposit on their side
```

Waves start at 10 units and grow by a quarter each time up to 50. A full-size wave goes for the base instead of raiding. After 35 minutes the commander joins full-size waves.

**Aircraft.** Fighters patrol between home and the rally point. Strike aircraft gather until there are 6 (growing to 16), then attack-move to the nearest structure in sight and fly home. A full wave goes for the enemy's base or commander and takes half the fighters.

**The fleet.** Ships at home meet enemy ships that come near, and a raid stronger than they are calls the whole fleet back. Otherwise, in waves of 4 growing to 12, they go for coastal targets: extractors first, then the naval headquarters, then other yards, then the base. Only targets whose known defenses the fleet outranges are chosen. Ships that cannot outrange them wait 300 outside their reach while the others fire.

**Drops.** From 35 materiel, one light transport takes up to 6 idle T1 units to an outlying enemy extractor, sets them down 250 short of it, and goes home for more.

**Missiles.** Tactical launchers fire at extractors in reach first, then the nearest structure. Strategic launchers fire at the most expensive structure seen, or the enemy's start.

**Discharge.** The commander uses it on the most expensive enemy unit already within its gun's range, if it has the energy and more than half its health, and never from under water.

### 27.6 Ending the match

Two even AIs can trade waves for ever, so the AI changes as time passes. All of these come 10 minutes sooner if there is no land route.

- From 43 minutes any wave of 20 counts as full strength.
- From 50 minutes, *sudden death*: everything idle goes straight for the enemy commander, wherever it is, and units on the way are re-aimed every 30 seconds. The commander goes too, but only on one side, chosen by the seed. The other side's stands on land and waits. If both went, on a mirrored map with water they would pass each other on the sea bed, where neither can fire.

### 27.7 Difficulty

Difficulty changes how well the AI plays, never what it is given.

| | Beginner | Easy | Normal | Hard |
| --- | --- | --- | --- | --- |
| Decides every | 3 s | 3 s | 1 s | 1 s |
| Plans as if its income were | half | half | all of it | all of it |
| Engineers, land factories | 2, 1 | 3, 2 | 10 (and 5 of higher tiers), 6 | as Normal |
| Largest army | 7 | 15, and one more every 45 s from minute 10 | no limit | no limit |
| Waves | 3 to 5 | 6 to 12 | 10 to 50 | 10 to 50 |
| Attacks from | 15 min | 12 min | when a wave is ready | when a wave is ready |
| Tech | T1 only | slow | full | full |
| Missiles, Discharge, drops, enhancements | no | no | yes | yes |
| T4 and its faction's own units | never | never | from minute 25 | from the start |

An Easy AI on a person's own team is made more useful: 5 engineers, an army of 40, attacks from minute 8, and it joins that person's attacks.

**Hard** plays Normal's numbers with these extra skills:

- It counts the generators already on their way, so it does not overbuild energy, and spends faster when materiel piles up.
- It remembers enemy army units for 90 seconds after they leave its sight, and judges the strength at a place by adding up their cost times their share of health. Defenses count one and a half times.
- It keeps its commander near home after minute 10, moves it away when enemies worth over 3,000 materiel come within 1,100, and runs 1,300 units from where it stands when a strategic missile is launched.
- It sets out with an ally's attack, if it can bring at least 40% of the strength known to be there.
- It builds a strategic missile defense from minute 28 whether or not it has seen a launcher.
- It builds T4 units with most of its engineers, and sends slow ones and siege ones in formation with an escort of 15 or more, stopping at 85% of their reach.
- It keeps enough T3 strike aircraft at home to answer an enemy T4 unit, and sends them all at enemy T4 artillery as soon as one is announced.

**Expert** is Hard with more to do. It is for a player who beats Hard, and it gets no more income or sight than the others:

- **It scouts.** An air scout flies round the deposits on the enemy's side and over its start, and is replaced when it is lost.
- **It raids.** Six of its fastest land units go for the enemy's outlying extractors, nearest first. They keep off any with enemies near it worth more than 60% of them. When two are left, more join. When one is left, it goes back to the army.
- **It strikes at the enemy commander.** Four Strategic Bombers wait at home until all are ready and a spy plane has found the commander, and then attack together. Each strike that fails adds two to the next, up to twelve. Four can destroy a commander in one pass, so a player needs anti-air and fighters near theirs from about minute 20.
- **It arms before it upgrades when it is outgunned.** In the first half hour, where armies can walk to each other, its factories and extractors do not upgrade while the land army it has seen is worth more than 1.2 times its own (with 200 materiel allowed). This is its answer to a rush.
- **It spends more on its army early and gets aircraft sooner,** with these thresholds in materiel a second:

| | Hard | Expert |
| --- | --- | --- |
| First air factory | 15 | 8 |
| Gunships kept at home against T4 units | 150 | 50 |
| Extractors to T2 | 10 | 25 |
| One more extractor upgrading at once for each | 25 | 50 |
| Land factory to T3 | 50 | 65 |
| Tactical missile launcher | 25 | never |

It won 301 of 342 test matches against Hard. Its settings came from about 9,700 matches in which each was drawn at random, and anything that did not win more was left out.

## 28. Strategies

A strategy says *what* an AI plays; difficulty says how well. Strategies are data (`data/ai_strategies.toml`) that scale the difficulty's numbers, so a Rush on Easy is still Easy.

| Strategy | In short | How |
| --- | --- | --- |
| Balanced | A bit of everything | The default |
| Rush | Many T1 factories, early small waves | Twice the land factories, waves × 0.6, no factory upgrade before minute 12, doubled thresholds for tech, air and sea |
| Tech | Economy first, big late waves | Tech at half the usual income, waves × 1.25, no attack before minute 10 |
| Air | Early air force, small army | Air at 0.35 of the usual income and before more deposits, twice the air factories, half the land factories |
| Naval | Early fleet on maps with water | The same at 0.4 for naval factories |
| Turtle | Defends and never attacks | Three times the point defenses; never picked at random |

Balanced's land lists, built in turn:

| Tier | Units |
| --- | --- |
| T1 | Light Artillery, Light Walker, Medium Tank, Light Walker |
| T2 | Heavy Tank, Grenadier Walker, Heavy Tank, Assault Hovercraft, Mobile Shield, Mobile Missile Launcher |
| T3 | Heavy Walker, Maul, Mobile Heavy Artillery, Siege Walker, Shear, Heavy Tank, Mobile Shield, Heavy Walker, Maul |

Units a faction does not field are dropped from its list, and units only it fields are added at the end.

## 29. Campaign, tutorial and staged battles

All four kinds of staged play below are data files read by the same engine. None of them has rules of its own: whatever a script does, it does by giving ordinary commands, so staged matches replay and save like any other.

### 29.1 The campaign

The campaign is eight levels in `data/campaign.toml`, each on one of the bundled maps with a base already standing on both sides. The player commands the Charter's side, except in The Sound, where they command the Breakers' Union.

| Level | Map | Against | What you do |
| --- | --- | --- | --- |
| The Narrows | Twin Passes | Garrison | Hold the south crossing, take an outpost, break the enemy garrison |
| The Tap | Caldera | Directorate | Keep a geothermal plant standing for 7 minutes, then attack |
| The Haul | Sunken Road | Breakers | Stop three convoys before one gets through, then close the yard |
| The Lantern | Lantern Atoll | Directorate | Win the sea, silence the guns on a rock, sink the Meridian |
| The Whetstone | Whetstone | Garrison | Take the table before a Rampart climbs it |
| The Dovetail | Dovetail | Breakers | Break through to a surrounded column, destroy the Courser |
| The Sound | Hoarfrost Sound | Directorate | Take an island, stop Isobaths walking under the sea, close the works |
| The Pan | Saltreach | Directorate | Destroy a missile launcher within 25 minutes of its first launch |

**What a level holds:** a map, a briefing, a victory and a defeat text, speakers for the radio, what each side starts with, named circular *areas*, *objectives*, and *beats*.

**Objectives** are primary (all must be done to win) or secondary (optional). Each is given at the start or after another objective or beat, and has one goal:

| Goal | Done when |
| --- | --- |
| `destroy` | Every unit with a tag is gone, within a time limit if there is one |
| `have` | The player has so many finished units of some kinds, anywhere or in an area |
| `reach` | So many of the player's units stand in an area |
| `hold` | So many seconds pass and nothing has failed it |
| `event` | A beat says so |

**Beats** are the enemy's script. A beat happens at a time, after something is done, when a unit enters an area, when a tagged group is destroyed, or every so many seconds. It can play radio lines, queue units at a factory, send units along a path, fire a missile, flash an area as a warning, and complete or fail objectives.

**The director** runs the script:

```
every 5 ticks, before the tick:
    drop the dead and the captured from every tag
    for each beat in the file's order, if it is due and not finished:
        if it sends units but nobody is there to send: wait, silently
            (if it only sends groups that are already destroyed, count it as done)
        say its lines, flash its areas, complete and fail its objectives
        give its orders as ordinary commands for the enemy
after the tick:
    give objectives whose turn has come, check each active one
    all primary objectives done            -> won
    a primary one failed, or your commander lost -> lost
```

The enemy's factories build from its own economy, so raiding its extractors really does slow its waves. There is no skirmish AI in a level. The director may see through fog, because a script needs to know when the player has arrived.

[adding-a-campaign-level.md](adding-a-campaign-level.md) explains how to write one.

### 29.2 The tutorial

Six short lessons in `data/tutorial.toml`, on one flat 5,120 map with no fog: look and move, fight, build an economy, what things cost, counters on the ground, counters in the air. Each is a list of steps with a text and a goal the interface can check: pan, zoom, select so many units, reach a ring, destroy everything, have so many of something, or press Next. A step may freeze the match while it is read. Unit names and prices in the text are filled in from the unit data, so they never go stale.

After them comes *your first match*: an ordinary match against the Beginner AI with a guide on top, made of the same kind of steps, from the first extractor to an attack with twenty tanks.

### 29.3 Scenarios

`data/scenarios.toml` holds 57 small staged fights that show what units are for (land, air, sea, coast, defense, nuclear), such as T3 artillery against a fortified position. They are the balance harness's own fights, set up to be played by hand: Blue is the player with only the listed units, no commander and no income, and Red either attacks or holds. A page on the website lists them with each side's cost and reach worked out from the data.

### 29.4 Set pieces

Five staged battles in `data/set_pieces.toml` are filmed by a scripted camera to make the moving pictures on the project's front page. They are only for showing the game.

## 30. The balance model

You can copy the numbers in [Appendix A](#appendix-a-unit-tables) and stop there. But they are not arbitrary: nearly all come out of a small model, and if you change one or add a unit, this is how to find the others. The targets are in `data/balance_targets.toml`, the code in `crates/sim-balance`, and the longer explanation in [how-balance-works.md](how-balance-works.md).

### 30.1 The anchor

Everything is measured against the T1 Medium Tank: 420 health, 30 damage a second, 350 reach, speed 72 a second, 40 materiel. It takes 420 ÷ 30 = **14 seconds** to kill a copy of itself, and that sets the pace of the game.

### 30.2 Strength, time to kill and reach

Groups that shoot at each other follow Lanchester's square law: a group's strength grows with its health times its damage. So:

```
strength      = √(health × damage a second)          the tank's: 112.2
fair cost     = strength ÷ 2.806                     the tank's: 40

time to kill  = health ÷ damage a second
              = 14 s × tier × domain × role
                tier:   1.0, 1.15, 1.3, 1.45
                domain: land 1, navy 3, aircraft against aircraft 0.65
                role:   line 1, artillery 1.15, submarine hunter 0.4, raider about half ...

reach         = closing share × speed × time to kill
                closing share on land: 0.35, 0.44, 0.47, 0.48 by tier; at sea 0.57 of that
```

Given a cost and a role, strength and time to kill give health and damage:

```
health          = strength × √(time to kill)
damage a second = strength ÷ √(time to kill)
```

Other reaches hang off these. Artillery reaches 1.7 times its tier's line at T1 and 3 times at T2 and T3. A point defense reaches artillery's ÷ 1.2. A missile reaches twice the gun of its role. An aircraft's gun reaches 0.7 of its tier's anti-air.

### 30.3 The price of abilities

An ability makes a unit worth more than its strength, so it costs more for the same strength:

```
cost = Σ over each job it does of  strength at that job ÷ σ
       + its sensors, build power, cargo, shields and income, each at the going rate
σ    = 2.806 × domain base ÷ (1 + sum of its prices)
```

| Ability | Price |
| --- | --- |
| Reach beyond the line's | Grows with the free damage it gets while the enemy closes |
| Speed | 0.3 × (1 − line's speed ÷ its speed) |
| Splash | √n − 1, where one shot does n times its listed damage to a formation, as measured in the simulation |
| Cannot be dodged (lasers) | 0.34 |
| Submerged | 0.65 at T1 |
| Hits more than one kind of target | 0.41 for torpedoes |
| A shield over others | The strength it adds to the group it covers |
| Cannot move | Half again as strong for its cost |

The domain bases put ships and aircraft on the scale of land units: navy 0.664, aircraft 0.312, 0.904 and 0.714 by tier.

### 30.4 Targets set by hand

Some numbers are design decisions, and the model works back from them. The important ones:

- **Pace.** A match lasts about 30 minutes (20 to 40). First T2 at 7 to 10 minutes, T3 at 16 to 22, a first T4 unit at 28 to 38. A T1 fight lasts 25 to 45 seconds.
- **The commander.** It holds against 16 Medium Tanks. A battleship kills it in two broadsides, a Strategic Bomber in four bombs, a tactical missile launcher in two missiles. A T3 point defense takes 45 seconds.
- **Point defenses.** T1 costs about 5 Medium Tanks, its energy counted in, and kills one in just under 2 seconds. T2 costs about 10 and reaches twice as far. T3 costs 4 times the T2 and reaches nearly 3 times as far as the T1.
- **Air.** An equal cost of interceptors clears bombers in about 10 seconds. An army that is a fifth anti-air comes out even against an equal cost of T1 strike aircraft. Torpedo bombers need at least twice a fleet's cost to break it.
- **Sieges.** An equal cost of artillery breaks its tier's defended position within 60 seconds at T1 and T2, and 120 at T3, without loss.
- **Economy.** An extractor pays for itself in 55 seconds at T1, 250 at T2 and 400 at T3, so each tier of expansion is a bigger commitment.
- **Micro.** Skillful control is worth 10 to 25% in strength, no more, except where a matchup is meant to turn on it (line units against artillery).
- **Counters.** In a counter matchup at equal cost the winner keeps 40 to 70% of its materiel.

### 30.5 Checking it

The model is checked by playing. A headless harness sets equal costs of units against each other in an open field, clumped, spread out and attacking a fortified position, and scores each fight from −1 to 1 by who has how much materiel left. Tests require each matchup to fall where the targets say.

Whole matches between AIs are then played in bulk to check what duels cannot: that neither side of a map wins more than chance allows, that no strategy wins more than 55%, and that matches end.

Every number in `data/units.toml` must have a named source (a rule, a target or an anchor) in `data/stat_sources.toml`. A test fails for one that has none, or whose value has drifted from its rule.

### 30.6 Adding a unit

For a new ordinary unit: pick its tier, role, domain and cost; get strength from cost and its prices, health and damage from strength and time to kill, and reach from speed; then duel it against its tier. For a T4 unit, a dozen lines in `data/experimentals.toml` and one command do all of it ([adding-a-t4-unit.md](adding-a-t4-unit.md)).

# Part VII. The game around the simulation

Nothing in this part can change a match. It reads snapshots and sends commands. A different renderer or a different interface would play exactly the same game, so reproduce these chapters as closely or as loosely as you like.

## 31. Running and showing a match

### 31.1 The driver

The driver owns the simulation and decides when each tick runs. It does this on a thread of its own on the desktop, and in a Web Worker in the browser, so that a slow tick never holds up a frame. The worker builds its own copy of the match from the same settings, and refuses to run if its checksum differs from the page's.

```
every 100 ms (sooner when the match is sped up):
    if paused: wait, but keep the player's orders for the next tick
    if a save was asked for: save now, between ticks
    commands = the player's orders
             + each AI's orders, in player order      (or the campaign script's, or a replay's)
    record (tick, commands) in the replay
    world.advance_tick(commands)
    publish a snapshot for the viewer
```

A computer that cannot keep up runs the match slower. It does not run a burst of ticks to catch up, because the player would see the battle lurch. Online is the exception, and [§37](#37-online-play) says why. A match against the AI can run at 1, 2 or 4 times the usual speed, and a watched one at up to 16.

### 31.2 Snapshots

A **snapshot** is a plain, immutable picture of the world after a tick, made for one viewer. It holds only what that viewer may know: their own team's units in full, enemies in sight, radar contacts as blips with no name, remembered structures, shots in flight, wrecks, their economy, and events such as shells that landed. The presentation never touches the world itself, so the interface cannot leak what the fog hides, even by mistake.

### 31.3 Smooth motion from ten ticks a second

Each frame draws the world part of the way between the last two snapshots:

```
alpha    = how far this frame is between the two, 0 to 1
position = previous + (current - previous) * alpha
```

The picture is therefore up to a tenth of a second behind the simulation. Both lists are sorted by unit number, so matching them is one walk through the two together. Something in the current snapshot only is drawn where it is.

Snapshots are not shown the moment they arrive, since one that came a few milliseconds late would freeze every unit for a frame and the next would make them jump. They wait for an even beat, one tick apart. A snapshot that misses its beat moves the beat back to when it came. While the last 20 all came at least 4 ms early, the beat creeps forward by at most 3% of a tick at a time. If more than three are waiting, or the tick number jumps, the picture catches up at once.

Shells that land in the same tick are each drawn bursting at a slightly different moment within it, chosen from the shell's number, so that a salvo ripples. The damage still happens on the tick.

### 31.4 How a match opens

Each commander arrives in an armored drop pod. The pod falls for 3.6 seconds trailing fire, brakes with rockets over the last second, and lands 4.2 seconds in. Its four sides then fall open. The camera follows it down and is the player's after 7 seconds. In a match on one computer the simulation is held paused meanwhile. Online the clock runs, and the pods simply land where the commanders already stand.

## 32. The camera

The camera zooms smoothly from a single tank to the whole theatre, and that range is the heart of how the game is played.

| Property | Value |
| --- | --- |
| Lens | 45 degrees from bottom to top |
| Lowest and highest | 10 units above the ground, up to about 1.22 times the map's width |
| Tilt | 45 degrees below level at the lowest, 89 (nearly straight down) at the highest, changing evenly with the logarithm of the height |
| One scroll step | Changes the height by a factor of 1.18, and the move there eases in |
| Zooming | Keeps the point on the ground under the pointer where it is on the screen |
| Panning | 1.2 times the camera's height a second, so it feels the same at every zoom |
| Dragging with the middle button | The ground stays under the pointer |
| Holding Space and moving the mouse | Turns and tilts the view about its middle, from 20 to 89 degrees. Letting go sets it back |

**Precision.** A 20 km map is too wide for 32-bit floating-point positions: units would shake. Positions stay in 64 bits on the processor, and everything sent to the graphics card is measured from the camera. Depth is stored reversed, near at 1 and far at 0, with the far plane at infinity, which spreads the precision evenly over near and far.

**From the screen to the ground.** A click is a line from the eye. To find where it meets uneven ground, cut the line with a level plane at a guessed height, read the ground's height at that point, and cut again at that height. Eight rounds settle it.

## 33. Selecting and giving orders

### 33.1 Selecting

- A press and release within 4 pixels is a click, and picks the nearest of your units within 12 pixels. Anything longer is a box.
- A second click on the same unit within 0.4 seconds picks every unit of that type on the screen.
- **A box means the army.** If it holds any unit that fights, only the fighters are picked, without the commander. Failing that the commander, failing that anything that moves, and only then structures. Shields, escorts and air scouts count as fighters. Engineers and transports do not.
- Shift adds to the selection. Ctrl and a digit saves it as a group, the digit alone picks the group again, and pressing it twice moves the camera there.

### 33.2 What a right-click means

One button covers most orders. What it does depends on what is selected and what is under the pointer. These are tried in order, and the first that fits is given:

1. **Attack-move held** (Alt): attack-move there, whatever is under the pointer.
2. **An enemy**, within 22 pixels: armed units attack it. Selected builders with no gun capture it, if it can be captured. Point defenses and artillery in reach take it as their target. A radar contact counts as an enemy.
3. **One of your finished airfields**, with aircraft selected: land, refuel and repair.
4. **One of your finished transports**, with land units selected: board it. With only factories selected: ferry what they make. With a transport selected and a land unit clicked: pick it up.
5. **Another of your factories**, with a factory selected: help with its queue.
6. **Another of your own units or structures**, with builders selected: *assist* a factory or a silo, and anything with a next tech level while it is being built or upgraded. Assisting means staying for whatever comes next. *Repair* anything else that is unfinished or damaged, which means doing that one thing and stopping.
7. **A wreck, tree or rock** within 16 pixels, with builders selected: reclaim it.
8. **The ground**: move there. For a selected factory, set its rally point.

With nothing selected, a right-click centers the view there.

**Orders that could never be carried out are refused at the click.** When a map loads, the interface works out which parts of each movement grid join up. A destroyer told to attack something deep inland, a ship told to sail ashore, or a tank told to shoot at an aircraft is left out of the order and keeps doing what it was doing. If nobody is left, the order is refused with a line saying why, and the pointer shows it before the click. This is a check in the interface only. The simulation has its own rules for orders that turn out to be impossible.

### 33.3 Modes and modifiers

Other orders have a key that *arms* the next left-click:

| Key | Order | Key | Order |
| --- | --- | --- | --- |
| M | Move, whatever is under the pointer | L | Discharge, or launch a missile |
| F | Attack-move | O | Pause or resume production |
| P | Patrol | U | Upgrade |
| Y | Assist | R | Repair; repeat on a factory; refuel for aircraft |
| J | Formation move | X | Stop |
| I | Attack the ground | K | Clear a factory's queue |
| G | Reclaim: a wreck, tree or rock, or one of your own units | | |

Ctrl with C captures, with U unloads, with L loads, with T teleports, and with K self-destructs.

- **Shift queues.** Any order given with Shift held comes after what the units already have to do. Holding Shift also shows every pending order on the map, and an order's icon can be dragged to move it.
- **Facing.** Hold the button for a quarter of a second on a move and the spot each unit will take appears. Drag at least 12 pixels to choose which way the group faces there.
- **Aircraft spread.** An attack-move given to aircraft becomes a spread attack, so that they arrive across a front and not as one stack. Ground units and ships keep the plain attack-move.
- **Enhancing units are protected.** A new order would throw away what an enhancement has cost so far, so only Stop cancels one. Building work is queued until it is done, and move and attack orders leave the unit out.

### 33.4 Building

A builder's structures come in ten families, each on one key. Pressing the key starts placing the first of the family, and pressing it again goes on to the next. A key whose family has nothing at the level the bar shows, such as Q at T2, takes it from the nearest level that has some, lower levels first:

| Key | Family | Key | Family |
| --- | --- | --- | --- |
| W | Factories and the Rig Yard | A | Artillery and missile launchers |
| E | Extractors and fabricators | Z | Radar, sonar and stealth |
| S | Power generators | C | Shields and missile defenses |
| Q | Storage | V | Airfield and walls |
| D | Point defense, anti-air and torpedo launchers | T | T4 units and T4 artillery |

A factory's units take Q, E, G, T, C, Z, V, B and N by their slot, and the same kind of unit keeps its slot at every tech level. The key above Tab changes which level the bar shows. Holding Shift queues five of a unit.

While a structure is being placed, its ghost is green where it fits and red where it does not. The grid of cells and the reach of its weapons and sensors are drawn round it. A T4 unit covers most of its own site, so the square of ground it takes is drawn over its ghost, with a mark in each corner. Dragging before letting go places a row, and with Shift the row is queued after the builders' other orders. A **template** is a saved group of structures that is placed with one click. The game starts with one: an extractor with four stores round it.

### 33.5 Feedback

Every click shows something at once: a marker on the ground for 0.6 seconds and a line of text naming the order for 1.6. This matters most online, where the order itself takes effect a moment later. Nearly every letter can be moved to another key, and the two swap.

## 34. What the player is told

### 34.1 The screen

| Place | What is there |
| --- | --- |
| Top left | Materiel and energy: stored, capacity, income, what is wanted, and what reclaiming brings in. Turns red when stalling. Hovering breaks it down by kind of unit |
| Under that | The minimap, lettered A to H and numbered 1 to 8. Click to look, right-click to order |
| Under the minimap | Online chat |
| Top middle | Menu, pause, speed and sound |
| Top right | The clock, and each player with their income and army |
| Left edge | The control groups, and quick buttons for factories by kind, with how many stand idle |
| Bottom | The command bar: orders on the left, and tabs for building, the selection, enhancements and templates |
| Bottom left, above the orders | Details of what is selected |

The look is plain square steel panels with a brass line along the top.

### 34.2 Icons

Above an altitude of 1,200 units, models are too small to read and each unit is drawn as an icon. Icons are vector shapes built from three parts:

- **The frame says how it moves.** Squares and rectangles are structures. A flat base with angled sides is a land unit. A bowl under a flat deck is a ship and a cigar is a submarine. Triangles and trapezoids are aircraft.
- **The mark says what it does,** and means the same everywhere. A disc is a gun, an arc ending in a dot is artillery, a chevron up is anti-air, a chevron down is torpedoes, a dome is a shield, a wrench is a builder, and a star is the commander.
- **Bars under it say its tech level,** by count and by color: white, yellow, orange, and red for T4.

The frame is filled with the player's color, the mark is nearly black, and a thin dark line runs round the outside, so that an icon stands out from any ground by at least 3 to 1 in contrast.

### 34.3 Colors

Blue's side has six cool colors, and Red's six warm ones, so that a side reads at a glance, including for players who are color-blind. A switch shows every ally in one shared color. Shields, lasers and beams are always in the side's color.

### 34.4 Alerts

Alerts tell the player what is happening away from the camera. The rule behind them is to be quiet: a line that appears too often stops being read.

| Alert | Quiet time for the same kind | Chimes |
| --- | --- | --- |
| Units under attack | 25 s, by area | Yes |
| Base under attack | 30 s, by area | Yes |
| Factory idle | 45 s | No |
| Running short of materiel or energy | 45 s | No |
| Storage full | 90 s | No |
| Structure finished (150 materiel or more) | Merged into one line | No |
| Enemy strategic launch, or T4 artillery begun or finished | None | Its own warning |

An area is 1,500 units across either way. An attack that goes on keeps its quiet time running, so a long fight is one alert. Alerts of a kind within 4 seconds become one line with a count. At most four lines show, each for 8 seconds, and there is at most one chime every 10 seconds. Tab jumps the camera to the latest alert and then back through the last eight.

Some waste lasts, and gets a line that stays until it ends: storage full for 10 seconds, and factories or engineers idle for 30. Clicking the line selects them. The commander has an alarm of its own, which plays at most every 30 seconds.

A strategic launch warns every player on every side, wherever it happens.

### 34.5 The end of a match

The summary says who won and how long it took. For each player it gives units and materiel destroyed and lost, the largest army and the average income, with a graph of any of these over the match. Watchers of AI matches and replays get the same figures live, and can look through any player's eyes.

### 34.6 Access

Interface size, panning speed, keys and the loudness of each kind of sound can all be changed. Alerts can be read out by a screen reader, and a key reads out the state of the match. In the browser the menus are mirrored into the page as real buttons and sliders for screen readers.

## 35. Drawing

The game has no image or model files for its world. Every unit, tree, texture and effect is made by code when the program starts.

### 35.1 A frame

Drawing goes straight to the graphics card through one common interface to Vulkan, Metal, DirectX 12, WebGPU and WebGL2. Each frame has a pass for shadows that units cast on each other, a main pass with four samples a pixel where the card allows, and a pass for the interface. The order of the main pass matters:

1. The ground, near blocks and then far ones.
2. The sky, and the dark beyond the map's edge, where no ground was drawn.
3. Marks on the ground: craters, scorches, tracks.
4. Shadows of units and structures, flattened onto the ground along the sunlight.
5. Units, structures and scenery: near models, then simpler distant ones.
6. Water, over everything beneath it.
7. Wakes on the water.
8. Fire, then smoke over it, then light from both added on top.
9. Shield domes.
10. The selection box, and then the interface.

All copies of a shape are drawn with one call, and anything out of view is left out before it reaches the card.

### 35.2 Models

A model is built from simple solids: boxes, wings, turrets, tubes, domes. Each vertex carries a material (team trim, hull, metal, light, panel or glass) and how its part moves (spins, swings as a leg, recoils, reaches as an arm, opens as a door, rolls as a track), so that the shader can animate a shape without a new model. How each faction's models should look is in [§25.4](#254-look-and-sound) and [faction-design.md](faction-design.md).

A model is drawn at one of four levels, chosen by its size on the screen: whole, without its small parts (below about 32 pixels), as a few boxes, and last as a dot. Above the icon altitude the icon is drawn over it.

Movement is worked out from the snapshots:

- Vehicles lie along the slope, squat as they speed up, lean in turns, and rock from their own guns, all through one damped spring at about 1.6 swings a second. Tracks crawl at the speed the vehicle moves, each side at its own.
- Walkers step so that the planted foot stays still on the ground. At most 2.5 strides a second: a faster one takes longer strides.
- Ships ride the swell, lift their bows with speed and heel in turns.
- Guns kick back and flash for 0.3 seconds.

### 35.3 The ground

The ground is a grid of height samples, cut into blocks of 16 by 16 cells. Each block is drawn at the coarsest of five levels of detail (every sample, or every 2nd, 4th, 8th or 16th) that keeps it within half a pixel of its true height. Heights blend smoothly towards the next level, so nothing pops. Where a block meets a coarser one, the extra points along the edge are laid on the coarser block's straight line, so no cracks open. The coast is always at full detail.

The color of a point is chosen from the land itself: grass by height and dampness, bare earth and gravel in patches, rock where it is steep, broken stone at the foot of slopes, and sand along the water. Each has a pattern made from noise at start-up. Hill shadows, how open each point is to the sky, dampness and distance to the shore are worked out once when the map loads, since the sun does not move.

A map's **climate** (temperate, arid, volcanic, tropical, winter or salt) is one table of colors for its ground, water, sky and light.

Out of sight, ground is drawn at 18% of its brightness. Zoomed out, sight is lit up a little as well, so that it reads as bright bubbles on a dark map.

Under a finished structure the drawn ground is graded level. The simulation's heights do not change.

### 35.4 Water

Water is a flat sheet with its waves drawn by light alone. Each pixel's slope is a sum of four long swells, which move at the speed deep water gives waves of their length, and two drifting copies of a texture of small waves:

```
speed of a wave = sqrt(9.8 * 2π / length)        lengths 95, 61, 38 and 24 units
```

- **Depth.** Each color fades with depth at its own rate, red first, so that shallows are clear and the deep is blue.
- **Reflection.** The sky is mirrored more at a low angle.
- **Foam.** A line laps at the water's edge, and bands roll in towards the beach, both placed by the distance to the shore.

Weak hardware gets two swells and one wave texture.

### 35.5 Battle

Effects are made from snapshots alone: a shot that was there and is gone has landed, a unit that was there and is now a wreck has died. Each effect is a set of short-lived puffs that grow, fade and drift, and there is a fixed limit on how many exist at once, so that a great battle cannot stop the frame.

- **A blast is drawn as wide as the damage it does.** Players learn distances from it.
- Each faction's shots and blasts have a shape of their own: one heavy streak, a pearl in a ring, or a pair of needles.
- Units smoke and then burn as they lose health, fall as burning wrecks from the sky, and sink bow first. Oil on the water marks a wreck below it.
- Domes are shells of hexagonal plates. A hit sends a ring across them, plates go out as the shield wears down, and it breaks up in a flash.
- The largest guns shake the view a little, close up only.

### 35.6 Keeping it fast

The target is 60 frames a second on a laptop's built-in graphics at 1080p in a large late fight, which is 16.7 ms a frame: about 40% for the ground, 35% for units and effects, 15% for water and 10% for the rest. Low quality, which drops the second layer of most patterns, and bloom, which is off at first, are the two switches. [frame-budget.md](frame-budget.md) has the method and measurements.

## 36. Sound and music

There are no sound files. Every sound is made as it plays, from sine tones, filtered noise and envelopes.

### 36.1 The battlefield

**Beds** are sounds that go on: builders' beams, factories, the sea, ships under way, engines, aircraft, and the hum or throb of the other two factions' drives. Each grows with how much of it is in view, sits left or right by where it is on the screen (never more than 60% to one side), and fades out as the camera climbs.

**One-shots** are guns, impacts, explosions, missiles leaving and shields being struck. To keep a battle from becoming a wall of noise:

- At most 16 play at once, and the oldest small one gives way.
- Each tick starts at most 4 guns, 3 impacts, 3 deaths, 2 missiles and 2 lasers, the heaviest and nearest kept and made slightly louder for the rest.
- Artillery reports are at least 1.4 seconds apart.

Three things are heard across the whole map: a commander's explosion, a strategic missile striking, and the warning of a launch. The two explosions turn everything else down while they last.

### 36.2 The score

The music is generated too, at 80 beats a minute in D minor. It moves between two four-chord phrases, two bars a chord, and picks the next phrase at random:

```
home:  Dm(add9)  B♭maj7  F(add9)  C(add9)
away:  Gm9       B♭maj7  Asus4    A7          always followed by home
```

Soft bell notes from the chord drift over it. How fierce the fighting *that the player can see* is decides what joins in:

```
store  += shots + 3 * units lost + 60 * great explosions        (and it fades away over 5 s)
target  = 1 - exp(-(store / 5) / 9)
heat moves towards target: in about 2 s going up, 12 s coming down
```

A plucked bass comes in from a heat of 0.12, low drums from 0.4, and a bowed line from 0.55. They leave in the opposite order. At its fullest the score is about as loud as the sea.

# Part VIII. Online, storage and testing

## 37. Online play

### 37.1 Lockstep through a relay

Every player's computer runs the whole match. All that crosses the network is orders, a few hundred bytes a second for each player, however large the armies are. A small server, the **relay**, sits in the middle. It knows nothing about the game's rules. It keeps the time and puts the orders in order.

```
relay, every 100 ms:
    close turn N: all orders that arrived since turn N-1,
                  by player number, then in the order each player sent them
    store the turn, and send it to everyone

each game:
    run tick N only once turn N has come
    drop from each order any unit its sender does not own
    apply the orders, exactly as every other game does
```

The delay between a click and its effect is the trip to the relay and back, plus up to one turn. A distant player never slows the others down: their orders just land in a later turn.

The ownership check is needed because the simulation trusts the unit numbers it is given. It is a pure function of the world, so every game drops the same units.

A game that has fallen behind, unlike in a match alone, must catch up. With one or two turns waiting it runs one tick. With more it runs all but one of them, up to 50 at once.

### 37.2 Staying the same

Every 100 ticks each game sends its checksum and the relay compares them.

- **They agree.** The relay says so, and each game keeps a copy of its world at that tick.
- **They differ.** Every game goes back to its last agreed copy, asks for the turns since, and plays them again. That mends anything that went wrong once on one machine.
- **They still differ.** Then the games truly play the match differently, which is a bug. Everyone is shown "Out of sync".

All players must run the same build. The version number ends in a hash of the simulation's source and data, and the relay turns away a game whose version differs.

### 37.3 When a player drops out

| Event | What happens |
| --- | --- |
| Nothing heard for 5 seconds | The player counts as gone |
| Gone for more than 2 seconds | The match pauses for everyone, and says who it waits for |
| Gone for 60 seconds, or 3 minutes in all over the match | The match goes on, and an AI takes over their units |
| They come back | They are sent the turns they missed, play through them quickly, and get their units back |
| A computer 3 seconds behind | The clock slows, to half speed at most |
| A computer 10 seconds behind | The match waits for it |

The AI takeover is itself an entry in a turn, so every game starts running the same AI on the same tick and nothing more needs to be sent. A player is recognized by a token given when they joined, so reloading the page or restarting the game gets the seat back. Orders are numbered, so one sent twice around a drop counts once.

### 37.4 Getting into a match

- **The lobby.** One screen sets up any match, alone or online: a row for each seat (a person, or an AI with a level and a strategy), factions, the map, the starts and the rules. Online, the host changes the match and everyone is then no longer ready. It starts when every seat is filled and everyone is ready, after 3 seconds.
- **Friends** join by a link.
- **Quick Match** pairs two people who are looking, on a map picked at random. Both have 30 seconds to accept. Strangers are given two-word names by the server, and typed chat between them is off until a player turns it on.
- **A rematch** keeps the players, swaps the sides and adds one to the seed.

Chat and map pings ("look here", "attack here", "help here") go through the relay beside the match. They are in no turn and no replay, so they cannot affect it. Matches are kept for 30 days and then deleted.

### 37.5 Watching a match

Anyone with a match's watch link can see it, before it starts, while it is played, or after. Players are not offered the link yet: a switch in `data/site.toml` turns that on.

- **Watchers are 3 minutes behind.** They see both sides, so a player could use the link to cheat. The relay therefore never sends a watcher a turn until 1,800 more have been played, whatever they ask for. The delay is counted in turns, so a paused match does not catch up with it. When the match is over, the rest is sent at once.
- **A watcher's game runs the match** as a player's does, from the same turns, as fast as it can until it has caught up. It sends nothing into the match, and nobody waits for it. It can pause and go faster, but not go back, other than to the start.
- **It checks itself** against the checksums the players agreed on, and says so if it has parted from them.
- The players see how many are watching, and at most 200 can. Watchers get no chat.

### 37.6 Results, accounts and ratings

The relay cannot tell who won, as it plays nothing. From the tick a match is decided, each game tells it the result, and the relay records it once those still there agree.

| Result | When |
| --- | --- |
| Played | The games agree on who won, or on a draw |
| Left | One side left for good, so the other won. If both did, the first to go lost |
| Unfinished | Someone left in the first two minutes, or both sides dropped within 10 seconds of each other. Nobody won |
| Disputed | The games said different things. Nobody won |

**Accounts** are built but switched off, by another switch in `data/site.toml`. With them on, a player may sign in with Google or Discord to keep a history of their online matches and get a rating. Nothing else needs an account. The site keeps only a scrambled form of the ID those services give, and picks the account's name from its own word lists.

**Ratings** use the Glicko-2 method, which keeps three numbers for each player: a rating (1,500 at first), how unsure it is (350 at first, never below 45), and how erratic the player's results are. Only Quick Match and its rematches count, between two signed-in players, and at most five times a day for the same two, because friends could lose to each other on purpose. Ratings do not decide who meets whom. The public list shows players with five rated matches or more who have not left it.

[online-play.md](online-play.md) has the protocol in detail.

## 38. Replays and saved matches

There are two ways to store a match, and they are good at different things.

| | Replay | Saved match |
| --- | --- | --- |
| Holds | The settings and every order | The whole state at one moment |
| To reach a moment | Play the match up to it | Open it |
| In a newer version of the game | Plays only with the same unit data, and may come out differently | Opens where it can, and goes on under the new rules |
| Used for | Watching, sharing, finding bugs | Going on later |

### 38.1 Replays

```
header:    format, game version, hash of the unit data, seed, map, starts,
           players a side, fog, each player's name, team and faction
ticks:     (tick, orders) for each tick that had any
checksums: one for every 100 ticks
end:       last tick, final checksum, result
```

The file is this as JSON, compressed with gzip. A replay refuses to play with different unit data. Different *code* is not refused, but the checksums show the first moment at which the match was no longer the one recorded.

**Moving about in a replay.** Going back means starting from an earlier copy of the world. Copies are kept every 100 ticks as the replay plays. When there are too many (20 on the desktop, 10 in the browser), every other one is dropped and the spacing doubles, so a match of any length keeps about the same number. To reach a tick, start from the nearest copy before it and play on.

Every match that lasts 30 seconds or more is kept as a replay. The newest 100 stay, and any the player stars stay for good. A replay can be shared: it is uploaded, and gets a page of its own with a picture drawn from its orders.

### 38.2 Saved matches

A save holds the world, what each AI is thinking, the campaign script's state, and orders not yet given to a tick. The rule is strict: **a match that goes on from a save must reach the same checksums as if it had never stopped.** So every field that can affect a later tick has to be saved, including ones that look like caches.

What the settings can make again (the ground, the unit data, the campaign level) is left out and put back from a fresh start of the same match. The game saves by itself every two minutes, and online matches are not saved.

## 39. The website and its server

The game is compiled to WebAssembly and published at one address together with the relay. The site, the relay and shared replays are one small program on Cloudflare's network:

- **The pages**: the front page, the lobby, the watch page, the ratings page (off for now), a page for each online match to watch, the unit database, the scenarios, the map editor and the privacy page. The unit database and the scenarios are written by the game from its own data, so that they cannot disagree with it.
- **One object for each match**: its connections, clock and log of turns. Each order-bearing turn is stored as it closes, so a match survives the server restarting, which happens each time the site is published.
- **Single objects** for the list of open matches, Quick Match, accounts and ratings ([§37.6](#376-results-accounts-and-ratings)), the world tally (units built and destroyed across all matches), crash reports and daily counts of visitors.

The site needs no account, and keeps what it stores about a player as small as it can. The privacy page lists all of it. Anything that changes what is sent or stored must change the privacy page too. Adding to the server means keeping the two copies of its messages, one in each language, in step.

[server/README.md](../server/README.md) covers running and publishing it, and [website-seo.md](website-seo.md) covers the pages.

## 40. Testing

A game where every match can be replayed exactly can be tested in ways others cannot. These are as much part of the design as the rules are.

| Check | What it does | What it catches |
| --- | --- | --- |
| **Rule tests** | Hundreds of small worlds, each with a few units and an expected outcome | A mechanic that changed |
| **Determinism** | The same matches on four kinds of computer and in WebAssembly, with every checksum compared | Anything that differs between machines |
| **Checksum coverage** | Changes one field of the world at a time and expects the checksum to change | State that could drift unseen |
| **Save test** | Saves in the middle of a match and compares what follows with the match that never stopped | A field left out of saves |
| **Soak** | Many AI matches from start to finish, each then played again from its orders | Matches that never end, slow ticks, replays that differ |
| **Match-wide rules** | Thirteen rules checked after every tick of every soak | Broken states that no single test looks for |
| **Fuzzing** | AI matches with about 12 random orders a minute added for each player, some of them nonsense | Crashes, and orders nobody thought of |
| **Balance tests** | Duels measured against the targets ([§30](#30-the-balance-model)) | A stat that drifted |
| **Online tests** | Real games through a real relay, with lost and delayed connections | Matches that fall out of step |
| **Browser tests** | Whole matches in three browsers, and a check for uneven frames | Trouble only the browser has |

Some of the match-wide rules: no unit has more health than its most; stores stay between empty and full; a unit only turns into what it can upgrade to; only aircraft leave the map, and for no more than 60 seconds; a decided result does not change; and **no weapon sits loaded for 20 seconds with an enemy it can certainly hit well within its reach.**

A failure always names the seed, the tick and the rule, which is enough to play the match again to that moment. [fuzzing.md](fuzzing.md) has the full list.

# Appendices

## Appendix A: Unit tables

These tables are written from `data/units.toml` by `scripts/design_tables.py`. Do not edit them by hand.

How to read them:

- **Work** is the build time, in points of build power times seconds: 240 takes a factory with build power 20 twelve seconds ([§8](#8-building)).
- **Speed** is in units a second, at the Garrison Corps' tempo. Other factions' fighting units are scaled from these numbers ([§25.1](#251-tempo)).
- **Turning** is in degrees a second, and after a stroke the smallest circle it can turn in, as a radius. Without one it can turn on the spot. An aircraft's is at its top speed.
- **Hits** says what a weapon can be aimed at. "Surface" is anything on the ground or the water.
- **Damage** is for each shot. For a volley, multiply by its shots. **Turret** is degrees a second, and blank for a weapon that needs no turning.
- **Radius** is the body that shots, blasts and paths meet. **Room** is half the length a unit is drawn, and what a formation leaves for it.
- **Cells a side** is the width of the square a structure stands on, in cells of 20 units.
- A weapon with a faction in brackets is what that faction's copy carries in place of the unit's own.

<!-- design tables: units (scripts/design_tables.py writes what follows) -->

### A.1 Mobile units

**Builders**

| Unit | Tier | Factions | Materiel | Energy | Work | Health | Speed | Turning | Radius | Room | Moves | Sight | Other sensors |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Command Rig | 1 | all | 2,000 | 10,000 | 1 | 18,000 | 36 | 90 | 16 | 16 | land and seabed | 485 | deep scan 480 |
| Engineer | 1 | all | 52 | 260 | 260 | 135 | 36 | 45 / 30 | 9 | 9 | hover | 385 |  |
| Engineer (T2) | 2 | all | 125 | 624 | 624 | 360 | 36 | 52 / 37 | 11 | 14 | hover | 480 |  |
| Combat Engineer | 2 | all | 202 | 895 | 895 | 1,080 | 62 | 90 / 37 | 11 | 14.5 | land | 480 | radar 880 |
| Engineer (T3) | 3 | all | 312 | 1,560 | 1,560 | 813 | 36 | 71 / 43 | 13 | 18 | hover | 580 |  |
| Field Rig | 3 | all | 1,427 | 17,125 | 9,786 | 16,013 | 30.5 | 120 | 14 | 20 | land and seabed | 485 | deep scan 320 |

**Land units**

| Unit | Tier | Factions | Materiel | Energy | Work | Health | Speed | Turning | Radius | Room | Moves | Sight | Other sensors |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Light Walker | 1 | all | 24 | 120 | 144 | 151 | 130 | 163 | 7 | 7 | land | 335 |  |
| Light Artillery | 1 | all | 48 | 240 | 288 | 601 | 58 | 73 / 30 | 9 | 9 | land | 385 |  |
| Mobile Anti-Air | 1 | all | 59 | 295 | 236 | 615 | 72 | 90 / 30 | 9 | 9 | land | 385 |  |
| Land Scout | 1 | all | 12 | 60 | 72 | 40 | 144 | 180 / 20 | 6 | 6 | land | 695 | radar 880 |
| Medium Tank | 1 | all | 40 | 200 | 240 | 420 | 72 | 90 / 30 | 9 | 9 | land | 385 |  |
| Heavy Tank | 2 | all | 120 | 600 | 720 | 1,381 | 62 | 90 / 37 | 11 | 16.5 | land | 480 |  |
| Mobile Flak | 2 | all | 141 | 708 | 708 | 978 | 62 | 90 / 37 | 11 | 15 | land | 480 |  |
| Assault Hovercraft | 2 | all | 240 | 1,200 | 1,440 | 2,666 | 72 | 105 / 43 | 13 | 16 | hover | 415 |  |
| Mobile Missile Launcher | 2 | all | 180 | 900 | 1,080 | 1,218 | 58 | 84 / 37 | 11 | 16.5 | land | 650 |  |
| Grenadier Walker | 2 | all | 144 | 720 | 864 | 1,181 | 62 | 90 | 10 | 17 | land | 555 |  |
| Mobile Shield Generator | 2 | all | 214 | 873 | 640 | 138 | 62 | 90 / 37 | 11 | 13 | land | 480 |  |
| Mallet | 2 | Garrison | 180 | 900 | 1,080 | 2,615 | 58 | 84 / 37 | 11 | 16 | land | 480 |  |
| Mobile Heavy Artillery | 3 | all | 480 | 2,400 | 2,880 | 1,300 | 58 | 114 / 43 | 13 | 23 | land | 580 |  |
| Azimuth | 3 | Directorate | 480 | 2,400 | 2,880 | 1,632.8 | 58 | 114 / 43 | 13 | 22.5 | land | 580 |  |
| Bulwark | 3 | Garrison | 536 | 2,680 | 3,216 | 106 | 61 | 120 / 43 | 13 | 23 | land | 580 |  |
| Heavy Walker | 3 | Garrison, Directorate | 360 | 1,800 | 2,160 | 4,292 | 61 | 120 | 13 | 20 | land | 580 |  |
| Siege Walker | 3 | all | 720 | 3,600 | 4,320 | 11,191 | 43 | 85 | 15 | 23 | land | 520 |  |
| Shear | 3 | Breakers | 216 | 1,080 | 1,296 | 1,634 | 110 | 216 | 10 | 19 | land | 505 |  |
| Maul | 3 | Breakers | 360 | 1,800 | 2,160 | 4,403 | 61 | 120 | 13 | 23 | land | 580 |  |
| Sextant | 3 | Directorate | 423 | 2,124 | 2,124 | 2,934 | 61 | 120 | 13 | 23.5 | land | 580 |  |
| Rampart | 4 | Garrison | 8,000 | 40,000 | 48,000 | 36,912 | 46 | 90 / 267 | 80 | 80 | land | 580 |  |
| Courser | 4 | Breakers | 7,200 | 36,000 | 43,200 | 38,716 | 92 | 181 / 300 | 90 | 90 | hover | 580 |  |
| Isobath | 4 | Directorate | 7,200 | 36,000 | 43,200 | 83,867 | 61 | 120 / 260 | 78 | 78 | land and seabed | 580 |  |
| Cleaver | 4 | Breakers | 8,000 | 40,000 | 48,000 | 104,172 | 61 | 120 / 300 | 90 | 90 | land | 580 |  |
| Drophammer | 4 | Garrison | 8,000 | 40,000 | 48,000 | 80,346 | 46 | 90 / 300 | 90 | 90 | land | 580 |  |

**Ships and submarines**

| Unit | Tier | Factions | Materiel | Energy | Work | Health | Speed | Turning | Radius | Room | Moves | Sight | Other sensors |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Frigate | 1 | all | 283 | 2,820 | 1,578 | 3,027 | 121 | 60 / 47 | 14 | 20 | ship | 640 | radar 1,600, sonar 320 |
| Attack Submarine | 1 | all | 315 | 2,523 | 1,410 | 1,286 | 121 | 60 / 40 | 12 | 17 | submarine | 640 | sonar 1,200 |
| Destroyer | 2 | all | 1,598 | 10,657 | 7,947 | 10,600 | 104 | 55 / 67 | 20 | 31 | ship | 640 | radar 800, sonar 720 |
| Cruiser | 2 | all | 1,660 | 14,939 | 7,426 | 4,610 | 96 | 51 / 67 | 20 | 29 | ship | 640 | radar 3,040, sonar 2,400 |
| Escort Corvette | 2 | Garrison | 1,334 | 13,343 | 5,721 | 1,488 | 104 | 55 / 67 | 20 | 25 | ship | 640 | sonar 720 |
| Torpedo Boat | 2 | Garrison, Breakers | 787 | 6,308 | 3,535 | 3,040 | 121 | 64 / 67 | 20 | 24 | ship | 640 | sonar 1,440 |
| Cutter | 2 | Breakers | 959 | 6,394 | 4,768 | 3,893 | 144 | 76 / 67 | 20 | 27 | ship | 640 | radar 800 |
| Fathom | 2 | Directorate | 620 | 4,974 | 2,787 | 2,635.38 | 146.3 | 77 / 67 | 20 | 23 | submarine | 640 | sonar 1,309 |
| Battleship | 3 | all | 6,530 | 40,489 | 23,310 | 90,314 | 72 | 27 / 153 | 46 | 46 | ship | 1,000 | radar 960, sonar 400 |
| Battlecruiser | 3 | all | 5,303 | 45,449 | 21,380 | 33,000 | 108 | 41 / 153 | 46 | 46 | ship | 1,000 | radar 960, sonar 400 |
| Strategic Missile Submarine | 3 | all | 12,503 | 200,054 | 26,322 | 4,085 | 96 | 36 / 50 | 15 | 36 | submarine | 1,000 | sonar 1,200 |
| Zenith | 3 | Directorate | 2,973 | 25,478 | 11,986 | 18,077 | 96 | 36 / 153 | 46 | 46 | ship | 1,000 | radar 3,671, sonar 400 |
| Dreadnought | 4 | Garrison | 9,000 | 45,000 | 54,000 | 110,012 | 50 | 19 / 377 | 113 | 113 | ship | 1,000 |  |
| Meridian | 4 | Directorate | 9,000 | 45,000 | 54,000 | 110,012 | 58 | 22 / 350 | 105 | 105 | submarine | 1,000 |  |

**Aircraft**

| Unit | Tier | Factions | Materiel | Energy | Work | Health | Speed | Turning | Radius | Room | Moves | Sight | Other sensors |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Air Scout | 1 | all | 37 | 532 | 183 | 31 | 338 | 80 | 10 | 10 | air | 840 | radar 1,280, sonar 560 |
| Interceptor | 1 | all | 34 | 1,489 | 373 | 445 | 260 | 270 | 10 | 10 | air | 550 |  |
| Attack Bomber | 1 | all | 104 | 2,399 | 587 | 489 | 200 | 180 | 10 | 10 | air | 640 | radar 880 |
| Light Air Transport | 1 | all | 120 | 4,800 | 800 | 500 | 200 | 90 | 22 | 24 | air | 640 |  |
| Gunship | 2 | all | 114 | 2,272 | 846 | 1,590 | 258 | 90 | 12 | 15 | air | 495 |  |
| Fighter-Bomber | 2 | Garrison, Breakers | 403 | 14,127 | 3,087 | 1,687 | 300 | 270 | 12 | 15 | air | 640 | radar 1,280 |
| Torpedo Bomber | 2 | all | 118 | 3,242 | 725 | 1,248 | 300 | 90 | 12 | 16 | air | 640 | sonar 880 |
| Air Transport | 2 | all | 415 | 16,580 | 3,316 | 1,810 | 300 | 90 | 34 | 42 | air | 495 |  |
| Plumb | 2 | Directorate | 301 | 9,660 | 1,968 | 1,687 | 300 | 270 | 12 | 15 | air | 640 | radar 1,280 |
| Spy Plane | 3 | all | 195 | 7,500 | 900 | 2,125 | 676 | 80 | 12 | 20 | air | 1,280 | radar 1,920, deep scan 560 |
| Air Superiority Fighter | 3 | all | 546 | 62,163 | 5,214 | 3,520 | 520 | 340 | 12 | 22 | air | 660 |  |
| Strategic Bomber | 3 | all | 936 | 96,150 | 6,410 | 6,400 | 400 | 70 | 12 | 31 | air | 640 | radar 1,280 |
| Heavy Gunship | 3 | Garrison, Directorate | 699 | 30,260 | 3,371 | 9,600 | 200 | 60 | 12 | 23 | air | 660 |  |
| Heavy Air Transport | 3 | all | 1,625 | 60,916 | 6,092 | 9,800 | 400 | 80 | 48 | 58.5 | air | 660 |  |
| Adze | 3 | Breakers | 699 | 30,260 | 3,371 | 2,400 | 300 | 120 | 12 | 25 | air | 660 |  |
| Ecliptic | 4 | Directorate | 4,662 | 478,850 | 31,923 | 52,826 | 320 | 70 | 27 | 27 | air | 640 | radar 1,280 |

**Ammunition**

| Missile | Materiel | Energy | Work |
| --- | --- | --- | --- |
| Tactical Missile | 250 | 3,600 | 2,400 |
| Strategic Missile | 12,000 | 1,500,000 | 450,000 |
| Strategic Interceptor | 3,600 | 360,000 | 259,200 |

### A.2 Structures

| Structure | Tier | Factions | Materiel | Energy | Work | Health | Cells a side | Sight | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Land Factory | 1 | all | 172 | 1,502 | 215 | 4,005 | 4 | 385 | becomes Land Factory (T2) |
| Materiel Extractor | 1 | all | 37 | 365 | 61 | 405 | 1 | 385 | +2 materiel a second, uses 2 energy a second, on a deposit, becomes Materiel Extractor (T2) |
| Power Generator | 1 | all | 73 | 735 | 122 | 585 | 1 | 385 | +20 energy a second |
| Materiel Storage | 1 | all | 200 | 1,500 | 250 | 795 | 1 | 385 | stores 500 materiel |
| Point Defense | 1 | all | 154 | 1,230 | 154 | 1,755 | 1 | 385 |  |
| Radar | 1 | all | 80 | 720 | 80 | 15 | 1 | 400 | radar 2,160, uses 10 energy a second, becomes Radar (T2) |
| Geothermal Plant | 1 | all | 160 | 800 | 400 | 1,785 | 3 | 385 | +100 energy a second, on a vent |
| Air Factory | 1 | all | 144 | 1,642 | 205 | 4,005 | 4 | 385 | becomes Air Factory (T2) |
| Anti-Air Turret | 1 | all | 156 | 1,559 | 195 | 4,485 | 1 | 385 |  |
| Energy Storage | 1 | all | 250 | 1,200 | 200 | 495 | 1 | 385 | stores 10,000 energy |
| Naval Factory | 1 | all | 240 | 1,198 | 240 | 4,485 | 6 | 640 | on water, becomes Naval Factory (T2) |
| Sonar | 1 | all | 150 | 1,250 | 125 | 405 | 1 | 400 | sonar 3,630, uses 20 energy a second, on water, becomes Sonar (T2) |
| Torpedo Launcher | 1 | all | 253 | 2,025 | 283 | 3,124 | 1 | 640 | sonar 720, on water |
| Wall Section | 1 | all | 3 | 20 | 15 | 495 | 1 | 40 |  |
| Land Factory (T2) | 2 | all | 1,307 | 10,384 | 2,132 | 7,975 | 4 | 480 | becomes Land Factory (T3) |
| Shield Generator | 2 | all | 558 | 5,579 | 1,069 | 203 | 3 | 480 |  |
| Tactical Missile Launcher | 2 | all | 838 | 4,190 | 838 | 875 | 1 | 480 |  |
| Tactical Missile Defense | 2 | all | 280 | 3,200 | 400 | 978 | 1 | 480 |  |
| Stealth Field Generator | 2 | all | 360 | 5,400 | 664 | 257 | 3 | 480 | uses 25 energy a second |
| Materiel Extractor (T2) | 2 | all | 943 | 5,700 | 943 | 2,007 | 1 | 480 | +6 materiel a second, uses 10.4 energy a second, on a deposit, becomes Materiel Extractor (T3) |
| Materiel Fabricator | 2 | all | 200 | 4,000 | 500 | 360 | 1 | 480 | +1 materiel a second, uses 100 energy a second |
| Air Factory (T2) | 2 | all | 923 | 18,068 | 2,308 | 7,975 | 4 | 480 | becomes Air Factory (T3) |
| Flak Cannon | 2 | all | 480 | 4,797 | 647 | 11,576 | 1 | 480 |  |
| Land Factory (T2 Support) | 2 | all | 451 | 3,730 | 933 | 3,962 | 4 | 480 | needs its headquarters, becomes Land Factory (T3 Support) |
| Air Factory (T2 Support) | 2 | all | 488 | 7,654 | 1,148 | 3,962 | 4 | 480 | needs its headquarters, becomes Air Factory (T3 Support) |
| Power Generator (T2) | 2 | all | 595 | 6,000 | 1,090 | 2,521 | 3 | 480 | +262 energy a second |
| Radar (T2) | 2 | all | 287 | 5,742 | 1,244 | 51 | 1 | 480 | radar 3,724, uses 141 energy a second, becomes Deep Scan Array |
| Point Defense (T2) | 2 | all | 393 | 2,748 | 491 | 2,715 | 1 | 480 |  |
| Airfield | 2 | all | 175 | 2,100 | 350 | 463 | 3 | 480 |  |
| Artillery Installation | 2 | all | 1,900 | 13,585 | 1,600 | 7,049 | 1 | 480 |  |
| Naval Factory (T2) | 2 | all | 1,948 | 9,740 | 3,117 | 16,001 | 6 | 640 | on water, becomes Naval Factory (T3) |
| Naval Factory (T2 Support) | 2 | all | 992 | 4,960 | 1,804 | 7,975 | 6 | 640 | on water, needs its headquarters, becomes Naval Factory (T3 Support) |
| Sonar (T2) | 2 | all | 545 | 13,080 | 1,417 | 772 | 1 | 480 | sonar 6,534, uses 100 energy a second, on water, becomes Sonar (T3) |
| Torpedo Launcher (T2) | 2 | all | 831 | 6,922 | 1,244 | 11,634 | 1 | 640 | sonar 720, on water |
| Strategic Missile Launcher | 3 | all | 16,500 | 412,500 | 25,000 | 3,995 | 3 | 580 |  |
| Strategic Missile Defense | 3 | all | 7,500 | 105,000 | 5,841 | 3,782 | 3 | 580 |  |
| Land Factory (T3) | 3 | all | 4,802 | 43,607 | 11,040 | 16,014 | 4 | 580 |  |
| Deep Scan Array | 3 | all | 2,400 | 30,000 | 2,400 | 106 | 1 | 600 | radar 11,172, deep scan 4,000, uses 2,000 energy a second |
| Rig Yard | 3 | all | 2,703 | 27,029 | 3,691 | 10,004 | 4 | 580 |  |
| Materiel Extractor (T3) | 3 | all | 4,491 | 30,900 | 2,807 | 7,035 | 1 | 580 | +18 materiel a second, uses 54 energy a second, on a deposit |
| Materiel Fabricator (T3) | 3 | all | 4,000 | 120,000 | 5,000 | 5,974 | 3 | 580 | +16 materiel a second, uses 1,600 energy a second |
| Air Factory (T3) | 3 | all | 3,751 | 91,149 | 11,004 | 16,014 | 4 | 580 |  |
| SAM Launcher | 3 | all | 576 | 5,764 | 1,009 | 4,984 | 1 | 580 |  |
| Land Factory (T3 Support) | 3 | all | 964 | 7,765 | 2,142 | 8,024 | 4 | 580 | needs its headquarters |
| Air Factory (T3 Support) | 3 | all | 1,118 | 25,164 | 2,368 | 8,024 | 4 | 580 | needs its headquarters |
| Power Generator (T3) | 3 | all | 4,458 | 79,300 | 9,390 | 9,014 | 4 | 580 | +3,432 energy a second |
| Heavy Artillery Installation | 3 | all | 76,000 | 1,424,000 | 121,400 | 15,024 | 4 | 580 |  |
| Naval Factory (T3) | 3 | all | 9,041 | 42,824 | 20,556 | 25,982 | 6 | 1,000 | on water |
| Naval Factory (T3 Support) | 3 | all | 1,672 | 8,360 | 8,208 | 16,014 | 6 | 1,000 | on water, needs its headquarters |
| Sonar (T3) | 3 | all | 1,771 | 42,497 | 4,604 | 1,449 | 1 | 600 | sonar 11,761, uses 500 energy a second, on water |
| Heavy Point Defense | 3 | all | 1,544 | 13,586 | 1,544 | 8,115 | 1 | 580 |  |
| Heavy Shield Generator | 3 | all | 1,808 | 30,135 | 2,739 | 517 | 3 | 580 |  |
| Bombard | 4 | Garrison | 120,000 | 2,248,000 | 191,700 | 49,400 | 8 | 580 | uses 10,296 energy a second |
| Isochrone | 4 | Directorate | 120,000 | 2,248,000 | 191,700 | 49,400 | 8 | 580 | uses 10,296 energy a second |
| Riveter | 4 | Breakers | 120,000 | 2,248,000 | 191,700 | 49,400 | 8 | 580 | uses 10,296 energy a second |

### A.3 Weapons

| Unit | Weapon | Hits | Reach | Reload, s | Damage | Blast | Shot speed | Scatter | Turret | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Command Rig | gun | surface | 440 | 0.7 | 70 |  | 800 |  | 469 |  |
| Light Walker | gun | surface | 210 | 0.5 | 10.8 |  | 420 |  | 900 |  |
| Light Artillery | gun | surface | 298 to 595 | 5 | 186.5 | 11 | 280 | 20 | 39 | artillery |
| Point Defense | gun | surface | 496 | 0.3 | 68.7 |  | 910 |  | 516 |  |
| Interceptor | gun | aircraft | 500 | 1 | 48.9 |  | 1,800 |  |  | fixed to the nose, within 30 degrees |
| Attack Bomber | bomb | surface | 800 | 5 | 410 | 27 | 200 |  |  |  |
| Attack Bomber (Breakers) | bomb | surface | 800 | 5 | 196 | 27 | 200 |  |  | 4 shots over 0.8 s |
| Anti-Air Turret | gun | aircraft | 800 | 0.7 | 69 |  | 900 |  | 180 |  |
| Mobile Anti-Air | gun | aircraft | 640 | 1 | 20.4 |  | 900 |  | 180 |  |
| Frigate | gun | surface | 607 | 1.7 | 122.5 |  | 600 | 4 | 760 |  |
| Frigate | gun | aircraft | 960 | 1 | 23.8 |  | 900 |  | 180 |  |
| Frigate (Breakers) | gun | surface | 540 | 0.9 | 77.8 |  | 600 | 22 | 760 |  |
| Attack Submarine | torpedo | ships and submarines | 404 | 4 | 214 |  | 300 |  |  |  |
| Attack Submarine | gun | surface | 404 | 1 | 22.7 |  | 600 |  | 844 |  |
| Attack Submarine (Directorate) | torpedo | ships and submarines | 500 | 6 | 321 |  | 300 |  |  |  |
| Torpedo Launcher | torpedo | ships and submarines | 698 | 4 | 468 |  | 300 |  |  |  |
| Land Scout | gun | surface | 210 | 1 | 7.1 |  | 530 |  | 900 |  |
| Medium Tank | gun | surface | 350 | 1 | 30 |  | 640 |  | 826 |  |
| Medium Tank (Directorate) | laser | surface | 350 | 1.6 | 44.6 |  | at once |  | 826 |  |
| Heavy Tank | gun | surface | 438 | 1.2 | 102.9 |  | 800 |  | 695 |  |
| Heavy Tank (Directorate) | laser | surface | 438 | 1.2 | 92.6 |  | at once |  | 695 |  |
| Tactical Missile Launcher | tactical missile | surface | 5,120 | 15 | 12,507 | 11 | 320 |  |  | flies 60 high |
| Gunship | gun | surface | 448 | 0.3 | 22.5 |  | 820 | 4 |  |  |
| Gunship (Breakers) | gun | surface | 330 | 0.3 | 30 |  | 820 | 4 |  |  |
| Flak Cannon | flak | aircraft | 1,000 | 0.8 | 145 | 70 | 400 | 40 | 180 |  |
| Mobile Flak | flak | aircraft | 800 | 0.5 | 38 | 80 | 400 | 60 | 180 |  |
| Point Defense (T2) | gun | surface | 992 | 1.7 | 175 | 4 | 1,810 | 2 | 516 |  |
| Artillery Installation | gun | surface | 1,000 to 2,300 | 20 | 2,235 | 30 | 551 | 50 | 9 | 1,000 energy a shot, artillery |
| Fighter-Bomber | bomb | surface | 1,200 | 10 | 1,242.9 | 30 | 300 |  |  |  |
| Fighter-Bomber | gun | aircraft | 600 | 1 | 174 |  | 1,800 |  |  | fixed to the nose, within 35 degrees |
| Destroyer | 2 × gun | surface | 1,255 | 4 | 439 | 7 | 600 | 3 | 547 |  |
| Destroyer | gun | aircraft | 1,200 | 1.4 | 15.5 |  | 900 |  | 180 |  |
| Destroyer | torpedo | ships and submarines | 814 | 4 | 190 |  | 300 |  |  |  |
| Cruiser | tactical missile | surface | 448 to 2,986 | 10 | 450 | 11 | 320 |  |  | 4 shots over 4 s, flies 400 high, artillery, fires by itself |
| Cruiser | gun | surface | 1,255 | 4 | 213.7 |  | 600 | 10 | 529 |  |
| Cruiser | missile | aircraft | 1,400 | 2 | 200 | 80 | 900 |  | 180 | 8 shots over 1 s, homes in |
| Cruiser (Breakers) | gun | surface | 1,255 | 4 | 213.7 |  | 600 | 10 | 529 |  |
| Cruiser (Breakers) | flak | aircraft | 1,200 | 0.5 | 351 | 100 | 1,200 | 60 | 180 |  |
| Torpedo Bomber | torpedo | ships and submarines | 840 | 10 | 233 |  | 300 |  |  | 5 shots over 0.5 s, fixed to the nose, within 10 degrees |
| Torpedo Launcher (T2) | torpedo | ships and submarines | 1,443 | 1 | 218.6 |  | 300 |  |  |  |
| Assault Hovercraft | gun | surface | 438 | 1.6 | 152.3 |  | 800 | 4 | 652 |  |
| Mobile Missile Launcher | tactical missile | surface | 263 to 1,314 | 5 | 378.1 | 11 | 320 |  |  | flies 40 high, artillery, fires by itself |
| Grenadier Walker | gun | surface | 529 | 2 | 168.8 | 17 | 440 | 10 | 738 |  |
| Combat Engineer | gun | surface | 438 | 0.5 | 14.9 |  | 800 |  | 695 |  |
| Torpedo Boat | torpedo | ships and submarines | 814 | 0.8 | 126 |  | 300 |  |  |  |
| Cutter | gun | surface | 753 | 2 | 322 |  | 600 |  | 635 |  |
| Fathom | torpedo | submarines | 740 | 0.8 | 109.23 |  | 300 |  |  |  |
| Air Transport | gun | surface | 448 | 0.5 | 9.4 |  | 820 |  |  |  |
| Mallet | gun | surface | 438 | 6 | 974.6 |  | 800 |  | 681 |  |
| Plumb | bomb | surface | 1,200 | 10 | 1,520 | 11 | 300 |  |  |  |
| Strategic Missile Launcher | strategic missile | surface | 20,480 | 10 | 615 | 800 | 250 |  |  | 90,314 more within 600, flies 2,000 high |
| Field Rig | gun | surface | 440 | 1 | 302.8 |  | 800 |  | 500 |  |
| Air Superiority Fighter | gun | aircraft | 600 | 1 | 1,070 |  | 1,800 |  |  | fixed to the nose, within 40 degrees |
| Strategic Bomber | bomb | surface | 1,800 | 8 | 5,200 | 40 | 400 |  |  |  |
| Heavy Gunship | gun | surface | 560 | 0.4 | 143.4 |  | 1,020 | 6 |  |  |
| Heavy Gunship | gun | aircraft | 600 | 1.3 | 18.4 |  | 900 |  |  |  |
| SAM Launcher | missile | aircraft | 1,200 | 1.4 | 850 |  | 900 |  | 180 | homes in |
| Heavy Artillery Installation | gun | surface | 3,000 to 16,500 | 13.3 | 11,191 | 44 | 1,180 | 175 | 3 | 16,000 energy a shot, artillery, arc as high as 0.62 of the distance |
| Mobile Heavy Artillery | gun | surface | 417 to 1,666 | 14.2 | 882.2 | 40 | 469 | 60 | 28 | stands still 1 s first, artillery |
| Azimuth | tactical missile | surface | 379 to 1,515 | 14.2 | 277 | 11 | 320 |  |  | 4 shots over 2 s, stands still 1 s first, flies 40 high, artillery, fires by itself |
| Battleship | gun | surface | 2,990 | 13.5 | 4,400 | 15 | 1,500 | 6 | 238 | lobbed, sits 28 ahead of the middle |
| Battleship | gun | surface | 2,990 | 13.5 | 4,400 | 15 | 1,500 | 6 | 238 | lobbed, fires with the main weapon, sits 10 ahead of the middle |
| Battleship | gun | surface | 2,990 | 13.5 | 4,400 | 15 | 1,500 | 6 | 238 | lobbed, fires with the main weapon, faces astern, sits 31 behind the middle |
| Battleship | gun | aircraft | 1,440 | 1.7 | 96.5 |  | 900 |  | 180 |  |
| Battleship (Breakers) | gun | surface | 2,990 | 3.4 | 1,108 | 15 | 1,500 | 6 | 238 | lobbed, sits 28 ahead of the middle |
| Battleship (Breakers) | gun | surface | 2,990 | 3.4 | 1,108 | 15 | 1,500 | 6 | 238 | lobbed, fires with the main weapon, sits 10 ahead of the middle |
| Battleship (Breakers) | gun | surface | 2,990 | 3.4 | 1,108 | 15 | 1,500 | 6 | 238 | lobbed, fires with the main weapon, faces astern, sits 31 behind the middle |
| Battleship (Breakers) | gun | aircraft | 1,440 | 1.7 | 96.5 |  | 900 |  | 180 |  |
| Battlecruiser | laser | surface | 1,586 | 2 | 1,304 |  | at once |  | 278 | sits 27 ahead of the middle |
| Battlecruiser | laser | surface | 1,586 | 2 | 1,304 |  | at once |  | 278 | faces astern, sits 31 behind the middle |
| Battlecruiser | torpedo | ships and submarines | 921 | 10 | 199 |  | 300 |  |  |  |
| Strategic Missile Submarine | strategic missile | surface | 10,240 | 10 | 615 | 800 | 250 |  |  | 90,314 more within 600, flies 2,000 high |
| Strategic Missile Submarine | tactical missile | surface | 5,120 | 10 | 1,800 | 11 | 320 |  |  | flies 60 high, fires by itself |
| Heavy Walker | gun | surface | 525 | 0.3 | 70.7 |  | 950 |  | 619 |  |
| Siege Walker | gun | surface | 578 | 4 | 1,453.3 | 11 | 960 |  | 511 |  |
| Shear | gun | surface | 315 | 0.5 | 89.8 |  | 630 |  | 900 |  |
| Heavy Point Defense | gun | surface | 1,448 | 0.7 | 279.3 | 4 | 2,650 | 3 | 516 |  |
| Heavy Air Transport | gun | surface | 560 | 0.5 | 8.5 |  | 1,020 |  |  |  |
| Heavy Air Transport | gun | aircraft | 600 | 0.1 | 7.7 |  | 900 |  |  |  |
| Maul | gun | surface | 525 | 1.4 | 338.7 |  | 950 |  | 619 |  |
| Zenith | tactical missile | surface | 541 to 3,606 | 10 | 780 | 11 | 320 |  |  | 8 shots over 4 s, flies 400 high, artillery, fires by itself |
| Zenith | gun | aircraft | 1,440 | 1.7 | 96.5 |  | 900 |  | 180 |  |
| Sextant | gun | aircraft | 960 | 2.5 | 771 |  | 900 |  | 180 |  |
| Adze | gun | surface | 560 | 0.5 | 966 |  | 1,020 | 6 |  | fixed to the nose, within 15 degrees |
| Adze | gun | aircraft | 600 | 1.3 | 18.4 |  | 900 |  |  |  |
| Bombard | gun | surface | 3,000 to 29,000 | 60 | 17,000 | 250 | 1,564 | 100 | 3 | artillery, passes through shields, arc as high as 0.62 of the distance |
| Isochrone | gun | surface | 3,000 to 29,000 | 60 | 5,670 | 60 | 1,564 |  | 3 | 9 shells at 300, 7 shells at 200, 5 shells at 110, 3 shells at 30, artillery, arc as high as 0.62 of the distance |
| Riveter | gun | surface | 3,000 to 29,000 | 4 | 7,000 | 30 | 1,564 | 175 | 3 | 2 shots over 0.2 s, artillery, arc as high as 0.62 of the distance |
| Rampart | 6 × gun | surface | 446 to 1,783 | 14.2 | 2,993.7 | 50 | 485 | 60 | 25 | stands still 5 s first, artillery |
| Rampart | flak | aircraft | 1,088 | 0.3 | 94.9 | 80 | 400 | 60 | 180 |  |
| Dreadnought | 2 × gun | surface | 3,406 | 9.1 | 1,643.9 | 15 | 1,500 | 6 | 94 | 4 shots over 0.4 s, lobbed |
| Dreadnought | flak | aircraft | 1,640 | 0.3 | 108.4 | 80 | 400 | 60 | 180 |  |
| Meridian | 2 × laser | surface | 3,406 | 0.3 | 216.8 |  | at once |  | 105 |  |
| Meridian | gun | aircraft | 1,640 | 0.3 | 108.4 |  | 900 |  | 180 |  |
| Ecliptic | bomb | surface | 1,800 | 8 | 4,163.6 | 40 | 400 |  |  | 5 shots over 0.5 s |
| Courser | 4 × gun | surface | 717 | 1 | 405.3 | 30 | 1,310 |  | 141 |  |
| Courser | gun | aircraft | 1,088 | 0.3 | 85.8 |  | 900 |  | 180 |  |
| Isobath | 3 × laser | surface | 594 | 0.3 | 351.2 |  | at once |  | 140 |  |
| Isobath | gun | aircraft | 1,088 | 0.3 | 185.9 |  | 900 |  | 180 |  |
| Cleaver | 2 × gun | surface | 773 | 3 | 6,542.8 |  | 1,410 |  | 123 |  |
| Cleaver | gun | aircraft | 1,088 | 0.3 | 230.9 |  | 900 |  | 180 |  |
| Drophammer | gun | surface | 759 | 3 | 5,963.9 | 60 | 1,390 |  | 114 |  |
| Drophammer | flak | aircraft | 1,088 | 0.3 | 105.2 | 80 | 400 | 60 | 180 |  |

### A.4 Flight, shields, defenses and the rest

**Flight.** Fuel is in seconds of flight, and the slowest speed is what it turns at.

| Aircraft | Height | Fuel | Flies on past its target | Slowest | Notes |
| --- | --- | --- | --- | --- | --- |
| Air Scout | 308 | 500 |  |  |  |
| Interceptor | 264 | 300 | 200 | 150 |  |
| Attack Bomber | 264 | 400 | 640 | 200 |  |
| Light Air Transport | 198 | 600 |  |  | hovers |
| Gunship | 198 | 400 |  |  | hovers |
| Fighter-Bomber | 352 | 500 | 400 |  |  |
| Torpedo Bomber | 240 | 600 | 400 |  |  |
| Air Transport | 198 | 600 |  |  | hovers |
| Plumb | 352 | 500 | 400 |  | dives to 120 to let go |
| Spy Plane | 440 | 1,500 |  |  |  |
| Air Superiority Fighter | 352 | 1,000 | 300 | 130 |  |
| Strategic Bomber | 352 | 1,500 | 1,000 | 360 |  |
| Heavy Gunship | 198 | 800 |  |  | hovers |
| Heavy Air Transport | 199 | 800 |  |  | hovers |
| Adze | 198 | 800 | 700 | 200 |  |
| Ecliptic | 352 | 1,500 | 1,000 | 290 |  |

**Shields.** Regeneration and upkeep are a second, and a fallen dome is back after its recharge.

| Unit | Radius | Height | Health | Regeneration | Recharge, s | Energy |
| --- | --- | --- | --- | --- | --- | --- |
| Shield Generator | 260 | 260 | 13,020 | 186 | 20 | 30 |
| Escort Corvette | 400 | 150 | 8,738 | 80 | 20 | 80 |
| Mobile Shield Generator | 170 | 170 | 2,984 | 55 | 20 | 80 |
| Bulwark | 201 | 201 | 8,201 | 151 | 20 | 220 |
| Heavy Walker | 25 | 25 | 707 | 20 | 20 | 25 |
| Heavy Shield Generator | 440 | 440 | 36,000 | 200 | 20 | 400 |

**Missile and torpedo defenses.**

| Unit | Stops | Reach | Reload, s | Launchers |
| --- | --- | --- | --- | --- |
| Tactical Missile Defense | tactical missiles | 620 | 1.8 | 1 |
| Destroyer | torpedoes | 600 | 10 | 1 |
| Cruiser | tactical missiles | 620 | 1.8 | 2 |
| Torpedo Boat | torpedoes | 600 | 3.3 | 1 |
| Strategic Missile Defense | strategic missiles | 1,800 | from its stock | 1 |
| Battleship | tactical missiles | 620 | 1.8 | 2 |
| Battlecruiser | tactical missiles | 620 | 1.8 | 1 |
| Battlecruiser | torpedoes | 600 | 10 | 1 |
| Zenith | tactical missiles | 620 | 1.8 | 1 |

**Missile stocks.**

| Unit | Holds at most |
| --- | --- |
| Tactical Missile Launcher | 6 |
| Strategic Missile Launcher | 5 |
| Strategic Missile Defense | 7 |
| Strategic Missile Submarine | 3 |

**Transports.** How many of one size fit alone.

| Transport | Small | Medium | Large |
| --- | --- | --- | --- |
| Light Air Transport | 6 | 2 | 1 |
| Air Transport | 14 | 6 | 3 |
| Heavy Air Transport | 28 | 12 | 6 |

**Explosions on death.**

| Unit | Damage | Radius | When |
| --- | --- | --- | --- |
| Command Rig | 18,000 | 300 | always |
| Materiel Fabricator | 360 | 100 | only while running |
| Power Generator (T2) | 2,521 | 100 | always |
| Field Rig | 16,013 | 200 | always |
| Materiel Fabricator (T3) | 5,974 | 200 | only while running |
| Power Generator (T3) | 9,014 | 200 | always |

**Stealth Field Generator**: hides what is within 480 from radar and sonar, and shows 8 false contacts within 620.

**Airfield**: room for 4 T1 aircraft (a T2 one takes two places, and a T3 one four). Each mends 500 health a second for 30 energy a second.

### A.5 Enhancements

| Rig | Slot | Enhancement | Needs | Materiel | Energy | Work | Gives |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Command Rig | weapons | Heavy Cannon |  | 252 | 7,565 | 252 | reach 600, damage 140 |
| Command Rig | fabrication | T2 Fabrication Pack |  | 858 | 22,511 | 1,072 | build power 42, builds tier 2, +2,000 health, +10 health a second |
| Command Rig | fabrication | T3 Fabrication Pack | T2 Fabrication Pack | 757 | 15,769 | 2,649 | build power 90, builds tier 3, +3,000 health, +20 health a second |
| Command Rig | systems | Damage Control |  | 543 | 16,277 | 543 | +1,500 health, +40 health a second |
| Command Rig | systems | Field Shield |  | 4,469 | 218,575 | 4,080 | shield of 19,000, radius 30, +30 a second, back in 20 s, 250 energy a second |
| Command Rig | systems | Area Shield |  | 1,557 | 44,477 | 1,557 | shield of 5,000, radius 200, +60 a second, back in 20 s, 200 energy a second |
| Command Rig | systems | Signature Suppression |  | 905 | 19,473 | 1,112 | +2,000 health, hidden from radar for 50 energy a second |
| Command Rig | systems | Onboard Reactor |  | 7,222 | 252,776 | 4,044 | +14 materiel a second, +2,500 energy a second |
| Field Rig | weapons | Long Barrel |  | 202 | 7,608 | 852 | reach 700, blast 40 |
| Field Rig | weapons | Capacitor Bank |  | 127 | 5,677 | 640 | reload 0.5 s |
| Field Rig | fabrication | Rapid Fabricator |  | 201 | 12,669 | 1,053 | build power 90 |
| Field Rig | systems | Sensor Mast |  | 221 | 7,382 | 1,107 | sight 900, deep scan 1,600 |
| Field Rig | systems | Field Shield |  | 6,144 | 307,807 | 22,118 | shield of 26,000, radius 30, +50 a second, back in 20 s, 500 energy a second |
| Field Rig | systems | Area Shield | Field Shield | 4,695 | 483,873 | 14,483 | shield of 52,000, radius 200, +150 a second, back in 20 s, 1,000 energy a second |
| Field Rig | systems | Onboard Reactor |  | 6,667 | 133,331 | 12,444 | +10 materiel a second, +1,000 energy a second |

### A.6 Who builds what

| Builder | Build power | Builds |
| --- | --- | --- |
| Command Rig | 10 | Land Factory, Materiel Extractor, Power Generator, Materiel Storage, Energy Storage, Point Defense, Radar, Shield Generator, Tactical Missile Launcher, Tactical Missile Defense, Stealth Field Generator, Strategic Missile Launcher, Strategic Missile Defense, Rig Yard, Geothermal Plant, Materiel Fabricator, Materiel Fabricator (T3), Air Factory, Naval Factory, Anti-Air Turret, Airfield, Flak Cannon, SAM Launcher, Materiel Extractor (T2), Power Generator (T2), Radar (T2), Point Defense (T2), Land Factory (T2 Support), Air Factory (T2 Support), Materiel Extractor (T3), Power Generator (T3), Deep Scan Array, Land Factory (T3 Support), Air Factory (T3 Support), Artillery Installation, Heavy Artillery Installation, Naval Factory (T2 Support), Naval Factory (T3 Support), Sonar, Torpedo Launcher, Sonar (T2), Sonar (T3), Torpedo Launcher (T2), Wall Section, Heavy Point Defense, Heavy Shield Generator, Rampart, Drophammer, Courser, Cleaver, Isobath, Dreadnought, Meridian, Ecliptic, Bombard, Isochrone, Riveter |
| Engineer | 5 | Land Factory, Materiel Extractor, Power Generator, Materiel Storage, Energy Storage, Point Defense, Radar, Geothermal Plant, Air Factory, Naval Factory, Anti-Air Turret, Sonar, Torpedo Launcher, Wall Section |
| Land Factory | 20 | Engineer, Light Walker, Light Artillery, Mobile Anti-Air, Land Scout, Medium Tank |
| Air Factory | 20 | Engineer, Air Scout, Interceptor, Attack Bomber, Light Air Transport |
| Naval Factory | 20 | Engineer, Frigate, Attack Submarine |
| Land Factory (T2) | 42 | Engineer, Engineer (T2), Light Walker, Light Artillery, Heavy Tank, Mobile Anti-Air, Mobile Flak, Assault Hovercraft, Mobile Missile Launcher, Land Scout, Medium Tank, Grenadier Walker, Mobile Shield Generator, Combat Engineer, Mallet |
| Tactical Missile Launcher | 80 | Tactical Missile |
| Engineer (T2) | 12 | Land Factory, Materiel Extractor, Power Generator, Materiel Storage, Energy Storage, Point Defense, Shield Generator, Tactical Missile Launcher, Tactical Missile Defense, Radar, Stealth Field Generator, Geothermal Plant, Materiel Fabricator, Air Factory, Naval Factory, Anti-Air Turret, Airfield, Flak Cannon, Materiel Extractor (T2), Power Generator (T2), Radar (T2), Point Defense (T2), Land Factory (T2 Support), Air Factory (T2 Support), Artillery Installation, Naval Factory (T2 Support), Sonar, Torpedo Launcher, Sonar (T2), Torpedo Launcher (T2), Wall Section |
| Air Factory (T2) | 49 | Engineer, Engineer (T2), Air Scout, Interceptor, Attack Bomber, Gunship, Fighter-Bomber, Plumb, Torpedo Bomber, Light Air Transport, Air Transport |
| Land Factory (T2 Support) | 42 | Engineer, Engineer (T2), Light Walker, Light Artillery, Heavy Tank, Mobile Anti-Air, Mobile Flak, Assault Hovercraft, Mobile Missile Launcher, Land Scout, Medium Tank, Grenadier Walker, Mobile Shield Generator, Combat Engineer, Mallet |
| Air Factory (T2 Support) | 49 | Engineer, Engineer (T2), Air Scout, Interceptor, Attack Bomber, Gunship, Fighter-Bomber, Plumb, Torpedo Bomber, Light Air Transport, Air Transport |
| Naval Factory (T2) | 90 | Engineer, Engineer (T2), Frigate, Attack Submarine, Destroyer, Cruiser, Escort Corvette, Torpedo Boat, Fathom, Cutter |
| Naval Factory (T2 Support) | 90 | Engineer, Engineer (T2), Frigate, Attack Submarine, Destroyer, Cruiser, Escort Corvette, Torpedo Boat, Fathom, Cutter |
| Combat Engineer | 12 | Land Factory, Air Factory, Naval Factory, Point Defense, Point Defense (T2), Anti-Air Turret, Flak Cannon, Shield Generator, Tactical Missile Defense, Torpedo Launcher, Torpedo Launcher (T2), Artillery Installation, Tactical Missile Launcher, Radar, Radar (T2), Sonar, Sonar (T2), Stealth Field Generator, Wall Section |
| Strategic Missile Launcher | 1,500 | Strategic Missile |
| Strategic Missile Defense | 1,080 | Strategic Interceptor |
| Land Factory (T3) | 90 | Engineer, Engineer (T2), Engineer (T3), Light Walker, Light Artillery, Heavy Tank, Mobile Anti-Air, Mobile Flak, Assault Hovercraft, Mobile Missile Launcher, Mobile Heavy Artillery, Land Scout, Medium Tank, Grenadier Walker, Mobile Shield Generator, Combat Engineer, Heavy Walker, Siege Walker, Azimuth, Bulwark, Shear, Maul, Mallet, Sextant |
| Engineer (T3) | 30 | Land Factory, Materiel Extractor, Power Generator, Materiel Storage, Energy Storage, Point Defense, Shield Generator, Tactical Missile Launcher, Tactical Missile Defense, Strategic Missile Launcher, Strategic Missile Defense, Radar, Stealth Field Generator, Rig Yard, Geothermal Plant, Materiel Fabricator, Materiel Fabricator (T3), Air Factory, Naval Factory, Anti-Air Turret, Airfield, Flak Cannon, SAM Launcher, Materiel Extractor (T2), Power Generator (T2), Radar (T2), Point Defense (T2), Land Factory (T2 Support), Air Factory (T2 Support), Materiel Extractor (T3), Power Generator (T3), Deep Scan Array, Land Factory (T3 Support), Air Factory (T3 Support), Artillery Installation, Heavy Artillery Installation, Naval Factory (T2 Support), Naval Factory (T3 Support), Sonar, Torpedo Launcher, Sonar (T2), Sonar (T3), Torpedo Launcher (T2), Wall Section, Heavy Point Defense, Heavy Shield Generator, Rampart, Drophammer, Courser, Cleaver, Isobath, Dreadnought, Meridian, Ecliptic, Bombard, Isochrone, Riveter |
| Rig Yard | 90 | Field Rig |
| Field Rig | 60 | Land Factory, Materiel Extractor, Power Generator, Materiel Storage, Energy Storage, Point Defense, Shield Generator, Tactical Missile Launcher, Tactical Missile Defense, Strategic Missile Launcher, Strategic Missile Defense, Radar, Stealth Field Generator, Rig Yard, Geothermal Plant, Materiel Fabricator, Materiel Fabricator (T3), Air Factory, Naval Factory, Anti-Air Turret, Airfield, Flak Cannon, SAM Launcher, Materiel Extractor (T2), Power Generator (T2), Radar (T2), Point Defense (T2), Land Factory (T2 Support), Air Factory (T2 Support), Materiel Extractor (T3), Power Generator (T3), Deep Scan Array, Land Factory (T3 Support), Air Factory (T3 Support), Artillery Installation, Heavy Artillery Installation, Naval Factory (T2 Support), Naval Factory (T3 Support), Sonar, Torpedo Launcher, Sonar (T2), Sonar (T3), Torpedo Launcher (T2), Wall Section, Heavy Point Defense, Heavy Shield Generator |
| Air Factory (T3) | 120 | Engineer, Engineer (T2), Engineer (T3), Air Scout, Interceptor, Attack Bomber, Gunship, Fighter-Bomber, Plumb, Torpedo Bomber, Spy Plane, Air Superiority Fighter, Strategic Bomber, Heavy Gunship, Light Air Transport, Air Transport, Heavy Air Transport, Adze |
| Land Factory (T3 Support) | 90 | Engineer, Engineer (T2), Engineer (T3), Light Walker, Light Artillery, Heavy Tank, Mobile Anti-Air, Mobile Flak, Assault Hovercraft, Mobile Missile Launcher, Mobile Heavy Artillery, Land Scout, Medium Tank, Grenadier Walker, Mobile Shield Generator, Combat Engineer, Heavy Walker, Siege Walker, Azimuth, Bulwark, Shear, Maul, Mallet, Sextant |
| Air Factory (T3 Support) | 120 | Engineer, Engineer (T2), Engineer (T3), Air Scout, Interceptor, Attack Bomber, Gunship, Fighter-Bomber, Plumb, Torpedo Bomber, Spy Plane, Air Superiority Fighter, Strategic Bomber, Heavy Gunship, Light Air Transport, Air Transport, Heavy Air Transport, Adze |
| Naval Factory (T3) | 150 | Engineer, Engineer (T2), Engineer (T3), Frigate, Attack Submarine, Destroyer, Cruiser, Escort Corvette, Battleship, Battlecruiser, Strategic Missile Submarine, Torpedo Boat, Fathom, Cutter, Zenith |
| Naval Factory (T3 Support) | 150 | Engineer, Engineer (T2), Engineer (T3), Frigate, Attack Submarine, Destroyer, Cruiser, Escort Corvette, Battleship, Battlecruiser, Strategic Missile Submarine, Torpedo Boat, Fathom, Cutter, Zenith |
| Strategic Missile Submarine | 1,080 | Strategic Missile |

<!-- design tables: end -->

## Appendix B: Constants

Numbers in the rules themselves, read from the simulation's source by the same script. "A tick" is a tenth of a second.

<!-- design tables: constants (scripts/design_tables.py writes what follows) -->

**The ground and the grids**

| What | Value | In the code |
| --- | --- | --- |
| Side of a terrain cell | 20 units | `TERRAIN_CELL_UNITS` |
| Cells along a pathfinding sector | 64 | `SECTOR_CELLS` |
| Largest map | 81,920 units across | `MAX_MAP_UNITS` |
| Spatial grid's cell | 8 units | `SPATIAL_CELL_UNITS` |
| Visibility grid's cell | 80 units | `VISIBILITY_CELL_UNITS` |
| Water deep enough for ships | 10 units | `NAVAL_DEPTH_UNITS` |
| Depth of the open sea | 50 units | `SEA_DEPTH_UNITS` |
| Gravity | 401/4096 units a tick, each tick | `GRAVITY_RAW` |

**Finding a way and moving**

| What | Value | In the code |
| --- | --- | --- |
| Flow fields built at most | 8 a tick | `MAX_FIELD_BUILDS_PER_TICK` |
| Flow fields kept at most | 4,096 | `MAX_CACHED_FIELDS` |
| A chase looks for a new route every | 10 ticks, 1 s | `REROUTE_INTERVAL_TICKS` |
| Radius from which a unit needs wide routes | 46 units | `WIDE_UNIT_RADIUS` |
| How far ahead a unit looks to steer round friends | 20 ticks, 2 s | `LOOK_AHEAD_TICKS` |
| Spacing in a land formation | 5 halves of its widest unit's room | `FORMATION_SPACING_RADII` |
| Spacing in an air formation | 3 times its widest unit's room | `AIR_FORMATION_SPACING_RADII` |
| Rally stops a factory holds | 16 | `MAX_RALLY_STOPS` |

**Fighting**

| What | Value | In the code |
| --- | --- | --- |
| Weapons look for a target every | 5 ticks, 0.5 s | `TARGET_SEARCH_INTERVAL` |
| A target whose shot is blocked is passed over for | 50 ticks, 5 s | `BLOCKED_TARGET_TICKS` |
| Height of a lobbed shell's arc | 400 thousandths of the distance | `ARC_PERMILLE` |
| Highest arc | 3,000 units | `ARC_HEIGHT_MAX_UNITS` |
| A flak shell bursts by itself after | 60 ticks, 6 s | `FLAK_MAX_TICKS` |
| Highest veteran rank | 5 | `MAX_RANK` |
| Health a rank adds | 100 thousandths | `RANK_HEALTH_PERMILLE` |
| Self-destruct counts down | 50 ticks, 5 s | `SELF_DESTRUCT_TICKS` |

**Sight**

| What | Value | In the code |
| --- | --- | --- |
| Sight is worked out again every | 5 ticks, 0.5 s | `VISION_REFRESH_TICKS` |
| A cloaked unit is seen within | 100 units | `CLOAK_REVEAL_UNITS` |

**Building and reclaiming**

| What | Value | In the code |
| --- | --- | --- |
| Health a site starts with | 10 thousandths | `SITE_STARTING_HEALTH_PERMILLE` |
| An engineer's arms unfold in | 5 ticks, 0.5 s | `ENGINEER_ARM_TICKS` |
| Materiel reclaimed by a point of build power | 2 a second | `RECLAIM_MASS_PER_POWER` |
| Energy reclaimed by a point of build power | 10 a second | `RECLAIM_ENERGY_PER_POWER` |
| Materiel in a wreck, of what the unit cost | 900 thousandths, before the next row | `WRECK_MASS_PERMILLE` |
| And of that, by the unit's tier, T1 to T4 | 900, 800, 700, 600 thousandths | `WRECK_TECH_PERMILLE` |
| What is left of that in a wreck that sank | 600 thousandths | `WRECK_SUNK_PERMILLE` |
| A tree | 1 materiel | `TREE_MASS` |
| and | 20 energy | `TREE_ENERGY` |
| A rock | 5 materiel a unit of its radius | `ROCK_MASS_PER_RADIUS` |
| A patrolling builder looks for work within | 300 units | `PATROL_SEARCH_RADIUS_UNITS` |

**Aircraft and transports**

| What | Value | In the code |
| --- | --- | --- |
| An aircraft goes to refuel with this much left | 20% | `REFUEL_SHARE_PERCENT` |
| Landing takes | 30 ticks, 3 s | `LANDING_TICKS` |
| A transport picks up from within | 40 units | `BOARDING_REACH_UNITS` |

<!-- design tables: end -->

## Appendix C: Glossary

| Word | Meaning |
| --- | --- |
| **Adjacency** | The bonus a structure gives to one it touches ([§9](#9-adjacency)) |
| **Assist** | To stay with something and lend it build power ([§8.2](#82-builders)) |
| **Attack-move** | To go somewhere, stopping to fight what comes in reach |
| **Blip** | A radar contact: a place and a kind of movement, with no name |
| **Blueprint** | The data for one kind of unit or structure |
| **Broadside** | Several turrets that fire as one |
| **Build power** | How much work a builder or factory does in a second ([§8.1](#81-build-power)) |
| **Checksum** | A number worked out from the whole state of a match, to tell whether two copies are the same ([§4.4](#44-the-checksum)) |
| **Command** | One thing a player or AI tells the simulation to do |
| **Command Rig** | The commander's name in the unit data |
| **Deposit, vent** | Places on the map where extractors and geothermal plants can stand |
| **Desync** | Two computers playing one match that no longer agree ([§37.2](#372-staying-the-same)) |
| **Discharge** | The commander's shot that spends stored energy ([§21.1](#211-discharge)) |
| **Director** | The script that plays the enemy in a campaign level |
| **Flow field** | A map of arrows leading every unit in a region to one place ([§13](#13-finding-a-way-flow-fields)) |
| **Headquarters, support factory** | The factory that opens a tier, and the cheaper ones that depend on it ([§10.2](#102-tiers-headquarters-and-support)) |
| **Invariant** | A rule that must hold on every tick of every match ([§40](#40-testing)) |
| **Line unit** | The ordinary fighting unit of its tier, against which others are measured |
| **Lockstep** | Online play in which every computer runs the same ticks with the same orders ([§37](#37-online-play)) |
| **Materiel** | The scarcer of the two resources. `mass` in the code |
| **Phase** | How many units a player had before this one, used to spread work fairly over ticks |
| **Portal** | An open stretch of the border between two pathfinding sectors |
| **Salvo** | Several shots from one trigger pull |
| **Sector** | A square of 64 by 64 cells, the unit of pathfinding |
| **Silo** | A launcher that builds its missiles and stores them |
| **Snapshot** | A picture of the world after a tick, as one viewer may see it ([§31.2](#312-snapshots)) |
| **Soak** | Many AI matches played in a row to look for trouble |
| **Stall** | To want more of a resource than there is, which slows all work |
| **Tempo** | The one number that makes a faction quicker or slower ([§25.1](#251-tempo)) |
| **Tick** | One step of the simulation, a tenth of a second |
| **Time to kill** | How long a unit takes to destroy a copy of itself |
| **Turn** | (Online) the orders for one tick |
| **Upkeep** | Energy a structure uses all the time it works |
