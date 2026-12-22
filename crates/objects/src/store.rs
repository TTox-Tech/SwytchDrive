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
    /// What this store was opened from. Two stores from the same endpoint can copy server-side.
    endpoint: Endpoint,
    op: Operator,
    /// Local disk listings don't always carry sizes; S3 listings always do.
    local: bool,
    /// When the next bytes may be read, for a copy with a speed limit. Shared by all workers.
    pace: Option<(u64, std::sync::Mutex<std::time::Instant>)>,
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
    /// How the copy is checked later. A SHA-256 (64 hex characters) of the bytes read from the
    /// source, or, for a server-side copy that never passed through this machine, the service's own
    /// checksum of the source as `md5:<value>` or `etag:<value>`, which the copy must carry over.
    pub checksum: String,
}

/// How a plan's bytes travel. See [`Store::route`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Inside one bucket or container: the service copies, nothing passes through this machine.
    ServerSide,
    /// Read from the source and written to the destination by this machine.
    Streamed,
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
            Location::Gcs { bucket, endpoint, ambient_credentials, storage_class } => {
                let mut b = services::Gcs::default().bucket(bucket);
                if let Some(u) = endpoint {
                    b = b.endpoint(u);
                }
                let [var] = <[String; 1]>::try_from(e.secret_vars()).expect("one GCS secret");
                let token_var = e.gcs_token_var();
                match (env(&var), env(&token_var)) {
                    (Some(key), _) => b = b.credential(&gcs_credential(&key).with_context(|| format!("{var} is not a Google service account key"))?).disable_config_load().disable_vm_metadata(),
                    (None, Some(t)) => {
                        ensure!(t.len() <= 4096 && t.bytes().all(|c| c.is_ascii_graphic()), "{token_var} is not an access token");
                        b = b.token(t).disable_config_load().disable_vm_metadata();
                    }
                    (None, None) if *ambient_credentials => {}
                    _ => bail!("save a service account key for endpoint {:?} (or set {var} or {token_var})", e.name),
                }
                if let Some(c) = storage_class {
                    b = b.default_storage_class(c);
                }
                Operator::new(b)?
            }
            Location::Azure { account, container, ambient_credentials, sas, .. } => {
                let url = e.azure_endpoint().expect("azure");
                let mut b = services::Azblob::default().container(container).account_name(account).endpoint(&url);
                let [var] = <[String; 1]>::try_from(e.secret_vars()).expect("one Azure secret");
                match env(&var) {
                    Some(v) if *sas => {
                        let t = v.trim().trim_start_matches('?');
                        ensure!(t.contains("sig=") && t.len() <= 4096 && t.bytes().all(|c| c.is_ascii_graphic()), "{var} is not a SAS token");
                        b = b.sas_token(t);
                    }
                    Some(k) => {
                        use base64::Engine;
                        ensure!(base64::engine::general_purpose::STANDARD.decode(k.trim()).is_ok_and(|d| d.len() >= 32), "{var} is not a storage account key");
                        b = b.account_key(k.trim());
                    }
                    None if *ambient_credentials => {}
                    None => bail!("save the {} for endpoint {:?} (or set {var})", if *sas { "SAS token" } else { "account key" }, e.name),
                }
                Operator::new(b)?
            }
        };
        let op = op.layer(RetryLayer::new().with_jitter().with_max_times(5));
        Ok(Store { name: e.name.clone(), endpoint: e.clone(), op, local: matches!(e.location, Location::Local { .. }), pace: None })
    }

    /// Read at most this many bytes a second from here in [`Store::copy_to`], over all copies.
    pub fn limit(&mut self, bytes_per_sec: Option<u64>) {
        self.pace = bytes_per_sec.filter(|b| *b > 0).map(|b| (b, std::sync::Mutex::new(std::time::Instant::now())));
    }

    /// Book `bytes` on the shared clock and say how long to wait before going on.
    fn booked(&self, bytes: usize) -> std::time::Duration {
        let Some((rate, next)) = &self.pace else { return Default::default() };
        let now = std::time::Instant::now();
        let mut next = next.lock().unwrap_or_else(|e| e.into_inner());
        *next = (*next).max(now) + std::time::Duration::from_secs_f64(bytes as f64 / *rate as f64);
        next.saturating_duration_since(now)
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

    /// Server-side when both stores are the same endpoint and the service can copy; otherwise
    /// streamed. Different endpoints never copy server-side, even on one provider: their keys
    /// differ, and the destination's keys would need read access to the source.
    pub fn route(&self, dst: &Store) -> Route {
        if self.endpoint == dst.endpoint && !self.local && self.op.info().capability().copy() {
            Route::ServerSide
        } else {
            Route::Streamed
        }
    }

    /// Copy inside this store without the bytes leaving the service. Same promises as
    /// [`Store::copy_to`]: the size must match the plan, the source version is pinned, nothing is
    /// overwritten. The result carries the service's checksum where the copy keeps it; otherwise
    /// both sides are read back and hashed, so a copy is never recorded unchecked.
    pub fn copy_inside(&self, src_key: &str, dst_key: &str, expect_bytes: u64) -> Result<Copied> {
        crate::keys::check_key(src_key)?;
        crate::keys::check_key(dst_key)?;
        let cap = self.op.info().capability();
        let meta = rt().block_on(async {
            ensure!(!self.op.exists(dst_key).await?, "{dst_key} already exists in {}", self.name);
            let meta = self.op.stat(src_key).await.with_context(|| format!("checking {src_key} in {}", self.name))?;
            let size = meta.content_length();
            ensure!(size == expect_bytes, "{src_key} is {size} bytes now, plan says {expect_bytes}; plan again");
            let mut c = self.op.copy_with(src_key, dst_key).if_not_exists(cap.copy_with_if_not_exists());
            // Copy the version just measured where the service names versions (GCS generations,
            // S3 and Azure version ids). OpenDAL's copy if_match is a destination condition, so it
            // is never used for this.
            if let Some(v) = meta.version().filter(|_| cap.copy_with_source_version()) {
                c = c.source_version(v.to_string());
            }
            // Azure's block copy (Put Block From URL) needs the source readable by URL, which a
            // shared key does not give; one Copy Blob inside an account needs no such grant.
            if cap.copy_can_multi() && self.endpoint.kind() != "azure" {
                c = c.chunk(part_size(size)).concurrent(PARALLEL_PARTS);
            }
            c.await.map_err(|e| exists_err(e, dst_key, &self.name))?;
            Ok::<_, anyhow::Error>(meta)
        })?;
        let landed = rt().block_on(self.op.stat(dst_key))?;
        ensure!(landed.content_length() == expect_bytes, "{dst_key} landed with {} bytes, expected {expect_bytes}", landed.content_length());
        if let Some(sum) = carried_checksum(&meta, &landed) {
            return Ok(Copied { bytes: expect_bytes, checksum: sum });
        }
        let (a, b) = (self.digest(src_key)?, self.digest(dst_key)?);
        ensure!(a == b, "{dst_key} does not match {src_key} after the copy");
        // Same bytes, but are they the bytes that were planned? The source must not have changed.
        let now = rt().block_on(self.op.stat(src_key))?;
        ensure!(now.etag() == meta.etag() && now.version() == meta.version(), "{src_key} changed during the copy; plan again");
        Ok(a)
    }

    /// Check a copied object against what was recorded when it was copied: re-read and hash for a
    /// SHA-256, or compare the service's checksum for a server-side copy (no bytes read).
    pub fn matches(&self, key: &str, bytes: u64, recorded: &str) -> Result<bool> {
        if recorded.contains(':') {
            let meta = rt().block_on(self.op.stat(key)).with_context(|| format!("checking {key} in {}", self.name))?;
            let now = carried_checksum(&meta, &meta);
            return Ok(meta.content_length() == bytes && now.as_deref() == Some(recorded));
        }
        Ok(matches!(self.digest(key), Ok(got) if got.checksum == recorded && got.bytes == bytes))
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
                let wait = self.booked(bytes.len());
                w.write(bytes).await?;
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
            }
            ensure!(off == expect_bytes, "{src_key} is {off} bytes, plan says {expect_bytes}");
            w.close().await.map_err(|e| exists_err(e, dst_key, &dst.name))?;
            let landed = dst.op.stat(dst_key).await?.content_length();
            ensure!(landed == off, "{dst_key} landed with {landed} bytes, expected {off}");
            Ok(Copied { bytes: off, checksum: hex(&h.finalize()) })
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
            Ok(Copied { bytes: off, checksum: hex(&h.finalize()) })
        })
    }
}

