//! Limits on what one agent turn can do, and what the person sees before approving (gap SE-6).
//!
//! * A move the agent asks for shows how much is left, and what changed since the last plan
//!   the person started (items and bytes added or removed), so a swapped plan stands out.
//! * Over 10 GB or 10,000 items left, Approve needs a second, explicit confirmation.
//! * Each message the person sends gives the agent a tool budget: 40 calls, of which at most
//!   8 may change something (scan, plan, spec, request, form, preset, verify). A loop or a
//!   prompt injection stops there and the agent has to report back.

use crate::job::{Job, Status};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Above either of these, a move needs a second confirmation.
pub const LARGE_BYTES: u64 = 10_000_000_000;
pub const LARGE_ITEMS: u64 = 10_000;

/// Per message from the person.
pub const TURN_CALLS: u32 = 40;
pub const TURN_WRITES: u32 = 8;
/// Without a new message (a gateway started outside the app), the budget refills after this.
const TURN_WINDOW: Duration = Duration::from_secs(15 * 60);

pub(crate) const STARTED: &str = "last-started-plan.sdv";
pub(crate) const STARTED_PURPOSE: &str = "last-started";

/// Tools that change something on this device or start work.
const WRITES: &[&str] = &["ask_person", "scan_source", "draft_copy_plan", "draft_spec", "plan_from_spec", "request_move", "pause_move", "verify", "draft_policy_preset", "cancel_job"];

struct Budget {
    since: Instant,
    calls: u32,
    writes: u32,
}

static BUDGET: Mutex<Option<Budget>> = Mutex::new(None);

/// The person sent a message: the agent gets a fresh budget.
pub fn new_turn() {
    *BUDGET.lock().unwrap_or_else(|p| p.into_inner()) = Some(Budget { since: Instant::now(), calls: 0, writes: 0 });
}

/// Count one tool call, or refuse it when this turn's budget is spent. A write counts against
/// the smaller budget only once it succeeds (`wrote`): a refused write changed nothing.
pub fn take(tool: &str) -> Result<()> {
    let mut slot = BUDGET.lock().unwrap_or_else(|p| p.into_inner());
    let b = slot.get_or_insert_with(|| Budget { since: Instant::now(), calls: 0, writes: 0 });
    if b.since.elapsed() > TURN_WINDOW {
        *b = Budget { since: Instant::now(), calls: 0, writes: 0 };
    }
    let write = WRITES.contains(&tool);
    if b.calls >= TURN_CALLS || (write && b.writes >= TURN_WRITES) {
        bail!(
            "Tool budget for this message is used up ({} calls, {} that change something). Stop here, tell the person what you found and what you would do next, and wait for their reply.",
            TURN_CALLS,
            TURN_WRITES
        );
    }
    b.calls += 1;
    Ok(())
}

/// A tool call succeeded; if it was a write, it uses up one of this turn's writes.
pub fn wrote(tool: &str) {
    if WRITES.contains(&tool) {
        if let Some(b) = BUDGET.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            b.writes += 1;
        }
    }
}

/// What a plan still has to do.
pub fn left(job: &Job) -> (u64, u64) {
    job.entries
        .iter()
        .filter(|e| matches!(e.status, Status::Pending | Status::Waiting | Status::Failed))
        .fold((0, 0), |(n, b), e| (n + 1, b + e.item.bytes))
}

pub fn is_large(items: u64, bytes: u64) -> bool {
    items > LARGE_ITEMS || bytes > LARGE_BYTES
}

/// What changed against the last plan the person started.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanChanges {
    /// Fingerprint of that earlier plan.
    pub previous: String,
    pub added: u64,
    pub added_bytes: u64,
    pub removed: u64,
    pub removed_bytes: u64,
}

/// Only keyed hashes of item ids and sizes: no names, no ids.
#[derive(Serialize, Deserialize)]
struct Started {
    fingerprint: String,
    items: Vec<(String, u64)>,
}

fn key(job: &Job, id: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"swytchdrive started item v1\0");
    h.update(job.source_email.as_bytes());
    h.update(b"\0");
    h.update(id.as_bytes());
    h.finalize()[..8].iter().map(|b| format!("{b:02x}")).collect()
}

