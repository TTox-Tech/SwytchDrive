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
    /// local, aws, r2, oci or other.
    pub kind: String,
    pub bucket: Option<String>,
    pub region: Option<String>,
    pub path: String,
    /// Environment variables that must hold this endpoint's keys (none for local or ambient).
    pub key_vars: Vec<String>,
}

fn describe(e: &Endpoint, path: &Path) -> Saved {
    let (bucket, ambient) = match &e.location {
        Location::S3 { bucket, ambient_credentials, .. } => (Some(bucket.clone()), *ambient_credentials),
        Location::Local { .. } => (None, true),
    };
    Saved {
        name: e.name.clone(),
        kind: e.kind().to_string(),
        bucket,
        region: e.resolve().ok().map(|r| r.region),
        path: path.display().to_string(),
        key_vars: if ambient { vec![] } else { e.key_vars()[..2].to_vec() },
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(v: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
        v.as_object().unwrap().clone()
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
    }
}
