#!/usr/bin/env bash
# Remakes the website's pictures that are not animations, after the game's look or its units'
# models change (scripts/set_pieces.sh makes the animations, and docs/website-seo.md says when):
#
#     scripts/site_media.sh stills    # assets/web/art: moments from the videos in docs/media
#     scripts/site_media.sh maps      # assets/web/maps: each map from above, as the game draws it
#     scripts/site_media.sh card      # the link preview picture, from a shot of the trailer's, and the icon
#     scripts/site_media.sh           # all of them, in that order
#
# Needs ffmpeg; the maps and the card also need Rust and a graphics card or Mesa's software
# renderer, and the card a display or xvfb-run, and Python with Pillow.
set -euo pipefail
cd "$(dirname "$0")/.."

# still <name> <set piece> <seconds in> <width>x<height>: the middle of that frame, in that shape.
still() {
  local width="${4%x*}" height="${4#*x}"
  ffmpeg -loglevel error -y -ss "$3" -i "docs/media/$2.mp4" -frames:v 1 \
    -vf "crop='min(iw,ih*$width/$height)':'min(ih,iw*$height/$width)',scale=$width:$height:flags=lanczos" \
    -q:v 4 "assets/web/art/$1.jpg"
}

stills() {
  # Not if they are there: they may be new ones, just filmed and not in the list yet.
  [ -f docs/media/torpedo_swarm.mp4 ] || scripts/videos.sh fetch
  still loading torpedo_swarm 12 1600x900
  still skirmish battle_at_the_pass 23 1120x700
  still lessons coastal_assault 4 960x540
  still campaign battle_at_the_pass 2 960x540
  still online fleet_against_air 16 960x540
  still strike strategic_strike 14.1 640x400
}

maps() {
  local made name
  made=$(mktemp -d)
  cargo run --release --example map_thumbnails -- "$made"
  # 256 colors each, chosen for the picture: a third the size, and no difference to see.
  for name in "$made"/*.png; do
    ffmpeg -loglevel error -y -i "$name" \
      -vf "split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
      "assets/web/maps/$(basename "$name")"
  done
  rm -r "$made"
}

card() {
  local made
  made=$(mktemp -d)
  windowed cargo run --release -- --quality high --set-pieces "$made" --set-pieces-file data/trailer.toml \
    --set-pieces-only title --set-pieces-fps 5 --set-pieces-size 2400x1350
  ffmpeg -loglevel error -y -i "$made/title/frame_00000.bmp" -q:v 2 "$made/title.jpg"
  python3 scripts/launch_art.py "$made" --link-preview assets/web/social-preview.png
  # The commander drawn large, for it is several times a button's size on the icon.
  windowed cargo run --release --example portrait_sheet -- --tile 384 --out "$made/portraits.png" --only command_rig
  cargo run --release --example generate_social_assets -- "$made/portraits.png"
  rm -r "$made"
}

# Runs a command that opens a window, on a made-up screen where there is none.
windowed() {
  if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run > /dev/null; then xvfb-run -a -s "-screen 0 2400x1350x24" "$@"; else "$@"; fi
}

for part in ${*:-stills maps card}; do
  case "$part" in
    stills | maps | card) "$part" ;;
    *) echo "scripts/site_media.sh makes stills, maps or card, not $part" >&2; exit 2 ;;
  esac
done
