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
| End-to-end (CLI + fakes) | 37 baseline checks | every push | The whole move, crash recovery, policy blocks, encryption at rest |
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
