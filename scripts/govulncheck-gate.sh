#!/usr/bin/env bash
# Fail on any Go advisory in a binary, except ones listed (with a date that hasn't passed)
# in security/govulncheck-exceptions.txt. A lookup error fails too.
# Usage: scripts/govulncheck-gate.sh <binary>   (GOVULNCHECK overrides the tool path)
set -euo pipefail
tool=${GOVULNCHECK:-govulncheck}
list="$(dirname "$0")/../security/govulncheck-exceptions.txt"
out=$("$tool" -mode=binary -format json "$1")
today=$(date -u +%F)
fail=0
for id in $(printf '%s' "$out" | jq -r 'select(.finding) | .finding.osv' | sort -u); do
  until=$(awk -v id="$id" '$1 == id { print $2 }' "$list")
  if [[ -n "$until" && ! "$today" > "$until" ]]; then
    echo "accepted until $until: $id"
  else
    echo "BLOCKED: $id (https://pkg.go.dev/vuln/$id)"
    fail=1
  fi
done
exit "$fail"
