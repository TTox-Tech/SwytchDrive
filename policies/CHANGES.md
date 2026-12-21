# Policy pack changes

Every change to a policy pack (`policies/policies.json`, `policies/objects/policies.json`) also changes `policies/PACK.sha256` in the same commit; the build fails otherwise.

CI's policy gate (`scripts/policy_gate.py`) fails a change that **loosens** a pack: `on_no_match` no longer `deny`, a blocking rule removed or changed, a block turned into an allow, a new or wider allow rule, a list that gained entries, or a removed test that expects `block`. When a loosening is intended, add a dated line below, in the same change, naming every loosened item (its policy id, list name or `on_no_match`) and why. Tightening needs no line.

| Date | Item | Change and reason | Reviewed by |
|---|---|---|---|
