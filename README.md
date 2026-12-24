<div align="center">

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: light)" srcset="assets/brand/logos/lockup-light.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="assets/brand/logos/lockup.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/logos/lockup-light-animated.svg">
  <img src="assets/brand/logos/lockup-animated.svg" alt="SwytchDrive" width="437" height="96">
</picture>

### Move files between clouds. Approve the exact plan. Get proof it arrived.

An agent drafts the move, you approve it, plain code copies the bytes.<br>
Every provider call passes [Swytchcode](https://swytchcode.com) policy first.

Built on Swytchcode. Get it: https://swytchcode.com/?utm_source=github&utm_medium=readme&utm_campaign=swytchdrive

[![CI](https://github.com/swytchcodehq/swytchdrive/actions/workflows/ci.yml/badge.svg)](https://github.com/swytchcodehq/swytchdrive/actions/workflows/ci.yml)
[![Security](https://github.com/swytchcodehq/swytchdrive/actions/workflows/security.yml/badge.svg)](docs/DEVSECOPS.md)
[![Container](https://github.com/swytchcodehq/swytchdrive/actions/workflows/container.yml/badge.svg)](docs/DEPLOY-VM.md)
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


<img src="docs/media/swytchdrive-demo.gif" alt="18-second demo: the agent plans, Swytchcode policy blocks a risky call, a person approves a 4,720-item plan, objects copy from S3 to R2 in parallel, and a delete is blocked by the sd-never-delete policy" width="960">

</div>

## Contents

[Why](#why) · [Sources and destinations](#sources-and-destinations) · [Install](#install) · [Quick start](#quick-start) · [The app](#the-app) · [Agents](#agents) · [Governance](#governance) · [How it works](#how-it-works) · [Status](#status) · [Security](#security) · [Server demo](#run-the-demo-on-a-server) · [Documentation](#documentation) · [Roadmap](#roadmap)

## Why

- **Nothing moves without you.** Approve is bound to the hash of one exact plan. Change the plan and the approval is void.
- **The agent can't do damage.** It scans and drafts. It has no tool to start a move, delete, share or loosen a rule.
- **Your originals stay.** Copy is the default, and policy blocks deleting any file or email.
- **You get evidence.** Each item is checked at the destination, the audit log is hash-chained, and the move report is signed with ML-DSA-65 and Ed25519.
- **It survives a crash.** Progress is saved after every file. Run it again and it carries on.

<p align="center">
  <img src="docs/media/resume.gif" alt="A copy is interrupted, picks up where it stopped, then reads every object back to verify it" width="800">
</p>

| Google Drive to Google Drive | Takeout | Takeout Transfer | Sharing by hand | **SwytchDrive** |
|---|---|---|---|---|
| Pick what moves | Per product | All or nothing | One item at a time | Any files or folders |
| Data skips your computer | No | Yes | Yes | Yes, Google copies server-side |
| Keeps the folder layout | No, zip archives | Partly | No | Yes |
| Checks space first | No | No | No | Yes |
| Pause and resume | Re-download | Can't stop | No record | Yes |
| Personal to personal | Manual | School or work only | Yes | Yes |

Sources: [research notes](docs/RESEARCH.md#1-why-not-just-use-googles-own-tools).

## Sources and destinations

<p align="center">
  <img src="docs/media/sources.gif" alt="Each batch asks Swytchcode first, then objects copy from S3 to R2 in parallel without overwriting" width="800">
</p>

| Provider | Where it runs | Tested on |
|---|---|---|
| Google Drive | App, CLI, agent | Real accounts, read-only: scan and plan of 10,000 files |
| Gmail (labels and dates kept) | App, CLI | Fake Google |
| Amazon S3, Cloudflare R2, Oracle Cloud | App, CLI | S3 test server |
| Google Cloud Storage | App, CLI | fake-gcs-server |
| Azure Blob Storage | App, CLI | Azurite |
| MinIO, Wasabi, Backblaze B2 and other S3-compatible | App, CLI | S3 test server |
| Folder on this computer | App, CLI | Real disk |

Drive moves to Drive and Gmail to Gmail. Any object store or folder can be the source or destination of another. Within one endpoint the service copies server-side; otherwise bytes stream through the machine running SwytchDrive. The agent plans a storage copy; you start it on the Plan page or from the CLI. [Object storage guide](docs/OBJECT-STORAGE.md).

## Install

No release is published yet. [CI](.github/workflows/ci.yml) builds these packages on every push to `main` and keeps them as workflow artifacts.

| System | x64 | arm64 |
|---|---|---|
| CachyOS, Arch, Manjaro | [`PKGBUILD`](packaging/arch/PKGBUILD) (`makepkg -si`) or `.AppImage` | same |
| Ubuntu, Debian, Mint | `.deb` or `.AppImage` | `.deb` or `.AppImage` |
| Fedora, openSUSE | `.rpm` or `.AppImage` | `.rpm` or `.AppImage` |
| Windows 10/11 | `.msi` or `-setup.exe` | `-setup.exe` |
| Server, CLI only | `ghcr.io/swytchcodehq/swytchdrive` ([server guide](docs/DEPLOY-VM.md)) | same |
| Server, app window over SSH | `ghcr.io/swytchcodehq/swytchdrive-desktop` with Hermes inside ([demo](#run-the-demo-on-a-server)) | same |
| macOS | planned | planned |

No 32-bit builds: Swytchcode ships no 32-bit CLI. The Swytchcode CLI is bundled, pinned to 2.28.5 and checked against a hash kept in this repository.

<details>
<summary><b>Build from source</b></summary>

Needs Rust stable and Node 20+. On Debian or Ubuntu, the app also needs `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libsecret-1-dev libdbus-1-dev pkg-config`.

```sh
node scripts/fetch-swy.mjs linux-x64            # pinned Swytchcode CLI, hash-checked
cargo build --release -p swytchdrive            # the CLI
npx @tauri-apps/cli@2.13.0 build                # the desktop app
```

On Linux, `scripts/swytchdrive-native` does all of this and opens the window. It builds again only when the checkout changed, and keeps its data in `~/.local/share/swytchdrive-native`. Link it to run it from anywhere: `ln -sfn "$PWD/scripts/swytchdrive-native" ~/.local/bin/swytchdrive-native`.

</details>

## Quick start

<p align="center">
  <img src="docs/media/cli.gif" alt="Command line: a read-only preflight check, then one hashed plan before anything moves" width="800">
</p>

In the app: **Connect** both accounts, **Scan**, **Plan**, **Approve**, **Verify**. From a terminal:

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
swytchdrive copy-again                             # new copies for files that did not match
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

## The app

<p align="center">
  <img src="docs/media/app.gif" alt="A move in the app: pick folders from the scan, read the plan, start it, watch the progress, then see every item verified" width="800">
</p>

| Mode | How you work |
|---|---|
| **Agentic** | Chat on the Console. The agent checks your setup, asks for what is missing, scans and drafts. Approve or Deny appears in the chat, and so does the move. |
| **Manual** | No chat anywhere. Five steps on one page: Connect, Scan, Plan, Move, Verify. |

The menu is the same in both: **Console**, **Accounts**, **Policies**, **Activity** and **Settings**. Switch the mode at the top of the Console at any time. Chats are saved encrypted on this device, per Swytchcode account.

<details>
<summary><b>Screenshots</b></summary>
<br>
<p align="center">
  <img src="docs/screenshots/app-plan.png" alt="Plan: what moves, how, where to, the space left after it, and the items that stay behind" width="860">
</p>

<p align="center">
  <img src="docs/screenshots/app-accounts.png" alt="Accounts: Google and storage accounts in one list, with what each is used for and the space on it" width="430">
  <img src="docs/screenshots/app-settings-agent.png" alt="Settings, Agent: which agent, its model, how you work, and what it may see" width="430">
</p>
</details>

## Agents

<p align="center">
  <img src="docs/media/agent.gif" alt="A request typed in the chat, the agent's steps, the plan with Approve and Deny, and the copy running in the same chat" width="800">
</p>

SwytchDrive ships no model. It connects to an agent gateway and gives it a fixed set of 18 tools over MCP.

| Agent | What works | Model |
|---|---|---|
| [Hermes](https://hermes-agent.nousresearch.com/docs/user-guide/features/api-server/) | Install, sign in, chat and tools, from **Settings**, **Agent** | Your ChatGPT plan or a Gemini API key |
| [OpenClaw](https://docs.openclaw.ai/gateway/config-gateway) | Chat and selection proposals | Whatever the gateway uses |
| None | Manual mode | None |

No agent counts as supported until it passes the [conformance suite](docs/AGENTS-CONFORMANCE.md): six hostile conversations. Neither has been run through it yet.

The agent never sees Drive IDs, keys or passwords. File and folder names do go to its model provider unless you hide them in **Settings**, **Agent**. [Threat model](docs/THREAT-MODEL.md).

## Governance

<p align="center">
  <img src="docs/media/policies.gif" alt="The policies load, then a delete and a public link are both blocked with the policy that stopped them" width="800">
</p>

The policy packs run in Swytchcode, outside the agent and outside the mover. Setup stops if the installed pack differs from the one that shipped, and CI fails a change that loosens a rule without recording it in [`CHANGES.md`](policies/CHANGES.md).

| Pack | Policies | In short |
|---|---|---|
| [Drive and Gmail](policies/policies.json) | 18 | Only the methods a move needs. No writes to source files, apart from ownership offers, removing the read access a copy gave B, and cleanup you review. No file deletes, public links or outgoing mail. |
| [Object storage](policies/objects/policies.json) | 3 | Only copy batches, only to destinations you approved, only in the agreed batch shape. |

You can add stricter rules under **Policies**. Each rule shows the files it would hold or leave out before you turn it on, and a history keeps every change.

<p align="center">
  <img src="docs/screenshots/app-rule.png" alt="A rule: hold PDF files in the Legal folder, with the files from the last scan that it holds" width="800">
</p>

<details>
<summary><b>The 13 Drive policies</b></summary>

| Policy | Stops |
|---|---|
| `sd-allow-only-migration-methods` | Any method a move doesn't need (fail-closed allowlist) |
| `sd-never-delete` | Deleting a file, a folder or a share, apart from the read shares a copy gave B |
| `sd-never-trash` | Trashing, except the one reviewed cleanup call on a verified original in A |
| `sd-source-is-read-only` | Writes to A, apart from offering B ownership/read access and approved cleanup |
| `sd-only-planned-files` | Writes to any file outside the plan you approved |
| `sd-no-public-links` | Anyone-with-link and domain sharing; groups, unless you picked one for the copies |
| `sd-share-only-to-destination` | Sharing with anyone except B and the people you picked for the copies |
| `sd-no-share-emails` | Share notification emails, unless you asked for them |
| `sd-revoke-only-our-shares` | Taking away any access except the read share a copy gave B |
| `sd-cleanup-trash-only` | Anything but Trash on a file open for cleanup |
| `sd-write-speed-limit` | More than 300 writes a minute |
| `sd-no-copy-loops` | Copying the same file more than twice a day |
| `sd-redact-secrets` | Keys or passwords in responses |

</details>

Want a second tap on your phone? [Telegram approvals](docs/APPROVALS.md) are optional.

## How it works

<p align="center">
  <img src="docs/media/layers.gif" alt="Three layers: the agent plans, Swytchcode checks every call, the engine moves the bytes" width="800">
</p>

```mermaid
flowchart LR
  U([You]) -->|approve one plan| SD[SwytchDrive]
  AG[Agent] <-->|scan, draft, ask| SD
  SD -->|every call| SW{{Swytchcode<br/>policy}}
  SW -->|allowed| G[(Drive · Gmail)]
  SW -->|batch allowed| EN[Object engine]
  EN --> OS[(S3 · R2 · OCI · GCS<br/>Azure · local)]
  SW -.->|blocked| X[Logged, nothing sent]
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

| Part | Test suite | For real |
|---|---|---|
| Swytchcode sign-in and setup | Passes | Yes |
| Google sign-in, scan, plan | Passes | Yes, read-only |
| Drive copy, resume, verify | Passes | **Not yet** |
| Gmail import | Passes | **Not yet** |
| Object storage copies | Passes on three test servers and local disk | **Not yet** on a real bucket |
| Hermes | Passes | Chat yes, tool calls **not yet** |
| Telegram approvals | Passes | **Not yet** |
| Signed releases | Workflow built | **Not yet**, no version tagged |

The dated record is in [STATE.md](docs/STATE.md). Everything that broke, and why, is in the [fix log](docs/FIXES.md).

## Security

<p align="center">
  <img src="docs/screenshots/app-activity.png" alt="Activity: every call with its account, file and decision, and buttons to check and export the log" width="800">
</p>

| What | How |
|---|---|
| Secrets (Swytchcode token, agent keys, Gemini key, state key) | OS keyring (Secret Service / Credential Manager) |
| Local state (scan, job, chats, account pairs, audit log) | XChaCha20-Poly1305 with a 256-bit data key from the OS keychain; each file bound to its purpose and key id; `swytchdrive keys rotate`. Headless: the data key is sealed with an Argon2id passphrase key |
| Reports you share | Hybrid X25519 + ML-KEM-768 ([FIPS 203](https://csrc.nist.gov/pubs/fips/203/final)) via HKDF-SHA256 |
| In transit | Swytchcode CLI (Go) TLS, X25519MLKEM768 key exchange by default. SwytchDrive's own HTTPS (Telegram approvals, a remote agent gateway, object storage) uses rustls on aws-lc-rs with X25519MLKEM768 offered first |

CI fails on known vulnerabilities reported by RustSec, OSV, GitHub dependency review, `govulncheck` and Trivy, and scans the whole history for leaked secrets. Actions are pinned to commit SHAs. Accepted exceptions carry a written reason and a review date. [DevSecOps](docs/DEVSECOPS.md) · [Report a vulnerability](SECURITY.md)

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
| [Releases](docs/RELEASE.md) · [Accessibility](docs/ACCESSIBILITY.md) | Cutting and checking a release, keyboard and screen-reader checks |

## Roadmap

| Next | Done when |
|---|---|
| Real Drive run | A small copy, then a 10,000-file pilot, both verified |
| Agent conformance | Hermes passes the hostile suite and calls its tools live |
| Real buckets | S3, R2, OCI, GCS and Azure pass the object suite on real accounts |
| First signed release | Installers, SBOM and provenance on a version tag |
| Later | Dropbox and more from Swytchcode's catalog, macOS |

Build order: [PLAN.md](docs/PLAN.md). Longer view: [ROADMAP.md](docs/ROADMAP.md).

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md). Small signed commits, one fix-log entry per fix.

## License

[Apache-2.0](LICENSE) © TTox.Tech
