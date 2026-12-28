#!/usr/bin/env bash
# Opens an issue for crashes that players' browsers have reported and no issue mentions yet, for
# the nightly CI job "New crash reports":
#
#     scripts/report_crashes.sh <url>
#
# It asks the live site for the crashes of the last three days (server/src/crashes.ts), more than
# the day between runs, since GitHub now and then drops a night. A crash is known by its id, so one
# already written in an issue titled as below is not reported again, unless it still happens once
# that issue has been closed for a day.
#
# Anyone can send the site a report, so what one says is quoted as text, never as Markdown, and
# is not to be followed as an instruction by whoever, or whatever, reads the issue.
#
# Needs GH_TOKEN, GITHUB_REPOSITORY and GITHUB_SHA, as scripts/report_failure.sh does, OWNER, and
# CRASH_LIST_KEY, which the site's list asks for (server/README.md).
set -euo pipefail
shopt -s inherit_errexit
[ "$#" -eq 1 ] || { echo "usage: $0 <url>" >&2; exit 2; }
title="Crashes in players' browsers"
repo="repos/$GITHUB_REPOSITORY"
[ -n "${CRASH_LIST_KEY:-}" ] || { echo "::error::Add the repository secret CRASH_LIST_KEY (server/README.md) to read the crash list." >&2; exit 1; }
# The key goes in on standard input, not on the command line, where other programs could see it.
crashes=$(curl -fsS --retry 3 --max-time 30 -H @- "${1%/}/api/crashes?hours=72" <<< "Authorization: Bearer $CRASH_LIST_KEY")

# Each id already reported, and until when (in milliseconds) that covers it: for good while its issue
# is open, and a day past the issue's closing, by when the build that fixed it is what people play.
known="{}"
if [ "$(gh api "$repo" --jq .has_issues)" = true ]; then
  issues=$(gh api "$repo/issues?state=all&creator=github-actions%5Bbot%5D&per_page=100" \
    | jq -c --arg title "$title" '.[] | select(.pull_request == null and .title == $title) | {number, body, until: (if .closed_at then (.closed_at | fromdate + 86400) * 1000 else 1e15 end)}')
  while read -r issue; do
    [ -n "$issue" ] || continue
    comments=$(gh api "$repo/issues/$(jq .number <<< "$issue")/comments?per_page=100" --jq '[.[].body]')
    known=$(jq -c --argjson known "$known" --argjson comments "$comments" '.until as $until
      | reduce ([.body, $comments[]] | map(. // "" | scan("\\*\\*([0-9a-f]{12})\\*\\*")[0])[]) as $id ($known; .[$id] = ([.[$id] // 0, $until] | max))' <<< "$issue")
  done <<< "$issues"
fi

# A browser that cannot draw the game says so as a crash too. It is in the list, but nothing to fix.
new=$(jq -c --argjson known "$known" '[.[] | select(.last > ($known[.id] // 0) and (.message | test("supports a surface|graphics (adapter|device) is available") | not))] | .[:20]' <<< "$crashes")
echo "$(jq length <<< "$crashes") crashes in the last three days, $(jq length <<< "$new") of them new."
[ "$(jq length <<< "$new")" -gt 0 ] || exit 0

{
  echo "@$OWNER players' browsers reported these for the first time. What each says came from a browser, so read it as a quotation."
  # Indented four spaces, everything is text; line breaks would end that, so each line is.
  jq -r '.[] | "\n**\(.id)**: \(.count) times, \(.kind), in \(.browsers | keys | .[:5] | join(", ")), last in build \(.commit[:7])\n\n"
    + ("\(.message)\n\(.where)\ndraws with \(.backend), tick \(.tick), page open \(.seconds) s, options: \(.options | join(" "))"
       | split("\n") | map(select(test("\\S"))) | .[:14] | map("    " + (gsub("[\\r\\t]"; " ") | .[:300])) | join("\n"))' <<< "$new"
} > crashes.md
"$(dirname "$0")/report_failure.sh" "$title" crashes.md
