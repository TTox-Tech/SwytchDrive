#!/usr/bin/env bash
# End-to-end test of the CLI against tests/fake_swy.py (no real Google or Swytchcode needed).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN=${BIN:-$ROOT/target/debug/swytchdrive}
T=$(mktemp -d); TG_PID=""; DT_PID=""; trap 'for p in $TG_PID $DT_PID; do kill "$p" 2>/dev/null || true; done; rm -rf "$T"' EXIT
export SWYTCHDRIVE_HOME=$T/home SWYTCHDRIVE_PASSPHRASE=test-pass FAKE_STATE=$T/state.json
printf '#!/bin/sh\nexec python3 -I %s "$@"\n' "$ROOT/tests/fake_swy.py" > "$T/swy"; chmod +x "$T/swy"
export SWYTCHDRIVE_SWY=$T/swy
# Synthetic OAuth tests must never contact a real desktop browser.
printf '#!/bin/sh\necho "$1" >&2\nexit "${OPENER_CODE:-0}"\n' > "$T/xdg-open"
chmod +x "$T/xdg-open"
export PATH="$T:$PATH"
G=$((1<<30))
python3 -I - "$T" "$G" <<'PY'
import json, sys
t, g = sys.argv[1], int(sys.argv[2])
f = lambda name, mime, parent, size, md5: {"name": name, "mime": mime, "parents": [parent], "size": size, "md5": md5, "owner": "a@example.com", "perms": {}, "pending": None}
D = "application/vnd.google-apps.folder"
import base64
def msg(mid, body, labels):
    raw = base64.urlsafe_b64encode(f"From: x@y\r\nMessage-ID: {mid}\r\nSubject: s\r\n\r\n{body}".encode()).decode().rstrip("=")
    return {"raw": raw, "labels": labels, "msgid": mid.strip("<>")}
json.dump({"connected": {}, "methods": [], "limits": {"a@example.com": 15*g, "b@example.com": 20*g},
  "dest_list": f"{t}/home/swy-project/.swytchcode/integrations/lists/dest_accounts.txt",
  "files": {"F": f("Photos", D, "rootA", 0, None), "f1": f("a.jpg", "image/jpeg", "F", 3*g, "m1"),
            "G": f("2024", D, "F", 0, None), "f2": f("b.jpg", "image/jpeg", "G", 2*g, "m2"),
            "f3": f("notes.txt", "text/plain", "rootA", 1000, "m3")},
  "mail": {"a@example.com": {"labels": {"Label_7": "Work"}, "messages": {
     "a1": msg("<one@x>", "hello", ["INBOX", "Label_7"]),
     "a2": msg("<two@x>", "big " + "x" * 5_000_000, ["SENT"]),
     "a3": msg("<three@x>", "rates", ["INBOX", "UNREAD"]),
     "a4": msg("<spam@x>", "win", ["SPAM"])}}}}, open(f"{t}/state.json", "w"))
PY
cp "$T/state.json" "$T/state0.json"
ok() { echo "ok - $*"; }
# Starting a move asks "Start move? [y/N]" on the terminal. Answer yes through a pseudo-terminal.
move_yes() { printf 'y\n' | script -qec "$BIN move" /dev/null | tr -d '\r'; }
approve_yes() { printf 'y\n' | script -qec "$BIN approve" /dev/null | tr -d '\r'; }

# Hold the same OS lease as a running desktop job in a different process.
mkdir -p "$SWYTCHDRIVE_HOME"
(
  flock -n 9
  if "$BIN" setup >"$T/busy" 2>&1; then exit 1; fi
  grep -q 'SwytchDrive is busy' "$T/busy"
  test ! -e "$SWYTCHDRIVE_HOME/swy-project"
) 9>"$SWYTCHDRIVE_HOME/writer.lock"
ok "second process refuses setup before creating a project"

if FAKE_BAD_SCHEMA=1 $BIN setup >"$T/schema" 2>&1; then exit 1; fi
grep -q 'Drive schema mismatch for body.trashed' "$T/schema"
ok "setup refuses a missing Drive body field"
$BIN setup >/dev/null; ok setup
pack="$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/policies.json"
cp "$pack" "$T/original"
printf '%s\n' '{"version":2,"policies":[]}' > "$pack"
cp "$pack" "$T/custom"
if "$BIN" setup >"$T/drift" 2>&1; then exit 1; fi
grep -q 'Local policy pack differs' "$T/drift"
cmp "$pack" "$T/custom"
cp "$T/original" "$pack"
"$BIN" setup >/dev/null
cmp "$pack" "$T/original"
ok "setup preserves custom policies and accepts an unchanged pack"
cp "$T/custom" "$pack"
grep -q -- '--replace-pack' "$T/drift"
$BIN setup --replace-pack > "$T/replace"; grep -q "Old policy pack kept at" "$T/replace"
cmp "$pack" "$T/original"
cmp "$(dirname "$pack")"/backups/policies-*.json "$T/custom"
ok "setup --replace-pack backs up the old pack and installs this version's"
grep -q '"max_response_bytes": 1048576' "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/manifest.json"
ok "setup lets one Drive answer be 1 MB, so a scan lists 1,000 files per billed call"
$BIN login >"$T/login" 2>&1
grep -q "Signed in to Swytchcode" "$T/login"
if grep -q "synthetic-only" "$T/login"; then exit 1; fi
ok "device sign-in never prints its URL"
if $BIN connect dest --email someone-else@example.com >"$T/wrong" 2>&1; then echo "FAIL: wrong email accepted"; exit 1; fi
grep -q "you typed so…e@example.com but signed in as b…@example.com" "$T/wrong" || { cat "$T/wrong"; exit 1; }
# F-184: swy asks before it disconnects, and a wrong account must really be gone afterwards.
connected() { python3 -I -c "import json,sys; print(*sorted(json.load(open(sys.argv[1]))['connected']))" "$FAKE_STATE"; }
test -z "$(connected)" || { echo "FAIL: the wrong account is still connected: $(connected)"; exit 1; }
if FAKE_DISCONNECT_FAILS=1 $BIN connect dest --email someone-else@example.com >"$T/kept" 2>&1; then exit 1; fi
grep -q "may still be connected" "$T/kept" || { cat "$T/kept"; echo "FAIL: a failed disconnect was hidden"; exit 1; }
ok "a wrong account is disconnected, and a failed disconnect is said"
ok "wrong account is refused"
if OPENER_CODE=1 $BIN connect source --email a@example.com >"$T/failed" 2>&1; then exit 1; fi
grep -q "Browser launch failed" "$T/failed"
$BIN connect source --email a@example.com >"$T/sent" 2>&1
if grep -q 'https://' "$T/sent" "$T/failed"; then exit 1; fi
ok "connect A, reject failed opener and suppress private links"
# F-234: another Swytchcode account signs in, and the project still names the first one's workspace.
wsp() { python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1])); w=json.loads(sys.argv[2]); w is None or s.update(workspaces=w); json.dump(s, open(sys.argv[1], "w")); print(*sorted(s["workspaces"]))' "$FAKE_STATE" "${1:-null}"; }
linked() { python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["workspace"])' "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/tooling.json"; }
[ "$(wsp)" = swytchdrive ] && [ "$(linked)" = swytchdrive ]
own=$(python3 -I -c 'import json,sys; print(json.dumps(json.load(open(sys.argv[1]))["workspaces"]))' "$FAKE_STATE")
wsp '{}' >/dev/null; $BIN connect source --email a@example.com >/dev/null 2>&1
[ "$(wsp)" = swytchdrive ]; ok "an account without a workspace gets one by itself"
wsp '{"team":"33333333-3333-4333-8333-333333333333","photos":"44444444-4444-4444-8444-444444444444"}' >/dev/null
if $BIN connect source --email a@example.com >"$T/ws" 2>&1; then exit 1; fi; grep -q "E-113" "$T/ws"
if $BIN setup >"$T/ws" 2>&1; then exit 1; fi; grep -q "these workspaces: team, photos" "$T/ws"
if $BIN setup --workspace tema >"$T/ws" 2>&1; then exit 1; fi; grep -q 'no workspace named "tema"' "$T/ws"; [ "$(linked)" = swytchdrive ]
$BIN setup --workspace photos >/dev/null; [ "$(linked)" = photos ]; $BIN connect source --email a@example.com >/dev/null 2>&1
ok "an account with several is asked, a typo makes none, and the choice is used"
wsp "$own" >/dev/null; $BIN connect source --email a@example.com >/dev/null 2>&1; [ "$(linked)" = swytchdrive ]; ok "the first account gets its own workspace back"
SWYTCHDRIVE_HOME=$T/fresh $BIN setup >/dev/null; [ "$(SWYTCHDRIVE_HOME=$T/fresh linked)" = swytchdrive ]; ok "a first setup, already signed in, uses the account's workspace"
$BIN connect dest --email B@Example.com >/dev/null; ok "connect B (email check ignores case)"
$BIN status > "$T/st.txt" 2> "$T/st.err"; grep -q "20 GB plan" "$T/st.txt"; ok "status shows plan from limit"
grep -q "^Swytchcode calls: 2 this run, [0-9]* this month on this device.$" "$T/st.err"
$BIN ready | python3 -I -c "import json,sys; u=json.load(sys.stdin)['swytchcode_calls']; assert u['calls'] >= 4 and len(u['month']) == 7, u"
if $BIN ls 2>&1 | grep -q "Swytchcode calls"; then echo "FAIL: a command with no calls reported some"; exit 1; fi
ok "billed Swytchcode calls are counted per run and per month on this device"
for list in job_files cleanup_files; do
  path="$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/$list.txt"
  echo synthetic > "$path"
  if "$BIN" preflight >"$T/open-list" 2>&1; then exit 1; fi
  grep -q "write list is open" "$T/open-list"
  grep -q '^synthetic$' "$path"
  : > "$path"
