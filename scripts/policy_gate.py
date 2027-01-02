#!/usr/bin/env python3
"""Policy gate (gap SE-5): fail when a change loosens a SwytchDrive policy pack.

Usage:
  scripts/policy_gate.py BASE_REV         compare every pack at BASE_REV with the working tree
  scripts/policy_gate.py --self-test      run the built-in cases

A change loosens a pack when it:
  * changes defaults.on_no_match away from "deny";
  * removes a blocking policy (any action other than ALLOW), or changes its target or condition;
  * turns a blocking policy into ALLOW;
  * adds an ALLOW policy, or changes an ALLOW policy's target or condition;
  * adds entries to an inline list, or changes a file-backed list into something else;
  * removes a test that expects "block".

Anything else (new block rules, fewer allowed methods, new block tests) passes.
A loosening the maintainer really wants passes only when the same change adds a line to
policies/CHANGES.md that names every loosened item (its policy id, list name or
"on_no_match") with the reason. Standard library only.
"""
import json
import subprocess
import sys

PACKS = ["policies/policies.json", "policies/objects/policies.json", "policies/daytona/policies.json"]
LOG = "policies/CHANGES.md"


def blocking(p):
    return (p.get("action") or {}).get("type") != "ALLOW"


def shape(p):
    return json.dumps({"target": p.get("target"), "when": p.get("when")}, sort_keys=True)


def block_tests(p):
    return {json.dumps(t, sort_keys=True) for t in p.get("tests", []) if t.get("expect") == "block"}


def loosened(old, new):
    """Return [(item, why)] for every way `new` is looser than `old`."""
    out = []
    if (old.get("defaults") or {}).get("on_no_match") == "deny" and (new.get("defaults") or {}).get("on_no_match") != "deny":
        out.append(("on_no_match", "default is no longer deny"))
    olds = {p["id"]: p for p in old.get("policies", [])}
    news = {p["id"]: p for p in new.get("policies", [])}
    for pid, p in olds.items():
        q = news.get(pid)
        if q is None:
            if blocking(p):
                out.append((pid, "blocking policy removed"))
            continue
        if blocking(p) and not blocking(q):
            out.append((pid, "blocking policy now allows"))
        elif blocking(p) and shape(p) != shape(q):
            out.append((pid, "blocking policy's target or condition changed"))
        elif not blocking(p) and shape(p) != shape(q):
            out.append((pid, "allow policy's target or condition changed"))
        if block_tests(p) - block_tests(q):
            out.append((pid, "a test that expects block was removed"))
    for pid, q in news.items():
        if pid not in olds and not blocking(q):
            out.append((pid, "new allow policy"))
    ol, nl = old.get("lists") or {}, new.get("lists") or {}
    for name, v in nl.items():
        before = ol.get(name)
        if isinstance(v, list):
            added = set(v) - set(before if isinstance(before, list) else [])
            if added and before is not None:
                out.append((name, "list gained " + ", ".join(sorted(added))))
            elif before is not None and not isinstance(before, list):
                out.append((name, "file-backed list became inline"))
        elif before is not None and v != before:
            out.append((name, "list source changed"))
    return out


def git_show(rev, path):
    r = subprocess.run(["git", "show", f"{rev}:{path}"], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else None


def acknowledged(base, items):
    """Items named in lines this change added to policies/CHANGES.md."""
    before = (git_show(base, LOG) or "").splitlines()
    try:
        now = open(LOG, encoding="utf-8").read().splitlines()
    except FileNotFoundError:
        now = []
    added = "\n".join(l for l in now if l not in before)
    return {i for i in items if i in added}


def gate(base):
    found = []
    for path in PACKS:
        old_text = git_show(base, path)
        if old_text is None:
            continue
        with open(path, encoding="utf-8") as f:
            new = json.load(f)
        for item, why in loosened(json.loads(old_text), new):
            found.append((path, item, why))
    ok = acknowledged(base, {i for _, i, _ in found})
    bad = [f for f in found if f[1] not in ok]
    for path, item, why in found:
        mark = "acknowledged" if item in ok else "LOOSENS"
        print(f"{mark}: {path}: {item}: {why}")
    if bad:
        print(f"\nPolicy gate failed: {len(bad)} loosening(s) without a line in {LOG}. "
              f"If this is intended, add a dated line to {LOG} naming each item and why.")
        return 1
    print("Policy gate passed: no unacknowledged loosening.")
    return 0


def self_test():
    base = {"defaults": {"on_no_match": "deny"},
            "lists": {"m": ["a", "b"], "f": {"file": "lists/f.txt"}},
            "policies": [
                {"id": "allow-m", "target": ["x.*"], "when": {"field": "$tool", "operator": "in", "value": {"$list": "m"}}, "action": {"type": "ALLOW"}},
                {"id": "no-del", "target": ["x.*"], "when": {"field": "$http_method", "operator": "==", "value": "DELETE"},
                 "action": {"type": "POLICY_BLOCKED"}, "tests": [{"tool": "x.del", "expect": "block"}]}]}

    def change(fn):
        n = json.loads(json.dumps(base))
        fn(n)
        return {i for i, _ in loosened(base, n)}

    assert change(lambda n: None) == set()
    assert change(lambda n: n["defaults"].update(on_no_match="allow")) == {"on_no_match"}
    assert change(lambda n: n["policies"].pop(1)) == {"no-del"}
    assert change(lambda n: n["policies"].pop(0)) == set(), "removing an allow tightens"
    assert change(lambda n: n["policies"][1]["action"].update(type="ALLOW")) >= {"no-del"}
    assert change(lambda n: n["policies"][1]["when"].update(value="PUT")) == {"no-del"}
    assert change(lambda n: n["policies"][0]["target"].append("y.*")) == {"allow-m"}
    assert change(lambda n: n["policies"].append({"id": "open", "action": {"type": "ALLOW"}})) == {"open"}
    assert change(lambda n: n["policies"].append({"id": "strict", "action": {"type": "POLICY_BLOCKED"}})) == set()
    assert change(lambda n: n["lists"]["m"].append("c")) == {"m"}
    assert change(lambda n: n["lists"]["m"].remove("b")) == set(), "fewer methods tightens"
    assert change(lambda n: n["lists"].update(f=["anyone"])) == {"f"}
    assert change(lambda n: n["policies"][1].update(tests=[])) == {"no-del"}
    print("policy gate self-test: 13 cases ok")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    sys.exit(gate(sys.argv[1]))
