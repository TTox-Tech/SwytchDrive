# UX spec: what the app does today

[SPEC.md](SPEC.md) is the design contract (C1, desktop + CLI). This page tracks how much of it the code meets. Update it in the same commit as the code.

| Spec part | Desktop | CLI | Missing |
|---|---|---|---|
| Window shell, rail, Alt+1…8, Alt+J, Alt+P, Alt+R, ?, skip link | Done | n/a | Ctrl+K command search |
| 1 First run | Done | `setup`, `token` | Assistant endpoint test |
| 2 Accounts | Done | `connect`, `status` | Storage recheck before start and after quota errors |
| 3 Inventory | Done (top-level search) | `scan`, `ls` | Type and owner filters, paged tree, pause/resume scan |
| 4 Plan | Done, one method for the whole plan | `plan` prints the dry-run table | Method per folder, conflicts view, plan versions, time estimate |
| 5 Move | Done | `move` asks `Start move? [y/N]` | Live keys `[p] [r] [a] [l]`, per-service rate-limit banner |
| 6 Verify | Done (ownership by ID, MD5 where Google has one) | `verify` | Row detail (source ID, B ID, version) |
| 7 Approvals | Held calls + "use the configured approval channel" | Telegram approval of the run | In-app review as B with one grant per call (needs Swytchcode grouped approvals) |
| 7 Cleanup | Off on purpose: originals stay in A | n/a | Not planned for v1 |
| 8 Audit log | One row per item, redacted CSV export | `report` | One row per call with UTC time, decision and rule; JSONL |
| 9 Settings & rules | Done (rules read from the installed pack) | n/a | Rule revision and last sync from Swytchcode |
| 10 Assistant drawer | Chat + proposed selection, Apply goes to the plan | `plan --agent` | Stop generation, plan diff against v1 |
| Gmail | Hidden | Hidden | Phase 3 |
| One writer lease for CLI and desktop | Shared journal | Shared journal | The lease |
