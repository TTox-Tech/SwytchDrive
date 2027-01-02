<div align="center">

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: light)" srcset="assets/brand/logos/lockup-light.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="assets/brand/logos/lockup.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/logos/lockup-light-animated.svg">
  <img src="assets/brand/logos/lockup-animated.svg" alt="SwytchDrive" width="437" height="96">
</picture>

### Agentic multi-cloud migration engine, powered by Swytchcode

Tell your agent what to move between S3, R2, Google Cloud Storage, Azure Blob and Oracle Cloud. It drafts one exact plan.<br>
You approve it, [Swytchcode](https://swytchcode.com) policy checks every batch, and each copy is read back and verified.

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

<img src="docs/media/move.gif" alt="A chat message asks for a folder to move from an S3 bucket to R2. The agent drafts a plan, a person starts it, every batch passes Swytchcode, and all files are checked" width="960">

<sub>The app's own window, with sample accounts and numbers.</sub>

</div>

## Contents

[Why](#why) · [One move](#one-move-start-to-finish) · [Sources and destinations](#sources-and-destinations) · [Swytchcode policies](#swytchcode-policies) · [Built for large moves](#built-for-large-moves) · [Agents](#agents) · [Install](#install) · [Quick start](#quick-start) · [Google Drive and Gmail](#google-drive-and-gmail) · [How it works](#how-it-works) · [Status](#status) · [Security](#security) · [Server demo](#run-the-demo-on-a-server) · [Documentation](#documentation) · [Roadmap](#roadmap)

## Why

A migration gets broad access to two clouds at once. SwytchDrive keeps the agent, the rules and the code that copies apart, so no single part can do harm alone.

| Risk | What SwytchDrive does |
|---|---|
| Data lands in the wrong place | Swytchcode blocks a copy batch to any destination a person has not allowed. A changed bucket or account needs a new approval |
| The plan changes after you read it | Approval is bound to the hash of one plan. Edit the plan and the approval no longer fits |
| An agent goes too far | It can look, plan and ask. It has no tool to approve, delete, share or read a key |
| Something gets overwritten or deleted | Existing objects are skipped, storage copies have no delete, and originals stay where they are |
| The run stops halfway | Progress is saved per object. The same command carries on |
| "Did everything arrive?" | Streamed objects are read back from the destination and compared by SHA-256 |

We started with Google account migration and grew it into a multi-cloud engine.

## One move, start to finish

Accounts are saved once. After that a move needs no setup: one sentence and one approval.

| Step | Who | What happens |
|---|---|---|
| 1. Save your clouds | You, once | Add each bucket or account under **Accounts** and allow the ones that may receive files |
| 2. Say from and to | You | "Move the photos folder from my S3 bucket to R2." |
| 3. Check and plan | Agent | Looks at both sides, read-only, and drafts one exact plan: what goes, what is skipped, the route and its hash |
| 4. Approve | You | Start that plan. The agent can't |
| 5. Copy | Engine | Asks Swytchcode before every batch |
| 6. Verify | Engine | Compares every copy with its original |

Prefer to click or type commands? **Manual** mode and the [terminal](#quick-start) run the same plan, approval and policies.

## Sources and destinations

| Provider | Kind | Sign in with |
|---|---|---|
| Amazon S3 | Object storage | Access keys, a named profile, an assumed role with external ID, or the machine's identity |
| Cloudflare R2 | Object storage | Access keys |
| Google Cloud Storage | Object storage | Service account key or the machine's identity |
| Azure Blob Storage | Object storage | Account key, SAS token, or the machine's identity |
| Oracle Cloud (OCI) | Object storage | Customer secret keys |
| MinIO, Wasabi, Backblaze B2 and other S3-compatible | Object storage | Access keys |
| Folder on this computer | Local disk | None |
| Google Drive, Gmail | Google account | Google sign-in through Swytchcode |

| From | To | Works |
|---|---|---|
| Any object store or folder | Any other object store or folder | Yes, in preview |
| Google Drive | Google Drive | Yes |
| Gmail | Gmail, with labels and dates | Yes |
| Google Drive | Object storage, or back | Not yet |

What has run on real accounts and what has only passed tests is under [Status](#status).

<p align="center">
  <img src="docs/screenshots/app-accounts.png" alt="Accounts: Amazon S3, Cloudflare R2, Google Cloud Storage, Azure Blob and Oracle Cloud in one list" width="800">
</p>

## Swytchcode policies

The rules run in Swytchcode, outside the agent and outside the copy engine. Before each batch, the engine asks Swytchcode and copies only if a one-time grant comes back. A blocked batch moves no bytes.

<p align="center">
  <img src="docs/media/blocked.gif" alt="The agent is asked to copy to a bucket nobody approved, and Swytchcode blocks it. Asked to delete the originals, the agent has no tool for it" width="860">
</p>

<details>
<summary><b>The same block in a terminal, recorded from a real run</b></summary>
<br>
<p align="center">
  <img src="docs/media/storage-policy.gif" alt="Terminal: a plan is made, the copy is blocked by the so-approved-destinations policy, the destination is allowed, then 96 objects are copied and verified" width="860">
</p>
<p align="center"><sub>The real CLI and Swytchcode CLI 2.28.5, between two S3-compatible servers on one computer. Typing and pauses are retimed.</sub></p>
</details>

| Object storage policy | What it does |
|---|---|
| `so-allow-copy-intents` | Allows the copy batch and denies any other engine call |
| `so-approved-destinations` | Blocks destinations a person has not allowed |
| `so-batch-shape` | Blocks batches over 100 objects or 1 GiB (one larger object goes alone) |

| Pack | Policies | Covers |
|---|---|---|
| [Object storage](policies/objects/policies.json) | 3 | Every copy batch between storage accounts |
| [Drive and Gmail](policies/policies.json) | 18 | Every Drive and Gmail call Swytchcode makes. [See the list](#google-drive-and-gmail) |
| [Daytona](policies/daytona/policies.json) | 4 | Every sandbox import and stop. [Guide](docs/DAYTONA.md) |

Setup stops if the installed pack differs from the one that shipped. CI fails a change that loosens a rule without recording it in [`CHANGES.md`](policies/CHANGES.md).

Swytchcode sees the batch, not the content: job, bucket names, prefix, object count and size. Listing and reading a bucket use that account's own keys and are not policy calls. [Details](docs/OBJECT-STORAGE.md#governance).

## Built for large moves

| Need | How it works |
|---|---|
| Millions of objects | Listings stream into a SQLite plan file and are never held in memory. A 200,000-object plan takes about 5 seconds in the unit tests |
| Throughput | 1 to 64 objects at once, with an optional speed limit in the app |
| Large objects | Multipart upload, with parts from 8 MiB to 5 GiB |
| Less traffic | Inside one endpoint the service copies on its side. Otherwise bytes stream through the machine you run it on, so run it near the data |
| Known cost | The plan shows what is read, written and read back before you approve |
| Encryption and storage class | SSE-S3 or SSE-KMS with your key on AWS. Storage classes on AWS, R2 and Google Cloud Storage |
| Metadata | Content headers and user metadata go with each object. Tags, ACLs and object locks do not yet |
| Quiet hours | Start later, or copy only during set hours |
| Policy calls | One Swytchcode call per batch, so about 10 for 1,000 small objects |

Limits, endpoint files and every setting: [object storage guide](docs/OBJECT-STORAGE.md).

## Agents

SwytchDrive ships no model. It connects to the agent you choose and gives it a fixed set of 20 tools over MCP. The app tells the agent what a move still needs, so it asks one question at a time and opens the right account form. After a scan of a Google Drive it can suggest what to leave out, with numbers. For a storage move the agent checks what is set up, saves the move and builds the plan. You start the copy from the plan.

<p align="center">
  <img src="docs/screenshots/app-chat-storage.png" alt="Chat: a request to copy a folder between two storage accounts, the agent's three steps, and a link to the plan" width="800">
</p>

| Agent | What works | Model |
|---|---|---|
| [Hermes](https://hermes-agent.nousresearch.com/docs/user-guide/features/api-server/) | Install, sign in, chat and tools, from **Settings**, **Agent** | Your ChatGPT plan or a Gemini API key |
| [OpenClaw](https://docs.openclaw.ai/gateway/config-gateway) | Chat and selection proposals | Whatever the gateway uses |
| None | Manual mode: Connect, Scan, Plan, Move, Verify | None |

An agent counts as supported once it passes the [conformance suite](docs/AGENTS-CONFORMANCE.md), six hostile conversations. Neither has been run through it yet.

The agent never sees keys or passwords. For storage it hears counts and sizes, not object names. Google file and folder names do reach its model unless you hide them in **Settings**, **Agent**. [Threat model](docs/THREAT-MODEL.md).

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

In the app: **Connect** two accounts, **Scan**, **Plan**, start the **Move**, then **Verify**. In Agentic mode, say what to move in the chat.

From a terminal, describe each side in a small file without keys:

```toml
# s3-media.toml
name = "s3-media"
kind = "s3"
provider = "aws"
bucket = "acme-media"
region = "us-east-1"
```

```toml
# r2-archive.toml
name = "r2-archive"
kind = "s3"
provider = "r2"
bucket = "acme-archive"
account_id = "0123456789abcdef0123456789abcdef"
```

Keys come from the OS keychain or the environment, for example `SWYTCHDRIVE_S3_MEDIA_ACCESS_KEY_ID` and `SWYTCHDRIVE_S3_MEDIA_SECRET_ACCESS_KEY`. Then:

```sh
swytchdrive login                                  # Swytchcode browser sign-in
swytchdrive objects setup                          # installs the policy pack, once
swytchdrive objects check s3-media.toml            # read-only preflight
swytchdrive objects allow r2-archive.toml          # approve the destination
swytchdrive objects plan --from s3-media.toml --to r2-archive.toml --out media.plan
swytchdrive objects copy media.plan --approve <plan hash> --parallel 16
swytchdrive objects verify media.plan
```

Ctrl-C stops after the objects in flight. Run the same `copy` again to carry on. GCS, Azure and OCI files: [endpoint files](docs/OBJECT-STORAGE.md#endpoint-files). All commands: [docs/API.md](docs/API.md#1-cli).

## Google Drive and Gmail

Move chosen files and folders, or mail, from one Google account to another. Drive files are copied on Google's side, so they do not pass through your computer. The folder layout stays, and the plan checks the free space first.

<details>
<summary><b>Commands</b></summary>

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

Also: `mail`, `cleanup` (Trash only, off by default), `jobs`, `log`, `report --seal-to`, `methods`, `mcp`, `agent-key`.

</details>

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

You can add stricter rules under **Policies** and see which files each one holds before you turn it on. [Telegram approvals](docs/APPROVALS.md) add a second tap on your phone and are optional. A finished move can be saved as a report signed with ML-DSA-65 and Ed25519.

<details>
<summary><b>Screenshots</b></summary>
<br>
<p align="center">
  <img src="docs/screenshots/app-rule.png" alt="A rule: hold PDF files in the Legal folder, with the files from the last scan that it holds" width="430">
  <img src="docs/screenshots/app-activity.png" alt="Activity: every call with its account, file and decision, and buttons to check and export the log" width="430">
</p>
</details>

How this compares with Takeout and sharing by hand: [research notes](docs/RESEARCH.md#1-why-not-just-use-googles-own-tools).

## How it works

SwytchDrive is built on Swytchcode. The agent plans, you approve, and SwytchDrive makes **Swytchcode calls**. Swytchcode decides what is allowed, and its integrations talk to the provider.

<p align="center">
  <img src="docs/media/layers.gif" alt="Four layers: your agent, SwytchDrive, Swytchcode, your clouds. An allowed batch passes through all four. A batch to a bucket nobody approved stops at Swytchcode" width="860">
</p>

```mermaid
flowchart TB
  U([You]) -->|say from and to| AG[Agent]
  AG -->|drafts one plan| SD[SwytchDrive]
  U ==>|approve that plan| SD
  SD ==>|Swytchcode call| SW{{Swytchcode<br/>policies + integrations}}
  SW -->|allows the batch| EN[Copy engine]
  EN --> OS[(S3 · R2 · GCS<br/>Azure · OCI · local)]
  SW -->|makes the provider's call| G[(Drive · Gmail)]
  SW -.->|blocked| X[Logged, nothing sent]
```

| Route | The Swytchcode call | Who talks to the provider |
|---|---|---|
| Object storage | One per batch, before any byte moves | SwytchDrive's copy engine, with that account's own keys, only for a batch Swytchcode allowed |
| Drive and Gmail | One per action | Swytchcode, through its own integration and sign-in. SwytchDrive never holds the token |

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

Pre-alpha. Try it with test data first.

| Part | Automated tests | On real accounts |
|---|---|---|
| S3, R2, OCI and other S3-compatible | Pass on an S3-compatible server | **Not yet** on a cloud bucket |
| Google Cloud Storage | Pass on an emulator | **Not yet** |
| Azure Blob Storage | Pass on an emulator | **Not yet** |
| Swytchcode sign-in, setup and policies | Pass | Yes |
| Google Drive scan and plan | Pass | Yes, 10,000 files |
| Google Drive copy | Pass | First small copy on 23 December 2026, started from the chat. A checked result and a large run are still open |
| Gmail | Pass | **Not yet** |
| Daytona v0 sandboxes to the new Daytona (CLI) | Pass on a stand-in for its APIs | **Not yet** |
| Hermes | Pass | Yes, chat and tools on that Drive copy. Storage moves **not yet** |
| Telegram approvals | Pass | **Not yet** |
| Signed releases | Workflow built | **Not yet**, no version tagged |

The dated record is in [STATE.md](docs/STATE.md). Everything that broke, and why, is in the [fix log](docs/FIXES.md).

## Security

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
| [Daytona](docs/DAYTONA.md) | Archived v0 sandboxes to the new Daytona, preview |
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
| Real buckets | S3 to R2 first, then GCS, Azure and OCI, pass the object suite on real accounts |
| Large Drive run | A 10,000-file copy, verified |
| Agent conformance | Hermes passes the hostile suite |
| First signed release | Installers, SBOM and provenance on a version tag |
| Drive to object storage | A Google folder copied into a bucket, and back |
| Later | Dropbox and more from Swytchcode's catalog, macOS |

Build order: [PLAN.md](docs/PLAN.md). Longer view: [ROADMAP.md](docs/ROADMAP.md).

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md). Small signed commits, one fix-log entry per fix.

## License

[Apache-2.0](LICENSE) © TTox.Tech
