#!/usr/bin/env bash
# Finds pictures of a commit that some earlier CI run already took, so that the Landscape job need
# not draw them again:
#
#     scripts/main_pictures.sh name <commit>            prints the artifact name for its pictures
#     scripts/main_pictures.sh fetch <commit> <dir>     unpacks them into <dir>; fails if there are none
#
# The name is a hash of what the pictures come from: the game at that commit (its code, data and
# assets), and the views and scripts of this checkout, with the maps in $MAPS. A pull request's own
# pictures get a name too, so once it merges they serve as main's for the next one.
#
# fetch needs GH_TOKEN and GITHUB_REPOSITORY. It takes only artifacts from this repository's own
# branches: a fork's pull request could upload anything under the same name.
set -euo pipefail

name() {
  local game
  # Everything at the commit but what the game is not built from.
  game=$(git ls-tree "$1" | grep -vP '\t(.*\.md|LICENSE|\.github|\.config|docs|reports|scripts|server|tests|tools|benches|examples|index\.html)$')
  {
    echo "$game"
    echo "maps: ${MAPS:-} polish: ${POLISH_ARGS:-}"
    git ls-tree HEAD scripts/landscape_maps.sh scripts/polish_views.sh data/polish_views.toml
  } | sha256sum | cut -c1-32 | sed 's/^/game-pictures-/'
}

case "$1" in
  name) name "$2" ;;
  fetch)
    artifact=$(name "$2")
    repo=$(gh api "repos/$GITHUB_REPOSITORY" --jq .id)
    id=$(gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=$artifact&per_page=100" --jq \
      "[.artifacts[] | select((.expired | not) and .workflow_run.head_repository_id == $repo)][0].id // empty")
    if [ -z "$id" ]; then
      echo "No run has kept $artifact."
      exit 1
    fi
    zip=$(mktemp)
    trap 'rm -f "$zip"' EXIT
    gh api "repos/$GITHUB_REPOSITORY/actions/artifacts/$id/zip" > "$zip"
    mkdir -p "$3"
    unzip -q "$zip" -d "$3"
    echo "Unpacked $artifact (artifact $id)." ;;
  *) echo "usage: $0 name <commit> | fetch <commit> <dir>" >&2; exit 2 ;;
esac
