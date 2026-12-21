//! A move job: the manifest (what to do, what's done), the mover and the checker.
//! Every step is journaled (one encrypted line, flushed) with a full snapshot every few hundred,
//! so a job survives crashes and restarts without rewriting the whole manifest each time.

use crate::drive::{Drive, Item, Role};
use crate::plan::{Action, Plan};
use crate::swy::{SwyError, JOB_FILES};
use anyhow::{anyhow, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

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
    #[serde(default)]
    pub rule_revision: String,
    /// Random id, tagged on every copy this job makes in B.
    #[serde(default = "new_id")]
    pub id: String,
    pub source_email: String,
    pub dest_email: String,
    /// Folder in B that holds everything ("From a@gmail.com").
    pub dest_root: Option<String>,
    pub entries: Vec<Entry>,
    /// Ownership offers B accepted in a review, as "item:permission". A fresh offer has a new
    /// permission id, so it needs a new review.
    #[serde(default)]
    pub accepted: Vec<String>,
    /// Source ids an approved cleanup moved to Trash in A.
    #[serde(default)]
    pub trashed: Vec<String>,
    /// Source ids the user chose to keep in A. They are not offered for cleanup again.
    #[serde(default)]
    pub kept: Vec<String>,
    /// Fingerprint of the migration spec this plan was built from. Approve binds to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub failed: usize,
    pub waiting: usize,
    /// Offered by A, waiting for B to accept in a review.
    #[serde(default)]
    pub awaiting_b: usize,
    /// Verified copies Drive keeps no checksum for (Google Docs, Sheets, Slides…): B has them,
    /// of the same type and owned by B, but their content could not be compared.
    #[serde(default)]
    pub no_checksum: usize,
    pub current: String,
}

/// One ownership request B can accept: the exact call that will run as B.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Request {
    pub item: String,
    pub permission: String,
    pub path: String,
}

