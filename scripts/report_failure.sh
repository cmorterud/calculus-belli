#!/usr/bin/env bash
# Tells the repository's owner that something failed on main, for the CI job "Report a failure":
#
#     scripts/report_failure.sh <title> <body.md>
#
# With issues turned on, it opens an issue with that title, or comments on the one still open, so
# that repeated failures gather in one place until it is closed. With issues turned off, it
# comments on the commit instead. The body should mention the owner, so that either notifies them.
# It fails if neither can be posted: an alert that nobody gets must not look like one that worked.
#
# Needs GH_TOKEN with issues: write, and contents: write for the commit comment (GitHub's
# documentation says reading is enough, but it refused every comment from 9 to 19 Dec 2026), and
# GITHUB_REPOSITORY and GITHUB_SHA, as in a GitHub Actions job.
set -euo pipefail
[ "$#" -eq 2 ] || { echo "usage: $0 <title> <body.md>" >&2; exit 2; }
title=$1
body=$2
repo="repos/$GITHUB_REPOSITORY"

posted=""
if [ "$(gh api "$repo" --jq .has_issues)" = true ]; then
  # Pull requests are listed as issues too, so they are left out.
  number=$(gh api "$repo/issues?state=open&per_page=100" \
    | jq -r --arg title "$title" '[.[] | select(.pull_request == null and .title == $title)][0].number // empty') || number=""
  if [ -n "$number" ]; then
    posted=$(gh api -X POST "$repo/issues/$number/comments" -F body=@"$body" --jq .html_url) || posted=""
  else
    posted=$(gh api -X POST "$repo/issues" -f title="$title" -F body=@"$body" --jq .html_url) || posted=""
  fi
fi
if [ -z "$posted" ]; then
  posted=$(gh api -X POST "$repo/commits/$GITHUB_SHA/comments" -F body=@"$body" --jq .html_url)
fi
echo "Reported at $posted" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
