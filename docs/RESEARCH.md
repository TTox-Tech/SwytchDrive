# Research basis

Why SwytchDrive is built the way it is. Each design rule below comes from a paper, a standard or a vendor document. Sources were checked on 12 Dec 2026.

## Contents

- [1. Why not just use Google's own tools](#1-why-not-just-use-googles-own-tools)
- [2. Papers and standards behind the design](#2-papers-and-standards-behind-the-design)
- [3. What each source changed in the design](#3-what-each-source-changed-in-the-design)
- [4. Open questions research could not answer](#4-open-questions-research-could-not-answer)

## 1. Why not just use Google's own tools

Google gives people three ways to move data out of an account. None of them moves a chosen set of files from one personal account into another with the owner's control.

| Option | What it does | Where it falls short for A → B |
|---|---|---|
| [Google Takeout](https://support.google.com/accounts/answer/3024190) (download) | Builds zip archives of your data | You download everything, then upload it again to B by hand. The download link expires in about 7 days and each archive can be downloaded only 5 times. Large accounts split into many archives (up to 50 GB each). |
| Takeout "Add to Drive / Dropbox / OneDrive / Box" | Puts the archives in a cloud folder | Archives are zips, not your folders. Adding them to B's Drive still counts the full size against B and leaves you to unzip and re-file. |
| [Takeout Transfer](https://teamdynamix.umich.edu/TDClient/30/Portal/KB/Article/12115/Google-Takeout-and-Takeout-Transfer-Tools) (school/work accounts) | Copies Gmail, Drive files you own and Photos to another Google account | All or nothing: "no partial selection". It "cannot stop a transfer once it starts". It skips files you don't own, and sharing settings don't carry over. Offered to school or work accounts such as U-M, not between two personal accounts. |
| Drive "Share" or "Transfer ownership" by hand | One file or folder at a time in the browser | For 10,000+ files it isn't practical. Moving a folder's ownership doesn't move what's inside it. Nothing records what's done, so a closed tab loses your place. |
| **SwytchDrive** | Moves the files you pick from A into B, keeping the folder layout | Picks any subset, shows whether it fits before it starts, saves its place after every file, can be paused, never deletes from A, and every call is checked by Swytchcode rules. |

The bigger picture matches the research. Across 182 online services, large services export more data, but direct service-to-service transfer infrastructure is missing ([Syrmoudis et al., PoPETs 2021](https://www.petsymposium.org/popets/2021/popets-2021-0051.php)). A three-year follow-up found only 16% of services gave a compliant export in all three years, and 70% offered no import option at all ([Syrmoudis, Mager, Grossklags, ACSAC 2024](https://cs.cit.tum.de/fileadmin/w00cfj/ct/papers/2024-ACSAC-Syrmoudis_Mager_Grossklags.pdf)). The [Data Transfer Project](https://opensource.googleblog.com/2018/07/introducing-data-transfer-project.html) (Google, Microsoft, Facebook, Twitter, 2018) set out to fix this with direct transfers, but consumers still have no A → B tool for two accounts on the same service.

## 2. Papers and standards behind the design

| # | Source | Year | One-line finding |
|---|---|---|---|
| R1 | [Greshake et al., "Not what you've signed up for: Compromising Real-World LLM-Integrated Applications with Indirect Prompt Injection"](https://arxiv.org/abs/2302.12173) (AISec @ CCS) | 2023 | Text an assistant reads (a web page, an email, a file name) can carry instructions that take over the assistant. |
| R2 | [Ruan et al., "Identifying the Risks of LM Agents with an LM-Emulated Sandbox" (ToolEmu)](https://arxiv.org/abs/2309.15817) (ICLR 2024) | 2023 | Even strong agents take risky tool actions in a meaningful share of test cases, such as deleting or sharing data without being asked. |
| R3 | [Debenedetti et al., "AgentDojo"](https://arxiv.org/abs/2406.13352) (NeurIPS 2024) | 2024 | Prompt-injection attacks on tool-using agents often succeed, and no prompt-level defence stops them all. |
| R4 | [Debenedetti et al., "Defeating Prompt Injections by Design" (CaMeL)](https://arxiv.org/abs/2503.18813) | 2025 | Safety comes from architecture: keep untrusted data away from the control flow, and enforce capabilities outside the model. |
| R5 | [Saltzer and Schroeder, "The Protection of Information in Computer Systems"](https://web.mit.edu/saltzer/www/publications/protection/) | 1975 | Least privilege, fail-safe defaults (deny unless allowed), complete mediation. |
| R6 | [NIST FIPS 203, ML-KEM](https://csrc.nist.gov/pubs/fips/203/final) | 2024 | The standard post-quantum key-encapsulation method (ML-KEM-512/768/1024). |
| R7 | [Barbosa et al., "X-Wing: The Hybrid KEM You've Been Looking For"](https://eprint.iacr.org/2024/039) (IACR CiC) | 2024 | Combining X25519 with ML-KEM-768 stays secure if either one holds. |
| R8 | [Syrmoudis et al., data portability, PoPETs](https://www.petsymposium.org/popets/2021/popets-2021-0051.php) | 2021 | Services lack infrastructure for direct portability between providers. |
| R9 | [Syrmoudis, Mager, Grossklags, ACSAC](https://cs.cit.tum.de/fileadmin/w00cfj/ct/papers/2024-ACSAC-Syrmoudis_Mager_Grossklags.pdf) | 2024 | Portability compliance stayed near 30% from 2020 to 2022, and import support barely grew. |

## 3. What each source changed in the design

| Design rule in SwytchDrive | Comes from | Where in the code |
|---|---|---|
| The assistant never calls Google. It sees names and sizes only and returns ids, and anything not in the scan is dropped. | R1, R3, R4 | `crates/core/src/agent.rs` (`validate`) |
| The mover is plain code, not a model. A model can't change which calls are made. | R2, R4 | `crates/core/src/job.rs` |
| Swytchcode denies every call not on a 9-method allowlist (`on_no_match: deny`). | R5 fail-safe defaults | `policies/policies.json` |
| Drive and Gmail are reached only by Swytchcode calls, with no direct HTTP path in the app. | R5 complete mediation | `crates/core/src/swy.rs` |
| Never delete, never trash, share only with Account B. | R2 (the risky actions ToolEmu observed) | `policies/policies.json` |
| Hybrid X25519 + ML-KEM-768 for sealed reports. | R6, R7 | `crates/core/src/vault.rs` |
| Pick a subset, see the fit first, resume, never all-or-nothing. | R8, R9 and the Takeout Transfer limits | `crates/core/src/plan.rs`, `job.rs` |

Note on R7: SwytchDrive's seal combines X25519 and ML-KEM-768 through HKDF-SHA256 in the same spirit as X-Wing, but it is not the X-Wing construction itself. Switching to X-Wing once a vetted Rust crate exists is on the [roadmap](ROADMAP.md).

## 4. Open questions research could not answer

| Question | Why it matters | How we'll answer it |
|---|---|---|
| Can two personal Gmail accounts transfer ownership of non-Google files (PDF, video)? Google's API guide could not be fetched from here. | Decides whether "transfer" or "copy" is the default for most files | A 3-file live test (see [TESTING.md](TESTING.md#5-real-account-acceptance)) |
| Can one Swytchcode project hold two Google accounts of the same provider? The managed-auth docs don't say. | The whole A + B model depends on it | Ask the Swytchcode team |
| Exact Swytchcode method ids for Drive | The app calls them by name | `swy get google-drive`, then `swytchdrive methods` |
| Exact policy-file field names | The rule pack must load | `swy policy validate` on a real install |