done
"$BIN" preflight --folder Photos > "$T/report"
python3 -I - "$T/report" <<'CHECK'
import json, sys
report = json.load(open(sys.argv[1]))
assert report["production"] and report["workspace"] == "swytchdrive"
assert report["inventory"] == dict(files=2, subfolders=1, restricted=0, copy_bytes=5<<30)
assert "example.com" not in str(report) and "a.jpg" not in str(report)
CHECK
test ! -e "$SWYTCHDRIVE_HOME/scan.sdv"
ok "preflight refuses open lists and reports only subtree totals without saving a scan"
FAKE_MAX_PAGE=50 $BIN scan 2>/dev/null > "$T/scan.txt"; grep -q "^5 items" "$T/scan.txt"; ok "scan with paging, smaller pages when a response is cut"
FAKE_CRASH_EVERY=1 $BIN scan > "$T/scan2.txt" 2> "$T/scan2.err"; grep -q "^5 items" "$T/scan2.txt"; grep -q "Using the scan from" "$T/scan2.err"
if FAKE_CRASH_EVERY=1 $BIN scan --fresh >/dev/null 2>&1; then echo "FAIL: --fresh did not list A"; exit 1; fi
ok "a second scan within 30 minutes reuses the first without a Swytchcode call; --fresh lists again"
"$BIN" preflight --folder Photos > "$T/report2" 2> "$T/report2.err"; cmp <(python3 -I -c "import json,sys;print(json.load(open(sys.argv[1]))['inventory'])" "$T/report") <(python3 -I -c "import json,sys;print(json.load(open(sys.argv[1]))['inventory'])" "$T/report2")
grep -q "^Swytchcode calls: 2 this run" "$T/report2.err"
ok "preflight --folder uses the recent scan: only the two account checks are billed"
$BIN plan --mode transfer --method F=copy > "$T/plan-mixed.txt"; grep -q "^Photos .*Copy .* 2 " "$T/plan-mixed.txt"; grep -q "^notes.txt .*Transfer ownership" "$T/plan-mixed.txt"; ok "a folder can use its own method"
$BIN plan --mode transfer > "$T/plan.txt"; grep -q "B must accept 3 ownership requests" "$T/plan.txt"
grep -q "^Photos .*Transfer ownership .* 2 " "$T/plan.txt"; ok "plan prints the dry-run table"
if setsid -w $BIN move < /dev/null > "$T/held.txt" 2>&1; then echo "FAIL: move started without a yes"; exit 1; fi
grep -q "HELD" "$T/held.txt"
printf 'n\n' | script -qec "$BIN move" /dev/null > "$T/no.txt" || true
grep -q "not started" "$T/no.txt"
python3 -I -c "import json,sys;s=json.load(open(sys.argv[1]));assert all(x['owner']=='a@example.com' for x in s['files'].values()),'moved without a yes'" "$FAKE_STATE"
ok "move needs a yes on a terminal; no terminal or N moves nothing"

# Agentic mode: the assistant's MCP tools can scan, draft and ask, but never write to Drive.
before=$(python3 -I -c "import json,sys;print(len(json.load(open(sys.argv[1]))['files']))" "$FAKE_STATE")
python3 -I - "$BIN" "$FAKE_STATE" "$SWYTCHDRIVE_HOME" <<'PY'
import json, re, subprocess, sys, os
binary, state, home = sys.argv[1:]
p = subprocess.Popen([binary, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
n = 0
def rpc(method, params=None):
    global n
    n += 1
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params or {}}) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["result"]
def tool(tool_name, **args):
    r = rpc("tools/call", {"name": tool_name, "arguments": args})
    return r["isError"], r.get("structuredContent") or r["content"][0]["text"]
