//! A move job: the manifest (what to do, what's done), the mover and the checker.
//! Every step is one sealed SQLite row, committed before the next call, so a job survives
//! crashes and restarts without rewriting the whole manifest.

mod budget;
mod shares;
mod steps;
mod store;
pub use budget::DailyLimit;
use budget::CopyBudget;
use steps::*;
use crate::drive::{Drive, Item, Role};
use crate::plan::{Action, Plan, DAILY_COPY_LIMIT, DAY_SECS};
use crate::swy::{SwyError, JOB_FILES, REVOKE_PERMISSIONS, SHARE_EMAILS, SHARE_PEOPLE};
use anyhow::{anyhow, ensure, Context, Result};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::hash::BuildHasher;
use std::sync::{Arc, LazyLock, Mutex};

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
    /// Verify found that B's copy is not right: other content or type, or gone (F-199). Copied
    /// again only when the person asks.
    Mismatch,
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
    /// When a copy landed in B (Unix seconds): Google's daily copy limit counts the last 24 hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_at: Option<u64>,
    /// The read access this copy gave B is gone again (F-158).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub revoked: bool,
    /// Copies of this file in B that verify refused. They stay in B; a new copy is made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaced: Vec<String>,
    /// People who get access to B's copy, as they have to the original (F-212).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub access: Vec<crate::people::Grant>,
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
    /// B's permission id, read from Google at the start of each run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dest_permission: Option<String>,
    pub entries: Vec<Entry>,
    /// Ownership offers B accepted in a review, as "item:permission". Google reuses a person's
    /// permission id, so a refused offer is taken off this list and its next one is reviewed again.
    #[serde(default)]
    pub accepted: Vec<String>,
    /// Source ids an approved cleanup moved to Trash in A.
    #[serde(default)]
    pub trashed: Vec<String>,
    /// Source ids the user chose to keep in A. They are not offered for cleanup again.
    #[serde(default)]
    pub kept: Vec<String>,
    /// The spec's conflict rule "skip": a file B already has a copy of from an earlier
    /// SwytchDrive move is left out instead of copied again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skip_existing: bool,
    /// A delta run: the id of the finished run it follows, whose folders in B it reuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_of: Option<String>,
    /// When every item of this run was done (Unix seconds); a delta spec's next run is due
    /// `every_hours` after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<u64>,
    /// Fingerprint of the migration spec this plan was built from. Approve binds to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<String>,
    /// The Swytchcode account that planned it (see `history`). None in plans from before F-190.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Source ids of the files tried first (F-209). Set while only those were copied, empty once
    /// the full move started: until then the plan can still be replaced.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trial: Vec<String>,
    /// Let Google mail the people who get access to the copies (F-212).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub share_email: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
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
    /// Copies in B that verify refused (F-199).
    #[serde(default)]
    pub mismatch: usize,
    /// Read shares this move gave B on A's originals that are still in place (F-158).
    #[serde(default)]
    pub shares_left: usize,
    /// Files tried first, and how many of them are in B (F-209). 0 outside a test.
    #[serde(default)]
    pub trial_total: usize,
    /// Access to copies that was planned and not given yet (F-212).
    #[serde(default)]
    pub access_left: usize,
    #[serde(default)]
    pub trial_done: usize,
    pub current: String,
}

/// One ownership request B can accept: the exact call that will run as B.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Request {
    pub item: String,
    pub permission: String,
    pub path: String,
}

