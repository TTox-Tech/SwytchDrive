<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/logos/lockup-light.svg">
  <img src="assets/brand/logos/lockup.svg" alt="SwytchDrive" width="291" height="64">
</picture>

# swytch/drive

**Move data between cloud accounts with an agent that drafts the work and a person who approves it. Every call goes through [Swytchcode](https://swytchcode.com) policies.**

by [TTox.Tech](https://ttox.tech)

[![CI](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/ci.yml/badge.svg)](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/ci.yml)
[![Security](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/security.yml/badge.svg)](docs/DEVSECOPS.md)
[![Container](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/container.yml/badge.svg)](docs/DEPLOY-VM.md)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-161614?labelColor=F29424)](LICENSE)
[![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-F29424?labelColor=161614)](#status)
<br>
[![Platforms](https://img.shields.io/badge/linux%20%7C%20windows-x64%20%7C%20arm64-161614?labelColor=333)](#install)
[![Rust](https://img.shields.io/badge/Rust-2021-161614?logo=rust&labelColor=333)](Cargo.toml)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-161614?logo=tauri&labelColor=333)](app/src-tauri/tauri.conf.json)
[![Agents](https://img.shields.io/badge/agents-Hermes%20%7C%20OpenClaw-161614?labelColor=333)](#agents)
[![Swytchcode CLI](https://img.shields.io/badge/swy-2.28.5%20pinned-161614?labelColor=333)](scripts/fetch-swy.mjs)
[![Post-quantum](https://img.shields.io/badge/crypto-X25519%20%2B%20ML--KEM--768-161614?labelColor=333)](docs/architecture/LLD.md#9-vault-encryption)
[![Governed by Swytchcode](https://img.shields.io/badge/governed%20by-Swytchcode-F29424?labelColor=161614)](policies/policies.json)

</div>

> [!IMPORTANT]
> **Pre-alpha.** Everything below runs end to end against a fake Google, a fake Swytchcode and a local S3 test server. A full Drive move between two real accounts has not run yet. [Status](#status) lists what has been checked for real and what hasn't. Use disposable accounts.

<p align="center">
  <img src="docs/screenshots/app-console.png" alt="The Console: saved chats on the left, the agent's reply and its finished steps on the right" width="860">
</p>

## Contents

- [What it is](#what-it-is)
- [Sources and destinations](#sources-and-destinations)
- [The app](#the-app)
- [Agents](#agents)
- [Governance](#governance)
- [How it works](#how-it-works)
- [Status](#status)
- [Install](#install)
- [Command line](#command-line)
- [Run the demo on a server](#run-the-demo-on-a-server)
- [Security and CI](#security-and-ci)
- [Encryption](#encryption)
- [Documentation](#documentation)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

## What it is

A desktop app and a CLI for one job: copy a chosen part of one account into another, then prove it arrived. You can drive it yourself screen by screen, or let an agent do the checking, scanning and planning in a chat. Either way, nothing moves until you press **Approve**, and every call to a provider passes Swytchcode's policy engine first.

| | Google Takeout | Takeout Transfer | Sharing by hand | **SwytchDrive** |
|---|---|---|---|---|
| Pick what moves | Per product | All or nothing | One item at a time | Any files or folders |
| Data passes through your PC | Yes | No | No | No for Drive to Drive (Google copies server-side) |
| Keeps folder layout | No (zip archives) | Partly | No | Yes |
| Checks space in B first | No | No | No | Yes |
| Pause and resume | Re-download | Can't stop | No record | Saved after every file |
| Personal to personal | Manual | School/work only | Yes | Yes |
| Policy check on every call | — | — | — | Swytchcode rule pack |

Sources for this table: [docs/RESEARCH.md](docs/RESEARCH.md#1-why-not-just-use-googles-own-tools).

## Sources and destinations

| From → to | In the app | In the CLI | Agent can plan it | Checked for real |
|---|---|---|---|---|
| Google Drive → Google Drive | Yes (Connect, Scan, Plan, Move, Verify) | `swytchdrive scan / plan / move` | Yes | Read-only pilot only |
| Gmail → Gmail (labels and dates kept) | Yes (from Scan, "Also in this Google account") | `swytchdrive mail …` | No | No |
| Amazon S3 | Account form saves the endpoint | `swytchdrive objects …` | Asks for it with `ask_person` | No (S3 test server only) |
| Cloudflare R2 | Account form saves the endpoint | `swytchdrive objects …` | Asks for it | No |
| Oracle Cloud Object Storage (S3 API) | Account form saves the endpoint | `swytchdrive objects …` | Asks for it | No |
| Other S3-compatible (MinIO, Wasabi, Backblaze B2…) | Account form saves the endpoint | `swytchdrive objects …` | Asks for it | S3 test server |
| Folder on this computer | Account form saves the endpoint | `swytchdrive objects …` | Asks for it | Yes (local tests) |
| Azure Blob, Google Cloud Storage | Listed as *soon* | Planned | — | — |
| Dropbox, Notion, OneDrive | Planned | Planned | — | — |

Object storage copies run from the command line today; the app saves the account settings for them. Any object store can be the source or the destination. Details: [object storage guide](docs/OBJECT-STORAGE.md).

## The app

| Screen | What you do there |
|---|---|
| **Console** | Chat with the agent. Each reply streams in with its tool steps and, when the provider sends it, the model's thinking. **Stop** ends the run. Move requests and policy proposals show up inline with Approve / Deny. |
| **Chats** | Saved per Swytchcode account on this device, encrypted. New chat, search, rename, remove. A restart reopens the last chat. |
| **Connect** | Account A and B. Google accounts sign in through the browser and a wrong account is refused. Storage on both sides and a capacity check. Drive presets save A/B pairs. |
| **Scan** | Read-only listing of A, saved encrypted. Gmail import starts here. |
| **Plan** | Pick files and folders, choose copy or ownership transfer per folder, see whether it fits in B. Changes nothing. |
| **Move** | Google copies server-side. Live log, pause, resume after a crash. Blocked calls get a receipt. |
| **Verify** | Re-reads B and checks each file arrived and who owns it. |
| **Approvals · Audit log** | Pending approvals, and every Swytchcode call with its decision. |
| **Policy Studio · Security Center** | Draft stricter rules visually or as JSON, preview their effect, compare bundled and installed packs. |
| **Settings** | Seven categories in three groups: *Accounts* (Swytchcode account, Google accounts), *Agent & governance* (Agent, Policies, Approvals), *This device* (Data & privacy, Device). |

Two modes, picked in Setup and changeable in Settings → Agent:

| Mode | You get |
|---|---|
| **Agentic** (default when an agent is set) | The Console. The agent checks what is set up, asks for what is missing in a small form above the chat box, scans and drafts. You approve each move. |
| **Manual** | No chat anywhere. You walk Connect → Scan → Plan → Move → Verify yourself. |

<p align="center">
  <img src="docs/screenshots/app-settings-agent.png" alt="Settings, Agent category: provider, ChatGPT sign-in, Agentic or Manual mode, and what the agent may see" width="430">
  <img src="docs/screenshots/app-connect.png" alt="Connect: accounts A and B with storage used and free, and the capacity check" width="430">
</p>

The screenshots come from the browser test harness with mocked desktop calls and made-up accounts.

## Agents

SwytchDrive doesn't ship a model. It talks to an agent gateway running on your machine over loopback, and gives that agent a fixed set of tools over MCP (`swytchdrive mcp`).

| Agent | Status | How it connects | Model behind it |
|---|---|---|---|
| [Hermes](https://hermes-agent.nousresearch.com/docs/user-guide/features/api-server/) | Built. Install, sign in, start and stop from Settings → Agent | Loopback API server, port 8642, key in the OS keychain | Your ChatGPT plan (browser sign-in, device code in the VM image), or a Gemini API key (`gemini-3.8-flash`) |
| [OpenClaw](https://docs.openclaw.ai/gateway/config-gateway) | Built for chat and selection proposals | Loopback gateway, port 18789, gateway token, Chat Completions on | Whatever the gateway is set to |
| Other gateways | Planned: a per-agent conformance suite comes first ([roadmap](docs/ROADMAP.md)) | — | — |
| None | Supported | — | Use Manual mode |

**What the agent can call** (15 tools): `list_setups`, `ask_person`, `check_accounts`, `scan_source`, `list_folder`, `preview_copy_all`, `draft_copy_plan`, `request_move`, `pause_move`, `verify`, `job_status`, `cancel_job`, `status`, `list_policies`, `draft_policy_preset`.

**What it can't do:** start a move, delete, share, trash, run a shell, see Drive IDs (it gets temporary references), see keys or passwords (forms never ask for them), or loosen a rule. `draft_policy_preset` can only add Block or Review rules, and they turn on only after you press **Activate**. Long scans and verifies run as background jobs that the agent polls. Requests it leaves unanswered expire after 24 hours.

What the agent's model provider receives (names, temporary references, folder hierarchy, sizes, recent messages) is listed in Settings → Agent and in the [threat model](docs/THREAT-MODEL.md).

## Governance

Every provider call goes through `swy exec` (the Swytchcode CLI, bundled and hash-checked). SwytchDrive installs its own policy pack into a private Swytchcode project and setup stops, instead of overwriting, when the installed pack differs from the one it ships with. The tables below describe the bundled pack. Check the effective workspace policy separately before a real run.

**Drive** ([policies/policies.json](policies/policies.json))

| Policy | Stops |
|---|---|
| `sd-allow-only-migration-methods` | Any method a move doesn't need (fail-closed allowlist) |
| `sd-never-delete` | Any `DELETE` |
| `sd-never-trash` | Trashing, except the one reviewed cleanup call on a verified original in A |
| `sd-source-is-read-only` | Writes to A, apart from offering B ownership/read access and approved cleanup |
| `sd-only-planned-files` | Writes to any file outside the plan you approved |
| `sd-no-public-links` | Anyone-with-link, domain or group sharing |
| `sd-share-only-to-destination` | Sharing with anyone except B |
| `sd-no-share-emails` | Share notification emails |
| `sd-cleanup-trash-only` | Anything but Trash on a file open for cleanup |
| `sd-write-speed-limit` | More than 300 writes a minute |
| `sd-no-copy-loops` | Copying the same file more than twice a day |
| `sd-redact-secrets` | Keys or passwords in responses |

**Gmail:** allowlist (read A, import into B), never send, never delete, A is read-only, import speed limit.

**Object storage** ([policies/objects/](policies/objects/policies.json)): each batch (up to 100 objects or 1 GiB) is sent as one metadata-only intent to SwytchDrive's own Swytchcode provider, and bytes move only after an allow. Only the copy intent is allowed, only to destinations you approved with `swytchdrive objects allow`, and only in that batch shape.

**Approvals.** The in-app Approve is bound to the exact plan hash. Optionally, every move also waits for a tap in Telegram, using a bot you make yourself ([guide](docs/APPROVALS.md)). Swytchcode's own remote approvals need its Business plan and aren't used yet.

## How it works

```mermaid
flowchart LR
  U([You]) -->|Approve| SD[SwytchDrive<br/>desktop app or CLI]
  AG[Agent gateway<br/>Hermes · OpenClaw] <-->|15 MCP tools, no move/delete| SD
  SD -->|every call| SW[swy exec<br/>policy pack]
  SW --> G[(Google Drive · Gmail)]
  SW -->|batch intent, allow or block| EN[SwytchDrive engine]
  EN --> OS[(S3 · R2 · OCI ·<br/>S3-compatible · local)]
```

| Crate / folder | What's in it |
|---|---|
| [`crates/core`](crates/core) | Drive and Gmail engine, plan/job state machine, writer lease, vault, agent client, MCP server, chats, background jobs |
| [`crates/objects`](crates/objects) | Object storage on Apache OpenDAL: endpoints, SQLite plan file, parallel resumable copy, SHA-256 verify |
| [`crates/cli`](crates/cli) | The `swytchdrive` command |
| [`app/`](app) | Tauri 2 desktop shell and the plain-JS UI |
| [`policies/`](policies) | The Swytchcode policy packs and their test fixtures |
| [`packaging/`](packaging) | Arch PKGBUILD, server and desktop container images |

Full design: [HLD](docs/architecture/HLD.md) · [LLD](docs/architecture/LLD.md) · [data model](docs/DATA-MODEL.md).

## Status

Current details live in [docs/STATE.md](docs/STATE.md) and the [fix log](docs/FIXES.md) (F-01 to F-116).

| Part | Code | Tested against fakes | Tested for real |
|---|---|---|---|
| Desktop app (Console, chats, Settings) | Yes | Chromium with mocked calls | Linux UI; Hermes chat on CachyOS |
| CLI | Yes | e2e suite against fake `swy` | Read-only Drive checks |
| Swytchcode sign-in and setup | Yes | Yes | Yes (browser sign-in, setup on the VM) |
| Google sign-in, both accounts | Yes | Yes | Yes (read-only pilot, 16 Dec) |
| Drive scan, plan, move, resume, verify | Yes | Yes, plus 200,000-item plan time budget on one CPU | Scan and plan of 10,000 files; no copy yet |
| Drive policy pack | Yes | Policy scenarios in CI | Against swy 2.28.3 locally; effective workspace policy not yet |
| Hermes agent with tools | Yes | Unit tests, red-team suite, MCP e2e | Chat replies yes; tool calls and live streaming on the VM pending |
| OpenClaw | Yes (chat, selection) | Unit tests | Gateway reached; no readiness claim |
| Gmail import | Yes | Yes | No |
| Object storage (S3, R2, OCI, S3-compatible, Google Cloud Storage, Azure Blob, local) | Yes, CLI | Local disk, s3s-fs, fake-gcs-server and Azurite test servers | No real bucket yet |
| Governed object copies | Yes | Rule pack against swy 2.28.3 | Signed-in run pending |
| Telegram approvals | Yes | Fake Telegram | No |
| Encryption (vault, sealed reports) | Yes | Unit tests | Yes |
| Azure Blob, GCS, Dropbox, Notion | No | | |
| Signed releases, macOS | No | | |

Before v1.0 we run the [real-account acceptance test](docs/TESTING.md#5-real-account-acceptance).

## Install

There are no published releases yet. Packages are built by [CI](.github/workflows/ci.yml) on every main push and kept as workflow artifacts.

| System | x64 | arm64 |
|---|---|---|
| CachyOS, Arch, Manjaro | [`PKGBUILD`](packaging/arch/PKGBUILD) (`makepkg -si`) or `.AppImage` | same |
| Ubuntu, Debian, Mint | `.deb` or `.AppImage` | `.deb` or `.AppImage` |
| Fedora, openSUSE | `.rpm` or `.AppImage` | `.rpm` or `.AppImage` |
| Windows 10/11 | `.msi` or `-setup.exe` | `-setup.exe` |
| Server, CLI only | `ghcr.io/ttox-tech/swytchdrive` ([server guide](docs/DEPLOY-VM.md)) | same |
| Server, app window over SSH | `ghcr.io/ttox-tech/swytchdrive-desktop` with Hermes inside ([demo](#run-the-demo-on-a-server)) | same |
| macOS | planned | planned |

No 32-bit builds: Swytchcode ships no 32-bit CLI. The Swytchcode CLI is bundled, pinned to 2.28.5 and checked against npm's sha512.

Build from source: `node scripts/fetch-swy.mjs linux-x64 && cargo build --release` (CLI), `npx @tauri-apps/cli@2.13.0 build` (app). Linux needs `libwebkit2gtk-4.1-dev libgtk-3-dev libsecret-1-dev`.

## Command line

```sh
swytchdrive login                                  # Swytchcode browser sign-in (or: swytchdrive token)
swytchdrive setup                                  # private Swytchcode project + policy pack
swytchdrive connect source --email a@gmail.com     # browser opens; must be this account
swytchdrive connect dest   --email b@gmail.com
swytchdrive status                                 # storage on both sides
swytchdrive scan && swytchdrive ls                 # read-only
swytchdrive plan --select <id> --select <id>       # checks the fit; changes nothing
swytchdrive move                                   # Ctrl-C pauses; run again to resume
swytchdrive move --wait                            # at the 750 GB a day limit, wait and go on
swytchdrive verify
swytchdrive approvals telegram                     # optional: approve each move on your phone
swytchdrive reset                                  # sign both Google accounts out
```

```sh
swytchdrive objects setup                          # once per machine
swytchdrive objects allow oci-archive.toml         # approve a destination
swytchdrive objects check r2-media.toml            # read-only preflight
swytchdrive objects plan --from r2-media.toml --to oci-archive.toml --out photos.plan
swytchdrive objects copy photos.plan --approve <plan hash> --parallel 8
swytchdrive objects verify photos.plan
```

Also: `mail`, `cleanup` (Trash only, off by default), `jobs`, `log`, `report --seal-to`, `methods`, `mcp`, `agent-key`. Full reference: [docs/API.md](docs/API.md#1-cli).

## Run the demo on a server

`swytchdrive-demo` starts the desktop app in a container on an Ubuntu server and shows it on the computer you're sitting at.

```sh
install -Dm755 scripts/swytchdrive-demo ~/.local/bin/swytchdrive-demo   # on the server and on your computer
swytchdrive-demo            # run it on your computer
swytchdrive-demo --check    # is the server on the latest main image?
swytchdrive-demo --build    # build the image on the server instead of pulling it
```

| Where you run it | What happens |
|---|---|
| On the server, in an SSH login | Starts the desktop and prints a VNC password and `http://localhost:6080/` |
| A Linux desktop with TigerVNC | SSHes to the server and opens TigerVNC through a private tunnel, with sign-in links handed to your browser |
| Anything else with `ssh` and a browser (a Pi, macOS, a bare terminal) | Forwards the first free port from 6080 to 6089 and opens the browser view |

The server is your SSH alias in `SWYTCHDRIVE_VM` (default `swytch-vm`). It pulls the image CI built for the exact main commit, asks for the volume passphrase at a hidden prompt, and leaves the app running when you close the viewer. Setup, `ProxyJump` and recovery: [server guide](docs/DEPLOY-VM.md).

## Security and CI

| Check | Tool | Runs |
|---|---|---|
| Rust advisories, licences, banned sources | `cargo-deny` (RustSec) | Every push, PR and nightly |
| Lockfile scan | OSV-Scanner | Same |
| New dependencies in a PR | GitHub dependency review | PRs |
| Go code inside the bundled `swy` | `govulncheck -mode=binary` on all four builds | Same |
| Container images | Trivy; fixable HIGH/CRITICAL fail | Before any image is pushed |
| Leaked secrets | TruffleHog on the whole history | Every push |
| Lint and tests | Clippy `-D warnings`, `cargo test`, CLI e2e on one CPU, migration safety, agent red team, policy scenarios, Chromium UI smoke | Every push and PR |
| Builds | Linux x64/arm64 (deb, rpm, AppImage), Windows x64/arm64 | main, tags, nightly |

All actions are pinned to commit SHAs and workflows run with read-only tokens. The red team / blue team write-up and the exception process: [docs/DEVSECOPS.md](docs/DEVSECOPS.md). Threats: [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md). Reporting a vulnerability: [SECURITY.md](SECURITY.md).

## Encryption

| What | How |
|---|---|
| Secrets (Swytchcode token, agent keys, Gemini key, state key) | OS keyring (Secret Service / Credential Manager) |
| Local state (scan, job, chats, presets, audit log) | XChaCha20-Poly1305 with a 256-bit data key from the OS keychain; each file bound to its purpose and key id; `swytchdrive keys rotate`. Headless: the data key is sealed with an Argon2id passphrase key |
| Reports you share | Hybrid X25519 + ML-KEM-768 ([FIPS 203](https://csrc.nist.gov/pubs/fips/203/final)) via HKDF-SHA256 |
| In transit | Swytchcode CLI (Go) TLS, X25519MLKEM768 key exchange by default. SwytchDrive's own HTTPS (Telegram approvals, a remote agent gateway, object storage) uses rustls on aws-lc-rs with X25519MLKEM768 offered first |

## Documentation

| Doc | For |
|---|---|
| [State](docs/STATE.md) · [Fix log](docs/FIXES.md) | What works today and what broke on the way |
| [HLD](docs/architecture/HLD.md) · [LLD](docs/architecture/LLD.md) | Components, trust boundaries, modules, state machine |
| [API](docs/API.md) | CLI, desktop IPC, Swytchcode calls, agent protocol |
| [Data model](docs/DATA-MODEL.md) | Files, keyring entries, byte layouts |
| [Object storage](docs/OBJECT-STORAGE.md) | Endpoints, AWS roles, encryption, storage classes |
| [UX flows](docs/UX-FLOWS.md) | Screens, edge states, copy rules |
| [Threat model](docs/THREAT-MODEL.md) · [DevSecOps](docs/DEVSECOPS.md) | STRIDE, agent threats, the vulnerability gate |
| [Testing](docs/TESTING.md) · [VM acceptance](docs/VM-ACCEPTANCE.md) | Test layers and the real-run checklist |
| [Server guide](docs/DEPLOY-VM.md) · [Approvals](docs/APPROVALS.md) | The demo launcher, Telegram approvals |
| [Research](docs/RESEARCH.md) | Agent-safety papers, protection principles, post-quantum standards, portability studies |
| [Development plan](docs/PLAN.md) · [Roadmap](docs/ROADMAP.md) | Build order, gap register and done criteria; longer-term phases and gates |
| [Agent and contributor rules](AGENTS.md) | Hard rules, coding standards, tests and the definition of done |

## Roadmap

| Next | Done when |
|---|---|
| Real Drive run on the VM | 3-file copy, then a 10,000-file pilot, verified by hash |
| Agent on the VM | Hermes calls the tools and streams progress in the pinned image |
| Real buckets | S3, R2 and OCI pass the object suite against real accounts |
| Azure Blob, GCS | All object stores in every direction on test data |
| More agents | A conformance suite each gateway must pass (hostile file names, no approval bypass) |
| Hardening | Signed releases, CI fails when a PR loosens a rule, macOS |

Build order and current batch: [docs/PLAN.md](docs/PLAN.md). Longer-term phases with gates: [docs/ROADMAP.md](docs/ROADMAP.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). We follow [Ponytail](https://github.com/DietrichGebert/ponytail): be lazy about the solution, never about reading. Small signed commits, one fix-log entry per fix.

## License

[Apache-2.0](LICENSE) © TTox.Tech
