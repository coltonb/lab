#!/usr/bin/env bash
# Run a command again if it fails: bash retry.sh <command> [args...]
# For downloads. GitHub sometimes answers 503 for a while, and aqua's own
# retries are over in under a second.
set -uo pipefail

for delay in 10 30 60; do
  "$@" && exit 0
  echo "Failed; trying again in ${delay}s: $*" >&2
  sleep "${RETRY_DELAY:-$delay}"
done
exec "$@"
