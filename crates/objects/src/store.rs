//! One open endpoint. Every byte read is hashed; every write refuses to replace an existing object
//! where the service can promise that.

use crate::endpoint::{EncryptionMode, Endpoint, Location};
use anyhow::{bail, ensure, Context, Result};
use opendal::{layers::RetryLayer, services, ErrorKind, Operator};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

/// Read in 8 MiB pieces, and upload parts of at least that: big enough for S3 multipart (5 MiB
/// minimum part), small enough for the 2 GB demo VM.
pub const CHUNK: usize = 8 << 20;
const PARALLEL_PARTS: usize = 4;
/// Multipart services allow 10,000 parts; leave room for a short last part and rounding.
const MAX_PARTS: u64 = 9_000;
/// S3's largest part.
const MAX_PART: u64 = 5 << 30;
/// Listing pages handed to the caller.
const LIST_PAGE: usize = 1_000;

/// Upload part size for an object: 8 MiB, or larger so the object fits in [`MAX_PARTS`] parts,
/// rounded up to a whole MiB. A 1 TiB object uses 117 MiB parts; at most 5 GiB.
pub fn part_size(object_bytes: u64) -> usize {
    let mib = 1u64 << 20;
    let need = object_bytes.div_ceil(MAX_PARTS).div_ceil(mib) * mib;
    need.clamp(CHUNK as u64, MAX_PART) as usize
}

fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        opendal::install_default();
        tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("tokio runtime")
    })
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Obj {
    pub key: String,
    pub bytes: u64,
}

pub struct Store {
    pub name: String,
    op: Operator,
    /// Local disk listings don't always carry sizes; S3 listings always do.
    local: bool,
}

/// What a preflight found. See [`Store::check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Objects seen under the prefix, up to 1,000.
    pub listed: usize,
    /// More than 1,000 objects are there.
    pub more: bool,
    /// The object whose first byte was read, if there was one.
    pub read: Option<String>,
    /// Writes here refuse to replace an existing object at write time.
    pub guards_overwrite: bool,
    /// Headers and user metadata can be kept on writes here.
    pub keeps_metadata: bool,
    /// Reads can be pinned to one version.
    pub pins_reads: bool,
}

/// What a copy wrote, as measured from the bytes themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    pub bytes: u64,
    pub sha256: String,
}

impl Store {
    /// Open an endpoint with keys from `env` (usually `std::env::var`).
    pub fn open(e: &Endpoint, env: impl Fn(&str) -> Option<String>) -> Result<Store> {
        e.check()?;
        rt(); // installs OpenDAL's HTTP transport and executor first
        let op = match &e.location {
            Location::Local { root } => {
                let root = root.to_str().context("local root must be valid UTF-8")?;
                Operator::new(services::Fs::default().root(root))?
            }
            Location::S3 { bucket, ambient_credentials, profile, role, encryption, storage_class, .. } => {
                let r = e.resolve()?;
                let mut b = services::S3::default().bucket(bucket).region(&r.region);
                if let Some(url) = &r.endpoint {
                    b = b.endpoint(url);
                }
                let [id_var, secret_var, token_var] = e.key_vars();
                match (env(&id_var), env(&secret_var)) {
                    (Some(id), Some(secret)) => {
                        // Never read ~/.aws or the instance identity when keys are given: the other side
                        // of the migration may live in the same shell.
                        b = b.access_key_id(&id).secret_access_key(&secret).disable_config_load().disable_ec2_metadata();
                        if let Some(t) = env(&token_var) {
                            b = b.session_token(&t);
                        }
                    }
                    (None, None) if *ambient_credentials => {
                        if let Some(p) = profile {
                            b = b.profile(p);
                        }
                    }
                    _ => bail!("set {id_var} and {secret_var} for endpoint {:?}", e.name),
                }
                if let Some(r) = role {
                    // Short-lived role credentials on top of the base identity; the session name shows in CloudTrail.
                    b = b.role_arn(&r.arn).role_session_name("swytchdrive");
                    if let Some(x) = &r.external_id {
                        b = b.external_id(x);
                    }
                }
                if let Some(enc) = encryption {
                    b = match (enc.mode, &enc.kms_key_id) {
                        (EncryptionMode::S3, _) => b.server_side_encryption_with_s3_key(),
                        (EncryptionMode::Kms, Some(k)) => b.server_side_encryption_with_customer_managed_kms_key(k),
                        (EncryptionMode::Kms, None) => b.server_side_encryption_with_aws_managed_kms_key(),
                    };
                    if enc.mode == EncryptionMode::Kms {
                        // One data key per bucket instead of one KMS call per object: far fewer requests and cost.
                        b = b.server_side_encryption_bucket_key_enabled(true);
                    }
                }
                if let Some(c) = storage_class {
                    b = b.default_storage_class(c);
                }
                Operator::new(b)?
            }
        };
        let op = op.layer(RetryLayer::new().with_jitter().with_max_times(5));
        Ok(Store { name: e.name.clone(), op, local: matches!(e.location, Location::Local { .. }) })
    }

