# Object storage (preview)

SwytchDrive copies objects between storage systems companies run: Amazon S3, Cloudflare R2, Oracle OCI Object Storage, other S3-compatible servers and local disk. This is the first step from a Drive-only tool to a migration engine. Google Cloud Storage and Azure Blob come next on the same code.

**Status, 16 December 2026: preview, CLI only.** Copy only: no overwrite, no delete. Not yet behind Swytchcode policies or the desktop app, and not offered to the assistant. Tested against local disk and an S3-compatible test server, not yet against AWS, R2 or OCI accounts.

## Contents

- [How it works](#how-it-works)
- [Endpoint files](#endpoint-files)
- [Commands](#commands)
- [Safeguards](#safeguards)
- [Limits and unknowns](#limits-and-unknowns)
- [Testing](#testing)
- [Sources](#sources)

## How it works

| Step | Command | Changes anything? |
|---|---|---|
| 1. Describe each side | an endpoint file (no secrets) | No |
| 2. List | `swytchdrive objects ls` | No |
| 3. Plan | `swytchdrive objects plan` lists both sides, skips keys that already exist at the destination, prints a plan hash | No |
| 4. Approve and copy | `swytchdrive objects copy <plan> --approve <hash>` streams each object, SHA-256 while reading | Writes new objects only |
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

AWS only: `ambient_credentials = true` uses the machine's own identity (IAM role, profile, workload identity) when no keys are set. It is off by default because both sides of a migration often run in the same shell.

## Commands

```bash
swytchdrive objects ls r2-media.toml --prefix photos/
swytchdrive objects plan --from r2-media.toml --to oci-archive.toml \
  --from-prefix photos/ --to-prefix 2026/photos/ --out photos.plan.json
swytchdrive objects copy photos.plan.json --approve <hash printed by plan>
swytchdrive objects verify photos.plan.json
```

`copy` saves progress after every object in `<plan>.state.json` and continues where it stopped. Ctrl-C stops after the current object.

## Safeguards

| Risk | What happens |
|---|---|
| Overwriting data at the destination | The plan skips existing keys. Before each write the object is checked again, and S3 writes also send `If-None-Match: *`. A differing object found later is left untouched and reported as failed. |
| Lost state after a finished write | On retry, an existing destination object is accepted only if its bytes hash the same as the source. |
| Source changed after planning | The size is checked before reading; a changed object fails and needs a new plan. |
| Hostile or odd object keys | Keys with `..`, `.`, empty segments, a leading `/`, backslashes or control characters, or longer than 1,024 bytes are skipped. Keys are printed escaped. |
| A changed or hand-edited plan | Copy needs the exact plan hash; loading re-checks every item against the plan's prefixes. |
| Keys leaking between sides | Each endpoint reads only its own variables; config files and instance metadata are not read when keys are given. |
| Keys over plain HTTP | `http://` is accepted only for localhost test servers. |
| Wrong provider endpoint | R2 and OCI endpoints are derived, never typed; overriding them is refused. |

## Limits and unknowns

- Not governed by Swytchcode yet. The catalog has no S3, R2 or OCI provider, and `swy exec` is not built for file bytes. The planned design sends a small intent call per batch through Swytchcode before bytes move; it needs the checks listed in the [roadmap](ROADMAP.md#object-storage-engine).
- Listing holds every key in memory. Fine for hundreds of thousands of objects, not for hundreds of millions; inventory-report import is planned.
- One object at a time; parts of a large object upload four at a time in 8 MiB parts.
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

## Sources

Checked 16 December 2026.

- [Apache OpenDAL](https://opendal.apache.org/), crate 0.60.0, Apache-2.0
- [OCI Amazon S3 Compatibility API](https://docs.oracle.com/iaas/Content/Object/Tasks/s3compatibleapi.htm): endpoint format, Customer Secret Keys, SigV4 only
- [Cloudflare R2 Super Slurper](https://developers.cloudflare.com/r2/data-migration/super-slurper/): ETags can differ after migration, so verification uses our own SHA-256
- [Amazon S3 object integrity](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity.html)
- [Swytchcode: build your own provider](https://docs.swytchcode.com/guides/custom-providers/)
- [s3s-fs](https://crates.io/crates/s3s-fs) 0.17.0, Apache-2.0, test server only