pub(crate) fn new_id() -> String {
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
        Job { rule_revision: String::new(), id: new_id(), source_email: source_email.into(), dest_email: dest_email.into(), dest_root: None, entries, accepted: vec![], trashed: vec![], kept: vec![], spec: None }
    }

    pub fn path(dir: &Path) -> PathBuf {
        dir.join("job.sdv")
    }

    fn journal_path(dir: &Path) -> PathBuf {
        dir.join("job.log")
    }

    /// Write a full snapshot (atomic replace), then start a fresh journal.
    pub fn save(&self, dir: &Path) -> Result<()> {
        let data = crate::vault::lock(&serde_json::to_vec(self)?)?;
        let tmp = dir.join("job.sdv.tmp");
        std::fs::write(&tmp, data)?;
        std::fs::rename(tmp, Self::path(dir))?; // atomic replace: never a half-written job
        // Everything in the journal is now in the snapshot. If we crash before this, replaying
        // it again is harmless: each line sets an entry to a state, it doesn't add to one.
        let j = Self::journal_path(dir);
        if j.exists() {
            std::fs::write(j, b"")?;
        }
        Ok(())
    }

    /// Record one entry's new state: one encrypted line, flushed to disk before we go on.
    /// Cheap, so it runs before and after every step; full snapshots come every few hundred.
    fn journal(&self, dir: &Path, i: usize) -> Result<()> {
        use base64::Engine;
        use std::io::Write;
        let rec = serde_json::to_vec(&serde_json::json!({ "i": i, "e": &self.entries[i] }))?;
        let line = base64::engine::general_purpose::STANDARD.encode(crate::vault::lock(&rec)?);
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(Self::journal_path(dir))?;
        f.write_all(line.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_data()?;
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Option<Job>> {
        use base64::Engine;
        let p = Self::path(dir);
        if !p.exists() {
            return Ok(None);
        }
        let mut job: Job = serde_json::from_slice(&crate::vault::unlock(&std::fs::read(p)?)?)?;
        if let Ok(text) = std::fs::read_to_string(Self::journal_path(dir)) {
            for line in text.lines() {
                // A line cut by a crash fails to decode or decrypt: it and anything after it are
                // dropped, and that entry resumes from its previous state.
                let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(line) else { break };
                let Ok(plain) = crate::vault::unlock(&raw) else { break };
                let Ok(rec) = serde_json::from_slice::<serde_json::Value>(&plain) else { break };
                let (Some(i), Ok(e)) = (rec["i"].as_u64(), serde_json::from_value::<Entry>(rec["e"].clone())) else { break };
                if let Some(slot) = job.entries.get_mut(i as usize) {
                    *slot = e;
                }
            }
        }
        Ok(Some(job))
    }

    pub fn needs_resume(&self) -> bool {
        let p = self.progress();
        p.done < p.total && (self.dest_root.is_some() || self.entries.iter().any(|e|
            e.tries > 0 || !matches!(e.status, Status::Pending | Status::Skipped)))
    }

    pub fn progress(&self) -> Progress {
        let work = self.entries.iter().filter(|e| e.status != Status::Skipped);
        let mut p = Progress::default();
        for e in work {
            p.total += 1;
            match e.status {
                Status::Verified if e.action == Action::Copy && e.item.md5.is_none() => {
                    p.done += 1;
                    p.no_checksum += 1;
                }
                Status::Placed | Status::Verified => p.done += 1,
                Status::Failed => p.failed += 1,
                Status::Waiting => p.waiting += 1,
                Status::Shared if e.action == Action::Transfer && e.note.as_deref() == Some(AWAITING_B) => p.awaiting_b += 1,
                _ => {}
            }
        }
        p
    }

    /// Ownership offers waiting for B, in plan order. This is the exact list a review shows.
    pub fn requests(&self) -> Vec<Request> {
        self.entries
            .iter()
            .filter(|e| e.action == Action::Transfer && e.status == Status::Shared)
            .filter_map(|e| Some(Request { item: e.item.id.clone(), permission: e.permission_id.clone()?, path: e.path.clone() }))
            .filter(|r| !self.accepted.contains(&key(&r.item, &r.permission)))
            .collect()
    }

    /// Short id of an exact request list. Any change to the list changes it.
    pub fn review_id(requests: &[Request]) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        for r in requests {
            h.update(key(&r.item, &r.permission).as_bytes());
            h.update(b"\n");
        }
        h.finalize().iter().take(4).map(|b| format!("{b:02X}")).collect()
    }

    /// B accepts the reviewed list. Refused if the list changed since `review_id` was shown.
    pub fn accept(&mut self, review_id: &str, dir: &Path) -> Result<usize> {
        let _lease = crate::lease::Lease::take_for(dir, "accepting ownership in B")?;
        let reqs = self.requests();
        if reqs.is_empty() {
            anyhow::bail!("No requests need your decision.");
        }
        if Self::review_id(&reqs) != review_id {
            anyhow::bail!("The requests changed since you reviewed them. Review them again.");
        }
        self.accepted.extend(reqs.iter().map(|r| key(&r.item, &r.permission)));
        self.save(dir)?;
        Ok(reqs.len())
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

    pub(crate) fn validate_accounts(&self, d: &Drive) -> Result<()> {
        let a = d.account(Role::Source)?.email;
        let b = d.account(Role::Dest)?.email;
        if a.is_empty() || b.is_empty() || a.eq_ignore_ascii_case(&b)
            || !a.eq_ignore_ascii_case(&self.source_email) || !b.eq_ignore_ascii_case(&self.dest_email) {
            return Err(anyhow!("Drive accounts differ from this plan. Reconnect the original accounts or review a new plan."));
        }
        Ok(())
    }

    /// Run (or resume) the move. Stops cleanly when `stop` is set. Safe to call again.
    /// The plan's file ids are open for writing only while this runs.
    pub fn run(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, on_progress: impl FnMut(&Progress) + Send) -> Result<()> {
        let _lease = crate::lease::Lease::take_for(dir, "copying files")?;
        let saved = Self::load(dir)?.ok_or_else(|| anyhow!("No saved Drive plan"))?;
        if saved.id != self.id {
            return Err(anyhow!("Drive plan changed. Review the current plan first."));
        }
        *self = saved;
        crate::studio::Library::load(dir)?.check_revision(&self.rule_revision)?;
        d.swy.validate_drive_policy(d.m)?;
        self.validate_accounts(d)?;
        d.swy.set_list(JOB_FILES, &self.allowed_ids())?;
        // A pause asked for by the assistant (or any other process) arrives as a file.
        let request = dir.join(crate::mcp::STOP_REQUEST);
        let _ = std::fs::remove_file(&request);
        let finished = AtomicBool::new(false);
        let result = std::thread::scope(|s| {
            s.spawn(|| {
                while !finished.load(Ordering::Relaxed) {
                    if std::fs::remove_file(&request).is_ok() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            });
            let r = self.run_open(d, dir, stop, on_progress);
            finished.store(true, Ordering::Relaxed);
            r
        });
        // No job, no writes: close the list even when the run failed.
        let closed = d.swy.set_list(JOB_FILES, &[]);
        result.and(closed)
    }

    fn run_open(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, mut on_progress: impl FnMut(&Progress) + Send) -> Result<()> {
        if self.dest_root.is_none() {
            // An earlier run may have made it and lost the answer: one lookup per run, not per file.
            let id = match d.find_copy(ROOT_TAG, &self.id).map_err(|e| anyhow!("{e}"))? {
                Some(id) => id,
                None => d.create_folder(Role::Dest, &format!("From {}", self.source_email), None, Some(ROOT_TAG), &self.id).map_err(|e| anyhow!("{e}"))?,
            };
            self.dest_root = Some(id);
            self.save(dir)?;
        }
        let root = self.dest_root.clone().unwrap();
        let open = |e: &Entry| !matches!(e.status, Status::Placed | Status::Verified | Status::Skipped);

        let planned: HashSet<String> = self.entries.iter().filter(|e| e.action == Action::Folder).map(|e| e.item.id.clone()).collect();

        // Phase 1: folders, one at a time and in plan order, so a parent always exists first.
        let mut folders: HashMap<String, String> = HashMap::new();
        let mut last = None;
        for i in 0..self.entries.len() {
            if self.entries[i].action != Action::Folder {
                continue;
            }
            if open(&self.entries[i]) {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let Some(parent) = parent_of(&self.entries[i], &folders, &planned, &root) else {
                    self.entries[i].note = Some(WAITING_FOR_FOLDER.into());
                    continue;
                };
                self.do_one(i, d, dir, &parent, &mut on_progress, &mut last)?;
            }
            if let Some(id) = &self.entries[i].dest_id {
                folders.insert(self.entries[i].item.id.clone(), id.clone());
            }
        }

        // Phase 2: files, by a few workers. Each file is independent once its folder exists.
        let mut todo = Vec::new();
        for i in 0..self.entries.len() {
            let e = &mut self.entries[i];
            if e.action == Action::Folder || !open(e) {
                continue;
            }
            match parent_of(e, &folders, &planned, &root) {
                Some(parent) => todo.push((i, parent)),
                None => e.note = Some(WAITING_FOR_FOLDER.into()),
            }
        }
        let (dest, job_id, accepted) = (self.dest_email.clone(), self.id.clone(), self.accepted.clone());
        let next = AtomicUsize::new(0);
        let halt = AtomicBool::new(false);
        let failure: Mutex<Option<anyhow::Error>> = Mutex::new(None);
        {
            // The manifest is shared: a worker holds the lock only to claim or record an entry,
            // never during a Google call. Progress counts the whole manifest, so it is reported at most every PROGRESS_EVERY
            // instead of once per item (that was quadratic on a big move).
            let shared = Mutex::new((&mut *self, &mut on_progress, None::<std::time::Instant>, 0usize));
            let fail = |err: anyhow::Error| {
                halt.store(true, Ordering::Relaxed);
                failure.lock().unwrap().get_or_insert(err);
            };
            std::thread::scope(|s| {
                for _ in 0..workers().min(todo.len()) {
                    s.spawn(|| loop {
                        if stop.load(Ordering::Relaxed) || halt.load(Ordering::Relaxed) {
                            break;
                        }
                        let Some((i, parent)) = todo.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                        let i = *i;
                        let claimed = {
                            let mut g = shared.lock().unwrap();
                            let (job, report, last, _) = &mut *g;
                            job.entries[i].tries += 1;
                            if last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY) {
                                *last = Some(std::time::Instant::now());
                                let mut p = job.progress();
                                p.current = job.entries[i].path.clone();
                                report(&p);
                            }
                            job.journal(dir, i).map(|()| job.entries[i].clone())
                        };
                        let mut e = match claimed {
                            Ok(e) => e,
                            Err(err) => break fail(err),
                        };
                        let r = step_entry(&mut e, d, parent, &dest, &job_id, &accepted);
                        settle(&mut e, r);
                        let mut g = shared.lock().unwrap();
                        let (job, _, _, since) = &mut *g;
                        job.entries[i] = e;
                        *since += 1;
                        let saved = if *since >= SNAPSHOT_EVERY {
                            *since = 0;
                            job.save(dir)
                        } else {
                            job.journal(dir, i)
                        };
                        if let Err(err) = saved {
                            break fail(err);
                        }
                    });
                }
            });
        }
        // Whatever happened, leave one clean snapshot behind.
        self.save(dir)?;
        if let Some(err) = failure.into_inner().unwrap() {
            return Err(err);
        }
        on_progress(&self.progress());
        Ok(())
    }

    /// One entry, on this thread: claim, step, record.
    fn do_one(&mut self, i: usize, d: &Drive, dir: &Path, parent: &str, on_progress: &mut impl FnMut(&Progress), last: &mut Option<std::time::Instant>) -> Result<()> {
        if last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY) {
            *last = Some(std::time::Instant::now());
            let mut p = self.progress();
            p.current = self.entries[i].path.clone();
            on_progress(&p);
        }
        self.entries[i].tries += 1;
        self.journal(dir, i)?;
        let (dest, job_id) = (self.dest_email.clone(), self.id.clone());
        let accepted = self.accepted.clone();
        let e = &mut self.entries[i];
        let r = step_entry(e, d, parent, &dest, &job_id, &accepted);
        settle(e, r);
        self.journal(dir, i)
    }

    /// Compare B against the manifest: ownership for transfers, checksum for copies.
    /// One listing of everything the job tagged in B; a per-file read only for what it misses.
    pub fn verify(&mut self, d: &Drive, dir: &Path) -> Result<Progress> {
        let _lease = crate::lease::Lease::take_for(dir, "verifying the copy")?;
        // Callers load the job before this lease. A move may have saved progress in between, so
        // work on the saved copy; never write back a stale one or one for a different plan.
        let saved = Job::load(dir)?.context("No saved plan.")?;
        ensure!(saved.id == self.id, "The saved plan changed. Check status and verify again.");
        *self = saved;
        self.validate_accounts(d)?;
        let listed = d.job_files(&self.id)?;
        for e in self.entries.iter_mut().filter(|e| matches!(e.status, Status::Placed | Status::Verified)) {
            e.status = Status::Placed;
            e.note = None;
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

/// Stands in for a source id on the job's root folder in B, so a retry can find it.
const ROOT_TAG: &str = "root";

/// Full snapshots this often; the journal covers the steps in between.
const SNAPSHOT_EVERY: usize = 500;
const PROGRESS_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

/// Where this entry goes in B. `None` while its folder is planned but not made yet (its create
/// failed or is waiting for approval): filing it under the root instead would scramble the tree.
/// Parallel file workers: `SWYTCHDRIVE_WORKERS`, 1 to 8, default 3. Drive starts answering
/// "slow down" above a few writes a second per user, so more is rarely faster.
fn workers() -> usize {
    std::env::var("SWYTCHDRIVE_WORKERS").ok().and_then(|v| v.parse().ok()).unwrap_or(3).clamp(1, 8)
}

fn parent_of(e: &Entry, folders: &HashMap<String, String>, planned: &HashSet<String>, root: &str) -> Option<String> {
    for p in &e.item.parents {
        if let Some(id) = folders.get(p) {
            return Some(id.clone());
        }
        if planned.contains(p) {
            return None;
        }
    }
    Some(root.to_string())
}

const WAITING_FOR_FOLDER: &str = "waiting for its folder; run the move again";
/// Note on a transfer A has offered and B hasn't accepted in a review yet.
pub const AWAITING_B: &str = "Waiting for B to accept ownership. Review it in Approvals or with `swytchdrive approve`.";

fn key(item: &str, permission: &str) -> String {
    format!("{item}:{permission}")
}

/// Record how a step ended.
fn settle(e: &mut Entry, r: std::result::Result<(), SwyError>) {
    match r {
        Ok(()) if e.note.as_deref() == Some(AWAITING_B) && e.status == Status::Shared => {}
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
}

/// Advance one entry as far as it can go. Each sub-step is recorded, so a retry resumes there.
fn step_entry(e: &mut Entry, d: &Drive, parent: &str, dest: &str, job_id: &str, accepted: &[String]) -> std::result::Result<(), SwyError> {
    if e.status == Status::Failed || e.status == Status::Waiting {
        // retry from the last good point
        e.status = if e.dest_id.is_some() { Status::Moved } else if e.permission_id.is_some() { Status::Shared } else { Status::Pending };
    }
    match e.action.clone() {
        Action::Skip(_) => {}
        Action::Folder => {
            if e.dest_id.is_none() {
                // A retry may follow a create whose answer was lost: look for it first.
                let earlier = if e.tries > 1 { d.find_copy(&e.item.id, job_id)? } else { None };
                e.dest_id = Some(match earlier {
                    Some(id) => id,
                    None => d.create_folder(Role::Dest, &e.item.name, Some(parent), Some(&e.item.id), job_id)?,
                });
            }
            e.status = Status::Placed;
        }
        Action::Transfer => {
            if e.status == Status::Pending {
                e.permission_id = Some(d.share_with(&e.item.id, dest, "writer", true)?);
                e.status = Status::Shared;
            }
            if e.status == Status::Shared {
                // Only B's review lets the app accept as B, and only for the exact offer reviewed.
                if !accepted.contains(&key(&e.item.id, e.permission_id.as_deref().unwrap_or_default())) {
                    e.note = Some(AWAITING_B.into());
                    return Ok(());
                }
                match d.accept_ownership(&e.item.id, e.permission_id.as_deref().unwrap_or_default()) {
                    // Google refused: the offer is gone (withdrawn in A, expired, or declined).
                    // Make a fresh offer next time instead of retrying a dead one forever.
                    Err(SwyError::Http(code, m)) if (400..500).contains(&code) => {
                        e.permission_id = None;
                        return Err(SwyError::Http(code, m));
                    }
                    r => r?,
                }
                e.dest_id = Some(e.item.id.clone()); // same file, new owner
                e.status = Status::Moved;
            }
            if e.status == Status::Moved {
                d.place(&e.item.id, parent, job_id)?;
                e.status = Status::Placed;
            }
        }
        Action::Copy => {
            if e.status == Status::Pending {
                if e.item.owned_by_me {
                    e.permission_id = Some(d.share_with(&e.item.id, dest, "reader", false)?);
                }
                e.status = Status::Shared;
            }
            if e.status == Status::Shared {
                // A retry may follow a copy whose answer was lost: look for it before copying again.
                let earlier = if e.tries > 1 { d.find_copy(&e.item.id, job_id)? } else { None };
                e.dest_id = Some(match earlier {
                    Some(id) => id,
                    None => d.copy_into(&e.item.id, &e.item.name, parent, job_id)?,
                });
                e.status = Status::Placed;
            }
        }
    }
    Ok(())
}

/// Does B's view of the file match what this entry should have produced?
fn check(e: &Entry, v: &serde_json::Value) -> std::result::Result<(), &'static str> {
    if v["trashed"].as_bool() != Some(false) || v["id"].as_str() != e.dest_id.as_deref() {
        return Err("B's active item could not be confirmed");
    }
    let owned = v["ownedByMe"].as_bool().unwrap_or(false);
    let md5_ok = e.item.md5.is_none() || v["md5Checksum"].as_str() == e.item.md5.as_deref();
    // Without a checksum (Google Docs and other native files) the type is the one thing left to
    // compare: a copy must not come back as something else.
    let type_ok = v["mimeType"].as_str().is_none_or(|m| m == e.item.mime);
    match e.action {
        Action::Transfer | Action::Copy | Action::Folder if !owned => Err("B is not the owner yet"),
        Action::Copy if !md5_ok => Err("checksum differs"),
        Action::Copy if !type_ok => Err("file type differs"),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanItem;
    use std::io::Write;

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
        assert!(!job.needs_resume());
        job.dest_root = Some("started".into());
        assert!(job.needs_resume());
        job.dest_root = None;
        job.entries[1].tries = 1;
        assert!(job.needs_resume());
        job.entries[4].status = Status::Verified;
        assert_eq!(job.allowed_ids(), vec!["a", "b"]);
    }
    #[test]
    fn b_accepts_only_the_exact_list_it_reviewed() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = std::env::temp_dir().join(format!("sd-review-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let items = ["a", "b"].map(|id| PlanItem { item: item(id, "text/plain"), action: Action::Transfer, path: id.into() });
        let mut job = Job::new(&Plan { mode: crate::plan::Mode::Transfer, items: items.to_vec() }, "a@x", "b@x");
        for (e, p) in job.entries.iter_mut().zip(["p1", "p2"]) {
            e.status = Status::Shared;
            e.permission_id = Some(p.into());
        }
        let seen = Job::review_id(&job.requests());
        // A fresh offer for one file after the review: the reviewed list no longer holds.
        job.entries[1].permission_id = Some("p2-new".into());
        assert!(job.accept(&seen, &dir).is_err());
        let now = Job::review_id(&job.requests());
        assert_eq!(job.accept(&now, &dir).unwrap(), 2);
        assert!(job.requests().is_empty());
        assert!(job.accept(&now, &dir).is_err(), "nothing left to accept");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn journal_replays_up_to_the_first_torn_line() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = std::env::temp_dir().join(format!("sd-journal-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let items = ["a", "b", "c"].map(|id| PlanItem { item: item(id, "text/plain"), action: Action::Transfer, path: id.into() });
        let plan = Plan { mode: crate::plan::Mode::Transfer, items: items.to_vec() };
        let mut job = Job::new(&plan, "a@x", "b@x");
        job.save(&dir).unwrap();

        job.entries[0].status = Status::Placed;
        job.journal(&dir, 0).unwrap();
        // A crash mid-write leaves half a line; nothing after it can be trusted.
        std::fs::OpenOptions::new().append(true).open(Job::journal_path(&dir)).unwrap().write_all(b"AAAA\n").unwrap();
        job.entries[1].status = Status::Placed;
        job.journal(&dir, 1).unwrap();

        let back = Job::load(&dir).unwrap().unwrap();
        assert_eq!(back.entries[0].status, Status::Placed);
        assert_eq!(back.entries[1].status, Status::Pending);

        // A snapshot folds the journal in and empties it.
        job.save(&dir).unwrap();
        assert_eq!(std::fs::read(Job::journal_path(&dir)).unwrap().len(), 0);
        assert_eq!(Job::load(&dir).unwrap().unwrap().entries[1].status, Status::Placed);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn verify_never_writes_back_a_stale_or_replaced_plan() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = tempfile::tempdir().unwrap();
        let items = ["a", "b"].map(|id| PlanItem { item: item(id, "text/plain"), action: Action::Copy, path: id.into() });
        let plan = Plan { mode: crate::plan::Mode::Copy, items: items.to_vec() };
        let mut stale = Job::new(&plan, "a@x", "b@x");
        stale.save(dir.path()).unwrap();
        // A different plan is saved after the caller loaded `stale` (another process, or the agent).
        let newer = Job::new(&plan, "a@x", "b@x");
        newer.save(dir.path()).unwrap();
        // No Drive call is reached: a swy that does not exist would fail loudly if one were.
        let swy = crate::swy::Swy { bin: "/nonexistent/swy".into(), project: dir.path().into(), token: None, audit_dir: None, env: vec![] };
        let m = crate::methods::Methods::default();
        let err = stale.verify(&Drive { swy: &swy, m: &m }, dir.path()).unwrap_err();
        assert!(err.to_string().contains("saved plan changed"), "{err}");
        assert_eq!(Job::load(dir.path()).unwrap().unwrap().id, newer.id, "the newer plan must survive");
    }

    #[test]
    fn files_wait_for_a_planned_folder_instead_of_landing_in_the_root() {
        let mut e = Entry {
            item: item("f", "text/plain"),
            path: "Photos/f".into(),
            action: Action::Transfer,
            status: Status::Pending,
            dest_id: None,
            permission_id: None,
            note: None,
            tries: 0,
        };
        e.item.parents = vec!["photos".into()];
        let planned: HashSet<String> = ["photos".to_string()].into();
        let mut made = HashMap::new();
        assert_eq!(parent_of(&e, &made, &planned, "root"), None);
        made.insert("photos".to_string(), "b-photos".to_string());
        assert_eq!(parent_of(&e, &made, &planned, "root").as_deref(), Some("b-photos"));
        // A parent outside the plan (not moved) puts the file at the root.
        assert_eq!(parent_of(&e, &HashMap::new(), &HashSet::new(), "root").as_deref(), Some("root"));
    }

    #[test]
    fn copies_without_a_checksum_are_checked_for_type_and_counted_apart() {
        let doc = "application/vnd.google-apps.document";
        let mut e = Entry { item: item("d", doc), path: "Docs/d".into(), action: Action::Copy, status: Status::Placed,
            dest_id: Some("bd".into()), permission_id: None, note: None, tries: 1 };
        let seen = |mime: &str| serde_json::json!({"id": "bd", "trashed": false, "ownedByMe": true, "mimeType": mime});
        assert_eq!(check(&e, &seen(doc)), Ok(()));
        assert_eq!(check(&e, &seen("application/pdf")), Err("file type differs"));
        assert_eq!(check(&e, &serde_json::json!({"id": "bd", "trashed": false, "ownedByMe": true})), Ok(()), "older answers without a type still pass on ownership");
        e.item.md5 = Some("abc".into());
        assert_eq!(check(&e, &seen(doc)), Err("checksum differs"));
        let mut hashed = e.clone();
        hashed.item.id = "h".into();
        e.item.md5 = None;
        e.status = Status::Verified;
        hashed.status = Status::Verified;
        let job = Job { entries: vec![e, hashed], ..Job::new(&Plan { mode: crate::plan::Mode::Copy, items: vec![] }, "a@x", "b@x") };
        let p = job.progress();
        assert_eq!((p.done, p.no_checksum), (2, 1), "only the copy Drive keeps no checksum for is counted apart");
    }
}
