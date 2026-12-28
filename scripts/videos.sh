#!/usr/bin/env bash
# The website's battle videos, which are kept out of git, where every new cut of them would stay in
# each clone for good:
#
#     scripts/videos.sh fetch    # download the ones docs/media/videos.sha256 names into docs/media
#     scripts/videos.sh push     # upload the ones in docs/media, and name them in that list
#
# Each set of them is a GitHub release of its own, `media-` and the start of the SHA-256 of the list
# (GitHub locks a release's files once it is published), so every commit still finds the videos it
# was made with. The list is in git, so a pull request carries a change of videos like any other.
# `fetch` checks what it downloads against it.
#
# `push` needs `gh` signed in with leave to write to the repository. GITHUB_REPOSITORY names
# another one, such as a fork.
#
# The list starts empty: the six videos of 22 December 2026 are in git's history whatever is done,
# so they stay in docs/media until the battles are next filmed, and the new ones take their place.
set -euo pipefail
cd "$(dirname "$0")/../docs/media"
repo=${GITHUB_REPOSITORY:-cmorterud/calculus-belli}
list=videos.sha256
set_of() { echo "media-$(sha256sum "$1" | cut -c 1-12)"; }

fetch() {
  local sum name part
  while read -r sum name; do
    if [ -f "$name" ] && sha256sum --check --status <<< "$sum  $name"; then continue; fi
    part=$(mktemp)
    curl -fsSL --retry 5 --retry-all-errors -o "$part" "https://github.com/$repo/releases/download/$(set_of "$list")/$name"
    sha256sum --check --quiet <<< "$sum  $part" || { rm "$part"; echo "$name is not the file $list names" >&2; exit 1; }
    chmod 644 "$part"
    mv "$part" "$name"
    echo "docs/media/$name $(du -h "$name" | cut -f1)"
  done < "$list"
}

push() {
  local tag id name
  sha256sum -- *.mp4 > "$list"
  tag=$(set_of "$list")
  if gh api "repos/$repo/releases/tags/$tag" --silent 2> /dev/null; then
    echo "$tag is there already"
    return
  fi
  # A draft until every file is in it.
  id=$(gh api "repos/$repo/releases" -f tag_name="$tag" -f name="The website's videos" -F draft=true -F prerelease=true \
    -f body="The battle videos that https://calculusbelli.com plays, kept here so that they do not weigh on every clone (scripts/videos.sh). Not a version of the game." --jq .id)
  for name in *.mp4; do
    gh api -X POST "https://uploads.github.com/repos/$repo/releases/$id/assets?name=$name" \
      -H "Content-Type: video/mp4" --input "$name" --jq .name
  done
  gh api -X PATCH "repos/$repo/releases/$id" -F draft=false -f make_latest=false --jq .html_url
}

case "${1:-}" in
  fetch | push) "$1" ;;
  *) echo "usage: scripts/videos.sh fetch | push" >&2; exit 2 ;;
esac
