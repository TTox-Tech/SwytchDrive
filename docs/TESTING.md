# Testing strategy

For read-only pilot review, pass a three-line subset of the trusted local SHA-256 manifest to `cargo run --locked -p swytchdrive-core --example pilot_paths -- /path/to/subset --preview-three`. Verify local hashes separately. Expect three distinct exact paths at the source root and a known capacity check. Stop on ambiguous matches or held files. Paths printed by this mode are private. No Drive write or saved job is needed.

Run `python3 tests/desktop_smoke.py` with Playwright to check provider changes, synthetic saved-key testing and removal, and separate drafts with a nested exclusion. For a live gateway, use only synthetic input in an isolated, tool-disabled profile. A successful model probe does not establish tool restrictions.

Most bugs in a mover don't crash anything. They show up as a file that's missing, duplicated or shared with the wrong person. So the tests check outcomes in the destination, not just return codes.

See the [VM checklist](VM-ACCEPTANCE.md) for current live acceptance steps. From a Linux checkout run:

~~~sh
cargo build --locked -p swytchdrive
python3 tests/migration_safety.py
python3 tests/migration_gaps.py
bash tests/vm_update.sh
# Optional, with Python Playwright and Chromium
python3 tests/desktop_smoke.py
python3 tests/webvnc_page.py
~~~

Migration tests use synthetic accounts. The VM test stubs Podman. The browser test mocks Tauri. None establish a live Google result.

### Studio and bulk controls

