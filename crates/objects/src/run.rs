//! Running an approved plan: batches checked by policy first, several objects in flight, progress
//! recorded per object in the plan file, never overwrites, verify by re-reading.

use crate::{
    keys::Scope,
    plan::{Item, Plan},
    store::{Copied, Route, Store},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub total: u64,
    pub done: u64,
    pub failed: u64,
    pub bytes_done: u64,
}

/// At most this many objects or bytes go out under one policy check.
pub const BATCH_OBJECTS: usize = 100;
pub const BATCH_BYTES: u64 = 1 << 30;

/// Objects copied at the same time unless the caller says otherwise.
pub const DEFAULT_PARALLEL: usize = 8;
pub const MAX_PARALLEL: usize = 64;

/// How many pending rows to read from the plan file at a time.
const READ_AHEAD: usize = 1_000;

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

/// How a run behaves; none of it changes what is copied.
pub struct Options<'a> {
    /// Objects in flight at once, 1 to [`MAX_PARALLEL`].
    pub parallel: usize,
    /// Set to stop after the objects in flight.
    pub stop: &'a AtomicBool,
}

/// Split items into batches of at most [`BATCH_OBJECTS`] objects and [`BATCH_BYTES`] bytes (one
/// object bigger than that goes alone).
pub fn batches(items: Vec<Item>) -> Vec<Vec<Item>> {
    let mut out: Vec<Vec<Item>> = Vec::new();
    let mut bytes = 0u64;
    for i in items {
        if out.last().is_none_or(|b| starts_new(b.len(), bytes, i.bytes)) {
            out.push(Vec::new());
            bytes = 0;
        }
        bytes += i.bytes;
        out.last_mut().expect("pushed").push(i);
    }
    out
}

/// True when an object of `next` bytes must open a new batch after `len` objects and `bytes`.
fn starts_new(len: usize, bytes: u64, next: u64) -> bool {
    len >= BATCH_OBJECTS || (len > 0 && bytes + next > BATCH_BYTES)
}

/// Pending items in plan order, a page at a time, cut into batches. Holds at most one page plus
/// one batch in memory.
struct Batcher<'p> {
    plan: &'p Plan,
    after: i64,
    buf: std::collections::VecDeque<Item>,
    exhausted: bool,
}

impl Batcher<'_> {
    fn next(&mut self) -> Result<Option<Vec<Item>>> {
        let mut batch = Vec::new();
        let mut bytes = 0u64;
        loop {
            if self.buf.is_empty() && !self.exhausted {
                let page = self.plan.pending(self.after, READ_AHEAD)?;
                self.exhausted = page.len() < READ_AHEAD;
                if let Some(last) = page.last() {
                    self.after = last.seq;
                }
                self.buf.extend(page);
            }
            let Some(next) = self.buf.front() else { break };
            if starts_new(batch.len(), bytes, next.bytes) {
                break;
            }
            let next = self.buf.pop_front().expect("front");
            bytes += next.bytes;
            batch.push(next);
        }
        Ok((!batch.is_empty()).then_some(batch))
    }
}

/// What a copy will move, and where, shown before a person approves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traffic {
    pub route: Route,
    /// Bytes this machine reads from the source.
    pub source_reads: u64,
    /// Bytes this machine writes to the destination.
    pub dest_writes: u64,
    /// Bytes verify reads back from the destination (server-side copies compare checksums
    /// instead; zero unless the service kept none).
    pub verify_reads: u64,
}

/// The route the copy takes and the bytes it moves for this plan.
pub fn traffic(plan: &Plan, src: &Store, dst: &Store) -> Result<Traffic> {
    let bytes = plan.summary()?.bytes;
    Ok(match src.route(dst) {
        Route::ServerSide => Traffic { route: Route::ServerSide, source_reads: 0, dest_writes: 0, verify_reads: 0 },
        Route::Streamed => Traffic { route: Route::Streamed, source_reads: bytes, dest_writes: bytes, verify_reads: bytes },
    })
}

