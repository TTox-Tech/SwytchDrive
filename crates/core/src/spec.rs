//! One migration spec (gap AR-2): what moves, from where to where, how conflicts and checks
//! work, and when it runs. The chat and the manual wizard both write it; Approve binds to its
//! hash. Serde with `deny_unknown_fields` is the validator, plus [`MigrationSpec::check`] for
//! the rules a type can't say. The JSON Schema in docs/schema mirrors it for other tools.

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;
pub const FILE: &str = "spec.sdv";
pub(crate) const PURPOSE: &str = "spec";
/// Before F-217 the spec was kept as plain text.
pub(crate) const PLAIN: &str = "spec.json";
/// Folder ids or prefixes in one spec; the same cap the agent's draft plan has.
pub const MAX_SCOPE: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationSpec {
    pub version: u32,
    /// What a person calls this move. Shown in Approve, so no hidden characters.
    pub name: String,
    pub source: Place,
    pub destination: Place,
    #[serde(default)]
    pub scope: Scope,
    #[serde(default)]
    pub method: Method,
    /// Drive to Drive: a folder (by id) with its own method; everything inside follows it,
    /// and the nearest folder wins. Absent when empty, so older specs keep their hash.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub methods: BTreeMap<String, Method>,
    #[serde(default)]
    pub conflicts: Conflicts,
    #[serde(default)]
    pub verify: Verify,
    #[serde(default)]
    pub schedule: Schedule,
    /// Drive to Drive: who gets the same access to the copies as to the originals (F-212).
    /// Absent when nobody, so older specs keep their hash.
    #[serde(default, skip_serializing_if = "Share::is_empty")]
    pub share: Share,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Share {
    /// Email addresses of people and Google groups. Each gets what it can open today, no more.
    #[serde(default)]
    pub people: Vec<String>,
    /// Let Google mail them about it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub email: bool,
}

impl Share {
    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
    }
}

/// Where data lives. A Google account by email, or a saved endpoint by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    GoogleDrive { account: String },
    /// Any saved object storage endpoint (`<data>/endpoints/<name>.toml`): S3, R2, OCI,
    /// S3-compatible or local disk. Its file says which.
    Endpoint { name: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    /// Drive folder or file ids, or object key prefixes. Empty = everything.
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Stop planning past this many items (a pilot, or a safety cap).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_items: Option<u64>,
    /// Drive only: leave out files other people own (they are copied otherwise).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owned_only: bool,
    /// Drive only: which files go, by date, type and size. Absent when empty.
    #[serde(default, skip_serializing_if = "crate::filter::Filter::is_empty")]
    pub filter: crate::filter::Filter,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Copy,
    /// Drive to Drive only: offer ownership to the destination account.
    Transfer,
}

/// Never overwrite: there is no delete or replace path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Conflicts {
    #[default]
    KeepBoth,
    Skip,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verify {
    Size,
    /// md5 for Drive, SHA-256 for objects; same type for Google files without one.
    #[default]
    Checksum,
    /// Objects only: read every copy back and hash it.
    ReadBack,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Schedule {
    #[default]
    Once,
    /// Run once, then copy what changed every so many hours until stopped.
    Delta { every_hours: u32 },
}

pub(crate) fn email_ok(s: &str) -> bool {
    let Some((user, host)) = s.split_once('@') else { return false };
    s.len() <= 254
        && !user.is_empty()
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"@._+-".contains(&b))
        && s.matches('@').count() == 1
}

fn endpoint_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn drive_id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

fn prefix_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && !s.starts_with('/')
        && !s.split('/').any(|p| p == ".." || p == ".")
        && !s.chars().any(crate::hidden_char)
}

impl Place {
    fn check(&self, side: &str) -> Result<()> {
        match self {
            Place::GoogleDrive { account } => ensure!(email_ok(account), "{side}: account must be one Google email address"),
            Place::Endpoint { name } => ensure!(endpoint_ok(name), "{side}: endpoint name must be 1-32 lowercase letters, digits or -"),
        }
        Ok(())
    }

    fn same(&self, other: &Place) -> bool {
        match (self, other) {
            (Place::GoogleDrive { account: a }, Place::GoogleDrive { account: b }) => a.eq_ignore_ascii_case(b),
            (a, b) => a == b,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Place::GoogleDrive { account } => format!("Google Drive {account}"),
            Place::Endpoint { name } => format!("endpoint {name}"),
        }
    }
}

impl MigrationSpec {
    /// Parse and check. Unknown fields, wrong types and broken rules are all refused.
    pub fn parse(text: &str) -> Result<MigrationSpec> {
        ensure!(text.len() <= 256 * 1024, "spec is larger than 256 KB");
        let s: MigrationSpec = serde_json::from_str(text).context("not a valid migration spec")?;
        s.check()?;
        Ok(s)
    }

