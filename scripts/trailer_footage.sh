#!/usr/bin/env bash
# The shots the trailer is cut from (data/trailer.toml), at full quality and each with its sound.
# docs/launch-media.md says how they become the trailer.
#
#     scripts/trailer_footage.sh film <program> <out dir> [piece...]   # films them here
#     scripts/trailer_footage.sh sound <program> <out dir> [piece...]  # only their sounds, again
#     scripts/trailer_footage.sh fetch <run id> <out dir>              # those a CI run filmed
#
# `film` writes <name>.mp4, near lossless, and <name>.wav; every piece if none is named. It needs a
# display (it brings its own where there is xvfb-run) and ffmpeg, and at the full size about 25 GB
# of disk and, with no graphics card, 20 minutes a piece. CI does them all at once, a runner each:
# `gh workflow run ci.yml -f run=trailer --ref <branch>`, then `fetch` with that run's id, which
# needs `gh` signed in with leave to write to the repository, for a draft release is hidden from
# everyone else.
#
# `sound` replaces the .wav files alone, for when the game's sounds changed and its looks didn't. It
# draws nothing, so it takes minutes for them all; `trailer_cut.py --sound` then mixes them.
#
#   TRAILER_SIZE  the frames' size in pixels (2560x1440)
#   TRAILER_FPS   frames a second (60)
set -euo pipefail
trailer="$(cd "$(dirname "$0")/.." && pwd)/data/trailer.toml"
size="${TRAILER_SIZE:-2560x1440}"
fps="${TRAILER_FPS:-60}"

film() {
  local program="$1" out="$2" piece attempt
  shift 2
  [ "$#" -gt 0 ] || set -- $(sed -n 's/^name = "\(.*\)"$/\1/p' "$trailer")
  mkdir -p "$out"
  for piece in "$@"; do
    # The software renderer on CI runners sometimes crashes, as in set_pieces.sh.
    for attempt in 1 2 3; do
      rm -rf "$out/frames"
      if windowed "$program" --quality high --set-pieces "$out/frames" --set-pieces-file "$trailer" \
        --set-pieces-only "$piece" --set-pieces-fps "$fps" --set-pieces-size "$size"; then break; fi
      [ "$attempt" -lt 3 ] || { echo "$piece could not be filmed" >&2; exit 1; }
    done
    ffmpeg -loglevel error -y -framerate "$fps" -i "$out/frames/$piece/frame_%05d.bmp" \
      -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" -c:v libx264 -preset medium -crf 12 \
      -colorspace bt709 -color_primaries bt709 -color_trc bt709 "$out/$piece.mp4"
    mv "$out/frames/$piece.wav" "$out/$piece.wav"
    rm -rf "$out/frames"
  done
}

sound() {
  local program="$1" out="$2" piece
  shift 2
  [ "$#" -gt 0 ] || set -- $(sed -n 's/^name = "\(.*\)"$/\1/p' "$trailer")
  mkdir -p "$out"
  for piece in "$@"; do
    # The camera hears, so the shape must be the film's, and the frames a second as well.
    windowed "$program" --quality low --set-pieces "$out/$piece.sound" --set-pieces-file "$trailer" --set-pieces-sound \
      --set-pieces-only "$piece" --set-pieces-fps "$fps" --set-pieces-size "$size"
    mv "$out/$piece.sound/$piece.wav" "$out/$piece.wav"
    rm -rf "$out/$piece.sound"
  done
}

fetch() {
  local run="$1" out="$2" repo=${GITHUB_REPOSITORY:-cmorterud/calculus-belli} release id name
  mkdir -p "$out"
  release=$(gh api "repos/$repo/releases?per_page=100" --jq ".[] | select(.tag_name == \"trailer-footage-$run\") | .id")
  gh api "repos/$repo/releases/$release/assets?per_page=100" --jq '.[] | select(.state == "uploaded") | "\(.id) \(.name)"' |
    while read -r id name; do
      [ -f "$out/$name" ] && continue
      gh api "repos/$repo/releases/assets/$id" -H "Accept: application/octet-stream" > "$out/$name.part" < /dev/null
      mv "$out/$name.part" "$out/$name"
      echo "$out/$name"
    done
}

# Runs a command that opens a window, on a made-up screen where there is none.
windowed() {
  if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run > /dev/null; then
    xvfb-run -a -s "-screen 0 ${size}x24" "$@"
  else
    "$@"
  fi
}

case "${1:-}" in
  film | sound | fetch) "$@" ;;
  *) echo "usage: scripts/trailer_footage.sh film | sound <program> <out dir> [piece...] | fetch <run id> <out dir>" >&2; exit 2 ;;
esac