fn items(job: &Job) -> Vec<(String, u64)> {
    let mut v: Vec<(String, u64)> = job.entries.iter().filter(|e| e.status != Status::Skipped).map(|e| (key(job, &e.item.id), e.item.bytes)).collect();
    v.sort();
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

/// Called when the person starts a plan, so the next request can be compared with it.
pub fn remember_started(dir: &Path, job: &Job) -> Result<()> {
    let s = Started { fingerprint: crate::approve::fingerprint(job), items: items(job) };
    crate::files::save_sealed(&dir.join(STARTED), STARTED_PURPOSE, &s)
}

/// None when no plan was started before, or this is the same plan again (a resume).
pub fn changes_since_started(dir: &Path, job: &Job) -> Option<PlanChanges> {
    let s: Started = crate::files::load_sealed(&dir.join(STARTED), STARTED_PURPOSE).ok()??;
    let fp = crate::approve::fingerprint(job);
    if s.fingerprint == fp {
        return None;
    }
    let now = items(job);
    let mut c = PlanChanges { previous: s.fingerprint.clone(), ..Default::default() };
    let had = |k: &String| s.items.binary_search_by(|(x, _)| x.cmp(k)).is_ok();
    for (k, b) in &now {
        if !had(k) {
            c.added += 1;
            c.added_bytes += b;
        }
    }
    for (k, b) in &s.items {
        if now.binary_search_by(|(x, _)| x.cmp(k)).is_err() {
            c.removed += 1;
            c.removed_bytes += b;
        }
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_has_a_call_budget_and_a_smaller_write_budget() {
        new_turn();
        take("draft_spec").unwrap();
        for _ in 0..TURN_WRITES {
            take("draft_copy_plan").unwrap();
            wrote("draft_copy_plan");
        }
        assert!(take("request_move").is_err(), "writes stop first");
        take("status").unwrap();
        for _ in 0..(TURN_CALLS - TURN_WRITES - 2) {
            take("list_folder").unwrap();
        }
        let err = take("status").unwrap_err().to_string();
        assert!(err.contains("tell the person"), "{err}");
        new_turn();
        take("request_move").unwrap();
    }

    fn job(ids: &[(&str, u64)]) -> Job {
        use crate::plan::{Action, Mode, Plan, PlanItem};
        let items = ids
            .iter()
            .map(|(id, bytes)| PlanItem {
                item: crate::drive::Item { id: (*id).into(), name: format!("secret-{id}.pdf"), mime: "application/pdf".into(), parents: vec![], bytes: *bytes, md5: None, owned_by_me: true, can_copy: true, modified: None, permission_ids: None, ..Default::default() },
                action: Action::Copy,
                path: (*id).into(),
            })
            .collect();
        Job::new(&Plan { mode: Mode::Copy, items }, "a@x", "b@x")
    }

    #[test]
    fn a_request_shows_what_changed_since_the_last_started_plan() {
        let _key = crate::vault::test_key();
        let d = tempfile::tempdir().unwrap();
        let first = job(&[("a", 10), ("b", 20)]);
        assert!(changes_since_started(d.path(), &first).is_none(), "nothing started yet");
        remember_started(d.path(), &first).unwrap();
        assert!(changes_since_started(d.path(), &first).is_none(), "a resume is not a change");
        let saved = serde_json::to_string(&crate::files::load_sealed::<Started>(&d.path().join(STARTED), STARTED_PURPOSE).unwrap()).unwrap();
        assert!(!saved.contains("secret") && !saved.contains("\"a\""), "no names or ids on disk: {saved}");
        let next = job(&[("b", 20), ("c", 5_000), ("d", 1)]);
        let c = changes_since_started(d.path(), &next).unwrap();
        assert_eq!((c.added, c.added_bytes, c.removed, c.removed_bytes), (2, 5_001, 1, 10));
        assert_eq!(c.previous, crate::approve::fingerprint(&first));
        assert_eq!(left(&next), (3, 5_021));
    }

    #[test]
    fn large_means_over_ten_gigabytes_or_ten_thousand_items() {
        assert!(!is_large(LARGE_ITEMS, LARGE_BYTES));
        assert!(is_large(LARGE_ITEMS + 1, 0));
        assert!(is_large(1, LARGE_BYTES + 1));
    }
}
