# Contributing to SwytchDrive

Thanks for helping. SwytchDrive moves people's files, so the bar is: no data loss, no surprises.

## Contents

- [Ground rules](#ground-rules)
- [Set up](#set-up)
- [Make a change](#make-a-change)
- [Pull request checklist](#pull-request-checklist)
- [Add a new source](#add-a-new-source)
- [Style](#style)
- [Reporting security issues](#reporting-security-issues)

## Ground rules

Read [STATE.md](docs/STATE.md) and the [development plan](docs/PLAN.md) first. Before implementing a feature, check feasibility against the official Swytchcode docs and the pinned CLI: free-tier quotas, paid dependencies, licensing, security and the end-to-end workflow. Document what works on the free tier, what requires paid access and what remains unverified.

We follow [Ponytail](https://github.com/DietrichGebert/ponytail): be lazy about the solution, never about reading. Before writing code, stop at the first step that holds:

1. Does this need to exist?
2. Is it already in this codebase?
3. Does the standard library do it?
4. Is it a native platform feature (the browser, the OS keychain, Google's server-side copy)?
5. Does an installed dependency do it?
6. Can it be one line?
7. Only then, the minimum that works, plus one small test if it has logic.

Never cut: validation at trust boundaries, data-loss handling, security, accessibility.

| Never | Always |
|---|---|
| Call a provider outside `Swy::exec` | Add new methods to the allowlist with a test |
| Add a delete or trash code path | Show untrusted text with `textContent` |
| Let an assistant act | Treat assistant output as untrusted ids |
| Log secrets or file contents | Save the job before the next step |

## Set up

| Need | Linux | Windows |
|---|---|---|
| Rust | stable (`rustup`) | stable (`rustup`, MSVC) |
| Node.js | 20+ | 20+ |
| WebKit | `libwebkit2gtk-4.1-dev` (Debian/Ubuntu) or `webkit2gtk-4.1` (Arch) | WebView2 (built in) |
| Python 3 | for the fake Swytchcode | same |

```sh
git clone https://github.com/TTox-Tech/SwytchDrive && cd SwytchDrive
node scripts/fetch-swy.mjs
cargo test --workspace
cargo build -p swytchdrive && tests/e2e.sh
npx @tauri-apps/cli@2.13.0 dev -c app/src-tauri/tauri.conf.json   # desktop app
```

## Make a change

1. Open an issue first for anything bigger than a bug fix.
2. Branch from `main`: `feat/<short-name>` or `fix/<short-name>`.
3. Make one signed commit per independent change, however small. A PR can contain many commits. Keep security changes separate. Use a typed subject under 72 characters (`fix:`, `feat:`, `security:`, `test:`, `docs:`, `ci:`, `ops:`, `build:`, `refactor:` or `chore:`).
4. Follow the [change record](#change-record) as you work. Verify signatures with `git log --format='%h %G? %s' main..HEAD` before review.

## Change record

**At each commit**, explain the reason, observable change and verification in the message. Cite a stable anchor such as a test name, file section, issue or fix ID. Record skipped checks and why. A small wording correction can fit in the subject. Keep required tests and matching documentation with the change. Give independently useful tests, docs and operational changes their own commits.

| When | Update in place |
|---|---|
| A defect is found or fixed | [Fix log](docs/FIXES.md) index and entry. Include trigger, symptom, cause, remedy, regression check and lesson. Mark suspected causes explicitly. |
| A feature, interface or safeguard changes | The affected guide, API, UX spec or threat model. Describe defaults, failure cases and recovery where applicable. |
| A test, build, CI or deployment step changes | The relevant test guide, workflow or runbook. Record prerequisites, command, expected result and recovery steps where applicable. |
| A capability starts or stops working, or a test changes what we know | [Current state](docs/STATE.md) and the relevant acceptance checklist. Record date, revision or image, environment, result and remaining uncertainty. |

**During testing**, capture the smallest reproducible example and sanitized evidence. Distinguish reported symptoms, reproduced failures, fixes tested with mocks and live verification. For a retest, update the same entry with the outcome and retain the earlier failure conditions. Keep sensitive details in the [private reporting channel](SECURITY.md).

**At PR creation and before merge**, compare the full diff and commit list against the description. Link each independent change to its evidence and affected docs. Refresh after review edits. Keep detailed findings in one place and link to them. Replace stale claims while preserving exceptions, failed attempts that explain a decision and unresolved checks. Record a deployment or live result only once observed, in a follow-up signed commit if it happens after merge.

## Pull request checklist

- [ ] Project-authored commits use the maintainer identity (`MrCh0p808 <204815940+MrCh0p808@users.noreply.github.com>` or `TTox.Tech <contact@ttox.tech>`) and carry a verified maintainer signature. External contributors keep their own authorship.
- [ ] Check the branch name, title, description, commit messages and trailers for assistant credits, chat links and session identifiers. Remove them before publishing.
- [ ] `cargo clippy --workspace -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `tests/e2e.sh`
- [ ] `cargo deny check` passes (the full five-source gate runs in CI, see [DEVSECOPS.md](docs/DEVSECOPS.md))
- [ ] Any new GitHub Action is pinned to a full commit SHA
- [ ] New logic has a test; new Swytchcode method is in `methods.rs` **and** `policies/policies.json`
- [ ] The [security checklist](docs/THREAT-MODEL.md#8-security-checklist-for-every-pr) is done
- [ ] UI changes: screenshot, keyboard-only check, contrast check
- [ ] Every commit is signed and covered by the change record. Linked docs, test results and pending checks match the final diff.

## Add a new source

1. Confirm the provider is in Swytchcode's catalog and note its method ids.
2. Add an adapter next to `drive.rs` with: account info, scan, prepare the destination, move or copy one item, verify one item.
3. Add a rule pack for it (deny by default; never delete; share only to the destination).
4. Teach `tests/fake_swy.py` the new provider and add e2e checks.
5. Add it to [ROADMAP.md](docs/ROADMAP.md) and the README source table.

## Style

| Area | Rule |
|---|---|
| Rust | `rustfmt` defaults; errors via `anyhow` with plain-English context; one a person can meet gets a code ([how](docs/ERRORS.md#add-a-code)) |
| UI | Plain HTML/JS, no framework; Hanken Grotesk + IBM Plex Mono; dark only (Swytchcode palette: #161614 ground, #EFECE7 text, #F29424 actions) |
| Copy | Short, plain, specific. See [UX copy rules](docs/UX-FLOWS.md#5-copy-rules) |

## Reporting security issues

Don't open a public issue. See [SECURITY.md](SECURITY.md).
