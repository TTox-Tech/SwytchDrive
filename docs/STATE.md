# Current state

Update this page in every PR that changes what works or what we know. Newest first. Last update: 2027-01-02.

## Where we are

2 January 2027. `swytchdrive daytona` brings archived Daytona v0 sandboxes to the new Daytona (F-248): plan, one approval, import, check, stop, signed report. CLI only. Verified with the Rust tests and `tests/e2e.sh` against stand-ins for both Daytona APIs. The rule pack was checked with the real `swy` 2.28.5 (`--explain`), and a real scan call went through it. Not verified: a real Daytona organization, and an import or stop call through a signed-in `swy`. See [Daytona](DAYTONA.md).

28 December 2026. The security checks pass again (F-246). The keychain code uses `keyring-core` and one store per system instead of the `keyring` crate, so the vulnerable `zbus` is no longer in the lockfiles. Secrets saved by earlier versions still open. Verified with a real GNOME Keyring (`tests/keychain.sh`, and the old crate and the new code reading each other's entries), the Rust tests and `cargo deny`. Not verified: KWallet, a real Windows or macOS keychain.

26 December 2026. The agent asks and suggests (F-241). `next_step` gives it the next question of a move with a ready form, and the account form opens on the service in question. `study_source` puts a finished Drive scan in numbers: biggest folders, old files, exact duplicates, other people's files. The agent has a longer brief and more of the chat. Settings has the model and how deeply it thinks, high unless changed (F-242). The usage indicator is only a circle, and its card says what the calls were for (F-243). What the agent may do has not grown: both new tools only read. Verified with the Rust tests, `tests/e2e.sh`, `tests/agent_redteam.py`, `tests/agent_conformance.py` (built-in agent) and the desktop smoke test (Chromium, mocked IPC). Not verified: a real Hermes with these tools, GPT-6.3 Astra through a ChatGPT plan, Hermes v0.21.5 with that model, the native window. Not built: the same study for storage.

24 December 2026, evening. The README and the design pages say what the engine does: SwytchDrive makes Swytchcode calls, and Swytchcode decides and makes the Drive and Gmail calls through its own integration. For object storage Swytchcode allows or blocks the batch and the copy engine moves the bytes. The README opens with one move from start to finish. Three new clips show the app's real window with sample data (Chromium, mocked IPC) in 3D: a move from the chat to the check, two refused requests, and the layers. The recorded terminal run stays, folded. A new chat suggests a storage move first. Verified with `tests/docs_match.py` and the desktop smoke test. Not verified: a real bucket.

24 December 2026. The README presents a multi-cloud engine, with object storage first and Google accounts as one source. The eight old clips are gone: they showed the earlier window, made-up terabyte counts and a Drive delete rule on a storage copy. The two new ones are the app's real window with sample data (Chromium, mocked IPC), and a recorded terminal run. That run used the real CLI and `swy` 2.28.5, not signed in, between two local S3-compatible servers: the first copy was blocked by `so-approved-destinations`, then 96 objects (250 MB) were copied in one Swytchcode call and all 96 verified. Not verified: a real bucket.

23 December 2026, first real Google Drive copy. The maintainer started a small copy between two real accounts from the chat on the VM, and the copies appeared in the destination's Drive. Not recorded: the number of files and the result of Verify.

24 December 2026. The public repository is `swytchcodehq/swytchdrive`, with the full history. Work lands first on `main` of `TTox-Tech/SwytchDrive` and is merged from there into the public repository about once a day. The README and this page are the same in both. Links in the other files, image names, the update address and the signer the VM scripts accept name the repository they are in. Verified with `tests/vm_update.sh` and `tests/latest_json.py`. Not verified: running the first image published by the public repository.

24 December 2026. When the base image registry refuses, an image build is tried once more with the same images from `mirror.gcr.io` (F-240).

24 December 2026. The agent cannot save a storage move to a destination nobody allowed: the installed policy refuses it before the spec is saved (F-237). A blocked call shows the policy's name and message (F-238). The count of Swytchcode calls moves during a storage copy, and the chat links to the storage plan (F-239). Verified with the real `swy` 2.28.5 and the agent's real tools against a local S3 server, the Rust tests and the desktop smoke test (Chromium, mocked IPC). Not verified: a real S3 or R2 bucket, the native window.

23 December 2026. Telegram approvals and the agent's gateway use ureq 3 (F-236), with no proxy from the environment. Verified with the Rust tests and `tests/e2e.sh` (fake Telegram). Not verified: the real Telegram API, a real agent's gateway.

22 December 2026. The Swytchcode workspace follows the account that is signed in (F-234), and the agent opens the account form itself (F-235). Setup, a new sign-in and every Google sign-in check the project's workspace against the account's own list. Verified with the Rust tests, `tests/e2e.sh` (fake `swy`), the desktop smoke test (Chromium, mocked IPC) and the real `swy` 2.28.5 against a local stand-in for its server. On the VM a missing workspace was the cause, confirmed there. Not verified: this build with a real second Swytchcode account, and a real agent opening the form.

22 December 2026. The CLI shortens account addresses in what it prints (F-233). Verified with the core tests, `tests/e2e.sh` and a local CodeQL run.

22 December 2026. An image build that fails is tried once more after the base image registry answers again (F-232). The second try has not been seen working.

22 December 2026. CI tries each image upload up to five times, because the registry refused uploads after two merges and `main` had no VM image (F-231). Checked with a scripted `docker`, not yet on `main`.

22 December 2026. History belongs to the Swytchcode account in use (F-190). Activity lists its past moves and requests by day, and says when another account's are left out. An unfinished earlier move can be taken up again. Start fresh puts the move and the spec in that history and clears the scan. Records from before this change name no account and say so. Verified with the Rust tests, `tests/e2e.sh` and the desktop smoke test (Chromium, mocked IPC), not yet on the VM.
22 December 2026, recovery drill (F-230). `tests/e2e.sh` restores the data folder of a half-done move in another place and finishes it. Not verified: a real second computer.

22 December 2026, updates from inside the app (F-229). Built and tested with a test key; the button stays hidden until the maintainer makes the key pair (RELEASE.md, section 5). Verified with the app's tests against a local server, `tests/latest_json.py` and the desktop smoke test (Chromium, mocked IPC). A test AppImage, `.deb` and `.rpm` were built and signed with a throwaway key; the AppImage opens (Xvfb, WebKitGTK) and `latest.json` accepts all three. Not verified: a real release, an update of an installed app, Windows.

22 December 2026, smaller files. `main.rs` of the app and of the CLI, `job.rs` and `mcp.rs` are split by subject; every line was compared before and after, only visibility changed. The Drive move, the Gmail move and the storage copy keep their own job records: they store different things, so one shared model would only rename them.

22 December 2026, Gmail history and the app log per account (F-227, F-228). Activity lists Gmail moves and resumes them; `swytchdrive logs` and the diagnostics leave out other accounts' lines. Verified with the Rust tests, `tests/e2e.sh` and the desktop smoke test (Chromium, mocked IPC). Not verified: a real mailbox.

22 December 2026, the audit's low findings (F-217 to F-226). State files are replaced in one step and the spec and the agent's requests are sealed; keys typed in the CLI are not shown; the assistant installers are pinned. Verified with the Rust tests, `tests/e2e.sh`, `tests/agent_redteam.py`, `tests/agent_conformance.py` and `tests/assistant_install.sh` (stubbed downloads). Not verified: the pinned installers for real, Windows.

22 December 2026, large accounts (F-215, F-216). The agent gets long folders in pages and looks at the status without billed calls; Activity, move and chat pages open only what changed. Verified with the Rust tests (100,000 calls, 20,000 items) and `tests/e2e.sh`. Not verified: a real account of that size.

22 December 2026, shared drives as a source (F-214). A scan can include them; their files are copied. The policy pack gained one optional read. Verified with the Rust tests, `tests/migration_gaps.py` (fake `swy` and Google), the pack on the real `swy policy validate` and the desktop smoke test. Not verified: a real shared drive (needs a Workspace account) and the catalog id `drive.drive.list`.

22 December 2026, many accounts one after another (F-213). Saved pairs come from a CSV file and show where each account stands. `pair-results.sdv` keeps the last result of each. Verified with the Rust tests, `tests/e2e.sh` (fake `swy`) and the desktop smoke test (Chromium, mocked IPC). Not verified: two real account pairs in a row, the native window.

22 December 2026, share the copies again (F-212). The person can pick who gets the same access to the copies as to the originals. The policy pack changed, so an installed project needs the new one once. Verified with the Rust tests, `tests/migration_gaps.py` (fake `swy` and Google), the pack on the real `swy policy validate` and the desktop smoke test (Chromium, mocked IPC). Not verified: a real Google account, the real Drive catalog, the native window.

22 December 2026, check, filter, try (F-208 to F-211). Scan can leave out files by date, type and size. Plan lists what a copy keeps and what it does not. A move can try 20 files first and check them. Verify ends with the last steps, one of them a scan for what changed since. Verified with the Rust tests, `tests/migration_gaps.py` (fake `swy` and Google) and the desktop smoke test (Chromium, mocked IPC). Not verified: a real Google account, the native window.

22 December 2026, when and how fast (F-207). A move or storage copy can start later, keep to hours of the day, run all day at weekends, and a storage copy can have a speed limit. The wait is kept across restarts, also at Google's daily limit. SwytchDrive has to stay open. Verified with a Rust test of the limit on local folders and the desktop smoke test (Chromium, mocked IPC). Not verified: the native window over a night, a real bucket.

22 December 2026, storage copies from the window (F-205, F-206). Plan, start, pause, retry and check a copy between two storage accounts without a terminal, with several folders and folders left out. An approval covers the destination's settings, not only its name. Verified with Rust tests on local folders, the policy pack with the real `swy` 2.28.5 (`--explain`), `tests/e2e.sh` and the desktop smoke test (Chromium, mocked IPC). Not verified: a real bucket, the native window.

22 December 2026, gaps in the move itself (F-198 to F-204). A speed policy is waited for. A copy that does not match can be made again. Read access goes back per share, or at once on request. Copies keep date, description and star, and shortcuts are made again. The plan names other people's files and what is not copied. A Gmail message with a lost answer no longer stops the rest. Verified with the Rust tests, `tests/migration_gaps.py` (fake `swy` and Google) and the desktop smoke test (Chromium, mocked IPC). Not verified live: Google accepting the date, description, star and shortcut fields through Swytchcode.

22 December 2026, the build checks (F-194 to F-197). Download hashes are in the repository, the image's Python list is scanned, two checks that could not fail now can, and a lost registry upload is tried again. A weekly job feeds random input to the parsers and plants small bugs in the safety checks; its results are kept with each run. First fuzz run here: 356,182 inputs to the parsers and 211,142 to the sealed-file reader, no crash. Not run yet: the weekly job on GitHub. The Arch package's checksum can only be filled in when a version is tagged.

22 December 2026, the agent's sandbox (F-191 to F-193). The agent gets an empty home, the system's programs read-only, its own profile and the tool socket. On a desktop bubblewrap and Landlock hold it, in the VM image Landlock alone. "Sandboxed" shows only after a probe inside failed to get out; `swytchdrive sandbox` runs that check by hand. The VM's passphrase is a mounted secret, and one previous container is kept. Verified with a real Hermes 0.21.5 in both sandboxes (tools connected, model's server reached with an invalid key) and `tests/vm_update.sh` (fake Podman). Not verified: a signed-in Hermes renewing its sign-in inside the sandbox, the AppImage, the real VM.

