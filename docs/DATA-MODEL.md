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
- [8. If a database is ever needed](#8-if-a-database-is-ever-needed)

## 1. Where things live

| What | Linux | Windows | Encrypted |
|---|---|---|---|
| Data folder | `~/.local/share/swytchdrive/` | `%APPDATA%\TTox\SwytchDrive\data\` | folder is 0700 on Unix |
| Config folder | `~/.config/swytchdrive/` | `%APPDATA%\TTox\SwytchDrive\config\` | |
| Job | `<data>/job.sdv` | same | Yes (SDV1) |
| Scan | `<data>/scan.sdv` | same | Yes (SDV1) |
| Migration spec | `<data>/spec.json` (0600) | same | No (accounts and endpoint names only; schema [migration-spec.v1.json](schema/migration-spec.v1.json)) |
| Swytchcode project | `<data>/swy-project/` | same | No (rules and lists only) |
| Method overrides | `<config>/methods.toml` | same | No |
| Google tokens | `~/.swytchcode/credentials.db` (owned by Swytchcode) | `%USERPROFILE%\.swytchcode\credentials.db` | Swytchcode's choice; see [THREAT-MODEL.md](THREAT-MODEL.md) |

`SWYTCHDRIVE_HOME` overrides both SwytchDrive folders.

## 2. Keyring entries

Service name: `swytchdrive`.

| Entry | Value | Created by | Removed by |
|---|---|---|---|
| `swytchcode-token` | Swytchcode API token | `token` / Key screen | user |
| `state-key` | base64, 32 random bytes | first `lock()` | never automatically (losing it makes state unreadable) |
| `recipient-secret` | base64, X25519 secret (32) ‖ ML-KEM-768 seed (64; secrets from before 0.3 of the ml-kem crate hold the 2400-byte expanded key and still open) | `keygen` | user |
| `report-signing-seed` | base64, 64 random bytes: ML-DSA-65 seed (32) ‖ Ed25519 seed (32) for signed move reports | first `report --out` / Signed report | user |
| `endpoint-swytchdrive-<name>-access-key-id`, `endpoint-swytchdrive-<name>-secret-access-key` | access key for a saved storage endpoint (the env variable name lowercased, `_` as `-`); beats the environment variables | account form / key card / `objects keys NAME` | `objects keys NAME --forget` / user |
| `agent-key-hermes` | Hermes API key | `agent-key hermes` / Pick screen | user |
| `agent-key-openclaw` | OpenClaw gateway token | `agent-key openclaw` / Pick screen | user |

Headless machines (no keychain, `SWYTCHDRIVE_PASSPHRASE` set): the same entries are files in `$SWYTCHDRIVE_HOME/secrets/<entry>`, each an SDV1 blob with key type `2`, mode 0600 in a 0700 folder. `state-key` is not used in this mode; the key comes from the passphrase.

## 3. File formats

### SDV1: local state (job.sdv, scan.sdv)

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

Plaintext JSON inside `job.sdv`:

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
| `job.sdv` | Next plan, if the old job is finished | Delete the file to drop a half-done job |
| Google tokens | `disconnect` or Start fresh | `swytchdrive reset` (Drive and Gmail, both accounts), or `swytchdrive disconnect` |
| Everything | | `swytchdrive reset --sign-out`, then delete the data folder and the `swytchdrive` keyring entries |

## 8. If a database is ever needed

Gmail moves (hundreds of thousands of messages) may need indexed lookups. Then: SQLite through `rusqlite`, one table per provider's items with the same `status` column, and SQLCipher or an SDV-wrapped page key. Not before.