pub fn new_id() -> String {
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
                copied_at: None,
                revoked: false,
                replaced: vec![],
                access: vec![],
            })
            .collect();
        Job { rule_revision: String::new(), id: new_id(), source_email: source_email.into(), dest_email: dest_email.into(), dest_root: None, dest_permission: None, entries, accepted: vec![], trashed: vec![], kept: vec![], skip_existing: false, delta_of: None, finished_at: None, spec: None, account: None, trial: vec![], share_email: false }
    }

    /// The saved job: a SQLite file whose rows are each sealed with the vault, so file names,
    /// ids and emails stay encrypted at rest while one item's change is one small write.
    /// Make this plan a delta run after `base`: copies land in the same root folder in B,
    /// folders B already has are reused, and a changed file is marked as such (its earlier
    /// copy stays; nothing is replaced).
    pub fn follow(&mut self, base: &Job) {
        let done: HashMap<&str, &Entry> = base.entries.iter()
            .filter(|e| e.dest_id.is_some() && matches!(e.status, Status::Placed | Status::Verified | Status::Skipped))
            .map(|e| (e.item.id.as_str(), e))
            .collect();
        self.dest_root = base.dest_root.clone();
        self.delta_of = Some(base.id.clone());
        for e in &mut self.entries {
            let Some(old) = done.get(e.item.id.as_str()) else { continue };
            match e.action {
                Action::Folder if old.action == Action::Folder => {
                    // The folder in B keeps the access the last run gave.
                    for g in &mut e.access {
                        g.done = old.access.iter().any(|o| o.done && o.email == g.email && o.level == g.level);
                    }
                    e.dest_id = old.dest_id.clone();
                    e.status = Status::Placed;
                }
                Action::Copy | Action::Transfer => e.note = Some(CHANGED.into()),
                // Left out as unchanged: a new shortcut to it still needs to know B's id.
                Action::Skip(_) => e.dest_id = old.dest_id.clone(),
                _ => {}
            }
        }
    }

    pub fn needs_resume(&self) -> bool {
        if !self.trial.is_empty() {
            return false; // only a test ran; the person decides again
        }
        let p = self.progress();
        p.done + p.mismatch < p.total && (self.dest_root.is_some() || self.entries.iter().any(|e|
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
                Status::Mismatch => p.mismatch += 1,
                Status::Failed => p.failed += 1,
                Status::Waiting => p.waiting += 1,
                Status::Shared if e.action == Action::Transfer && e.note.as_deref() == Some(AWAITING_B) => p.awaiting_b += 1,
                _ => {}
            }
        }
        p.shares_left = self.open_shares();
        p.access_left = self.access_left();
        for e in self.entries.iter().filter(|e| self.trial.contains(&e.item.id)) {
            p.trial_total += 1;
            p.trial_done += usize::from(matches!(e.status, Status::Placed | Status::Verified));
        }
        p
    }

    /// Up to `n` files to try first: every type in turn, small to large within a type, and
    /// nothing over 1 GB. Only copies, because a changed owner is not a test. The same plan
    /// always gives the same files, so a paused test goes on with them.
    fn sample(&self, n: usize) -> Vec<String> {
        let mut by_kind: std::collections::BTreeMap<(crate::filter::Kind, bool), Vec<&Entry>> = Default::default();
        for e in self.entries.iter().filter(|e| e.action == Action::Copy && e.item.bytes <= 1_000_000_000) {
            by_kind.entry((crate::filter::Kind::of(&e.item.mime), e.item.md5.is_none())).or_default().push(e);
        }
        let share = n.div_ceil(by_kind.len().max(1));
        let mut queues: Vec<Vec<&Entry>> = by_kind.into_values().map(|mut list| {
            list.sort_by_key(|e| e.item.bytes);
            // Evenly spaced first, then the rest, so a type with few files leaves its room to others.
            let step = (list.len() / share).max(1);
            let (mut spread, rest): (Vec<_>, Vec<_>) = list.into_iter().enumerate().partition(|(i, _)| i % step == 0);
            spread.extend(rest);
            spread.into_iter().map(|(_, e)| e).rev().collect()
        }).collect();
        let mut out = Vec::new();
        while out.len() < n && queues.iter().any(|q| !q.is_empty()) {
            for q in queues.iter_mut().filter(|q| !q.is_empty()) {
                if out.len() < n {
                    out.extend(q.pop().map(|e| e.item.id.clone()));
                }
            }
        }
        out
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
        h.finalize().iter().take(8).map(|b| format!("{b:02X}")).collect()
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
        let shares = self.folder_shares();
        self.entries
            .iter()
            .enumerate()
            .filter(|(i, e)| matches!(e.action, Action::Transfer | Action::Copy) || shares.contains(i) || self.read_share(e))
            .filter(|(_, e)| e.action == Action::Folder || !matches!(e.status, Status::Verified | Status::Skipped | Status::Mismatch) || self.read_share(e))
            .map(|(_, e)| e.item.id.as_str())
            .collect()
    }

    /// Run (or resume) the move. Stops cleanly when `stop` is set. Safe to call again.
    /// The plan's file ids are open for writing only while this runs.
    pub fn run(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, on_progress: impl FnMut(&Progress) + Send) -> Result<()> {
        self.run_first(d, dir, stop, None, on_progress)
    }

    /// Copy only `first` files of different types and sizes, with the folders above them, before
    /// the whole move (F-209). The full move goes on from there and does not copy them again.
    pub fn run_first(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, first: Option<usize>, on_progress: impl FnMut(&Progress) + Send) -> Result<()> {
        let _lease = crate::lease::Lease::take_for(dir, "copying files")?;
        let saved = Self::load(dir)?.ok_or_else(|| anyhow!("No saved Drive plan"))?;
        if saved.id != self.id {
            return Err(anyhow!("Drive plan changed. Review the current plan first."));
        }
        *self = saved;
        crate::studio::Library::load(dir)?.check_revision(&self.rule_revision)?;
        let trial = first.map_or_else(Vec::new, |n| self.sample(n));
        ensure!(first.is_none() || !trial.is_empty(), "Nothing to try first: this plan has no file to copy.");
        ensure!(first.is_none() || !self.needs_resume(), "The full move already started. Resume it.");
        if trial != self.trial {
            self.trial = trial;
            self.save(dir)?;
        }
        d.swy.validate_drive_policy(d.m)?;
        // A transfer changes owners in A: the next scan lists A again (F-132).
        crate::mark_scan_stale(dir);
        self.dest_permission = self.validate_accounts(d)?;
        // A crash while people were given access may have left their list open.
        for list in [SHARE_PEOPLE, SHARE_EMAILS] {
            d.swy.set_list(list, &[])?;
        }
        d.swy.set_list(JOB_FILES, &self.allowed_ids())?;
        // A pause asked for by the assistant (or any other process) arrives as a file.
        let request = dir.join(crate::mcp::STOP_REQUEST);
        let _ = std::fs::remove_file(&request);
        let before = self.progress();
        crate::applog::info(format!("move started: {} of {} done, {} failed, {} held", before.done, before.total, before.failed, before.waiting));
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
        self.keep_result(dir);
        let p = self.progress();
        let how = match &result {
            Ok(()) if stop.load(Ordering::Relaxed) => "paused".to_string(),
            Ok(()) => "ended".to_string(),
            Err(e) => format!("stopped ({})", crate::errors::code(&format!("{e:#}")).unwrap_or("no code")),
        };
        crate::applog::info(format!("move {how}: {} of {} done, {} failed, {} held, {} read shares left", p.done, p.total, p.failed, p.waiting, p.shares_left));
        result.and(closed)
    }

    fn run_open(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, mut on_progress: impl FnMut(&Progress) + Send) -> Result<()> {
        if self.dest_root.is_none() {
            // An earlier run may have made it and lost the answer: one lookup per run, not per file.
            let id = match d.find_copy(ROOT_TAG, &self.id, &[]).map_err(|e| anyhow!("{e}"))? {
                Some(id) => id,
                None => d.create_root(&format!("From {}", self.source_email), ROOT_TAG, &self.id).map_err(|e| anyhow!("{e}"))?,
            };
            self.dest_root = Some(id);
            self.save(dir)?;
        }
        let root = self.dest_root.clone().context("the top folder in the destination is missing")?;
        let open = |e: &Entry| !matches!(e.status, Status::Placed | Status::Verified | Status::Skipped | Status::Mismatch);

        // A test run touches its files and the folders above them, nothing else.
        let only = (!self.trial.is_empty()).then(|| self.with_parents(|e| self.trial.contains(&e.item.id)));
        let wanted = |i: usize| only.as_ref().is_none_or(|o| o.contains(&i));

        let planned: HashSet<String> = self.entries.iter().filter(|e| e.action == Action::Folder).map(|e| e.item.id.clone()).collect();

        // Phase 1: folders, one at a time and in plan order, so a parent always exists first.
        let mut folders: HashMap<String, String> = HashMap::new();
        let mut last = None;
        for i in 0..self.entries.len() {
            if self.entries[i].action != Action::Folder {
                continue;
            }
            if wanted(i) && open(&self.entries[i]) {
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

        // Share whole folders once where that opens nothing outside the plan (F-157). A failed
        // share costs nothing more: the files inside fall back to one share each.
        let shares = if only.is_some() { Vec::new() } else { self.folder_shares() };
        let copies_left = self.entries.iter().any(|e| e.action == Action::Copy && open(e));
        for &i in shares.iter().filter(|_| copies_left) {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let e = &self.entries[i];
            if e.permission_id.is_some() || e.dest_id.is_none() {
                continue;
            }
            if let Ok(id) = d.share_with(&e.item, &self.dest_email, "reader", false) {
                self.entries[i].permission_id = Some(id);
                self.journal(dir, i)?;
            }
        }
        let covered = self.covered(&shares);

        // The spec said "skip" for conflicts: copies B already has from an earlier move stay out.
        if self.skip_existing {
            let have = d.copied_by_other_jobs(&self.id)?;
            let mut changed = false;
            for e in self.entries.iter_mut().filter(|e| e.action == Action::Copy && e.dest_id.is_none() && open(e) && e.note.as_deref() != Some(CHANGED)) {
                if have.contains(&e.item.id) {
                    e.status = Status::Skipped;
                    e.note = Some(ALREADY_IN_B.into());
                    changed = true;
                }
            }
            if changed {
                self.save(dir)?;
            }
        }

        // Phase 2: files, by a few workers. Each file is independent once its folder exists.
        let had: Vec<Option<bool>> = self.entries.iter().map(|e| self.b_had(e)).collect();
        let mut todo = Vec::new();
        for (i, (e, had)) in self.entries.iter_mut().zip(had).enumerate() {
            if matches!(e.action, Action::Folder | Action::Shortcut) || !open(e) || !wanted(i) {
                continue;
            }
            match parent_of(e, &folders, &planned, &root) {
                Some(parent) => todo.push((i, parent, covered.contains(&i), had)),
                None => e.note = Some(WAITING_FOR_FOLDER.into()),
            }
        }
        let (dest, job_id, accepted) = (self.dest_email.clone(), self.id.clone(), self.accepted.clone());
        let budget = CopyBudget::new(&self.entries, unix_now());
        let limited = AtomicBool::new(false);
        let next = AtomicUsize::new(0);
        let halt = AtomicBool::new(false);
        let failure: Mutex<Option<anyhow::Error>> = Mutex::new(None);
        {
            // The manifest is shared: a worker holds the lock only to claim or record an entry,
            // never during a Google call. Progress counts the whole manifest, so it is reported at most every PROGRESS_EVERY
            // instead of once per item (that was quadratic on a big move).
            let shared = Mutex::new((&mut *self, &mut on_progress, None::<std::time::Instant>, budget));
            let fail = |err: anyhow::Error| {
                halt.store(true, Ordering::Relaxed);
                failure.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(err);
            };
            std::thread::scope(|s| {
                for _ in 0..workers().min(todo.len()) {
                    s.spawn(|| loop {
                        if stop.load(Ordering::Relaxed) || halt.load(Ordering::Relaxed) {
                            break;
                        }
                        let Some((i, parent, covered, had)) = todo.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                        let (i, covered, had) = (*i, *covered, *had);
                        let claimed = {
                            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                            let (job, report, last, budget) = &mut *g;
                            let Some(reserved) = budget.claim(&job.entries[i]) else {
                                limited.store(true, Ordering::Relaxed);
                                halt.store(true, Ordering::Relaxed);
                                break;
                            };
                            job.entries[i].tries += 1;
                            if last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY) {
                                *last = Some(std::time::Instant::now());
                                let mut p = job.progress();
                                p.current = job.entries[i].path.clone();
                                report(&p);
                            }
                            job.journal(dir, i).map(|()| (job.entries[i].clone(), reserved))
                        };
                        let (mut e, reserved) = match claimed {
                            Ok(e) => e,
                            Err(err) => break fail(err),
                        };
                        let r = step_entry(&mut e, d, parent, &dest, &job_id, &accepted, covered, had);
                        settle(&mut e, r);
                        let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                        let (job, _, _, budget) = &mut *g;
                        budget.settle(&mut e, reserved);
                        // A withdrawn offer: the next one carries the same permission id, so the
                        // old review must not count for it.
                        if e.action == Action::Transfer && e.permission_id.is_none() {
                            let gone = key(&e.item.id, "");
                            job.accepted.retain(|k| !k.starts_with(&gone));
                        }
                        job.entries[i] = e;
                        if let Err(err) = job.journal(dir, i) {
                            break fail(err);
                        }
                    });
                }
            });
        }
        if failure.lock().unwrap_or_else(|e| e.into_inner()).is_none() && !stop.load(Ordering::Relaxed) {
            if only.is_none() {
                self.shortcuts(d, dir, stop, &folders, &planned, &root)?;
            }
            self.revoke_shares(d, dir, false)?;
            if only.is_none() {
                self.give_access(d, dir, stop)?;
            }
        }
        let p = self.progress();
        if p.total > 0 && p.done == p.total && failure.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            self.finished_at.get_or_insert_with(unix_now);
        }
        // Whatever happened, leave one clean snapshot behind.
        self.save(dir)?;
        if let Some(err) = failure.into_inner().unwrap_or_else(|e| e.into_inner()) {
            return Err(err);
        }
        let budget = CopyBudget::new(&self.entries, unix_now());
        if let Some(until) = budget.blocked_until(&self.entries, open).filter(|_| limited.load(Ordering::Relaxed)) {
            on_progress(&self.progress());
            return Err(DailyLimit { dest: self.dest_email.clone(), until }.into());
        }
        on_progress(&self.progress());
        Ok(())
    }

    /// Phase 3: shortcuts, once the items they point to have an id in B.
    fn shortcuts(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool, folders: &HashMap<String, String>, planned: &HashSet<String>, root: &str) -> Result<()> {
        let todo: Vec<usize> = (0..self.entries.len())
            .filter(|&i| self.entries[i].action == Action::Shortcut && !matches!(self.entries[i].status, Status::Placed | Status::Verified | Status::Skipped))
            .collect();
        if todo.is_empty() {
            return Ok(());
        }
        let in_b: HashMap<String, Option<String>> = self.entries.iter().map(|e| (e.item.id.clone(), e.dest_id.clone())).collect();
        for i in todo {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let job_id = self.id.clone();
            let e = &mut self.entries[i];
            let Some(parent) = parent_of(e, folders, planned, root) else {
                e.note = Some(WAITING_FOR_FOLDER.into());
                continue;
            };
            let Some(target) = e.item.target.as_ref().and_then(|t| in_b.get(t).cloned().flatten()) else {
                e.note = Some(WAITING_FOR_TARGET.into());
                continue;
            };
            e.tries += 1;
            self.journal(dir, i)?;
            let e = &mut self.entries[i];
            let made = (|| match if e.tries > 1 { d.find_copy(&e.item.id, &job_id, &[])? } else { None } {
                Some(id) => Ok(id),
                None => d.create_shortcut(&e.item, &target, &parent, &job_id),
            })();
            let made = made.map(|id| {
                e.dest_id = Some(id);
                e.status = Status::Placed;
            });
            settle(e, made);
            self.journal(dir, i)?;
        }
        Ok(())
    }

    /// Copy again the files whose copy in B verify refused (F-199): `ids`, or all of them when
    /// empty. The old copies stay in B, because nothing here deletes. Returns how many will be
    /// copied by the next run.
    pub fn copy_again(&mut self, dir: &Path, ids: &[String]) -> Result<usize> {
        let _lease = crate::lease::Lease::take_for(dir, "planning another copy")?;
        let saved = Self::load(dir)?.context("No saved plan.")?;
        ensure!(saved.id == self.id, "The saved plan changed. Check status and try again.");
        *self = saved;
        let mut n = 0;
        for e in self.entries.iter_mut().filter(|e| e.status == Status::Mismatch && (ids.is_empty() || ids.contains(&e.item.id))) {
            e.replaced.extend(e.dest_id.take());
            e.access.iter_mut().for_each(|g| g.done = false);
            if e.revoked {
                e.permission_id = None;
                e.revoked = false;
            }
            e.status = if e.permission_id.is_some() { Status::Shared } else { Status::Pending };
            e.note = Some("to be copied again".into());
            n += 1;
        }
        ensure!(n > 0, "No copy needs to be made again. Run Verify first.");
        self.finished_at = None;
        self.save(dir)?;
        crate::applog::info(format!("copy again: {n} files"));
        Ok(n)
    }

    /// For the list of account pairs. It is a note beside the job, so a failure only gets logged.
    fn keep_result(&self, dir: &Path) {
        if self.trial.is_empty() {
            if let Err(e) = crate::pairs::keep(dir, self) {
                crate::applog::info(format!("the result for the pair list was not saved: {e}"));
            }
        }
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
        let r = step_entry(e, d, parent, &dest, &job_id, &accepted, false, Some(false));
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
        for e in self.entries.iter_mut().filter(|e| matches!(e.status, Status::Placed | Status::Verified | Status::Mismatch)) {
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
                    Err(why) => {
                        e.note = Some(why.into());
                        if e.action == Action::Copy && why != NOT_OWNER {
                            e.status = Status::Mismatch;
                        }
                    }
                },
                Err(SwyError::Http(404, _)) if e.action == Action::Copy => {
                    e.note = Some(GONE.into());
                    e.status = Status::Mismatch;
                }
                Err(err) => e.note = Some(err.to_string()),
            }
        }
        self.save(dir)?;
        self.keep_result(dir);
        let p = self.progress();
        crate::applog::info(format!("verify: {} of {} confirmed in B, {} without a checksum", p.done, p.total, p.no_checksum));
        Ok(p)
    }
}

