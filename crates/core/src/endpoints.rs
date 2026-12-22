//! Saved object storage endpoints: `<data dir>/endpoints/<name>.toml`, the same file format
//! `swytchdrive objects` reads. Created from the app's account form. Never holds a key: keys come
//! from the environment under names derived from the endpoint name.

use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use swytchdrive_objects::{Endpoint, Location};

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("endpoints")
}

/// What the app and the agent may see about a saved endpoint. No keys exist to show.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Saved {
    pub name: String,
    /// local, aws, r2, oci, other, gcs or azure.
    pub kind: String,
    pub bucket: Option<String>,
    pub region: Option<String>,
    pub path: String,
    /// Variables (keychain first, then the environment) that must hold this endpoint's secrets:
    /// the access key pair for S3, one service account key for GCS, the account key or SAS token
    /// for Azure. None for local disk or when this machine's own identity is used.
    pub key_vars: Vec<String>,
    /// The entry on the approved destination list that stands for these exact settings.
    #[serde(skip)]
    pub approval: String,
}

/// The saved endpoint itself.
pub fn load(data_dir: &Path, name: &str) -> Result<Endpoint> {
    let saved = list(data_dir).into_iter().find(|e| e.name == name).with_context(|| format!("No saved endpoint called {name}. Add it under Accounts first."))?;
    Endpoint::load(Path::new(&saved.path))
}

fn describe(e: &Endpoint, path: &Path) -> Saved {
    let region = match &e.location {
        Location::S3 { .. } => e.resolve().ok().map(|r| r.region),
        Location::Azure { account, .. } => Some(account.clone()),
        Location::Gcs { .. } | Location::Local { .. } => None,
    };
    Saved {
        name: e.name.clone(),
        kind: e.kind().to_string(),
        bucket: (!e.bucket().is_empty()).then(|| e.bucket().to_string()),
        region,
        path: path.display().to_string(),
        key_vars: if e.ambient() { vec![] } else { e.secret_vars() },
        approval: e.approval(),
    }
}

/// Validate (same rules as an endpoint file) and save. The same name replaces the old file.
pub fn save(data_dir: &Path, fields: serde_json::Map<String, serde_json::Value>) -> Result<Saved> {
    let e = Endpoint::try_from(fields).map_err(anyhow::Error::msg)?;
    e.check()?;
    let text = toml::to_string(&e).context("writing the endpoint file")?;
    // Round-trip: what we wrote must load back as the same endpoint.
    ensure!(toml::from_str::<Endpoint>(&text)? == e, "endpoint did not round-trip");
    let d = dir(data_dir);
    std::fs::create_dir_all(&d)?;
    let path = d.join(format!("{}.toml", e.name));
    let tmp = d.join(format!(".{}.toml.tmp", e.name));
    std::fs::write(&tmp, &text)?;
    std::fs::rename(&tmp, &path)?;
    Ok(describe(&e, &path))
}

/// Every valid saved endpoint, by name. Files that don't load are skipped.
pub fn list(data_dir: &Path) -> Vec<Saved> {
    let Ok(read) = std::fs::read_dir(dir(data_dir)) else { return vec![] };
    let mut out: Vec<Saved> = read
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .filter_map(|p| Endpoint::load(&p).ok().map(|e| describe(&e, &p)))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Keychain entry for one key variable: `SWYTCHDRIVE_BACKUP_ACCESS_KEY_ID` is kept as
/// `endpoint-swytchdrive-backup-access-key-id`.
fn entry(var: &str) -> String {
    format!("endpoint-{}", var.to_ascii_lowercase().replace('_', "-"))
}

/// An endpoint key: the keychain (or passphrase vault) first, then the environment. The
/// environment stays for CI and headless runs; the keychain is where the key card saves.
pub fn credential(var: &str) -> Option<String> {
    crate::vault::secret_get(&entry(var)).ok().flatten().or_else(|| std::env::var(var).ok()).filter(|v| !v.is_empty())
}

fn key_ok(v: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_graphic())
}