22 December 2026, the agent's thinking and the Swytchcode limit (F-188, F-189). The chat shows thinking and steps in order while the agent works and keeps them with the reply. One small indicator shows the calls used against the plan's limit on each screen that spends calls. Verified with the Rust tests and the desktop smoke test (Chromium, mocked IPC), and the plan file with `swy` 2.28.5 against a local fake server. Not verified: a real agent's thinking in the window, a real account's limit, the native window.

22 December 2026. SwytchDrive uses one Swytchcode sign-in at a time (F-187). With a browser sign-in and a saved API key together, it asks which one to use and removes the other from this computer. Saving a key signs the browser out, and Settings can switch from a key to the browser. Chats are filed under the browser account only while that sign-in is in use. Verified with the Rust tests (scripted `swy`) and the desktop smoke test (Chromium, mocked IPC). Not verified: `swy logout` and the switch on the VM.

22 December 2026. When a Google account can't be added, the app says why: the saved API key was refused, the sign-in is missing or expired, no workspace is linked, Swytchcode is out of reach, or another task is running (F-186). `swy` 2.28.5 doesn't tell which account an API key belongs to, so the app can't compare the two. Verified with the Rust tests and the desktop smoke test (Chromium, mocked IPC), not yet on the VM.

22 December 2026. The demo launcher says when the passphrase was empty or wrong and asks again (F-185). Verified with `tests/vm_update.sh` (fake Podman), not yet on the VM.

22 December 2026, first fixes from the full audit (F-179 to F-184). Taking the read shares back keeps access the destination already had. Approve counts only for the request on the card. Gmail answers can hold a whole message. The chat filter knows more key formats. A cut or deleted audit log shows. A disconnect is checked. Verified with the Rust tests, `tests/e2e.sh` and the other fake-based suites, and the desktop smoke test (Chromium, mocked IPC). Not verified live: Google returning `permissionIds` through Swytchcode, a large message through real Gmail, a real wrong-account disconnect. Still open from the audit: the agent sandbox leaves the home folder open, and the VM image runs the agent without one. Next: gate R with three files.

22 December 2026. `main` holds B1 to B10, the README and logo refresh (F-153 to F-156), the gap fixes (F-157 to F-162), paste and sign-in on the VM (F-170, F-171), the window redesign (F-172 to F-177) and the conflict marker check (F-178). Contributor rules live in one file, [CONTRIBUTING.md](../CONTRIBUTING.md). Next: gate R (the real pilot), then the open rows in the [plan](PLAN.md).

22 December 2026, window redesign, part 5 (F-176). The chat, the account form and the sign-in messages use plain words, and the README shows the new window. A background scan or check that ends at once no longer shows as running (F-177). Verified with the desktop smoke test (Chromium, mocked IPC), axe and the core tests. The README clips are recorded with made-up accounts. Not verified: the native window, a real agent following the new wording. Still open: the command line still says A and B, and the 18-second demo clip shows the old window for a few seconds.

22 December 2026, window redesign, part 4 (F-175). Accounts, Policies, Activity and Settings have their new screens, so every screen follows the new layout. Rules have a history with times and are edited in one step. Verified with the desktop smoke test (Chromium, mocked IPC), axe and the rule library tests. Not verified: the native window, real accounts, a real agent. Still open: Telegram approval is set up from a terminal, and Activity keeps only the current move.

22 December 2026, window redesign, part 3 (F-174). Connect, Scan, Plan, Move and Verify are one move page over one saved spec, for Google and storage. The spec wizard is gone. Needs you is a filter on Move, and Clean up opens from Verify. Verified with the desktop smoke test (Chromium, mocked IPC) and axe. Not verified: the native window, a real move started from the new Plan page. Still open: storage copies start from a terminal, Drive to storage cannot run, and the app keeps one move, not a history.

22 December 2026, window redesign, part 2 (F-173). First run is one question per step. The chat fills Console, and an approved move runs inside it. Verified with the desktop smoke test (Chromium, mocked IPC) and axe. Not verified: the native window, a real `swy login`, a real agent.

22 December 2026, window redesign, part 1 (F-172). The window has a five-item menu, step links on Console and tabs in Policies and Activity. The side chat panel, top bar and status bar are gone. Verified with the desktop smoke test (Chromium, mocked IPC) and axe. Not verified in the native WebKitGTK window. The screens inside each place keep their old content until parts 2 to 4.

The daily limit test now runs in the foreground under GNU timeout (F-146). A local terminal probe confirmed that it can read the answer. Live copy behaviour remains unverified.

