# Testing strategy

Most bugs in a mover don't crash anything. They show up as a file that's missing, duplicated or shared with the wrong person. So the tests check outcomes in the destination, not just return codes.

See the [VM checklist](VM-ACCEPTANCE.md) for current live acceptance steps. From a Linux checkout run:

~~~sh
cargo build --locked -p swytchdrive
python3 tests/migration_safety.py
bash tests/vm_update.sh
# Optional, with Python Playwright and Chromium
python3 tests/desktop_smoke.py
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

Before a live pilot, review the local diff and workspace policies. Setup rewrites the project pack. Preserve custom changes before proceeding. Confirm the active CLI validation and identity bindings. The project pack is local evidence only.

### Assistant installation

From the repo root, run `bash tests/assistant_install.sh` for a stubbed consent, package selection and lock test. The Chromium suite mocks launch and recheck. A real install is a separate opt-in test. Choose a single agent in Setup or Settings. If missing, open Install on native Linux with Konsole. Type the exact lowercase name to proceed or close to cancel. Wait for completion and recheck. If PATH misses a custom installation, correct PATH and restart the app instead of installing again.

- [OpenClaw](https://docs.openclaw.ai/install) uses npm's published latest tag with a user prefix and the upstream allow-scripts flag. Check upstream Node and npm requirements. Avoid source builds on small VMs. Onboarding and daemon startup remain separate.
- [Hermes](https://hermes-agent.nousresearch.com/docs/getting-started/installation/) uses the official HTTPS installer and stable channel with extra browser, computer use, setup and gateway service skipped. It may fetch dependencies or change shell configuration. Existing profiles require manual review.
- Both require bash, flock and a writable user environment. Hermes needs curl. The terminal lock serializes installer runs, not running agents. Upstream releases are mutable. HTTPS does not independently verify release signatures or exclude malicious packages. Use an isolated account for a first trial. Do not run as root. Hosted model costs depend on provider. No new Swytchcode method, paid dependency or tenant is required for discovery. See [license and gateway notes](ROADMAP.md#optional-local-assistants--15-december-2026).
- Configure a tool-disabled profile and a dedicated gateway key. Check the local port, then test with synthetic data only. The VNC demo does not install software on its host. A container needs an independently prepared gateway. Leave None selected to skip AI.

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
| Unit (Rust) | See cargo test | every push | Plan order, fit margin, crypto round-trip and tamper, agent id filtering, output parsing |
| End-to-end (CLI + fakes) | 40 checks | every push | The whole move, crash recovery, policy blocks, encryption at rest |
| Migration safety | 6 checks | local regression | Simulated refusals before provider calls |
| Policy pack | 26 shipped, 31 per extended scenario | validation script | Empty lists and isolated approvals |
| UI walkthrough | manual + headless script | before release | Account races, verification counts and manual walkthrough |
| Real-account acceptance | 0 (blocked: needs real accounts) | before v1.0 | Swytchcode method ids, Google behaviour |

## 2. Unit tests

| Test | File | What it pins down |
|---|---|---|
| `folders_come_before_children_and_selection_is_respected` | `plan.rs` | Depth-first order; only selected subtrees |
| `not_owned_is_copied_and_fit_keeps_margin` | `plan.rs` | Copy fallback; 5% / 1 GiB margin |
| `hybrid_seal_round_trip_and_tamper_detection` | `vault.rs` | Seal/open works; one flipped bit fails |
| `passphrase_lock_round_trip` | `vault.rs` | Argon2id path for headless machines |
| `invented_ids_are_dropped_and_remote_agents_refused` | `agent.rs` | Prompt-injection guard; loopback only |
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
2. Swytchcode access: `swytchdrive login` (or "Sign in with browser" in setup) and approve the link. An API key also works (`swytchdrive token`), but with a key Swytchcode uses your workspace's saved rules, which replace SwytchDrive's. A saved key wins over a sign-in; `swytchdrive token --clear` forgets it.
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

- Headless walkthrough: Xvfb + `xdotool` drives the debug build against the fake. It screenshots each screen into `docs/screenshots/`.
- Manual before release, on CachyOS (KDE) and Ubuntu (GNOME): keyboard-only pass, screen reader (Orca) pass, 200% scaling.

## 7. Security tests

| Test | How |
|---|---|
| Rule pack blocks unsafe calls | e2e check 12; planned: a table test per rule against real `swy` |
| Script in file names | Fake Drive item named `<img src=x onerror=alert(1)>`; UI must show it as text |
| Shell characters in names | Item named `a; rm -rf ~`; argv path, no shell |
| Assistant returns junk or foreign ids | Unit test `invented_ids_are_dropped…` |
| Dependency vulnerabilities | `cargo audit` in CI, which fails the build |

## 8. CI matrix

| Job | Runner | Does |
|---|---|---|
| test | ubuntu-24.04 | clippy `-D warnings`, unit tests, e2e, `cargo audit` |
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
```

### Offline bulk fixture

Run `python3 scripts/drive_dataset.py --sample` for 100 files (50 MB) or omit the flag for 10,000 files (5,000,000,000 bytes). Use an existing directory with `--output` or default to the home folder. Requires ffmpeg with libx264 and Python with Pillow, NumPy, ReportLab, python-docx and openpyxl. Run with the interpreter that has the dependencies installed. Missing imports stop the run before any files are written. No downloads or live accounts. Images and clips are synthetic test patterns. Each batch adjusts WAV duration to fit. The script refuses to overwrite outputs. Interrupted runs leave partial data. Check the final Done message, expected count and SHA-256 manifest from the parent directory before copying. The 50 MB sample passed format and hash checks. The full CachyOS run produced 10,000 files in 968 subdirectories, totaling 5,000,000,000 bytes. All paths and SHA-256 hashes matched the manifest. Cloud upload and destination verification remain separate checks.
