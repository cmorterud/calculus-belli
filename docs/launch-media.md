# The trailer, clips and screenshots

Everything that shows the game off outside the website is filmed from the game itself, so it can
be made again when the game's look changes. The website's own pictures and videos are in
[website-seo.md](website-seo.md#pictures-and-videos).

## Film the shots

`data/trailer.toml` stages the shots, in the format of the website's set pieces
(`data/set_pieces.toml`). Some are staged fights; others are matches between two AIs, joined at a
tick where the base or the front looks good.

1. Try a change small first. This writes frames and a sound file, and at this size takes under a
   minute with no graphics card:

   ```bash
   cargo build --release
   xvfb-run -a target/release/sim-engine --set-pieces /tmp/try --set-pieces-file data/trailer.toml \
     --set-pieces-only nuke --set-pieces-fps 2 --set-pieces-size 960x540
   ```

2. Film them all at full quality on CI, a runner each, in about half an hour, and fetch them:

   ```bash
   gh workflow run ci.yml -f run=trailer --ref <branch>
   scripts/trailer_footage.sh fetch <run id> footage
   ```

   After a change to a few units, film only the shots that show them: `-f shots=caldera_clash,zoom_out`.

   They wait in a draft release, which only those who can write to the repository see. Delete it
   when the cut is done.

Each `<name>.wav` holds the shot's sounds as a player with the camera there hears them, without the
music.

If only the game's sounds changed, keep the pictures and make the sounds again, which takes minutes:

```bash
scripts/trailer_footage.sh sound target/release/sim-engine footage
scripts/trailer_cut.py footage cut --sound   # over the films already in cut/
```

## The music

The trailer uses the game's own score, which grows with the fighting. `examples/film_score.rs`
writes it to follow a curve of seconds and how fierce the fight is:

```bash
cargo run --release --example film_score -- score.wav 78 0:0,18:0.3,60:1,72:0.2
```

It keeps 80 beats a minute, so a bar is 3 seconds: cut on those.

## Cut it

`scripts/trailer_cut.py` holds the timeline of the trailer, the short cut, the clips and a
30-second film for Discord, and makes them from the footage and the score. Its first comment says
how. The Discord film stays under 10 MB, so that anyone can attach it, and opens on its first
picture without a fade, because that is the one shown before it plays.

## Screenshots and still art

`data/screenshots.toml` lists the screenshots: each is one tick of one of the trailer's shots.
`scripts/screenshots.py` takes them at 3840x2160, and one more with the game's interface, in about
three minutes with no graphics card:

```bash
cargo build --release
scripts/screenshots.py screenshots                      # all of them
scripts/screenshots.py screenshots 14-nuclear-strike    # one
```

To look for a better moment, change its tick and take that one again.

`scripts/launch_art.py` draws the YouTube banner, channel picture and thumbnail from them. The
website's link preview is drawn the same way, by `scripts/site_media.sh card`.

`tools/blender/key_art.py` draws a poster of the game's own unit models in Blender, with a light and a ground
the game does not have. Its first comment says how. Call such a picture art, never a screenshot.

## What to keep in mind

- Everything in the trailer and the screenshots is the game as it plays: real units with their real
  numbers, no mock-ups.
- Name no other game, in the pictures, the descriptions or the posts.
- White ground (Saltreach) and big explosions together wash the picture out: stage fights on
  darker ground.
- The camera's height is a real height above the ground. High bombers fly at 352, so a camera
  that looks at them has to be higher.