rpc("initialize", {"protocolVersion": "2025-06-18"})
names = {t["name"] for t in rpc("tools/list")["tools"]}
assert names == {"status", "check_accounts", "scan_source", "list_folder", "preview_copy_all", "draft_copy_plan", "request_move", "pause_move", "verify", "list_policies", "draft_policy_preset", "list_setups", "ask_person", "job_status", "cancel_job", "get_spec", "draft_spec", "plan_from_spec", "next_step", "study_source"}, names
err, setups = tool("list_setups"); assert not err and setups["google"]["source_a"] and "supported" in setups and setups["saved_endpoints"] == [], setups
# The app works out the next question: its form is one ask_person takes, and what was said is not asked again.
err, step = tool("next_step"); assert not err and step["next"]["do"] == "ask_person", step
err, shown = tool("ask_person", **step["next"]["with"]); assert not err, shown
err, step = tool("next_step", **{"from": "aws", "to": "r2"}); form = step["next"]["with"]; assert form["fields"][0]["options"] == ["aws"], step
err, shown = tool("ask_person", **form); assert not err, shown
err, step = tool("next_step", **{"from": "google", "to": "r2"}); assert step["next"]["do"] == "tell_person", step
err, step = tool("next_step", **{"from": "google", "to": "google"}); assert step["google_accounts"]["source"] == "a@example.com" and step["next"]["do"] in ("scan_source", "study_source"), step
# A new turn: the two forms above count as changes, and a turn may make 8.
p.stdin.close(); assert p.wait() == 0
p = subprocess.Popen([binary, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
err, msg = tool("ask_person", question="Your API key?", fields=[{"id": "k", "label": "API key", "kind": "text"}]); assert err and "keychain" in msg, msg
err, msg = tool("ask_person", question="Which?", fields=[{"id": "m", "label": "Move", "kind": "choice", "options": ["Only one"]}]); assert err, msg
err, asked = tool("ask_person", question="Which move?", fields=[{"id": "m", "label": "Move", "kind": "choice", "options": ["Drive to Drive", "Drive to S3"]}, {"id": "b", "label": "Account B", "kind": "dest_account"}]); assert not err and asked["state"] == "shown_to_person", asked
sealed = lambda name: b"{" != open(home + "/" + name, "rb").read(1)
assert sealed("agent-ask.sdv")
err, reused = tool("scan_source"); assert not err and reused["state"] == "done" and reused["reused"] and reused["result"]["files"] >= 2 and reused["top_level"], reused
err, started = tool("scan_source", fresh=True); assert not err and started["state"] == "running" and started["job_id"], started
err, again = tool("scan_source"); assert not err and again["job_id"] == started["job_id"], "one scan at a time"
for _ in range(30):
    err, scan = tool("job_status", job_id=started["job_id"]); assert not err, scan
    if scan["state"] != "running": break
assert scan["state"] == "done" and scan["result"]["files"] >= 2, scan
scan["scan_id"] = scan["result"]["scan_id"]
err, msg = tool("job_status", job_id="../job"); assert err, msg
err, st = tool("status"); assert st["background_jobs"][0]["state"] == "done", st
# F-215: looking again within 5 minutes asks Google nothing.
billed = lambda: json.load(open(home + "/usage.json"))["calls"]
seen = billed(); err, st = tool("status"); assert st["source"] == "a@example.com" and billed() == seen, (st, seen, billed())
err, seen = tool("study_source", scan_id=scan["scan_id"]); assert not err and seen["all"]["files"] == scan["result"]["files"] and "rootA" not in json.dumps(seen), seen
assert not re.search(r"\b(rootA|f1)\b", json.dumps(scan).replace(scan["job_id"], "").replace(scan["scan_id"], "")), "Drive IDs must not reach the assistant"
photos = [r["ref"] for r in scan["top_level"] if r["name"] == "Photos"][0]
err, msg = tool("draft_copy_plan", scan_id="stale", refs=[photos]); assert err and "scan changed" in msg
err, msg = tool("ask_person", question="Keys?", fields=[{"id": "k", "label": "Secret key", "kind": "endpoint_keys", "options": ["archive"]}]); assert err, msg
err, msg = tool("ask_person", question="Keys?", fields=[{"id": "k", "label": "Storage access", "kind": "endpoint_keys", "options": ["nope"]}]); assert err and "No saved endpoint" in msg, msg
spec = {"version": 1, "name": "Photos from chat", "source": {"kind": "google_drive", "account": "a@example.com"}, "destination": {"kind": "google_drive", "account": "b@example.com"}}
err, msg = tool("draft_spec", spec=dict(spec, scope={"include": ["F"]})); assert err and "include_refs" in msg, msg
err, msg = tool("draft_spec", spec=dict(spec, delete_source=True)); assert err, msg
err, saved = tool("draft_spec", spec=spec, scan_id=scan["scan_id"], include_refs=[photos]); assert not err and len(saved["spec_hash"]) == 64, saved
err, got = tool("get_spec"); assert not err and got["spec"]["include_refs"] == [photos] and "F" not in json.dumps(got["spec"]["scope"]), got
err, msg = tool("plan_from_spec", spec_hash="0" * 64); assert err and "changed" in msg, msg
err, fromspec = tool("plan_from_spec", spec_hash=saved["spec_hash"]); assert not err and fromspec["plan"]["files"] == 2, fromspec
err, req = tool("request_move", plan_id=fromspec["plan_id"]); assert not err
err, st = tool("status"); assert sealed("agent-request.sdv") and st["move_request_waiting_for_person"]["summary"].startswith("Photos from chat: Copy"), "the card names the spec"
# A new conversation: one message gives the agent 8 changes (F-137), and this script makes more.
p.stdin.close(); p.wait()
p = subprocess.Popen([binary, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
rpc("initialize", {"protocolVersion": "2025-06-18"})
err, plan = tool("draft_copy_plan", scan_id=scan["scan_id"], refs=[photos]); assert not err, plan
assert plan["plan"]["files"] == 2, plan
err, req = tool("request_move", plan_id=plan["plan_id"]); assert not err and req["state"] == "waiting_for_person"
err, st = tool("status"); assert st["move_request_waiting_for_person"]["plan_id"] == plan["plan_id"]
err, _ = tool("pause_move"); assert not err and os.path.exists(home + "/stop-request")
err, msg = tool("delete_files"); assert err
err, pol = tool("list_policies"); assert not err and pol["proposal_waiting_for_person"] is None, pol
err, msg = tool("draft_policy_preset", name="Demo", rules=[{"name": "Open all", "folder": "", "type": "Any", "action": "Any", "effect": "Allow"}]); assert err, msg
err, pre = tool("draft_policy_preset", name="Demo", rules=[{"name": "No videos", "folder": "", "type": "MP4", "action": "Any", "effect": "Block"}]); assert not err and pre["state"] == "waiting_for_person", pre
err, pol = tool("list_policies"); assert pol["active_local_rules"] == [] and pol["proposal_waiting_for_person"]["rules"], pol
err, msg = tool("retire_rule", rule="No videos"); assert err
p.stdin.close(); p.wait()
s = json.load(open(state))
assert all(x["owner"] == "a@example.com" for x in s["files"].values()), "the assistant wrote to Drive"
PY
test "$before" = "$(python3 -I -c "import json,sys;print(len(json.load(open(sys.argv[1]))['files']))" "$FAKE_STATE")"
rm -f "$SWYTCHDRIVE_HOME/agent-request.sdv" "$SWYTCHDRIVE_HOME/stop-request" "$SWYTCHDRIVE_HOME/policy-request.sdv" "$SWYTCHDRIVE_HOME/agent-ask.sdv"
$BIN plan --mode transfer >/dev/null
ok "agentic tools list setups, ask with a short form, scan, draft and request without writing to Drive or exposing Drive IDs"

for flag in FAKE_POLICY_FAIL FAKE_POLICY_WARNING; do
  if (export "$flag=1"; move_yes) > "$T/guard"; then exit 1; fi
  grep -q 'Local policy validation failed' "$T/guard"
  test ! -s "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/job_files.txt"
done
ok "validation errors and schema warnings stop a move before the write list opens"

# Approvals on a phone (fake Telegram): bind with a one-time code, then Deny, then Approve.
python3 -I "$ROOT/tests/fake_telegram.py" > "$T/tg.port" & TG_PID=$!
for _ in $(seq 50); do [ -s "$T/tg.port" ] && break; sleep 0.1; done
TG="http://127.0.0.1:$(cat "$T/tg.port")"; export SWYTCHDRIVE_TELEGRAM_API=$TG
echo "123:fake" | $BIN approvals telegram > "$T/bind.txt" 2> "$T/bind.err" & BIND=$!
for _ in $(seq 50); do grep -q "/start " "$T/bind.err" 2>/dev/null && break; sleep 0.1; done
curl -fsS "$TG/ctl/say?text=$(grep -o '/start [0-9a-f]*' "$T/bind.err" | sed 's/ /%20/')" >/dev/null
wait $BIND; grep -q "Approvals on" "$T/bind.txt"; ok "approvals: bind with a one-time code"
curl -fsS "$TG/ctl/tap?mode=no" >/dev/null
if $BIN move > "$T/deny.txt" 2>&1; then false; fi
grep -q "not approved" "$T/deny.txt"
python3 -I -c "import json,sys;s=json.load(open(sys.argv[1]));assert all(x['owner']=='a@example.com' for x in s['files'].values()),'moved without approval'" "$FAKE_STATE"
ok "approvals: Deny moves nothing"
curl -fsS "$TG/ctl/tap?mode=stranger-then-ok" >/dev/null
FAKE_CRASH_EVERY=4 $BIN move > /dev/null 2> "$T/ok.txt" || true
grep -q "Approved" "$T/ok.txt"
curl -fsS "$TG/ctl/log" | python3 -I -c "import json,sys;l=json.load(sys.stdin);assert any(m.endswith('Approved.') for m in l) and any(m.endswith('Denied.') for m in l),l"
ok "approvals: Approve lets the move run"
$BIN approvals off >/dev/null; unset SWYTCHDRIVE_TELEGRAM_API; ok "approvals off"

# Interrupted runs: every 4th call fails, every 2nd folder answer is lost and every 2nd ownership
# offer is withdrawn; re-run like a user would.
grep -q "WAITING .*ownership requests need B" "$T/ok.txt" "$T/ok.out" 2>/dev/null || true
if setsid -w $BIN approve < /dev/null > "$T/held2.txt" 2>&1; then echo "FAIL: accepted without a terminal"; exit 1; fi
grep -q "HELD  OW-" "$T/held2.txt"
printf 'n\n' | script -qec "$BIN approve" /dev/null > "$T/defer.txt"; grep -q "Deferred" "$T/defer.txt"
python3 -I -c "import json,sys;s=json.load(open(sys.argv[1]));assert not any(x['owner']=='b@example.com' for k,x in s['files'].items() if k in('f1','f2','f3')),'B owns a file nobody accepted'" "$FAKE_STATE"
ok "ownership waits for B: no terminal or N accepts nothing"
for i in $(seq 1 15); do
  FAKE_CRASH_EVERY=4 FAKE_LOSE_CREATE_REPLY_EVERY=2 FAKE_DROP_OFFER_EVERY=2 move_yes > "$T/move.txt" || true
  grep -q "^5 of 5 done" "$T/move.txt" && break
  approve_yes > "$T/approve.txt" || true
done
grep -q "^5 of 5 done" "$T/move.txt"; ok "move finishes across interruptions"
$BIN verify > "$T/v.txt"; grep -q "^5 of 5 items verified" "$T/v.txt"
python3 -I -c "import json,sys;g=json.load(open(sys.argv[1])).get('gets',0);assert g==0,g" "$FAKE_STATE"
ok "verify from one listing, no per-file reads"
FAKE_SLOW_DOWN_EVERY=2 $BIN verify > "$T/v2.txt"; grep -q "^5 of 5 items verified" "$T/v2.txt"
ok "backs off and retries when Google says slow down"

python3 -I - "$T" <<'PY'
import json, sys
s = json.load(open(sys.argv[1] + "/state.json"))
fl = s["files"]
for k in ("f1", "f2", "f3"):
    assert fl[k]["owner"] == "b@example.com", (k, fl[k])
root = [k for k, x in fl.items() if x["name"] == "From a@example.com"][0]
photos = [k for k, x in fl.items() if x["name"] == "Photos" and x["owner"] == "b@example.com"][0]
year = [k for k, x in fl.items() if x["name"] == "2024" and x["owner"] == "b@example.com"][0]
assert fl[photos]["parents"] == [root] and fl["f1"]["parents"] == [photos]
assert fl[year]["parents"] == [photos] and fl["f2"]["parents"] == [year] and fl["f3"]["parents"] == [root]
assert sum(1 for x in fl.values() if x["name"] == "Photos") == 2, "folders must not be duplicated by retries"
assert sum(1 for x in fl.values() if x["name"] == "2024") == 2, "folders must not be duplicated by retries"
assert sum(1 for x in fl.values() if x["name"].startswith("From ")) == 1, "the root must not be duplicated by retries"
print("ok - B owns everything, in the same folder structure, no duplicates")
PY

# Copy mode with lost replies: a copy whose answer never arrived is found by its tag, not made twice.
python3 -I - "$FAKE_STATE" <<'PY2'
import json, sys
p = sys.argv[1]; s = json.load(open(p))
for k in ("f1", "f2", "f3"):
    s["files"][k].update(owner="a@example.com", perms={}, pending=None)
s["files"] = {k: v for k, v in s["files"].items() if v["owner"] == "a@example.com"}
json.dump(s, open(p, "w"))
PY2
rm -f "$SWYTCHDRIVE_HOME/job.db"
$BIN plan --mode copy >/dev/null
for i in $(seq 1 15); do
  FAKE_LOSE_COPY_REPLY_EVERY=3 move_yes > "$T/copy.txt" || true
  grep -q "^5 of 5 done" "$T/copy.txt" && break
done
grep -q "^5 of 5 done" "$T/copy.txt"
python3 -I - "$FAKE_STATE" <<'PY2'
import json, sys
fl = json.load(open(sys.argv[1]))["files"]
for name in ("a.jpg", "b.jpg", "notes.txt"):
    n = sum(1 for x in fl.values() if x["name"] == name and x["owner"] == "b@example.com")
    assert n == 1, (name, n)
PY2
ok "copy mode: lost replies never make a second copy"

# Fewer calls per copy (F-157) and no access left behind (F-158): folder F holds f1 and G/f2, so
# it is shared once; f3 sits at the top and gets its own share. Once every copy has landed, both
# shares are taken back. A copy Google refuses while the folder share spreads falls back to a
# file share in the same run. Without the delete method in the catalog, the move still finishes
# and says what B can still read.
fresh_copy() {
  python3 -I - "$FAKE_STATE" <<'PY2'
import json, sys
p = sys.argv[1]; s = json.load(open(p))
s["files"] = {k: v for k, v in s["files"].items() if k in ("F", "G", "f1", "f2", "f3")}
for k, v in s["files"].items():
    v.update(owner="a@example.com", perms={}, pending=None,
             parents=[{"F": "rootA", "f1": "F", "G": "F", "f2": "G", "f3": "rootA"}[k]])
for k in ("shares", "unshares", "lagged"):
    s.pop(k, None)
json.dump(s, open(p, "w"))
PY2
  rm -f "$SWYTCHDRIVE_HOME/job.db"
  $BIN plan --mode copy >/dev/null
}
counts() { python3 -I -c "import json,sys;s=json.load(open(sys.argv[1]));print(s.get('shares',0),s.get('unshares',0),sum(1 for k,x in s['files'].items() if k in('F','G','f1','f2','f3') and x['perms']),sum(1 for x in s['files'].values() if x['owner']=='b@example.com' and x['mime']!='application/vnd.google-apps.folder'))" "$FAKE_STATE"; }
fresh_copy
move_yes > "$T/share.txt"
grep -q "^5 of 5 done" "$T/share.txt"
test "$(counts)" = "2 2 0 3" || { echo "FAIL: shares, unshares, files B can still read, copies: $(counts)"; exit 1; }
! grep -q "^ACCESS" "$T/share.txt"
fresh_copy
FAKE_SHARE_LAG=1 move_yes > "$T/share.txt"
grep -q "^5 of 5 done" "$T/share.txt"
test "$(counts)" = "3 3 0 3" || { echo "FAIL: lagging folder share: $(counts)"; exit 1; }
SWYTCHDRIVE_SHARE_EACH_FILE=1 fresh_copy
SWYTCHDRIVE_SHARE_EACH_FILE=1 move_yes > "$T/share.txt"
test "$(counts)" = "3 3 0 3" || { echo "FAIL: one share per file: $(counts)"; exit 1; }
# F-179: B could open f1 and all of G before the move. That access is not ours: nothing new is
# shared for them, only f3 is, and after the move B can still open what it could before.
before_access() {
  python3 -I - "$FAKE_STATE" <<'PY2'
import hashlib, json, sys
p = sys.argv[1]; s = json.load(open(p)); b = "b@example.com"
for k in ("f1", "G"):
    s["files"][k]["perms"] = {"p-" + hashlib.sha1(b.encode()).hexdigest()[:6]: b}
json.dump(s, open(p, "w"))
PY2
}
kept() { python3 -I -c "import json,sys;s=json.load(open(sys.argv[1]));print(*sorted(k for k,x in s['files'].items() if x['owner']=='a@example.com' and x['perms']))" "$FAKE_STATE"; }
for how in "" 1; do
  fresh_copy
  before_access
  FAKE_NO_PERMISSION_IDS=$how $BIN scan --fresh >/dev/null
  rm -f "$SWYTCHDRIVE_HOME/job.db"
  $BIN plan --mode copy >/dev/null
  move_yes > "$T/share.txt"
  grep -q "^5 of 5 done" "$T/share.txt"
  test "$(kept)" = "G f1" || { echo "FAIL: B's own access after the move (no ids: '$how'): $(kept)"; exit 1; }
done
fresh_copy
$BIN scan --fresh >/dev/null
rm -f "$SWYTCHDRIVE_HOME/job.db"; $BIN plan --mode copy >/dev/null
ok "access B had before the move is still there after it"
# F-179: one file Google won't copy must not keep a whole folder open to B. The retry shares again.
FAKE_FAIL_COPY=f2 move_yes > "$T/share.txt"
grep -q "^4 of 5 done. 1 failed" "$T/share.txt"
test -z "$(kept)" || { echo "FAIL: B can still open after a failed copy: $(kept)"; exit 1; }
move_yes > "$T/share.txt"
grep -q "^5 of 5 done" "$T/share.txt"
test -z "$(kept)" || { echo "FAIL: B can still open after the retry: $(kept)"; exit 1; }
ok "a failed copy leaves no share open, and its retry works"
# A catalog without the permission delete: the copy finishes, the shares stay and are named.
python3 -I - "$FAKE_STATE" "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/tooling.json" <<'PY2'
import json, sys
s = json.load(open(sys.argv[1])); s["methods"].remove("drive.file.permissions.delete"); json.dump(s, open(sys.argv[1], "w"))
t = json.load(open(sys.argv[2])); t["tools"].pop("drive.file.permissions.delete"); json.dump(t, open(sys.argv[2], "w"))
PY2
fresh_copy
FAKE_NO_DELETE=1 move_yes > "$T/share.txt"
grep -q "^5 of 5 done" "$T/share.txt"
grep -q "^ACCESS    B can still read 2 of A's originals" "$T/share.txt"
test "$(counts)" = "2 0 2 3" || { echo "FAIL: without delete: $(counts)"; exit 1; }
# Setup again enables it; the next run takes the access back and copies nothing more.
$BIN setup >/dev/null 2>&1 || true
move_yes > "$T/share.txt"
test "$(counts)" = "2 2 0 3" || { echo "FAIL: access left after setup: $(counts)"; exit 1; }
ok "copy shares a whole folder once, falls back per file while it spreads, and takes all access back afterwards"

# Space check: a 2 GB destination can't take 5 GB.
python3 -I -c "import json,sys;p=sys.argv[1];s=json.load(open(p));s['limits']['b@example.com']=2*(1<<30);[x.update(owner='a@example.com') for k,x in s['files'].items() if k in('f1','f2','f3')];json.dump(s,open(p,'w'))" "$FAKE_STATE"
rm -f "$SWYTCHDRIVE_HOME/job.db"
if $BIN plan --mode transfer >/dev/null 2>&1; then echo "FAIL: plan ignored space"; exit 1; fi
ok "plan refuses when B is too small"

# Policy gate: if the destination allowlist doesn't match, Swytchcode blocks the share and we report it.
python3 -I -c "import json,sys;p=sys.argv[1];s=json.load(open(p));s['limits']['b@example.com']=20*(1<<30);json.dump(s,open(p,'w'))" "$FAKE_STATE"
$BIN plan --mode transfer >/dev/null
echo "attacker@example.com" > "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/dest_accounts.txt"
move_yes > "$T/blocked.txt" || true
grep -q "blocked by Swytchcode policy: Files can only be shared with the destination account" "$T/blocked.txt"
grep -q "3 failed" "$T/blocked.txt"; ok "policy block is shown and nothing moves"
$BIN log > "$T/log.txt"; grep -q "BLOCK  *Blocked or withheld" "$T/log.txt"; grep -q "ALLOW  *Succeeded" "$T/log.txt"
$BIN log --csv "$T/log.csv" >/dev/null; ! grep -q "a.jpg" "$T/log.csv"; ok "audit log records every call, the export has no file names"
$BIN log --jsonl "$T/log.jsonl" >/dev/null; python3 -I -c "import json,sys;[json.loads(l)['decision'] for l in open(sys.argv[1])]" "$T/log.jsonl"; ! grep -q "a.jpg" "$T/log.jsonl"; ok "JSONL export parses and has no file names"
$BIN log --verify > "$T/chain.out"; grep -q "Chain intact." "$T/chain.out"
cp "$SWYTCHDRIVE_HOME/calls.log" "$T/calls.bak"; sed -i 2d "$SWYTCHDRIVE_HOME/calls.log"
if $BIN log --verify >/dev/null 2>&1; then echo "FAIL: a removed audit line went unnoticed"; exit 1; fi
sed '$d' "$T/calls.bak" > "$SWYTCHDRIVE_HOME/calls.log"
if $BIN log --verify >/dev/null 2>&1; then echo "FAIL: a line cut from the end went unnoticed"; exit 1; fi
rm "$SWYTCHDRIVE_HOME/calls.log"
if $BIN log --verify >/dev/null 2>&1; then echo "FAIL: a deleted audit log went unnoticed"; exit 1; fi
cp "$T/calls.bak" "$SWYTCHDRIVE_HOME/calls.log"; $BIN log --verify >/dev/null; ok "the audit log is a hash chain: a removed line, a cut end and a deleted log are caught"
$BIN report --out "$T/report.json" >/dev/null
$BIN report --verify "$T/report.json" > "$T/report.out"; grep -q "Signatures OK" "$T/report.out"
$BIN report --verify "$T/report.json" --signer "$($BIN report --signer)" >/dev/null
! grep -q "a.jpg" "$T/report.json"
python3 -I - "$T/report.json" "$T/forged.json" <<'FORGE'
import json, sys
r = json.load(open(sys.argv[1])); b = json.loads(r["body"])
assert b["audit_log"]["intact"] and b["audit_log"]["head_sha256"]
b["items"]["failed"] = 0; b["items"]["verified"] += 1; r["body"] = json.dumps(b)
json.dump(r, open(sys.argv[2], "w"))
FORGE
if $BIN report --verify "$T/forged.json" >/dev/null 2>&1; then echo "FAIL: an edited report passed"; exit 1; fi
ok "the move report is signed (ML-DSA-65 + Ed25519), has no file names, and an edit is caught"

# Outside a run the plan's list is closed, so a write to any file is blocked.
[ ! -s "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/job_files.txt" ]; ok "no job, no writes: list is empty after a run"

# State on disk is encrypted.
if grep -aq "a.jpg" "$SWYTCHDRIVE_HOME/scan.sdv"; then echo "FAIL: scan stored in clear"; exit 1; fi
if grep -aEq 'google-drive|drive[.](about|file)[.]' "$SWYTCHDRIVE_HOME/calls.log"; then echo "FAIL: audit log stored in clear"; exit 1; fi
ok "local state is encrypted"
# Data key rotation: state is rewritten with a new key; the plan, the scan, the audit chain and
# the signed report all still open and check out.
$BIN status > "$T/status-before.txt" 2>&1; k1=$($BIN keys)
$BIN keys rotate > "$T/rotate.txt"; grep -q "^Rotated: data key " "$T/rotate.txt"
k2=$($BIN keys); [ "$k1" != "$k2" ]
$BIN status > "$T/status-after.txt" 2>&1; python3 -I - "$T/status-before.txt" "$T/status-after.txt" <<'STATUS'
import pathlib, re, sys
def snapshot(path):
    text = pathlib.Path(path).read_text()
    line = r"^Swytchcode calls: 2 this run, ([0-9]+) this month on this device\.$"
    total, = re.findall(line, text, re.M)
    return re.sub(line, "", text, flags=re.M), int(total)
before, first = snapshot(sys.argv[1])
after, second = snapshot(sys.argv[2])
assert before == after and second == first + 2, (first, second)
STATUS
$BIN ls >/dev/null; $BIN log --verify > "$T/chain2.out"; grep -q "Chain intact." "$T/chain2.out"
$BIN report --verify "$T/report.json" > "$T/report2.out"; grep -q "Signatures OK" "$T/report2.out"
[ "$(head -c4 "$SWYTCHDRIVE_HOME/scan.sdv")" = SDV2 ]
ok "keys rotate: new data key, state rewritten, plan, scan, audit chain and report still open"
# Gmail: plan reads A, move imports into B with labels, a lost reply is not imported twice,
# A stays read-only, and a big message goes through a body file.
mail_yes() { printf 'y\n' | script -qec "$BIN mail move" /dev/null | tr -d '\r'; }
$BIN mail connect source --email a@example.com >"$T/mail-login" 2>&1
$BIN mail connect dest --email b@example.com >>"$T/mail-login" 2>&1
if grep -q 'https://' "$T/mail-login"; then exit 1; fi
ok "mail: both mailboxes connected without logging links"
$BIN mail plan > "$T/mplan.txt"; grep -q "^Messages  3" "$T/mplan.txt"; ok "mail plan lists 3 messages, spam stays in A"
if setsid -w $BIN mail move < /dev/null >/dev/null 2>&1; then echo "FAIL: mail move started without a yes"; exit 1; fi
FAKE_LOSE_IMPORT_REPLY_EVERY=2 mail_yes > /dev/null 2>&1 || true
mail_yes > "$T/mmove.txt" 2>&1
grep -q "3 of 3 imported" "$T/mmove.txt"
python3 -I - "$FAKE_STATE" <<'PY'
import json, sys
s = json.load(open(sys.argv[1]))
b, a = s["mail"]["b@example.com"], s["mail"]["a@example.com"]
ids = sorted(m["msgid"] for m in b["messages"].values())
assert ids == ["one@x", "three@x", "two@x"], ids          # each once, even after a lost reply
work = [m for m in b["messages"].values() if m["msgid"] == "one@x"][0]["labels"]
assert "INBOX" in work and any(b["labels"].get(l) == "Work" for l in work), work
assert len(a["messages"]) == 4 and a["labels"] == {"Label_7": "Work"}   # A untouched
PY
ok "mail move: labels kept, no duplicates after a lost reply, A untouched"
$BIN mail verify | grep -q "^3 of 3 messages verified"; ok "mail verify"
ls "$SWYTCHDRIVE_HOME"/swy-project/.body-* 2>/dev/null && { echo "FAIL: a body file was left behind"; exit 1; }; ok "big message bodies leave no temp files"

# Cleanup of A (optional, off by default): only verified copies, one reviewed group at a time,
# Trash only, both sides rechecked right before each call.
python3 -I - "$FAKE_STATE" <<'PY'
import json, sys
p = sys.argv[1]; s = json.load(open(p))
s["files"] = {k: dict(v, owner="a@example.com", perms={}, pending=None) for k, v in s["files"].items() if k in ("F", "G", "f1", "f2", "f3")}
json.dump(s, open(p, "w"))
PY
echo "b@example.com" > "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/dest_accounts.txt"
rm -f "$SWYTCHDRIVE_HOME/job.db"; $BIN plan --mode copy >/dev/null; move_yes >/dev/null; $BIN verify | grep -q "^5 of 5 items verified"
trash_yes() { printf 'y\n' | script -qec "$BIN cleanup trash $1" /dev/null | tr -d '\r'; }
trashed() { python3 -I -c "import json,sys;print(sorted(k for k,x in json.load(open(sys.argv[1]))['files'].items() if x.get('trashed')))" "$FAKE_STATE"; }
if $BIN cleanup trash TR-01 >/dev/null 2>&1; then echo "FAIL: cleanup ran while off"; exit 1; fi
[ "$(trashed)" = "[]" ]; ok "cleanup is off by default"
$BIN cleanup on >/dev/null
$BIN cleanup review > "$T/cr.txt"; grep -q "^TR-01 .* 2 files .*Photos" "$T/cr.txt"; grep -q "^TR-02 .* 1 files .*My Drive" "$T/cr.txt"; ok "cleanup review groups verified copies by folder"
if setsid -w $BIN cleanup trash TR-01 < /dev/null > "$T/ch.txt" 2>&1; then echo "FAIL: trashed without a yes"; exit 1; fi
grep -q "HELD" "$T/ch.txt"
printf 'n\n' | script -qec "$BIN cleanup trash TR-01" /dev/null > "$T/cn.txt"; grep -q "Deferred" "$T/cn.txt"
[ "$(trashed)" = "[]" ]; ok "trash needs a yes on a terminal; no terminal or N trashes nothing"
python3 -I -c "import json,sys;p=sys.argv[1];s=json.load(open(p));s['files']['f2']['md5']='edited';json.dump(s,open(p,'w'))" "$FAKE_STATE"
FAKE_LOSE_TRASH_REPLY_EVERY=1 trash_yes TR-01 > "$T/ct1.txt"; grep -q "STOPPED" "$T/ct1.txt"
trash_yes TR-01 > "$T/ct2.txt"; grep -q "1 trashed · 1 kept in A" "$T/ct2.txt"; grep -q "KEPT .*b.jpg: the original changed after it was copied" "$T/ct2.txt"
[ "$(trashed)" = "['f1']" ]
python3 -I - "$FAKE_STATE" <<'PY'
import json, sys
fl = json.load(open(sys.argv[1]))["files"]
assert all(k in fl for k in ("f1", "f2", "f3")), "a file was deleted"
assert sum(1 for x in fl.values() if x["owner"] == "b@example.com" and x["name"] in ("a.jpg", "b.jpg", "notes.txt")) == 3, "B's copies changed"
PY
ok "cleanup trashes only verified originals, keeps a changed one, survives a lost reply, deletes nothing"
[ ! -s "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/cleanup_files.txt" ]; ok "cleanup list is empty after a run"
$BIN cleanup keep TR-02 >/dev/null; $BIN cleanup review | grep -q "^TR-01 .* 1 files"; ! $BIN cleanup review | grep -q "My Drive"; ok "kept originals are not offered again"
$BIN log | grep -F "drive.file.update" >/dev/null; ok "trash calls are in the audit log"
# Start fresh: both Google accounts (Drive and Gmail) disconnect, the share list empties, files
# in Google stay. --sign-out also ends the Swytchcode session.
$BIN reset > "$T/reset.txt"; grep -q "Both Google accounts disconnected" "$T/reset.txt"
python3 -I -c "import json,sys;s=json.load(open(sys.argv[1]));assert s['connected']=={},s['connected'];assert s['logged_in']" "$FAKE_STATE"
[ ! -s "$SWYTCHDRIVE_HOME/swy-project/.swytchcode/integrations/lists/dest_accounts.txt" ]
# F-190: the move is in history, sealed, and nothing is planned any more. The audit log stays.
[ ! -e "$SWYTCHDRIVE_HOME/job.db" ] && [ ! -e "$SWYTCHDRIVE_HOME/scan.sdv" ]
# F-227: the Gmail move too.
[ ! -e "$SWYTCHDRIVE_HOME/mail.sdv" ] && [ ! -e "$SWYTCHDRIVE_HOME/mail.log" ]; ls "$SWYTCHDRIVE_HOME"/moves/*/*.mail.sdv > /dev/null
ls "$SWYTCHDRIVE_HOME"/moves/*/*.head.sdv > /dev/null; ! grep -rqa "example\.com" "$SWYTCHDRIVE_HOME"/moves/*/*.sdv
[ -s "$SWYTCHDRIVE_HOME/calls.log" ]; ok "reset keeps the move in history and the audit log"
$BIN reset > /dev/null; ok "reset disconnects both accounts and is safe to repeat"
echo '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"status","arguments":{}}}' | $BIN mcp 2>/dev/null > "$T/next"
grep -q "ask_person now with these fields: source_account, dest_account" "$T/next"; ok "the agent is told to open the account form when none is connected"
$BIN reset --sign-out | grep -q "signed out of Swytchcode"
python3 -I -c "import json,sys;assert not json.load(open(sys.argv[1]))['logged_in']" "$FAKE_STATE"; ok "reset --sign-out ends the Swytchcode session"
# Swytchcode out of reach: the local copies go, the waiting move request goes, and the reset
# still finishes with a note instead of listing every connection as failed.
echo '{"job_id":"j","fingerprint":"f","summary":"Copy 1 item","at":"now"}' > "$SWYTCHDRIVE_HOME/agent-request.sdv"
FAKE_AUTH_OFFLINE=1 $BIN reset > "$T/reset-offline.txt"; grep -q "only this device was reset" "$T/reset-offline.txt"
[ ! -e "$SWYTCHDRIVE_HOME/agent-request.sdv" ]; ok "reset without a Swytchcode sign-in clears this device and the stale move request"
# Migration spec: checked before saving, unknown fields refused, shown with its hash.
$BIN spec --check "$ROOT/docs/schema/examples/s3-to-r2-delta.json" > "$T/spec.txt"; grep -q "^Valid. Nothing saved." "$T/spec.txt"
rm -f "$SWYTCHDRIVE_HOME/spec.sdv"  # the agent's spec from the MCP block above
if $BIN spec >/dev/null 2>&1; then echo "FAIL: a spec shown before one was saved"; exit 1; fi
sed 's/"version": 1,/"version": 1, "delete_source": true,/' "$ROOT/docs/schema/examples/drive-to-drive.json" > "$T/bad-spec.json"
if $BIN spec --set "$T/bad-spec.json" > "$T/bad-spec.txt" 2>&1; then echo "FAIL: unknown spec field accepted"; exit 1; fi
grep -q "delete_source" "$T/bad-spec.txt"; [ ! -e "$SWYTCHDRIVE_HOME/spec.sdv" ]
$BIN spec --set - < "$ROOT/docs/schema/examples/drive-to-drive.json" > "$T/spec.txt"; grep -q "^Saved." "$T/spec.txt"
$BIN spec > "$T/spec.txt"; grep -qE "^spec [0-9a-f]{64}$" "$T/spec.txt"
$BIN diagnostics | python3 -I -c "import json,sys; d=json.load(sys.stdin); assert d['spec']['method']=='copy' and 'example.com' not in json.dumps(d)"
ok "spec: check, refuse unknown fields, save from stdin, show its hash, diagnostics without accounts"

# Redacted app log (BE-12): by now this home has seen moves, refused calls and failed commands.
log="$($BIN logs --path)/swytchdrive.log"
test "$(stat -c %a "$log")" = 600
test "$(stat -c %a "$(dirname "$log")")" = 700
$BIN logs --all -n 1000 > "$T/applog.txt"
grep -qE " INFO cli (@[a-z0-9]+ )?move started: " "$T/applog.txt"
grep -qE " WARN cli (@[a-z0-9]+ )?swy exec drive\." "$T/applog.txt"
grep -q " ERROR cli " "$T/applog.txt"
! grep -qE 'example\.com|a\.jpg|b\.jpg|notes\.txt|test-pass|'"$HOME" "$T/applog.txt"
$BIN diagnostics | python3 -I -c "import json,sys; d=json.load(sys.stdin); t=d['app_log_tail']; assert t and all('example.com' not in l for l in t), t[-3:]"
SWYTCHDRIVE_LOG=off $BIN logs -n 1 >/dev/null
# F-228: another account's lines are counted, not shown.
echo "2026-12-22T10:00:00Z WARN cli @ffffffff someone else" >> "$log"
$BIN logs -n 1000 > "$T/mine.txt" 2> "$T/mine.err"; ! grep -q "someone else" "$T/mine.txt"; grep -q "belong to another Swytchcode account" "$T/mine.err"
$BIN logs --all | grep -q "someone else"; ! $BIN diagnostics | grep -q "someone else"
ok "app log: 0600, rotating, redacted (no emails, names, passphrase or home), tail in diagnostics"
# Error codes (B6b): a failing command names its code and fix; `errors` lists them.
if $BIN spec --check "$T/bad-spec.json" > "$T/err.txt" 2>&1; then echo "FAIL: bad spec passed"; exit 1; fi
grep -q "^E-303: Check it against docs/schema" "$T/err.txt"
$BIN errors E-204 > "$T/errs.txt"; grep -q "^E-204  Not enough space" "$T/errs.txt"
[ "$($BIN errors | grep -c '^E-')" -ge 57 ]; $BIN errors e-900 > "$T/errs.txt"; grep -q "Unexpected error" "$T/errs.txt"
if $BIN errors E-999 >/dev/null 2>&1; then echo "FAIL: unknown error code listed"; exit 1; fi
ok "errors: a failing command names its code and fix; errors lists the catalogue"
# Gate R script: the whole real path on one small folder, in a fresh home, answering y on a terminal.
(
  export SWYTCHDRIVE_HOME=$T/pilot-home FAKE_STATE=$T/pilot-state.json
  python3 -I -c "import json,sys; s=json.load(open(sys.argv[1])); s['dest_list']=s['dest_list'].replace(sys.argv[3]+'/home/', sys.argv[3]+'/pilot-home/'); json.dump(s, open(sys.argv[2], 'w'))" "$T/state0.json" "$FAKE_STATE" "$T"
  $BIN setup >/dev/null && $BIN login >/dev/null 2>&1
  $BIN connect source --email a@example.com >/dev/null 2>&1 && $BIN connect dest --email b@example.com >/dev/null
  cd "$T" && printf 'y\n' | SD="$BIN" script -qec "$ROOT/scripts/real-pilot.sh G" /dev/null | tr -d '\r' > "$T/pilot.txt"
  r=$(ls -d "$T"/pilot-*/ | head -1)
  grep -q '^PASS Move' "$r/result.txt" && grep -q '^PASS Every item copied and verified' "$r/result.txt" && grep -q '^PASS Audit chain intact' "$r/result.txt" && ! grep -q '^FAIL' "$r/result.txt" || { cat "$T/pilot.txt"; exit 1; }
  ! grep -qE 'example\.com|b\.jpg' "$r/result.txt" "$r/diagnostics.json"
  PILOT_MAX=0 SD="$BIN" "$ROOT/scripts/real-pilot.sh" G > "$T/pilot-big.txt" 2>&1 && exit 1
  # A plan from the saved spec is bound to its hash; a spec naming another account is refused.
  sed 's/"1AbCdEfGhIjK"/"F"/; s/"exclude": \[\]/"exclude": ["G"]/' "$ROOT/docs/schema/examples/drive-to-drive.json" > "$T/pilot-spec.json"
  $BIN spec --set "$T/pilot-spec.json" > /dev/null
  $BIN plan --spec > "$T/plan-spec.txt"; grep -qE "^Plan [0-9a-f]+ bound to spec [0-9a-f]{64}$" "$T/plan-spec.txt"
  grep -q "Photos to the new account" "$T/plan-spec.txt"
  $BIN diagnostics > "$T/pilot-diag.json"; python3 -I -c "import json,sys; p=json.load(open(sys.argv[1]))['progress']; assert p['total']==2, p" "$T/pilot-diag.json"  # Photos and a.jpg; 2024 and b.jpg excluded
  sed 's/b@example.com/c@example.com/' "$T/pilot-spec.json" > "$T/other-spec.json"; $BIN spec --set "$T/other-spec.json" > /dev/null
  if $BIN plan --spec > "$T/plan-other.txt" 2>&1; then echo "FAIL: spec for another account planned"; exit 1; fi
  grep -q "the spec says c…@example.com" "$T/plan-other.txt"
  grep -q '^FAIL Plan is pilot-sized' "$T/pilot-big.txt" && grep -q 'Stopped before moving anything' "$T/pilot-big.txt"
)
ok "real-pilot script passes end to end, shares no names, refuses a plan over its limit; plan --spec binds the spec and excludes a folder"
# Google's 750 GB a day copy limit (B7a): the plan says how many days; the move copies what
# fits, pauses with E-212 and a resume time, and a resume inside the 24 hours copies nothing more.
(
  export SWYTCHDRIVE_HOME=$T/limit-home FAKE_STATE=$T/limit-state.json
  python3 -I -c "
import json,sys
s=json.load(open(sys.argv[1])); s['dest_list']=s['dest_list'].replace(sys.argv[3]+'/home/', sys.argv[3]+'/limit-home/')
s['limits']={'a@example.com': 3*10**12, 'b@example.com': 3*10**12}
s['files']['f1']['size']=500*10**9; s['files']['f2']['size']=400*10**9
json.dump(s, open(sys.argv[2], 'w'))" "$T/state0.json" "$FAKE_STATE" "$T"
  $BIN setup >/dev/null && $BIN login >/dev/null 2>&1
  $BIN connect source --email a@example.com >/dev/null 2>&1 && $BIN connect dest --email b@example.com >/dev/null
  $BIN scan >/dev/null 2>&1
  $BIN plan --select F --mode copy > "$T/limit-plan.txt"; grep -q "at least 2 days" "$T/limit-plan.txt"
  move_yes > "$T/limit-move.txt" 2>&1 || true
  grep -q "750 GB a day copy limit for b…@example.com. Resume after 20" "$T/limit-move.txt" && grep -q "^E-212: " "$T/limit-move.txt" || { cat "$T/limit-move.txt"; exit 1; }
  copies() { python3 -I -c "import json,sys; print(sum(1 for f in json.load(open(sys.argv[1]))['files'].values() if f.get('owner')=='b@example.com' and f['mime']!='application/vnd.google-apps.folder'))" "$FAKE_STATE"; }
  [ "$(copies)" = 1 ]
  move_yes > "$T/limit-again.txt" 2>&1 || true
  grep -q "^E-212: " "$T/limit-again.txt" && grep -q "^Resuming from item " "$T/limit-again.txt" && [ "$(copies)" = 1 ]
  # --wait sleeps until the window reopens instead of stopping; Ctrl-C during the wait stops it.
  printf 'y\n' | script -qec "timeout --foreground -s INT 6 $BIN move --wait" /dev/null | tr -d '\r' > "$T/limit-wait.txt" 2>&1 || true
  grep -q "^Waiting for it (Ctrl-C stops" "$T/limit-wait.txt" && grep -q "^E-212: " "$T/limit-wait.txt" && [ "$(copies)" = 1 ] || { cat "$T/limit-wait.txt"; exit 1; }
)
ok "daily copy limit: the plan names the days, the move pauses at 750 GB with E-212, copies nothing more inside 24 hours, and --wait waits until Ctrl-C"
# Recovery drill (F-230): the data folder of a half-done move is put back on another computer. A
# wrong passphrase opens nothing and changes nothing; the right one goes on where it stopped.
(
  export SWYTCHDRIVE_HOME=$T/drill-home FAKE_STATE=$T/drill-state.json
  python3 -I -c "import json,sys; s=json.load(open(sys.argv[1])); s['dest_list']=s['dest_list'].replace(sys.argv[3]+'/home/', sys.argv[3]+'/drill-home/'); s['files']['f1']['size']=1000; json.dump(s, open(sys.argv[2], 'w'))" "$T/state0.json" "$FAKE_STATE" "$T"
  $BIN setup >/dev/null && $BIN login >/dev/null 2>&1
  $BIN connect source --email a@example.com >/dev/null 2>&1 && $BIN connect dest --email b@example.com >/dev/null
  $BIN scan >/dev/null 2>&1
  copies() { python3 -I -c "import json,sys; print(sum(1 for f in json.load(open(sys.argv[1]))['files'].values() if f.get('owner')=='b@example.com' and f['mime']!='application/vnd.google-apps.folder'))" "$FAKE_STATE"; }
  $BIN plan --select F --mode copy >/dev/null
  printf 'y\n' | script -qec "$BIN move --first 1" /dev/null >/dev/null; [ "$(copies)" = 1 ]
  tar -C "$SWYTCHDRIVE_HOME" -cf "$T/backup.tar" . && rm -rf "$SWYTCHDRIVE_HOME"
  export SWYTCHDRIVE_HOME=$T/new-computer; mkdir -m 700 "$SWYTCHDRIVE_HOME"; tar -C "$SWYTCHDRIVE_HOME" -xpf "$T/backup.tar"
  sed -i 's#/drill-home/#/new-computer/#' "$FAKE_STATE"
  kept() { (cd "$SWYTCHDRIVE_HOME" && find . -type f \( -name '*.sdv' -o -name 'job.db' -o -path './secrets/*' \) -exec sha256sum {} + | sort -k2); }
  kept > "$T/drill-before.txt"; grep -q job.db "$T/drill-before.txt"
  if printf 'y\n' | SWYTCHDRIVE_PASSPHRASE=not-this-one script -qec "$BIN move" /dev/null > "$T/drill-wrong.txt" 2>&1; then echo "FAIL: a wrong passphrase started a move"; exit 1; fi
  grep -q "wrong key" "$T/drill-wrong.txt" || { cat "$T/drill-wrong.txt"; exit 1; }
  kept | cmp - "$T/drill-before.txt"; [ "$(copies)" = 1 ]
  move_yes > "$T/drill-move.txt"; [ "$(copies)" = 2 ] || { cat "$T/drill-move.txt"; exit 1; }
  $BIN verify > "$T/drill-verify.txt"; grep -q "^4 of 4 items verified" "$T/drill-verify.txt" || { cat "$T/drill-verify.txt"; exit 1; }
)
ok "recovery drill: a half-done move goes on from a restored data folder, copies nothing twice, and a wrong passphrase changes nothing"
# Spec conflicts "skip" (B7a): a second move of the same folder leaves out what B already has.
(
  export SWYTCHDRIVE_HOME=$T/skip-home FAKE_STATE=$T/skip-state.json
  python3 -I -c "import json,sys; s=json.load(open(sys.argv[1])); s['dest_list']=s['dest_list'].replace(sys.argv[3]+'/home/', sys.argv[3]+'/skip-home/'); json.dump(s, open(sys.argv[2], 'w'))" "$T/state0.json" "$FAKE_STATE" "$T"
  $BIN setup >/dev/null && $BIN login >/dev/null 2>&1
  $BIN connect source --email a@example.com >/dev/null 2>&1 && $BIN connect dest --email b@example.com >/dev/null
  $BIN scan >/dev/null 2>&1
  copies() { python3 -I -c "import json,sys; print(sum(1 for f in json.load(open(sys.argv[1]))['files'].values() if f.get('owner')=='b@example.com' and f['mime']!='application/vnd.google-apps.folder'))" "$FAKE_STATE"; }
  $BIN plan --select G --mode copy >/dev/null && move_yes >/dev/null; [ "$(copies)" = 1 ]
  sed 's/"1AbCdEfGhIjK"/"F"/; s/"keep_both"/"skip"/' "$ROOT/docs/schema/examples/drive-to-drive.json" > "$T/skip-spec.json"
  $BIN spec --set "$T/skip-spec.json" >/dev/null && $BIN plan --spec >/dev/null && move_yes >/dev/null
  [ "$(copies)" = 2 ] || { echo "FAIL: copies $(copies)"; exit 1; }  # a.jpg copied, b.jpg left out (3 = two folders and a.jpg)
  $BIN verify > "$T/skip-verify.txt"; grep -q "^3 of 3 items verified" "$T/skip-verify.txt" || { cat "$T/skip-verify.txt"; exit 1; }
  # A folder with its own method: 2024 transfers, the rest of Photos copies.
  python3 -I -c "import json,sys; s=json.load(open(sys.argv[1])); s['methods']={'G':'transfer'}; s['conflicts']='keep_both'; json.dump(s, open(sys.argv[1],'w'))" "$T/skip-spec.json"
  $BIN spec --set "$T/skip-spec.json" > "$T/methods-spec.txt"; grep -q "1 folder with its own method" "$T/methods-spec.txt"
  $BIN plan --spec > "$T/methods-plan.txt"; grep -qE "^Photos +Transfer and copy " "$T/methods-plan.txt" || { cat "$T/methods-plan.txt"; exit 1; }
)
ok "spec conflicts skip leaves out what an earlier move copied; a folder's own method from the spec reaches the plan"
# Delta runs (B7b): the next plan from a delta spec holds only new and changed files, in the
# same folders in B; with nothing changed it says so and saves nothing.
(
  export SWYTCHDRIVE_HOME=$T/delta-home FAKE_STATE=$T/delta-state.json
  python3 -I -c "import json,sys; s=json.load(open(sys.argv[1])); s['dest_list']=s['dest_list'].replace(sys.argv[3]+'/home/', sys.argv[3]+'/delta-home/'); json.dump(s, open(sys.argv[2], 'w'))" "$T/state0.json" "$FAKE_STATE" "$T"
  $BIN setup >/dev/null && $BIN login >/dev/null 2>&1
  $BIN connect source --email a@example.com >/dev/null 2>&1 && $BIN connect dest --email b@example.com >/dev/null
  count() { python3 -I -c "import json,sys; fs=json.load(open(sys.argv[1]))['files'].values(); print(sum(1 for f in fs if f.get('owner')=='b@example.com' and (f['mime']=='application/vnd.google-apps.folder')==(sys.argv[2]=='folders')))" "$FAKE_STATE" "$1"; }
  sed 's/"1AbCdEfGhIjK"/"F"/; s/"kind": "once"/"kind": "delta", "every_hours": 24/' "$ROOT/docs/schema/examples/drive-to-drive.json" > "$T/delta-spec.json"
  $BIN spec --set "$T/delta-spec.json" >/dev/null && $BIN scan >/dev/null 2>&1 && $BIN plan --spec >/dev/null && move_yes >/dev/null
  [ "$(count files)" = 2 ] && folders=$(count folders)
  # In A: a.jpg is edited and a new file appears in 2024.
  python3 -I -c "
import json,sys
s=json.load(open(sys.argv[1])); s['files']['f1']['md5']='m1-edited'; s['files']['f1']['modified']='2026-02-01T00:00:00Z'
s['files']['f4']=dict(s['files']['f2'], name='c.jpg', md5='m4', app={})
json.dump(s, open(sys.argv[1],'w'))" "$FAKE_STATE"
  $BIN spec > "$T/delta-spec.txt"; grep -qE "^next delta run due 20[0-9-]+T" "$T/delta-spec.txt" || { cat "$T/delta-spec.txt"; exit 1; }
  $BIN scan >/dev/null 2>&1 && $BIN plan --spec > "$T/delta-plan.txt"
  grep -q "^Delta    1 items unchanged since the last run are left out." "$T/delta-plan.txt" || { cat "$T/delta-plan.txt"; exit 1; }
  move_yes >/dev/null
  [ "$(count files)" = 4 ] && [ "$(count folders)" = "$folders" ] || { echo "FAIL: files $(count files) folders $(count folders) (was $folders)"; exit 1; }
  $BIN verify > "$T/delta-verify.txt"; grep -qE "^[0-9]+ of [0-9]+ items verified" "$T/delta-verify.txt" || { cat "$T/delta-verify.txt"; exit 1; }
  $BIN scan >/dev/null 2>&1
  if $BIN plan --spec > "$T/delta-none.txt" 2>&1; then echo "FAIL: an empty delta was planned"; exit 1; fi
  grep -q "Nothing new or changed since the last run" "$T/delta-none.txt"
)
ok "delta: only new and changed files, into the same folders in B; nothing changed means no plan"

# Endpoints managed without editing files (UX-7): list, then forget; the storage itself stays.
mkdir -p "$SWYTCHDRIVE_HOME/endpoints" "$T/disk"; echo hi > "$T/disk/a.txt"
printf 'name = "spare"\nkind = "local"\nroot = "%s"\n' "$T/disk" > "$SWYTCHDRIVE_HOME/endpoints/spare.toml"
$BIN objects endpoints | grep -qE '^spare +local .*no keys needed +not a destination'
$BIN objects forget spare | grep -q "spare forgotten"
test ! -e "$SWYTCHDRIVE_HOME/endpoints/spare.toml" && test -e "$T/disk/a.txt"
if $BIN objects forget spare 2>/dev/null; then echo "FAIL: forgot a missing endpoint"; exit 1; fi
ok "objects endpoints lists saved endpoints; forget removes the file, keeps the storage"
# Object storage plans from the spec (AR-5, part): endpoint to endpoint, one prefix, nothing written.
mkdir -p "$T/old/photos" "$T/new/photos"; echo aaaa > "$T/old/photos/a.jpg"; echo bb > "$T/old/photos/b.jpg"; echo bb > "$T/new/photos/b.jpg"; echo c > "$T/old/c.txt"
printf 'name = "old"\nkind = "local"\nroot = "%s"\n' "$T/old" > "$SWYTCHDRIVE_HOME/endpoints/old.toml"
printf 'name = "new"\nkind = "local"\nroot = "%s"\n' "$T/new" > "$SWYTCHDRIVE_HOME/endpoints/new.toml"
printf '{"version":1,"name":"Old disk to new","source":{"kind":"endpoint","name":"old"},"destination":{"kind":"endpoint","name":"new"},"scope":{"include":["photos/"]}}' > "$T/obj-spec.json"
$BIN spec --set "$T/obj-spec.json" > /dev/null
$BIN plan --spec > "$T/obj-plan.txt" || { cat "$T/obj-plan.txt"; exit 1; }
grep -qE "^1 objects, .* to copy\. 1 skipped\. Nothing changed yet\.$" "$T/obj-plan.txt" || { cat "$T/obj-plan.txt"; exit 1; }
grep -qE "^Copy it with: swytchdrive objects copy .*/objects-plans/[0-9a-f]{12}\.db --approve [0-9a-f]{64}$" "$T/obj-plan.txt"
[ "$(ls "$T/new/photos")" = "b.jpg" ] || { echo "FAIL: planning wrote to the destination"; exit 1; }
[ "$(stat -c %a "$SWYTCHDRIVE_HOME/objects-plans")" = 700 ]
mkdir -p "$T/old/docs"; echo dd > "$T/old/docs/d.txt"
printf '{"version":1,"name":"Two folders","source":{"kind":"endpoint","name":"old"},"destination":{"kind":"endpoint","name":"new"},"scope":{"include":["photos/","docs/"],"exclude":["docs/tmp/"]}}' > "$T/obj-two.json"
$BIN spec --set "$T/obj-two.json" > /dev/null
$BIN plan --spec > "$T/obj-two.txt" || { cat "$T/obj-two.txt"; exit 1; }
grep -qE "^2 objects, .* to copy\. 1 skipped\." "$T/obj-two.txt" || { cat "$T/obj-two.txt"; exit 1; }
ok "plan --spec builds an object storage plan between endpoints, writes nothing, takes several folders and leaves some out"

# Many accounts (F-213): a list from a CSV file, wrong lines named, and the saved plan's pair says where it stands.
printf 'from,to\na@example.com,b@example.com\nasha@old.example,asha@new.example,Asha\nomar@old.example\n' > "$T/team.csv"
if $BIN pairs --add "$T/team.csv" > "$T/pairs.txt" 2>&1; then echo "a wrong line was accepted"; exit 1; fi
grep -q "^2 pairs added" "$T/pairs.txt" && grep -q "line 4: needs two email addresses" "$T/pairs.txt" || { cat "$T/pairs.txt"; exit 1; }
$BIN pairs > "$T/pairs.txt"
grep -qE "^waiting +- +asha@old.example -> asha@new.example" "$T/pairs.txt" && ! grep -qE "^waiting .*a@example.com -> b@" "$T/pairs.txt" || { cat "$T/pairs.txt"; exit 1; }
ok "pairs: a CSV list is added, wrong lines are named, and each account says where it stands"

# Daytona v0 to the new Daytona (F-248), against a stand-in for both of its APIs.
python3 -I "$ROOT/tests/fake_daytona.py" "$T/dt.json" > "$T/dt.port" & DT_PID=$!
for _ in $(seq 50); do [ -s "$T/dt.port" ] && break; sleep 0.1; done
export SWYTCHDRIVE_DAYTONA_URL="http://127.0.0.1:$(cat "$T/dt.port")"
if $BIN daytona plan > "$T/dt.txt" 2>&1; then echo "FAIL: planned before setup"; exit 1; fi
grep -q "daytona setup" "$T/dt.txt"
$BIN daytona setup > /dev/null
echo "dtn_e2e_0123456789abcdef" | $BIN daytona key > /dev/null
$BIN daytona plan > "$T/dt.txt" 2>/dev/null || { cat "$T/dt.txt"; exit 1; }
grep -q "^2 to import, 1 left out. Nothing changed yet.$" "$T/dt.txt" && grep -q "The volume at /data is not carried over" "$T/dt.txt" || { cat "$T/dt.txt"; exit 1; }
DT_HASH=$(sed -n 's/^Plan hash //p' "$T/dt.txt")
if $BIN daytona import --approve "$(printf '0%.0s' $(seq 64))" > "$T/dt.txt" 2>&1; then echo "FAIL: imported with a wrong hash"; exit 1; fi
grep -q "No saved plan has this hash" "$T/dt.txt" || { cat "$T/dt.txt"; exit 1; }
[ ! -e "$T/dt.json" ] || { echo "FAIL: something was written to Daytona"; exit 1; }
$BIN daytona import --approve "$DT_HASH" > "$T/dt.txt" || { cat "$T/dt.txt"; exit 1; }
grep -q "^2 of 2 imported and checked." "$T/dt.txt" || { cat "$T/dt.txt"; exit 1; }
$BIN daytona import --approve "$DT_HASH" > /dev/null
python3 -I - "$T/dt.json" <<'PY'
import json, sys
log = json.load(open(sys.argv[1]))
assert sorted(log) == ["import ci-runner", "import old-agent", "stop sbx_ci-runner", "stop sbx_old-agent"], log
PY
$BIN daytona report --out "$T/dt-report.json" > "$T/dt.txt"
grep -q "Set these secrets again: GITHUB_TOKEN" "$T/dt.txt" || { cat "$T/dt.txt"; exit 1; }
$BIN report --verify "$T/dt-report.json" > "$T/dt.txt"
grep -q "swytchdrive-daytona-report/1" "$T/dt.txt"
if grep -rqa "value-that-must-not-be-kept\|dtn_e2e_0123" "$SWYTCHDRIVE_HOME" "$T/dt-report.json"; then echo "FAIL: a Daytona value or key was saved in the clear"; exit 1; fi
ok "daytona: one plan, one approval, two imports checked and stopped, no second import, signed report"
echo "all e2e tests passed"
