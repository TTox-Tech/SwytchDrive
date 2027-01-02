# Data model and storage schema

SwytchDrive has no database. A move needs one job record and one scan, so it uses two encrypted files plus the OS keyring (Ponytail rung 1: no SQLite until a feature needs queries). This page is the schema for everything it stores.

## Contents

- [1. Where things live](#1-where-things-live)
- [2. Keyring entries](#2-keyring-entries)
- [3. File formats](#3-file-formats)
- [4. Job schema](#4-job-schema)
- [5. Scan schema](#5-scan-schema)
- [6. Swytchcode project files](#6-swytchcode-project-files)
- [7. Retention and deletion](#7-retention-and-deletion)
- [8. Databases](#8-databases)
- [9. Back up and restore](#9-back-up-and-restore)

## 1. Where things live

| What | Linux | Windows | Encrypted |
|---|---|---|---|
| Data folder | `~/.local/share/swytchdrive/` | `%APPDATA%\TTox\SwytchDrive\data\` | folder is 0700 on Unix |
| Config folder | `~/.config/swytchdrive/` | `%APPDATA%\TTox\SwytchDrive\config\` | |
| Job | `<data>/job.db` (SQLite, each row an SDV2 blob bound to its job and row) | same | Yes (SDV2 per row) |
| Scan | `<data>/scan.sdv` | same | Yes (SDV2) |
| Migration spec | `<data>/spec.sdv` | same | Yes (SDV2; schema [migration-spec.v1.json](schema/migration-spec.v1.json)) |
| Account in use | `<data>/account` (0600), a hash | same | No (a hash of the Swytchcode sign-in or workspace) |
| Workspace of each account | `<data>/workspaces.sdv`, account hash to workspace name | same | Yes |
| Past moves | `<data>/moves/<account>/<id>.sdv` (Gmail: `<id>.mail.sdv`) and `<id>.head.sdv`, specs beside them as `spec-<time>.sdv` | same | Yes |
| Swytchcode project | `<data>/swy-project/` | same | No (rules and lists only) |
| Daytona plans | `<data>/daytona-plans/<hash>.sdv`: settings without values, and what happened to each sandbox | same | Yes (SDV2) |
| Daytona Swytchcode project | `<data>/swy-daytona/` | same | No (rules and lists only) |
| Settings | `<data>/settings.json` (0600): `agent`, `mode`, `private_names` | same | No (no secrets) |
| Agent requests | `<data>/agent-request.sdv`, `policy-request.sdv`, `agent-ask.sdv`: what the agent asked for, one day at most | same | Yes (SDV2) |
| Endpoints | `<data>/endpoints/<name>.toml` (0600): settings, never a key | same | No (a person can edit them) |
| Move to go on with | `<data>/continue-after-update.sdv`: the id of the move an update paused; read once at the next start, ignored after 15 minutes (F-229) | same | Yes |
| Last started plan | `<data>/last-started-plan.sdv`: the plan's fingerprint and, per item, a keyed 8-byte hash of its Drive id with its size; compared with the next agent move request (F-137) | same | Yes (SDV2) |
| Agent tool socket | `$XDG_RUNTIME_DIR/swytchdrive-tools-<id>/tools.sock` (folder 0700, socket 0600), while the app runs (F-136) | not used | n/a |
| Method overrides | `<config>/methods.toml` | same | No |
| Google tokens | `~/.swytchcode/credentials.db` (owned by Swytchcode) | `%USERPROFILE%\.swytchcode\credentials.db` | Swytchcode's choice; see [THREAT-MODEL.md](THREAT-MODEL.md) |

`SWYTCHDRIVE_HOME` overrides both SwytchDrive folders.

## 2. Keyring entries

Service name: `swytchdrive`.

| Entry | Value | Created by | Removed by |
|---|---|---|---|
| `swytchcode-token` | Swytchcode API token | `token` / Key screen | user |
| `state-key` | base64, 32 random bytes: the current data key | first encrypted write | replaced by `keys rotate` (never deleted; losing it makes state unreadable) |
| `state-key-<id>` | a retired data key, named by its 16-hex id | `keys rotate` | never automatically (older audit lines need it) |
| `state-key-retired` | retired key ids, oldest first, comma separated | `keys rotate` | never automatically |
| `recipient-secret` | base64, X25519 secret (32) ‖ ML-KEM-768 seed (64; secrets from before 0.3 of the ml-kem crate hold the 2400-byte expanded key and still open) | `keygen` | user |
| `report-signing-seed` | base64, 64 random bytes: ML-DSA-65 seed (32) ‖ Ed25519 seed (32) for signed move reports | first `report --out` / Signed report | user |
| `endpoint-swytchdrive-<name>-access-key-id`, `endpoint-swytchdrive-<name>-secret-access-key` | access key for a saved storage endpoint (the env variable name lowercased, `_` as `-`); beats the environment variables | account form / key card / `objects keys NAME` | `objects keys NAME --forget` / user |
| `agent-key-hermes` | Hermes API key | `agent-key hermes` / Pick screen | user |
| `agent-key-openclaw` | OpenClaw gateway token | `agent-key openclaw` / Pick screen | user |
| `daytona-key` | Daytona API key | `daytona key` | `daytona key --forget` |

Headless machines (no keychain, `SWYTCHDRIVE_PASSPHRASE` set): the same entries are files in `$SWYTCHDRIVE_HOME/secrets/<entry>`, each an SDV1 blob with key type `2`, mode 0600 in a 0700 folder. The data key is one of these files too, so state files have the same format on every machine and rotation works the same way. Before B8a, headless state files were sealed with the passphrase key directly (SDV1 type 2); they still open.

## 3. File formats

### SDV2: local state (scan.sdv, each row of job.db, chats, presets, rules, mail, audit lines)

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `SDV2` |
| 4 | 8 | key id: the first 8 bytes of SHA-256("swytchdrive state key id v1" ‖ data key) |
| 12 | 24 | XChaCha20-Poly1305 nonce |
| 36 | rest | ciphertext ‖ 16-byte tag; plaintext is JSON |

Associated data = `SDV2` ‖ key id ‖ purpose. The purpose says what the bytes are and where they belong: `scan`, `job-head`, `job:<job id>:row:<n>`, `chat:<chat id>`, `drive-pairs`, `pair-results`, `studio`, `mail-job`, `mail-journal`, `audit`. A blob copied to another row, job or file fails to open. The key id picks the current key or a retired one.

### SDV1: older local state, and secret files on headless machines

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `SDV1` |
| 4 | 1 | key type: `1` keyring key, `2` passphrase |
| 5 | 16 | salt (type 2 only) |
| next | 24 | XChaCha20-Poly1305 nonce |
| next | rest | ciphertext ‖ 16-byte tag; plaintext is JSON |

Type 2 key = Argon2id (default parameters) of `SWYTCHDRIVE_PASSPHRASE` with the salt.

### SDS1: sealed report (to share)

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `SDS1` |
| 4 | 32 | sender's ephemeral X25519 public key |
| 36 | 1088 | ML-KEM-768 ciphertext |
| 1124 | 24 | nonce |
| 1148 | rest | XChaCha20-Poly1305 ciphertext ‖ tag |

Key = HKDF-SHA256(ikm = X25519 shared ‖ ML-KEM shared, salt = eph_pk ‖ ct, info = `swytchdrive-seal-v1 x25519+mlkem768`), 32 bytes.

### Public key `sdpk1:`

`sdpk1:` + base64(X25519 public 32 bytes ‖ ML-KEM-768 encapsulation key 1184 bytes).

## 4. Job schema

`job.db` is SQLite with two tables. Every value is an SDV1 blob, so file names, ids and emails are never in the file in the clear; one item's new state is one row, committed before the next call.

| Table | Columns | Holds |
|---|---|---|
| `head` | `one` (always 1), `job` | The job below without `entries` |
| `entries` | `i` (plan order), `e` | One entry each |

A plan saved by an earlier version (`job.sdv` plus `job.log`) is read once, written to `job.db`, and the old files are removed.

The job as JSON (the `head` row plus the `entries` rows):

```json
{
  "source_email": "a@example.com",
  "dest_email": "b@example.com",
  "dest_root": "1BxRootFolderInB",
  "entries": [
    {
      "item": { "id": "1Ab…", "name": "report.pdf", "mime": "application/pdf",
                "parents": ["1Fo…"], "bytes": 482113, "md5": "9e1…",
                "owned_by_me": true, "can_copy": true },
      "path": "College/Sem 4/Project/report.pdf",
      "action": { "kind": "Transfer" },
      "status": "Placed",
      "dest_id": "1Ab…",
      "permission_id": "0812…",
      "note": null
    }
  ]
}
```

```mermaid
erDiagram
  JOB ||--o{ ENTRY : has
  ENTRY ||--|| ITEM : describes
  JOB { string source_email string dest_email string dest_root }
  ENTRY { string path string action string status string dest_id string permission_id string note }
  ITEM { string id string name string mime string_list parents u64 bytes string md5 bool owned_by_me bool can_copy }
```

| Field | Rule |
|---|---|
| `action.kind` | `Folder`, `Transfer`, `Copy` or `Skip` (with `content` = reason) |
| `status` | `Pending`, `Shared`, `Moved`, `Placed`, `Verified`, `Skipped`, `Failed` or `Waiting` |
| `dest_id` | Set when the item exists in B (same id for transfer, new id for copy and folders) |
| `permission_id` | Set after A shares; used to accept ownership |
| Entry order | Folders before children, depth-first; never re-sorted |

## 5. Scan schema

`scan.sdv` holds a JSON array of `item` objects (the same shape as `entries[].item` above) for every non-trashed file and folder in A.

## 6. Swytchcode project files

| Path under `swy-project/` | Written by | Content |
|---|---|---|
| `tooling.json` | `swy init`, `swy get google-drive` | Installed integrations, host allowlist |
| `.swytchcode/integrations/policies.json` | SwytchDrive (`setup`), compiled from `policies/policies.json` | Rule pack |
| `.swytchcode/integrations/lists/dest_accounts.txt` | `confirm(Dest)` | One email: Account B |

## 7. Retention and deletion

| Data | Kept until | How to remove |
|---|---|---|
| `scan.sdv` | Next scan overwrites it | Delete the file |
| `job.db` | Next plan, if the old job is finished | Delete the file to drop a half-done job |
| `last-started-plan.sdv` | The next started plan overwrites it | Delete the file; the next agent request then shows no changes |
| Google tokens | `disconnect` or Start fresh | `swytchdrive reset` (Drive and Gmail, both accounts), or `swytchdrive disconnect` |
| Everything | | `swytchdrive reset --sign-out`, then delete the data folder and the `swytchdrive` keyring entries |

## 8. Databases

The Drive job and object storage plans are SQLite through `rusqlite`. The Drive job seals each row with SDV1 instead of using SQLCipher, so no second crypto stack is needed. Gmail moves still use a sealed file with a journal.

## 9. Back up and restore

Close the app, then copy the whole data folder (`swytchdrive logs --path` shows where it is). Put it back with the same owner and no access for others.

| Computer | What opens the folder | On another computer |
|---|---|---|
| Without a keychain (VM, container) | The passphrase; the sealed keys are in the folder | Restore the folder, type the same passphrase, sign in again if asked, resume the move |
| With a keychain | The data key in the keychain, which is not in the folder | The folder alone can't be opened. Finish the move on the old computer, or start a new plan |

**A lost passphrase or keychain can't be replaced.** The saved move, history and logs stay closed. Nothing in either Google account is lost: sign in again, start fresh and plan again. In the new plan, choose to leave out what B already has, so earlier copies are not made twice.
