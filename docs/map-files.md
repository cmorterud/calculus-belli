# Map files

A map file is a small TOML file that names a kind of map and its settings. The game generates
the map from it with whole-number math, so the same file makes the same map on every machine,
fair to every start. The named maps that come with the game are map files themselves:
[`data/maps/saddleback.toml`](../data/maps/saddleback.toml),
[`stillwater.toml`](../data/maps/stillwater.toml) and
[`scattered_isles.toml`](../data/maps/scattered_isles.toml) name a kind for the generator, and
[`caldera.toml`](../data/maps/caldera.toml), [`sunken_road.toml`](../data/maps/sunken_road.toml),
[`lantern_atoll.toml`](../data/maps/lantern_atoll.toml), [`whetstone.toml`](../data/maps/whetstone.toml),
[`dovetail.toml`](../data/maps/dovetail.toml), [`hoarfrost_sound.toml`](../data/maps/hoarfrost_sound.toml)
and [`saltreach.toml`](../data/maps/saltreach.toml) are hand-shaped: they lay their
ground out themselves, stroke by stroke (see [Hand-shaped maps](#hand-shaped-maps) below).

## The map editor

The easy way to make a hand-shaped map is the editor at <https://calculusbelli.com/#map-editor>
(**Map editor** on the home page). It writes these files: draw hills, ridges, water and the rest on
the map, and everything on one side appears on the other. It opens and downloads `.toml` map files,
so a map can go back and forth between it and a text editor; comments in the file are lost on the
way. Maps made there are kept in the browser, and **Share** makes a link with the whole map in it.

The picture is the game's own: the page runs the game's map generator (`src/map_editor.rs`), so the
ground, the trees, and where armies cannot go are as they will be in a match.

## Playing one

* **In the browser:** on the setup page pick **Your own map**, then one made in the editor, or a file. The page
  keeps it in the browser's storage, so the game's address (`?map=file`) plays it again after a
  reload. Under **Generate a map**, **Save as a map file** downloads the settings chosen there as
  a map file to keep or change by hand.
* **On the command line:** `cargo run --release -- --map path/to/my_map.toml`. Any `--map` that
  ends in `.toml` is read as a map file.

A file the generator cannot make is refused with what is wrong with it, before the match starts.

## What goes in one

```toml
id = "my_lake"          # a short name: letters, digits, _ and -
name = "My Lake"        # what the game calls it
kind = "central_lake"   # passes, central_lake, islands, or shaped (below)
size_km = 15            # 5, 10, 15, or 20
players = 4             # starts: 2; 4 or 6 at 10 km and up; 8 at 15 km and up
seed = 7                # another seed makes another map of the same kind
resources = "rich"      # sparse, normal, or rich: deposits and vents
reclaim = "some"        # none, some, or lots: rock fields and woods
terrain = "hilly"       # flat, hilly, or rugged
water = "lots"          # central_lake and islands only: some or lots
# climate = "winter"    # the look: temperate, arid, volcanic, tropical, winter, or salt; temperate if left out
# valleys = 3           # passes only: 1, 3, or 5 (1 or 3 at 5 km); 3 if left out (1 at 5 km)
```

The matches a map offers follow from `players`: 2 starts hold a 1v1, 4 a 2v2, 6 a 3v3 and 8 a
4v4, and a map for more than four holds a 2v2 as well. The checks are `MapSettings::from_file` in `crates/sim-core/src/sim/maps.rs`, with its tests.

## Hand-shaped maps

A map of kind `shaped` is laid out by hand. Its file has the settings above (but no `water` or
`valleys`), and then says where everything is. `terrain` still sets how much the open ground
rolls, `reclaim` scales the woods and rock fields (none, as given, or twice as many), and
`resources` how many deposits each start gets beside it (3, 4, or 6).

**Fair by construction.** Everything a file lays out is made twice: as given, and turned half
way round the map's center. So a file lays out one side's half of the map and the other side
gets the same, turned. A stroke through the middle, such as a canyon, need only run from the
edge to the center: its image carries on to the far edge. Where a stroke meets its own image,
the two do not add up: each place takes whichever reaches it more, so the map comes out the
same whichever side is worked out first. Landmarks alone are not turned: a name is put only
where the file says.

**Units.** Positions, widths and heights are in map units, 1,024 to a km: a 10 km map is 10,240
units across. Points are `[x, y]` from the corner at `[0, 0]`; on the minimap, `y = 0` is the
bottom edge. Open ground lies at about 300 units. Ground that rises more than 15 units across
one 20-unit cell is too steep for land units, so an `edge` of a few dozen units makes a cliff
and a few hundred a slope that can be walked.

```toml
id = "my_crater"
name = "My Crater"
kind = "shaped"
size_km = 10
players = 4             # 2, or twice the largest team in `teams`: 6 at 10 km, 8 at 15, 12 at 20
seed = 7                # the open ground's rolling, and where woods and rocks fall
resources = "normal"
reclaim = "some"
terrain = "hilly"
water_level = 140       # only for a map with a [[sea]]; the sea floor is 50 under it

# Plain values go first: TOML puts everything after a [[table]] line into that table.
start = [1500, 8700]                     # Blue's start in a 1v1; Red's is its image
teams = [[[1300, 2400], [1500, 8700]]]   # Blue's team for each size of team match: 2, and 3, 4 or 6
deposits = [[2400, 4800], [2450, 5400]]  # beyond the ones beside each start
vents = [[2300, 8000]]

[[raise]]               # a hill, ridge, mesa or (with a height below 0) a canyon
points = [[3000, 3000], [4000, 3600]]   # one point for a round one, more for a line
width = 200             # how far either side of the line it is at its full
# widths = [200, 500]   # or a width at each point, eased between: bays, saddles
edge = 250              # how far beyond that it fades back to the ground
height = 120
profile = "round"       # "flat" (the default): a level top; "round": rising to its line
rough = 40              # up to this many units of crags over it

[[crater]]              # a bowl with a raised rim
at = [5120, 5120]
radius = 1900           # to the crest of the rim
depth = 130
rim = 250
rim_width = 700
rough = 120

[[sea]]                 # water down to the sea floor, its shore over `edge`
points = [[5120, -1000], [5120, 5120]]
width = 900
edge = 600

[[level]]               # sets the ground along a line: causeways, breaches, ramps
points = [[2850, 5120], [3750, 5120]]
width = 170
edge = 80
# height = 180          # one height; or [from, to] along the line; or none, for a ramp
                        # from the ground at the first point to the ground at the last

[[forest]]              # also [[rocks]]
at = [700, 7200]
radius = 380
count = 30

[[landmark]]            # a named place, shown on the map
name = "The Plug"
at = [5120, 5120]
```

Strokes are made in this order, whatever order the file gives them in: seas first, then raises
(so a raise in a sea makes an island), craters, and levels last (so a causeway crosses a sea
and a breach cuts a rim). The game refuses a file whose starts are too close together for a
base each, or on ground that is not open and level, or whose deposits and vents land on
blocked ground or water, and says which.

To see a map while making it, draw it from above, with what cannot be reached by land listed:

```
cargo run --release --example map_picture -- my_crater.toml my_crater.ppm
```
