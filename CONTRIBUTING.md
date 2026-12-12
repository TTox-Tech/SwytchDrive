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

We follow [Ponytail](https://github.com/DietrichGebert/ponytail): be lazy about the solution, never about reading. The full ladder is in [AGENTS.md](AGENTS.md).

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
3. One change per commit, always: a fix, a feature, a security change, a test, a CI or ops change each get their own. Prefix with the type and keep it under 72 characters (`feat: add ZeroClaw pairing`, `security: bump rustls`). A security fix never shares a commit with anything else.
4. Update the docs in the same PR if behaviour changes.

## Pull request checklist

- [ ] `cargo clippy --workspace -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `tests/e2e.sh`
- [ ] `cargo deny check` passes (the full five-source gate runs in CI, see [DEVSECOPS.md](docs/DEVSECOPS.md))
- [ ] Any new GitHub Action is pinned to a full commit SHA
- [ ] New logic has a test; new Swytchcode method is in `methods.rs` **and** `policies/policies.json`
- [ ] The [security checklist](docs/THREAT-MODEL.md#8-security-checklist-for-every-pr) is done
- [ ] UI changes: screenshot, keyboard-only check, contrast check
- [ ] Docs updated

## Add a new source

1. Confirm the provider is in Swytchcode's catalog and note its method ids.
2. Add an adapter next to `drive.rs` with: account info, scan, prepare the destination, move or copy one item, verify one item.
3. Add a rule pack for it (deny by default; never delete; share only to the destination).
4. Teach `tests/fake_swy.py` the new provider and add e2e checks.
5. Add it to [ROADMAP.md](docs/ROADMAP.md) and the README source table.

## Style

| Area | Rule |
|---|---|
| Rust | `rustfmt` defaults; errors via `anyhow` with plain-English context |
| UI | Plain HTML/JS, no framework; Hanken Grotesk + IBM Plex Mono; dark only (Swytchcode palette: #161614 ground, #EFECE7 text, #F29424 actions) |
| Copy | Short, plain, specific. See [UX copy rules](docs/UX-FLOWS.md#5-copy-rules) |

## Reporting security issues

Don't open a public issue. See [SECURITY.md](SECURITY.md).
