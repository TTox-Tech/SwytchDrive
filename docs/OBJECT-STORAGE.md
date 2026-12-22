# Object storage (preview)

SwytchDrive copies objects between storage systems companies run: Amazon S3, Cloudflare R2, Oracle OCI Object Storage, other S3-compatible servers, Google Cloud Storage, Azure Blob Storage and local disk. This is the first step from a Drive-only tool to a migration engine.

**Status, 16 December 2026: preview, CLI only.** Copy only: no overwrite, no delete. Every copy batch is checked by a Swytchcode policy before its bytes move ([governance](#governance)). Not yet in the desktop app and not offered to the assistant. Tested against local disk and three local test servers (S3-compatible, fake-gcs-server for Google Cloud Storage, Azurite for Azure Blob), not yet against real AWS, R2, OCI, GCS or Azure accounts. Endpoints can be added from the desktop app's account form and managed in Settings › Storage endpoints (test, approve as destination, keys, forget); copies still run from the CLI.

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
| 0. Once | `swytchdrive objects setup`, then `swytchdrive objects allow <dest.toml>` (or Accounts › the account › Allow copies) for each approved destination. The approval covers the settings as they are now (F-205) | Local Swytchcode project only |
| 1. Describe each side | an endpoint file (no secrets) | No |
| 2. List | `swytchdrive objects ls` | No |
| 3. Plan | `swytchdrive objects plan` streams both listings into a new plan file (SQLite), skips keys that already exist at the destination, prints a plan hash. In the app, Plan does this and starts the copy. A saved endpoint to endpoint spec does the same from `swytchdrive plan --spec`, the wizard's Build plan or the agent's `plan_from_spec`, into `<data>/objects-plans/` (several folders and folders left out are fine, F-206) | No |
| 4. Approve and copy | `swytchdrive objects copy <plan> --approve <hash>` asks Swytchcode before each batch, then streams each object, SHA-256 while reading | Writes new objects only |
| 5. Verify | `swytchdrive objects verify <plan>` re-reads every streamed object from the destination, or compares the service's checksum for a server-side copy | No |

The code lives in `crates/objects` (`swytchdrive-objects`) and is built on [Apache OpenDAL](https://opendal.apache.org/) 0.60 with only the `s3`, `gcs`, `azblob` and `fs` services compiled in.

### Route: server-side or streamed

`objects plan` prints the route and what it moves before anyone approves:

| Route | When | Bytes through this machine | Verify |
|---|---|---|---|
| Server-side | Source and destination are the **same endpoint** (same file, same keys), another prefix, and the service can copy (S3 CopyObject and UploadPartCopy, GCS rewrite, Azure Copy Blob) | None | Compares the service's MD5 carried over by the copy (GCS, Azure, single-part S3 ETag); where none is kept, both copies are read back and hashed once at copy time |
| Streamed | Everything else, including two endpoints on the same bucket with different keys, and anything to or from local disk | Read from source, written to destination, read again by verify | SHA-256 of the bytes read during the copy, compared with a re-read |

Two endpoints never copy server-side even on one provider: the destination's keys would need read access to the source, which is exactly what separate endpoints keep apart. Copying between two buckets of one account server-side is not supported by OpenDAL 0.60 and is planned (BE-11b). Each streamed line names how the provider bills reads ("R2 charges no egress", "billed as data transfer out unless this machine runs in the same region"); SwytchDrive prints no prices, because list prices change.

## Endpoint files

TOML, one per side. The `name` (a-z, 0-9, `-`, up to 32 characters) decides where keys are read from: `SWYTCHDRIVE_<NAME>_ACCESS_KEY_ID`, `SWYTCHDRIVE_<NAME>_SECRET_ACCESS_KEY` and optional `SWYTCHDRIVE_<NAME>_SESSION_TOKEN`, with `-` written as `_`. Unknown fields are refused, so a key pasted into an endpoint file fails to load.

| Provider | Required | Derived |
|---|---|---|
| `aws` | `bucket`, `region` | endpoint from region; optional `endpoint` for a VPC or FIPS endpoint |
| `r2` | `bucket`, `account_id` (32 hex) | `https://<account_id>.r2.cloudflarestorage.com`, region `auto` |
| `oci` | `bucket`, `namespace`, `region` | `https://<namespace>.compat.objectstorage.<region>.oci.customer-oci.com`; keys are an OCI Customer Secret Key |
| `other` | `bucket`, `endpoint` | region `us-east-1` unless given |
| `kind = "gcs"` | `bucket` (GCS naming rules: no `goog` prefix, no `google`) | `https://storage.googleapis.com`; optional `endpoint` only for Private Service Connect or a local emulator; optional `storage_class` (`STANDARD`, `NEARLINE`, `COLDLINE`, `ARCHIVE`) |
| `kind = "azure"` | `account` (3-24 lowercase letters and digits), `container` | `https://<account>.blob.core.windows.net`; optional `endpoint` for sovereign clouds, a private endpoint or Azurite; `sas = true` to use a SAS token instead of the account key |
| local | `root` (absolute path) | |

Secrets per type, keychain first (`swytchdrive objects keys <name>` or the app's key card), then the environment:

| Type | Secret | Variable | Without a saved secret |
|---|---|---|---|
| S3, R2, OCI, other | access key pair | `SWYTCHDRIVE_<NAME>_ACCESS_KEY_ID`, `_SECRET_ACCESS_KEY`, optional `_SESSION_TOKEN` | AWS only, with `ambient_credentials = true`: this machine's AWS identity |
| GCS | service account key file (JSON) | `SWYTCHDRIVE_<NAME>_GCS_CREDENTIALS` (JSON or its base64), or a short-lived `SWYTCHDRIVE_<NAME>_GCS_TOKEN` | With `ambient_credentials = true`: workload identity, an attached service account or `gcloud` application default credentials |
| Azure | account key, or SAS token with `sas = true` | `SWYTCHDRIVE_<NAME>_AZURE_ACCOUNT_KEY` or `SWYTCHDRIVE_<NAME>_AZURE_SAS_TOKEN` | With `ambient_credentials = true`: Microsoft Entra workload identity, managed identity or `az login` |

When a secret is given, machine credentials and config files are not read, so a source and a destination in one shell never pick up each other's identity. The app's account form offers this machine's identity first for GCS, as the safest default for a worker in the customer's cloud.

```toml
# gcs-archive.toml: a bucket reached with the worker's own Google identity
name = "gcs-archive"
kind = "gcs"
bucket = "acme-archive-eu"
ambient_credentials = true
storage_class = "NEARLINE"
```

```toml
# azure-media.toml: a container reached with a SAS token from the keychain
name = "azure-media"
kind = "azure"
account = "acmemedia"
container = "media"
sas = true
```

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
swytchdrive objects endpoints              # saved endpoints, keys and approval
swytchdrive objects forget oci-archive      # forget a saved endpoint (the bucket is untouched)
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
| Approved list | Holds each name with a hash of its settings, so a changed bucket or account needs a new approval. Changed only by a person: `swytchdrive objects allow`, saving a destination in the account form, or its page under Accounts. No assistant tool writes it |

The pack and provider files live in `policies/objects/` and are installed into a separate Swytchcode project, `<data folder>/swy-objects`, so the Drive rules and the object rules never mix. Setup refuses to replace a `policies.json` there that differs from this build's. A refusal stops the copy before any byte of that batch moves, and the state file keeps what earlier batches finished.

Each batch is one Swytchcode command against the plan's monthly quota. Anonymous `swy` allows only two, so sign in first (`swytchdrive login` or `swytchdrive token`).

## Safeguards

| Risk | What happens |
|---|---|
| Overwriting data at the destination | The plan skips existing keys and reports a different-size object under the same name separately. Before each write the object is checked again, and writes also ask the service to refuse an existing object (S3 `If-None-Match: *`, GCS `ifGenerationMatch=0`, Azure `If-None-Match: *`), server-side copies included. A differing object found later is left untouched and reported as failed. |
| Lost state after a finished write | On retry, an existing destination object is accepted only if its bytes hash the same as the source. |
| Source changed after planning | The size is checked before reading; a changed object fails and needs a new plan. Where the service supports it (S3), the read is pinned to the ETag seen at that check, so an object replaced mid-copy fails instead of mixing two versions. A server-side copy names the version it measured where the service has versions (GCS generations, S3 and Azure version ids); otherwise the copy is accepted only if the carried MD5 matches the source as measured, or the source's ETag is unchanged after both copies hash the same. |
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
- Not yet run against real AWS, R2, OCI, GCS or Azure accounts. Azure Copy Blob can finish asynchronously across accounts; inside one account it is expected to finish before it answers, and SwytchDrive checks the landed size and checksum either way (unverified on real Azure).
- A large object interrupted mid-upload starts again from its first part on the next run; parts are not checkpointed (OpenDAL 0.60 does not expose a resumable multipart upload). Planned as BE-11b.
- Object tags, ACLs, object lock and legal holds are not copied. GCS custom metadata and Azure metadata travel like S3 user metadata.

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

The same test file covers Google Cloud Storage and Azure Blob against local emulators:

```bash
GOBIN=/tmp/tools go install github.com/fsouza/fake-gcs-server@v1.56.1
mkdir -p /tmp/gcs/test-bucket
/tmp/tools/fake-gcs-server -scheme http -host 127.0.0.1 -port 4443 -backend memory -data /tmp/gcs -public-host 127.0.0.1:4443 &
docker run -d -p 127.0.0.1:10000:10000 mcr.microsoft.com/azure-storage/azurite@sha256:c26024d62bf4a5b88a40968afd217234c00e1fc9a4790dc6105d1ca7979f6eec \
  azurite-blob --blobHost 0.0.0.0 --blobPort 10000 --skipApiVersionCheck --disableTelemetry
python3 tests/azurite_container.py http://127.0.0.1:10000/devstoreaccount1 test-container
SWYTCHDRIVE_TEST_GCS_ENDPOINT=http://127.0.0.1:4443 SWYTCHDRIVE_TEST_GCS_BUCKET=test-bucket \
SWYTCHDRIVE_TEST_AZURE_ENDPOINT=http://127.0.0.1:10000/devstoreaccount1 SWYTCHDRIVE_TEST_AZURE_CONTAINER=test-container \
  cargo test -p swytchdrive-objects
```

Each service runs the same suite: seed from disk, a server-side copy inside the bucket (verified, re-run without rewriting, a clash left untouched), a streamed copy back to disk, and a streamed copy between two endpoints on one bucket. CI runs all three in the `objects-s3` job (name kept because it is a required check).

The rule pack is checked against the pinned `swy` with `swy exec --explain`, which evaluates policies without making a call:

```bash
node scripts/fetch-swy.mjs linux-x64
SWYTCHDRIVE_TEST_REAL_SWY=$PWD/app/src-tauri/binaries/swy-x86_64-unknown-linux-gnu \
  cargo test -p swytchdrive-core --test objects_swy
```

## Sources

Checked 16 December 2026; GCS and Azure rows 21 December 2026.

- [Apache OpenDAL](https://opendal.apache.org/), crate 0.60.0, Apache-2.0
- OpenDAL 0.60 `services-gcs` and `services-azblob` source: credential order, copy (GCS rewrite, Azure Copy Blob and Put Block From URL), conditional writes
- [Cloud Storage bucket naming](https://cloud.google.com/storage/docs/buckets#naming) and [storage classes](https://cloud.google.com/storage/docs/storage-classes)
- [Azure container naming](https://learn.microsoft.com/rest/api/storageservices/naming-and-referencing-containers--blobs--and-metadata) and [storage account names](https://learn.microsoft.com/azure/storage/common/storage-account-overview#storage-account-name)
- [fake-gcs-server](https://github.com/fsouza/fake-gcs-server) v1.56.1 (BSD-2-Clause) and [Azurite](https://github.com/Azure/Azurite) 3.38.0 (MIT), test only
- [OCI Amazon S3 Compatibility API](https://docs.oracle.com/iaas/Content/Object/Tasks/s3compatibleapi.htm): endpoint format, Customer Secret Keys, SigV4 only
- [Cloudflare R2 Super Slurper](https://developers.cloudflare.com/r2/data-migration/super-slurper/): ETags can differ after migration, so verification uses our own SHA-256
- [Amazon S3 object integrity](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity.html)
- [Swytchcode: build your own provider](https://docs.swytchcode.com/guides/custom-providers/)
- [s3s-fs](https://crates.io/crates/s3s-fs) 0.17.0, Apache-2.0, test server only
