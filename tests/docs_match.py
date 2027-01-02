#!/usr/bin/env python3
"""The README and what the agent is told must match the policy packs and the endpoint kinds."""
import json
import pathlib
import re

root = pathlib.Path(__file__).resolve().parent.parent
readme = (root / "README.md").read_text()


def ids(pack):
    return [p["id"] for p in json.loads((root / pack).read_text())["policies"]]


drive, objects, daytona = ids("policies/policies.json"), ids("policies/objects/policies.json"), ids("policies/daytona/policies.json")
for name, path, pack in (("Drive and Gmail", "policies/policies.json", drive), ("Object storage", "policies/objects/policies.json", objects), ("Daytona", "policies/daytona/policies.json", daytona)):
    said = re.search(rf"\[{name}\]\({re.escape(path)}\) \| (\d+) \|", readme)
    assert said and int(said[1]) == len(pack), f"README says {said and said[1]} {name} policies, the pack has {len(pack)}"

table = re.findall(r"^\| `(sd-[a-z-]+)` \|", readme, re.M)
only_drive = [i for i in drive if not i.startswith("sd-mail-")]
assert sorted(table) == sorted(only_drive), f"README's Drive table differs: {set(table) ^ set(only_drive)}"
heading = re.search(r"The (\d+) Drive policies", readme)
assert heading and int(heading[1]) == len(only_drive), "README's Drive heading has the wrong count"

# The agent must not call a kind of storage missing that the app can connect.
mcp = "".join(f.read_text() for f in [root / "crates/core/src/mcp.rs", *sorted((root / "crates/core/src/mcp").glob("*.rs"))])
assert "not_yet" in mcp or "list_setups" in mcp, "the agent's tools moved; look for them there"
missing = re.search(r'"not_yet": \[(.*?)\]', mcp)
assert not missing or not re.search("Azure|Google Cloud", missing[1]), "mcp.rs calls Azure or Google Cloud Storage missing"
print(f"PASS docs match: {len(drive)} Drive and Gmail policies, {len(objects)} object storage policies, {len(daytona)} Daytona policies")
