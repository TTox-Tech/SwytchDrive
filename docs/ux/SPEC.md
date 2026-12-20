# SwytchDrive · Desktop product design

**TTox.Tech / C1 Classic / Desktop + CLI / v1**

Move between two personal Google accounts. Let the operator inspect the work before the first write, resume a large job, and prove what reached B before touching originals in A.

## Local Drive rules

Inventory → choose roots → expand a folder → choose a method. Copy and Transfer inherit until overridden. Review and Exclude hold the entire subtree, even when a child has a different method. Bulk changes affect checked roots including filtered ones. Save selection retains up to 20 drafts in memory for this scan. Choose one, restore it for review or discard it. Restoring never starts a job. Undo reverses one edit. Rescanning clears it. Inventory totals describe the source. Plan shows effective methods after restrictions and ownership fallback.

Policy Studio → Builder or JSON → Save version → Impact → Review activation. Select a real inventory scope for Impact. The backend evaluates existing restrictions first and shows additional holds and up to 25 exclusion reasons. Activation is device-wide across future Drive plans, including other selections. It never starts a job. In Rules, validate the installed pack or retire a local rule with confirmation. History restores a draft for review. Block and Review both exclude matching files. A Review hold is not a Swytchcode approval request. Folder matches use case-insensitive substring search over known parent names in the last scan. Extensions come from names. Folder creation, Gmail and cleanup are outside these file filters.

Assistant draft sends the instruction to the selected gateway. Inspect its response before loading it. Ordinary chat receives counts and conversation history. Propose selection additionally shares names, sizes, temporary references and hierarchy. Check the gateway's upstream configuration before sharing metadata. The assistant cannot activate a rule.

## Desktop rehearsal

Open Inventory → Try sample folders or Security Center → Sample folders. Edit methods for six examples, save one in-memory preset and choose Test against draft. Policy Studio offers a visual draft, local JSON, templates and up to 20 encrypted versions. Simulation uses case-insensitive folder substrings, extension and method. Review and Exclude hold examples out first. Rehearse migration steps through a synthetic scope, checkpoint, verification and report. No Drive access, durable approval, hash verification or agent dispatch occurs in this path.

**Live inventory.** Shift-click selects eligible siblings. Matching and inversion operate on filtered top-level names. Bulk methods affect all selected roots, even hidden ones. Selecting a parent supersedes loaded child selections. Choose nested overrides in the Method column. Undo reverts the last inventory edit. Review method overrides and final counts in Plan. Destination mapping remains sample-only.

