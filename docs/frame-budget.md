# Frame budget

How much drawing time each part of the picture may take, and how a change to the renderer is
checked against it. Everything here is about drawing only: nothing the renderer does changes
the simulation, so none of it can change a match.

## The target

A laptop's integrated graphics at 1080p holds 60 frames a second in a large late-game fight
with bloom off: 16.7 ms a frame. High quality and bloom may cost more; low quality must not.

| Pass | Share | About |
| --- | --- | --- |
| Terrain (ground, cliffs, shore) | 40% | 6.5 ms |
| Units, scenery, shadows, effects | 35% | 6 ms |
| Water | 15% | 2.5 ms |
| Overlays, interface, bloom when on | 10% | 1.5 ms |

The shares are what a new look is weighed against: a change that adds detail to units should
pay for itself inside the units' share, not borrow from the terrain's.

## Levels of detail

A shape is drawn in one of four ways by how large it is on screen, its size over its distance
from the eye (`src/render/pipeline.rs`):

| Level | From | What is drawn |
| --- | --- | --- |
| Full model | close | every part |
| Middle model | ratio 0.024, about 32 pixels across | every part but the fine ones: a part whose longest side is under 7% of the shape's (`FINE_PART`), such as an aerial, a rail, or a bolt head. Team colors, glowing parts, and muzzle flashes always stay |
| Far model | ratio 0.006 | a few boxes of the shape's bulk and colors |
| Dot | ratio 0.003 | the strategic icon |

A model's richest detail is drawn closer still, from about 120 pixels across (ratio 0.09): add those
parts inside `MeshBuilder::detail`, with nothing among them that says whose the unit is or what it
is doing.

Fine detail added to a model (panel parts, small fittings) is left out of the middle model on
its own, so it costs triangles only on units close enough to show it. Keep new small parts as
their own pieces (one builder call each) so that they are found as fine parts.

## Checking a change

The polish views (`data/polish_views.toml`) are the same moments of the same fights, bases, and
scenery every run. With `--landscape-frames <n>`, each view is also drawn n more times and the
time per frame is printed: the whole frame from start to finish, waited for (wall-clock), on
every adapter, and the graphics card's time per pass where the adapter can write timestamps
inside a pass. Apple GPUs (Metal on Apple Silicon) cannot, so a Mac prints the whole frame only:

    xvfb-run -a cargo run --release -- --polish out --landscape-frames 20

Run it on the branch and on main on the same machine and compare the passes. On the software
renderer (CI and cloud machines) the times are many times a real card's and are only good for
comparing one build with another; the units pass in `army`, `army_wide`, and `fleet` is the one
to watch for unit detail. A pull request that adds to the picture says what it costs there.

### On a real graphics card, without a Mac

Give a pull request the `gpu-profile` label, or run "GPU profile" by hand in the Actions tab. It
rents a machine with an NVIDIA T4 for about a quarter of an hour, times the polish views at 1080p
with main's build and the branch's in turn, and shows the difference in the run's summary
(`tools/gpu-runner/README.md`). A T4 is much faster than a laptop's integrated graphics, so the
change it shows counts, not whether the total fits the budget: a Mac's `--profile` settles that.

The same thing by hand, on any machine with a graphics card, with or without a screen:

    scripts/gpu_profile.sh <main's sim-engine> <the branch's sim-engine> out [view,view...]

### Stutter in the browser

In the browser the page works out each frame on one thread, so one long piece of work there
misses a frame however fast the graphics card is. CI checks for that in the job that builds for
the browser, and the same check runs on any machine:

    trunk build --release
    python3 -m pip install playwright && python3 -m playwright install chromium
    python3 scripts/browser_stutter.py

With `--browser webkit` (and `playwright install webkit`) it does the same in Safari's engine.
It plays three matches in a headless browser with WebGL's draw calls taken out, since test
machines have no graphics card, and fails if the page works far longer than usual on some
frames, if the match moves unevenly, or if frames are missed. On 2026-12-21, on a cloud machine,
the page worked 2 to 5 ms on a usual frame. It does not see a graphics card too slow for the
picture: `--profile` below does, on the desktop.

Nor does it see a browser that is slow to put the picture on the screen. In Safari on a Mac the
game stuttered with WebGPU and was much smoother with WebGL2 (2026-12-21), so it draws with
WebGL2 there unless the address says `?gpu=webgpu` (`prefers_webgl2` in `src/render/pipeline.rs`).