    pub fn check(&self) -> Result<()> {
        ensure!(self.version == VERSION, "spec version {} is not supported (this build reads version {VERSION})", self.version);
        let name = self.name.trim();
        ensure!(!name.is_empty() && name.chars().count() <= 80, "name must be 1-80 characters");
        ensure!(!self.name.chars().any(crate::hidden_char), "name has hidden or direction-changing characters");
        self.source.check("source")?;
        self.destination.check("destination")?;
        ensure!(!self.source.same(&self.destination), "source and destination are the same place");
        let drive_source = matches!(self.source, Place::GoogleDrive { .. });
        let both_drive = drive_source && matches!(self.destination, Place::GoogleDrive { .. });
        let n = self.scope.include.len() + self.scope.exclude.len();
        ensure!(n <= MAX_SCOPE, "scope lists {n} entries; at most {MAX_SCOPE}");
        for x in self.scope.include.iter().chain(&self.scope.exclude) {
            let ok = if drive_source { drive_id_ok(x) } else { prefix_ok(x) };
            ensure!(ok, "scope entry {:?} is not a valid {}", x.chars().take(40).collect::<String>(), if drive_source { "Drive id" } else { "key prefix" });
        }
        if let Some(m) = self.scope.max_items {
            ensure!(m >= 1, "max_items must be at least 1");
        }
        ensure!(drive_source || self.scope.filter.is_empty(), "filters by date, type and size work only from Google Drive");
        self.scope.filter.check()?;
        if self.method == Method::Transfer && !both_drive {
            bail!("transfer (ownership) works only from Google Drive to Google Drive");
        }
        if !self.methods.is_empty() {
            ensure!(both_drive, "methods per folder work only from Google Drive to Google Drive");
            ensure!(self.methods.len() <= MAX_SCOPE, "methods lists {} folders; at most {MAX_SCOPE}", self.methods.len());
            for id in self.methods.keys() {
                ensure!(drive_id_ok(id), "methods key {:?} is not a valid Drive id", id.chars().take(40).collect::<String>());
            }
        }
        if !self.share.is_empty() {
            ensure!(both_drive, "copies can be shared again only from Google Drive to Google Drive");
            ensure!(self.share.people.len() <= crate::people::MAX_PEOPLE, "share lists {} people; at most {}", self.share.people.len(), crate::people::MAX_PEOPLE);
            for p in &self.share.people {
                ensure!(email_ok(p), "share: {:?} is not an email address", p.chars().take(40).collect::<String>());
            }
        }
        if self.verify == Verify::ReadBack && drive_source {
            bail!("read_back is for object storage; Drive copies are checked by md5");
        }
        if let Schedule::Delta { every_hours } = self.schedule {
            ensure!((1..=168).contains(&every_hours), "delta runs every 1 to 168 hours");
        }
        Ok(())
    }

    /// SHA-256 of the spec as this build writes it. Field order is fixed by the type and
    /// defaults are filled in, so the same meaning always gives the same hash.
    pub fn fingerprint(&self) -> String {
        let bytes = serde_json::to_vec(self).expect("a spec always serializes");
        hex(&Sha256::digest(bytes))
    }

    /// A delta spec's next run (Unix seconds), given when the last run finished.
    pub fn next_run(&self, finished_at: Option<u64>) -> Option<u64> {
        match self.schedule {
            Schedule::Delta { every_hours } => finished_at.map(|t| t + u64::from(every_hours) * 3600),
            Schedule::Once => None,
        }
    }

    /// One line for Approve and the CLI.
    pub fn summary(&self) -> String {
        let scope = match (self.scope.include.len(), self.scope.exclude.len()) {
            (0, 0) => "everything".to_string(),
            (i, 0) => format!("{i} selected"),
            (0, e) => format!("everything except {e}"),
            (i, e) => format!("{i} selected, {e} excluded"),
        };
        let mut cap = self.scope.max_items.map(|m| format!(", at most {m} items")).unwrap_or_default();
        if self.scope.owned_only {
            cap += ", only files the source owns";
        }
        if !self.scope.filter.is_empty() {
            cap += &format!(", {}", self.scope.filter.describe());
        }
        if !self.methods.is_empty() {
            let n = self.methods.len();
            cap += &if n == 1 { ", 1 folder with its own method".to_string() } else { format!(", {n} folders with their own method") };
        }
        if !self.share.is_empty() {
            let n = self.share.people.len();
            cap += &format!(", copies shared again with {n} {}{}", if n == 1 { "person" } else { "people" }, if self.share.email { ", who get Google's email" } else { "" });
        }
        let when = match self.schedule {
            Schedule::Once => "once".to_string(),
            Schedule::Delta { every_hours } => format!("then changes every {every_hours} h"),
        };
        format!(
            "{}: {} {} from {} to {}{cap}; conflicts {}, verify {}, {when}",
            self.name.trim(),
            word(&self.method),
            scope,
            self.source.label(),
            self.destination.label(),
            word(&self.conflicts),
            word(&self.verify)
        )
    }
}

