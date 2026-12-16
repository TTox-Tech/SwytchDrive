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

/// At most this many objects or bytes go out under one policy check.
pub const BATCH_OBJECTS: usize = 100;
pub const BATCH_BYTES: u64 = 1 << 30;

/// What is about to be copied, described without object names. Sent to the policy check before
/// any byte of the batch moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intent {
    /// The plan hash.
    pub job_id: String,
    /// 1-based, per run.
    pub batch: u64,
    pub source: String,
    pub source_kind: String,
    pub source_bucket: String,
    pub dest: String,
    pub dest_kind: String,
    pub dest_bucket: String,
    pub dest_prefix: String,
    pub objects: u64,
    pub bytes: u64,
}

/// Says yes or no to each batch. A `no` (an error) stops the whole run before that batch.
pub trait Gate {
    fn allow(&mut self, intent: &Intent) -> Result<()>;
}

/// Split the remaining items into batches of at most [`BATCH_OBJECTS`] objects and [`BATCH_BYTES`]
/// bytes (one object bigger than that goes alone).
pub fn batches<'a>(items: &[&'a crate::plan::Item]) -> Vec<Vec<&'a crate::plan::Item>> {
    let mut out: Vec<Vec<&crate::plan::Item>> = Vec::new();
    let mut bytes = 0u64;
    for &i in items {
        let full = out.last().is_none_or(|b| b.len() >= BATCH_OBJECTS || (!b.is_empty() && bytes + i.bytes > BATCH_BYTES));
        if full {
            out.push(Vec::new());
            bytes = 0;
        }
        out.last_mut().expect("pushed").push(i);
        bytes += i.bytes;
    }
    out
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
/// approves one exact plan, and any edit to it needs a new approval. `gate` is asked before every
/// batch; a refusal stops the run before any byte of that batch moves.
// Each argument is a separate safety input; bundling them would hide which one a caller passed.
#[allow(clippy::too_many_arguments)]
pub fn copy(
    plan: &Plan,
    approved: &str,
    src: &Store,
    dst: &Store,
    state_file: &Path,
    gate: &mut dyn Gate,
    stop: &AtomicBool,
    mut on_progress: impl FnMut(&Progress, &str),
) -> Result<Progress> {
    let hash = plan.hash();
    ensure!(approved == hash, "approval does not match this plan; check the plan and approve the hash `objects plan` printed");
    ensure!(src.name == plan.source.name && dst.name == plan.dest.name, "stores do not match the plan's endpoints");
    let mut st = State::load_or_new(state_file, &hash)?;
    let pending: Vec<_> = plan.items.iter().filter(|i| !st.done.contains_key(&i.dst)).collect();
    for (n, batch) in batches(&pending).into_iter().enumerate() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let intent = Intent {
            job_id: hash.clone(),
            batch: n as u64 + 1,
            source: plan.source.name.clone(),
            source_kind: plan.source.kind().into(),
            source_bucket: plan.source.bucket().into(),
            dest: plan.dest.name.clone(),
            dest_kind: plan.dest.kind().into(),
            dest_bucket: plan.dest.bucket().into(),
            dest_prefix: plan.dst_prefix.clone(),
            objects: batch.len() as u64,
            bytes: batch.iter().map(|i| i.bytes).sum(),
        };
        gate.allow(&intent).with_context(|| format!("batch {} ({} objects) was not allowed; nothing in it was copied", intent.batch, intent.objects))?;
        for item in batch {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            copy_one(item, src, dst, &mut st);
            write_atomic(state_file, &serde_json::to_vec_pretty(&st)?)?;
            on_progress(&st.progress(plan), &item.dst);
        }
    }
    Ok(st.progress(plan))
}

fn copy_one(item: &crate::plan::Item, src: &Store, dst: &Store, st: &mut State) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Item;

    fn it(n: u64) -> Item {
        Item { src: format!("s{n}"), dst: format!("d{n}"), bytes: n }
    }

    #[test]
    fn batches_respect_object_and_byte_caps() {
        let many: Vec<Item> = (0..250).map(|_| it(1)).collect();
        let refs: Vec<&Item> = many.iter().collect();
        assert_eq!(batches(&refs).iter().map(Vec::len).collect::<Vec<_>>(), [100, 100, 50]);
        let big = [it(BATCH_BYTES - 10), it(20), it(BATCH_BYTES * 3), it(5), it(6)];
        let refs: Vec<&Item> = big.iter().collect();
        assert_eq!(batches(&refs).iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1, 2], "an oversized object goes alone, then batching resumes");
        assert!(batches(&[]).is_empty());
    }
}
