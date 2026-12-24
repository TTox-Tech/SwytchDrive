# High-level design (HLD)

SwytchDrive is a local desktop app and CLI. It is an agentic migration engine built on Swytchcode: an agent drafts the plan for a move between two clouds, a person approves it, and SwytchDrive carries it out through Swytchcode calls. Swytchcode checks each call against a policy pack. For Drive and Gmail it then makes the provider's call through its own integration and sign-in. For object storage it allows or blocks each copy batch, and the engine moves the bytes with keys from this computer's keychain. The agent can look, plan and ask. It can't approve, delete, share or read a key.

Status: pre-alpha. Object storage (S3, R2, OCI, GCS, Azure) and Google accounts are built. What has run on real accounts is in the [README status](../../README.md#status).

## Contents

- [1. Goals and non-goals](#1-goals-and-non-goals)
- [2. System context](#2-system-context)
- [3. Containers](#3-containers)
- [4. Main flow](#4-main-flow)
- [5. Trust boundaries](#5-trust-boundaries)
- [6. Quality attributes](#6-quality-attributes)
- [7. Deployment and packaging](#7-deployment-and-packaging)
- [8. Extending to more sources](#8-extending-to-more-sources)
- [9. Key decisions](#9-key-decisions)

## 1. Goals and non-goals

| Goals | Non-goals (v1) |
|---|---|
| Move a chosen set of files from A to B, keeping folder layout | Two-way sync or ongoing backup |
| Show before starting whether it fits in B | Deleting from A (the user does it after checking) |
| Survive crashes, sleep and network loss, and resume | Running as a hosted service |
| Every provider call is checked by Swytchcode rules | Holding provider tokens in the app |
| An agent that looks, plans and asks | An agent that approves, shares or deletes |
| Linux and Windows on x64 and arm64, then macOS | 32-bit builds (Swytchcode ships none) |

## 2. System context

```mermaid
flowchart LR
  U([You]) -->|say from and to| AG[Agent on your PC<br/>Hermes, OpenClaw, ZeroClaw]
  AG -->|18 MCP tools: look, plan, ask| SD[SwytchDrive<br/>desktop app or CLI]
  U ==>|approve one plan| SD
  SD ==>|Swytchcode call| SW{{Swytchcode CLI<br/>policies + integrations}}
  SW -->|allows the batch| EN[Copy engine]
  EN --> OS[(S3, R2, GCS,<br/>Azure, OCI)]
  SW -->|makes the provider's call| G[(Drive, Gmail)]
  SW -.->|sign-in links, account| SWC[(Swytchcode service)]
```

SwytchDrive has no direct path to Drive or Gmail: it makes a Swytchcode call, and Swytchcode calls the provider. On that route files never pass through the user's machine, because the provider copies them inside its own servers. Storage objects stream through the machine that runs the engine, unless both sides are on one endpoint. Listing and reading a bucket use that account's own keys and are not policy calls.

## 3. Containers

| Container | Tech | Responsibility | Holds secrets? |
|---|---|---|---|
| Desktop UI | Tauri 2 webview, plain HTML/JS, strict CSP | Six screens: key, accounts, pick, review, move, check | No |
| App shell | Rust (`app/src-tauri`) | Tauri commands, runs the mover on a thread, sends progress events | No |
| CLI | Rust (`crates/cli`, `clap`) | The same features as the app, scriptable | No |
| Core | Rust (`crates/core`) | Plan, mover, verify, vault, assistant client, Swytchcode wrapper | Reads keys from the OS keyring only |
| Swytchcode CLI | Go binary `swy`, pinned 2.28.5, checked against its sha512 | Allowlist, policies, auth, the actual HTTP calls | Yes: provider tokens in `~/.swytchcode/credentials.db` |
| OS keyring | Secret Service (GNOME Keyring or KWallet), Windows Credential Manager | Swytchcode token, local state key, assistant keys, recipient key | Yes |
| Copy engine | Rust (`crates/objects`, Apache OpenDAL) | Storage listings, plan file, parallel copy, SHA-256 verify. Asks Swytchcode before each batch | Reads keys from the OS keyring only |
| Agent (optional) | Hermes, OpenClaw or ZeroClaw on 127.0.0.1, with SwytchDrive's MCP tools | Turns "move the photos folder to R2" into a plan | Its own model keys |

## 4. Main flow

Accounts are saved once. A storage move from the chat:

```mermaid
sequenceDiagram
  actor U as You
  participant AG as Agent
  participant App as SwytchDrive
  participant S as Swytchcode
  participant P as Clouds
  U->>AG: Move the photos folder from my S3 bucket to R2
  AG->>App: draft_spec, plan_from_spec
  App->>P: list both sides (read-only)
  App-->>U: one plan: what goes, what is skipped, route, hash
  U->>App: start this plan
  loop each batch, up to 100 objects or 1 GiB
    App->>S: copy_batch intent
    alt allowed
      S-->>App: allowed
      App->>P: copy the batch, never overwrite
    else blocked
      S-->>App: policy and reason, nothing copied
    end
  end
  App->>P: read back and compare SHA-256
  App-->>U: N of N verified
```

A Drive move uses the same plan and approval. Here Swytchcode makes the provider's calls:

```mermaid
sequenceDiagram
  actor U as You
  participant App as SwytchDrive
  participant S as Swytchcode
  participant G as Drive
  U->>App: email for A, Connect
  App->>S: auth connect google-drive --tenant source
  S-->>App: one-time sign-in link (10 min)
  App->>U: opens browser
  U->>G: signs in, allows Drive
  G-->>S: token for A
  App->>S: about.get as source
  S->>G: about.get
  G-->>App: email + storage (must match what you typed)
  Note over App: same for B (tenant dest)
  App->>S: files.list as source (paged)
  App->>U: tree with sizes, fit meter for B
  U->>App: pick, Review, Move
  loop each item, state saved after every step
    App->>S: permissions.create (B as pending owner) as source
    App->>S: permissions.update (accept owner) as dest
    App->>S: files.update (add parent in B) as dest
    S->>G: each of these calls, if the policy allows it
  end
  App->>S: files.get as dest (verify owner)
  App-->>U: N of N verified
```

## 5. Trust boundaries

```mermaid
flowchart TB
  subgraph PC[Your PC: trusted]
    subgraph UI[Webview: untrusted text shown]
      W[Screens]
    end
    R[Rust core and mover]
    K[(OS keyring)]
    S[Swytchcode CLI + local credentials]
    AS[Agent: untrusted output]
  end
  G[(Clouds: data partly untrusted, such as file names)]
  W <-->|Tauri IPC, allowlisted commands| R
  R --> K
  R -->|argv only, no shell| S
  AS -. tool calls, validated .-> R
  S <-->|provider calls, TLS, X25519MLKEM768| G
  R <-->|storage bytes for allowed batches, TLS| G
```

Full analysis: [THREAT-MODEL.md](../THREAT-MODEL.md).

## 6. Quality attributes

| Attribute | Target | How |
|---|---|---|
| Safety | No data loss, nothing deleted | No delete code path; `sd-never-delete` and `sd-never-trash` rules; optional cleanup moves only verified, rechecked originals to Trash after a per-group approval |
| Resumability | Resume after crash without duplicates | Job saved atomically after every sub-step; folder map rebuilt each step; copy-loop rule |
| Throughput | About 200 GB of mixed files in about 2 days | Server-side operations; 300 writes per minute cap; file count matters more than GB |
| Privacy | No file names leave the PC except to Google and the user's own assistant | Swytchcode telemetry off; assistant must be on loopback |
| Portability | Linux and Windows on x64 and arm64 | Tauri 2; CI matrix with native runners |
| Accessibility | Keyboard and screen reader usable | Real buttons, inputs and labels; 4.5:1 contrast |

## 7. Deployment and packaging

| Target | Package | Built by |
|---|---|---|
| Linux x64 and arm64 | `.deb`, `.rpm`, `.AppImage` | CI (`ubuntu-22.04`, `ubuntu-22.04-arm`) |
| Arch, CachyOS, Manjaro | `packaging/arch/PKGBUILD` | User's machine (`makepkg -si`) |
| Windows x64 | `.msi`, `-setup.exe` | CI (`windows-latest`) |
| Windows arm64 | `-setup.exe` | CI (`windows-11-arm`) |
| CLI only | `swytchdrive` binary + `swy` | Same jobs |

## 8. Extending to more sources

Each source is a provider adapter behind one trait-like contract: list, read storage, prepare in B, move or copy one item, verify one item. Swytchcode's catalog (367 integrations) already lists Google Drive, Gmail, Dropbox and Notion. Order and status: [ROADMAP.md](../ROADMAP.md).

```mermaid
flowchart LR
  P[Plan + Job + Verify<br/>source-agnostic] --> D[Google Drive adapter]
  P --> M[Gmail adapter]
  P --> X[Dropbox adapter]
  P --> N[Notion adapter]
  D & M & X & N --> SW[Swytchcode exec + rule pack per provider]
```

## 9. Key decisions

| # | Decision | Chosen | Rejected and why |
|---|---|---|---|
| D1 | Desktop framework | Tauri 2 | Electron: larger, ships a full Chromium, more attack surface |
| D2 | Who holds tokens | Swytchcode | App-held OAuth: more secrets to protect; no central policy |
| D3 | Who moves files | Deterministic code | Agent-driven: prompt injection and risky actions (R1–R4 in [RESEARCH.md](../RESEARCH.md)) |
| D4 | Default mode | Ownership transfer | Copy: doubles storage until A is cleaned; kept as fallback |
| D5 | Local store | Encrypted files | SQLite: one job file is enough (Ponytail rung 1) |
| D6 | Crypto | XChaCha20-Poly1305; X25519 + ML-KEM-768 hybrid | Classical only: reports may be kept for years |
