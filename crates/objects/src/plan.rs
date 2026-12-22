//! A copy plan: exactly which objects go where, kept in one SQLite file. Its hash is what a person
//! approves; the same file then records the progress of the copy.
//!
//! Nothing here holds a whole listing in memory. Listings stream into the file page by page, the
//! diff walks the source in key order with an indexed lookup on the destination, and the hash
//! streams over the rows. Memory stays flat from a hundred objects to a hundred million.

use crate::{
    endpoint::Endpoint,
    keys::{check_prefix, map_key, Scope},
    store::{hex, Obj},
};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// File format version. Version 1 was a JSON plan with a JSON state file next to it.
pub const VERSION: u32 = 2;

const SCHEMA: &str = "
CREATE TABLE meta (k TEXT PRIMARY KEY, v TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE src (key TEXT PRIMARY KEY, bytes INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE dst (key TEXT PRIMARY KEY, bytes INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE items (
    seq INTEGER PRIMARY KEY,
    src TEXT NOT NULL,
    dst TEXT NOT NULL UNIQUE,
    bytes INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'planned' CHECK (state IN ('planned', 'done', 'failed')),
    sha256 TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    error TEXT,
    verified INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX items_state ON items (state, seq);
CREATE TABLE skipped (src TEXT PRIMARY KEY, reason TEXT NOT NULL) WITHOUT ROWID;
";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub seq: i64,
    pub src: String,
    pub dst: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skip {
    pub src: String,
    pub reason: String,
}

/// What a finished plan contains.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub items: u64,
    pub bytes: u64,
    pub skipped: u64,
}

/// The fixed part of a plan: where from, where to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    version: u32,
    source: Endpoint,
    dest: Endpoint,
    src_prefix: String,
    dst_prefix: String,
    /// Left out of the file when it is everything, so older plans keep their hash.
    #[serde(default, skip_serializing_if = "Scope::is_all")]
    scope: Scope,
}

pub struct Plan {
    conn: Connection,
    header: Header,
}

impl Plan {
    /// Start a new plan file. Refuses to touch an existing file.
    pub fn create(path: &Path, source: Endpoint, dest: Endpoint, src_prefix: &str, dst_prefix: &str) -> Result<Plan> {
        Self::create_scoped(path, source, dest, src_prefix, dst_prefix, Scope::default())
    }

    /// The same, for some folders under the source prefix only. The scope names whole source keys.
    pub fn create_scoped(path: &Path, source: Endpoint, dest: Endpoint, src_prefix: &str, dst_prefix: &str, scope: Scope) -> Result<Plan> {
        scope.check()?;
        check_prefix(src_prefix)?;
        check_prefix(dst_prefix)?;
        source.check()?;
        dest.check()?;
        ensure!(source != dest || !overlaps(src_prefix, dst_prefix), "source and destination overlap; pick a destination prefix outside the source prefix");
        ensure!(!path.try_exists()?, "{} already exists; plan into a new file", path.display());
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .with_context(|| format!("creating {}", path.display()))?;
        tune(&conn)?;
        conn.execute_batch(SCHEMA)?;
        let header = Header { version: VERSION, source, dest, src_prefix: src_prefix.into(), dst_prefix: dst_prefix.into(), scope };
        conn.execute("INSERT INTO meta (k, v) VALUES ('header', ?1)", [serde_json::to_string(&header)?])?;
        Ok(Plan { conn, header })
    }

    /// Open a finished plan. A plan whose listing never finished is refused.
    pub fn open(path: &Path) -> Result<Plan> {
        ensure!(path.is_file(), "{} is not a plan file", path.display());
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .with_context(|| format!("opening {}", path.display()))?;
        tune(&conn)?;
        let header: String = conn
            .query_row("SELECT v FROM meta WHERE k = 'header'", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
            .with_context(|| format!("{} is not a SwytchDrive plan (or an old JSON plan: plan again)", path.display()))?;
        let header: Header = serde_json::from_str(&header)?;
        ensure!(header.version == VERSION, "plan version {} is not supported", header.version);
        header.source.check()?;
        header.dest.check()?;
        let p = Plan { conn, header };
        ensure!(p.meta("hash")?.is_some(), "{} was not finished (listing stopped); plan again into a new file", path.display());
        Ok(p)
    }

    pub fn source(&self) -> &Endpoint {
        &self.header.source
    }
    pub fn dest(&self) -> &Endpoint {
        &self.header.dest
    }
    pub fn src_prefix(&self) -> &str {
        &self.header.src_prefix
    }
    pub fn dst_prefix(&self) -> &str {
        &self.header.dst_prefix
    }

    /// Record one page of the source listing.
    pub fn add_source(&mut self, page: &[Obj]) -> Result<()> {
        let taken: Vec<Obj> = page.iter().filter(|o| self.header.scope.takes(&o.key)).cloned().collect();
        self.add("src", &taken)
    }

    /// Record one page of what already exists under the destination prefix.
    pub fn add_dest(&mut self, page: &[Obj]) -> Result<()> {
        self.add("dst", page)
    }

    fn add(&mut self, table: &str, page: &[Obj]) -> Result<()> {
        ensure!(self.meta("hash")?.is_none(), "this plan is finished; listings can't change");
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare_cached(&format!("INSERT OR REPLACE INTO {table} (key, bytes) VALUES (?1, ?2)"))?;
            for o in page {
                st.execute(params![o.key, o.bytes as i64])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Compare the two listings and fix the plan. Walks the source in key order; every destination
    /// lookup is an index probe. Nothing already at the destination is ever planned over.
    pub fn finish(&mut self) -> Result<Summary> {
        ensure!(self.meta("hash")?.is_none(), "this plan is already finished");
        let (sp, dp) = (self.header.src_prefix.clone(), self.header.dst_prefix.clone());
        let tx = self.conn.transaction()?;
        {
            let mut walk = tx.prepare("SELECT key, bytes FROM src ORDER BY key")?;
            let mut there = tx.prepare("SELECT bytes FROM dst WHERE key = ?1")?;
            let mut item = tx.prepare("INSERT INTO items (src, dst, bytes) VALUES (?1, ?2, ?3)")?;
            let mut skip = tx.prepare("INSERT INTO skipped (src, reason) VALUES (?1, ?2)")?;
            let mut rows = walk.query([])?;
            while let Some(r) = rows.next()? {
                let (key, bytes): (String, i64) = (r.get(0)?, r.get(1)?);
                let reason = match map_key(&key, &sp, &dp) {
                    Err(e) => Some(e.to_string()),
                    Ok(d) => match there.query_row([&d], |r| r.get::<_, i64>(0)).optional()? {
                        Some(b) if b == bytes => Some(format!("{d} is already in the destination with the same size; not copied again")),
                        Some(b) => Some(format!("{d} already exists in the destination with {b} bytes (source has {bytes}); left untouched")),
                        None => {
                            item.execute(params![key, d, bytes])?;
                            None
                        }
                    },
                };
                if let Some(reason) = reason {
                    skip.execute(params![key, reason])?;
                }
            }
        }
        // The listings were only needed to plan.
        tx.execute_batch("DELETE FROM src; DELETE FROM dst;")?;
        tx.commit()?;
        let hash = self.compute_hash()?;
        self.conn.execute("INSERT INTO meta (k, v) VALUES ('hash', ?1)", [&hash])?;
        self.summary()
    }

    /// SHA-256 over the header and every row, streamed. Re-checks every row on the way, so a
    /// hand-edited file either fails here or changes the hash (and so needs a new approval).
    pub fn hash(&self) -> Result<String> {
        let stored = self.meta("hash")?.context("plan is not finished")?;
        let now = self.compute_hash()?;
        ensure!(stored == now, "plan file was changed after planning; plan again");
        Ok(now)
    }

    fn compute_hash(&self) -> Result<String> {
        let mut h = Sha256::new();
        h.update(b"swytchdrive-objects-plan v2\n");
        h.update(serde_json::to_vec(&self.header)?);
        h.update(b"\nitems\n");
        let mut st = self.conn.prepare("SELECT seq, src, dst, bytes FROM items ORDER BY seq")?;
        let mut rows = st.query([])?;
        let mut last_src: Option<String> = None;
        while let Some(r) = rows.next()? {
            let (seq, src, dst, bytes): (i64, String, String, i64) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
            ensure!(bytes >= 0, "plan item {src} has a negative size");
            ensure!(map_key(&src, &self.header.src_prefix, &self.header.dst_prefix)? == dst, "plan item {src} does not follow the plan's prefixes");
            ensure!(self.header.scope.takes(&src), "plan item {src} is outside the plan's folders");
            ensure!(last_src.as_deref().is_none_or(|l| l < src.as_str()), "plan items are out of order at {src}");
            h.update(serde_json::to_vec(&(seq, &src, &dst, bytes))?);
            h.update(b"\n");
            last_src = Some(src);
        }
        h.update(b"skipped\n");
        let mut st = self.conn.prepare("SELECT src, reason FROM skipped ORDER BY src")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let (src, reason): (String, String) = (r.get(0)?, r.get(1)?);
            h.update(serde_json::to_vec(&(src, reason))?);
            h.update(b"\n");
        }
        Ok(hex(&h.finalize()))
    }

    pub fn summary(&self) -> Result<Summary> {
        let (items, bytes): (i64, i64) = self.conn.query_row("SELECT COUNT(*), COALESCE(SUM(bytes), 0) FROM items", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let skipped: i64 = self.conn.query_row("SELECT COUNT(*) FROM skipped", [], |r| r.get(0))?;
        Ok(Summary { items: items as u64, bytes: bytes as u64, skipped: skipped as u64 })
    }

    /// The first `limit` skipped objects, in key order.
    pub fn skipped(&self, limit: usize) -> Result<Vec<Skip>> {
        let mut st = self.conn.prepare("SELECT src, reason FROM skipped ORDER BY src LIMIT ?1")?;
        let rows = st.query_map([limit as i64], |r| Ok(Skip { src: r.get(0)?, reason: r.get(1)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The first `limit` failed objects with their last error.
    pub fn failures(&self, limit: usize) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare("SELECT dst, COALESCE(error, '') FROM items WHERE state = 'failed' ORDER BY seq LIMIT ?1")?;
        let rows = st.query_map([limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Up to `limit` items after `after` (by plan order) that are not done yet.
    pub fn pending(&self, after: i64, limit: usize) -> Result<Vec<Item>> {
        let mut st = self.conn.prepare_cached("SELECT seq, src, dst, bytes FROM items WHERE state != 'done' AND seq > ?1 ORDER BY seq LIMIT ?2")?;
        let rows = st.query_map(params![after, limit as i64], |r| Ok(Item { seq: r.get(0)?, src: r.get(1)?, dst: r.get(2)?, bytes: r.get::<_, i64>(3)? as u64 }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Up to `limit` copied items after `after`, with the SHA-256 read from the source.
    pub fn copied(&self, after: i64, limit: usize) -> Result<Vec<(Item, String)>> {
        let mut st = self.conn.prepare_cached("SELECT seq, src, dst, bytes, sha256 FROM items WHERE state = 'done' AND seq > ?1 ORDER BY seq LIMIT ?2")?;
        let rows = st.query_map(params![after, limit as i64], |r| {
            Ok((Item { seq: r.get(0)?, src: r.get(1)?, dst: r.get(2)?, bytes: r.get::<_, i64>(3)? as u64 }, r.get::<_, String>(4)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn is_failed(&self, seq: i64) -> Result<bool> {
        Ok(self.conn.prepare_cached("SELECT state = 'failed' FROM items WHERE seq = ?1")?.query_row([seq], |r| r.get(0))?)
    }

    pub fn mark_done(&self, seq: i64, sha256: &str) -> Result<()> {
        self.conn.prepare_cached("UPDATE items SET state = 'done', sha256 = ?2, error = NULL, attempts = attempts + 1 WHERE seq = ?1")?.execute(params![seq, sha256])?;
        Ok(())
    }

    pub fn mark_failed(&self, seq: i64, error: &str) -> Result<()> {
        self.conn.prepare_cached("UPDATE items SET state = 'failed', error = ?2, attempts = attempts + 1 WHERE seq = ?1")?.execute(params![seq, error])?;
        Ok(())
    }

    pub fn mark_verified(&self, seq: i64, ok: bool) -> Result<()> {
        self.conn.prepare_cached("UPDATE items SET verified = ?2 WHERE seq = ?1")?.execute(params![seq, if ok { 1 } else { -1 }])?;
        Ok(())
    }

    /// (checked and equal, checked and different)
    pub fn checked(&self) -> Result<(u64, u64)> {
        Ok(self.conn.query_row("SELECT COALESCE(SUM(verified = 1), 0), COALESCE(SUM(verified = -1), 0) FROM items WHERE state = 'done'", [], |r| {
            Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64))
        })?)
    }

    /// The first `limit` copies that did not match when they were checked.
    pub fn different(&self, limit: usize) -> Result<Vec<String>> {
        let mut st = self.conn.prepare("SELECT dst FROM items WHERE state = 'done' AND verified = -1 ORDER BY seq LIMIT ?1")?;
        let rows = st.query_map([limit as i64], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// (done, failed, bytes done)
    pub fn counts(&self) -> Result<(u64, u64, u64)> {
        let r = self.conn.query_row(
            "SELECT COALESCE(SUM(state = 'done'), 0), COALESCE(SUM(state = 'failed'), 0), COALESCE(SUM(CASE WHEN state = 'done' THEN bytes ELSE 0 END), 0) FROM items",
            [],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64, r.get::<_, i64>(2)? as u64)),
        )?;
        Ok(r)
    }

    fn meta(&self, k: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT v FROM meta WHERE k = ?1", [k], |r| r.get(0)).optional()?)
    }

    /// For tests: run raw SQL against the plan file, as someone editing it by hand would.
    #[doc(hidden)]
    pub fn tamper(&self, sql: &str) -> Result<()> {
        self.conn.execute_batch(sql)?;
        Ok(())
    }
}

/// Write-ahead log: a crash loses at most the last few commits, never corrupts the file. NORMAL
/// sync is enough because a lost "done" mark is recovered by comparing bytes on the next run.
fn tune(conn: &Connection) -> Result<()> {
    let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    if mode != "wal" {
        bail!("the plan file's folder does not support SQLite's write-ahead log (journal mode {mode})");
    }
    conn.execute_batch("PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")?;
    Ok(())
}

fn overlaps(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::Location;

    fn ep(name: &str) -> Endpoint {
        Endpoint { name: name.into(), location: Location::Local { root: format!("/data/{name}").into() } }
    }
    fn o(k: &str, n: u64) -> Obj {
        Obj { key: k.into(), bytes: n }
    }
    fn plan(dir: &Path, name: &str, src: &[Obj], dst: &[Obj]) -> Plan {
        let mut p = Plan::create(&dir.join(name), ep("a"), ep("b"), "p/", "out/").unwrap();
        p.add_source(src).unwrap();
        p.add_dest(dst).unwrap();
        p.finish().unwrap();
        p
    }

    #[test]
    fn plans_skip_existing_and_hostile_objects_and_never_overwrite() {
        let d = tempfile::tempdir().unwrap();
        let src = [o("p/a.jpg", 3), o("p/b.jpg", 4), o("p/../x", 1), o("p/c.jpg", 5), o("p/d.jpg", 7)];
        let existing = [o("out/b.jpg", 4), o("out/d.jpg", 9)];
        let p = plan(d.path(), "j", &src, &existing);
        let items = p.pending(0, 100).unwrap();
        assert_eq!(items.iter().map(|i| i.dst.as_str()).collect::<Vec<_>>(), ["out/a.jpg", "out/c.jpg"]);
        assert_eq!(p.summary().unwrap(), Summary { items: 2, bytes: 8, skipped: 3 });
        let skipped = p.skipped(10).unwrap();
        assert!(skipped.iter().any(|s| s.src == "p/b.jpg" && s.reason.contains("same size")));
        assert!(skipped.iter().any(|s| s.src == "p/d.jpg" && s.reason.contains("9 bytes")), "a different object with the same name is reported, not skipped silently");
    }

    #[test]
    fn hash_is_stable_and_changes_with_any_detail() {
        let d = tempfile::tempdir().unwrap();
        let a = plan(d.path(), "a", &[o("p/x", 1)], &[]);
        let b = plan(d.path(), "b", &[o("p/x", 1)], &[]);
        let c = plan(d.path(), "c", &[o("p/x", 2)], &[]);
        assert_eq!(a.hash().unwrap(), b.hash().unwrap());
        assert_ne!(a.hash().unwrap(), c.hash().unwrap());
        let mut other = Plan::create(&d.path().join("e"), ep("a"), ep("z"), "p/", "out/").unwrap();
        other.add_source(&[o("p/x", 1)]).unwrap();
        other.finish().unwrap();
        assert_ne!(a.hash().unwrap(), other.hash().unwrap());
    }

    #[test]
    fn same_endpoint_needs_separate_prefixes() {
        let d = tempfile::tempdir().unwrap();
        assert!(Plan::create(&d.path().join("1"), ep("a"), ep("a"), "p/", "p/q/").is_err());
        assert!(Plan::create(&d.path().join("2"), ep("a"), ep("a"), "p/", "copy/").is_ok());
        assert!(Plan::create(&d.path().join("3"), ep("a"), ep("a"), "", "copy/").is_err());
    }

    #[test]
    fn edited_or_unfinished_plans_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = plan(d.path(), "j", &[o("p/a", 1), o("p/b", 2)], &[]);
        p.tamper("UPDATE items SET dst = '../../etc/cron.d/x' WHERE src = 'p/a'").unwrap();
        assert!(p.hash().is_err());
        let q = plan(d.path(), "k", &[o("p/a", 1)], &[]);
        q.tamper("UPDATE items SET bytes = 5").unwrap();
        assert!(q.hash().is_err(), "a size edit changes the hash");
        drop(q);
        assert!(Plan::open(&d.path().join("k")).unwrap().hash().is_err());

        let mut half = Plan::create(&d.path().join("half"), ep("a"), ep("b"), "p/", "out/").unwrap();
        half.add_source(&[o("p/a", 1)]).unwrap();
        drop(half);
        assert!(Plan::open(&d.path().join("half")).is_err(), "a plan whose listing stopped can't be copied");
        assert!(Plan::create(&d.path().join("j"), ep("a"), ep("b"), "p/", "out/").is_err(), "never overwrite a plan file");
    }

    /// 200,000 objects plan in seconds with flat memory: listing pages, an indexed diff and a
    /// streamed hash. (The old JSON plan rewrote its whole state after every object.)
    #[test]
    fn large_listings_plan_quickly() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Plan::create(&d.path().join("big"), ep("a"), ep("b"), "p/", "out/").unwrap();
        let started = std::time::Instant::now();
        for page in 0..20 {
            let objs: Vec<Obj> = (0..10_000).map(|i| o(&format!("p/{page:02}/{i:05}.bin"), i)).collect();
            p.add_source(&objs).unwrap();
            // Every tenth object is already there.
            let there: Vec<Obj> = (0..10_000).step_by(10).map(|i| o(&format!("out/{page:02}/{i:05}.bin"), i)).collect();
            p.add_dest(&there).unwrap();
        }
        let s = p.finish().unwrap();
        assert_eq!((s.items, s.skipped), (180_000, 20_000));
        p.hash().unwrap();
        assert!(started.elapsed().as_secs() < 60, "took {:?}", started.elapsed());
    }
}