    /// Every object under `prefix`, sorted by key. Folders are not objects. Holds the whole
    /// listing: for big buckets use [`Store::list_pages`].
    pub fn list(&self, prefix: &str) -> Result<Vec<Obj>> {
        let mut out = Vec::new();
        self.list_pages(prefix, |page| {
            out.extend_from_slice(page);
            Ok(())
        })?;
        out.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(out)
    }

    /// Stream every object under `prefix` to `each`, a page of up to 1,000 at a time, in the
    /// order the service lists them. Folders are not objects.
    pub fn list_pages(&self, prefix: &str, mut each: impl FnMut(&[Obj]) -> Result<()>) -> Result<()> {
        use futures::TryStreamExt;
        crate::keys::check_prefix(prefix)?;
        rt().block_on(async {
            let mut lister = self.op.lister_with(prefix).recursive(true).await.with_context(|| format!("listing {}", self.name))?;
            let mut page = Vec::with_capacity(LIST_PAGE);
            while let Some(en) = lister.try_next().await.with_context(|| format!("listing {}", self.name))? {
                if en.metadata().is_dir() || en.path().ends_with('/') {
                    continue;
                }
                let bytes = match en.metadata().content_length() {
                    // A local listing may leave the size out; ask the disk. S3 sizes are exact.
                    0 if self.local => self.op.stat(en.path()).await?.content_length(),
                    n => n,
                };
                page.push(Obj { key: en.path().to_string(), bytes });
                if page.len() == LIST_PAGE {
                    each(&page)?;
                    page.clear();
                }
            }
            if !page.is_empty() {
                each(&page)?;
            }
            Ok(())
        })
    }

    /// Read-only preflight: list up to one page under `prefix` and read the first byte of the first
    /// object. Proves the credentials, region, bucket and read access (and KMS decrypt) work before a
    /// plan or copy. Writes nothing: SwytchDrive never leaves test objects behind.
    pub fn check(&self, prefix: &str) -> Result<Check> {
        use futures::TryStreamExt;
        crate::keys::check_prefix(prefix)?;
        rt().block_on(async {
            let mut lister = self.op.lister_with(prefix).recursive(true).await.with_context(|| format!("listing {}", self.name))?;
            let (mut seen, mut first) = (0usize, None);
            while let Some(en) = lister.try_next().await.with_context(|| format!("listing {}", self.name))? {
                if en.metadata().is_dir() || en.path().ends_with('/') {
                    continue;
                }
                if seen == LIST_PAGE {
                    break;
                }
                seen += 1;
                if first.is_none() && crate::keys::check_key(en.path()).is_ok() {
                    first = Some(en.path().to_string());
                }
            }
            let read = match &first {
                Some(k) => {
                    let size = self.op.stat(k).await.with_context(|| format!("checking {k} in {}", self.name))?.content_length();
                    if size > 0 {
                        self.op.read_with(k).range(0..1).await.with_context(|| format!("reading {k} in {}", self.name))?;
                    }
                    Some(k.clone())
                }
                None => None,
            };
            let cap = self.op.info().capability();
            Ok(Check {
                listed: seen,
                more: seen == LIST_PAGE,
                read,
                guards_overwrite: cap.write_with_if_not_exists(),
                keeps_metadata: !self.local && cap.write_with_user_metadata(),
                pins_reads: cap.read_with_if_match(),
            })
        })
    }

    pub fn exists(&self, key: &str) -> Result<bool> {
        crate::keys::check_key(key)?;
        rt().block_on(async { Ok(self.op.exists(key).await?) })
    }

    /// True when this service can refuse to overwrite at write time (S3 If-None-Match, local create_new).
    pub fn guards_overwrite(&self) -> bool {
        self.op.info().capability().write_with_if_not_exists()
    }

