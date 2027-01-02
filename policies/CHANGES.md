# Policy pack changes

Every change to a policy pack (`policies/policies.json`, `policies/objects/policies.json`, `policies/daytona/policies.json`) also changes `policies/PACK.sha256` in the same commit; the build fails otherwise.

CI's policy gate (`scripts/policy_gate.py`) fails a change that **loosens** a pack: `on_no_match` no longer `deny`, a blocking rule removed or changed, a block turned into an allow, a new or wider allow rule, a list that gained entries, or a removed test that expects `block`. When a loosening is intended, add a dated line below, in the same change, naming every loosened item (its policy id, list name or `on_no_match`) and why. Tightening needs no line.

| Date | Item | Change and reason | Reviewed by |
|---|---|---|---|
| 2026-12-21 | `sd-never-delete`, `sd-source-is-read-only`, `drive_methods` | A finished copy may take back the read access it gave B to A's originals (`drive.file.permissions.delete`, F-158). Every other delete stays blocked, and the new `sd-revoke-only-our-shares` allows it only in A, only on plan files and only for permission ids the move recorded. Asked for by the maintainer (21 Dec) so B does not keep access to A forever. | Maintainer |
| 2026-12-21 | `sd-only-planned-files` | Target gains `drive.file.permissions.delete`, so a removal also needs a file of the current plan. This tightens; listed because the gate counts any target change. | Maintainer |
| 2026-12-22 | `sd-no-public-links`, `sd-share-only-to-destination`, `sd-no-share-emails` | B may share its own copies with people and Google groups the person picked for this plan (F-212), so access can follow a copy. Only in B, only on copies of the current plan (`sd-only-planned-files`), only for addresses in `lists/share_people.txt`, which is filled only while access is given. Google's email goes only to addresses in `lists/share_emails.txt`, when the person asked for it. A still shares with nobody but B, and public links and whole domains stay blocked everywhere. Asked for by the maintainer (22 Dec, screen 114). | Maintainer, on merge |
| 2026-12-22 | `drive_methods` | Gains `drive.drive.list`, a read that returns the names of the shared drives the account is a member of (F-214). Used only when the person turns shared drives on for a scan. Optional: without it they are numbered. | Maintainer |
