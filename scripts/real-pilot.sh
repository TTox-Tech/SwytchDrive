#!/usr/bin/env bash
# Real-run pilot (gate R): one small real move, end to end, with a PASS/FAIL line per step.
#
#   scripts/real-pilot.sh <folder-or-file-id>       # ids come from `swytchdrive ls`
#   SD="podman exec -it swytchdrive-desktop swytchdrive" scripts/real-pilot.sh <id>   # on the VM
#
# Copy mode only. Refuses plans over PILOT_MAX items (default 10). `move` still asks you
# y/N on this terminal (and on Telegram if that is on). Nothing is deleted.
# Writes ./pilot-<time>/ with the signed report, a diagnostics file and result.txt; none of
# them holds an email or a file name, so result.txt and diagnostics.json are safe to share.
set -uo pipefail

id=${1:?usage: real-pilot.sh <folder-or-file-id from swytchdrive ls>}
max=${PILOT_MAX:-10}
read -r -a sd <<<"${SD:-swytchdrive}"
out="pilot-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$out" && chmod 700 "$out"
result="$out/result.txt"
fails=0

step() { # step <name> <command...>: runs it in full view, records PASS/FAIL, keeps going
  local name=$1; shift
  printf '\n== %s\n' "$name"
  if "$@"; then
    printf 'PASS %s\n' "$name" | tee -a "$result"
  else
    printf 'FAIL %s (exit %s)\n' "$name" "$?" | tee -a "$result"
    fails=$((fails + 1))
  fi
}

# Count the plan from the diagnostics file (counts only, never names).
plan_total() {
  "${sd[@]}" diagnostics --out "$out/diagnostics.json" >/dev/null &&
    python3 -c 'import json,sys; p=json.load(open(sys.argv[1]))["progress"]; print(p["total"] if p else 0)' "$out/diagnostics.json"
}

small_plan() {
  local n; n=$(plan_total) || return 1
  echo "plan has $n item(s), pilot limit $max"
  [ "$n" -ge 1 ] && [ "$n" -le "$max" ]
}

# `move` and `verify` exit 0 with files left to retry; the pilot needs every one done.
all_done() {
  "${sd[@]}" diagnostics --out "$out/diagnostics.json" >/dev/null &&
    python3 -c 'import json,sys; p=json.load(open(sys.argv[1]))["progress"]; print("done %(done)s of %(total)s, failed %(failed)s, waiting %(waiting)s" % p); sys.exit(0 if p["total"] and p["done"] == p["total"] and not p["failed"] else 1)' "$out/diagnostics.json"
}

agent_state() {
  "${sd[@]}" ready | python3 -c 'import json,sys; r=json.load(sys.stdin); print("agent:", r["agent"]); sys.exit(0 if r["agent"] in ("running","off") else 1)'
}

{ printf 'SwytchDrive real pilot %s\n' "$out"; "${sd[@]}" --version; } >"$result"

step "Swytchcode methods installed"  "${sd[@]}" methods
step "Both accounts connected"       "${sd[@]}" status
step "Preflight"                     "${sd[@]}" preflight
step "Agent reachable (or chat off)" agent_state
step "Scan source"                   "${sd[@]}" scan
step "Plan (copy, selected only)"    "${sd[@]}" plan --select "$id" --mode copy
step "Plan is pilot-sized"           small_plan
if [ "$fails" -gt 0 ]; then
  printf '\nStopped before moving anything: %s step(s) failed. See %s\n' "$fails" "$result"
  exit 1
fi
step "Move (you confirm y/N)"        "${sd[@]}" move
step "Verify"                        "${sd[@]}" verify
step "Every item copied and verified" all_done
step "Signed report"                 "${sd[@]}" report --out "$out/report.json"
step "Report checks out"             "${sd[@]}" report --verify "$out/report.json"
step "Audit chain intact"            "${sd[@]}" log --verify
"${sd[@]}" diagnostics --out "$out/diagnostics.json" >/dev/null

printf '\n%s step(s) failed. Share %s and %s/diagnostics.json in the thread.\n' "$fails" "$result" "$out"
[ "$fails" -eq 0 ]