/// The service checksum a server-side copy carried over, if both sides show the same one: the
/// MD5 where the service keeps it (GCS, Azure when set, S3 via a single-part ETag), else nothing.
/// A multipart ETag (`…-N`) is not a content hash and never counts.
fn carried_checksum(src: &opendal::Metadata, dst: &opendal::Metadata) -> Option<String> {
    if let (Some(a), Some(b)) = (src.content_md5(), dst.content_md5()) {
        return (a == b && !a.is_empty()).then(|| format!("md5:{a}"));
    }
    let tag = |m: &opendal::Metadata| m.etag().map(|t| t.trim_matches('"').to_string()).filter(|t| t.len() == 32 && t.bytes().all(|c| c.is_ascii_hexdigit()));
    match (tag(src), tag(dst)) {
        (Some(a), Some(b)) if a == b => Some(format!("etag:{a}")),
        _ => None,
    }
}

/// A Google service account key as OpenDAL takes it (base64 of the JSON file). Accepts the JSON
/// itself or its base64, and refuses anything that isn't a key file.
fn gcs_credential(raw: &str) -> Result<String> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let raw = raw.trim();
    let json = if raw.starts_with('{') { raw.as_bytes().to_vec() } else { b64.decode(raw).context("neither JSON nor base64")? };
    let v: serde_json::Value = serde_json::from_slice(&json).context("not JSON")?;
    let kind = v.get("type").and_then(|t| t.as_str()).unwrap_or_default();
    ensure!(["service_account", "external_account", "authorized_user", "impersonated_service_account"].contains(&kind), "unknown key type {kind:?}");
    Ok(b64.encode(&json))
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
    fn gcs_keys_are_taken_as_json_or_base64_and_nothing_else() {
        use base64::Engine;
        let json = r#"{"type":"service_account","client_email":"m@p.iam.gserviceaccount.com"}"#;
        let b64 = base64::engine::general_purpose::STANDARD.encode(json);
        assert_eq!(gcs_credential(json).unwrap(), b64);
        assert_eq!(gcs_credential(&b64).unwrap(), b64);
        assert!(gcs_credential(r#"{"type":"something_else"}"#).is_err());
        assert!(gcs_credential("not a key").is_err());
    }

    #[test]
    fn only_a_real_content_hash_counts_as_a_carried_checksum() {
        let meta = |md5: Option<&str>, etag: Option<&str>| {
            let mut m = opendal::MetadataBuilder::file(5);
            if let Some(v) = md5 {
                m.content_md5(v);
            }
            if let Some(v) = etag {
                m.etag(v);
            }
            m.build()
        };
        assert_eq!(carried_checksum(&meta(Some("q1w2"), None), &meta(Some("q1w2"), None)).as_deref(), Some("md5:q1w2"));
        assert_eq!(carried_checksum(&meta(Some("q1w2"), None), &meta(Some("zzzz"), None)), None);
        let tag = "\"0123456789abcdef0123456789abcdef\"";
        assert_eq!(carried_checksum(&meta(None, Some(tag)), &meta(None, Some(tag))).as_deref(), Some("etag:0123456789abcdef0123456789abcdef"));
        let multi = "\"0123456789abcdef0123456789abcdef-3\"";
        assert_eq!(carried_checksum(&meta(None, Some(multi)), &meta(None, Some(multi))), None, "a multipart ETag is not a content hash");
        assert_eq!(carried_checksum(&meta(None, None), &meta(None, None)), None);
    }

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
