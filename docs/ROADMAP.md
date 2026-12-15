# Roadmap: more sources, more Swytchcode

The core (plan, job, verify, rule pack, assistant pairing) stays the same for every source. Each new source is an adapter plus its own rule pack. Swytchcode's catalog lists 367 integrations. Google Drive, Gmail, Dropbox and Notion are confirmed on its [catalog page](https://www.swytchcode.com/apis). Others still need checking.

## Active development plan · 16 December 2026

The immediate milestone is a governed, copy-only Drive pilot. The original phase table below is historical.

**Backend progress, 16 December.** Phases 3–6 now include nested method overrides and subtree holds, encrypted local rules, selection impact and assistant drafts. [Local acceptance](STATE.md#local-drive-planner) covers fixtures only. Next verify a native scan, compare effective workspace enforcement, test each gateway with synthetic data and benchmark large folders. Destination remapping remains sample-only. Review holds remain outside the job. No remote approval or workspace publication is implied.

| Order | Work | Acceptance gate |
|---|---|---|
| 1 | Policy validation and schema checks (F-44, F-45) | Local project verified with 26/26 tests and zero Drive field warnings. Offline list scenarios and simulated write refusals passed. Effective workspace enforcement remains unverified. |
| 2 | Two disposable accounts and read-only inventory | Blocked on Google consent for both tenants. Local baseline verified (see [Phase 2 evidence](STATE.md#phase-2-read-only-pilot)). Confirm distinct accounts and B capacity. Compare only the pilot subtree. Keep approval lists empty and writes disabled. |
| 3 | Bulk selection and folder actions | Preview mixed copy and ownership choices, nested exceptions and overlapping selections. Show unique counts and require an explicit scope. |
| 4 | Policy Studio | Draft visually or in JSON, compare bundled, installed and workspace rules, preserve mandatory restrictions and stricter rules across setup. Require human review and support rollback. |
| 5 | Simulator and classification | Test sample arguments and sensitive labels. Explain each decision, ambiguous cases and content inspection limits. Separate planner checks from Swytchcode enforcement. |
| 6 | Agent data boundaries | Minimize names, IDs and paths before dispatch. Exercise untrusted filenames with tools disabled and reject invented selections. |
| 7 | Hermes and OpenClaw | Test one gateway at a time with synthetic data. Agents may propose drafts only. Record live results separately from simulations. |
| 8 | Approvals and audit | Confirm plan entitlements before remote approvals. Bind human approval to the precise plan and invalidate it on changes. Verify redacted logs and reports. |
| 9 | Performance and scalability | Measure memory, latency and recovery on the 2 GB VM. Start with 10,000 files and increase synthetic workloads in stages. Publish only measured limits. |
| 10 | Bug review, system design and cleanup | Complete the [review checklist](#phase-10-review-checklist) before any live copy. Repeat affected checks after fixes and before release. |
| 11 | Controlled migration acceptance | Separately authorize a small copy, verify identities and hashes, then request separate approval for the full pilot. No source cleanup or ownership transfer. |
| 12 | UI polish and demo | Rehearse each visible workflow with disposable data. Label simulations, redact recordings and omit unsupported claims. |
| 13 | Release and additional integrations | Verify signed artifacts. Gate Gmail and other providers independently on permissions, schemas, quotas and acceptance tests. |

### System design checks for every phase

Before implementation, trace the data flow, trust boundaries, state owner, resource budget and recovery path. Reuse existing components first. Route every Google operation through `swy::Swy::exec`. Record the exact official reference, check date, pinned CLI version (current baseline 2.28.3), installed tool schema, entitlement, free-tier limits, licensing, fallback and unknowns in the [change record](../CONTRIBUTING.md#change-record).

For governance changes, compare the [policy schema](https://docs.swytchcode.com/configuration/policy-json/) and [policy guidance](https://docs.swytchcode.com/policies/best-practices/) with the pinned CLI. Validate isolated allow and deny cases. Record effective workspace evidence separately. If the docs and runtime disagree on a required safeguard, keep the affected action disabled until resolved.

### Phase 10 review checklist

1. **Reproduce bugs first.** Walk every visible workflow with fixtures. Cover empty and overlapping selections, reload during sign-in, maximization on the VM, simultaneous console and GUI work, expired sessions, interrupted scans, quota errors and restart after partial progress. Check for lost state and duplicate work.
2. **Review safeguards and design.** Check least privilege, tenant separation, approval expiry, policy drift, log redaction and dependency advisories. Verify that missing authorization stops work. Handle sensitive findings through [private reporting](../SECURITY.md).
3. **Simplify after verification.** Identify unused dependencies, duplicate paths, obsolete flags and misleading controls. Check callers, packaging, accessibility and recovery before removal. Keep each removal reversible and separate from security fixes. Exclude user data and recovery records from cleanup.
4. **Close with evidence.** Record impact, reproduction, confirmed cause or uncertainty, remedy and regression results in [FIXES](FIXES.md) when safe to publish. Run workspace tests, E2E, migration safety and policy checks. Update [STATE](STATE.md) with remaining risks. Block the pilot on unresolved critical or high severity defects, data loss risks or unverified required safeguards.

## Contents

- [1. Phases](#1-phases)
- [2. Sources](#2-sources)
- [3. Swytchcode features we'll use](#3-swytchcode-features-well-use)
- [4. Assistants](#4-assistants)

## 1. Phases

The table records the original planning order. For implemented features and live evidence use [STATE](STATE.md). The current milestone is a disposable-account Drive copy and a separate Gmail pilot. Use the active development plan above for current priorities.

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

## Optional local assistants · feasibility, 15 December 2026

Use one app instance and keep the default assistant off. The selected gateway is external. No model, agent daemon or monitoring loop is bundled. The F-42 probe uses the standard library and no [Swytchcode tenant API](https://docs.swytchcode.com/guides/multi-tenant/) or Google method. Pinned swy 2.28.3 is unchanged. The check consumes no provider quota. Inference may cost money depending on the configured provider. No free inference tier is assumed.

- [Hermes API server](https://hermes-agent.nousresearch.com/docs/user-guide/features/api-server/) and [OpenClaw gateway](https://docs.openclaw.ai/gateway/config-gateway) expose compatible HTTP options. OpenClaw Chat Completions needs explicit enablement. Verify tool restrictions and use synthetic metadata before enabling real selections. Upstream manifests list MIT for [Hermes](https://github.com/NousResearch/hermes-agent/blob/main/pyproject.toml) and [OpenClaw](https://github.com/openclaw/openclaw/blob/main/package.json).
- [ZeroClaw gateway](https://github.com/zeroclaw-labs/zeroclaw/blob/master/crates/zeroclaw-gateway/src/lib.rs) needs a verified inbound route, pairing and response contract. Test fixtures alone do not establish compatibility. Its [workspace](https://github.com/zeroclaw-labs/zeroclaw/blob/master/Cargo.toml) lists MIT or Apache-2.0. Pin releases and check dependencies and model terms before distribution.
- No live gateway versions tested. Compare idle, first reply, steady inference and shutdown memory separately. For a small VM keep inference off the guest unless measured headroom allows it. Never expose a gateway publicly or assume container loopback reaches the host. Manual selection stays available.
