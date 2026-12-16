//! Running an approved plan: resumable, one state file, never overwrites, verify by re-reading.

use crate::{plan::Plan, store::Store};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    pub bytes: u64,
    pub sha256: String,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub plan_hash: String,
    /// Keyed by destination key.
    pub done: BTreeMap<String, Done>,
    pub failed: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub total: usize,
    pub done: usize,
    pub failed: usize,
    pub bytes_done: u64,
}

pub fn state_path(plan: &Path) -> PathBuf {
    let mut s = plan.as_os_str().to_owned();
    s.push(".state.json");
    PathBuf::from(s)
}

/// Write to a temp file in the same folder, flush, then rename over the target.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
    f.write_all(data)?;
    f.sync_all()?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

impl State {
    pub fn load_or_new(path: &Path, plan_hash: &str) -> Result<State> {
        match std::fs::read(path) {
            Ok(b) => {
                let s: State = serde_json::from_slice(&b)?;
                ensure!(s.plan_hash == plan_hash, "{} belongs to a different plan; move it away to start over", path.display());
                Ok(s)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State { plan_hash: plan_hash.into(), ..Default::default() }),
            Err(e) => Err(e.into()),
        }
    }

    fn progress(&self, plan: &Plan) -> Progress {
        Progress {
            total: plan.items.len(),
            done: self.done.len(),
            failed: self.failed.len(),
            bytes_done: self.done.values().map(|d| d.bytes).sum(),
        }
    }
}

/// Copy every planned object that isn't done yet. `approved` must equal the plan's hash: a person
/// approves one exact plan, and any edit to it needs a new approval.
pub fn copy(plan: &Plan, approved: &str, src: &Store, dst: &Store, state_file: &Path, stop: &AtomicBool, mut on_progress: impl FnMut(&Progress, &str)) -> Result<Progress> {
    let hash = plan.hash();
    ensure!(approved == hash, "approval does not match this plan; check the plan and approve the hash `objects plan` printed");
    ensure!(src.name == plan.source.name && dst.name == plan.dest.name, "stores do not match the plan's endpoints");
    let mut st = State::load_or_new(state_file, &hash)?;
    for item in &plan.items {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        if st.done.contains_key(&item.dst) {
            continue;
        }
        let result = match src.copy_to(dst, &item.src, &item.dst, item.bytes) {
            Ok(c) => Ok(c),
            // An earlier run may have finished this write and stopped before saving state.
            // Accept the object only if its bytes match the source exactly; never overwrite.
            Err(e) if dst.exists(&item.dst).unwrap_or(false) => match (src.digest(&item.src), dst.digest(&item.dst)) {
                (Ok(a), Ok(b)) if a == b && a.bytes == item.bytes => Ok(a),
                _ => Err(e.context("destination already holds a different object; left untouched")),
            },
            Err(e) => Err(e),
        };
        match result {
            Ok(c) => {
                st.failed.remove(&item.dst);
                st.done.insert(item.dst.clone(), Done { bytes: c.bytes, sha256: c.sha256, verified: false });
            }
            Err(e) => {
                st.failed.insert(item.dst.clone(), format!("{e:#}"));
            }
        }
        write_atomic(state_file, &serde_json::to_vec_pretty(&st)?)?;
        on_progress(&st.progress(plan), &item.dst);
    }
    Ok(st.progress(plan))
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Verify {
    pub ok: usize,
    pub missing: Vec<String>,
    pub mismatched: Vec<String>,
}

/// Re-read every copied object from the destination and compare its SHA-256 with what was read
/// from the source during the copy.
pub fn verify(plan: &Plan, dst: &Store, state_file: &Path) -> Result<Verify> {
    let mut st = State::load_or_new(state_file, &plan.hash())?;
    let mut v = Verify::default();
    for item in &plan.items {
        let Some(want) = st.done.get(&item.dst).cloned() else {
            v.missing.push(item.dst.clone());
            continue;
        };
        match dst.digest(&item.dst) {
            Ok(got) if got.sha256 == want.sha256 && got.bytes == item.bytes => {
                v.ok += 1;
                st.done.get_mut(&item.dst).expect("present").verified = true;
            }
            _ => v.mismatched.push(item.dst.clone()),
        }
    }
    write_atomic(state_file, &serde_json::to_vec_pretty(&st)?)?;
    Ok(v)
}
