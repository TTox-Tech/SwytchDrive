# Low-level design (LLD)

How the code is put together, module by module. Read [HLD.md](HLD.md) first.

## Contents

- [1. Workspace layout](#1-workspace-layout)
- [2. Module map](#2-module-map)
- [3. Core types](#3-core-types)
- [4. Planning](#4-planning)
- [5. The mover: per-item state machine](#5-the-mover-per-item-state-machine)
- [6. Swytchcode wrapper](#6-swytchcode-wrapper)
- [7. Account connection](#7-account-connection)
- [8. Assistant client](#8-assistant-client)
- [9. Vault (encryption)](#9-vault-encryption)
- [10. Desktop shell and threading](#10-desktop-shell-and-threading)
- [11. Error handling](#11-error-handling)
- [12. Known gaps in the code](#12-known-gaps-in-the-code)

## 1. Workspace layout

```text
swytchdrive/
├── crates/core/        library: everything that matters
├── crates/cli/         `swytchdrive` command
├── app/src-tauri/      desktop shell (Tauri 2)
├── app/ui/             HTML/CSS/JS screens, no framework
├── policies/           Swytchcode rule pack, compiled into the binary
├── packaging/arch/     PKGBUILD
├── scripts/            fetch-swy.mjs (pinned, hash-checked sidecar)
├── tests/              fake_swy.py + e2e.sh
└── docs/               this folder
```

## 2. Module map

| Module | File | Owns | Depends on |
|---|---|---|---|
| `lib` | `crates/core/src/lib.rs` | `Ctx` (paths, Swytchcode handle, method ids), setup, connect, confirm, disconnect | all below |
| `swy` | `swy.rs` | Running `swy`, mapping exit codes to `SwyError`, project init | `std::process` |
| `methods` | `methods.rs` | Swytchcode canonical method ids, overridable by `methods.toml` | `toml` |
| `drive` | `drive.rs` | Google Drive operations as typed calls | `swy`, `methods` |
| `plan` | `plan.rs` | Turning a selection into ordered actions; fit check | `drive::Item` |
| `job` | `job.rs`, with `job/` for storage, single steps, shares and the daily limit | Persistent, resumable execution and verification | `plan`, `drive`, `vault` |
| `vault` | `vault.rs` | Keyring secrets, at-rest encryption, hybrid PQ seal | RustCrypto crates, `keyring-core` and one store crate per system |
| `mcp` | `mcp.rs`, with `mcp/` for the form, scans, plans and policies | The tools the assistant can call | `job`, `spec`, `draft` |
| `agent` | `agent.rs` | Asking a local assistant for a selection and validating it | `ureq` |

```mermaid
flowchart LR
  cli[crates/cli] --> lib
  app[app/src-tauri] --> lib
  lib --> drive --> swy
  drive --> methods
  lib --> job --> plan
  job --> vault
  job --> drive
  lib --> agent
```

## 3. Core types

```rust
enum Role { Source, Dest }                 // tenant "swytchdrive-source" / "swytchdrive-dest"

struct AccountInfo { email, limit: Option<u64>, usage, usage_in_drive, usage_in_trash }
struct Item { id, name, mime, parents: Vec<String>, bytes /* quotaBytesUsed */, md5: Option<String>,
              owned_by_me: bool, can_copy: bool }

enum Mode   { Transfer, Copy }
enum Action { Folder, Transfer, Copy, Skip(String /* reason */) }
struct PlanItem { item: Item, path: String, action: Action }

enum Status { Pending, Shared, Moved, Placed, Verified, Skipped, Failed, Waiting }
struct Entry { item, path, action, status, dest_id: Option<String>, permission_id: Option<String>, note: Option<String> }
struct Job   { source_email, dest_email, dest_root: Option<String>, entries: Vec<Entry> }

enum SwyError { Blocked(String) /* exit 6 */, NeedsApproval(String) /* exit 7 */,
                Http(u16, String) /* exit 4 */, Other(String) }
```

## 4. Planning

`Plan::build(items, roots, mode)`:

1. Index items by id and children by parent.
2. Start from the selected roots, or from top-level items if none are selected.
3. Walk depth-first so a folder always comes before its children. A set of visited ids removes duplicates when a file has two parents.
4. Decide the action for each item:

| Item | Mode Transfer | Mode Copy |
|---|---|---|
| Folder | `Folder` (recreated in B) | `Folder` |
| Shortcut | `Skip("shortcut")` | `Skip("shortcut")` |
| Owned by A | `Transfer` | `Copy` |
| Not owned by A, copyable | `Copy` | `Copy` |
| Not owned, not copyable | `Skip("not owned and can't be copied")` | same |

`Plan::fit(dest)` needs `bytes()` of non-skipped files plus a margin of `max(5% of B's limit, 1 GiB)`. Unlimited accounts (`limit = None`) always fit.

## 5. The mover: per-item state machine

```mermaid
stateDiagram-v2
  [*] --> Pending
  Pending --> Shared: A adds B as pendingOwner (transfer)\nA shares reader (copy)
  Shared --> Moved: B accepts ownership (transfer)
  Moved --> Placed: B adds parent in "From A" tree
  Shared --> Placed: B files.copy into parent (copy)
  Pending --> Placed: folder created in B
  Placed --> Verified: verify()
  Pending --> Failed: error
  Shared --> Failed
  Moved --> Failed
  Pending --> Waiting: Swytchcode needs approval
  Failed --> Pending: re-run resumes\nfrom last good sub-step
  Waiting --> Pending
```

`Job::run` rules:

- Create the root folder "From <source email>" in B once and store its id in `dest_root`.
- Before each item, rebuild the map from A's folder ids to B's folder ids from entries already `Placed`, so a resumed run finds parents.
- After every sub-step, write that entry's row in `job.db` (one SQLite transaction, sealed with SDV2 and bound to its job and row), so a crash never leaves a half-written job.
- On `Failed` or `Waiting`, the next run steps back to the last completed sub-step, using `dest_id` and `permission_id`, instead of starting over.
- A `stop` flag (Ctrl-C in the CLI, Pause in the app) is checked between items.

`Job::verify` re-reads each `Placed` item as B. Transfer is verified when `ownedByMe` is true. Copy is verified when it is owned and the md5 matches.

## 6. Swytchcode wrapper

`Swy::exec(tool, tenant, call)` runs:

```text
swy exec <tool> --tenant <tenant> --json --fail-on-http-error
         [--input k=v]... [--param k=v]... [--body <json>]
```

with `current_dir = <data>/swy-project`, `SWYTCHCODE_NO_TELEMETRY=1` and, if saved, `SWYTCHCODE_TOKEN`. Arguments go straight to the process with no shell, so file names can't inject commands.

| Exit code | Meaning | Mapped to |
|---|---|---|
| 0 | OK | parsed JSON (unwraps `data`, `body`, `response` or `result`) |
| 4 | Provider HTTP error | `Http(status, body)` |
| 6 | `POLICY_BLOCKED` | `Blocked(rule message)` |
| 7 | `REQUIRES_APPROVAL` | `NeedsApproval(message)` |
| other | Anything else | `Other(stderr)` |

`Swy::locate()` looks for the binary in this order: `$SWYTCHDRIVE_SWY`, next to the running binary (`swy` or `swytchcode`), then `PATH`.

`ensure_project` runs `swy init --non-interactive --mode production --editor none` once, then `swy get google-drive`, then writes the compiled-in `policies.json` if it is missing.

## 7. Account connection

1. `connect_link(role)` runs `swy auth connect google-drive --tenant <role> --json` and checks the JSON provider and tenant against the request. The HTTPS authorization URL must match the pinned Swytchcode origin and contain one state and only the supported optional API endpoint. Operator setup rejects a tenant binding.
2. `open_in_browser` accepts only `https://` URLs and uses `xdg-open`, `open` or `rundll32 url.dll`. Drive checks the exit status and suppresses opener output. Desktop Drive and operator connections use one channel. Native dispatch returns no URL to the webview. In a demo with no client reading the sign-in pipe, links are manual and copied to the VM clipboard, where the browser view can open them (F-171). Setting `SWYTCHDRIVE_MANUAL_LOGIN=1` forces manual handoff for all four desktop flows. A launch error stops the attempt before polling.
3. `confirm(role, typed)` calls `drive.about.list` as that tenant and compares emails, ignoring letter case. On a mismatch it disconnects and returns "you typed X but signed in as Y".
4. For `Dest`, it writes the email to `.swytchcode/integrations/lists/dest_accounts.txt`. The `sd-share-only-to-destination` rule reads that list.

## 8. Assistant client

`agent::pick(url, key, instruction, items)`:

- The URL must be a loopback address (`127.0.0.1`, `localhost` or `[::1]`), else it is refused.
- It POSTs `{base}/chat/completions` with a system prompt that marks the file list as untrusted data, and a user message with the instruction plus `id, path, size` lines.
- `validate(answer, items)` keeps only ids that exist in the scan, with no duplicates. Everything else in the answer is ignored.
- The result goes to the UI as a suggestion. Nothing runs until the user clicks Review and Move.

| Assistant | Default base URL | Auth |
|---|---|---|
| Hermes | `http://127.0.0.1:8642/v1` | Bearer key (`API_SERVER_KEY`) |
| OpenClaw | `http://127.0.0.1:18789/v1` (assumed; endpoint off by default) | Bearer gateway token |
| ZeroClaw (planned) | `http://127.0.0.1:42617/v1` | `POST /pair` with `X-Pairing-Code`, which returns a bearer token |

## 9. Vault (encryption)

| Function | Algorithm | Key source |
|---|---|---|
| `lock_for` / `unlock_for` (state files, SDV2) | XChaCha20-Poly1305, 24-byte random nonce, associated data = magic ‖ key id ‖ purpose | 32-byte random data key (`state-key`), in the keyring or, headless, a secret file sealed with Argon2id(passphrase). `rotate` keeps retired keys by id. Older SDV1 files (type 1 keyring key, type 2 passphrase key) still open |
| `keygen` | X25519 static key + ML-KEM-768 key pair | Secret in keyring (`recipient-secret`) |
| `seal` / `open` (reports to share) | Ephemeral X25519 + ML-KEM-768 encapsulation; HKDF-SHA256(ikm = x_ss ‖ kem_ss, salt = eph_pk ‖ ct, info = `swytchdrive-seal-v1 x25519+mlkem768`); XChaCha20-Poly1305 | Recipient's `sdpk1:` public key |

Byte layouts: [DATA-MODEL.md](../DATA-MODEL.md#3-file-formats).

## 10. Desktop shell and threading

- Tauri commands are thin wrappers over `Ctx`. Their full list is in [API.md](../API.md#2-desktop-ipc-tauri-commands).
- `AppState { scan: Mutex<Vec<Item>>, stop: Arc<AtomicBool>, running: Arc<AtomicBool> }`.
- `start_move` refuses to start a second run, spawns one OS thread, and emits `progress`, `finished` or `failed`.
- The UI shows every file name with `textContent`. The CSP allows only `'self'` scripts, and capabilities allow only `core:event:allow-listen` and `allow-unlisten`.

## 11. Error handling

| Where | Policy |
|---|---|
| One item fails | Mark `Failed` with a note, save, continue with the next item |
| Swytchcode blocks | Mark `Failed` with the rule's message, shown as a receipt |
| Needs approval | Mark `Waiting`, continue; a re-run picks it up |
| Can't save the job | Stop the run (never move without a record) |
| Job file can't be decrypted | Refuse; never overwrite it |

## 12. Known gaps in the code

| Gap | Impact | Plan |
|---|---|---|
| Method ids and argument mapping are unverified against real Swytchcode | Calls may fail on first real run | `swytchdrive methods` + fix `methods.toml` |
| Policy field names unverified | Rule pack may not load | `swy policy validate` |
| HKDF salt doesn't bind the recipient's X25519 public key (X-Wing does) | Weaker binding than X-Wing; not a known break | Move to X-Wing |
| One thread, one item at a time | Slower on huge accounts | Parallel workers bounded by the rate rule |
| No Gmail or Photos | Out of scope for v0.1 | [ROADMAP.md](../ROADMAP.md) |
