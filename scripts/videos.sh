#!/usr/bin/env bash
# The website's battle videos, which are kept out of git, where every new cut of them would stay in
# each clone for good:
#
#     scripts/videos.sh fetch    # download the ones docs/media/videos.sha256 names into docs/media
#     scripts/videos.sh push     # upload the ones in docs/media, and name them in that list
#
# They are files of the GitHub release `media`, each under its name and the start of its SHA-256
# (torpedo_swarm-1a2b3c4d5e6f.mp4), so a new cut goes beside the old one and every commit still
# finds the videos it was made with. The list is in git, so a pull request carries a change of
# videos like any other. `fetch` checks what it downloads against it.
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
kept_as() { echo "${2%.*}-${1:0:12}.${2##*.}"; }

fetch() {
  local sum name part
  while read -r sum name; do
    if [ -f "$name" ] && sha256sum --check --status <<< "$sum  $name"; then continue; fi
    part=$(mktemp)
    curl -fsSL --retry 5 --retry-all-errors -o "$part" \
      "https://github.com/$repo/releases/download/media/$(kept_as "$sum" "$name")"
    sha256sum --check --quiet <<< "$sum  $part" || { rm "$part"; echo "$name is not the file $list names" >&2; exit 1; }
    chmod 644 "$part"
    mv "$part" "$name"
    echo "docs/media/$name $(du -h "$name" | cut -f1)"
  done < "$list"
}

push() {
  local id there sum name as
  id=$(gh api "repos/$repo/releases/tags/media" --jq .id 2> /dev/null) || id=$(gh api "repos/$repo/releases" \
    -f tag_name=media -f name="The website's videos" -F prerelease=true -f make_latest=false \
    -f body="The battle videos that https://calculusbelli.com plays, kept here so that they do not weigh on every clone (scripts/videos.sh). Not a version of the game." --jq .id)
  there=$(gh api "repos/$repo/releases/$id/assets?per_page=100" --paginate --jq '.[] | select(.state == "uploaded") | .name')
  sha256sum -- *.mp4 > "$list.new"
  while read -r sum name; do
    as=$(kept_as "$sum" "$name")
    grep -qxF -- "$as" <<< "$there" && continue
    gh api -X POST "https://uploads.github.com/repos/$repo/releases/$id/assets?name=$as" \
      -H "Content-Type: video/mp4" --input "$name" --jq .browser_download_url
  done < "$list.new"
  mv "$list.new" "$list"
}

case "${1:-}" in
  fetch | push) "$1" ;;
  *) echo "usage: scripts/videos.sh fetch | push" >&2; exit 2 ;;
esac
