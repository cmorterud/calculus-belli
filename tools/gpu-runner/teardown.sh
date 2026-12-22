#!/usr/bin/env bash
# Deletes this run's GPU VM and its runner registration, whatever happened.
# env: NAME, RUNNER_ID (may be empty), GH_TOKEN
set -uo pipefail
here=$(dirname "$0")
# shellcheck source=common.sh
. "$here/common.sh"
: "${NAME:?}"
delete_vm "$NAME"
if [ -n "${RUNNER_ID:-}" ]; then
  # Gone already after a finished job; still registered if the VM never picked one up.
  gh api -X DELETE "repos/$REPO/actions/runners/$RUNNER_ID" 2>/dev/null || true
fi
# By a query, as `az resource list` takes a tag or a resource group but not both. If Azure does not
# answer, that is a failure too: it must never read as nothing left.
left=$(az resource list -g "$RG" --query "length([?tags.\"gpu-runner\"=='$NAME'])" -o tsv)
if [ "${left:-unknown}" != 0 ]; then
  echo "::error::Azure resources for $NAME still there: ${left:-unknown}. The sweep will try again."
  exit 1
fi
echo "Deleted $NAME."
