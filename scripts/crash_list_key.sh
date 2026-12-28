#!/usr/bin/env bash
# Prints the key that reads the crash list (server/src/crashes.ts):
#
#     scripts/crash_list_key.sh
#
# It is a hash of CLOUDFLARE_API_TOKEN, which CI has already, so there is no secret more to make or
# keep: publishing gives it to the Worker, and the nightly check works out the same one. The token
# cannot be found from it. A new token means a new key, from the next publish on.
set -euo pipefail
[ -n "${CLOUDFLARE_API_TOKEN:-}" ] || { echo "::error::The crash list's key is made from the secret CLOUDFLARE_API_TOKEN (server/README.md), which is not set." >&2; exit 1; }
printf 'crash list key: %s' "$CLOUDFLARE_API_TOKEN" | sha256sum | cut -d ' ' -f 1
