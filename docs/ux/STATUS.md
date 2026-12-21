# UX spec: what the app does today

[SPEC.md](SPEC.md) is the design contract (C1, desktop + CLI). This page tracks how much of it the code meets. Update it in the same commit as the code.

| Spec part | Desktop | CLI | Missing |
|---|---|---|---|
| Window shell: 5-item menu, step links, tabs, Alt+1…5, Alt+P, Alt+R, ?, skip link | Done | n/a | Search and commands (Ctrl+K) |
| 0 Console | Chat fills the page; Approve starts the move in the chat, with progress, Pause and Resume | n/a | Stop generation |
| 1 First run | One question per step: browser sign-in or API key, then agent or Manual | `setup`, `login`, `token` | Assistant endpoint test |
| 2 Accounts | Ignore stale account responses after navigation. Hide raw sign-in errors. | `connect`, `status` | Storage recheck before start and after quota errors |
| 3 Scan | Search, show filter, select all, invert, saved selections, method per folder at any depth. Storage: folders typed by name | `scan`, `ls` | Paged tree, pause/resume scan |
| 4 Plan | Method per top folder, options, what stays behind and why, free space after, not enough space, start confirmation. Storage: counts, route and the copy command | `plan`, `--method <id>=copy\|transfer` | Conflicts view, plan versions, starting a storage copy from the window |
| 5 Move | Progress, speed, time left, every item with its details, Needs you and Failed filters, restart after the daily limit, taking back read access | `move` asks `Start move? [y/N]` | Live keys `[p] [r] [a] [l]`, per-service rate-limit banner |
| 6 Verify | Result in one sentence, table by folder, what differs, signed report | `verify` | Row detail (source ID, B ID, version) |
| 7 Needs you (on Move) | B reviews the exact ownership list (OW-id) and accepts it; held calls | `approve`; Telegram approval of the run | Per-call grants inside Swytchcode (needs its grouped approvals) |
| 7 Cleanup | Off by default. Verify > Clean up: turn on, review groups of up to 100 (TR-01…), view exact files, Keep originals or Trash in A, kept-back report | `cleanup on\|off\|review\|trash TR-01\|keep TR-01` | Swytchcode grouped approval for the trash calls (needs its Business plan); Gmail cleanup (not planned) |
| 8 Audit log | Calls view (UTC time, actor, tool, target, decision, result) + Items view; CSV and JSONL export | `log`, `log --csv`, `log --jsonl` | Rule id per decision (swy does not return it yet) |
| 9 Settings (7 categories in 3 groups) | Done (policies read from the installed pack) | n/a | Policy revision and last sync from Swytchcode |
| 10 Assistant chat, on Console only | Chat + proposed selection, Apply goes to the plan | `plan --agent` | Stop generation, plan diff against v1 |
| Gmail | Connect both mailboxes, Gmail search, import with labels and dates, pause/resume, verify by Message-ID. Stop for review after uncertain delivery. | `mail connect\|plan\|move\|verify\|status` | Messages Gmail or Swytchcode refuse (too large, rule block) are listed as failed and stay in A; no per-label filter |
| One writer lease for CLI and desktop | Done (`writer.lock`) | Done | |
