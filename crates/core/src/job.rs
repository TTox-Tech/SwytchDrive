//! A move job: the manifest (what to do, what's done), the mover and the checker.
//! The manifest is saved encrypted after every step, so a job survives crashes and restarts.

use crate::drive::{Drive, Item, Role};
use crate::plan::{Action, Plan};
use crate::swy::{SwyError, JOB_FILES};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    /// A offered ownership / shared to B.
    Shared,
    /// B owns it (transfer) or has its copy (copy).
    Moved,
    /// Filed under the rebuilt folder in B.
    Placed,
    Verified,
    Skipped,
    Failed,
    /// Held by a Swytchcode approval policy.
    Waiting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub item: Item,
    pub path: String,
    pub action: Action,
    pub status: Status,
    pub dest_id: Option<String>,
    pub permission_id: Option<String>,
    pub note: Option<String>,
    /// How many times this entry was started. Saved before each step, so after a crash we know
    /// a write may have happened even though its answer was lost.
    #[serde(default)]
    pub tries: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    /// Random id, tagged on every copy this job makes in B.
    #[serde(default = "new_id")]
    pub id: String,
    pub source_email: String,
    pub dest_email: String,
    /// Folder in B that holds everything ("From a@gmail.com").
    pub dest_root: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub failed: usize,
    pub waiting: usize,
    pub current: String,
}

fn new_id() -> String {
    use rand_core::RngCore;
    let mut b = [0u8; 8];
    rand_core::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Job {
    pub fn new(plan: &Plan, source_email: &str, dest_email: &str) -> Job {
        let entries = plan
            .items
            .iter()
            .map(|p| Entry {
                item: p.item.clone(),
                path: p.path.clone(),
                action: p.action.clone(),
                status: if matches!(p.action, Action::Skip(_)) { Status::Skipped } else { Status::Pending },
                dest_id: None,
                permission_id: None,
                note: if let Action::Skip(r) = &p.action { Some(r.clone()) } else { None },
                tries: 0,
            })
            .collect();
        Job { id: new_id(), source_email: source_email.into(), dest_email: dest_email.into(), dest_root: None, entries }
    }

    pub fn path(dir: &Path) -> PathBuf {
        dir.join("job.sdv")
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let data = crate::vault::lock(&serde_json::to_vec(self)?)?;
        let tmp = dir.join("job.sdv.tmp");
        std::fs::write(&tmp, data)?;
        std::fs::rename(tmp, Self::path(dir))?; // atomic replace: never a half-written job
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Option<Job>> {
        let p = Self::path(dir);
        if !p.exists() {
            return Ok(None);
        }
        Ok(Some(serde_json::from_slice(&crate::vault::unlock(&std::fs::read(p)?)?)?))
    }

    pub fn progress(&self) -> Progress {
        let work = self.entries.iter().filter(|e| e.status != Status::Skipped);
        let mut p = Progress::default();
        for e in work {
            p.total += 1;
            match e.status {
                Status::Placed | Status::Verified => p.done += 1,
                Status::Failed => p.failed += 1,
                Status::Waiting => p.waiting += 1,
                _ => {}
            }
        }
        p
    }

    /// Source file ids this job may still write to: every planned transfer or copy not yet done.
    /// Swytchcode blocks writes to any other file id while the job runs (`sd-only-planned-files`).
    pub fn allowed_ids(&self) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|e| matches!(e.action, Action::Transfer | Action::Copy))
            .filter(|e| !matches!(e.status, Status::Verified | Status::Skipped))
            .map(|e| e.item.id.as_str())
            .collect()
    }

    /// Run (or resume) the move. Stops cleanly when `stop` is set. Safe to call again.
    /// The plan's file ids are open for writing only while this runs.
    pub fn run(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, on_progress: impl FnMut(&Progress)) -> Result<()> {
        d.swy.set_list(JOB_FILES, &self.allowed_ids())?;
        let result = self.run_open(d, dir, stop, on_progress);
        // No job, no writes: close the list even when the run failed.
        let closed = d.swy.set_list(JOB_FILES, &[]);
        result.and(closed)
    }

    fn run_open(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, mut on_progress: impl FnMut(&Progress)) -> Result<()> {
        if self.dest_root.is_none() {
            let id = d.create_folder(Role::Dest, &format!("From {}", self.source_email), None, &self.id).map_err(|e| anyhow!("{e}"))?;
            self.dest_root = Some(id);
            self.save(dir)?;
        }
        let root = self.dest_root.clone().unwrap();

        for i in 0..self.entries.len() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let e = &self.entries[i];
            if matches!(e.status, Status::Placed | Status::Verified | Status::Skipped) {
                continue;
            }
            // Folder map from what's already done (rebuilt each step; cheap and always correct).
            let folders: HashMap<String, String> = self
                .entries
                .iter()
                .filter(|x| x.action == Action::Folder)
                .filter_map(|x| x.dest_id.clone().map(|d| (x.item.id.clone(), d)))
                .collect();
            let parent = e.item.parents.iter().find_map(|p| folders.get(p)).cloned().unwrap_or_else(|| root.clone());

            let mut p = self.progress();
            p.current = e.path.clone();
            on_progress(&p);

            self.entries[i].tries += 1;
            self.save(dir)?;
            let result = self.step(i, d, &parent);
            let e = &mut self.entries[i];
            match result {
                Ok(()) => e.note = None,
                Err(SwyError::NeedsApproval(m)) => {
                    e.status = Status::Waiting;
                    e.note = Some(m);
                }
                Err(err) => {
                    e.status = Status::Failed;
                    e.note = Some(err.to_string());
                }
            }
            self.save(dir)?;
        }
        on_progress(&self.progress());
        Ok(())
    }

    /// Advance one entry as far as it can go. Each sub-step is recorded, so a retry resumes there.
    fn step(&mut self, i: usize, d: &Drive, parent: &str) -> std::result::Result<(), SwyError> {
        let dest = self.dest_email.clone();
        let job_id = self.id.clone();
        let e = &mut self.entries[i];
        if e.status == Status::Failed || e.status == Status::Waiting {
            // retry from the last good point
            e.status = if e.dest_id.is_some() { Status::Moved } else if e.permission_id.is_some() { Status::Shared } else { Status::Pending };
        }
        match e.action.clone() {
            Action::Skip(_) => {}
            Action::Folder => {
                if e.dest_id.is_none() {
                    e.dest_id = Some(d.create_folder(Role::Dest, &e.item.name, Some(parent), &job_id)?);
                }
                e.status = Status::Placed;
            }
            Action::Transfer => {
                if e.status == Status::Pending {
                    e.permission_id = Some(d.share_with(&e.item.id, &dest, "writer", true)?);
                    e.status = Status::Shared;
                }
                if e.status == Status::Shared {
                    d.accept_ownership(&e.item.id, e.permission_id.as_deref().unwrap_or_default())?;
                    e.dest_id = Some(e.item.id.clone()); // same file, new owner
                    e.status = Status::Moved;
                }
                if e.status == Status::Moved {
                    d.place(&e.item.id, parent, &job_id)?;
                    e.status = Status::Placed;
                }
            }
            Action::Copy => {
                if e.status == Status::Pending {
                    if e.item.owned_by_me {
                        e.permission_id = Some(d.share_with(&e.item.id, &dest, "reader", false)?);
                    }
                    e.status = Status::Shared;
                }
                if e.status == Status::Shared {
                    // A retry may follow a copy whose answer was lost: look for it before copying again.
                    let earlier = if e.tries > 1 { d.find_copy(&e.item.id, &job_id)? } else { None };
                    e.dest_id = Some(match earlier {
                        Some(id) => id,
                        None => d.copy_into(&e.item.id, &e.item.name, parent, &job_id)?,
                    });
                    e.status = Status::Placed;
                }
            }
        }
        Ok(())
    }

    /// Compare B against the manifest: ownership for transfers, checksum for copies.
    /// One listing of everything the job tagged in B; a per-file read only for what it misses.
    pub fn verify(&mut self, d: &Drive, dir: &Path) -> Result<Progress> {
        let listed = d.job_files(&self.id)?;
        for e in self.entries.iter_mut().filter(|e| e.status == Status::Placed) {
            let Some(id) = e.dest_id.clone() else { continue };
            let found = match listed.get(&id) {
                Some(v) => Ok(v.clone()),
                // Placed by an older version (untagged), or Drive's search index is behind.
                None => d.get(Role::Dest, &id),
            };
            match found {
                Ok(v) => match check(e, &v) {
                    Ok(()) => e.status = Status::Verified,
                    Err(why) => e.note = Some(why.into()),
                },
                Err(err) => e.note = Some(err.to_string()),
            }
        }
        self.save(dir)?;
        Ok(self.progress())
    }
}

