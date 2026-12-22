#!/usr/bin/env bash
# Makes a release of what was just published: the tag release-<version> on the commit, and a
# GitHub Release with notes written from the pull requests merged since the last one:
#
#     scripts/stamp_release.sh <version> <commit>
#
# It also puts the version on the README's latest-release badge (scripts/update_badges.sh).
#
# A workflow's own token may tag a commit only while some branch holds the same workflow files. A
# commit published after main has moved on can miss that, if a later one changed them. Then it gets
# no release: the later commit is published in its turn, and its release's notes cover this one.
#
# Needs GITHUB_TOKEN (also as GH_TOKEN) with contents: write, and GITHUB_REPOSITORY.
set -euo pipefail
[ "$#" -eq 2 ] || { echo "usage: $0 <version> <commit>" >&2; exit 2; }
version=$1
commit=$2
say() { echo "$1" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"; }

tag="release-$version"
# Publishes go one at a time and each picks the next number, so this is all but impossible, but if
# it happens the later keeps its number with this run's added.
if gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/$tag" > /dev/null 2>&1; then
  tag="$tag-run$GITHUB_RUN_NUMBER"
  echo "::warning::release-$version already exists; tagging $tag instead."
fi

if ! url=$(gh api "repos/$GITHUB_REPOSITORY/releases" -f tag_name="$tag" -f target_commitish="$commit" \
    -f name="Release ${tag#release-}" -F generate_release_notes=true -f make_latest=true --jq .html_url); then
  git fetch -q --depth 1 origin main
  if git diff --quiet "$commit" FETCH_HEAD -- .github/workflows; then
    echo "::error::Could not make the release $tag of $commit."
    exit 1
  fi
  say "$commit is live, but gets no release: main's workflow files have changed since, so GitHub refuses to tag it. The next release's notes cover it."
  exit 0
fi
say "Released $tag: $url"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
jq -n --arg msg "${tag#release-}" '{schemaVersion: 1, label: "latest release", message: $msg, color: "blue"}' > "$work/release.json"
"$(dirname "$0")/update_badges.sh" "$work/release.json"