/// List both sides straight into a new plan file and finish it. A failure leaves an unfinished
/// file that can't be copied from.
pub fn plan(path: &std::path::Path, source: &crate::Endpoint, dest: &crate::Endpoint, src_prefix: &str, dst_prefix: &str, src: &Store, dst: &Store) -> Result<Plan> {
    plan_scoped(path, source, dest, src_prefix, dst_prefix, Default::default(), src, dst)
}

/// The same for some folders only. Lists just those folders at the source.
#[allow(clippy::too_many_arguments)]
pub fn plan_scoped(path: &std::path::Path, source: &crate::Endpoint, dest: &crate::Endpoint, src_prefix: &str, dst_prefix: &str, scope: Scope, src: &Store, dst: &Store) -> Result<Plan> {
    ensure!(src.name == source.name && dst.name == dest.name, "stores do not match the endpoints");
    let folders = if scope.include.is_empty() { vec![src_prefix.to_string()] } else { scope.include.clone() };
    let mut p = Plan::create_scoped(path, source.clone(), dest.clone(), src_prefix, dst_prefix, scope)?;
    for f in &folders {
        src.list_pages(f, |page| p.add_source(page))?;
    }
    dst.list_pages(dst_prefix, |page| p.add_dest(page))?;
    p.finish()?;
    Ok(p)
}

/// Copy every planned object that isn't done yet. `approved` must equal the plan's hash: a person
/// approves one exact plan, and any edit to it needs a new approval. `gate` is asked before every
/// batch; a refusal stops the run before any byte of that batch moves.
pub fn copy(plan: &Plan, approved: &str, src: &Store, dst: &Store, gate: &mut dyn Gate, opts: &Options, mut on_progress: impl FnMut(&Progress, &str)) -> Result<Progress> {
    let hash = plan.hash()?;
    ensure!(approved == hash, "approval does not match this plan; check the plan and approve the hash `objects plan` printed");
    ensure!(src.name == plan.source().name && dst.name == plan.dest().name, "stores do not match the plan's endpoints");
    ensure!((1..=MAX_PARALLEL).contains(&opts.parallel), "parallel must be 1 to {MAX_PARALLEL}");
    let total = plan.summary()?.items;
    let (done, failed, bytes_done) = plan.counts()?;
    let mut pr = Progress { total, done, failed, bytes_done };
    let mut batcher = Batcher { plan, after: 0, buf: Default::default(), exhausted: false };
    let mut n = 0u64;
    while let Some(batch) = batcher.next()? {
        if opts.stop.load(Ordering::SeqCst) {
            break;
        }
        n += 1;
        let intent = Intent {
            job_id: hash.clone(),
            batch: n,
            source: plan.source().name.clone(),
            source_kind: plan.source().kind().into(),
            source_bucket: plan.source().bucket().into(),
            dest: plan.dest().approval(),
            dest_kind: plan.dest().kind().into(),
            dest_bucket: plan.dest().bucket().into(),
            dest_prefix: plan.dst_prefix().into(),
            objects: batch.len() as u64,
            bytes: batch.iter().map(|i| i.bytes).sum(),
        };
        gate.allow(&intent).with_context(|| format!("batch {} ({} objects) was not allowed; nothing in it was copied", intent.batch, intent.objects))?;
        run_batch(&batch, src, dst, opts, |item, result| {
            let was_failed = plan.is_failed(item.seq)?;
            match result {
                Ok(c) => {
                    plan.mark_done(item.seq, &c.checksum)?;
                    pr.done += 1;
                    pr.bytes_done += c.bytes;
                    if was_failed {
                        pr.failed -= 1;
                    }
                }
                Err(e) => {
                    plan.mark_failed(item.seq, &format!("{e:#}"))?;
                    if !was_failed {
                        pr.failed += 1;
                    }
                }
            }
            on_progress(&pr, &item.dst);
            Ok(())
        })?;
    }
    Ok(pr)
}