/// Save one endpoint's access key pair from the key card or `objects keys`. Values never go
/// to the agent, the chat or a log.
pub fn save_keys(data_dir: &Path, name: &str, key_id: &str, secret: &str) -> Result<()> {
    let e = list(data_dir).into_iter().find(|e| e.name == name).context("No saved endpoint by that name.")?;
    ensure!(!e.key_vars.is_empty(), "This endpoint uses no keys (local disk or this computer's own cloud identity).");
    if e.key_vars.len() == 1 {
        // One secret: a GCS service account key, an Azure account key or an Azure SAS token.
        ensure!(key_id.trim().is_empty(), "This account type takes one secret, not a key pair.");
        let v = single_secret(&e.kind, &e.key_vars[0], secret)?;
        return crate::vault::secret_set(&entry(&e.key_vars[0]), &v);
    }
    let (key_id, secret) = (key_id.trim(), secret.trim());
    ensure!(key_ok(key_id, 16, 128), "The access key ID should be 16-128 visible characters, no spaces.");
    ensure!(key_ok(secret, 16, 256), "The secret access key should be 16-256 visible characters, no spaces.");
    crate::vault::secret_set(&entry(&e.key_vars[0]), key_id)?;
    crate::vault::secret_set(&entry(&e.key_vars[1]), secret)?;
    Ok(())
}

/// Check the one secret a GCS or Azure endpoint takes, at the boundary where a person typed it.
fn single_secret(kind: &str, var: &str, raw: &str) -> Result<String> {
    use base64::Engine;
    let v = raw.trim();
    match kind {
        "gcs" => {
            let key: serde_json::Value = serde_json::from_str(v).map_err(|_| anyhow::anyhow!("Paste the whole service account key file (JSON)."))?;
            let kind = key.get("type").and_then(|t| t.as_str()).unwrap_or_default();
            ensure!(["service_account", "external_account", "authorized_user", "impersonated_service_account"].contains(&kind), "That JSON is not a Google service account key file.");
            ensure!(v.len() <= 16_384, "That key file is too large.");
            // One line, so the keychain and the environment hold the same thing.
            Ok(serde_json::to_string(&key)?)
        }
        "azure" if var.ends_with("_SAS_TOKEN") => {
            let t = v.trim_start_matches('?');
            ensure!(t.contains("sig=") && t.contains("sv=") && t.len() <= 4096 && t.bytes().all(|b| b.is_ascii_graphic()), "That is not a SAS token: it should hold sv= and sig= and no spaces.");
            Ok(t.to_string())
        }
        "azure" => {
            let ok = base64::engine::general_purpose::STANDARD.decode(v).is_ok_and(|d| d.len() >= 32);
            ensure!(ok && v.len() <= 128, "That is not a storage account key: copy key1 or key2 from Access keys.");
            Ok(v.to_string())
        }
        _ => anyhow::bail!("This account type takes an access key pair."),
    }
}

pub fn keys_saved(e: &Saved) -> bool {
    !e.key_vars.is_empty() && e.key_vars.iter().all(|v| crate::vault::secret_get(&entry(v)).ok().flatten().is_some())
}

pub fn forget_keys(e: &Saved) -> Result<()> {
    for v in &e.key_vars {
        crate::vault::secret_delete(&entry(v))?;
    }
    Ok(())
}

/// What "Test connection" found (UX-7). Counts and capabilities only: no object names.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Tested {
    /// Objects seen at the top, up to 1,000.
    pub listed: usize,
    pub more: bool,
    /// One object's first byte could be read.
    pub read_ok: bool,
    pub guards_overwrite: bool,
    pub keeps_metadata: bool,
    pub pins_reads: bool,
}

fn find(data_dir: &Path, name: &str) -> Result<Saved> {
    list(data_dir).into_iter().find(|e| e.name == name).context("No saved endpoint by that name.")
}

/// List and read once with the saved keys, like `swytchdrive objects check`. Nothing is written.
pub fn test(data_dir: &Path, name: &str) -> Result<Tested> {
    let saved = find(data_dir, name)?;
    let e = Endpoint::load(Path::new(&saved.path))?;
    let c = swytchdrive_objects::Store::open(&e, credential)?.check("")?;
    Ok(Tested { listed: c.listed, more: c.more, read_ok: c.read.is_some(), guards_overwrite: c.guards_overwrite, keeps_metadata: c.keeps_metadata, pins_reads: c.pins_reads })
}

