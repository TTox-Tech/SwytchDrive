# Development plan

Where SwytchDrive is going and the order we build it in. Read [STATE.md](STATE.md) first for what works today; this page says what comes next. Update the **Build status** table in the same PR that finishes a batch.

## Contents

- [Spine of the product](#spine-of-the-product)
- [Build status](#build-status)
- [Next up](#next-up)
- [Gap register](#gap-register)
- [All batches](#all-batches)
- [Done criteria](#done-criteria)

## Spine of the product

Three things carry the product. Every batch serves one of them; anything else waits.

1. **One migration spec, any source to any destination.** One `MigrationSpec` (source, destination, scope, method, conflicts, verify level, schedule) that the Agentic chat, the Manual wizard and the CLI all write. Endpoints (Google Drive, S3, R2, OCI, S3-compatible, GCS, Azure Blob, local) replace fixed accounts A and B.
2. **Long work runs as background jobs.** Scan, plan, move and verify have job ids, progress and cancel; nothing long runs inside one chat call.
3. **Nothing counts as done until the real run passes.** Real Swytchcode, real Google, a real agent, on the 1 vCPU demo VM. The end goal is a 200 GB Drive move that finishes with every item verified or listed as failed with a reason, and a signed report that opens.

## Build status

| Batch | Gaps closed | PR | State |
|---|---|---|---|
| B1 quick safety | BE-2 swy timeouts, AR-4 named busy state, UX-6 queued form answer | #53 | Merged 20 Dec |
| B2 background work | AR-1 background scan and verify, EH-3 request expiry, OP-2 performance budget and 1-CPU CI lane | #54 | Merged 20 Dec |
| B3 settings and readiness | AR-6, UX-3, UX-5, AR-3 | #56, #57 | Merged 21 Dec |
| B4 proof | BE-1 honest verify for Google files, BE-3 audit hash chain, BE-9 signed move report (ML-DSA-65 + Ed25519), BE-12 diagnostics export (redacted rotating app log still open) | #58 | Merged 21 Dec |
| Gate R real pilot | `scripts/real-pilot.sh`: one small real move end to end, PASS/FAIL per step, redacted result file | #59 | Script merged 21 Dec. The real run on the laptop and on the VM is the maintainer's step (needs their Google accounts and agent) |
| B5 one migration spec | AR-2 MigrationSpec v1 + schema, AR-5 plan from spec + agent spec tools, SE-4 storage keys in the keychain and key redaction in chat | #60, #61, #62 | Merged 21 Dec |
| B6a one console | UX-1 Manual spec wizard, UX-2 Agentic status panel with time left, header switch (F-114, F-115, F-116) | #63 | Merged 21 Dec |
| B6b errors and run screen | EH-1, UX-4 (F-117 to F-119) | #65 | Merged 21 Dec |
| B7a Drive parity, part 1 | AR-8, BE-4, BE-6, BE-7 (F-120 to F-124); BE-5 was already in the Approvals screen and `swytchdrive approve` | #66 | Merged 21 Dec |
| B7b Drive parity, part 2 | BE-8 (delta by rescan, not the changes feed), EH-2, B7a's automatic resume across days and "resumed from item N" (F-125 to F-127) | #67 | Merged 21 Dec |
| B8a crypto | SE-1 post-quantum TLS for our own HTTPS, SE-2 purpose-bound state with key ids and `keys rotate` (F-129, F-130) | #71 | Merged 21 Dec |
| B8b agent safety | SE-3 agent sandbox and tool socket, SE-6 approval diff, large-move confirm and tool budget, SE-7 Private names (F-136 to F-138) | #75 | Merged 21 Dec |
| Scan billing (AR-7, part) | 1,000 files per listing page (F-131) | #70 | Merged 21 Dec |
| Scan reuse (AR-7, part) | Recent scans reused, Private names on reused replies (F-132, F-133, F-145) | #72 | Merged 21 Dec |
| Call counter (AR-7, part) | Per-run and monthly billed call counts (F-134, F-147) | #73 | Merged 21 Dec |
| Preview reuse (AR-7, part) | Copy preview and `preflight --folder` list A at most once (F-135) | #74 | Merged 21 Dec |
| B8c gates and threat model | SE-5 policy gate in CI and pinned pack hashes, OPS-4 threat model v2, OPS-5 agent conformance suite and header regression test (F-141 to F-144, F-146) | #76 | Merged 21 Dec |
| B9 more connectors | BE-10 GCS and Azure, BE-11 server-side copy inside one endpoint with carried checksums and the route and traffic in `objects plan` (F-148, F-149), AR-7 call count and the question for Swytchcode. Split out: BE-11b | #77 | Merged 21 Dec |
| B10 ship | UX-9 Tauri API as a pinned module with `withGlobalTauri` off (F-151) and `strings.js` for the shell, Console, notifications, key cards and forms; UX-8 axe WCAG 2.2 AA pass on every screen (F-150) and the Orca checklist; OPS-2 draft release on tags with SHA256SUMS, cosign, SBOM and provenance; OPS-3 images signed and run by digest (F-152). Split out: UX-9b, OPS-2b | #78 | Merged 21 Dec |
| Copy calls (AR-7, part) | One share per fully copied folder, read shares taken back after the copy (F-157, F-158) | #87 | Merged |
| BE-12 app log | Redacted rotating app log, `swytchdrive logs`, tail in diagnostics (F-159) | #88 | Merged |
| UX-7 endpoints in the app | Accounts: test, allow copies, keys, remove; `objects endpoints`, `objects forget` (F-160) | #89 | Merged |
| AR-5 object plans from the spec | Endpoint to endpoint specs plan from `plan --spec`, the agent's `plan_from_spec` and the wizard (F-161) | #90 | Merged |
| Audit phase 2, agent isolation | H5, H6, M18: closed sandbox with Landlock as second layer, checked by a probe; VM passphrase as a secret (F-191 to F-193) | #101 | In review |
| Audit phase 3, pipeline | M14 to M17: hashes in the repository, Python scan, checks that can fail, docs test, weekly fuzz and mutation tests (F-194 to F-197) | #102 | In review |
| Audit phase 4, migration gaps, part 1 | M1 to M4, M6, M7: waits, copy again, access per share, what a copy keeps, other people's files, unsure mail (F-198 to F-203) | #103 | In review |
| Audit phase 4, storage from the window | M12, M13: approval by settings, start, pause, retry and verify, several folders, folders left out (F-205, F-206) | #104 | In review |
| Audit phase 4, when and how fast | M5: start time, hours, weekends, speed limit for storage copies, waits kept across restarts (F-207) | #105 | In review |
| Check, filter, try | Screens 112, 113, 115, 116 and 118: what a copy keeps, filters, a test of 20 files, the last steps (F-208 to F-211) | #106 | In review |
| Share the copies again | Screen 114: the same access for the people picked, never public links (F-212) | #107 | In review |
| Many accounts | Screen 119: pairs from a CSV file, status for each, one after another (F-213) | #108 | In review |
| Shared drives as a source | Audit M4: listed on request, always copied (F-214) | #109 | In review |
| Large accounts | Audit M10, M11, M19: paged folder lists, fewer billed status checks, fast pages (F-215, F-216) | #110 | In review |
| Low findings | The full audit's low findings on safety and reliability (F-217 to F-226) | #111 | In review |
| Gmail history, log per account | Gmail moves in Activity and only the own lines in `swytchdrive logs` (F-227, F-228) | #112 | In review |
| Smaller files | The app, the CLI, the move and the agent's tools in files by subject, no change in behaviour | #113 | In review |
| In-app updates, recovery drill | Screen 120: signed updates on request, ready for the maintainer's key (F-229); a restored data folder finishes its move (F-230); image builds survive a refused download (F-232) | #114 | In review |
| Short addresses in the CLI | CodeQL alerts 24 to 27: no full addresses or storage account names in terminal output (F-233) | #117 | In review |
| OPS-3 cosign on the VM | `vm-setup.sh` fetches a pinned, hash-checked cosign so the image signature is always checked (F-162) | #91 | Merged |

## Next up

These decisions are already taken. Build them as written; note any change in the PR description and here.

| PR | What | Decision taken |
|---|---|---|
| B6b | Error catalogue: core `errors.rs` codes (`E-101`…) with a plain message and the fix, used by the CLI, the app and the agent. Run screen shows speed, time left, what it waits on (for example "Google asked us to slow down, 30 s"), "resumed from item N", and a desktop notification when done or blocked | Notifications use the webview's own Notification API (no plugin). Every screen, the CLI and the agent show the same code and fix text. |
| B7a | Drive plan moves to SQLite (the objects crate's manifest pattern, `rusqlite` is already a dependency), per-folder method (transfer for Google Docs, copy for binaries), B-side review of ownership calls, Google's 750 GB per user per day upload model with time left and automatic pause and resume across days, conflict rule from the spec (keep both by default, or skip; never overwrite) | Old JSON plans are read once and converted; a test covers it. Names stay encrypted in the manifest. |
| B7b | Delta pass: rescan with Drive's changes token and copy only new or changed files. Gmail temp files sealed with the vault, orphans swept at start | First check that the Swytchcode catalog has `changes.getStartPageToken` and `changes.list` (every provider call goes through Swytchcode). If they are missing, fall back to a modified-time rescan and write that down in STATE.md. |

Each batch also gets: a budget test on one CPU (200k items), streamed listings, no rewriting a whole file per item, screenshots of any UI change, an F-number in FIXES.md and a STATE.md entry.

## Gap register

Read against main on 20 December 2026 and kept current through the Build status table above. Severity: **Critical** blocks the real 200 GB move or breaks a core promise; **High** hurts every user or a security claim; **Medium** is a missing standard feature; **Low** is polish. "Build around it" lists the neighbouring pieces a finished feature needs, built in the same batch so nothing ships half done. References such as "engine plan §2" or "v1 C4" name earlier internal design notes; the row itself says what is needed. File and line references were true on 20 December and may have moved.

### Architecture

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| AR-1 | Critical | Scan, move and verify are background jobs with an id; tools return at once and the agent or UI polls (Dec 19 review) | Agent `scan_source` takes the lock and scans inline inside one 300 s chat call (`mcp.rs:466`); on a big Drive the chat times out while the scan keeps going | Jobs list with state and age, cancel, progress events, `job_status` tool, job id shown in the chat, resume after restart | B2 |
| AR-2 | Critical | One migration spec that chat and manual both fill; endpoints replace fixed A/B (engine plan §1) | Drive uses `Role` A/B; object storage uses separate endpoint TOMLs; no spec type anywhere | `spec_get/spec_set/spec_missing/spec_validate`, a summary card built by code from the spec, spec saved per chat, export/import as a file | B5 |
| AR-3 | High | App is the single owner of agent requests and pushes events to the window | MCP process writes `agent-request.json` / `agent-ask.json`; the window polls every 5 s (`assistant.js:203`) | Local socket from MCP to app, events pushed to the window, which agent session made each request shown on the card | B2 |
| AR-4 | High | Separate locks for job, scan and settings | One writer lease for everything; any clash says “another SwytchDrive is running this move” even during a scan (`lease.rs:19`) | Lock owner and start time in the message, “scan in progress, 2 min” banner, settings never locked | B1 |
| AR-5 | High | One agentic mode for any source to any destination; source-neutral tools `list_endpoints`, `inventory_summary`, `estimate`, `request_run` (engine plan §2) | S3, R2, OCI and local copies run only from the CLI (STATE “Chat-first setup”); agent tools are Drive-only | Run, pause and verify for object jobs in the app; same approval card; same audit log | B5 |
| AR-6 | High | Backend owns settings and a `readiness()` checklist used by Setup, the launch banner and `list_setups` (RCA PR 4) | Assistant and mode in webview `localStorage`; launch gate checks only swy (`app.js`); no thread owns this | `settings.json` with one-time migration, CLI and app read the same file, banner with one fix button per missing item | B3 |
| AR-7 | Medium | Few process starts per batch; ask Swytchcode for a batch or daemon mode (Dec 19 review) | One `swy` process per Swytchcode call | Measure calls per 1,000 files, batch where swy allows, question for the Swytchcode team | B9 |
| AR-8 | Medium | Resumable manifest in SQLite (desktop plan, engine plan) | Drive job is one encrypted file rewritten whole on every save (`job.rs:126`); objects already use SQLite | One manifest format for Drive and objects, encrypted columns for names, migration from old job files | B7 |

### Backend and logic

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| BE-1 | Critical | Verify shows evidence per item and “Unavailable” when no checksum (UX spec #7) | A missing md5 counts as a pass, so Google Docs, Sheets and Slides “verify” on existence alone (`job.rs:572`) | Separate count “present, not byte-checked”, size + revision check for native docs, per-folder evidence table | B4 |
| BE-2 | High | Every external call has a timeout (Dec 19 review bug 2) | `swy` runs with `.output()` and no timeout (`swy.rs:193`, `swy.rs:280`); a hung call can hold the lock forever | Per-call timeout, kill the process group, “timed out” in the audit log, retry only for safe reads | B1 |
| BE-3 | High | Append-only, hash-chained audit log with SIEM export (engine plan §6) | Encrypted lines, no chain; lines that fail to decode are skipped silently (`audit.rs`) | `swytchdrive audit verify`, redacted CSV/JSONL export (UX spec #11), chat id, agent and model on each event | B4 |
| BE-4 | High | Per-folder method: transfer for Google Docs, copy for binaries (UX spec #12) | One `Mode` for the whole plan (`plan.rs:9`) | Method column in Plan, agent can set it per folder in the spec, approval card shows the mix | B7 |
| BE-5 | Medium | B reviews the exact ownership calls and accepts as B, with expiry and partial handling (UX spec #10) | Transfer sets `pendingOwner` (`drive.rs:234`); in-app per-call B review not seen (check) | “Awaiting B” state, accept all or some, expiry warning, report of what B did not accept | B7 |
| BE-6 | Medium | Time estimate before start; Google’s 750 GB per user per day limit in the plan (UX spec #19, v1 F3) | No ETA, throughput or daily-limit model anywhere (grep) | Measured MB/s per path, plan split across days with automatic pause and resume | B7 |
| BE-7 | Medium | Conflict rules when B already has the name: skip, rename, keep both (Dec 19 review) | Not built | Default “keep both”, per-plan choice, counted in the report | B7 |
| BE-8 | Medium | Delta re-run and cutover: bulk, then changes only, then final pass (engine plan §6) | Not built (no delta code) | Drive changes token, object listing diff, cutover report | B7 |
| BE-9 | Medium | One-page final report, signed (desktop plan “Check”, engine plan cutover report) | Sealed reports are encrypted, not signed (`vault.rs:240`); no one-page report | PDF/HTML report: counts, checksums matched, skipped with reasons; ML-DSA + Ed25519 signature | B4 |
| BE-10 | Medium | GCS and Azure Blob connectors (engine plan build order step 3) | Done in B9: endpoints, stores, account form and key card, emulator tests in CI (F-148) | Workload identity first, emulator tests (fake-gcs-server, Azurite) in CI | B9 |
| BE-11 | Medium | Server-side copy within a provider, multipart with checkpointed parts, provider checksums (engine plan §5) | Done in B9 for one endpoint: S3, GCS and Azure copy server-side, verify compares the carried MD5, `objects plan` shows the route and bytes (F-149) | Planner picks the cheapest verifiable path and shows egress cost | B9 |
| BE-11b | Medium | Server-side copy between two buckets of one account; resume a large object from its last finished part | OpenDAL 0.60 copies only inside one operator and does not expose a resumable multipart upload; an interrupted object restarts from part 1 | Own signed CopyObject / rewrite / Copy Blob calls with the destination identity granted read on the source, parts recorded in the plan file | Later |
| BE-12 | High | Local logs that redact emails and tokens (desktop plan security table) | Done 22 Dec (F-159): redacted rotating log in `<data>/logs`, tail in diagnostics | Rotating redacted log in the data folder, “Export diagnostics” in Settings › Device, OpenTelemetry for the worker later | B4 |

### Security

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| SE-1 | High | Post-quantum key exchange wherever the client stack allows (engine plan §6) | Telegram approvals use `ureq` 2 on rustls with `ring` (`crates/core/Cargo.toml:27`), classical TLS only | Move to rustls with aws-lc-rs (X25519MLKEM768), CI test of the negotiated group, crypto inventory in README | B8 |
| SE-2 | High | Local state bound to purpose and protected from rollback (v1 A5, A6) | AEAD without associated data, one key forever (`vault.rs:151`) | AAD = magic, version, purpose, job id; key id byte; `keys rotate` command | B8 |
| SE-3 | High | Agent helper enabled only after a lock-down check passes (desktop plan security table) | Agent runs with full user rights; no sandbox (no bwrap or Landlock) | Run the agent without access to `~/.swytchcode` or the data folder; lock-down status in Settings › Agent | B8 |
| SE-4 | Critical | Secrets never reach the model; keys in the OS keychain (desktop plan, v1 D3, A10) | Object storage keys only from env vars (`endpoint.rs`); nothing stops a person pasting a key into chat | `request_secret` opens a local secure card, agent sees only a handle; chat input blocks key patterns; keychain storage | B5 |
| SE-5 | Medium | CI fails if a PR loosens a rule; pack hash checked at start (pilot day 6, v1 B3) | No policy-gate job in `.github/workflows` | Pinned pack hash in the binary, policy diff in PR checks | B8 |
| SE-6 | Medium | Approval shows what changed and asks twice above a size threshold (v1 C7); tool budgets (v1 C4) | Summary card only; heavy tools can be called in a loop | Diff since last plan, second confirm above 10 GB or 10,000 files, per-session tool budget | B8 |
| SE-7 | Medium | File names leaving the machine are disclosed and can be withheld (v1 C8) | Names go to the model provider; no option | “Private names” mode (refs and sizes only), disclosure line in Setup | B8 |

### Frontend and UI/UX

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| UX-1 | High | Agentic: chat is the main screen with a status panel; steps are a progress bar, not screens; about 4 places (Dec 19 review, v1 E2) | 15 screen files; rail and top pills both list Connect…Verify; Agentic still shows the wizard | Status panel (“A connected, B missing, no scan yet”), empty Console shows real state and 3 starters | B6 |
| UX-2 | High | One switch between Chat and Manual on the same spec (v1 E1) | Mode chosen in Setup only | Header switch, no lost fields when switching, Manual has no chat (user rule) | B6 |
| UX-3 | High | Agent health visible: running, signed in, out of quota (Dec 19 review) | Errors appear only after a failed chat turn | One dot on the agent button with the reason and a fix action, fed by `readiness()` | B3 |
| UX-4 | Medium | Run screen: ETA, speed, “resumed from file N”, rate-limit waits shown as waits, notification at the end (v1 E6, review) | Bar, counts and Retry failed (`move.js:124`); no ETA, no notification code | Desktop notification, optional Telegram ping, “Google asked us to slow down, 30 s” line | B6 |
| UX-5 | Medium | A chat links to the work it did: plan fingerprint, approvals, job id, audit entries (RCA PR 5) | Not owned by any thread | Status chips on each chat, timeline links to Plan, Move, Audit log | B3 |
| UX-6 | Medium | Answers typed into the agent’s form are never lost (review bug 4) | If the form appears while the agent is still replying, the answer sits in a disabled box (`assistant.js` `paintAsk`) | Queue the answer and send when the turn ends, with a “will send” hint | B1 |
| UX-7 | Medium | Endpoints managed in the app (engine plan) | Done 22 Dec (F-160, F-175): on the account's page under Accounts | Endpoints list: test connection, approve as destination, remove, last used | B5 |
| UX-8 | Medium | Keyboard and Orca pass, 200% zoom, WCAG 2.2 AA (UX spec #20) | Never run; no axe check in tests | axe-core in the Chromium smoke, manual Orca checklist before release | B10 |
| UX-9 | Low | Tauri API imported as a module; strings in one file (v1 E7, E8) | `withGlobalTauri: true` (`tauri.conf.json:9`); strings inline in every screen | One strings file, ready for Hindi later | B10 |
| UX-9b | Low | The rest of the window's text in `strings.js` | Nearly done (F-176): 55 left in 11 files, most are provider and region names (`tests/ui_strings_baseline.json`, can only shrink) | Move one screen per PR, lower the baseline with `tests/ui_strings.py --update` | Later |

### Error handling

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| EH-1 | High | Recovery contract with exact copy: token expired, B full, 429 per service, policy unreachable, unknown write result (UX spec #13) | Every screen shows a title, the fix and a code, with the original text behind Details (F-244). Still open: a button that does the fix, and an exact message for an unknown write result | One error catalogue (code, message, fix button) used by every screen, the CLI and the agent | B6 |
| EH-2 | Medium | Crash leaves no plaintext mail on disk (v1 A13) | Gmail import may leave a temp file after a crash | Keep in memory or seal, sweep orphans at start | B7 |
| EH-3 | Medium | An approval is only valid for the plan it names (approve.rs) and should not wait forever | Agent requests have no expiry (no expiry in `mcp.rs`) | 24 h expiry, “expired, ask again” card state, cleared on New chat and Start fresh | B2 |

### Optimisation

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| OP-1 | Medium | Re-scans and deltas cost only what changed | Every scan lists the whole Drive again | Drive changes token cached with the scan; “scanned 2 h ago, refresh” | B7 |
| OP-2 | Medium | Performance proven: 50k-file run, 1-CPU VM (review, freeze lesson) | No performance test; the freeze hid on 4-CPU machines | CI lane pinned to 1 CPU, synthetic 200k-item scan with memory and time budget | B2 |

### Ops and release

| ID | Sev | Plan promised | What exists (evidence) | Build around it | Batch |
|---|---|---|---|---|---|
| OPS-1 | Critical | Nothing is done until the real run passes: real swy, real Google, real agent, the VM (UX spec Phase 5) | 3-file real Drive pilot, a real Hermes tool call, live freeze retest on the VM and a signed-in governed object copy never ran | Runbook with pass/fail per step, results recorded in STATE | R |
| OPS-2 | High | Signed releases, SBOM, signed updater (desktop plan, engine plan §7b) | Workflows are ci, container, security only; no cosign, SBOM, provenance or updater | Release workflow on tags: CycloneDX SBOM, SLSA provenance, cosign, Tauri updater, checksums | B10 |
| OPS-2b | Medium | In-app updater (Tauri updater, signed) | Built (F-229). Hidden until the maintainer adds the key: `TAURI_SIGNING_PRIVATE_KEY` secret and the public key in `tauri.conf.json` | `tauri-plugin-updater`, `latest.json` in the release, Settings shows and installs updates only after a click | Waits on the key |
| OPS-3 | Medium | VM pulls a verified image (v1 G7, Dec 19 audit) | Pulled by tag, no signature check | Pull by digest, `cosign verify` in the launcher | B10 |
| OPS-4 | Medium | Threat model covers every boundary (v1 H1) | Scope line still “v0.1, Google Drive” (`THREAT-MODEL.md:3`) | Boundaries for the MCP server, object stores, chats store, VM browser view | B8 |
| OPS-5 | Medium | A new agent is supported only after it passes the conformance suite (engine plan §2) | Fake-model red-team only; OpenClaw never passed; Hermes VM pin v0.21.5 differs from laptop 1.0.4 | Conformance run per agent version, results table in docs | B8 |

## All batches

Original order and scope of every batch. B1 to B6a are built; where a shipped batch differs from its row here, the [Build status](#build-status) table and [STATE.md](STATE.md) win. Every batch follows the repo rules in [CONTRIBUTING.md](../CONTRIBUTING.md): atomic signed commits, a FIXES.md entry, a STATE.md update, neutral author, one re-sign merge command.

| Batch | Scope (recommendation already chosen) | Gaps | Size | Depends on |
|---|---|---|---|---|
| B1 Quick safety | 60 s default timeout on every swy call (120 s for scans per page) with process-group kill; lease names its owner (“scan by agent, 40 s”); queued form answers | BE-2, AR-4, UX-6 | S, 0.5 day | none |
| B2 Background jobs | One job runner in core: scan, move, verify each get a job id; agent tools `start_scan`, `job_status`, `cancel_job`; MCP process talks to the app over a Unix socket, app pushes Tauri events; request expiry 24 h; 1-CPU CI lane and 200k-item scan budget | AR-1, AR-3, EH-3, OP-2 | L, 3 days | B1, streaming PR |
| B3 App state | `settings.json` + `readiness()` in Rust, launch banner with fix buttons, agent health dot, chat-to-work links and status chips | AR-6, UX-3, UX-5 | M, 2 days | PR 50, PR 51 |
| B4 Proof and integrity | Honest verify for native docs; hash-chained audit with `audit verify` and redacted export; signed one-page report (ML-DSA-65 + Ed25519); redacted rotating log + Export diagnostics | BE-1, BE-3, BE-9, BE-12 | M, 2.5 days | none (parallel with B3) |
| R Real run | 3-file real Drive pilot on the maintainer's laptop, real Hermes tool calls, VM retest, then 10k pilot; results in STATE | OPS-1 | 1 day of the maintainer's time | B1–B4 |
| B5 Migration spec | Typed `MigrationSpec` (source, destination, scope, method, rules, conflicts, schedule, verify level) with JSON Schema; endpoints replace A/B; source-neutral tools; object jobs in the app; endpoints screen; secure secret card + keychain | AR-2, AR-5, SE-4, UX-7 | L, 4 days | B2, R |
| B6 One console | Agentic = chat + status panel, Manual = wizard, header switch; error catalogue for every screen; run screen ETA, speed, waits, notifications | UX-1, UX-2, UX-4, EH-1 | M, 3 days | B5 |
| B7 Drive parity | SQLite manifest for Drive; per-folder method; B-side review; 750 GB/day model and ETA; conflict rules (default keep both); changes-token rescans and delta pass; sealed Gmail temp | AR-8, BE-4–BE-8, OP-1, EH-2 | L, 4 days | B5 |
| B8 Crypto and agent safety | aws-lc-rs PQ TLS for Telegram, AAD + key id + rotate, agent sandbox (bubblewrap), policy-gate CI and pinned pack hash, approval diff + threshold + tool budget, private names, threat model v2, conformance per agent | SE-1–SE-3, SE-5–SE-7, OPS-4, OPS-5 | M, 3 days | B5 |
| B9 More connectors | GCS and Azure on OpenDAL, server-side copy and multipart checkpoints, swy batching question to the Swytchcode team | BE-10, BE-11, AR-7 | L, 4 days | B5 |
| B10 Ship | Release workflow (SBOM, SLSA, cosign, updater), VM pulls by digest, axe in smoke + Orca checklist, strings file, `withGlobalTauri` off | OPS-2, OPS-3, UX-8, UX-9 | M, 2 days | B6 |

Open question for the Swytchcode team (the maintainer asks, not the agent): can `swy` run many calls in one process (AR-7)?

**AR-7 count (B9, from the code on main at 21 December, before B9).** Billed Swytchcode commands and `swy` process starts for 1,000 Drive files in 20 folders, no retries:

| Step | Calls | Note |
|---|---|---|
| Scan | 5 (1 with #70) | `files.list` at 200 per page; #70 moves to 1,000 |
| Account checks | 2 | `about.get` per side |
| Folders | 20 | one `files.create` per folder |
| Share | 1,000 (about 20 with F-157) | one `permissions.create` per file; F-157 shares a fully copied folder once |
| Copy | 1,000 | one `files.copy` per file; `find_copy` only on a retry |
| Take access back | about 20 (F-158) | one `permissions.delete` per share, after every copy landed |
| Verify | 1 | one listing of everything the job tagged in B (`job_files`), 1,000 files a page; `files.get` only for what it misses |
| Total | about 1,065 (was about 2,027) | each one a separate `swy` process and one billed command |

Corrected 22 Dec: verify already lists B (the row above said one `files.get` per file); the per-file share was the other half, and F-157 removed it for folders that are copied whole. The rest needs Swytchcode: the question below is ready for the maintainer to send.

> Can one `swy` process run several calls (a batch file, a long-running mode, or Drive's own batch endpoint), and is each call inside it billed as one command? A 1,000-file Drive copy makes about 2,000 calls today, one process each.

## Done criteria

A gap closes only when its proof passes, not when its PR merges.

- **Code gaps:** a Rust or e2e test that fails before the fix and passes after, named in the FIXES.md entry.
- **UI gaps:** desktop smoke in Chromium plus one native WebKitGTK screenshot, and the 1-CPU lane green.
- **Agent gaps:** the fake-model suite and one live agent run on a real desktop.
- **Run gaps:** a pass line in STATE.md with date, machine and counts.
- **The plan as a whole:** the 200 GB move finishes on the VM with every item verified or listed as failed with a reason, and the signed report opens.

