<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/logos/lockup-light.svg">
  <img src="assets/brand/logos/lockup.svg" alt="SwytchDrive" width="291" height="64">
</picture>

# swytch/drive

**Move your files from one cloud account to another. You pick what moves, and every call is checked by [Swytchcode](https://swytchcode.com).**

by [TTox.Tech](https://ttox.tech)

[![CI](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/ci.yml/badge.svg)](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/ci.yml)
[![Security](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/security.yml/badge.svg)](docs/DEVSECOPS.md)
[![Container](https://github.com/TTox-Tech/SwytchDrive/actions/workflows/container.yml/badge.svg)](docs/DEPLOY-VM.md)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-161614?labelColor=F29424)](LICENSE)
[![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-F29424?labelColor=161614)](#status)
[![Platforms](https://img.shields.io/badge/linux%20%7C%20windows-x64%20%7C%20arm64-161614?labelColor=333)](#install)
[![Rust](https://img.shields.io/badge/Rust-2021-161614?logo=rust&labelColor=333)](Cargo.toml)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-161614?logo=tauri&labelColor=333)](app/src-tauri/tauri.conf.json)
[![Post-quantum](https://img.shields.io/badge/crypto-X25519%20%2B%20ML--KEM--768-161614?labelColor=333)](docs/architecture/LLD.md#9-vault-encryption)
[![Governed by Swytchcode](https://img.shields.io/badge/governed%20by-Swytchcode-F29424?labelColor=161614)](policies/policies.json)

</div>

> **Pre-alpha.** The code runs end to end against a fake Google and a fake Swytchcode. It has not yet moved a real file. See [Status](#status).

## Contents

- [Why](#why)
- [What it does](#what-it-does)
- [How it works](#how-it-works)
- [Status](#status)
- [Install](#install)
- [Quick start](#quick-start)
- [Safety rules](#safety-rules)
- [Pair your assistant](#pair-your-assistant)
- [Encryption](#encryption)
- [Documentation](#documentation)
- [Research](#research)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

## Why

Google lets you download your data, but not move a chosen part of it from one personal account into another.

| | Google Takeout | Takeout Transfer | Drive "share" by hand | **SwytchDrive** |
|---|---|---|---|---|
| Pick what moves | Product level only | No, all or nothing | One item at a time | Any files or folders |
| Data passes through your PC | Yes (download, then upload again) | No | No | No (Drive to Drive) |
| Keeps folder layout in B | No (zip archives) | Partly | No | Yes |
| Checks space in B first | No | No | No | Yes |
| Pause and resume | Re-download (5 downloads, about 7-day expiry) | Can't stop once started | No record | Saved after every file |
| Personal → personal accounts | Manual | School/work accounts only | Yes | Yes |
| Guardrails on every call | — | — | — | Swytchcode rule pack |

Sources and details: [docs/RESEARCH.md](docs/RESEARCH.md#1-why-not-just-use-googles-own-tools).

## What it does

| Step | Screen | What happens |
|---|---|---|
| 01 | Setup | Sign in with Swytchcode in your browser. A saved API key takes precedence. |
| 02 | Accounts | Type A's and B's email, sign in with Google in your browser; a wrong account is refused; storage shown for both |
| 03 | Pick | Tick files and folders; a meter shows whether they fit in B; optionally ask your assistant |
| 04 | Review | Counts, skips (shortcuts, files you can't copy), mode: transfer ownership or copy |
| 05 | Move | Google moves the files server-side; a live log; receipts for anything Swytchcode blocked |
| 06 | Check | Re-reads B and confirms each file arrived and is owned by B |

Optional cleanup moves reviewed groups of verified originals in A to Trash. It defaults to off. Leave it off during testing. No permanent deletion is offered.

## How it works

```mermaid
flowchart LR
  U([You]) --> SD[SwytchDrive<br/>app or CLI]
  AS[Your assistant<br/>Hermes · OpenClaw · ZeroClaw] -. suggests ids only .-> SD
  SD -->|every call| SW[Swytchcode<br/>rules + keys]
  SW --> G[(Google)]
  G --- A[(Account A)]
  G --- B[(Account B)]
  A == files move inside Google ==> B
```

Full design: [HLD](docs/architecture/HLD.md) · [LLD](docs/architecture/LLD.md).

## Status

Start with the [VM acceptance checklist](docs/VM-ACCEPTANCE.md), [current state](docs/STATE.md) and [fix history](docs/FIXES.md). Use disposable accounts only.

| Part | Code | Tested against fakes | Tested for real |
|---|---|---|---|
| Desktop app and CLI | Yes | Yes | Linux UI only |
| Google sign-in via Swytchcode | Yes | Yes | No |
| Drive move (transfer + copy), resume, verify | Yes | Yes | No |
| Swytchcode rule pack | Yes | Yes | No (field names unverified) |
| Local encryption, post-quantum sealed reports | Yes | Yes (unit tests) | Yes |
| Assistant: Hermes, OpenClaw | Yes | Yes (unit tests) | No |
| Assistant: ZeroClaw pairing | No | | |
| Gmail import and optional Drive cleanup | Yes | Yes | Pending |
| Object storage preview: S3, R2, OCI, S3-compatible, local disk ([guide](docs/OBJECT-STORAGE.md)) | Yes (CLI) | Yes (S3 test server) | No |
| Dropbox, Notion | No | | |
| Signed releases, macOS | No | | |

Before v1.0 we run the [real-account acceptance test](docs/TESTING.md#5-real-account-acceptance).

## Install

| System | x64 | arm64 |
|---|---|---|
| CachyOS, Arch, Manjaro | [`PKGBUILD`](packaging/arch/PKGBUILD) (`makepkg -si`) or `.AppImage` | same |
| Ubuntu, Debian, Mint | `.deb` or `.AppImage` | `.deb` or `.AppImage` |
| Fedora, openSUSE | `.rpm` or `.AppImage` | `.rpm` or `.AppImage` |
| Windows 10/11 | `.msi` or `-setup.exe` | `-setup.exe` |
| Server over SSH (no desktop) | container: `ghcr.io/ttox-tech/swytchdrive`, see [server guide](docs/DEPLOY-VM.md) | same |
| Server over SSH, app window on your PC or Pi | container: `ghcr.io/ttox-tech/swytchdrive-desktop`, viewed over an SSH tunnel, see [server guide](docs/DEPLOY-VM.md#desktop-window-from-the-server) | same |
| macOS | planned | planned |

Builds come from [CI](.github/workflows/ci.yml). No 32-bit builds, because Swytchcode ships no 32-bit CLI. The Swytchcode CLI is bundled (pinned 2.28.5, hash-checked).

AppImage: `chmod +x SwytchDrive_*.AppImage && ./SwytchDrive_*.AppImage`

## Quick start

```sh
swytchdrive login                                  # browser sign-in
swytchdrive setup                                  # private Swytchcode project + rule pack
swytchdrive connect source --email a@gmail.com     # browser opens; must be this account
swytchdrive connect dest   --email b@gmail.com
swytchdrive status                                 # storage on both sides
swytchdrive reset                                  # start fresh: sign both Google accounts out
swytchdrive scan && swytchdrive ls                 # read-only
swytchdrive plan --select <id> --select <id>       # checks the fit; changes nothing
swytchdrive move                                   # Ctrl-C pauses; run again to resume
swytchdrive verify
```

All commands: [docs/API.md](docs/API.md#1-cli).

## Safety rules

The table describes the bundled policy pack. Verify the effective workspace policy separately before running a migration.

| Rule | Stops |
|---|---|
| Allow only 9 migration methods; deny everything else | Any call the mover doesn't need |
| Never delete | Any `DELETE` |
| Trash only for approved cleanup | Setting `trashed: true`, except A trashing the one reviewed, verified original open in `cleanup_files.txt` |
| Cleanup file is trash-only | Any other write to a file open for cleanup |
| No public links | Sharing with anyone-with-link, a domain or a group |
| Share only with B | Sharing with any other email |
| Speed limit | More than 300 writes per minute |
| No copy loops | Copying the same file more than twice a day |
| Redact secrets | Keys or passwords in responses |

Threat model: [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).

## Pair your assistant

Choose **None** to use SwytchDrive without an assistant. On a native Linux desktop, select Hermes in Setup or Settings → Assistant. **Install Hermes** asks for desktop confirmation via KDialog or Zenity before running the upstream stable installer. Output is kept in `assistant-install.log` in the data folder. Review the installer permissions. Existing installations are left alone. See [installation limits](docs/TESTING.md#assistant-installation).

**Sign in with ChatGPT** opens the official browser flow through Hermes. For new connections the app creates a dedicated profile and starts a loopback gateway with a random key stored in the local vault. Choose **Test saved connection** and save your preference. **Stop Hermes** stops the gateway the app started; closing the app stops it too. Existing gateways can use **Connection details & gateway key**. Do not paste your ChatGPT password or browser code there. In containers, localhost means the container. Native installation and browser setup are unavailable in the demo container.

**Gemini instead of ChatGPT.** Paste a Google AI Studio key under **Use Gemini key** and restart Hermes. The managed profile then uses the `gemini` provider with `gemini-3.8-flash`; tools and approvals stay the same. The key lives in the OS keychain and is passed only to the gateway process, never written to the profile. **Forget Gemini key** switches back to the ChatGPT sign-in.

Ask Hermes to check both accounts or preview copying everything from A to B. The app checks both connections, local rules and write lists. A full preview asks before it scans A, then scans A and applies local restrictions independently of your Inventory overrides. It saves no job. Review Inventory and build a plan before approving a move. A saved plan alone conveys no approval.

Use a separate agent profile with tools disabled. A cloud model behind a local gateway may receive your selection request, scan names, temporary references, folder hierarchy and sizes. Chat sends recent messages, job counts and rule status. Rule drafting sends your instructions. Check its privacy and billing settings first. Review proposed IDs before applying them.

| Assistant | Runs | Pairing | Status |
|---|---|---|---|
| [Hermes](https://hermes-agent.nousresearch.com/docs/user-guide/features/api-server/) | app loopback, port 8642 | API server key | built |
| [OpenClaw](https://docs.openclaw.ai/gateway/config-gateway) | app loopback, port 18789 | gateway token, enable Chat Completions | built |
| [ZeroClaw](https://www.zeroclaw.com/) | your PC | pairing code | next |
| [Instinct](https://instinct.com/) | cloud | no public API yet | waiting |

## Encryption

| What | How |
|---|---|
| Secrets (Swytchcode token, assistant keys, state key) | OS keyring (Secret Service / Credential Manager) |
| Local state (scan, job) | XChaCha20-Poly1305, 256-bit key; Argon2id passphrase mode for headless machines |
| Reports you share | Hybrid X25519 + ML-KEM-768 ([FIPS 203](https://csrc.nist.gov/pubs/fips/203/final)) via HKDF-SHA256 |
| In transit | Swytchcode CLI (Go) TLS with X25519MLKEM768 key exchange by default |

## Documentation

| Doc | For |
|---|---|
| [HLD](docs/architecture/HLD.md) | Components, flows, trust boundaries, decisions |
| [LLD](docs/architecture/LLD.md) | Modules, types, state machine, algorithms |
| [API spec](docs/API.md) | CLI, desktop IPC, Swytchcode calls, assistant protocol |
| [Data model](docs/DATA-MODEL.md) | Files, keyring entries, byte layouts, job schema |
| [UX flows](docs/UX-FLOWS.md) | Wireframes, edge states, copy rules |
| [Threat model](docs/THREAT-MODEL.md) | STRIDE, agent threats, residual risks |
| [Testing](docs/TESTING.md) | Unit, fakes, e2e, real-account acceptance, CI |
| [DevSecOps](docs/DEVSECOPS.md) | Red team / blue team, the five-source vulnerability gate |
| [Server guide](docs/DEPLOY-VM.md) | Run the CLI, or the app window, in a container on a VM over SSH |
| [Approvals](docs/APPROVALS.md) | Approve each move on your phone with your own Telegram bot (free) |
| [Research](docs/RESEARCH.md) | Papers and standards behind the design |
| [Roadmap](docs/ROADMAP.md) | More sources, more Swytchcode features |
| [Contributing](CONTRIBUTING.md) · [Agents](AGENTS.md) · [Security](SECURITY.md) | Working on the code |

## Research

The design follows published work on agent safety (indirect prompt injection, ToolEmu, AgentDojo, CaMeL), classic protection principles (Saltzer and Schroeder), post-quantum standards (FIPS 203, X-Wing) and data-portability studies (PoPETs 2021, ACSAC 2024). See [docs/RESEARCH.md](docs/RESEARCH.md).

## Roadmap

Google Drive → Gmail → Dropbox and Notion → signed releases, approvals and macOS. Details: [docs/ROADMAP.md](docs/ROADMAP.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). We follow [Ponytail](https://github.com/DietrichGebert/ponytail): be lazy about the solution, never about reading.

## License

[Apache-2.0](LICENSE) © TTox.Tech
