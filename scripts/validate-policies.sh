#!/usr/bin/env bash
# Run the shipped rule pack through the real Swytchcode CLI: schema, lists and every policy's tests.
# Offline: swy validates locally and needs no login. Exits non-zero on any error or failed test.
# Usage: scripts/validate-policies.sh [path-to-swy]   (default: the sidecar fetch-swy.mjs placed)
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SWY=${1:-$(ls "$ROOT"/app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu 2>/dev/null || command -v swytchcode)}
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export HOME=$T SWYTCHCODE_NO_TELEMETRY=1
mkdir -p "$T/p" && cd "$T/p"
"$SWY" init --non-interactive --editor=none --mode=sandbox >/dev/null
mkdir -p .swytchcode/integrations/lists
cp "$ROOT/policies/policies.json" .swytchcode/integrations/policies.json
cp "$ROOT"/policies/fixtures/*.txt .swytchcode/integrations/lists/
out=$("$SWY" policy validate 2>&1) || { echo "$out"; exit 1; }
echo "$out" | grep -v 'matches no installed tool'
# A pack whose tests silently stop running must fail too.
n=$(python3 -I -c 'import json,sys;print(sum(len(p.get("tests",[])) for p in json.load(open(sys.argv[1]))["policies"]))' "$ROOT/policies/policies.json")
echo "$out" | grep -q "${n} test(s) passed" || { echo "expected ${n} policy tests to run"; exit 1; }
