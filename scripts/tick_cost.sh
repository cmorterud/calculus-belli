#!/usr/bin/env bash
# What a tick of the simulation costs in this checkout against another commit:
#
#     scripts/tick_cost.sh [<commit>]      (origin/main unless given)
#
# It counts the instructions run (valgrind) for the same battle, crates/sim-core's `tick_cost`
# example, from tick 200 to tick 300, when the armies are fighting. The count barely changes from
# run to run or machine to machine, where a time on a shared runner moves by a fifth on its own.
# It says nothing of memory or caches: `cargo bench` on a quiet machine does. Prints a Markdown
# table, and fails when a tick costs 10% more than before (LIMIT changes that).
set -euo pipefail
shopt -s inherit_errexit
cd "$(dirname "$0")/.."
base=${1:-origin/main}
limit=${LIMIT:-10}
from=200
to=300
work=$(mktemp -d)
trap 'git worktree remove --force "$work/base" > /dev/null 2>&1 || true; rm -rf "$work"' EXIT

# Instructions a tick for the checkout in $1.
count() {
  local total=()
  (cd "$1" && cargo build --quiet --locked --release -p sim-core --example tick_cost >&2)
  cp "$CARGO_TARGET_DIR/release/examples/tick_cost" "$work/tick_cost"
  for ticks in $from $to; do
    valgrind --tool=callgrind --callgrind-out-file=/dev/null "$work/tick_cost" "$ticks" > "$work/out" 2> "$work/log" \
      || { cat "$work/log" >&2; return 1; }
    total+=("$(sed -n 's/.*Collected : \([0-9]*\).*/\1/p' "$work/log")")
  done
  echo $(( (total[1] - total[0]) / (to - from) ))
}

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
after=$(count "$PWD")
git worktree add --quiet --detach "$work/base" "$base"
mkdir -p "$work/base/crates/sim-core/examples"
cp crates/sim-core/examples/tick_cost.rs "$work/base/crates/sim-core/examples/"
before=$(count "$work/base")

awk -v before="$before" -v after="$after" -v limit="$limit" -v base="$base" 'BEGIN {
  change = 100 * (after - before) / before
  print "## Simulation speed\n"
  print "| Build | Million instructions a tick |"
  print "| --- | ---: |"
  printf "| %s | %.2f |\n| This branch | %.2f |\n\n", base, before / 1e6, after / 1e6
  printf "A tick costs %+.1f%%.\n", change
  if (change >= limit) {
    printf "\nThat is %s%% or more, so this fails: make it cheaper, or say in the pull request why it is worth it.\n", limit
    exit 1
  }
}'