/// Does B's view of the file match what this entry should have produced?
fn check(e: &Entry, v: &serde_json::Value) -> std::result::Result<(), &'static str> {
    let owned = v["ownedByMe"].as_bool().unwrap_or(false);
    let md5_ok = e.item.md5.is_none() || v["md5Checksum"].as_str() == e.item.md5.as_deref();
    match e.action {
        Action::Transfer | Action::Copy | Action::Folder if !owned => Err("B is not the owner yet"),
        Action::Copy if !md5_ok => Err("checksum differs"),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanItem;

    fn item(id: &str, mime: &str) -> Item {
        Item { id: id.into(), name: id.into(), mime: mime.into(), parents: vec![], bytes: 1, md5: None, owned_by_me: true, can_copy: true }
    }

    #[test]
    fn only_unfinished_files_are_open_for_writes() {
        let plan = Plan {
            mode: crate::plan::Mode::Transfer,
            items: vec![
                PlanItem { item: item("folder", crate::drive::FOLDER), action: Action::Folder, path: "f".into() },
                PlanItem { item: item("a", "text/plain"), action: Action::Transfer, path: "f/a".into() },
                PlanItem { item: item("b", "text/plain"), action: Action::Copy, path: "f/b".into() },
                PlanItem { item: item("c", "text/plain"), action: Action::Skip("shortcut".into()), path: "f/c".into() },
                PlanItem { item: item("d", "text/plain"), action: Action::Transfer, path: "f/d".into() },
            ],
        };
        let mut job = Job::new(&plan, "a@x", "b@x");
        job.entries[4].status = Status::Verified;
        assert_eq!(job.allowed_ids(), vec!["a", "b"]);
    }
}
