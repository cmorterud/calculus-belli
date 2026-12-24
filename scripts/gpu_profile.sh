#!/usr/bin/env bash
# Times the polish views with two builds of the game on this machine's graphics card, with no
# window, and writes a table that compares them (scripts/gpu_compare.py):
#
#     scripts/gpu_profile.sh <main's program> <the branch's program> <out dir> [view,view...]
#
# The GPU profile workflow runs it on the rented T4 (tools/gpu-runner/README.md). The two builds
# take turns, twice each, so that a machine that slows down or speeds up as it warms does so for
# both, and the table can say how much one build differs from itself.
#
# Each view gets a run of the game to itself. Every view opens the graphics driver anew, and
# NVIDIA's on the T4 refused the 27th time in one run ("a graphics adapter is available: NotFound").
set -euo pipefail
main="$1"
branch="$2"
out="$3"
views="${4:-}"
size="${GPU_PROFILE_SIZE:-1920x1080}"
here=$(cd "$(dirname "$0")" && pwd)
args=(--profile --landscape-frames 40 --no-window "$size")
if [ -z "$views" ]; then views=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$here/../data/polish_views.toml" | paste -sd, -); fi
if ! [[ "$views" =~ ^[a-z0-9_,]+$ ]]; then echo "::error::Not a list of views: $views"; exit 1; fi
chmod +x "$main" "$branch"
mkdir -p "$out"

# On the T4 the game crashes as it exits, after everything is timed and the table is out. The
# table comes last, so a row for the view that was profiled means that nothing is missing.
finished() {
  local profiled rows
  profiled=$(grep -c '^polish: .* profiled$' "$1" || true)
  rows=$(sed -n '/^| view |/,$p' "$1" | grep -c '^| [a-z]' || true)
  # The table's own heading is one of its rows.
  [ "$profiled" -gt 0 ] && [ "$rows" -eq $((profiled + 1)) ] || return 1
  crashes=$((crashes + 1))
}
crashes=0

# The full pictures are too big to keep, whether or not the timing works out.
trap 'find "$out" -name "*.bmp" -delete' EXIT

builds=(branch)
if "$main" --help | grep -q -- --no-window; then builds=(main branch); else echo "::notice::Main cannot draw without a window yet, so only the branch is timed."; fi
for round in 1 2; do
  for build in "${builds[@]}"; do
    log="$out/$build-$round.txt"
    : > "$log"
    echo "Round $round: $build"
    for view in ${views//,/ }; do
      one="$out/one-view.txt"
      if ! RUST_LOG=info "${!build}" --polish "$out/pictures/$build" "${args[@]}" --polish-only "$view" > "$one" 2>&1 && ! finished "$one"; then
        # A view the branch adds is not in main.
        if [ "$build" = main ] && grep -q "no polish view named" "$one"; then echo "Main has no view $view."; continue; fi
        echo "::error::$build failed on the view $view."
        tail -40 "$one"
        exit 1
      fi
      cat "$one" >> "$log"
    done
    # Drawing in software would time the processor, and pass for a very slow card.
    if grep -m1 "adapter:" "$log" | grep -qi "device_type: Cpu"; then echo "::error::It drew in software, not on a graphics card."; exit 1; fi
  done
done
rm -f "$out/one-view.txt"
if [ "$crashes" -gt 0 ]; then echo "::warning::The game crashed $crashes times as it exited, each after its times were taken. The times are complete."; fi
grep -m1 -o 'adapter: .*' "$out/branch-1.txt"
# The pictures as small files, one a view.
if command -v ffmpeg > /dev/null; then
  for picture in "$out"/pictures/*/*/*.bmp; do ffmpeg -loglevel error -y -i "$picture" -q:v 3 "${picture%.bmp}.jpg" < /dev/null; done
fi
python3 "$here/gpu_compare.py" "$out" > "$out/summary.md"