/// Copy one batch with up to `opts.parallel` objects in flight. Workers only move bytes; every
/// result comes back to this thread, which alone writes the plan file.
fn run_batch(batch: &[Item], src: &Store, dst: &Store, opts: &Options, mut record: impl FnMut(&Item, Result<Copied>) -> Result<()>) -> Result<()> {
    let next = AtomicUsize::new(0);
    // No buffer: a worker hands its result over before it takes the next object, so workers never
    // run ahead of the plan file and a pause stops within the objects in flight.
    let (tx, rx) = std::sync::mpsc::sync_channel::<(usize, Result<Copied>)>(0);
    std::thread::scope(|s| {
        for _ in 0..opts.parallel.min(batch.len()) {
            let tx = tx.clone();
            let next = &next;
            s.spawn(move || loop {
                if opts.stop.load(Ordering::SeqCst) {
                    break;
                }
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = batch.get(i) else { break };
                if tx.send((i, copy_one(item, src, dst))).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        // Keep draining even after a recording error, so no worker blocks; report the first error.
        let mut first_err = None;
        for (i, result) in rx {
            if first_err.is_none() {
                if let Err(e) = record(&batch[i], result) {
                    opts.stop.store(true, Ordering::SeqCst);
                    first_err = Some(e);
                }
            }
        }
        first_err.map_or(Ok(()), Err)
    })
}

fn copy_one(item: &Item, src: &Store, dst: &Store) -> Result<Copied> {
    let first = match src.route(dst) {
        Route::ServerSide => src.copy_inside(&item.src, &item.dst, item.bytes),
        Route::Streamed => src.copy_to(dst, &item.src, &item.dst, item.bytes),
    };
    match first {
        Ok(c) => Ok(c),
        // An earlier run may have finished this write and stopped before recording it.
        // Accept the object only if its bytes match the source exactly; never overwrite.
        Err(e) if dst.exists(&item.dst).unwrap_or(false) => match (src.digest(&item.src), dst.digest(&item.dst)) {
            (Ok(a), Ok(b)) if a == b && a.bytes == item.bytes => Ok(a),
            _ => Err(e.context("destination already holds a different object; left untouched")),
        },
        Err(e) => Err(e),
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Verify {
    pub ok: u64,
    pub missing: u64,
    /// The first mismatched destination keys (at most 1,000 are listed; `mismatched_total` counts all).
    pub mismatched: Vec<String>,
    pub mismatched_total: u64,
}

/// Check every copied object at the destination against what was recorded during the copy: re-read
/// and compare SHA-256 for a streamed copy, compare the service's checksum for a server-side one.
pub fn verify(plan: &Plan, dst: &Store) -> Result<Verify> {
    verify_with(plan, dst, &AtomicBool::new(false), |_| {})
}

/// The same, reporting how many were checked, and stopping early when asked to.
pub fn verify_with(plan: &Plan, dst: &Store, stop: &AtomicBool, mut on_progress: impl FnMut(u64)) -> Result<Verify> {
    plan.hash()?;
    let mut v = Verify::default();
    let mut after = 0;
    loop {
        let page = plan.copied(after, READ_AHEAD)?;
        let Some(last) = page.last() else { break };
        after = last.0.seq;
        for (item, want) in &page {
            if stop.load(Ordering::SeqCst) {
                return Ok(v);
            }
            let ok = dst.matches(&item.dst, item.bytes, want).unwrap_or(false);
            plan.mark_verified(item.seq, ok)?;
            if ok {
                v.ok += 1;
            } else {
                v.mismatched_total += 1;
                if v.mismatched.len() < 1_000 {
                    v.mismatched.push(item.dst.clone());
                }
            }
            on_progress(v.ok + v.mismatched_total);
        }
    }
    v.missing = plan.summary()?.items - plan.counts()?.0;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(n: u64) -> Item {
        Item { seq: n as i64, src: format!("s{n}"), dst: format!("d{n}"), bytes: n }
    }

    #[test]
    fn batches_respect_object_and_byte_caps() {
        let many: Vec<Item> = (0..250).map(|_| it(1)).collect();
        assert_eq!(batches(many).iter().map(Vec::len).collect::<Vec<_>>(), [100, 100, 50]);
        let big = vec![it(BATCH_BYTES - 10), it(20), it(BATCH_BYTES * 3), it(5), it(6)];
        assert_eq!(batches(big).iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1, 2], "an oversized object goes alone, then batching resumes");
        assert!(batches(vec![]).is_empty());
    }
}
