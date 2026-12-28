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

   They wait in a draft release, which only those who can write to the repository see. Delete it
   when the cut is done.

Each `<name>.wav` holds the shot's sounds as a player with the camera there hears them, without the
music.

## The music

The trailer uses the game's own score, which grows with the fighting. `examples/film_score.rs`
writes it to follow a curve of seconds and how fierce the fight is:

```bash
cargo run --release --example film_score -- score.wav 78 0:0,18:0.3,60:1,72:0.2
```

It keeps 80 beats a minute, so a bar is 3 seconds: cut on those.

## Cut it

`scripts/trailer_cut.py` holds the timeline of the trailer, the short cut and the clips, and
makes them from the footage and the score. Its first comment says how.

## Screenshots and still art

For a screenshot, copy a piece to a file of your own, set `start` to the tick and `end` to the
next, and film it at `--set-pieces-size 3840x2160`. For one with the interface, use `--autotest`
with `--look-at`, `--capture` and `--capture-ui`.

`scripts/launch_art.py` draws the YouTube banner, channel picture and thumbnail from three of
them, and the website's link preview from the trailer's `title` piece, which
`scripts/site_media.sh card` runs.

## What to keep in mind

- Everything in it is the game as it plays: real units with their real numbers, no mock-ups.
- Name no other game, in the pictures, the descriptions or the posts.
- White ground (Saltreach) and big explosions together wash the picture out: stage fights on
  darker ground.
- The camera's height is a real height above the ground. High bombers fly at 352, so a camera
  that looks at them has to be higher.
