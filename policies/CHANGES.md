# Policy pack changes

Every change to a policy pack (`policies/policies.json`, `policies/objects/policies.json`) also changes `policies/PACK.sha256` in the same commit; the build fails otherwise.

CI's policy gate (`scripts/policy_gate.py`) fails a change that **loosens** a pack: `on_no_match` no longer `deny`, a blocking rule removed or changed, a block turned into an allow, a new or wider allow rule, a list that gained entries, or a removed test that expects `block`. When a loosening is intended, add a dated line below, in the same change, naming every loosened item (its policy id, list name or `on_no_match`) and why. Tightening needs no line.

| Date | Item | Change and reason | Reviewed by |
|---|---|---|---|
| 2026-12-21 | `sd-never-delete`, `sd-source-is-read-only`, `drive_methods` | A finished copy may take back the read access it gave B to A's originals (`drive.file.permissions.delete`, F-158). Every other delete stays blocked, and the new `sd-revoke-only-our-shares` allows it only in A, only on plan files and only for permission ids the move recorded. Asked for by the maintainer (21 Dec) so B does not keep access to A forever. | Maintainer |
| 2026-12-21 | `sd-only-planned-files` | Target gains `drive.file.permissions.delete`, so a removal also needs a file of the current plan. This tightens; listed because the gate counts any target change. | Maintainer |