/// Forget a saved endpoint: its file and its keys. Nothing in the bucket changes. Refused while
/// the saved migration spec names it, so a plan never points at an endpoint that is gone.
/// The caller also takes it off the approved destinations.
pub fn remove(data_dir: &Path, name: &str) -> Result<Saved> {
    let saved = find(data_dir, name)?;
    if let Ok(Some(spec)) = crate::spec::load(data_dir) {
        let uses = [&spec.source, &spec.destination].iter().any(|p| matches!(p, crate::spec::Place::Endpoint { name: n } if n == name));
        ensure!(!uses, "The saved migration spec uses {name}. Change the spec first, then remove it.");
    }
    forget_keys(&saved)?;
    std::fs::remove_file(&saved.path).with_context(|| format!("removing {}", saved.path))?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(v: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn test_reads_a_local_endpoint_and_remove_forgets_it_unless_the_spec_uses_it() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("disk");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.txt"), "hello").unwrap();
        save(d.path(), map(json!({"name": "disk", "kind": "local", "root": root}))).unwrap();
        let t = test(d.path(), "disk").unwrap();
        assert_eq!((t.listed, t.more, t.read_ok), (1, false, true));
        assert!(test(d.path(), "nope").is_err());

        let spec = crate::spec::MigrationSpec {
            version: 1,
            name: "backup".into(),
            source: crate::spec::Place::Endpoint { name: "disk".into() },
            destination: crate::spec::Place::Endpoint { name: "other".into() },
            scope: Default::default(),
            method: Default::default(),
            methods: Default::default(),
            conflicts: Default::default(),
            verify: Default::default(),
            schedule: Default::default(),
            share: Default::default(),
        };
        std::fs::write(d.path().join("spec.json"), serde_json::to_vec(&spec).unwrap()).unwrap();
        let err = remove(d.path(), "disk").unwrap_err().to_string();
        assert!(err.contains("spec uses disk"), "{err}");
        assert!(test(d.path(), "disk").is_ok(), "refused removal leaves it in place");
        std::fs::remove_file(d.path().join("spec.json")).unwrap();
        let gone = remove(d.path(), "disk").unwrap();
        assert!(!Path::new(&gone.path).exists() && list(d.path()).is_empty());
        assert!(root.join("a.txt").exists(), "nothing in the storage itself changes");
    }

    #[test]
    fn saves_checked_endpoints_and_lists_them_without_keys() {
        let d = tempfile::tempdir().unwrap();
        let aws = save(d.path(), map(json!({"name": "archive", "kind": "s3", "provider": "aws", "bucket": "my-archive", "region": "eu-west-1"}))).unwrap();
        assert_eq!(aws.region.as_deref(), Some("eu-west-1"));
        assert_eq!(aws.key_vars, ["SWYTCHDRIVE_ARCHIVE_ACCESS_KEY_ID", "SWYTCHDRIVE_ARCHIVE_SECRET_ACCESS_KEY"]);
        save(d.path(), map(json!({"name": "r2-b", "kind": "s3", "provider": "r2", "bucket": "photos", "account_id": "0123456789abcdef0123456789abcdef"}))).unwrap();
        let names: Vec<_> = list(d.path()).into_iter().map(|s| (s.name, s.kind)).collect();
        assert_eq!(names, [("archive".into(), "aws".into()), ("r2-b".into(), "r2".into())]);
        // Same rules as a hand-written endpoint file: no region for AWS, a stray secret, a bad name.
        assert!(save(d.path(), map(json!({"name": "x", "kind": "s3", "provider": "aws", "bucket": "my-archive"}))).is_err());
        assert!(save(d.path(), map(json!({"name": "x", "kind": "s3", "provider": "aws", "bucket": "my-archive", "region": "us-east-1", "secret_access_key": "s"}))).is_err());
        assert!(save(d.path(), map(json!({"name": "../x", "kind": "local", "root": "/tmp"}))).is_err());
        assert_eq!(list(d.path()).len(), 2);
        let gcs = save(d.path(), map(json!({"name": "gcs-eu", "kind": "gcs", "bucket": "media_archive-eu"}))).unwrap();
        assert_eq!((gcs.kind.as_str(), gcs.bucket.as_deref(), gcs.key_vars.clone()), ("gcs", Some("media_archive-eu"), vec!["SWYTCHDRIVE_GCS_EU_GCS_CREDENTIALS".to_string()]));
        let wi = save(d.path(), map(json!({"name": "gcs-wi", "kind": "gcs", "bucket": "media-wi", "ambient_credentials": true}))).unwrap();
        assert!(wi.key_vars.is_empty(), "workload identity needs no saved key");
        let az = save(d.path(), map(json!({"name": "az", "kind": "azure", "account": "acmemedia", "container": "archive", "sas": true}))).unwrap();
        assert_eq!((az.bucket.as_deref(), az.region.as_deref(), az.key_vars.clone()), (Some("archive"), Some("acmemedia"), vec!["SWYTCHDRIVE_AZ_AZURE_SAS_TOKEN".to_string()]));
        assert!(save(d.path(), map(json!({"name": "x", "kind": "gcs", "bucket": "google-media"}))).is_err());
        assert!(save(d.path(), map(json!({"name": "x", "kind": "azure", "account": "Acme", "container": "archive"}))).is_err());
        assert!(save(d.path(), map(json!({"name": "x", "kind": "azure", "account": "acme", "container": "arch--ive"}))).is_err());
        assert!(save(d.path(), map(json!({"name": "x", "kind": "gcs", "bucket": "media", "credentials": "{}"}))).is_err(), "no secret in the file");
    }

    #[test]
    fn single_secrets_are_checked_where_they_are_typed() {
        let sa = r#"{"type": "service_account", "client_email": "mover@p.iam.gserviceaccount.com", "private_key": "-----BEGIN PRIVATE KEY-----\nX\n-----END PRIVATE KEY-----\n"}"#;
        let one = single_secret("gcs", "SWYTCHDRIVE_G_GCS_CREDENTIALS", sa).unwrap();
        assert!(!one.contains('\n') && one.contains("service_account"), "stored as one line");
        assert!(single_secret("gcs", "V", r#"{"type": "nope"}"#).is_err());
        assert!(single_secret("gcs", "V", "not json").is_err());
        let key = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";
        assert_eq!(single_secret("azure", "SWYTCHDRIVE_A_AZURE_ACCOUNT_KEY", key).unwrap(), key);
        assert!(single_secret("azure", "SWYTCHDRIVE_A_AZURE_ACCOUNT_KEY", "short").is_err());
        assert_eq!(single_secret("azure", "SWYTCHDRIVE_A_AZURE_SAS_TOKEN", "?sv=2024-11-04&sp=rl&sig=abc%3D").unwrap(), "sv=2024-11-04&sp=rl&sig=abc%3D");
        assert!(single_secret("azure", "SWYTCHDRIVE_A_AZURE_SAS_TOKEN", "sv=1 sig=2").is_err());
        assert!(single_secret("aws", "V", key).is_err());
    }

    #[test]
    fn keys_go_to_the_vault_and_beat_the_environment() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let old: Vec<_> = ["SWYTCHDRIVE_HOME", "SWYTCHDRIVE_PASSPHRASE"].map(|k| (k, std::env::var_os(k))).into();
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("SWYTCHDRIVE_HOME", d.path());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "test-pass");
        let saved = save(d.path(), map(json!({"name": "vault-test", "kind": "s3", "provider": "aws", "bucket": "my-archive", "region": "eu-west-1"}))).unwrap();
        assert!(!keys_saved(&saved));
        assert!(save_keys(d.path(), "vault-test", "short", "also-short").is_err());
        assert!(save_keys(d.path(), "vault-test", "AKIA EXAMPLE KEY ID1", "x".repeat(40).as_str()).is_err(), "spaces refused");
        assert!(save_keys(d.path(), "missing", "AKIAEXAMPLEKEYID0001", &"x".repeat(40)).is_err());
        std::env::set_var("SWYTCHDRIVE_VAULT_TEST_ACCESS_KEY_ID", "from-environment");
        save_keys(d.path(), "vault-test", "AKIAEXAMPLEKEYID0001", &"s".repeat(40)).unwrap();
        assert!(keys_saved(&saved));
        assert_eq!(credential("SWYTCHDRIVE_VAULT_TEST_ACCESS_KEY_ID").as_deref(), Some("AKIAEXAMPLEKEYID0001"));
        forget_keys(&saved).unwrap();
        assert_eq!(credential("SWYTCHDRIVE_VAULT_TEST_ACCESS_KEY_ID").as_deref(), Some("from-environment"));
        std::env::remove_var("SWYTCHDRIVE_VAULT_TEST_ACCESS_KEY_ID");
        for (k, v) in old {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
}
