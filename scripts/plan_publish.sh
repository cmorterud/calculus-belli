#!/usr/bin/env bash
# Decides whether a commit of main should replace what the live website serves, and picks the
# release number it goes out under:
#
#     scripts/plan_publish.sh <url> <commit>
#
# It prints `publish=true` or `publish=false`, then `version=YYYY.MM.DD.N`, for a workflow's
# outputs, and says why on stderr. It needs the history of main, though not its files.
#
# A commit is published if it comes after the one the live page names (index.html's
# deployed-commit), so an older build never replaces a newer one, and a busy day's merges do not
# keep each other from going out. The live commit itself goes out again: that is a re-run or a
# publish asked for by hand. If the page does not say, only main's newest commit is published.
set -euo pipefail
[ "$#" -eq 2 ] || { echo "usage: $0 <url> <commit>" >&2; exit 2; }
url=$1
commit=$2

# The query keeps any cache along the way from answering with an older page.
page=$(curl -fsSL --retry 3 --max-time 20 "$url?plan=$commit-$RANDOM") || page=""
meta() { sed -n "s/.*name=\"$1\" content=\"\([^\"]*\)\".*/\1/p" <<< "$page" | head -1; }
live=$(meta deployed-commit)

if [[ "$live" =~ ^[0-9a-f]{40}$ ]] && git cat-file -e "$live^{commit}" 2> /dev/null; then
  if git merge-base --is-ancestor "$live" "$commit"; then
    publish=true
    echo "The site serves $live; publishing $commit, which is that one or a later one." >&2
  else
    publish=false
    echo "The site already serves $live, which is newer than $commit: not publishing." >&2
  fi
else
  newest=$(git ls-remote origin refs/heads/main | cut -f1)
  [ "$newest" = "$commit" ] && publish=true || publish=false
  echo "$url names no commit of main; main's newest is $newest: publish=$publish." >&2
fi
echo "publish=$publish"

# The Nth publish of its day (UTC): the next after the day's tags and the live page, whose tag may
# not be there yet.
today=$(date -u +%Y.%m.%d)
last=$({
  git ls-remote --tags origin "refs/tags/release-$today.*" | sed 's|.*/release-||'
  meta deployed-version
} | sed -n "s/^$today\.\([0-9]*\).*/\1/p" | sort -n | tail -1)
echo "version=$today.$(( ${last:-0} + 1 ))"