/// Stands in for a source id on the job's root folder in B, so a retry can find it.
const ROOT_TAG: &str = "root";
const CHANGED: &str = "changed since the last run; the earlier copy stays in B";
const ALREADY_IN_B: &str = "B already has a copy from an earlier move (spec conflicts: skip)";

/// Full snapshots this often; the journal covers the steps in between.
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

const WAITING_FOR_TARGET: &str = "waiting for the file it points to; run the move again";
const WAITING_FOR_FOLDER: &str = "waiting for its folder; run the move again";
/// Note on a transfer A has offered and B hasn't accepted in a review yet.
pub const AWAITING_B: &str = "Waiting for B to accept ownership. Review it in Approvals or with `swytchdrive approve`.";

fn key(item: &str, permission: &str) -> String {
    format!("{item}:{permission}")
}

/// Record how a step ended.
fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::store::{LEGACY, LEGACY_JOURNAL};
    use super::*;
    use crate::plan::PlanItem;

    fn item(id: &str, mime: &str) -> Item {
        Item { id: id.into(), name: id.into(), mime: mime.into(), parents: vec![], bytes: 1, md5: None, owned_by_me: true, can_copy: true, modified: None, permission_ids: Some(vec!["owner".into()]), ..Default::default() }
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
    fn a_folder_is_shared_once_only_when_everything_under_it_is_copied() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("SWYTCHDRIVE_SHARE_EACH_FILE");
        let at = |id: &str, mime: &str, parent: &str| Item { parents: if parent.is_empty() { vec![] } else { vec![parent.into()] }, ..item(id, mime) };
        let folder = crate::drive::FOLDER;
        let mut items = vec![
            // R: two files and a subfolder with two more. Shared once.
            at("R", folder, ""), at("r1", "text/plain", "R"), at("r2", "text/plain", "R"),
            at("S", folder, "R"), at("s1", "text/plain", "S"), at("s2", "text/plain", "S"),
            // T: one file, so a folder share saves nothing.
            at("T", folder, ""), at("t1", "text/plain", "T"),
            // U: a shortcut is skipped, so B must not read U.
            at("U", folder, ""), at("u1", "text/plain", "U"), at("u2", "application/vnd.google-apps.shortcut", "U"),
            // V: someone else owns v2.
            at("V", folder, ""), at("v1", "text/plain", "V"), at("v2", "text/plain", "V"),
            // W: X inside is transferred, not copied; X itself has only transfers.
            // Y: B could already open y1, so sharing Y could change that.
            at("Y", folder, ""), at("y1", "text/plain", "Y"), at("y2", "text/plain", "Y"),
            // Z: an older scan did not say who can open z1.
            at("Z", folder, ""), at("z1", "text/plain", "Z"), at("z2", "text/plain", "Z"),
            at("W", folder, ""), at("w1", "text/plain", "W"), at("X", folder, "W"), at("x1", "text/plain", "X"), at("x2", "text/plain", "X"),
        ];
        items.iter_mut().find(|i| i.id == "v2").unwrap().owned_by_me = false;
        items.iter_mut().find(|i| i.id == "y1").unwrap().permission_ids = Some(vec!["owner".into(), "b".into()]);
        items.iter_mut().find(|i| i.id == "z1").unwrap().permission_ids = None;
        let per = HashMap::from([("X".to_string(), crate::plan::Mode::Transfer)]);
        let plan = Plan::build_with(&items, &[], crate::plan::Mode::Copy, &per);
        let mut job = Job::new(&plan, "a@x", "b@x");
        job.dest_permission = Some("b".into());
        let ids = |v: &[usize], job: &Job| v.iter().map(|&i| job.entries[i].item.id.clone()).collect::<Vec<_>>();
        let shares = job.folder_shares();
        assert_eq!(ids(&shares, &job), vec!["R"]);
        assert!(job.allowed_ids().contains(&"R"), "the policy list must open the folder for its share");
        // Nothing is covered until the share answered.
        assert!(job.covered(&shares).is_empty());
        let r = job.entries.iter().position(|e| e.item.id == "R").unwrap();
        job.entries[r].permission_id = Some("p".into());
        let mut got = ids(&job.covered(&shares).into_iter().collect::<Vec<_>>(), &job);
        got.sort();
        assert_eq!(got, vec!["R", "S", "r1", "r2", "s1", "s2"]);
        std::env::set_var("SWYTCHDRIVE_SHARE_EACH_FILE", "1");
        assert!(job.folder_shares().is_empty());
        std::env::remove_var("SWYTCHDRIVE_SHARE_EACH_FILE");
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
    fn an_old_plan_converts_once_and_each_step_is_one_sealed_row() {
        use base64::Engine;
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = tempfile::tempdir().unwrap();
        let items = ["a", "b", "c"].map(|id| PlanItem { item: item(id, "text/plain"), action: Action::Transfer, path: id.into() });
        let plan = Plan { mode: crate::plan::Mode::Transfer, items: items.to_vec() };
        let mut job = Job::new(&plan, "a@x", "b@x");
        // An earlier version's files: a sealed snapshot and a journal with a line cut by a crash.
        std::fs::write(dir.path().join(LEGACY), crate::vault::lock_v1_for_tests(&serde_json::to_vec(&job).unwrap()).unwrap()).unwrap();
        let line = |i: usize, e: &Entry| base64::engine::general_purpose::STANDARD
            .encode(crate::vault::lock_v1_for_tests(&serde_json::to_vec(&serde_json::json!({"i": i, "e": e})).unwrap()).unwrap());
        job.entries[0].status = Status::Placed;
        job.entries[1].status = Status::Placed;
        let journal = format!("{}\nAAAA\n{}\n", line(0, &job.entries[0]), line(1, &job.entries[1]));
        std::fs::write(dir.path().join(LEGACY_JOURNAL), journal).unwrap();

        let back = Job::load(dir.path()).unwrap().unwrap();
        assert_eq!((back.id.as_str(), back.entries[0].status, back.entries[1].status), (job.id.as_str(), Status::Placed, Status::Pending));
        assert!(!dir.path().join(LEGACY).exists() && !dir.path().join(LEGACY_JOURNAL).exists() && Job::path(dir.path()).exists());

        // One step is one row; names never sit in the file in the clear.
        let mut back = back;
        back.entries[1].status = Status::Placed;
        back.journal(dir.path(), 1).unwrap();
        assert_eq!(Job::load(dir.path()).unwrap().unwrap().entries[1].status, Status::Placed);
        let raw = std::fs::read(Job::path(dir.path())).unwrap();
        assert!(!raw.windows(3).any(|w| w == b"a@x"), "emails must be sealed");

        // A changed row is refused, not silently read.
        let c = Job::db(dir.path()).unwrap();
        c.execute("UPDATE entries SET e = x'00' WHERE i = 2", []).unwrap();
        assert!(Job::load(dir.path()).is_err());
    }

    #[test]
    fn a_view_follows_changes_and_opens_only_what_changed() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = tempfile::tempdir().unwrap();
        let plan = |n: usize| Plan { mode: crate::plan::Mode::Copy, items: (0..n).map(|n| PlanItem { item: item(&format!("f{n}"), "image/jpeg"), action: Action::Copy, path: format!("f{n}") }).collect() };
        assert!(Job::view(dir.path()).unwrap().is_none());
        let mut job = Job::new(&plan(20_000), "a@x", "b@x");
        job.save(dir.path()).unwrap();
        let same = |job: &Job| assert_eq!(serde_json::to_value(&*Job::view(dir.path()).unwrap().unwrap()).unwrap(), serde_json::to_value(job).unwrap());
        let t = std::time::Instant::now();
        drop(Job::view(dir.path()).unwrap());
        let first = t.elapsed();
        job.entries[7].status = Status::Placed;
        job.journal(dir.path(), 7).unwrap();
        let t = std::time::Instant::now();
        let held = Job::view(dir.path()).unwrap().unwrap();
        let next = t.elapsed();
        assert_eq!(held.entries[7].status, Status::Placed);
        eprintln!("20k items: first view {first:?}, next {next:?}");
        assert!(next < first / 2, "the next view opened everything again: {first:?}, then {next:?}");
        same(&job); // also while an earlier view is still in use
        job.dest_root = Some("root".into());
        job.save(dir.path()).unwrap();
        same(&job);
        let job = Job::new(&plan(3), "a@x", "c@x");
        job.save(dir.path()).unwrap();
        same(&job);
        Job::db(dir.path()).unwrap().execute("UPDATE entries SET e = x'00' WHERE i = 2", []).unwrap();
        assert!(Job::view(dir.path()).is_err(), "a changed row is refused");
    }

    #[test]
    fn a_big_job_saves_loads_and_steps_within_budget() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = tempfile::tempdir().unwrap();
        let items: Vec<PlanItem> = (0..200_000).map(|n| {
            let id = format!("file{n:06}");
            PlanItem { item: item(&id, "image/jpeg"), action: Action::Copy, path: format!("Photos/2024/{id}.jpg") }
        }).collect();
        let mut job = Job::new(&Plan { mode: crate::plan::Mode::Copy, items }, "a@x", "b@x");
        let t = std::time::Instant::now();
        job.save(dir.path()).unwrap();
        let saved = t.elapsed();
        let t = std::time::Instant::now();
        for i in 0..200 {
            job.entries[i].status = Status::Placed;
            job.journal(dir.path(), i).unwrap();
        }
        let step = t.elapsed() / 200;
        let t = std::time::Instant::now();
        let back = Job::load(dir.path()).unwrap().unwrap();
        let loaded = t.elapsed();
        assert_eq!((back.entries.len(), back.progress().done), (200_000, 200));
        eprintln!("200k items: save {saved:?}, one step {step:?}, load {loaded:?}");
        // Debug build, one CPU (release: about 1.4 s save, 0.5 ms a step, 0.5 s load). Generous
        // bounds that still catch a whole-file write per step.
        assert!(step < std::time::Duration::from_millis(100), "one step took {step:?}");
        assert!(saved < std::time::Duration::from_secs(60) && loaded < std::time::Duration::from_secs(60));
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
    fn the_daily_limit_pause_is_typed_so_callers_can_resume_on_time() {
        let err: anyhow::Error = DailyLimit { dest: "b@example.com".into(), until: 1_798_761_600 }.into();
        assert_eq!(err.downcast_ref::<DailyLimit>().map(|d| d.until), Some(1_798_761_600));
        let text = err.to_string();
        assert!(text.contains("Resume after 2027-01-01 00:00 UTC"), "{text}");
        assert_eq!(crate::errors::code(&text), Some("E-212"));
    }

    #[test]
    fn copies_wait_at_googles_daily_limit_and_say_when_they_can_go_on() {
        let gb = 1_000_000_000;
        let now = unix_now();
        let copy = |bytes: u64, copied_at: Option<u64>| {
            let mut i = item("x", "image/jpeg");
            i.bytes = bytes;
            Entry { item: i, path: "x".into(), action: Action::Copy, status: if copied_at.is_some() { Status::Placed } else { Status::Pending },
                dest_id: copied_at.map(|_| "b".into()), permission_id: None, note: None, tries: 0, copied_at, revoked: false, replaced: vec![], access: vec![] }
        };
        // 700 GB landed 2 hours ago and 30 GB yesterday (already out of the 24 hours).
        let entries = vec![copy(700 * gb, Some(now - 7200)), copy(30 * gb, Some(now - DAY_SECS - 60)), copy(40 * gb, None), copy(20 * gb, None)];
        let mut b = CopyBudget::new(&entries, now);
        assert_eq!(b.used, 700 * gb);
        let first = b.claim(&entries[3]).expect("20 GB fits under 750");
        assert_eq!(b.claim(&entries[2]), None, "40 GB more would cross 750 GB");
        let mut done = entries[3].clone();
        done.dest_id = Some("b2".into());
        b.settle(&mut done, first);
        assert!(done.copied_at.is_some() && b.in_flight == 0 && b.used == 720 * gb);
        // The 40 GB copy can start when the 700 GB batch ages out of the 24 hours.
        assert_eq!(b.blocked_until(&entries, |e| e.item.bytes == 40 * gb), Some(now - 7200 + DAY_SECS));
        // A failed copy releases its reservation and counts nothing.
        let mut fresh = CopyBudget::new(&[], now);
        let r = fresh.claim(&entries[2]).unwrap();
        fresh.settle(&mut entries[2].clone(), r);
        assert_eq!((fresh.used, fresh.in_flight), (0, 0));
        // Transfers and finished copies never touch the budget.
        assert_eq!(b.claim(&entries[0]), Some(0));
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
            copied_at: None,
            revoked: false,
            replaced: vec![],
            access: vec![],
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
            dest_id: Some("bd".into()), permission_id: None, note: None, tries: 1, copied_at: None, revoked: false, replaced: vec![], access: vec![] };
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
