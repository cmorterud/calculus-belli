#!/usr/bin/env bash
# Wakes every online match the site has stored, so that each sets the alarm that deletes it 30 days
# after it ended (server/src/match.ts, `tidy`):
#
#     scripts/tidy_matches.sh <url>
#
# Matches set it themselves since 29 December 2026; this is for those from before. It deletes no
# match itself, only empty objects that never held one.
#
# Needs CLOUDFLARE_API_TOKEN, which the key is made from too (scripts/crash_list_key.sh), and
# CLOUDFLARE_ACCOUNT_ID. API overrides Cloudflare's address, for a test.
set -euo pipefail
shopt -s inherit_errexit
[ "$#" -eq 1 ] || { echo "usage: $0 <url>" >&2; exit 2; }
api="${API:-https://api.cloudflare.com/client/v4}/accounts/$CLOUDFLARE_ACCOUNT_ID/workers/durable_objects/namespaces"
key=$("$(dirname "$0")/crash_list_key.sh")
# Secrets go in on standard input, not on the command line, where other programs could see them.
cloudflare() { curl -fsS --retry 3 --max-time 60 -H @- "$1" <<< "Authorization: Bearer $CLOUDFLARE_API_TOKEN"; }

namespace=$(cloudflare "$api?per_page=1000" | jq -r '.result[] | select(.class == "Match" and .script == "calculus-belli") | .id')
[ "$(wc -w <<< "$namespace")" -eq 1 ] || { echo "::error::Expected one namespace of matches, found: ${namespace:-none}" >&2; exit 1; }

ids="[]"
cursor=""
while :; do
  page=$(cloudflare "$api/$namespace/objects?limit=1000${cursor:+&cursor=$cursor}")
  ids=$(jq -c --argjson ids "$ids" '$ids + [.result[] | select(.hasStoredData) | .id]' <<< "$page")
  cursor=$(jq -r '.result_info.cursor // "" | @uri' <<< "$page")
  [ -n "$cursor" ] && [ "$(jq '.result | length' <<< "$page")" -gt 0 ] || break
done
echo "$(jq length <<< "$ids") matches are stored."

kept=0
emptied=0
while read -r some; do
  answer=$(curl -fsS --retry 3 --max-time 60 -H @- -H "content-type: application/json" --data "$some" "${1%/}/api/matches/tidy" <<< "Authorization: Bearer $key")
  kept=$((kept + $(jq .kept <<< "$answer")))
  emptied=$((emptied + $(jq .emptied <<< "$answer")))
done < <(jq -c 'range(0; length; 40) as $i | .[$i:$i + 40]' <<< "$ids")
echo "$kept will be deleted 30 days after they ended, and $emptied that held no match were emptied."
