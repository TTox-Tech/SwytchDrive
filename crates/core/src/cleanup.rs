//! Optional cleanup of A after a verified copy: move originals to Trash, never delete.
//!
//! * Off until the user turns it on (`enabled`), and then still nothing happens without a
//!   reviewed group: the user sees the exact ids, says yes, and only that group runs.
//! * Only strong evidence counts: a copy SwytchDrive made, verified, that B owns, with an MD5
//!   that matches the source. Transfers, Google Docs (no MD5), shortcuts, failures and anything
//!   A doesn't own never enter cleanup.
//! * Right before each trash call, both sides are read again. If B's copy is gone or differs, or
//!   A's file changed, the original stays.
//! * Swytchcode enforces it too: a trash call is allowed only from A and only for the one id in
//!   `lists/cleanup_files.txt`, which holds that id only for the length of its own call.

use crate::drive::Drive;
use crate::job::{Job, Status};
use crate::plan::Action;
use crate::swy::{SwyError, CLEANUP_FILES};
use anyhow::{bail, Result};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Most files one approval covers.
pub const GROUP_MAX: usize = 100;
const FLAG: &str = "cleanup-enabled";

pub fn enabled(config_dir: &Path) -> bool {
    config_dir.join(FLAG).exists()
}

pub fn set_enabled(config_dir: &Path, on: bool) -> Result<()> {
    let p = config_dir.join(FLAG);
    if on {
        std::fs::write(p, b"Cleanup of A is allowed after review. Remove this file to turn it off.\n")?;
    } else if p.exists() {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Candidate {
    pub source: String,
    pub dest: String,
    pub path: String,
    pub md5: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    /// "TR-01", in order.
    pub id: String,
    /// Top folder in A ("Photos"), or "My Drive" for loose files.
    pub folder: String,
    /// Fingerprint of the exact list. Approving needs it, so a changed list needs a new review.
    pub review: String,
    pub files: Vec<Candidate>,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Report {
    pub trashed: usize,
    /// Originals that stayed in A, with the reason. Path and why.
    pub kept_back: Vec<(String, String)>,
    /// Stopped before the end of the group (pause or a network error). Safe to run again.
    pub stopped: Option<String>,
}

fn fingerprint(files: &[Candidate]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for f in files {
        h.update(format!("{}:{}:{}\n", f.source, f.dest, f.md5).as_bytes());
    }
    h.finalize().iter().take(4).map(|b| format!("{b:02X}")).collect()
}

fn top_folder(path: &str) -> String {
    match path.split_once('/') {
        Some((top, _)) if !top.is_empty() => top.to_string(),
        _ => "My Drive".into(),
    }
}

impl Job {
    /// Every original that may be offered for cleanup now.
    pub fn cleanup_candidates(&self) -> Vec<Candidate> {
        let mut v: Vec<Candidate> = self
            .entries
            .iter()
            .filter(|e| e.action == Action::Copy && e.status == Status::Verified && e.item.owned_by_me)
            .filter(|e| !self.trashed.contains(&e.item.id) && !self.kept.contains(&e.item.id))
            .filter_map(|e| Some(Candidate { source: e.item.id.clone(), dest: e.dest_id.clone()?, path: e.path.clone(), md5: e.item.md5.clone()? }))
            .collect();
        v.sort_by(|a, b| a.path.cmp(&b.path));
        v
    }

    /// Candidates in groups of up to `GROUP_MAX`, one top folder per group.
    pub fn cleanup_groups(&self) -> Vec<Group> {
        let mut groups: Vec<Group> = vec![];
        for c in self.cleanup_candidates() {
            let folder = top_folder(&c.path);
            match groups.last_mut() {
                Some(g) if g.folder == folder && g.files.len() < GROUP_MAX => g.files.push(c),
                _ => groups.push(Group { id: String::new(), folder, review: String::new(), files: vec![c] }),
            }
        }
        for (i, g) in groups.iter_mut().enumerate() {
            g.id = format!("TR-{:02}", i + 1);
            g.review = fingerprint(&g.files);
        }
        groups
    }

    fn reviewed(&self, review: &str) -> Result<Group> {
        match self.cleanup_groups().into_iter().find(|g| g.review == review) {
            Some(g) => Ok(g),
            None => bail!("This cleanup group changed since you reviewed it. Review it again."),
        }
    }

    /// Keep the originals of a reviewed group. They are not offered again.
    pub fn keep_group(&mut self, review: &str, dir: &Path) -> Result<usize> {
        let _lease = crate::lease::Lease::take_for(dir, "moving verified originals to Trash")?;
        let g = self.reviewed(review)?;
        self.kept.extend(g.files.iter().map(|f| f.source.clone()));
        self.save(dir)?;
        Ok(g.files.len())
    }

    /// Trash the originals of one reviewed group in A, after rechecking each file.
    pub fn trash_group(&mut self, review: &str, d: &Drive, dir: &Path, config_dir: &Path, stop: &AtomicBool) -> Result<Report> {
        if !enabled(config_dir) {
            bail!("Cleanup is off. Turn it on in Settings (or `swytchdrive cleanup on`) first.");
        }
        let _lease = crate::lease::Lease::take_for(dir, "moving verified originals to Trash")?;
        d.swy.validate_drive_policy(d.m)?;
        self.validate_accounts(d)?;
        let g = self.reviewed(review)?;
        let mut report = Report::default();
        let result = self.trash_files(&g, d, stop, &mut report);
        // Close the list whatever happened, then keep what was done.
        let closed = d.swy.set_list(CLEANUP_FILES, &[]);
        self.save(dir)?;
        closed?;
        if let Err(e) = result {
            report.stopped = Some(e.to_string());
        }
        Ok(report)
    }

    fn trash_files(&mut self, g: &Group, d: &Drive, stop: &AtomicBool, report: &mut Report) -> std::result::Result<(), SwyError> {
        for f in &g.files {
            if stop.load(Ordering::SeqCst) {
                return Err(SwyError::Other(anyhow::anyhow!("paused")));
            }
            match recheck(f, d)? {
                Check::Ok => {}
                Check::AlreadyTrashed => {
                    self.trashed.push(f.source.clone());
                    report.trashed += 1;
                    continue;
                }
                Check::Keep(why) => {
                    report.kept_back.push((f.path.clone(), why.into()));
                    continue;
                }
            }
            d.swy.set_list(CLEANUP_FILES, &[f.source.as_str()]).map_err(SwyError::Other)?;
            let r = d.trash(&f.source);
            d.swy.set_list(CLEANUP_FILES, &[]).map_err(SwyError::Other)?;
            match r {
                Ok(()) => {
                    self.trashed.push(f.source.clone());
                    report.trashed += 1;
                }
                Err(SwyError::Http(code, msg)) if (400..500).contains(&code) => report.kept_back.push((f.path.clone(), format!("Google refused: HTTP {code} {msg}"))),
                Err(e @ (SwyError::Blocked(_) | SwyError::Wait(..) | SwyError::NeedsApproval(_))) => report.kept_back.push((f.path.clone(), e.to_string())),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

enum Check {
    Ok,
    AlreadyTrashed,
    Keep(&'static str),
}

/// Read both sides again, right before the call.
fn recheck(f: &Candidate, d: &Drive) -> std::result::Result<Check, SwyError> {
    let b = match d.get(crate::drive::Role::Dest, &f.dest) {
        Ok(v) => v,
        Err(SwyError::Http(404, _)) => return Ok(Check::Keep("its copy is gone")),
        Err(e) => return Err(e),
    };
    let a = match d.source_state(&crate::drive::Item { id: f.source.clone(), ..Default::default() }) {
        Ok(v) => v,
        Err(SwyError::Http(404, _)) => return Ok(Check::Keep("the original is already gone")),
        Err(e) => return Err(e),
    };
    Ok(decide(f, &a, &b))
}

fn decide(f: &Candidate, a: &serde_json::Value, b: &serde_json::Value) -> Check {
    if b["trashed"].as_bool() != Some(false) {
        Check::Keep("its copy is in Trash or could not be checked")
    } else if b["ownedByMe"].as_bool() != Some(true) {
        Check::Keep("B doesn't own the copy")
    } else if b["md5Checksum"].as_str() != Some(f.md5.as_str()) {
        Check::Keep("its copy no longer matches")
    } else if a["trashed"].as_bool() == Some(true) {
        Check::AlreadyTrashed
    } else if a["ownedByMe"].as_bool() != Some(true) {
        Check::Keep("A doesn't own the original")
    } else if a["md5Checksum"].as_str() != Some(f.md5.as_str()) {
        Check::Keep("the original changed after it was copied")
    } else {
        Check::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::Item;
    use crate::job::Entry;
    use serde_json::json;

    fn entry(id: &str, path: &str, action: Action, status: Status, md5: Option<&str>, owned: bool) -> Entry {
        Entry {
            item: Item { id: id.into(), name: id.into(), mime: "image/jpeg".into(), parents: vec![], bytes: 1, md5: md5.map(Into::into), owned_by_me: owned, can_copy: true, modified: None, permission_ids: None, ..Default::default() },
            path: path.into(),
            action,
            status,
            dest_id: Some(format!("b-{id}")),
            permission_id: None,
            note: None,
            tries: 0,
            copied_at: None,
            revoked: false,
            replaced: vec![], access: vec![],
        }
    }

    fn job(entries: Vec<Entry>) -> Job {
        Job { rule_revision: String::new(), id: "j".into(), source_email: "a@x".into(), dest_email: "b@x".into(), dest_root: None, dest_permission: None, entries, accepted: vec![], trashed: vec![], kept: vec![], skip_existing: false, delta_of: None, finished_at: None, spec: None, account: None, trial: vec![], share_email: false }
    }

    #[test]
    fn only_strong_evidence_enters_cleanup() {
        let j = job(vec![
            entry("ok", "Photos/a.jpg", Action::Copy, Status::Verified, Some("m"), true),
            entry("transfer", "Photos/t.jpg", Action::Transfer, Status::Verified, Some("m"), true),
            entry("doc", "Docs/d", Action::Copy, Status::Verified, None, true),
            entry("placed", "Photos/p.jpg", Action::Copy, Status::Placed, Some("m"), true),
            entry("failed", "Photos/f.jpg", Action::Copy, Status::Failed, Some("m"), true),
            entry("shared", "Photos/s.jpg", Action::Copy, Status::Verified, Some("m"), false),
        ]);
        let ids: Vec<_> = j.cleanup_candidates().into_iter().map(|c| c.source).collect();
        assert_eq!(ids, vec!["ok"]);
    }

    #[test]
    fn groups_split_by_folder_and_size_and_change_when_the_list_does() {
        let mut es: Vec<Entry> = (0..150).map(|i| entry(&format!("p{i:03}"), &format!("Photos/{i:03}.jpg"), Action::Copy, Status::Verified, Some("m"), true)).collect();
        es.push(entry("loose", "loose.jpg", Action::Copy, Status::Verified, Some("m"), true));
        let mut j = job(es);
        let g = j.cleanup_groups();
        assert_eq!(g.iter().map(|g| (g.id.as_str(), g.folder.as_str(), g.files.len())).collect::<Vec<_>>(), vec![("TR-01", "Photos", 100), ("TR-02", "Photos", 50), ("TR-03", "My Drive", 1)]);
        let before = g[0].review.clone();
        j.kept.push("p000".into());
        assert_ne!(j.cleanup_groups()[0].review, before, "a changed list needs a new review");
        assert!(j.reviewed(&before).is_err());
    }

    #[test]
    fn recheck_keeps_the_original_unless_both_sides_still_match() {
        let f = Candidate { source: "s".into(), dest: "d".into(), path: "p".into(), md5: "m".into() };
        let b_ok = json!({ "ownedByMe": true, "md5Checksum": "m", "trashed": false });
        let a_ok = json!({ "ownedByMe": true, "md5Checksum": "m", "trashed": false });
        for unsafe_b in [json!({"ownedByMe": true, "md5Checksum": "m", "trashed": true}), json!({"ownedByMe": true, "md5Checksum": "m"})] {
            assert!(matches!(decide(&f, &a_ok, &unsafe_b), Check::Keep(_)));
        }
        assert!(matches!(decide(&f, &a_ok, &b_ok), Check::Ok));
        assert!(matches!(decide(&f, &a_ok, &json!({ "ownedByMe": false, "md5Checksum": "m" })), Check::Keep(_)));
        assert!(matches!(decide(&f, &a_ok, &json!({ "ownedByMe": true, "md5Checksum": "x" })), Check::Keep(_)));
        assert!(matches!(decide(&f, &json!({ "ownedByMe": true, "md5Checksum": "x" }), &b_ok), Check::Keep(_)));
        assert!(matches!(decide(&f, &json!({ "ownedByMe": false, "md5Checksum": "m" }), &b_ok), Check::Keep(_)));
        assert!(matches!(decide(&f, &json!({ "trashed": true, "ownedByMe": true, "md5Checksum": "m" }), &b_ok), Check::AlreadyTrashed));
    }

    #[test]
    fn cleanup_is_off_until_turned_on() {
        let d = std::env::temp_dir().join(format!("sd-cleanup-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(!enabled(&d));
        set_enabled(&d, true).unwrap();
        assert!(enabled(&d));
        set_enabled(&d, false).unwrap();
        assert!(!enabled(&d));
        std::fs::remove_dir_all(d).unwrap();
    }
}
