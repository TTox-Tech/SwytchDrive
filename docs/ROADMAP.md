# Roadmap: more sources, more Swytchcode

The core (plan, job, verify, rule pack, assistant pairing) stays the same for every source. Each new source is an adapter plus its own rule pack. Swytchcode's catalog lists 367 integrations. Google Drive, Gmail, Dropbox and Notion are confirmed on its [catalog page](https://www.swytchcode.com/apis). Others still need checking.

## Contents

- [1. Phases](#1-phases)
- [2. Sources](#2-sources)
- [3. Swytchcode features we'll use](#3-swytchcode-features-well-use)
- [4. Assistants](#4-assistants)

## 1. Phases

The table records the original planning order. For implemented features and live evidence use [STATE](STATE.md). The current milestone is a disposable-account Drive copy and a separate Gmail pilot. Interactive policy editing, additional agents and cross-cloud transfers remain exploratory.

| Phase | Ships | Gate to start the next phase |
|---|---|---|
| 0. Plan (now) | Docs, design direction, v0.1 code | Design approved; Swytchcode answers on two-account projects |
| 1. Real Drive move | Drive A → B, tested on real accounts | 3-file acceptance test passes; the user's 200 GB move done |
| 2. Gmail | Gmail A → B (raw import with labels) | Gmail scope and rate limits confirmed in Swytchcode |
| 3. Cross-provider | Drive ↔ Dropbox, Notion exports | Adapter contract stable |
| 4. Hardening | Signed releases, signed policies, approvals, macOS | Security review |

## 2. Sources

| Source → destination | In Swytchcode catalog | Method | Phase |
|---|---|---|---|
| Google Drive → Google Drive | Yes | Ownership transfer, copy fallback | 1 |
| Gmail → Gmail | Yes | `messages.get` raw → `messages.import` with labels | 2 |
| Google Photos | No (API can't read the library since March 2025) | Manual partner sharing, guided in the app | 2 (guide only) |
| Dropbox → Google Drive (and back) | Yes | Stream through Swytchcode (download + upload; not server-side) | 3 |
| Notion → Drive (export) | Yes | Page export to Docs/Markdown | 3 |
| OneDrive, Box | Not seen on catalog page 1 | Check the full catalog | later |

Cross-provider moves are not server-side: data flows through the user's machine. The plan screen will say so and estimate time from file sizes.

## 3. Swytchcode features we'll use

| Feature | Used for | Phase | Plan needed |
|---|---|---|---|
| `tooling.json` allowlist + host allowlist | Only the methods a move needs | 0 | Free |
| Policies v2 (block, rate, repeat, redact) | The rule pack | 0 | Free |
| Tenants (`--tenant`) | A and B in one project | 0 | Free (10 end users) |
| Human approval (Telegram or Slack) | Approve risky steps, such as large copies or cleanup of A | 4 | Business |
| Operator mode | Assistant can only tighten rules | 4 | Free |
| Workspace-linked signed policies | Tamper-proof rule pack | 4 | Workspace |
| Monitor mode + policy tests | Try new rules without blocking | 1 | Free |
| Runtime SDK (JS/Python) | Possible future web dashboard | later | — |

## 4. Assistants

| Assistant | Pairing | Status |
|---|---|---|
| Hermes | Local API key | Built, untested on real Hermes |
| OpenClaw | Gateway token | Built, untested on real OpenClaw |
| ZeroClaw | Pairing code → bearer token (`POST /pair`) | Next |
| Instinct | No public API | Waiting on Instinct |
| Any OpenAI-style local server | Base URL + key | Works today through the custom URL field |

### Desktop follow-up · 14 December 2026

- Maximize freeze reported during VM testing. Reproduce on a test volume. Compare viewer fullscreen, remote window maximize and local desktop resizing separately. Record resolution, VM memory, swap, CPU, WebKit and viewer responsiveness before and after. Cause unknown.
- Before allowing parallel console work, study read-only vs writer conflicts across Drive, Gmail, approvals and the CLI lease. Compare a compact activity view with split panes at 800×600 and 1280×800. Keep command execution exclusive during migrations pending evidence.