    /// Stream `src_key` from this store into `dst_key` on `dst`, hashing as it goes.
    /// Fails if the size read differs from `expect_bytes` or if `dst_key` already exists.
    pub fn copy_to(&self, dst: &Store, src_key: &str, dst_key: &str, expect_bytes: u64) -> Result<Copied> {
        crate::keys::check_key(src_key)?;
        crate::keys::check_key(dst_key)?;
        rt().block_on(async {
            // Check first on every service, then also ask the service to refuse at write time where it
            // can: an S3-compatible server that ignores If-None-Match still gets the first check.
            ensure!(!dst.op.exists(dst_key).await?, "{dst_key} already exists in {}", dst.name);
            let guarded = dst.guards_overwrite();
            let meta = self.op.stat(src_key).await.with_context(|| format!("checking {src_key} in {}", self.name))?;
            let size = meta.content_length();
            ensure!(size == expect_bytes, "{src_key} is {size} bytes now, plan says {expect_bytes}; plan again");
            // Pin the version we just measured: if the object is replaced mid-copy, the read fails
            // instead of stitching two versions together.
            let mut open = self.op.reader_with(src_key);
            if let Some(etag) = meta.etag().filter(|_| self.op.info().capability().read_with_if_match()) {
                open = open.if_match(etag);
            }
            let reader = open.await.with_context(|| format!("opening {src_key} in {}", self.name))?;
            let mut w = dst.op.writer_with(dst_key).chunk(part_size(size)).concurrent(PARALLEL_PARTS).if_not_exists(guarded);
            // Object storage keeps headers and user metadata with the object; local disk has nowhere to put them.
            if !dst.local {
                if let Some(v) = meta.content_type() {
                    w = w.content_type(v);
                }
                if let Some(v) = meta.cache_control() {
                    w = w.cache_control(v);
                }
                if let Some(v) = meta.content_disposition() {
                    w = w.content_disposition(v);
                }
                if let Some(v) = meta.content_encoding() {
                    w = w.content_encoding(v);
                }
                if let Some(v) = meta.content_language() {
                    w = w.content_language(v);
                }
                if let Some(um) = meta.user_metadata().filter(|u| !u.is_empty() && dst.op.info().capability().write_with_user_metadata()) {
                    w = w.user_metadata(um.into_iter().map(|(k, v)| (k.to_string(), v.to_string())));
                }
            }
            let mut w = w.await.map_err(|e| exists_err(e, dst_key, &dst.name))?;
            let mut h = Sha256::new();
            let mut off = 0u64;
            while off < size {
                let end = size.min(off + CHUNK as u64);
                let bytes = reader.read(off..end).await.with_context(|| format!("reading {src_key}"))?.to_bytes();
                ensure!(!bytes.is_empty(), "{src_key} ended early at {off} of {size} bytes");
                h.update(&bytes);
                off += bytes.len() as u64;
                w.write(bytes).await?;
            }
            ensure!(off == expect_bytes, "{src_key} is {off} bytes, plan says {expect_bytes}");
            w.close().await.map_err(|e| exists_err(e, dst_key, &dst.name))?;
            let landed = dst.op.stat(dst_key).await?.content_length();
            ensure!(landed == off, "{dst_key} landed with {landed} bytes, expected {off}");
            Ok(Copied { bytes: off, sha256: hex(&h.finalize()) })
        })
    }

    /// Read an object back and hash it.
    pub fn digest(&self, key: &str) -> Result<Copied> {
        crate::keys::check_key(key)?;
        rt().block_on(async {
            let size = self.op.stat(key).await.with_context(|| format!("checking {key} in {}", self.name))?.content_length();
            let reader = self.op.reader(key).await.with_context(|| format!("opening {key} in {}", self.name))?;
            let mut h = Sha256::new();
            let mut off = 0u64;
            while off < size {
                let bytes = reader.read(off..size.min(off + CHUNK as u64)).await?.to_bytes();
                ensure!(!bytes.is_empty(), "{key} ended early at {off} of {size} bytes");
                off += bytes.len() as u64;
                h.update(&bytes);
            }
            Ok(Copied { bytes: off, sha256: hex(&h.finalize()) })
        })
    }
}

fn exists_err(e: opendal::Error, key: &str, store: &str) -> anyhow::Error {
    if e.kind() == ErrorKind::ConditionNotMatch {
        anyhow::anyhow!("{key} already exists in {store}; nothing was overwritten")
    } else {
        anyhow::Error::new(e).context(format!("writing {key} to {store}"))
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_size_grows_so_any_object_fits_in_the_part_limit() {
        assert_eq!(part_size(0), CHUNK);
        assert_eq!(part_size(10 << 30), CHUNK, "10 GiB still uses 8 MiB parts");
        let tib = 1u64 << 40;
        assert_eq!(part_size(tib), 117 << 20);
        for size in [CHUNK as u64 * 9_000 + 1, tib, 48 * tib] {
            assert!(size.div_ceil(part_size(size) as u64) <= 10_000, "{size}");
        }
        assert_eq!(part_size(u64::MAX), 5 << 30, "never above S3's largest part");
    }
}