https://calculusbelli.com/?graphics-check shows what a browser's WebGPU spends its time on. In
about three minutes it plays one match eleven times, each time leaving out or changing one part
of the drawing, and shows a table of how evenly each ran, with a button to copy the full numbers
(`assets/web/graphics-check.js`). It runs on the player's own computer because the Macs GitHub
lends give Safari no WebGPU.

In Safari 27.2 on that Mac (2026-12-22, 3402x1682 pixels) the graphics card took about 14 ms a
frame with WebGPU, all of the 13.9 ms the screen gives one, and 7 ms either with one sample a
pixel or with a quarter of the pixels. So the time goes with the samples, not the pixels, which
fits what others report: Safari 27's WebGPU shades each of the four samples, where its WebGL2 and
other browsers shade each pixel once (https://github.com/niivue/mono/issues/318). The page still
starts 72 frames a second meanwhile, so the table's "late" column does not show it: compare
`cardDone` in the copied numbers. When "WebGPU as it is" takes little longer there than "One
sample a pixel", Apple has fixed it, and `prefers_webgl2` can go.

Work that a change in the match sets off, such as grading the ground round a new structure,
belongs to the few frames it touches: redo only the stretch that changed (`GradedGround` in
`src/render/grading.rs`), never the whole map.

### Where the time goes, on any card

`--profile` breaks each view's frame down by the clock, which works on every adapter, Apple's
included, and prints one table at the end to paste:

    cargo run --release -- --polish out --profile
    cargo run --release -- --polish out --polish-only fleet,forest,air --profile

Each view is drawn 20 times (or `--landscape-frames n`) for each way of drawing it, every frame
submitted and waited for, and the median kept. `empty` is clearing, submitting and waiting
with nothing drawn. Then the scene's parts are added one at a time, in the order they are
drawn, and each column is what that part adds: `terrain`, `shadows` (battle scars and every
shadow), `near` (models at full detail), `distant` (middle and far models), `water`, `wakes`,
`smoke`, `domes`. They add up to `frame`. The parts stay in the game's one render pass: one
pass each would make a tiled card (Apple's) write the picture out and read it back every
time. The `-x` columns turn one feature off at a time and give what the whole frame saves:
`-scenery` (trees, rocks, boulders), `-lowq` (quality low: the cheaper foam, swell and ground
patterns), `-bloom` (only with `--bloom on`). A part under about 0.5 ms, or a small negative
one, is within the clock's noise.

On the software renderer, 2026-12-05, `fleet` spends most of its frame on its shield domes.
Since 2026-12-22 a dome the camera is inside, which is faded away altogether, is folded up in
`vs_dome` and costs nothing: `fleet` went from about 137 ms a frame to 101, its domes from 35 to
4. A dome in sight costs what it did before (about 5 ms in `shield`), and one with four strikes
running over it, the most there can be, about 1 ms more.

Times on the software renderer, 1440x900, 2026-12-05 (ms a frame):

| View | Terrain | Units | Water | Whole frame |
| --- | --- | --- | --- | --- |
| base | 106 | 7 | 0.2 | 126 |
| army | 129 | 15 | 10 | 172 |
| army_wide | 124 | 48 | 6 | 197 |
| army_close | 243 | 44 | 7 | 311 |
| fleet | 83 | 45 | 133 | 275 |
| coast | 111 | 42 | 17 | 225 |
| forest | 66 | 0.3 | 0.2 | 79 |

The richer ground, water, metal and smoke of 2026-12-22 cost a T4 1.41 ms a frame on average over
the polish views at 1920x1080 and high quality, against 1.40 before, with 0.02 ms between two
runs. The ground got cheaper and nearly everything else dearer:

| View | Before | After | Mostly |
| --- | --- | --- | --- |
| cliffs, rocks, woods | 0.8 to 0.9 | 0.7 | the ground, 0.1 to 0.2 less |
| army, base, whole_map | 1.4 to 1.7 | the same | |
| fleet | 0.86 | 1.04 | water and ship shadows |
| horizon_sea | 2.76 | 2.88 | water |
| base_close | 2.20 | 2.42 | metal up close |
| directorate_fight | 3.10 | 3.38 | metal up close |

The software renderer said 0 to 25% dearer, because it does texture reads on the processor that a
graphics card does in hardware: do not judge a change that swaps arithmetic for texture reads by it.

What keeps it there: the ground's patterns are baked once at the start into small repeating
textures (`src/render/ground.rs`, about 0.2 s), the shader reads each at a level it works out for
itself, and patterns too fine to see from the camera's height are not read at all. The wind lanes
on the sea and the ships' shadows on it are left out at low quality.
