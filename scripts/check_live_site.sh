#!/usr/bin/env bash
# Checks that the live website serves the build just published:
#
#     scripts/check_live_site.sh <url> <commit>
#
# The page names the commit it was built from (index.html's deployed-commit). A deploy that
# reports success but does not reach the site would otherwise go unseen, as it did from 19 to
# 21 Dec 2026. Cloudflare can take a little while to serve a new build everywhere, so it looks for
# up to three minutes.
set -euo pipefail
[ "$#" -eq 2 ] || { echo "usage: $0 <url> <commit>" >&2; exit 2; }
url=$1
commit=$2
for attempt in $(seq "${ATTEMPTS:-12}"); do
  # The query keeps any cache along the way from answering with an older page.
  if page=$(curl -fsSL --max-time 20 "$url?check=$commit-$attempt"); then
    live=$(sed -n 's/.*name="deployed-commit" content="\([^"]*\)".*/\1/p' <<< "$page" | head -1)
    if [ "$live" = "$commit" ]; then
      echo "$url serves $commit."
      exit 0
    fi
    why="it serves ${live:-a page that names no commit}"
  else
    why="it did not answer"
  fi
  echo "Attempt $attempt: $why."
  sleep "${WAIT:-15}"
done
echo "::error::$url does not serve $commit: $why."
exit 1