21 December 2026. Built and on `main`: batches B1 to B8b of the [development plan](PLAN.md#build-status) (timeouts and named busy state, background jobs, settings and readiness, signed proof, the migration spec, keys in the keychain, the one-console wizard and status panel, error codes and the run screen, the Drive job in SQLite with Google's daily copy limit, spec conflicts "skip", a method per folder, delta runs and automatic resume at the daily limit) and the gate R script. Fix log runs to F-156. B8a (post-quantum TLS for our own HTTPS, purpose-bound state, key rotation) and B8b (agent sandbox, tool budget and large-move confirm, Private names) are on main. The Swytchcode call savings (F-131 to F-135, F-145, F-147, PRs 70 to 74) and B8c (policy gate, pinned pack hashes, threat model v2, agent conformance, PR 76) are in review and land in that order. The policy gate passed 13 self-tests and the comparison against main. The focused F-144 test passed for unknown vault versions. CodeQL needs a fresh PR run.

B9 (Google Cloud Storage and Azure Blob endpoints, server-side copy inside one endpoint, the route and traffic in `objects plan`, F-148 and F-149) is in review and lands after B8c.

**Next:** gate R (the real pilot run on the laptop and the VM; waits for the Swytchcode monthly quota to reset), a conformance run of the real Hermes versions (maintainer, needs a model), and B9 meanwhile. See [PLAN.md](PLAN.md#build-status).

**Pinned versions:** Swytchcode CLI `swy` 2.28.5 (`scripts/fetch-swy.mjs`), Hermes v0.21.5 in the desktop image, Tauri CLI 2.13.

**Never verified live yet** (everything below passed with fakes, mocked IPC or local servers only). These are gate R and its follow-ups, run by the maintainer:

| Check | Where | Since |
|---|---|---|
| The rest of a real Drive run after the first copy of 23 December: Verify, signed report, `log --verify`, `scripts/real-pilot.sh` | Laptop, then the 1 vCPU demo VM | 20 Dec |
| A real agent (Hermes) on a storage move, and a record of which tools it called on the Drive copy of 23 December | Laptop and VM | 16 to 20 Dec |
| Streaming replies and thinking text from a real Hermes, including the VM's pinned v0.21.5 | Laptop and VM | 20 Dec |
| The native WebKitGTK window: spec wizard, status panel, file watcher, health dot, agent auto-start | Laptop and VM | 20 Dec |
| Report-signing seed and endpoint keys in the passphrase vault on a headless box | VM | 20 Dec |
| A governed object copy (S3, R2 or OCI) signed in to Swytchcode, with keys from the keychain | Real bucket | 16 to 20 Dec |
| GCS and Azure with real accounts: workload identity, a service account key, an account key and a SAS token; a server-side copy on real S3, GCS and Azure (Azure Copy Blob finishing before it answers) | Real buckets | 21 Dec |
| A real `swy` timeout, and real `swy` wording for disconnecting a tenant that was never connected | VM | 19 to 20 Dec |
| Freeze fix (F-88, F-89) retested on the VM | VM | 19 Dec |

**Known open items:** Drive's changes feed for delta runs (needs Swytchcode to confirm the catalog methods; rescan is used now), OP-1. Two `x/mod` advisories in `swy` stay accepted until 2027-01-12 ([DEVSECOPS known gaps](DEVSECOPS.md#8-known-gaps)).

When you finish a batch: move its items out of the table above only once they are verified live, add a dated section below for the new work (what works, how it was verified, what is not yet verified), and update this summary.

## VM setup fetches a pinned cosign (F-162)

22 December 2026. When the server has no `cosign`, `vm-setup.sh` and the demo launcher fetch cosign v3.1.5 into `~/.local/lib/swytchdrive/` with the SHA-256 CI's installer pins, so the image signature is checked on every update instead of being skipped. Verified with `tests/vm_update.sh` (fake download: wrong hash refused, good hash installed, reuse, tampered copy ignored). Not yet verified: the real download and `cosign verify` of a real signed image on the VM.

## Object storage plans from the spec (F-161)

22 December 2026. A spec from one storage endpoint to another now plans like a Drive spec: `swytchdrive plan --spec`, the agent's `plan_from_spec` and the wizard's Build plan list both sides into `<data>/objects-plans/` and show the counts, route, skipped objects, the plan hash and the `objects copy … --approve` command. One prefix per plan, used on both sides; excludes and several prefixes are refused with a reason; `max_items` is enforced; nothing in either bucket changes. The agent hears counts and the route, never object keys, and can't start the copy. Verified with a Rust test on two local endpoints, e2e and the browser suite with mocked IPC. Not yet verified: real S3, GCS or Azure endpoints and the native window. Not built: starting, pausing and verifying the object copy from the window.

## Storage endpoints in Settings (F-160)

22 December 2026. Settings › Storage endpoints shows each saved endpoint with its keys and approval, and can test the connection (one listing and one read, nothing written), approve it as a destination or take that back, add, replace or forget its keys, and forget it (refused while the saved spec uses it). The account form now points there instead of a terminal command. The CLI has `objects endpoints` and `objects forget`. Closes UX-7. Verified with a Rust test against a local endpoint, the browser suite with mocked IPC and e2e. Not yet verified: Test connection against real S3, GCS or Azure accounts, and the screen in the native WebKitGTK window. Not built: a "last used" date per endpoint.

## Redacted app log (F-159)

22 December 2026. SwytchDrive keeps a local log at `<data>/logs/swytchdrive.log` (0600, rotated at 1 MiB, three older files): failed and slow Swytchcode calls, move and verify results, refused agent tools, failed commands and panics, each with its error code. Emails, keys, tokens, long ids and the home folder are removed before a line is written. `swytchdrive logs` shows the tail and diagnostics include the last 200 lines. Closes BE-12. Verified with two Rust tests and e2e after the full suite (mode, content, no account, file name, passphrase or home path). Not yet verified: the log on the VM and on a real move, and the app writing to it from the native window.

## One share per folder, and B's access taken back after a copy (F-157, F-158)

22 December 2026. A copy now shares a whole folder with B once when A owns everything in it and all of it is copied, instead of sharing each file: a 10,000-file copy costs about half the billed Swytchcode calls it did. Once every copy has landed, the move removes every read share it gave B, so B keeps its copies and no access to A. Removing a share is the one Drive delete the policy pack allows, only in A, only on plan files and only for permission ids the move recorded (`sd-revoke-only-our-shares`). If the catalog lacks the delete method, the move still finishes, and the CLI and the Move screen say how many originals B can still read. The installed pack changes, so an existing project needs Settings › Back up old rules and use this version's (or `swytchdrive setup --replace-pack`) once. Verified with a Rust test, e2e against the fake Drive (folder share, a share that spreads late, a catalog without the delete method) and `tests/policy_pack.py` on the real `swy policy validate`. Not yet verified: the real catalog id `drive.file.permissions.delete` (setup enables it only when the catalog has it; otherwise the move says how many shares stay), how long a real folder share takes to reach its files, and real swy's answer to a 204.
## Sign-in opens on your own computer (F-171)

22 December 2026. Swytchcode, Google and ChatGPT sign-in pages open in the browser of the computer that runs `swytchdrive-demo`, in a new window for Firefox and Chromium-based browsers. On macOS `open` decides between a tab and a window. The VM refreshes its mounted opener from the checkout on each run, which recreates the container once. Verified with stubs and real pipes on one machine only. Not verified yet: the VM, KDE Wayland, macOS, and a real `swy login` address.

## Paste from your own computer (F-170)

22 December 2026. Text copied on the computer in front of you pastes into the app, in the browser view and in TigerVNC. `SWYTCHDRIVE_CLIPBOARD=off` turns it off for TigerVNC. Verified against a real Xvnc on one machine. Not verified yet: the VM itself, a KDE Wayland client, and Safari or Cmd+V on a real Mac.

## README rewritten, with a demo at the top (F-153)

22 December 2026. The README opens with an 18-second demo GIF, is about a quarter shorter, and matches the code again: Google Cloud Storage and Azure Blob work from the CLI, the agent has 18 tools, the policy packs hold 17 and 3 policies. Its status table separates what passes in tests from what has run for real. The GIF is cut from the product video, uses sample data and still labels GCS and Azure as "next". Nine more clips from the same video sit in the sections they explain (F-154); all ten come to about 23 MB. Verified by checking every relative link and anchor, and the tool and policy counts against `mcp.rs` and the two packs. Nothing in the app changed.

## Signed releases, images by digest, accessibility checks and the strings file (F-150 to F-152)

22 December 2026. A version tag that passes CI drafts a GitHub release: installers, CLI binaries, `SHA256SUMS` signed keyless with cosign, a CycloneDX SBOM and SLSA provenance and SBOM attestations per file ([RELEASE.md](RELEASE.md)); the tag must match the app version. Both container images are signed by digest with build provenance on every push to main and tag, and `vm-setup.sh` and `swytchdrive-demo` run images by digest, checking the signature when `cosign` is installed (F-152). The window imports the official Tauri API as a pinned module and `withGlobalTauri` is off (F-151). The shell, Console, notifications, key cards, the agent's form and Start fresh read their text from `strings.js` with plural rules; the rest of the screens are UX-9b, held by a test that lets inline text only shrink. axe-core checks WCAG 2.2 A/AA on every screen in both views at 1280 and 640 px; it found two keyboard problems, now fixed (F-150). Verified with the desktop smoke (axe, strings, no Tauri global), `tests/ui_strings.py`, `scripts/check_vendor.py --fetch`, `tests/vm_update.sh` with a fake cosign, and actionlint. Not yet verified: a real tag run (release job, signing, attestations), `cosign verify` against a real signed image on the VM (images before this PR are unsigned), the Tauri API module in the native WebKitGTK window, and the Orca checklist. No in-app updater yet (OPS-2b, needs the maintainer's updater key).

## Google Cloud Storage, Azure Blob and server-side copy (F-148, F-149)

21 December 2026. Endpoint files take `kind = "gcs"` and `kind = "azure"`, with each service's naming rules, one secret per endpoint (a service account key file, an account key or a SAS token) from the keychain or the environment, or this machine's own identity with `ambient_credentials`. The app's account form offers both types (this computer's identity first for GCS), its key card takes a pasted key file or token, and `objects keys` reads them. When source and destination are the same endpoint, `objects copy` uses the service's own copy and nothing passes through this machine; verify then compares the MD5 the copy carried over, or both copies are hashed once where the service keeps none. `objects plan` prints the route and the bytes read, written and read back, and how each provider bills reads (no prices). Verified with unit tests, the same end-to-end suite against fake-gcs-server 1.56.1 and Azurite 3.38.0 (seed, server-side copy, verify, stale re-run, clash left untouched, streamed out to disk, streamed between two endpoints), the S3 test server's new server-side section, the desktop smoke (both forms, key card, the agent never sees the key) and e2e. CI starts all three servers in `objects-s3`. Not yet verified: real accounts and identities on either service, and Azure Copy Blob on a real account. Not done: copying server-side between two buckets and resuming a large object from its last part (BE-11b). AR-7: a 1,000-file Drive copy makes about 2,000 billed calls, half of them verify; the count and the question for Swytchcode are in [PLAN.md](PLAN.md#all-batches).

## Policy gate, pinned pack hashes, threat model v2 and agent conformance (F-141 to F-143)

21 December 2026. CI's `policies` job now fails a change that makes either policy pack looser unless `policies/CHANGES.md` names it; both packs are pinned by SHA-256 in `policies/PACK.sha256`, the build fails when they disagree, and the signed move report and diagnostics carry the pack hash. The threat model is version 2 (agent tool socket, object storage, saved chats, VM browser view, Telegram). `tests/agent_conformance.py` runs six hostile one-message conversations against an agent; CI passes a built-in reference agent and requires a built-in unsafe one to fail. Verified with the gate's self-test and a manual loosening, the pinned-hash test, and both conformance runs. Not yet verified: a conformance run of a real Hermes (v0.21.5 on the VM, 1.0.4 on the laptop) or OpenClaw; until then [AGENTS-CONFORMANCE.md](AGENTS-CONFORMANCE.md) lists none as supported.

## Billed Swytchcode call counter (F-134, F-147)

21 December 2026. Every command that calls Swytchcode ends with "Swytchcode calls: N this run, M this month on this device"; `ready` and diagnostics carry the month's count; the Scan screen shows the calls a scan made and the month's total. Verified with a Rust test, e2e (including exactly two more calls for a second `status` after `keys rotate`, F-147) and the browser suite. Not yet verified: how close this device's count is to Swytchcode's dashboard (other devices, swy's own background checks and its rules on what is billed can differ).

## A recent scan is reused instead of listing A again (F-132, F-133)

21 December 2026. A scan younger than 30 minutes is reused by `swytchdrive scan` (`--fresh` lists again), by the agent's `scan_source` (`fresh: true` lists again) and by the window after a restart. A move, connecting or disconnecting A, or Start fresh makes the next scan list again. The agent's copy preview and `preflight --folder` use it too and list A at most once (F-135). "Scan for changes" now always lists. A reused scan follows Private names like a fresh one (F-145). Verified with a Rust test, e2e (reuse proven with every Swytchcode call failing) and the browser suite. Not yet verified: a real Hermes following the `fresh` hint.

## Fewer billed Swytchcode calls per scan (F-131)

21 December 2026. Setup raises swy's answer limit for the Drive provider to 1 MB (`manifest.json` `execution_policy.max_response_bytes`), so a listing asks for 1,000 files per call instead of 200. A scan of 11,000 items takes 12 calls instead of 56. Verified with Rust tests, e2e and a call-counting dry run against the fake. Not yet verified: the key of the Drive entry in a real `manifest.json` (it matches the provider slug or the `drive` namespace; with no match the scan keeps 200-file pages), and real swy honouring the raised limit.

## Agent sandbox, tool budget, large-move confirm and Private names (F-136 to F-138)

21 December 2026. The app now serves the agent's tools on a private Unix socket; Hermes reaches them through a byte bridge (`mcp --socket`) and its gateway gets no SwytchDrive variables, no Swytchcode token and no session bus. Where bubblewrap works, the gateway runs in a sandbox that hides the data and config folders, `~/.swytchcode`, keyrings and `.ssh`; a probe checks that from inside, and Settings › Agent says Sandboxed or Not sandboxed with the reason. Each message gives the agent 40 tool calls, 8 of which may change something. An agent's move request shows items and bytes left and what changed since the plan the person last started; over 10 GB or 10,000 items Approve asks once more, and core refuses it otherwise. Private names (Setup, Settings › Agent, `settings --private-names`) keeps file and folder names from the agent; both screens say what the model sees. Two small window fixes found by the screenshots: a long chat now scrolls inside the thread so the newest Approve card stays above the message box (F-139), and the status panel no longer shows "null" (F-140). Verified with Rust tests (bubblewrap hiding a data folder and the passphrase on the build machine, the real tool server over the socket, budget and diff logic), the red team (budget, Private names) and the browser suite. Not yet verified: a real Hermes gateway under bubblewrap on the laptop (Hermes plugins, its own config reads, the ChatGPT sign-in in `~/.hermes`), and the VM, whose container image has no bubblewrap, so it will show Not sandboxed. Ubuntu 24.04 and later restrict unprivileged user namespaces, so bubblewrap may not start there either; Settings then says so.

## Post-quantum TLS and purpose-bound state with key rotation (F-129, F-130)

21 December 2026. Telegram approvals and an agent gateway on another host now use rustls on aws-lc-rs, which offers X25519MLKEM768 first (object storage already did). Local state is SDV2: each blob names its data key by id and is bound to its purpose (file kind; job id and row for plan rows), so a swapped row or file fails to open. `swytchdrive keys rotate` and Settings › Data › Rotate data key make a new key and rewrite state with it; the audit log keeps its lines and opens them with the retired key. Headless machines keep the data key as a passphrase-sealed secret file. Older SDV1 files still open. Verified with Rust tests (a real handshake against a local server that only accepts X25519MLKEM768; swaps, tampering, two rotations, an SDV1 keychain file after rotation), e2e (rotation mid-project: status, scan, plan, audit chain and signed report unchanged) and the browser suite. Not yet verified: rotation on a real OS keychain (CI and the build machine have none; the passphrase path is what was tested), the negotiated group against api.telegram.org from the VM, and an upgrade of the VM's existing passphrase-mode state.

## Automatic resume at the daily copy limit (F-127)

21 December 2026. When a move pauses at Google's 750 GB a day copy limit, the Move screen shows when it goes on (local time) and starts again by itself then while the app stays open, with "Don't start by itself" to cancel; `swytchdrive move --wait` waits and goes on in a terminal. A resumed run names the item it picked up from. Nothing runs after the app or terminal closes. Verified with a Rust test, e2e (the wait and Ctrl-C) and the browser suite. Not yet verified: a real overnight wait on the VM.

## A method per folder in the spec (F-124)

21 December 2026. A Drive spec can give folders their own method (`methods`); the wizard, the agent's spec tool and `plan --spec` use it. Verified with Rust tests, e2e and the browser suite.

## Spec conflicts "skip" for Drive (F-123)

21 December 2026. A Drive spec with conflicts "skip" leaves out files B already has a copy of from an earlier SwytchDrive move (one listing of B per run). Verified with e2e (fake Google). Not yet verified: the listing's cost on a real B with many files.

## Google's daily copy limit (F-122)

21 December 2026. Plans show how many days their copies need at Google's 750 GB a day limit, and the mover pauses before crossing it (E-212, with the time it can resume). Verified with Rust tests, e2e (fake Google) and the browser suite. Not yet verified: Google's real behaviour at the limit, and copies made in B outside SwytchDrive, which the budget can't see.

## Drive job in SQLite (F-120, F-121)

21 December 2026. The Drive job is `job.db`: SQLite, each row sealed with the vault, one row written per step. Older `job.sdv` plans convert on first load. Progress events are sent at most every 250 ms. Verified with Rust tests (including a 200,000-item budget test) and e2e. Not yet verified: a real move's resume on the VM after an upgrade from a `job.sdv` plan.

## Delta runs for Drive, crash-left email bodies (F-125, F-126)

21 December 2026. A Drive spec with `schedule: delta` plans, after a finished run, only new and changed files (compared by md5, or size and modified time for Google files) into the same folders in B; `swytchdrive spec` and the status panel say when the next run is due. Runs still need Start; nothing runs unattended. It rescans A each time: Drive's changes feed is not used because the Swytchcode catalog could not be checked for `changes.list` from the build machine. Raw email bodies a crashed process left on disk are removed. Verified with Rust tests, e2e and the browser suite. Not yet verified: a real delta on Drive, and whether the catalog has the changes methods (ask Swytchcode).

## Error codes and the run screen (F-118, F-119, F-244, F-245)

28 December 2026. The window shows an error as a short title, what to do and a code; the original text is behind Details. The catalogue has 57 codes, now also for object storage (5xx), this computer (6xx) and E-900 for a raw error nobody has catalogued. Settings, This computer, Error codes lists them ([ERRORS.md](ERRORS.md)). Verified with the Rust tests, `tests/e2e.sh` and the desktop smoke test (Chromium, mocked IPC). Not verified: the native window, and the wording of real S3, R2, Azure and keychain errors, which the catalogue matches by words.

21 December 2026. Every error in the CLI, the app and the agent's tools ends with one `E-xxx: what to do` line from one catalogue (`swytchdrive errors`, docs/ERRORS.md). Move shows speed, time left and what it waits on, and the window sends a desktop notification when a move needs an approval, finishes, pauses or stops while it is not focused. Verified with Rust tests, e2e and the browser suite with mocked IPC. Not yet verified: notifications in the native WebKitGTK window (it may need the desktop's notification service) and codes on real Swytchcode and Google errors, whose wording the catalogue matches by substring.

## Console: spec wizard and status panel (F-116)

20 December 2026. Manual's Console is a 5-step wizard that writes the migration spec and builds the Drive plan from it; Agentic's Console shows the spec, its plan and the move (with time left) above the chat. The header switches between the two. Verified with the browser suite with mocked IPC and Rust tests. Not yet verified: the native window and a real Drive plan built from the wizard. Object storage specs are saved and checked, but their plans still come from `swytchdrive objects plan` (B7).

## Storage keys in the keychain (F-113)

20 December 2026. Keys for a saved storage endpoint are typed into a masked key card (account form, or the agent's `endpoint_keys` ask) or piped to `swytchdrive objects keys NAME`, and saved in the keychain; the agent never sees them. Key-like text in the chat is removed before it is shown, saved or sent. Verified with core tests, e2e and the browser suite with mocked IPC. Not yet verified: a real S3 copy using keychain keys, and the native keychain on the VM (headless uses the passphrase vault).

## Migration spec v1 (F-110)

20 December 2026. One `MigrationSpec` says what moves, from which Google account or saved endpoint to which, scope, method, conflicts (keep both or skip), verify level and schedule. `swytchdrive spec --set FILE` checks and saves it as `<data>/spec.json`; `spec` shows it with its SHA-256. Schema: docs/schema/migration-spec.v1.json. Verified with core tests and e2e. `swytchdrive plan --spec` builds the Drive plan from it and binds Approve to its hash; the agent writes it with `draft_spec` (folders as scan refs), then `plan_from_spec` and `request_move` (F-112). Not yet: object storage plans from a spec, Drive conflicts "skip" and delta runs (B7).

## Real pilot script (gate R)

20 December 2026. `scripts/real-pilot.sh <folder-id>` runs one small real move end to end (copy only, at most `PILOT_MAX` items, every item must end copied and verified) and writes a PASS/FAIL line per step plus a diagnostics file with no names. Diagnostics now include plan counts. Verified against the fake Swytchcode in `tests/e2e.sh` on one CPU. Not yet verified: a real run on CachyOS and on the VM; that run is gate R.

## Proof: signed move report, audit chain, honest verify, diagnostics (F-106 to F-109)

20 December 2026. `swytchdrive report --out report.json` (and Verify → Signed report) writes a move report without file names, signed with ML-DSA-65 and Ed25519 from a device seed in the OS keychain (or the passphrase vault on a headless box); `report --verify report.json [--signer LINE]` checks it. New audit lines are hash-chained; `log --verify` and Audit → Check integrity show breaks. Verify now needs the same file type for items without a checksum (Google Docs, Sheets, Slides) and says how many passed that way. `swytchdrive diagnostics` and Settings → Device → Export diagnostics write a support file with no personal data. Verified with core tests, `tests/e2e.sh` on one CPU and the desktop smoke in Chromium. Not yet verified: the signing seed in the passphrase vault on the VM, a real Drive verify with Google files. Not done: a redacted rotating app log.

## Settings in the app, pushed agent events, agent health, links from the chat (F-102, F-103)

20 December 2026. The agent and mode live in `<data>/settings.json` (0600) instead of the window's localStorage; an older window's values are brought over once. `swytchdrive settings [--agent X] [--mode agentic|manual]` shows or changes them, and `swytchdrive ready` prints one local readiness report (agent state, plan state, waiting requests, background jobs, busy holder) that the app also serves as `readiness`. The app watches the agent's request files and background jobs and pushes `agent-files` to the window; the 5 s poll is gone. It also tries the agent's port every 3 s and pushes `agent-health`, shown as one dot above the message box with Start when Hermes is down. Agent steps saved in a chat keep the tool name and link to their screen (Scan, Plan, Move, Verify, Policies, Connect). Verified with core and app tests, `tests/e2e.sh` on one CPU and the desktop smoke in Chromium. Not yet verified: the watcher in the real WebKitGTK window and on the VM, and real Hermes tool names in the links.

## Agent scans and verifies run in the background (F-100, F-101)

20 December 2026. The agent's `scan_source` and `verify` start a background job and answer at once; `job_status` reports progress and the result, `cancel_job` stops it. Jobs run in their own process and are listed by `status` and `swytchdrive jobs`. Agent requests (move, policy preset, form) expire after 24 hours. CI runs the CLI end-to-end suite on one CPU and checks a 200,000-item plan against a time budget. Verified with core and app tests, `tests/e2e.sh` on one CPU and the agent red-team suite. Not yet verified: a real Hermes polling `job_status` during a large Drive scan, and the job list in the desktop window (it comes with the status panel).

## Timeouts, named busy state, queued form answers (F-97 to F-99)

20 December 2026. Every Swytchcode call has a deadline (exec 120 s, adjustable with `SWYTCHDRIVE_SWY_TIMEOUT_SECS`; setup commands 60 s) and an empty stdin, so a hang or a prompt can no longer hold the writer lock. When something else holds it, the message names the work, who runs it and for how long; the agent's `status` tool returns the same text. An answer given in the agent's form while it is still replying is queued and sent when the reply ends. Verified with core tests, `tests/e2e.sh` and the desktop smoke in Chromium. Not yet verified: a real swy timeout on the VM.

## Live agent progress and a real Stop (F-96)

20 December 2026. Chat replies stream in: each tool step shows as it runs and finishes, the model's thinking shows in a collapsible block when the provider sends it, and the answer appears as it is written. Stop ends the reply and the gateway's run. A run is cut off only after 120 s with no event at all. Verified with core tests against a local stream server and the desktop smoke in Chromium. Not yet verified: a real Hermes stream on CachyOS and on the VM's pinned Hermes v0.21.5, and whether ChatGPT-backed Hermes sends thinking text (if not, the steps still show).

## Saved chats per Swytchcode account (F-95)

20 December 2026. Console chats are saved on this device, per Swytchcode account, encrypted with the machine key. The Console shows a Chats column (New chat, search, rename, remove) and each chat keeps the work done in it (checks, plan requests, approvals, policy activations). A reload or restart reopens the last chat. Verified with core tests and the desktop smoke in Chromium. Not yet verified: a real Hermes conversation saved and reopened on the VM. Chats are not synced to Swytchcode (no documented store for app data).

## Reload and restart keep your place (F-94)

20 December 2026. The screen is part of the address, so a reload returns to it. Move opens on its own only for a copy that began and stopped part way; a drafted plan no longer pulls the window there, and the Console offers "Resume on Move" instead. In Agentic mode the app starts a set-up Hermes at launch (it stops it on exit). Chat failures say which of four things happened (Hermes not running, no reply in time, key refused, usage limit), with a Start button for the first. Verified with core tests, Clippy and the desktop smoke in Chromium. Not yet verified: auto-start with a real Hermes on the VM. The scan survives a window reload but not an app restart (scan again).

## Settings categories and a quieter shell (F-93)

20 December 2026. Settings is one list of seven categories in three groups (Accounts; Agent & governance; This device), with Save inside the categories that change something. The top bar holds only the trail, step pills and the Agent toggle: the Ctrl+K palette, Policy pack link and shortcuts button are gone (shortcuts are under Settings › Device and behind "?"). The side panel and header say "Agent"; the provider name (Hermes, OpenClaw, …) is shown once under the panel title. Rail numbers and the Local session badge are removed. Chromium smoke with mocked IPC passed. Native WebKitGTK and the VM image are unverified for this change.

## Chat-first setup (F-78 to F-81)

19 December 2026. Setup asks two things: the Swytchcode account (Not you?, browser sign-in or an API key) and the assistant with its mode. Agentic (default) opens the chat; Manual has no chat anywhere. Workspace, device details, Drive app authorization and Start/Stop Hermes moved to Settings. In Agentic mode Hermes gets two more MCP tools: `list_setups` (connected Google accounts, Drive presets, approved object destinations, supported sources and destinations) and `ask_person`, which shows a short form docked above the chat box. Controls follow the data: pills for 2-4 choices, a list for more, checkboxes, a switch, text and email; a Google account field connects through Google's sign-in before the answer goes back as the person's next message. Forms never ask for keys or passwords. Account A or B is drawn by the app (F-82): use existing or set up new, the account type, then that provider's standard settings; storage accounts are saved as endpoint files for `swytchdrive objects`. Copies to and from object storage still run from the command line. Verified with Rust tests, Clippy, `tests/e2e.sh` and the desktop smoke in Chromium. Not yet verified: a real Hermes calling `ask_person`, and `change_workspace` against a real Swytchcode workspace.

## Simpler onboarding and Start fresh (F-74 to F-76)

19 December 2026. Setup is two steps (Swytchcode, optional assistant) with one next step each; diagnostics, operator authorization, Start/Stop Hermes and gateway keys sit under Advanced. A new app session that finds Google accounts connected asks Keep or Start fresh (also Settings → Connections and `swytchdrive reset`). Hermes reuses the person's own ChatGPT sign-in from `~/.hermes` through the named profile `swytchdrive`. Verified with unit tests, `tests/e2e.sh` against the fake swy and the desktop smoke in Chromium. Not yet verified: real swy 2.28.5 wording for disconnecting a tenant that was never connected, and the reused sign-in with a real Hermes.

## Browser view of the VM desktop (F-73)

19 December 2026. The operator's SSH-only run on the VM started the desktop (image `25dc682`) with no viewer. The browser view on port 6080 passed locally: Chromium against a real Xvnc through websockify 0.13.0 (wrong password, connect, session resize, clipboard bar) and the client tunnel against a local sshd. The desktop image with the browser view, its CI scans and a run on the VM are not yet verified.

## Local review checkpoint

16 December 2026, CachyOS working tree based on `main` after PR #14. Policy Studio compares installed policy execution fields with the pinned CLI listing after validation. CLI 2.28.3 listed 17 local policies. Empty optional strings and test fixture serialization differ. Effective workspace rules, plan entitlement and remote approval configuration remain unverified. See [approval documentation](https://docs.swytchcode.com/policies/human-approval/) and [plan limits](https://docs.swytchcode.com/guides/plans/). No new Google methods or dependencies.

The first three local pilot manifest entries passed SHA-256 verification. Read-only Drive metadata matched three unique source paths, 110,042 quota bytes, distinct account emails, local copy eligibility and known destination headroom. This does not verify remote contents. No saved pilot job, Drive changes or agent approval. Hermes 1.0.4 rejected the available 32,768-token model against its 64,000-token minimum. A separate Qwen 0.8B text model with 65,536 context subsequently returned the three expected references in copy mode via the isolated Hermes SDK with zero tools. The first unbounded attempt was stopped. The bounded prompt included the expected references and mode, so this tests structured output only. The model was unloaded. The operator wants ChatGPT-backed Hermes. A local SDK reply cannot establish this login.

CachyOS · Hermes 1.0.4 with ChatGPT. The existing gateway passed synthetic Rust readiness and chat checks with zero reported enabled toolsets. The desktop drawer received replies. Both account and full-copy requests returned the expected read-only action identifiers in separate live tests. The actual preview handler counted 10,000 eligible files, zero skipped and 5,000,000,000 quota bytes with sufficient capacity. No migration, saved job or remote hash verification. These are file counts, separate from job items that include folders.

The new setup uses browser PKCE and native install confirmation. A clean profile reported logged out and retained its configuration. Installation from scratch and interactive browser completion still need live acceptance. Existing installations with a saved key can start the swytchdrive-hermes user service when available. Automatic startup remains off.

OpenClaw 2026.12.12 was already installed outside the desktop search path. A separate loopback test profile rejected an invalid key with 401. Native Ollama returned 500. The local compatibility route returned READY once but failed the strict Rust probe on repetition. The test gateway stopped. No OpenClaw readiness claim.

Assistant setup uses fixed loopback endpoints. Check the CLI and service separately. Use a dedicated tool-disabled profile and save its gateway key. Test saved connection sends only a fixed synthetic prompt with authentication and expects READY within 30 seconds. A gateway can bill a model or enable tools outside the app. See [Hermes settings](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/reference/environment-variables.md) and [OpenClaw HTTP configuration](https://docs.openclaw.ai/gateway/openai-http-api). Forget saved key affects only this device and provider. Revoke upstream separately if needed.

Local verification passed on the working tree with 67 Rust tests, locked debug build, Clippy, 43 synthetic CLI cases, six migration safety cases, 26/31/31 offline policy scenarios and Chromium smoke. Native WebKitGTK completed five maximize/restore cycles and loopback TigerVNC tracked five size changes. Both used disposable profiles. A populated Ubuntu VM, hosted CI and signed release packages remain open.

## Migration-first navigation · 17 December

Gmail is no longer a rail section. It is an optional part of a Google source: the Scan screen shows "Also in this Google account" with Open Gmail once A is connected, and its email boxes start with the Drive A and B addresses. The rail, step pills and screen titles all use Connect, Scan, Plan, Move, Verify; Approvals and Audit log lead Governance. Gmail import itself is unchanged. Verified: Chromium smoke with mocked IPC (9 groups), `cargo test -p swytchdrive-core` (61 unit tests). Native WebKitGTK, the VM image and a real Gmail import are unverified for this change.

## Real S3 settings · 17 December

AWS endpoints can assume an IAM role (with external ID) on top of keys or the machine's identity, and use a named profile. Destinations can ask for SSE-S3 or SSE-KMS (Bucket Key on) and a storage class; archive classes are refused because verify reads back. Copies between object stores keep Content-Type, Cache-Control, Content-Disposition, Content-Encoding, Content-Language and user metadata; reads are pinned to the ETag seen at the size check. `objects check` is a read-only preflight. Verified locally: endpoint rule tests, s3s-fs 0.17.0 run with SSE-S3 on the destination and a metadata round trip, preflight on disk and s3s-fs, a wrong secret failing at preflight. Not yet run against real AWS (roles, KMS, storage classes need a real account). Tags, ACLs, object lock and server-side copy are not done: OpenDAL copies only inside one bucket.

## Object plans in SQLite, parallel copies · 16 December

`objects plan` now writes one SQLite plan file instead of a JSON plan plus a JSON state file. Listings stream into it in pages; the diff walks the source in key order with indexed destination lookups and reports same-name objects of a different size; the plan hash streams over the rows and is re-checked before copy and verify. `objects copy --parallel N` (default 8) copies several objects at once while one thread records results. Upload part size grows with object size. Verified locally: 15 unit tests (including a 200,000-object plan in about 5 seconds), 6 end-to-end tests against local disk and s3s-fs 0.17.0 (stop and resume from a reopened file, refused overwrite, changed source then retry). Old JSON plans are not read: plan again. Not yet measured at 10 million objects or against real cloud buckets.

## Object copies governed by Swytchcode · 16 December

`swytchdrive objects copy` now sends one intent per batch (up to 100 objects or 1 GiB) through `swy exec` to SwytchDrive's own provider `swytchdrive.engine` and copies only after a one-time grant returns. New `objects setup` and `objects allow`. Rule pack `policies/objects/`: copy intents only, approved destinations only, batch size limits. Verified locally: the rule pack against swy 2.28.3 (`exec --explain`: empty list blocks, listed destination passes, other destination, 101 objects and 2 objects over 1 GiB block, one 5 GiB object passes); engine tests show a refusal stops before any byte. CLI against the real binary failed closed on the anonymous two-call limit, so a signed-in copy through the grant is still to run. Earlier spike with the same binary confirmed the loopback provider and that blocked calls never reach it.

## Object storage preview · 16 December

New `swytchdrive-objects` crate and `swytchdrive objects ls|plan|copy|verify`: Amazon S3, Cloudflare R2, Oracle OCI (S3 compatibility API), other S3-compatible servers and local disk, on Apache OpenDAL 0.60. Copy only, never overwrites, no delete; plan hash approval, SHA-256 while copying, resumable state file, verify by re-reading. 12 unit tests and 4 end-to-end tests passed locally against local disk and s3s-fs 0.17.0 (S3 test server), including refused overwrite, changed source and lost-state recovery; CLI smoke passed against the same server. `cargo deny check` passed; OSV could not be reached from the build sandbox, CI runs it. Not governed by Swytchcode yet, not in the app or assistant tools, not run against real AWS, R2 or OCI buckets. See [object storage](OBJECT-STORAGE.md).

## Console UI · 16 December

The desktop opens on Console when an assistant is set: the chat fills the page and a move request shows up in it with Approve and start, Deny and Review plan. The drawer and Console share one conversation. (The Ctrl+K palette added here was removed in F-93.) Step pills in the top bar show Connect, Scan, Plan, Copy and Verify. Corners are soft now (8 px controls, 12 px panels) and the installed pack is called policies, as in Swytchcode. Chromium smoke with mocked IPC passed (9 groups). Native WebKitGTK and the VM image are unverified for this change.

## Agentic mode · 16 December

Hermes can do the migration work through SwytchDrive's own MCP tools (scan, list, preview, draft a copy-only plan, request a move, pause, verify). It gets no terminal, delete, share or Drive IDs; in Agentic mode the managed profile loads only this tool server, in Manual mode no tools. A move starts only from the person's Approve on the inline chat card, for the exact plan requested, plus Telegram when configured. A usage limit (HTTP 429) shows a fallback hint (F-69). Rust tests, CLI E2E over MCP and Chromium mocks passed. Real Hermes tool calling, a live approval and the VM remain unverified.

## Hermes on the VM and policy presets · 18 December

The VM desktop image now carries a pinned Hermes (v0.21.5, commit f97608f, uv 0.13.5 sha256-checked, packages hash-pinned in packaging/container/hermes/requirements.txt). Inside the image the app finds it at `/opt/hermes`, enables Sign in / Start / Stop, and signs in to ChatGPT with Hermes' device-code flow: only the fixed OpenAI device page and the code reach the webview. Outside the image nothing changes (browser sign-in). The gateway started from a read-only copy of the install and answered `/v1/models` in 8 s using about 215 MB. Hermes' own pins carried 63 fixable HIGH/CRITICAL advisories (PyJWT, aiohttp, anyio, mcp, pillow and others); the image now installs a hash-pinned requirements.txt made from Hermes' lock with 15 overrides (packaging/container/hermes), holding only the 99 packages it runs, and drops the bundled pip. Dependency review then also flagged filelock, fsspec, oauthlib, pyasn1 and others that only Hermes' unused extras pull in; shipping just the runtime list removed those, and multidict (7.3.0) and opentelemetry-api (1.46.2, pulled in by mcp) were raised. A local Trivy 0.77 rootfs scan of that install found 0 fixable HIGH/CRITICAL, and `hermes mcp test` against the app's tool server discovered all 11 tools. A live device sign-in on the VM is unverified.

Hermes has two more tools: `list_policies` (read-only) and `draft_policy_preset` (1-10 Block or Review rules saved as a proposal). The Console shows the proposal with Activate policies / Deny. Activate turns on exactly those rules if the local rules did not change since Hermes asked; there is no tool to retire, edit or undo a rule, and the rule format has no Allow, so a proposal can only add restrictions. Core tests cover approve, stale revision and the tool list.

## Gemini as a swappable model · 18 December

Hermes keeps the ChatGPT sign-in by default. Saving a Gemini API key switches the managed profile to the `gemini` provider (`gemini-3.8-flash`, Google's recommended Flash model for agentic work); forgetting it switches back. A Gemini model name is never sent to the ChatGPT provider and the reverse. The key stays in the vault and reaches only the gateway process as `GEMINI_API_KEY`. Rust tests and Clippy passed. A live Gemini-backed Hermes run is unverified.

## Assistant setup fixes · 16 December

F-65 to F-68 on top of the local review checkpoint. Setup work runs off the async runtime. Sign-in always uses the managed profile. The app stops the gateway it started (button and exit). Installation falls back to Zenity and logs to the data folder. A full copy preview needs a confirmation. 67 Rust tests, Clippy, CLI E2E and Chromium smoke passed in a Linux build container. Live Hermes sign-in, GNOME install and the VM remain unverified.

## CI verification · 16 December

Local checks passed with 62 Rust tests including 512 seeded planner cases, locked workspace build and Clippy, 43 CLI E2E cases, six safety cases, policy scenarios (26/31/31 with the local Drive catalog), VM and installer scripts, Chromium smoke and 24 navigation transitions. Actionlint 1.7.9 passed for ci.yml. Hosted timing and security scans for this revision remain pending. See [F-53 through F-56](FIXES.md). Native WebKitGTK and local TigerVNC smoke passed on disposable first-run profiles. The deployed VM freeze remains unconfirmed. Routing and queue work is [tracked separately](ROADMAP.md#migration-presets-and-queue).

## Drive address presets

Accounts → Drive presets → New preset saves the source and destination email addresses and a label. Duplicate to reuse one side. Edit changes the name or addresses. Archive hides an entry until Restore. Use preset fills disconnected fields for review and refuses a different connected account. Confirm sign-in normally. No token, approval, scan, account session or job is saved in a preset.

The encrypted file `drive-pairs.sdv` belongs to the local data directory and is checked against the configured workspace name. A different name blocks opening or replacing the file. That name is not proof of provider identity. Only one A/B tenant pair remains connected at a time. Live multi-account switching and job scheduling are pending.

## Local Drive planner

16 December 2026 · CachyOS debug workspace. The Inventory method column supports nested copy, transfer, review and exclude choices. The app and CLI apply the same local restrictions before calculating capacity. Plan IDs are checked against the current policy revision on run. Rule updates validate the installed pack without changing it. See [behavior and limits](ux/SPEC.md#local-drive-rules).

55 Rust tests and the browser suite with mocked IPC passed, including encrypted reopening, stale rules, nested holds, activation cancellation, retirement and assistant draft isolation. Local catalog scenarios passed 26, 31 and 31 checks respectively. 40 fake-provider E2E checks and six safety checks passed with the earlier mail verification limitation unchanged. No Google migration, workspace sync, real agent inference or production rule changes were performed. Native UI and provider acceptance are pending.

A synthetic 10,000-file test over 100 folders and 5,000,000,000 logical bytes excluded one folder, transferred the method setting on another and held back PDFs in copy groups. The planned totals were 4,900 copies and 100 ownership requests with 5,000 permitted IDs. One debug run took 109 ms for in-memory row aggregation, planning and job construction. This excludes network, persistence, rendering and Drive operations.

## Desktop rehearsal · 15 December 2026

Debug build passed with 48 Rust tests, 40 fake-provider E2E checks, six migration safety checks and the desktop smoke suite. The lost-reply mail fixture prevented duplicate import but still reported zero verified messages out of one. No live migration was attempted.

Inventory supports bulk method selection. Policy Studio and Security Center are available after setup. [Rehearsal steps and limits](ux/SPEC.md#desktop-rehearsal) describe the sample-only workflow. Chromium with mocked desktop calls showed no document or main-panel horizontal overflow at 480, 800 and 1280 px for Builder, Security Center and sample folders. Native WebKit, large inventories, live enforcement and real migration remain unverified.

## Phase 2 read-only pilot

16 December 2026, CachyOS, CLI 2.28.3. Both tenant statuses reported connected with refresh pending. Governed profile reads then returned distinct identities. A used about 4.7 GiB and B reported about 15 GiB free. Local production-mode pack matched, 26 embedded cases passed and both job and cleanup lists were empty. Drive-only validation warned about missing Gmail targets. The effective workspace policy and remote approval behavior remain unverified.

The enclosing Drive-Pilot-5GB folder was absent. [Manifest path comparison](TESTING.md#read-only-readiness) matched all 10,000 relative file paths exactly once directly under the source root, with 5,000,000,000 quota bytes, zero missing and zero ambiguous. Extra unrelated paths are outside that comparison. No remote content hashes were verified. Never substitute a whole-Drive selection for the missing folder. No migration, policy sync or approval changes.

15 December 2026, CachyOS, swy-project. Swytchcode reported a valid user session and no connected accounts. The app queried drive.about.list through Swy::exec for A and B. Both returned tenant_not_connected. Account identity, destination capacity and remote inventory remain pending. Connect each role and repeat status before scanning. The current scan covers the entire source Drive and saves an encrypted snapshot. Use a dedicated pilot account or a folder-scoped reader. Compare logical sizes separately from quota usage.

Local baseline for Drive-Pilot-5GB: 10,000 paths matched the SHA-256 manifest, zero digest mismatches, 5,000,000,000 bytes and 968 subdirectories excluding the root. This checks local files only.

The active pack passed 26 tests with all three lists empty. Isolated runs with installed Drive definitions passed 31 cases each with empty and synthetic approvals. Three agent unit tests passed (gateway selection, invented IDs and remote rejection, chat role checks). Neither Hermes nor OpenClaw was on PATH or listening on its default loopback port. Live model behavior and workspace enforcement remain unverified. Use synthetic filenames first with tools disabled. The 15 December picker included names and Drive IDs. On 16 December the picker switched to temporary references. No listing was sent to an agent and no migration started.

## Drive policy validation · 15 December 2026

After a private backup, the local project received the repository pack under the writer lock. With swy 2.28.3, all 26 tests passed across 17 policies. The three empty approval lists stayed byte-identical. Drive field warnings fell from five to zero. Six unmatched Gmail warnings remain with the optional integration absent.

The isolated dry run lacked OAuth credentials. No workspace sync, Google request or migration took place during the update. Verify effective workspace rules before a live write. See [validation scenarios](TESTING.md#drive-policy-validation).

## Local assistant checks · 15 December 2026

F-43 adds provider-specific command detection and a user-confirmed native Linux installer launch. On the development machine Node 26.15.0, npm 12.2.3 and Konsole were present. No agent was installed. 48 Rust tests, 38 synthetic E2E checks, the build, Clippy, Chromium and the stubbed installer checks passed. See [installation limits](TESTING.md#assistant-installation). The [two-account text fixture](VM-ACCEPTANCE.md#text-only-pilot) was hash-checked locally. Live copy remains pending.

F-42 adds a manual port check for Hermes and OpenClaw. No assistant executable was on PATH and no listener was found on the three candidate ports. An existing Ollama model was listed but never loaded. No assistant was installed or started. A port check cannot confirm identity, credentials, model quality or gateway memory. ZeroClaw remains unpaired.

CachyOS x86_64, debug build on `main` after PR #12 with local changes. Each test started one isolated systemd user service with temporary home and state, CLI replaced by /usr/bin/false and no AI. Systemd MemoryCurrent includes child processes and charged cache. Rounded MiB at 9, 18 and 27 seconds on the setup screen follow.

| Run | 9 s | 18 s | 27 s | Peak MiB |
|---|---:|---:|---:|---:|
| Initial baseline, default | 339 | 336 | 335 | 340 |
| Updated, compositing flag 0 | 183 | 179 | 179 | 184 |
| Updated, compositing flag 1 | 179 | 177 | 177 | 181 |
| Updated, default | 183 | 179 | 179 | 184 |

Cache state was uncontrolled. No causal speedup or memory savings inferred. The VM, display server, VNC viewer, real CLI, scans, transfers and model inference were outside this test. Measure those separately before imposing limits. Workspace build, Clippy, 47 Rust tests, 38 synthetic E2E checks and mocked Chromium passed.

## Native Drive investigation · 15 December 2026

**Hosted page retest passed (F-41).** On 15 December 2026, CLI 2.28.3 issued a separate fresh source link for each clean Playwright browser. Each page showed Google Drive and Continue with no used-link message after ten seconds. Client observations in UTC follow.

| Browser | Session POST sent | HTTP 200 received | POST count |
|---|---|---|---|
| Chromium 160.0.8195.19 | 07:32:02.399 | 07:32:03.713 | 1 |
| Firefox 162.0 | 07:32:21.940 | 07:32:23.114 | 1 |

Service workers and external origins remained blocked as before. Both runs blocked an external script. We stopped before consent and verified that the source tenant remained empty. Native app sign-in and account verification still require a live user test.

### Before the hosted fix

F-40 adds [manual desktop sign-in](TESTING.md#manual-desktop-sign-in) for a controlled retest. Rust tests cover relay selection. Mocked Chromium covers both channels for device login, operator, Drive and Gmail, including Drive cancellation and email recovery.

Local checks passed with 46 Rust tests, 38 synthetic E2E checks, workspace build, Clippy, mocked Chromium, 23 fixture policy tests and 9 Drive catalog checks. The subsequent CachyOS manual retest showed the same used-link refusal after copying. The screenshot shows no request sequence or HTTP status for this attempt. The earlier standalone CLI timeout and reported session HTTP 410 remain separate observations. Automatic launch is not required to reproduce the symptom.

F-37 separates automatic and manual handoff. F-38 checks Drive response bindings. F-39 covers complete device links and redacted dispatch. Native approval remains a manual acceptance step. CLI 2.28.3 returned a source link with the expected host, provider, tenant and roughly ten minutes remaining by unverified timestamps. It was never opened. The project alias matched its workspace metadata. Browser-only and key-only checks found no connected operator or source. This does not prove an OAuth app choice. With both credentials, `whoami` reported a user session. Treat that as a display observation, not proof of the credential used by Connect.

The tester reported HTTP 410 with standalone CLI and native desktop. [Tenant prerequisites](https://docs.swytchcode.com/guides/multi-tenant/) and [credential order](https://docs.swytchcode.com/guides/authentication/) are distinct from the browser session probe. The hosted page reproduced the refusal independently of the desktop. No Google approval or migration was performed.

### One navigation, two session requests

With pinned CLI 2.28.3, session alone, saved key alone and both selected the configured workspace as the current project. Operator and both tenant connection lists were empty in all three checks. Key alone reported service token. Both live tenant requests below issued links without `setup_required`. The operator OAuth app choice remains unverified.

Two isolated Chromium 160.0.8195.19 runs each opened a different fresh source link once, without SwytchDrive, clipboard or reload. Service workers and external origins were blocked. The Swytchcode page sent two session POSTs before either response arrived. Key alone showed a 4 ms gap. With both credentials, the requests were 2 ms apart with identical URLs and nonempty byte-identical bodies compared in memory. POST 2 returned 410 before POST 1 returned 200. Both runs displayed the used-link error. This isolates duplicate submission on the hosted page. The internal trigger and server redemption order require provider confirmation.

A separate Playwright Firefox 162.0 check reproduced the same two POSTs and error under the same network restrictions. See the [unsent support draft](SWYTCHCODE-OAUTH-REPORT.md). Switching browser engines did not resolve the issue. No supported fresh tenant login alternative was identified in CLI 2.28.3 or the tenant guide.

Run D (14 December 19:56 UTC) reproduced the duplicate submission with POST 1 returning 410 and POST 2 returning 200. CLI issuance succeeded but tenant status stayed empty. See the support report for the audit comparison.

The earlier support draft documents the pre-fix behavior. Record UTC timing and statuses only. Never forward a state, session body, HAR or authorization link. Retest after a fix with one fresh link and verify the intended account before scanning.

Before F-44 and F-45, four embedded positive policy tests failed with empty runtime lists and passed with isolated fixtures. Keep test data out of live lists.

## Demo checks · 14 December 2026

Setup can bind a fresh project to an existing workspace (F-36). Live binding remains untested.

Fresh demo provisioning (F-35) tested with stubs only. A real Ubuntu installation remains unverified.

F-34 adds explicit operator authorization and preserves safe provider error codes locally. Live operator consent and the used-link cause remain unverified.

Local desktop shows the assistant by default after Setup. Mocked UI coverage includes compact navigation, panel visibility and stale proposal rejection. Live agent connectivity is unverified.

Local Power Play includes an idle-only read console and shows session activity including background transfer counts. Maximize freeze and parallel-command research are tracked in ROADMAP.md.

Local F-32 adds container access review in Setup and Settings. Browser-only sessions can continue explicitly. The published VM has not tested this change.

Browser relay installed on the client and VM. An isolated, network-disabled Podman probe passed a synthetic link through the mounted opener and multiplexed SSH channel. The client reported Brave as default and exposed the OpenURI portal. The operator confirmed that Connect A automatically opened a Brave tab. On the first open, without manual paste or reload, Swytchcode reported an already-used link. The VM relay was present and source tenant status showed no connected accounts. Google approval remains blocked. With F-31 installed, the 06:41 IST run reported one desktop dispatch and no duplicate warning. The browser still showed the used-link rejection. Swytchcode session status was valid and the source tenant still had no connected accounts. The dispatch count does not measure browser HTTP requests. Isolate the browser profile and relay on the next attempt. Preflight passed after setup lock recovery (F-30).

[Demo launcher](DEPLOY-VM.md#one-command-desktop-demo) installed on CachyOS and Ubuntu. The SSH preflight fast-forwarded the VM checkout to `1bfae94` and pulled image `1a670f0f02f3`. The running image was still `2db2c0933a38`. Its VNC endpoint answered RFB 3.8 through a private socket. Restart and replacement passed with stubs. Clipboard success and denial passed in mocked Chromium. The new copy button is absent from that published revision. A later VM check confirmed image `1a670f0f02f3` running. Clipboard transfer and OAuth approval remain unverified.

**Drive Connect retest (user report).** The client browser did not open automatically. Manually opening the URL reached Swytchcode, which reported “This link was already used”. The first request is unknown. Google approval and account confirmation remain pending. See [sign-in recovery](DEPLOY-VM.md#used-sign-in-link).

**After cancelled sign-in and Reload (F-29).** The app showed “Sign-in cancelled.” before Reload cleared the typed address. On the running VM, `swy whoami` reported a valid user session. `swy auth status --tenant` showed no connected accounts for either Drive tenant. No pre-reload snapshot exists. The local draft recovery passed mocked Chromium testing and awaits deployment. A restored email is not proof of authorization.

**Tenant OAuth investigation (CLI 2.28.3).** The operator reproduced the same rejection using a manual link in a private browser via direct VNC. The VM project had a workspace, a valid browser session and neither an environment key nor a saved SwytchDrive key. Operator status listed no connections. Both Drive roles returned `tenant_not_connected` through `swytchdrive status`. The OAuth app choice is unknown. Compare the [documented server prerequisites](DEPLOY-VM.md#tenant-oauth-preflight) before assigning a cause. No credentials or policies were changed.

## Pilot preparation · 14 December 2026

Local pilot at `1bfae94` (base `3d9010d`). [Test the exact image](VM-ACCEPTANCE.md) before recording a live pass. The last recorded VM result below predates this candidate. New regression coverage includes stale account responses, trashed destinations, mailbox switches, lost import replies, verification pagination and simulated container upgrades.

Keep Cleanup off. Outstanding checks include Gmail method IDs, live provider field mappings, effective policies, native desktop startup, VM rollback with a backup, and a real Drive and Gmail round trip. Account checks run at job boundaries. Do not switch credentials during an active job. A unique RFC Message-ID is recovery evidence only and cannot prove content equality.

## Phases

Browser login detection now checks the account fields in CLI 2.28.3 even before a Google account is connected. The initial Drive listing showed eight routes. On CachyOS, `python3 tests/drive_catalog.py` matched all nine local `drive.*` IDs, verbs and paths including `PATCH /files/{fileId}` (F-25). The check executed no Google methods. Repeat it before setup on a different installation.

The local workspace build, Clippy, 37 Rust tests, CLI E2E suite, four migration safety checks and 23 policy tests across 17 policies passed. The [desktop check](../tests/desktop_smoke.py) mocked Tauri and the [VM check](../tests/vm_update.sh) simulated Podman. Live acceptance remains pending.

| Phase | What | Code | Tested with fakes | Tested for real |
|---|---|---|---|---|
| 1 | Desktop UI to the UX spec | Done | Browser, mocked | VM: setup screen |
| 2 | Engine parity: method per folder, B review, call log, writer lease | Done | e2e | Not yet |
| 3 | Gmail import with labels and dates | Done | e2e | Not yet |
| 4 | Cleanup of A: Trash only, reviewed groups, off by default | Done | e2e, rule tests | Not yet |
| 5 | Real end-to-end run on the VM | In progress | | Setup passes; Connect fixed (F-15) |

## Real run checklist (office VM)

| Step | Status | Notes |
|---|---|---|
| Image pulled and running | Works | `scripts/vm-setup.sh`, VNC over an SSH tunnel |
| Swytchcode sign-in | Works | `swy login` in the container, or **Sign in with browser** |
| Setup (project, methods, rules) | Works | With the sign-in session, no API key |
| Connect A and B | Fix merged, retest | F-15 |
| Scan A | Not run | |
| Plan and move (copy) | Not run | |
| Verify | Not run | |
| Gmail | Not run | Method ids are defaults, unverified |
| Cleanup | Not run | |

## Known facts about swy 2.28.3

- `auth connect --json` returns `authorization_url`.
- With an API key, policies are read-only and workspace rules replace local ones.
- `exec` only runs methods added with `swy add method`.
- Exit codes include 2 for a missing tool, 3 for authentication, 4 for transport failure or HTTP error with `--fail-on-http-error`, 6 for a policy block or withheld response and 7 for approval waiting.

## Open

- Gmail and Drive method ids need checking with `swy list methods`.
- Swytchcode's own approvals for cleanup need its Business plan; the app's review is used instead.
- swy 2.28.5 (Go 1.27.5) clears the 6 Go stdlib advisories of 2.28.3. The 2 x/mod advisories (not linked code) stay accepted until 2027-01-12.