/// The serde name with spaces: `keep_both` reads "keep both".
fn word<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|x| x.as_str().map(|s| s.replace('_', " "))).unwrap_or_default()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn path(data: &Path) -> PathBuf {
    data.join(FILE)
}

/// Save after checking, sealed: it names accounts, folders and endpoints.
pub fn save(data: &Path, s: &MigrationSpec) -> Result<String> {
    s.check()?;
    std::fs::create_dir_all(data)?;
    crate::files::save_sealed(&path(data), PURPOSE, s)?;
    crate::files::remove(&data.join(PLAIN))?;
    Ok(s.fingerprint())
}

/// The saved spec, checked again. One saved in plain text before F-217 is read and sealed.
pub fn load(data: &Path) -> Result<Option<MigrationSpec>> {
    if let Some(v) = crate::files::load_sealed::<serde_json::Value>(&path(data), PURPOSE).context("the saved migration spec")? {
        return MigrationSpec::parse(&v.to_string()).map(Some).context("the saved migration spec");
    }
    match std::fs::read_to_string(data.join(PLAIN)) {
        Ok(t) => {
            let s = MigrationSpec::parse(&t).context("the saved migration spec")?;
            save(data, &s)?;
            Ok(Some(s))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVE: &str = r#"{"version":1,"name":"Photos to new account",
        "source":{"kind":"google_drive","account":"a@example.com"},
        "destination":{"kind":"google_drive","account":"b@example.com"},
        "scope":{"include":["F"]}}"#;

    fn with(f: impl FnOnce(&mut serde_json::Value)) -> Result<MigrationSpec> {
        let mut v: serde_json::Value = serde_json::from_str(DRIVE).unwrap();
        f(&mut v);
        MigrationSpec::parse(&v.to_string())
    }

    #[test]
    fn a_minimal_spec_fills_safe_defaults() {
        let s = MigrationSpec::parse(DRIVE).unwrap();
        assert_eq!((s.method, s.conflicts, s.verify, s.schedule), (Method::Copy, Conflicts::KeepBoth, Verify::Checksum, Schedule::Once));
        assert_eq!(s.summary(), "Photos to new account: copy 1 selected from Google Drive a@example.com to Google Drive b@example.com; conflicts keep both, verify checksum, once");
    }

    #[test]
    fn unknown_fields_and_unsafe_rules_are_refused() {
        type Edit = fn(&mut serde_json::Value);
        let bad: [(&str, Edit); 14] = [
            ("bad method folder id", |v| v["methods"] = serde_json::json!({"../x": "copy"})),
            ("unknown method", |v| v["methods"] = serde_json::json!({"F": "move"})),
            ("methods to objects", |v| {
                v["methods"] = serde_json::json!({"F": "copy"});
                v["destination"] = serde_json::json!({"kind":"endpoint","name":"backup"});
            }),
            ("unknown top field", |v| v["delete_source"] = true.into()),
            ("unknown place field", |v| v["source"]["password"] = "x".into()),
            ("overwrite", |v| v["conflicts"] = "overwrite".into()),
            ("same place", |v| v["destination"]["account"] = "A@Example.com".into()),
            ("bad email", |v| v["source"]["account"] = "a@b@c".into()),
            ("version", |v| v["version"] = 2.into()),
            ("hidden name", |v| v["name"] = "invoice\u{202E}fdp".into()),
            ("bad drive id", |v| v["scope"]["include"] = serde_json::json!(["../etc"])),
            ("read back on drive", |v| v["verify"] = "read_back".into()),
            ("delta too often", |v| v["schedule"] = serde_json::json!({"kind":"delta","every_hours":0})),
            ("transfer to objects", |v| {
                v["method"] = "transfer".into();
                v["destination"] = serde_json::json!({"kind":"endpoint","name":"backup"});
            }),
        ];
        for (what, f) in bad {
            assert!(with(f).is_err(), "{what} was accepted");
        }
        let many: Vec<String> = (0..=MAX_SCOPE).map(|i| format!("id{i}")).collect();
        assert!(with(|v| v["scope"]["include"] = serde_json::json!(many)).is_err());
    }

    #[test]
    fn a_folder_can_have_its_own_method_and_older_specs_keep_their_hash() {
        let base = MigrationSpec::parse(DRIVE).unwrap();
        let s = with(|v| v["methods"] = serde_json::json!({"G": "transfer", "F": "copy"})).unwrap();
        assert_eq!(s.methods.get("G"), Some(&Method::Transfer));
        assert!(s.summary().contains("2 folders with their own method"), "{}", s.summary());
        assert_ne!(s.fingerprint(), base.fingerprint());
        // No methods: the field is left out, so a spec saved before it existed hashes the same.
        assert!(!serde_json::to_string(&base).unwrap().contains("methods"));
        assert_eq!(with(|v| v["methods"] = serde_json::json!({})).unwrap().fingerprint(), base.fingerprint());
    }

    #[test]
    fn object_sources_take_prefixes_and_read_back() {
        let s = with(|v| {
            v["source"] = serde_json::json!({"kind":"endpoint","name":"old-s3"});
            v["destination"] = serde_json::json!({"kind":"endpoint","name":"r2-archive"});
            v["scope"] = serde_json::json!({"include":["photos/2024/"],"exclude":["photos/2024/tmp/"],"max_items":10});
            v["verify"] = "read_back".into();
            v["schedule"] = serde_json::json!({"kind":"delta","every_hours":24});
        })
        .unwrap();
        assert_eq!(s.summary(), "Photos to new account: copy 1 selected, 1 excluded from endpoint old-s3 to endpoint r2-archive, at most 10 items; conflicts keep both, verify read back, then changes every 24 h");
        assert!(with(|v| {
            v["source"] = serde_json::json!({"kind":"endpoint","name":"old-s3"});
            v["scope"] = serde_json::json!({"include":["a/../b"]});
        })
        .is_err());
    }

    #[test]
    fn the_fingerprint_follows_meaning_not_spelling() {
        let a = MigrationSpec::parse(DRIVE).unwrap();
        let spelled_out = with(|v| {
            v["method"] = "copy".into();
            v["conflicts"] = "keep_both".into();
            v["schedule"] = serde_json::json!({"kind":"once"});
        })
        .unwrap();
        assert_eq!(a.fingerprint(), spelled_out.fingerprint());
        assert_ne!(a.fingerprint(), with(|v| v["conflicts"] = "skip".into()).unwrap().fingerprint());
        assert_eq!(a.fingerprint().len(), 64);
    }

    #[test]
    fn saved_specs_are_private_and_rechecked_on_load() {
        let _key = crate::vault::test_key();
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).unwrap().is_none());
        let s = MigrationSpec::parse(DRIVE).unwrap();
        assert_eq!(save(dir.path(), &s).unwrap(), s.fingerprint());
        assert_eq!(load(dir.path()).unwrap(), Some(s));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(path(dir.path())).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(!String::from_utf8_lossy(&std::fs::read(path(dir.path())).unwrap()).contains("example.com"), "the spec is readable on disk");
        // One from before F-217 is read once, checked, and sealed.
        std::fs::remove_file(path(dir.path())).unwrap();
        std::fs::write(dir.path().join(PLAIN), DRIVE).unwrap();
        assert!(load(dir.path()).unwrap().is_some() && !dir.path().join(PLAIN).exists() && path(dir.path()).exists());
        std::fs::remove_file(path(dir.path())).unwrap();
        std::fs::write(dir.path().join(PLAIN), DRIVE.replace("\"F\"", "\"F\"],\"exclude\":[\"..\"")).unwrap();
        assert!(load(dir.path()).is_err(), "a hand-edited bad spec loads");
    }

    #[test]
    fn the_schema_file_names_every_field() {
        let schema: serde_json::Value = serde_json::from_str(include_str!("../../../docs/schema/migration-spec.v1.json")).unwrap();
        let mut props: Vec<&str> = schema["properties"].as_object().unwrap().keys().map(String::as_str).collect();
        props.sort();
        let full = with(|v| {
            v["scope"]["max_items"] = 5.into();
            v["methods"] = serde_json::json!({"F": "transfer"});
            v["share"] = serde_json::json!({"people": ["asha@new.example"]});
        })
        .unwrap();
        let v = serde_json::to_value(&full).unwrap();
        let mut fields: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        fields.sort();
        assert_eq!(props, fields);
        assert_eq!(schema["additionalProperties"], false);
        for ex in [include_str!("../../../docs/schema/examples/drive-to-drive.json"), include_str!("../../../docs/schema/examples/s3-to-r2-delta.json")] {
            MigrationSpec::parse(ex).unwrap();
        }
    }
}