**Compatibility.** The local draft format is separate from the [Swytchcode policy schema](https://docs.swytchcode.com/configuration/policy-json/) checked on 15 December 2026 with CLI baseline 2.28.3. No new tools, dependencies, licenses, paid services or quota consumption are required for simulation. The sample view cannot publish. Local activation and AI drafting are separate controls. Reloading clears unsaved drafts.

## 01 · Information architecture

### Operating assumptions

- **Window.** 1280 × 800 CSS px, including an app header below native window chrome. One active migration per window. Close the window only after explaining whether a background worker will continue. If none is running, checkpoint and pause.
- **Local boundary.** The Tauri process orchestrates the move. Plans, progress and audit data persist on this device. Credentials go to the OS keychain. Google and Swytchcode still require network access. No TTox.Tech relay is assumed. Never label the entire workflow offline.
- **Provider scope.** Only personal Google accounts are selectable in v1. The source and destination are different Google identities. Later providers supply their own inventory, capability, conflict, verification and cleanup rules. Hide unavailable providers.
- **Safety default.** Keep originals. Optional cleanup means move verified, source-owned copies to Trash. Permanent deletion is excluded. Transferred ownership, excluded items, ambiguous duplicates, failures and weakly verified copies never enter cleanup.
- **Prototype boundary.** The three HTML files share one offline simulation, each opening at a different checkpoint. No real login, key, AI service, policy grant or provider call. Local CSS, inline icons and fonts. Other screens are compact previews. The full implementation contract follows. CLI transcripts describe a proposed interface.

### Navigation

| Area | Destination | What lives here | Key |
|---|---|---|---|
| Setup | First run | CLI check, API key, assistant choice. Reopen from Settings. | Tab order |
| Migration | Connect | A and B, browser sign-in, storage and reconnect | Alt+1 |
| Migration | Scan | Read-only scope, folders, ownership, exclusions | Alt+2 |
| Migration | Gmail (no rail entry) | Optional part of a Google source. Opens from the Scan screen's "Also in this Google account" box once A is connected; the rail keeps Scan lit. Without a Google source it shows "Connect a Google account as A first" | n/a |
| Migration | Plan | Methods, order, conflicts, estimates and start | Alt+3 |
| Migration | Move | Live items, pause, retries and provider waits | Alt+4 |
| Migration | Verify | Per-folder evidence, mismatches and rechecks | Alt+5 |
| Governance | Approvals | Account B acceptance during Move. Optional cleanup in A after Verify. | Alt+6 |
| Governance | Audit log | Call and decision history, detail, redacted export | Alt+7 |
| System | Settings | Categories on the left: Accounts (Swytchcode, Google), Agent & governance (Agent, Policies, Approvals), This device (Data & privacy, Device). Each category saves on its own | Alt+8 |
| Header | Agent | Side panel for the configured agent (Hermes, OpenClaw or another). The header and panel title say "Agent"; the provider name appears once, under the panel title | Alt+J |
| Home | Console | The assistant chat as the main page. A move request appears in the chat as a card with Approve and start, Deny and Review plan. Opens first when an assistant is set and no move is running | Alt+0 |
| Header | Steps | Connect, Scan, Plan, Move, Verify pills, the same words as the rail. Done steps show a check, the next one is orange | n/a |

First run is a gate, not a permanent sidebar destination. Keep Approvals reachable from both Move and Verify. The count represents review groups, never the number of authorizations. A dry run previews the queue without creating real ownership requests. Navigation never submits an operation.

### Window contract

~~~text
+-------------------+------------------------------------------------------------------+
| SwytchDrive       | Personal migration / SD-0248     Rules locked  Assistant  Keys   |
+-------------------+------------------------------------------------------------------+
| MIGRATION         | Title  [state]                         Secondary  [Main action]  |
| Accounts          | A source -> B destination                                        |
| Inventory         |------------------------------------------------------------------|
| Plan              | Counts, current evidence, next decision                          |
| Move              |                                                                  |
| Verify            | Primary table or two-pane review                 +--------------+|
| GOVERNANCE        |                                                  | Optional AI  ||
| Approvals      1  |                                                  | drawer       ||
| Audit log         |                                                  +--------------+|
| Settings          |------------------------------------------------------------------|
|                   | Recovery hint                              Governed by Swytchcode|
+-------------------+------------------------------------------------------------------+
~~~

Use the supplied C1 lockup. Rail 212 px, top bar 64 px, workspace gutters 32 px, assistant 480 px maximum. At narrower sizes collapse the rail to labelled icon buttons, then use a horizontal navigation strip. Reflow controls and keep horizontal overflow inside data regions. Native menus, keyboard focus and Escape must work at 200% zoom. At 1280 × 800 the main action precedes any scrolling.

Use Hanken Grotesk for headings 32/40 at 700, section headings 20/28 at 650, prose 16/24 and hints 14/20. Use IBM Plex Mono for paths, sizes, IDs, logs and counts at 14/20, field labels at 12/16. Right-align numerical columns, keep units attached and give filenames the flexible width. Monetary-style abbreviations such as 12K are unsuitable for decisions.

| Role | Value | Contract |
|---|---|---|
| Ground / panel / divider | #161614 / #1D1D1B / #2E2D2B | Soft corners (8 px controls, 12 px panels, pill steps), 1 px lines, no gradients. Only floating layers (dialogs, toasts) cast a shadow |
| Text / quiet | #EFECE7 / #918E89 | 15.38 / 5.55 on ground. 14.33 / 5.17 on panel |
| Main action | #F29424 | Ground ink on orange, 7.80:1. One primary control in the active context. The C1 logo and selection stripe are identity cues. |
| ALLOW / BLOCK | #73D6A2 / #FF8880 | Check or blocked icon plus label. At least 9.54 / 7.30 on these surfaces |
| Pending / info | #F3D16D / #89BFFF | Hourglass or information glyph plus label. At least 11.38 / 8.81 |
| Focus / input border | #89BFFF / #918E89 | 2 px focus ring, 2 px offset. Use 1 px quiet for required control boundaries. Divider color alone is insufficient. |

### Shared fixture

Job SD-0248, plan v1, rule snapshot R7, UTC, decimal GB. A is dev.original@example.com. B is dev.archive@example.com. Addresses and target IDs are fictional. Values are rounded for display. Compare quota in bytes.

| Inventory | Items | Size | Planned method |
|---|---:|---:|---|
| Projects | 640 | 26.4 GB | Copy, keep both for 24 name conflicts |
| Photos | 4,000 | 120.0 GB | Copy |
| Google Docs | 80 | 0.8 GB | Transfer ownership, B must accept |
| Gmail | 7,520 | 39.2 GB | Import messages |
| Shared with me | 160 | 13.6 GB | Exclude, owner disabled copying |
| Scanned | 12,400 | 200.0 GB | 12,240 planned, 186.4 GB |

The inventory total is a logical estimate. Source quota and scanned size happen to coincide here. Shared data may not count toward A’s quota. Check B against both A’s reported usage and the planned incremental storage. Recheck before starting, before taking ownership and after quota errors.

## 02 · User flow

~~~mermaid
flowchart TD
  A["First run"] --> B{"CLI and key ready?"}
  B -->|No| C["Fix setup and retry"]
  C --> B
  B -->|Yes| D["Connect A and B"]
  D --> E["Read-only inventory"]
  E --> F["Dry run and conflicts"]
  F --> G{"B has capacity?"}
  G -->|No| H["Reduce scope or free space"]
  H --> F
  G -->|Yes| I["Start move"]
  I --> J["Check every call"]
  J -->|ALLOW| K["Execute and log"]
  J -->|BLOCK| L["Record and exclude"]
  J -->|REQUIRES APPROVAL| M["Review exact calls"]
  M -->|B accepts| K
  M -->|Decline| L
  M -->|Expired| N["Refresh and review again"]
  N --> M
  K --> O{"Any work left?"}
  L --> O
  O -->|Yes| J
  O -->|No| P["Verify each result"]
  P -->|Mismatch| Q["Repair or exclude"]
  Q --> J
  P -->|Eligible| R{"Clean up A?"}
  R -->|Keep originals| S["Summary and audit"]
  R -->|Review| T["Review verified copies only"]
  T -->|Decline| S
  T -->|Expired| T
  T -->|Approve| U["Recheck exact calls and trash in A"]
  U --> S
~~~

~~~mermaid
flowchart TD
  A["Provider or policy error"] --> B{"Reason"}
  B -->|Token expired| C["Reconnect same identity"]
  B -->|Storage full| D["Pause writes to B"]
  B -->|Rate limited| E["Wait on affected queue"]
  B -->|Rule blocked| F["Explain rule and hold item"]
  C --> G["Reconcile checkpoint"]
  D --> H["Free space or revise plan"]
  H --> G
  E --> G
  F --> I["Exclude or request policy review"]
  I --> G
  G --> J["Re-evaluate before dispatch"]
~~~

### Recovery contract

| Trigger | Exact message and action | Resume invariant |
|---|---|---|
| Token expired | “Account B disconnected. Reconnect dev.archive@example.com to continue.” / Reconnect B | Stop affected calls. Verify the same identity. A different identity requires a new plan. |
| B storage full | “Account B is full. Writes are paused. Your originals are unchanged.” / Check storage | Pause writes and ownership acceptance. Re-read free bytes. Reduce scope through a new dry run. |
| Rate limited | “Gmail returned 429. Next attempt in 02:44. Drive is unaffected.” / Details | Respect provider retry timing, otherwise use bounded exponential backoff with jitter. Never reset completed counts. |
| Rule blocked | “R7 blocked this copy. The source file stays in A.” / View rule | No provider write. Record the attempted operation. Retry only if eligibility or policy changes. |
| Approval expired | “Requests expired. Refresh the list and check the scope again.” / Refresh requests | Preserve successes. Rebuild unsent requests only. Never resubmit an old approval. |
| Unknown write result | “The connection dropped before confirmation. Checking B for a matching item.” / Check result | Resolve the existing operation against B before retrying. Ambiguous matches wait for review. |
| Policy unavailable | “Swytchcode is unreachable. No new calls will run.” / Retry connection | Fail closed. Revalidate policy and approval status after reconnecting. |
| Worker interrupted | “Saved progress found. Check both accounts before resuming.” / Review checkpoint | Restore the journal, reconcile in-flight outcomes, then resume only outstanding work. |

### Approval model

**One human review gesture, one exact grant per approved call.** This is a proposed grouped workflow. It requires Swytchcode support for collecting individually bound decisions from one explicit review. Google HTTP batching alone does not provide that authority.

1. A initiates pending ownership for each eligible document. Do not send invitations during the dry run. Explain that invitations can change access and trigger email.
2. B signs in as the exact prospective owner. B reviews the immutable group OW-01. Show every target, role, permission ID, host, environment, connected account, policy revision, job version and expiry. Provide the complete list before confirmation. No implied consent from A.
3. Confirm the exact listed requests in a single review. Each request must have an independent authorization, identity check, policy decision, consumption state and result. No wildcard consent, reusable grants or automatic follow-on batches. An edit to any reviewed scope creates a fresh review.
4. Recheck membership, eligibility and expiry immediately before execution. If 78 succeed and 2 expire, show “78 accepted. 2 expired. Review the remaining 2.” Never replay the 78. If B declines, leave ownership in A and disclose any newly granted editor access. Revoke access only via a separate governed action.
5. For cleanup, offer groups of up to 100 Drive files with the same account, operation and verification type. 4,000 eligible files mean 40 reviews when grouped consent is available. Each file uses its own exact trash operation. Do not treat a folder as the whole scope. Gmail originals stay by default. Any later mail cleanup uses a separate message-only manifest and confirmation.
6. If native grouped approval is unavailable, show “Grouped review unavailable. Use the configured approval channel.” Deep-link to authorized review if supported. Keep B’s transfers pending. Leave optional cleanup off. Never silently dispatch thousands of individual prompts. The demo’s 15-minute window is illustrative. Use actual server deadlines in production.

## 03 · Screen specifications

Each diagram uses the shared shell above. Brackets denote a control, asterisk denotes the main action, and braces in copy are runtime substitutions. The table and quoted states are the shipping copy contract. The HTML specimens intentionally use shortened sample lists.

### 1. First run

**Purpose.** Establish a working policy connection before reading provider data. Keep the assistant optional.

~~~text
+--------------------------------------------------------------------------+
| SwytchDrive                                      Setup / 1 of 2          |
| Set up this device                                                       |
| [check] Swytchcode CLI found                 swy          [Check again]  |
| Swytchcode API key                 [........................] [Show]     |
| Saved in your OS keychain.                                               |
| Assistant                  ( ) Hermes   ( ) OpenClaw   (x) None          |
| Local endpoint             [http://127.0.0.1:{port}] [Test connection]   |
| Your accounts connect in your browser.             [Save and continue]*  |
+--------------------------------------------------------------------------+
~~~

- Use a centered 640 px setup column. Show detected executable and version, **Check again**, **Installation instructions**, a masked key field with **Show** / **Hide**, radio group and endpoint test. Only show endpoint controls for an assistant. Do not autofill an unverified port or log keys.
- **Empty** — “Enter your Swytchcode API key to check this workspace.” Default to None. Helper “You can enable an assistant later.”
- **Loading** — “Checking the Swytchcode CLI…” then “Checking the key and loading rules…” Disable duplicate submits.
- **Error** — “Swytchcode CLI wasn’t found. Install it and check again.” / “This key couldn’t load rules. Check the key or workspace.” / “Unlock your OS keychain to save credentials.” / “The local assistant didn’t respond. Retry or choose None.”
- **Ready** — “Rules loaded. Credentials saved in your OS keychain.” Continue to Accounts. Never fall back to plaintext.

### 2. Accounts

**Purpose.** Make source, destination and available space unmistakable.

~~~text
+--------------------------------------------------------------------------+
| Accounts                                             [Scan account A]*   |
| A / SOURCE                           B / DESTINATION                     |
| [dev.original@example.com]           [dev.archive@example.com]           |
| [Connect A in browser]               [Connect B in browser]              |
| Connected / Personal Google          Connected / Personal Google         |
| 200.0 GB used / 2,000 GB             64.0 GB used / 2,000 GB             |
| 1,800.0 GB free                      1,936.0 GB free                     |
| [Change account]                     [Change account]                    |
| Capacity check                                            [Refresh]      |
+--------------------------------------------------------------------------+
~~~

- Two equal panels show email hint, browser launch, identity returned by Google, connection status, labeled storage meter and text, reconnect and change controls. Prefill the browser hint from the typed email. Confirm the identity returned, never the hint alone.
- **Empty** — “Connect the account you’re moving from.” Then “Connect a different account for the destination.” Promote Connect A, Connect B and Scan account A in turn.
- **Loading** — “Waiting for Google sign-in in your browser…” / **Cancel sign-in**. Then “Checking storage for both accounts…”
- **Error** — “These are the same Google account. Choose a different destination.” / “You signed in as {actual}. Expected {expected}.” / **Try again**. “Storage is unavailable. Refresh before starting.”
- **Low space** — “B has 140 GB free. A uses 200 GB. Scan A to choose a smaller scope.” Permit a read-only scan. When the plan requires 186.4 GB, show “B needs 46.4 GB more space.” Disable Start move until resolved.
- **Ready** — “Both accounts are connected. Scanning won’t change either account.” Changing A or B invalidates dependent plans and requests after confirmation.

### 3. Inventory

**Purpose.** Show what exists, what is owned and what cannot move.

~~~text
+--------------------------------------------------------------------------+
| Inventory   READ ONLY                    [Scan again] [Build plan]*      |
| 12,400 scanned      200.0 GB      160 restricted       Scan complete     |
| [Search paths]   [All types v]  [Ownership v]  [Show excluded]           |
| [x] Folder or type           Ownership        Items       Size   Status  |
| [x] Projects                 Mine               640    26.4 GB   Ready   |
| [x] Photos                   Mine             4,000   120.0 GB   Ready   |
| [x] Google Docs              Mine                80     0.8 GB   Invite B|
| [x] Gmail                    Mine             7,520    39.2 GB   Ready   |
| [-] Shared with me           Other              160    13.6 GB   Blocked |
| Selected 12,240 / 186.4 GB                           [View exclusions]   |
+--------------------------------------------------------------------------+
~~~

- Provide a read-only progress count, searchable folder tree, type and owner filters, selectable eligible rows, an indeterminate parent checkbox, status details, paginated results and a persistent selection summary. Selection only changes local scope. Show why each disabled row is excluded.
- **Empty** — “No scan yet. Read files and message metadata from A.” / **Scan account A**. No matches “No items match these filters.” / **Clear filters**.
- **Loading** — “Scanning A. {count} items found.” Show the latest checkpoint, **Pause scan** and **Resume scan**. Never invent a denominator.
- **Error** — “Gmail access expired. Drive results are saved.” / **Reconnect A**. “This scan is incomplete. Resume before building the plan.”
- **Ready** — “12,240 items selected. 160 restricted items will remain in A.” Excluded items remain inspectable in a reason list.

### 4. Plan

**Purpose.** Make the dry run explainable and prevent unreviewed writes.

~~~text
+--------------------------------------------------------------------------+
| Move plan   DRY RUN                      [Review scope] [Start move]*    |
| A dev.original@example.com -> B dev.archive@example.com                  |
| IN SCOPE 12,240 | PLANNED SIZE 186.4 GB | EST. 4-6 h | EXCLUDED 160      |
| Transfer methods                                   [B has 1,936 GB free] |
| Source             Method               Items    Size    Review          |
| Projects           Copy                   640 26.4 GB    Keep both     > |
| Photos             Copy                 4,000  120 GB    Ready         > |
| Google Docs        Transfer ownership       80  0.8 GB    B must accept >|
| Gmail              Import messages      7,520 39.2 GB    Ready         > |
| Shared with me     Leave in A             160 13.6 GB    Restricted    > |
| 24 name conflicts / Keep both                          [View conflicts]  |
| 80 ownership requests need B. Cleanup is separate.        [Review rules] |
+--------------------------------------------------------------------------+
~~~

- Show plan version, account direction, four metrics, free-space drilldown, methods, per-group detail, exclusions, conflict list and policy summary. Duration is an estimate excluding waits for consent. If no measured baseline exists, show “Estimate unavailable.”
- **Review scope** opens order and inclusion controls. **View conflicts** lists source path, existing B path and proposed result. Choices **Keep both** or **Skip incoming**. Default to “Keep both copies.” Example “Projects / mix (from A).wav”. Never silently overwrite. Recalculate the version, totals, approval preview and quota after changes.
- **Empty** — “Select at least one eligible item in Inventory.” / **Open inventory**.
- **Loading** — “Checking methods, conflicts and available space. No changes are being made.” Keep Start move unavailable.
- **Error** — “This plan is out of date. Scan changes before starting.” / **Refresh plan**. Unresolved conflicts “Choose how to handle {count} conflicts.” / **Review conflicts**.
- **Ready** — “Starting this move won’t delete anything in A.” Confirmation **Start this move?** shows A, B, plan version, first folder, size, exclusions and invitations. “80 ownership transfers will wait for B. Nothing will be deleted from A.” Default **Cancel**, explicit **Start move**. Lock the run to the reviewed version.

### 5. Move

**Purpose.** Keep a long transfer observable and recoverable.

~~~text
+---------------------------------------------------------------------------+
| Move   IN PROGRESS                             [Audit log] [Pause move]*  |
| A dev.original@example.com -> B dev.archive@example.com                   |
| 7,650 / 12,240 items                                              62.5%   |
| [=========================---------------]                                |
| Elapsed 01:42:08   Remaining Recalculating    Awaiting B 80   Failed 3    |
| Recent activity                             [All] [Drive] [Gmail] [Failed]|
| Item                                      Service     Size    Status      |
| Receipts / Flight itinerary.eml            Gmail      1.2 MB   Limited >  |
| Photos / Ladakh / DSC_0912.NEF             Drive     42.8 MB   Copied  >  |
| Docs / Project timeline                    Drive       84 KB   Waiting >  |
| Archive / Vendor statement.eml             Gmail      3.8 MB   Failed  >  |
| [Review 80 requests]                                    [Retry 3 failed]  |
| Gmail returned 429. Next attempt in 02:44. Drive is unaffected. [Details] |
+---------------------------------------------------------------------------+
~~~

- Header, item progress and accessible meter, elapsed time, recalculated remaining estimate, failure and acceptance counts, filtered live ledger, contextual item details, retry control, rate-limit banner and audit link. The product ledger pages through all items with search and stable row keys. The sample shows recent records.
- **Count model** — 4,640 copied + 3,010 imported = 7,650 completed. 80 pending, 3 failed and 4,507 queued or in flight. 7,650 / 12,240 = 62.5%. This measures item completion, not bytes or proof of verification. Never silently remove skipped or failed items from the original denominator.
- **Empty** — “No move started. Review your plan first.” / **Open plan**.
- **Loading** — “Starting move. Checking the saved plan and both accounts…” Show a count only when confirmed. A 429 waits only on that service. A retry during the wait says “3 retries queued until the Gmail limit clears.”
- **Error** — “{file} couldn’t be imported. Check destination access and retry.” / **Retry failed**. Keep source data. Reconcile uncertain results before replaying.
- **Paused** — “Pausing after in-flight calls finish…” becomes “Move paused. The checkpoint is saved.” / **Resume move**. Pause stops new calls. It cannot roll back accepted provider operations.
- **Complete** — “Transfer finished. Verify the results before cleanup.” / **Verify results**. Partial completion “{count} items still need review.” / **Review remaining items**. Pending ownership never counts as transferred.

### 6. Verify

**Purpose.** Prove results using evidence appropriate to each data type.

~~~text
+--------------------------------------------------------------------------+
| Verify results                     [Export report] [Retry 2 mismatches]* |
| 12,238 passed       2 failed       0 pending           Run V-03          |
| [All folders v]   [Failed only]   [Search name or ID]                    |
| Folder / type         Source B found   Evidence                  Outcome |
| Photos                 4,000   4,000   Binary checksums          Pass    |
| Projects                 640     640   638 checksums match       2 failed|
| Google Docs               80      80   Same IDs and B owns       Pass    |
| Gmail                  7,520   7,520   Message mapping           Pass    |
| [Inspect differences]               [Keep originals]    [Review cleanup] |
+--------------------------------------------------------------------------+
~~~

- Later fixture after B accepted and imports finished. Rows expand to source ID, B ID, version, size, comparison method and result. Export a redacted report. Display “Failed”, “Unavailable”, “Pending”, “Passed” and “Count only” explicitly.
- Compare matching checksum algorithms on binary copies when available. Missing digest means unavailable, never pass by size alone. For native ownership, confirm the same resource ID and B as the owner. For imported mail compare source-to-B mapping, normalized message evidence and counts. Do not claim byte equality for rewritten content.
- **Empty** — “No completed items to verify.” / **Open move**.
- **Loading** — “Checking {folder}. {done} of {total} items compared.” / **Pause verification**. A skipped or blocked item retains that label.
- **Error** — “2 files have different checksums. Their originals will stay in A.” / **Inspect differences**. Offer **Re-copy selected** only after a fresh policy check, then **Verify again**.
- **Ready** — “4,000 Photos copies verified. Review cleanup or keep the originals.” Only strong evidence enables cleanup, even when another folder failed. An unavailable comparison says “No matching checksum. Keep this original.” The default end state keeps all source copies.

### 7. Approvals and cleanup

**Purpose.** Let B accept ownership during the move and let A decide on cleanup after verification. Present them in separate contexts.

~~~text
+------------------------------------------------------------------------------+
| Approvals                                                    [Audit log]     |
| [Ownership / 80]   [Cleanup / 100]                     During move           |
|-----------------------+--------------------------------------------------    |
| REVIEW GROUP          | REQUIRES APPROVAL                Expires in 15:00    |
| OW-01                 | Accept 80 ownership requests?                        |
| Google Docs           | B becomes the owner. A keeps editor access.          |
| 80 calls / Account B  | Acting account    dev.archive@example.com            |
|                       | Tool              drive.permissions.update           |
| B must accept         | Change            role=owner, transferOwnership      |
|                       | Scope             80 items, 80 decisions             |
|                       | [View all 80 calls] [Decline group] [Accept 80 as B]*|
|-----------------------+--------------------------------------------------    |
| Changed calls need a new review.                          [Locked rules]     |
+------------------------------------------------------------------------------+
~~~

- Header, phase tabs, pending group queue, reviewed and expired history, selected actor, effect, arguments, fixed request list, server deadline, reject, review and final confirmation. Production tabs show only real eligible groups. The demo tabs deliberately jump between two labelled snapshots.
- **Ownership** — “Accept 80 ownership requests?” “B becomes the owner. A keeps editor access. Only the listed documents change.” / **View all 80 calls**, **Decline group**, **Accept 80 as B**. An unauthenticated B sees **Sign in as B**. An approval from A cannot substitute.
- **Cleanup** — “Move 100 originals to Trash?” “These 100 copies passed checksum verification in B. Only the matching originals in A move to Trash.” Show A, B, Photos / 2024, TR-01, group 1 of 40, exact IDs, source versions, verification time and tool drive.files.update with trashed=true. **Keep originals** or **Trash 100 in A**. No preselected automatic next group.
- **Manifest** — “Exact calls · {group}”. Actor, host, environment, rule revision, version, change and all row IDs. Inspect every file including the last. Removing an item rebuilds the manifest and invalidates the prior confirmation. No secrets. Confirmation repeats the operation, direction, count and **Back to review** as default focus. No global keyboard shortcut can consent.
- **Empty** — “No requests need your decision.” Cleanup before verification “Verify copies before reviewing cleanup.” / **Open verification**.
- **Loading** — “Checking ownership, file versions and approval deadlines…” Disable both submit buttons during dispatch. “{done} of {total} results recorded.”
- **Error** — “The signed-in account doesn’t match B. Reconnect the destination.” / **Reconnect B**. “{count} files changed after verification. Verify them again.” / **Review changes**. Expiry and unsupported-channel behavior follow the approval model.
- **Done** — “B accepted 80 documents.” / “100 originals moved to Trash. 3,900 remain untouched.” / **View decisions**. Declining leaves originals in place. Dismissing a dialog defers it without denial.

### 8. Audit log

**Purpose.** Explain what was requested, who decided and what actually ran.

~~~text
+--------------------------------------------------------------------------+
| Audit log    SD-0248                                 [Export audit log]* |
| [Search tool, item or request] [Decision v] [Account v] [UTC range v]    |
| Time UTC   Actor   Tool                        Decision       Result     |
| 10:42:08   B       gmail.messages.import        ALLOW          429 / wait|
| 09:10:08   B       drive.permissions.update     REQUIRES ...   Held      |
| 09:02:11   local   policy.evaluate             BLOCK          Excluded   |
| 09:00:00   A       drive.files.list             ALLOW          Read      |
| [Previous]  1-50 of 18,240  [Next]              [Inspect selected event] |
+--------------------------------------------------------------------------+
~~~

- Job selector, explicit UTC/local time toggle, search, account, decision, result, time and method filters, paginated ledger, event detail and export. Never truncate the decision in production. The ASCII width abbreviates the header example only.
- One row per call attempt. Append separate pending, decision, expiry, denial and provider outcome events linked by request ID. Store timestamp with timezone, tool, actor, safe target ID, rule revision, group, attempt, outcome, duration and provider code. Distinguish **ALLOW**, **BLOCK**, **REQUIRES APPROVAL** and **APPROVE** from **Succeeded**, **Failed**, **Held** and **Not sent**.
- **Empty** — “No calls recorded for this move.” Filter miss “No events match these filters.” / **Clear filters**.
- **Loading** — “Loading events from this device…” / “Preparing a redacted export…”
- **Error** — “Couldn’t write the export. Choose a writable folder.” / **Choose folder**. If journaling fails, “Audit log unavailable. New writes are paused.” / **Retry logging**.
- **Export** — “Export filtered events” with CSV or JSONL, visible row count, range and destination. Exclude tokens, credentials, message content, raw arguments and private filenames by default. Escape spreadsheet formula prefixes in CSV. “Saved {count} redacted events to {path}.” The offline sample exports illustrative CSV only.

### 9. Settings and locked rules

**Purpose.** Show effective policy and local configuration without implying the operator can weaken rules.

~~~text
+--------------------------------------------------------------------------+
| Settings                                                                 |
| ACCOUNTS           | Swytchcode account                                  |
|  Swytchcode account| Sign-in, API key and workspace                      |
|  Google accounts   | Account        Signed in · {name}       [Not you?]  |
| AGENT & GOVERNANCE | Workspace      {name} [Use this workspace]          |
|  Agent             |                                         [Save]      |
|  Policies          |                                                     |
|  Approvals         |                                                     |
| THIS DEVICE        |                                                     |
|  Data & privacy    |                                                     |
|  Device            |                                                     |
| Swytchcode CLI      Connected                         [Check again]      |
| API key             OS keychain                       [Replace key]      |
| RULES R7 / LOCKED                    Last checked {time} [Refresh rules] |
| ALLOW                Read metadata, copy owned files, import mail        |
| REQUIRES APPROVAL    Accept ownership, trash verified source copies      |
| BLOCK                Restricted copies, permanent deletion               |
| Assistant [Hermes v]    Local endpoint [Check local port]         |
| Local records        {path}                            [Open folder]     |
+--------------------------------------------------------------------------+
~~~

- Filter rules by tool, see actor and source, immutable ID, last sync and why a policy matched. Read-only rules have **Refresh rules** as the action. Save applies only to local preferences. Never expose an allow-all override.
- Show **OS keychain**, **Local execution** and **Online policy checks** separately. Provide credential replacement, reconnect, assistant adapter, endpoint test, motion preference that respects the OS, audit folder and export. Lock account switching during active writes.
- **Empty** — “No active rules loaded. Start is unavailable.” / **Check connection**.
- **Loading** — “Refreshing the effective rules for both accounts…” Keep the cached revision visible as stale.
- **Error** — “Rules couldn’t be refreshed. No new calls will run.” / **Retry**. On revision change “Rules changed from {old} to {new}. Review the plan again.” Hold stale grants.
- **Ready** — “R7 is active. Swytchcode controls these rules.” / “Local preferences saved.”

### 10. AI chat drawer

**Purpose.** Turn an instruction into an inspectable plan diff. Keep execution outside chat.

~~~text
+------------------------------------------+-------------------------------+
| Move plan / v1                           | Assistant                 [X] |
|                                          | Hermes / Read-only checks     |
| Current review remains behind the drawer | You                           |
|                                          | Move only my Photos folder    |
|                                          | first                         |
|                                          | Proposed plan change          |
|                                          | First phase     4,000 Photos  |
|                                          | Later phase      8,240 items  |
|                                          | Excluded        160 unchanged |
|                                          | [Dismiss] [Apply to plan]*    |
|                                          | [Message.............] [Send] |
+------------------------------------------+-------------------------------+
~~~

- Open with Alt+J. Header shows adapter, local connection, plan revision and **Close**. Thread, composer, stop-generation control, diff, explicit dismissal and apply action. Send only the minimum approved plan metadata to a configured local adapter. Do not send credentials or mail bodies. A local endpoint alone does not prove its downstream model is offline.
- **Empty** — “Ask how to change this plan. I can propose changes, but I can’t run them.” Disabled “No assistant selected.” / **Open settings**.
- **Loading** — “Preparing a proposal for plan v1…” / **Stop**. Editing or closing never starts a transfer.
- **Proposal** — “Move Photos first, then continue with the other 8,240 items?” Show 4,000 Photos files, 120.0 GB first. Explain the remaining scope stays included. If the intent is ambiguous, offer **Photos only** or **Photos first** before applying.
- **Apply** — “Plan v2 saved locally. No transfer started.” Return to the dry run, recompute checks and invalidate stale approvals. In a running job the assistant is read-only. “This run is locked. Start a new plan to change the order.”
- **Error** — “The assistant is unavailable. Your plan is unchanged.” / **Retry**. “This suggestion uses an older plan. Generate a new proposal.” Reject invalid tool requests and any attempt to approve or execute.

## 04 · Components and interaction

| Component | States | Behavior and accessibility |
|---|---|---|
| Button | Default, hover, focus, pressed, busy, disabled, destructive | 44 × 44 minimum. One orange action per active screen. Busy keeps width and prevents repeats. An adjacent reason explains disabled actions. Destructive labels include count and account. |
| Input | Empty, filled, masked, focused, checking, invalid, read-only | Persistent label and associated hint. Use aria-invalid and a linked error. Never paste back real keys or put them in history. |
| Table row | Default, hover, focus-within, selected, partially selected, blocked, pending, failed | Native table headers. 48 px rows. Accessible details button. Selectable inventory uses native checkboxes in 44 px labels. Retain identity and selection through sort. |
| Progress bar | Unknown, determinate, paused, waiting, partial, complete | Expose value and unit. Omit aria-valuenow when unknown. Announce state changes and 10% milestones, never each file. Keep verification separate. |
| Status chip | Allowed, blocked, needs review, approved, expired, unavailable | Static text and icon. Never convey meaning by color alone. An approved operation may still fail. A filter uses a real pressed button. |
| Approval card | Loading, actionable, wrong actor, submitting, partial, expired, denied, completed | Show consequences, exact scope, expiry and trigger. Keep selection fixed. A changed payload requires a new confirmation. No timed acceptance or global approve-all. |
| Toast | Informational, saved, warning, failure | Polite status for noncritical feedback. Hold 6 seconds. No action depends on a toast. Critical failures stay inline with a recovery action. |
| Dialog or drawer | Closed, open, validating, submitting, recoverable error | Label by heading, contain focus, inert background, Escape dismisses review, safely restore focus. Focus Back or Cancel first. Submitting cannot be repeated. |
| Navigation | Current, available, locked, compact | aria-current on one page. Locked steps explain prerequisites. Never use a colored stripe without a selected state. |
| Live ledger | Following, filter active, paused follow, new rows available | Stop following during keyboard review or selection. Provide “Show {count} new events”. Preserve scroll position. |
| Call manifest | Current, stale, partially consumed | Per-call ID, tool, account, change and safe arguments. Display exact row count and immutable version. Hold changed rows. |

### Input and motion

- **Tab / Shift+Tab** traverse visible interactive elements. Include a skip link. **Enter / Space** activate focused controls. **Escape** returns from a drawer, cancels a review or clears search. Use native select, checkbox and radio behavior. No keyboard trap outside a modal.
- **Alt+1…8** navigate. **Alt+J** opens chat. **Alt+P** pauses or resumes. **Alt+R** queues failures on Move. **Alt+V** opens the current manifest. **Alt+Enter** reviews the main action. It never approves a call. **?** shows shortcuts outside input fields. In chat use Enter to send, Shift+Enter for a newline. Preserve OS shortcuts and provide button equivalents.
- No command palette (removed in F-93: it duplicated the rail and added a header button nobody needed). Less frequent actions stay on their screens. Was: **Ctrl+K** to search the active screen’s commands, arrow keys to choose and Enter to open the relevant dialog. Include export, reconnect, filter, scope and settings. No palette command may execute a destructive action. The specimens include a searchable subset with keyboard navigation.
- Progress interpolates confirmed values for 160 ms linear. Use 120 ms ease-out for the active-row marker, 100 ms for the review border and 140 ms for verification glyph changes. Display text immediately. With reduced motion use zero durations, no scroll animation and no spinners.
- On Linux, test WebKitGTK with Orca and keyboard only. At 200% zoom keep actions reachable, descriptions associated and columns scrollable. Validate contrast against actual surfaces. Aim for WCAG 2.2 AA. This specification is not a conformance audit.

## 05 · HTML mockups

Open any individual HTML file locally. Fonts, SVG, styles, initial markup and interaction code are embedded. Each file starts with a different demo snapshot. No keys, server or network needed.

| File | Walkthrough |
|---|---|
| [SwytchDrive-Plan.html](#05--html-mockups) | Inspect conflicts and capacity. Try Alt+J, preview the Photos-first diff, apply it and review v2. Start move requires a second confirmation and jumps to a saved checkpoint. |
| [SwytchDrive-Move.html](#05--html-mockups) | Pause, resume, filter failures, queue retries during the Gmail wait and open a file. Use ? to end the simulated wait or expire a review. |
| [SwytchDrive-Approvals.html](#05--html-mockups) | Inspect the 80-call manifest, dismiss or accept as B, then inspect an independent 100-file cleanup snapshot for A. Review the sample audit log and export CSV. |

These are in-memory demonstrations. Reload resets a file. The approval and cleanup tabs compare different times, not concurrent permission to delete. The mock service clock, example rules and simplified successful responses do not model a live job. File names and counts are illustrative. API adapters, credentials, a real CLI, background execution and persisted audit are outside this deliverable.

## 06 · Matching CLI

Use the same job, request IDs, verbs, policy names and outcomes as the desktop client. Prompt on the controlling terminal. An empty response never begins work or grants consent. Without an interactive terminal, return the pending state and exact review ID. Do not add a blanket yes flag. Respect NO_COLOR and disable cursor rewrites when piped. The desktop and CLI must share one journal and one writer lease per job to avoid duplicate calls.

~~~text
SWYTCHDRIVE   /   SD-0248   /   Demo transcript
Local mover • OS keychain • Swytchcode R7 locked
All addresses and request IDs are fictional. Times are UTC.
These are proposed commands for SwytchDrive. No CLI is installed by this kit.

$ swytchdrive plan
DRY RUN   SD-0248   v1
A  dev.original@example.com                 200.0 GB used / 2,000 GB
B  dev.archive@example.com                   64.0 GB used / 2,000 GB
B  free space                             1,936.0 GB

SOURCE           METHOD                 ITEMS        SIZE   REVIEW
Projects         Copy                     640     26.4 GB   Keep both · 24
Photos           Copy                   4,000    120.0 GB   Ready
Google Docs      Transfer ownership        80      0.8 GB   B must accept
Gmail            Import messages        7,520     39.2 GB   Ready
Shared with me   Leave in A               160     13.6 GB   BLOCK

Scanned    12,400    In scope    12,240    Excluded    160
Planned    186.4 GB  Estimate    4–6 h     Conflicts    24
REQUIRES APPROVAL   B must accept 80 ownership requests.
REQUIRES APPROVAL   Cleanup is separate. Keep originals by default.
No account data changed. To start, run swytchdrive move.

$ swytchdrive move
SD-0248 v1    dev.original@example.com → dev.archive@example.com
12,240 items   186.4 GB   160 excluded   No source deletion
Start move? [y/N] y
ALLOW     drive.permissions.create     80 ownership invitations sent
WAITING   OW-01                        Account B must accept
... later, at the saved checkpoint ...
IN PROGRESS   7,650 / 12,240 items   62.5%   elapsed 01:42:08
Remaining     Recalculating         Failed 3     Awaiting B 80
RATE LIMITED  Gmail      Receipts / Flight itinerary.eml       1.2 MB
COPIED        Drive      Photos / Ladakh / DSC_0912.NEF       42.8 MB
AWAITING B    Drive      Docs / Project timeline                84 KB
FAILED        Gmail      Archive / Vendor statement.eml         3.8 MB
429 · Gmail will retry in 02:44. Drive is unaffected.
[p] pause or resume  [r] queue failed  [a] approvals  [l] audit log
Use swytchdrive approve in another terminal to review OW-01.

$ swytchdrive approve
REQUIRES APPROVAL   OW-01   80 exact calls   expires in 15:00
Actor     B · dev.archive@example.com
From      A · dev.original@example.com
Method    drive.permissions.update      www.googleapis.com · Demo
Change    role=owner · transferOwnership=true
Scope     SD-0248 v1 · R7 · Google Docs · 80 targets
Effect    B becomes owner. A keeps editor access.
[v] view all  [d] decline group  [a] accept 80 as B  [Enter] defer
> v
OW-01-001   doc_001    perm_B_001    Project timeline
OW-01-002   doc_002    perm_B_002    Research note 002
... 77 intermediate rows omitted from this transcript only ...
OW-01-080   doc_080    perm_B_080    Research note 080
> a
Accept 80 ownership requests as B? [y/N] y
APPROVE   80 call-specific decisions recorded · 80 accepted · 0 failed
No source files deleted. Verification is still required.

$ swytchdrive approve
... later, after verification, cleanup selected for Photos ...
REQUIRES APPROVAL   TR-01   group 1 of 40   expires in 15:00
Actor     A · dev.original@example.com
Target    A · Photos / 2024 · 100 originals
Verified  B · dev.archive@example.com · 100 checksum matches
Method    drive.files.update            www.googleapis.com · Demo
Change    trashed=true · 100 separate decisions · no permanent deletion
[v] view all  [k] keep originals  [t] trash 100 in A  [Enter] defer
> t
Move 100 originals to Trash in A? [y/N] y
APPROVE   100 decisions · 100 trashed · 0 failed · 3,900 untouched
Audit     SD-0248 / TR-01

Fallback when grouped decisions are unavailable
HELD   Grouped review unavailable. Use the configured approval channel.
       No source cleanup started. Originals remain in A.
~~~

## 07 · Acceptance scenarios

| Scenario | Evidence required before release |
|---|---|
| First run without CLI or with locked keychain | Setup stops before provider connection. No secret enters logs. |
| B below A usage but above selected estimate | Show warning, permit scan and explain the selected scope. Reject writes if B falls below the final estimate. |
| Reconnect returns a different Google identity | Existing scope and approvals remain unusable. No write is dispatched. |
| B accepts 78 of 80, 2 expire | 78 ownership changes recorded once. Pending count 2. Review only the unresolved calls. |
| One source version changes after verification | Hold that item. Refresh scope and confirm the new exact set before any newly scoped write. |
| 429 while other calls remain allowed | Only the affected provider queue waits. Retries observe the delay. Counts stay stable. |
| Same request opened in CLI and desktop | Exactly one consumes the grant. The other displays the authoritative recorded result. |
| Unavailable hash or ambiguous duplicate | No automatic cleanup. The evidence gap and recovery action remain visible. |
| Restricted copy, declined review or unavailable approval channel | No blocked operation runs. The decision and lack of provider dispatch appear separately. |
| Keyboard and assistive technology | Focus enters and leaves each dialog correctly, count changes are announced sparingly and the first destructive action is never the default. |

## Technical references

- [Swytchcode human approval](https://docs.swytchcode.com/policies/human-approval/) describes exact-call validation, online grant checks and approval channels. Grouped in-app review is an integration requirement to validate, not a documented entitlement.
- [Google Drive ownership transfer](https://developers.google.com/workspace/drive/api/guides/transfer-file) describes the two-party consent flow.
- [Drive batching](https://developers.google.com/workspace/drive/api/guides/performance) and [Gmail batching](https://developers.google.com/workspace/gmail/api/guides/batch) distinguish HTTP envelopes from individual calls. A review group is not a quota shortcut.
- [Drive file metadata](https://developers.google.com/workspace/drive/api/reference/rest/v3/files), [Drive trash](https://developers.google.com/workspace/drive/api/guides/delete), [Drive errors](https://developers.google.com/workspace/drive/api/guides/handle-errors) and [Gmail message import](https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/import) inform the verification and recovery design.
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/) provides accessibility criteria. The 44 px minimum control target is a product choice.

### Local review controls

Policy Studio → Rules can undo the most recent activation or retirement after review. Saving a draft preserves this undo. Rollback changes the revision and requires a rebuilt plan. Unfinished jobs block active rule changes.

Assistant proposals share names, sizes and temporary references for checked entries or, with no checks, the whole scan up to 200 entries including folders. Applying a proposal replaces the checked set. Review folder descendants and overrides before starting. Switching assistants clears the conversation and unsaved key. Use Settings → Assistant to replace, test or forget a saved gateway key.