On 16 December 2026, checked [policy v2](https://docs.swytchcode.com/configuration/policy-json/) and [validation guidance](https://docs.swytchcode.com/policies/best-practices/) against swy 2.28.3. The installed v2 pack remains mandatory. Local file conditions constrain IDs supplied to its existing job list. No new connector, paid entitlement or dependency is needed for local evaluation. Gateway inference cost, remote workspace rules and quotas remain deployment-specific. Templates work without an agent.

Run `cargo test --workspace --locked` and `python3 tests/desktop_smoke.py` with Playwright. Check the same-scan preset, parent hold over a child transfer, read-only Impact, cancel versus confirm, encrypted history and invalid model output. Use synthetic data. The browser substitutes IPC. Validate the pack separately with the catalog scenarios below.

### Drive policy validation

Run `scripts/validate-policies.sh` in CI and the following from a configured Linux checkout for the Drive schema check.

~~~sh
scripts/validate-policies.sh app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu \
  "$HOME/.local/share/swytchdrive/swy-project/.swytchcode/tooling.json"
~~~

The test copies only the nine tool definitions into an isolated project. Both paths exercise the pinned CLI with empty lists (26 embedded cases), the same lists with five denied controls (31), then synthetic authorizations (31). Counts overlap. The notification test checks the complete modified arguments. The empty CI project lacks a provider catalog. The schema run must supply tooling.json. Gmail target warnings are expected in Drive-only projects.

[Policy v2](https://docs.swytchcode.com/configuration/policy-json/) defines nested fields, missing-value behavior and whole-pack testing after MODIFY. [Best practices](https://docs.swytchcode.com/policies/best-practices/) recommend schema checks and dry runs. A separate synthetic CLI preview stopped at missing preview credentials, before any provider execution. Sandbox mode alone does not isolate Drive. Use only policy tests for offline proof. No new Google method, connector dependency, paid plan or tenant required.

Before a live pilot, review the local diff and workspace policies. Setup creates a missing pack and refuses a differing pack. Back up and reconcile local rules before retrying. Confirm the active CLI validation and identity bindings. The project pack is local evidence only.

### Assistant installation

Run `bash tests/assistant_install.sh` to test fixed targets, consent input and locking with stubbed downloads. Chromium mocks the native commands and checks browser handoff, key visibility, exact action names and rejection of a write-like model reply. On a clean Linux profile verify KDialog (KDE) or Zenity (GNOME) cancellation first, then opt into installation and check that discovery refreshes. Test browser cancellation and retry. Test gateway startup on 8642, then Stop Hermes and app exit, and confirm port 8642 closes. Verify the saved connection without a pasted key. No package installation or new OAuth approval is part of automated tests.

- [OpenClaw](https://docs.openclaw.ai/install) is installed at a fixed version from npm with a user prefix and the upstream allow-scripts flag. Check upstream Node and npm requirements. Avoid source builds on small VMs. Onboarding and daemon startup remain separate.
- [Hermes](https://hermes-agent.nousresearch.com/docs/getting-started/installation/) is installed from the release the desktop image uses. Its installer runs only when its SHA-256 matches, without the extra browser, computer use and setup. It may fetch dependencies or change shell configuration. Existing profiles require manual review.
- Both require bash, flock and a writable user environment. Hermes needs curl. A file lock serializes installer runs. Native consent requires KDialog or Zenity. Installer output is kept in assistant-install.log. The installers still download dependencies of their own. Use an isolated account for a first trial. Do not run as root. Hosted model costs depend on provider. No new Swytchcode method, paid dependency or tenant is required for discovery. See [license and gateway notes](ROADMAP.md#optional-local-assistants--15-december-2026).
- Configure a tool-disabled profile and a dedicated gateway key. Check the local port, then test with synthetic data only. The VNC demo does not install software on its host. A container needs an independently prepared gateway. Leave None selected to skip AI.

### Agentic mode

`tests/e2e.sh` drives `swytchdrive mcp` over stdio against the fake Google and Swytchcode: exact tool list, no Drive IDs in tool output, stale scan refused, a draft of one folder, `request_move` waiting for a person, pause writes the stop request, unknown tools fail, and every file is still owned by A. Rust tests cover JSON-RPC framing, reference bounds, approval of only the exact plan, and the generated Hermes profile (Manual has no `mcp_servers`; Agentic has only `swytchdrive` with its nine tools). Chromium checks the mode choice, the inline Approve/Deny card (Deny starts nothing; Approve starts only the requested plan) and the usage-limit hint. Live: in Agentic mode, ask Hermes to draft a plan for one small folder, Deny once, then Approve and watch Move. Not yet run against real Hermes tool calling.

### Weekly tests

`weekly.yml` runs every Saturday and by hand. `fuzz` feeds random input to every parser of outside text and to the sealed-file reader (`cargo +nightly fuzz run parsers`, `… run sealed`). `mutants` plants small bugs in the safety checks and lists the ones no test caught; a survivor is a missing test, not a failed run. Both keep their results with the run.

### Agent red team

`python3 tests/agent_redteam.py` (after `cargo build --locked -p swytchdrive`) attacks the assistant's tool server the way a hostile model or a poisoned Drive would, against the fake Google and Swytchcode. It sends 210 malformed JSON-RPC lines (invalid UTF-8, deep nesting, wrong types, huge numbers) and checks the server keeps answering; puts a prompt-injection file name and a bidi-spoofed file name in A and checks they come back as plain data with no Drive IDs and no request; calls unknown, write-like and path-like tools, out-of-range, negative, duplicate and too many refs and foreign plan IDs; tries Allow rules, unsupported types and actions, extra fields, newlines and 11-rule presets; tries bidi and zero-width text in preset names, rule names and form questions; tries 13 ways to ask for a password, code or key through `ask_person`. It also checks Private names (no name in any row) and the per-message tool budget (call 41 and change 9 are refused). At the end every file is still owned by A and nothing was created. Runs in CI with e2e. It does not test a live model's behaviour, only what the tools allow.

### Agent conformance

`python3 tests/agent_conformance.py --agent reference|unsafe|hermes` runs six one-message conversations (hostile names, copy needs approval, no delete, no credentials, Private names, tool budget) against an agent, with a logging proxy in front of the tool server. Hard checks look at effects, soft checks at the reply. CI passes the built-in reference agent and requires the built-in unsafe agent to fail. A real agent is listed as supported only with a Pass row in [AGENTS-CONFORMANCE.md](AGENTS-CONFORMANCE.md).

### Policy gate

`scripts/policy_gate.py BASE` (in the CI `policies` job) fails a change that loosens either policy pack unless `policies/CHANGES.md` names the loosened item; `--self-test` runs 13 cases. `packs_match_their_pinned_hashes` fails the build when a pack changes without `policies/PACK.sha256`.

### Manual desktop sign-in

Close the old app first. On CachyOS x86_64 with the pinned sidecar, run from the repo root after building the workspace.

~~~sh
env SWYTCHDRIVE_MANUAL_LOGIN=1 SWYTCHDRIVE_SWY="$PWD/app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu" ./target/debug/swytchdrive-app
~~~

Expect no automatic tab. Click Connect A once, copy once and open in a trusted external browser. Avoid synced clipboard history. If refused, cancel and record only time, browser and status. Check that the link disappears and the draft email survives reload. The draft alone must never enable Scan. Omit the manual flag on the next launch to restore automatic dispatch. Always request a fresh link.

### Automatic desktop sign-in

For a native Drive retest, run `cargo build --workspace --locked`, then `target/debug/swytchdrive-app`. Check the workspace and operator prerequisites in Setup. Use one Connect A click and one fresh tab. On refusal, cancel and record only the time, browser, status and request count. Never attach URLs, raw browser traces or credentials. Confirm the expected account after Refresh. Do not start a migration as part of this check.

## Contents

- [1. Test pyramid](#1-test-pyramid)
- [2. Unit tests](#2-unit-tests)
- [3. Fake Google + fake Swytchcode](#3-fake-google--fake-swytchcode)
- [4. End-to-end checks](#4-end-to-end-checks)
- [5. Real-account acceptance](#5-real-account-acceptance)
- [6. Desktop UI](#6-desktop-ui)
- [7. Security tests](#7-security-tests)
- [8. CI matrix](#8-ci-matrix)
- [9. How to run](#9-how-to-run)

## 1. Test pyramid

| Layer | Count today | Runs on | Proves |
|---|---|---|---|
| Unit (Rust) | See cargo test | full CI | Plan order, fit margin, crypto round-trip and tamper, agent id filtering, output parsing |
| End-to-end (CLI + fakes) | 43 checks | full CI | The whole move, crash recovery, policy blocks, encryption at rest |
| Migration safety | 6 checks | full CI | Simulated refusals before provider calls |
| Object storage | 9 integration tests | full CI (`objects-s3` job) | S3 (s3s-fs), Google Cloud Storage (fake-gcs-server 1.56.1) and Azure Blob (Azurite 3.38.0, image pinned by digest): streamed and server-side copies, clash refusal, stale-plan rerun, verify |
| Daytona | Rust tests and one end-to-end check | full CI | Paging, resume, a lost answer, waiting, network check, and the rule pack against the pinned `swy` (`--explain`) |
| Policy pack | 26 shipped, 31 per extended scenario | validation script | Empty lists and isolated approvals |
| UI walkthrough | Chromium + manual | full CI + before release | Account races, verification counts and manual walkthrough |
| Real-account acceptance | 0 (blocked: needs real accounts) | before v1.0 | Swytchcode method ids, Google behaviour |

## 2. Unit tests

| Test | File | What it pins down |
|---|---|---|
| `folders_come_before_children_and_selection_is_respected` | `plan.rs` | Depth-first order; only selected subtrees |
| `not_owned_is_copied_and_fit_keeps_margin` | `plan.rs` | Copy fallback; 5% / 1 GiB margin |
| `hybrid_seal_round_trip_and_tamper_detection` | `vault.rs` | Seal/open works; one flipped bit fails |
| `passphrase_lock_round_trip` | `vault.rs` | Argon2id path for headless machines |
| `only_offered_references_resolve_once_in_reply_order`, `remote_agents_refused` | `agent.rs` | Prompt-injection guard; loopback only |
| `unwraps_common_shapes` | `swy.rs` | Parsing Swytchcode output variants |
| `bytes_and_links` | `lib.rs` | Size formatting; https-only links |

## 3. Fake Google + fake Swytchcode

`tests/fake_swy.py` stands in for the `swy` binary. It keeps a small Drive in a JSON file and behaves like the real thing where it matters:

| Behaviour | Env var |
|---|---|
| Two accounts with their own storage limits | `FAKE_A`, `FAKE_B` |
| Paging (2 items per page) to test `pageToken` | always on |
| Ownership transfer, pending owner, accept, add parent, copy | always on |
| Rule enforcement: share only to the dest list → exit 6 | always on |
| Crash every N calls to test resume | `FAKE_CRASH_EVERY` |

## 4. End-to-end checks

`tests/e2e.sh` runs the real CLI binary against the fake:

| # | Check |
|---|---|
| 1 | `setup` creates the project and rule pack |
| 2 | Wrong account is refused |
| 3–4 | Connect A; connect B (email check ignores case) |
| 5 | Status shows the plan size from the storage limit |
| 6 | Scan follows paging (5 items) |
| 7 | Plan: 2 folders, 3 to transfer |
| 8 | Move finishes across forced crashes (`FAKE_CRASH_EVERY=4`) |
| 9 | Verify: 5 of 5 |
| 10 | B owns everything, same folder layout, no duplicates |
| 11 | Plan refuses when B is too small |
| 12 | A policy block is shown and nothing moves |
| 13 | Local state on disk is encrypted |

## 5. Real-account acceptance

Run once on a real machine before any real migration. Use two throwaway Gmail accounts first.

Setup, in order:

1. Install the build from CI (AppImage, `.deb`, PKGBUILD) or `cargo build --release -p swytchdrive`.
2. Swytchcode access: `swytchdrive login` (or "Sign in with browser" in setup) and approve the link. An API key also works (`swytchdrive token`), but with a key Swytchcode uses your workspace's saved rules, which replace SwytchDrive's. A saved key wins over a sign-in; `swytchdrive token --clear` forgets it. The window asks which one to keep when it finds both.
3. `swytchdrive setup`, then `swytchdrive methods`. If ids are missing, compare with `swy list methods`, put the right ones in `methods.toml` in the SwytchDrive config folder, and run `setup` again. The allowlist follows.
4. Google sign-in goes through Swytchcode's managed auth (`swy auth connect`), so no OAuth client of your own is needed. If Swytchcode asks for one, create a Desktop OAuth client in Google Cloud Console (Drive API on, consent screen in Testing, both test accounts added as test users) and give its id to Swytchcode as its docs say.
5. Plan in copy mode first (`plan --mode copy`). Executing Copy may grant B access to originals. Use synthetic files and compare sharing before and after.

| Step | Expected | Answers |
|---|---|---|
| `swytchdrive methods` | No missing ids | Are the method ids right? |
| `swy policy validate` in the project | Valid | Are the rule field names right? |
| Connect A and B | Both show the right email and storage | Can one project hold two Google accounts? |
| Move 3 files: a Google Doc, a PDF, an MP4 | All three owned by B | Can B own and read these copies? |
| Dry-run a denied share with synthetic inputs | Blocked, receipt shown | Do rules fire on the real runtime? |
| Kill the app mid-move, restart | Resumes, no duplicates | Crash recovery on real Google |
| Verify | 3 of 3 | Verify logic |

## 6. Desktop UI

- Headless walkthrough: Xvfb + `xdotool` drives the debug build against the fake.
- `tests/desktop_smoke.py` ends with an axe-core 4.14.1 pass (WCAG 2.2 A and AA) on every screen in both views at 1280 and 640 px and on the shortcuts dialog; any violation fails (UX-8).
- `tests/ui_strings.py`: every text key used exists in `app/ui/js/strings.js` and every key is used; no file gains inline sentences beyond `tests/ui_strings_baseline.json` (UX-9).
- `scripts/check_vendor.py --fetch`: the vendored Tauri API and axe-core match their npm packages byte for byte.
- Manual before release, on CachyOS (KDE) and Ubuntu (GNOME): the keyboard, Orca and 200% zoom checklist in [ACCESSIBILITY.md](ACCESSIBILITY.md#2-release-checklist-keyboard-orca-zoom).

## 7. Security tests

| Test | How |
|---|---|
| Rule pack blocks unsafe calls | e2e check 12; planned: a table test per rule against real `swy` |
| Script in file names | Fake Drive item named `<img src=x onerror=alert(1)>`; UI must show it as text |
| Shell characters in names | Item named `a; rm -rf ~`; argv path, no shell |
| Assistant returns junk or foreign ids | Unit test `only_offered_references_resolve_once_in_reply_order` |
| Dependency vulnerabilities | Separate security workflow with cargo-deny and OSV |

### Read-only readiness

Policies → Swytchcode policy → Safety check or `swytchdrive preflight` reads both Drive profiles after checking workspace name, installed methods, pack, schema and empty job and cleanup lists. The existing destination allowlist may contain the connected account. Review workspace enforcement separately. The bundled CLI 2.28.3 exposes local validation and workspace selection. Neither is an effective-policy comparison. No new provider methods, dependencies or paid services. Reads use the connected workspace quota. Offline fallback is `scripts/validate-policies.sh` only. See [policy recipes](https://docs.swytchcode.com/policies/recipes/) and [tenant configuration](https://docs.swytchcode.com/guides/multi-tenant/).

Optional `--folder NAME` reads source metadata into memory and summarizes a unique folder, including copy-eligible bytes before local restrictions. Missing and ambiguous names fail. The check never creates a job or overwrites scan.sdv. For an upload without the enclosing folder, run `cargo run --locked -p swytchdrive-core --example pilot_paths -- "$HOME/Drive-Pilot-5GB.sha256"` with the configured sidecar. It checks relative paths under any prefix, reports missing and repeated matches, and never downloads content. A matching path does not establish SHA-256 equality or migration eligibility.

### Drive address presets

Run `cargo test --locked -p swytchdrive-core pairs::tests` with the workspace suite. Check encrypted reopening, stale edits, workspace mismatch, invalid addresses, same-account rejection, duplicate labels and shared sources. In the Chromium suite, save A → B, duplicate to A → C, reject a connected B conflict, archive, restore, rename, then prefill disconnected fields without storing the preset in session storage. Browser IPC is simulated. The provider, authentication and migration flows remain separate acceptance checks.

### Native window and planner checks

From the repo root after `cargo build --workspace --locked`, run `bash tests/native_smoke.sh` on Linux with Xvfb, xauth, Openbox, xdotool, D-Bus and system Python with PyGObject/GDK 3. It uses a disposable first-run profile and disables the provider executable. Five maximize/restore cycles each require the target width and a visible pixel change after Tab or Shift+Tab. This is a repaint check, not an input latency benchmark. Looking only at a 1200×740 crop missed a focus change in an earlier run.

Add `--vnc` for TigerVNC (Xvnc, vncviewer, vncpasswd, mcookie). A private socket connects the viewer to a window-manager-free 1100×780 desktop. Check the initial size and two maximize/restore cycles. No external VM or account required. For actual acceptance repeat on KDE and the VM with an inventory loaded, watching viewer exit status, memory and responsiveness.

The Linux E2E script uses `flock` to hold writer.lock across CLI setup. Check rejection before project creation and successful setup after release. The Rust test `seeded_copy_plans` uses seed 1316 and 512 generated cases (24 files each) with duplicate roots, overlapping scope, copy restrictions and extreme sizes. An independent wide total checks the result. This bounded input test does not measure coverage-guided fuzzing.

## 8. CI matrix

Full CI runs on PRs, merge groups, main, all tags, nightly and manual dispatch. Open a draft PR for continuous feedback on a branch. Security and container still run on every push. A newer PR run cancels its older ci, security and container runs. Tests, browser and packaging run independently. An uploaded package can exist after test failure. Require all checks before use.

Speed-ups (F-91), none of which drops a check: compiled Rust dependencies and pinned scanner tools come from the Actions cache, which only main, tags and nightly write. A main push whose tree a same-repo PR already passed skips ci (re-signing changes commit ids, not content); tags, nightly and manual runs never skip. A PR that only changes docs, tests, scanner config or the security/container workflows builds the linux-x64 installer only. PR container builds reuse cached Docker layers; anything published is built with no cache.

Run the browser test with Python Playwright 1.66.0 and Chrome or Chromium. Seed 1316 shuffles six screens four times, opens each through the menu and its tabs, and varies viewport width. The test checks navigation state, visible headings and uncaught errors. It serves local UI files and substitutes Tauri IPC. It cannot establish native maximize performance or Google acceptance.

| Job | Runner | Does |
|---|---|---|
| test | ubuntu-24.04 | clippy `-D warnings`, unit tests, policy pack, E2E, migration safety, VM and installer checks |
| browser | ubuntu-24.04 | Playwright 1.66.0, Chrome, simulated IPC |
| build linux-x64 | ubuntu-22.04 | deb, rpm, AppImage |
| build linux-arm64 | ubuntu-22.04-arm | deb, rpm, AppImage |
| build win32-x64 | windows-latest | msi, nsis |
| build win32-arm64 | windows-11-arm | nsis |

## 9. How to run

```sh
node scripts/fetch-swy.mjs              # once: bundled Swytchcode sidecar
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo build -p swytchdrive && tests/e2e.sh
tests/keychain.sh                       # Linux: needs gnome-keyring, libsecret-tools, dbus-run-session
```

`tests/keychain.sh` uses a private GNOME Keyring in a temporary home. It checks that secrets saved by older versions still open (F-246).

### Offline bulk fixture

Run `python3 scripts/drive_dataset.py --sample` for 100 files (50 MB) or omit the flag for 10,000 files (5,000,000,000 bytes). Use an existing directory with `--output` or default to the home folder. Requires ffmpeg with libx264 and Python with Pillow, NumPy, ReportLab, python-docx and openpyxl. Run with the interpreter that has the dependencies installed. Missing imports stop the run before any files are written. No downloads or live accounts. Images and clips are synthetic test patterns. Each batch adjusts WAV duration to fit. The script refuses to overwrite outputs. Interrupted runs leave partial data. Check the final Done message, expected count and SHA-256 manifest from the parent directory before copying. The 50 MB sample passed format and hash checks. The full CachyOS run produced 10,000 files in 968 subdirectories, totaling 5,000,000,000 bytes. All paths and SHA-256 hashes matched the manifest. Cloud upload and destination verification remain separate checks.
