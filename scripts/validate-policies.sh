#!/usr/bin/env bash
# Offline: no login, provider execution or writes to the installed workspace.
# Usage: scripts/validate-policies.sh [path-to-swy] [path-to-installed-tooling.json]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
SWY=${1:-$(ls "$ROOT"/app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu 2>/dev/null || command -v swytchcode)}
exec python3 -I "$ROOT/tests/policy_pack.py" "$SWY" "${2:-}"
