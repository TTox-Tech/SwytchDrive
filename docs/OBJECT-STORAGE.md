# Object storage (preview)

SwytchDrive copies objects between storage systems companies run: Amazon S3, Cloudflare R2, Oracle OCI Object Storage, other S3-compatible servers and local disk. This is the first step from a Drive-only tool to a migration engine. Google Cloud Storage and Azure Blob come next on the same code.

**Status, 16 December 2026: preview, CLI only.** Copy only: no overwrite, no delete. Every copy batch is checked by a Swytchcode policy before its bytes move ([governance](#governance)). Not yet in the desktop app and not offered to the assistant. Tested against local disk and an S3-compatible test server, not yet against AWS, R2 or OCI accounts.

## Contents

- [How it works](#how-it-works)
- [Endpoint files](#endpoint-files)
- [Commands](#commands)
- [Governance](#governance)
- [Safeguards](#safeguards)
- [Limits and unknowns](#limits-and-unknowns)
- [Testing](#testing)
- [Sources](#sources)

## How it works

| Step | Command | Changes anything? |
|---|---|---|
| 0. Once | `swytchdrive objects setup`, then `swytchdrive objects allow <dest.toml>` for each approved destination | Local Swytchcode project only |
| 1. Describe each side | an endpoint file (no secrets) | No |
| 2. List | `swytchdrive objects ls` | No |
| 3. Plan | `swytchdrive objects plan` streams both listings into a new plan file (SQLite), skips keys that already exist at the destination, prints a plan hash | No |
| 4. Approve and copy | `swytchdrive objects copy <plan> --approve <hash>` asks Swytchcode before each batch, then streams each object, SHA-256 while reading | Writes new objects only |
| 5. Verify | `swytchdrive objects verify <plan>` re-reads every copied object from the destination | No |

The code lives in `crates/objects` (`swytchdrive-objects`) and is built on [Apache OpenDAL](https://opendal.apache.org/) 0.60 with only the `s3` and `fs` services compiled in. Bytes pass through the machine running the command. Provider-side copy and transfer services are planned, see the [engine plan](ROADMAP.md#object-storage-engine).

## Endpoint files

TOML, one per side. The `name` (a-z, 0-9, `-`, up to 32 characters) decides where keys are read from: `SWYTCHDRIVE_<NAME>_ACCESS_KEY_ID`, `SWYTCHDRIVE_<NAME>_SECRET_ACCESS_KEY` and optional `SWYTCHDRIVE_<NAME>_SESSION_TOKEN`, with `-` written as `_`. Unknown fields are refused, so a key pasted into an endpoint file fails to load.

| Provider | Required | Derived |
|---|---|---|
| `aws` | `bucket`, `region` | endpoint from region; optional `endpoint` for a VPC or FIPS endpoint |
| `r2` | `bucket`, `account_id` (32 hex) | `https://<account_id>.r2.cloudflarestorage.com`, region `auto` |
| `oci` | `bucket`, `namespace`, `region` | `https://<namespace>.compat.objectstorage.<region>.oci.customer-oci.com`; keys are an OCI Customer Secret Key |
| `other` | `bucket`, `endpoint` | region `us-east-1` unless given |
| local | `root` (absolute path) | |

```toml
# r2-media.toml
name = "r2-media"
kind = "s3"
provider = "r2"
bucket = "media"
account_id = "0123456789abcdef0123456789abcdef"
```

```toml
# backup.toml
name = "backup"
kind = "local"
root = "/srv/backup"
```

### AWS identity

| Setting | What it does |
|---|---|
| keys in `SWYTCHDRIVE_<NAME>_*` | Static keys (or STS keys with the session token). Config files and instance metadata are not read |
| `ambient_credentials = true` | No keys: use the machine's own identity (EC2 instance role, ECS task role, EKS web identity, SSO, environment). Off by default because both sides of a migration often run in the same shell |
| `profile = "name"` | With `ambient_credentials`: use this profile from `~/.aws/config` |
| `[role]` `arn`, `external_id` | Assume this IAM role on top of the keys or the ambient identity. Credentials last an hour and are refreshed; the session name is `swytchdrive`, so the copy shows up as such in CloudTrail. `external_id` is for a cross-account trust policy |

```toml
# aws-archive.toml: a role in the customer's account, reached from the worker's own identity
name = "aws-archive"
kind = "s3"
provider = "aws"
bucket = "acme-archive"
region = "ap-south-1"
ambient_credentials = true

[role]
arn = "arn:aws:iam::123456789012:role/swytchdrive-dest"
external_id = "acme-2026"
```

The role and profile name are checked when the file loads (ARN shape, 12-digit account, allowed characters). Roles and profiles are AWS only.

### Writing: encryption and storage class

These apply to objects SwytchDrive writes to the endpoint. Unset, the bucket's own defaults apply.

| Setting | Providers | What it does |
|---|---|---|
| `[encryption]` `mode = "s3"` | AWS, other | SSE-S3: the service manages the keys |
| `[encryption]` `mode = "kms"`, optional `kms_key_id` | AWS | SSE-KMS with your key (id, ARN or `alias/name`), or the AWS-managed key when unset. An S3 Bucket Key is turned on, so KMS is called once per bucket key instead of once per object |
| `storage_class` | AWS: `STANDARD`, `STANDARD_IA`, `ONEZONE_IA`, `INTELLIGENT_TIERING`, `GLACIER_IR`. R2: `STANDARD`, `STANDARD_IA` | Class for every object written |

R2 and OCI encrypt every object already and take no encryption headers, so `[encryption]` is refused for them. Archive classes (`GLACIER`, `DEEP_ARCHIVE`) are refused: verify reads every object back, and those need a restore first. With KMS, the identity that writes needs `kms:GenerateDataKey` on the key, and the one that verifies needs `kms:Decrypt`.

```toml
[encryption]
mode = "kms"
kms_key_id = "alias/swytchdrive-archive"
```

## Commands

```bash
swytchdrive objects setup                 # once per machine
swytchdrive objects allow oci-archive.toml # approve a destination (--remove to take it back)
swytchdrive objects check r2-media.toml --prefix photos/   # preflight, read-only
swytchdrive objects ls r2-media.toml --prefix photos/
swytchdrive objects plan --from r2-media.toml --to oci-archive.toml \
  --from-prefix photos/ --to-prefix 2026/photos/ --out photos.plan
swytchdrive objects copy photos.plan --approve <hash printed by plan> [--parallel 8]
swytchdrive objects verify photos.plan
```

`check` prints the endpoint's identity, encryption and storage settings, lists up to 1,000 objects under the prefix and reads the first byte of one. That proves the keys or role, region, bucket, list and read permissions (and KMS decrypt) before anything is planned. It never writes: on a destination, a denied write shows up on the first copy batch, which stops there. It also says whether the service refuses overwrites at write time, keeps metadata and pins reads to one version.

The plan file is one SQLite database: the plan rows, then the progress of every object. `copy` records each object as it finishes and continues where it stopped; failed objects are retried on the next run. `--parallel` (1 to 64, default 8) sets how many objects are in flight; Ctrl-C stops after those. A plan file is never overwritten: plan again into a new file.

| What | How it scales |
|---|---|
| Listing | Streamed in pages of 1,000 straight into the plan file; never held in memory |
| Diff | Walks the source in key order with an indexed lookup on the destination |
| Plan hash | SHA-256 streamed over the header and every row; re-checked (and every row re-validated) before copy and verify |
| Progress | One row update per object (SQLite write-ahead log), not a rewrite of the whole state |
| Large objects | Upload part size grows with the object (8 MiB up to 5 GiB) so any object fits in 9,000 parts |

A 200,000-object plan (listing, diff and hash) runs in about 5 seconds in the unit tests.

## Governance

Swytchcode has no S3, R2 or OCI provider and `swy exec` does not carry file bytes, so SwytchDrive registers its own Swytchcode provider, `swytchdrive.engine`, with one method, `swytchdrive.engine.intent.copy_batch`. Before each batch the engine sends a small intent through `swy exec`: job id, batch number, both endpoint names, kinds and buckets, the destination prefix, object count and bytes. No object keys or file contents.

| Part | What it does |
|---|---|
| Batches | Up to 100 objects or 1 GiB; one larger object goes alone |
| Provider | Points at a listener SwytchDrive opens on 127.0.0.1 for each run. The installed manifest points at port 9, so a call without the run's address fails instead of reaching anything |
| Grant | The listener answers only the exact intent the engine is about to send, once, with a fresh random grant. The engine copies the batch only if that grant comes back through `swy`. A call that a policy blocks never reaches the listener, so no grant exists |
| Rule pack | `so-allow-copy-intents` allows only this method (anything else is denied). `so-approved-destinations` blocks destinations not on `lists/objects_destinations.txt`. `so-batch-shape` blocks empty or oversized batches |
| Approved list | Changed only by `swytchdrive objects allow`, a person's command. No assistant tool writes it |

The pack and provider files live in `policies/objects/` and are installed into a separate Swytchcode project, `<data folder>/swy-objects`, so the Drive rules and the object rules never mix. Setup refuses to replace a `policies.json` there that differs from this build's. A refusal stops the copy before any byte of that batch moves, and the state file keeps what earlier batches finished.

Each batch is one Swytchcode command against the plan's monthly quota. Anonymous `swy` allows only two, so sign in first (`swytchdrive login` or `swytchdrive token`).

## Safeguards

| Risk | What happens |
|---|---|
| Overwriting data at the destination | The plan skips existing keys and reports a different-size object under the same name separately. Before each write the object is checked again, and S3 writes also send `If-None-Match: *`. A differing object found later is left untouched and reported as failed. |
| Lost state after a finished write | On retry, an existing destination object is accepted only if its bytes hash the same as the source. |
| Source changed after planning | The size is checked before reading; a changed object fails and needs a new plan. Where the service supports it (S3), the read is pinned to the ETag seen at that check, so an object replaced mid-copy fails instead of mixing two versions. |
| Losing object headers | Content-Type, Cache-Control, Content-Disposition, Content-Encoding, Content-Language and user metadata are copied with each object between object stores. Copies to local disk keep only the bytes. Object tags, ACLs and legal holds are not copied yet. |
| Hostile or odd object keys | Keys with `..`, `.`, empty segments, a leading `/`, backslashes or control characters, or longer than 1,024 bytes are skipped. Keys are printed escaped. |
| A changed or hand-edited plan | The hash is recomputed from the rows before every copy and verify; any edit changes it or fails a row check (prefix mapping, order, size). An unfinished plan (listing stopped) can't be opened. |
| Keys leaking between sides | Each endpoint reads only its own variables; config files and instance metadata are not read when keys are given. |
| Keys over plain HTTP | `http://` is accepted only for localhost test servers. |
| Wrong provider endpoint | R2 and OCI endpoints are derived, never typed; overriding them is refused. |

## Limits and unknowns

- The policy decides per batch, not per object, and sees no object names. Key safety is checked by the engine (see above).
- With a Swytchcode API key, rules saved in the workspace replace local ones (see [F-04](FIXES.md)). A workspace without the objects pack blocks every batch: safe, but the copy cannot run until the pack is saved there.
- Approval holds (`REQUIRES_APPROVAL`) need Swytchcode's Business plan; the pack uses allow and block only.
- `swy policy validate` warns that the intent fields are "not an input" of the custom method. The warning is wrong: the policy tests pass and blocking works with the pinned 2.28.3.
- Same name and same size at the destination counts as already copied; contents are compared only by `verify` on copied objects. Checksum-based comparison is planned.
- Fixed parallelism; adaptive backoff on throttling is planned. Each object in flight can hold up to four parts in memory (32 MiB at the default part size).
- Listing 100 million keys is still sequential per side; ranged parallel listing and inventory-report import are planned.
- Metadata (content type, tags, storage class) is not carried yet. Versions: latest only.
- `If-None-Match` support varies across S3-compatible servers, which is why the explicit check runs first. Not yet confirmed on OCI.
- Not yet run against real AWS, R2 or OCI buckets.

## Testing

`cargo test -p swytchdrive-objects` runs unit tests and local-disk copies. With an S3-compatible server it also runs S3 copies:

```bash
cargo install --locked s3s-fs --version 0.17.0 --features binary
mkdir -p /tmp/s3/test-bucket
s3s-fs --host 127.0.0.1 --port 8014 --access-key testkey --secret-key testsecret /tmp/s3 &
SWYTCHDRIVE_TEST_S3_ENDPOINT=http://127.0.0.1:8014 SWYTCHDRIVE_TEST_S3_BUCKET=test-bucket \
SWYTCHDRIVE_TEST_S3_ACCESS_KEY_ID=testkey SWYTCHDRIVE_TEST_S3_SECRET_ACCESS_KEY=testsecret \
  cargo test -p swytchdrive-objects
```

CI runs the same in the `objects-s3` job.

The rule pack is checked against the pinned `swy` with `swy exec --explain`, which evaluates policies without making a call:

```bash
node scripts/fetch-swy.mjs linux-x64
SWYTCHDRIVE_TEST_REAL_SWY=$PWD/app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu \
  cargo test -p swytchdrive-core --test objects_swy
```

## Sources

Checked 16 December 2026.

- [Apache OpenDAL](https://opendal.apache.org/), crate 0.60.0, Apache-2.0
- [OCI Amazon S3 Compatibility API](https://docs.oracle.com/iaas/Content/Object/Tasks/s3compatibleapi.htm): endpoint format, Customer Secret Keys, SigV4 only
- [Cloudflare R2 Super Slurper](https://developers.cloudflare.com/r2/data-migration/super-slurper/): ETags can differ after migration, so verification uses our own SHA-256
- [Amazon S3 object integrity](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity.html)
- [Swytchcode: build your own provider](https://docs.swytchcode.com/guides/custom-providers/)
- [s3s-fs](https://crates.io/crates/s3s-fs) 0.17.0, Apache-2.0, test server only
