//! Where the job is kept: one sealed SQLite row for each step.
use super::*;

impl Job {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join(DB)
    }

    pub(super) fn db(dir: &Path) -> Result<rusqlite::Connection> {
        let c = rusqlite::Connection::open(Self::path(dir)).context("Could not open the saved plan")?;
        // Rollback journal (no -wal/-shm files left beside it) and a full sync per commit:
        // a crash loses at most the step in flight, which the retry rules already cover.
        c.busy_timeout(std::time::Duration::from_secs(10))?;
        c.execute_batch(
            "PRAGMA synchronous = FULL;
             CREATE TABLE IF NOT EXISTS head (one INTEGER PRIMARY KEY CHECK (one = 1), job BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS entries (i INTEGER PRIMARY KEY, e BLOB NOT NULL);",
        )?;
        Ok(c)
    }

    /// Write the whole job in one transaction: readers see the old job or the new one, never a mix.
    /// Another move that already began goes to history first (F-190).
    pub fn save(&self, dir: &Path) -> Result<()> {
        if Self::saved_id(dir).is_some_and(|id| id != self.id) {
            // A plan that no longer opens has nothing to keep.
            if let Ok(Some(old)) = Self::load(dir) {
                if crate::history::begun(&old) {
                    crate::history::keep(dir, &old)?;
                }
            }
        }
        let mut c = Self::db(dir)?;
        let tx = c.transaction()?;
        let mut head = serde_json::to_value(self)?;
        head.as_object_mut().map(|o| o.remove("entries"));
        tx.execute("INSERT OR REPLACE INTO head (one, job) VALUES (1, ?1)", [crate::vault::lock_for(HEAD_PURPOSE, &serde_json::to_vec(&head)?)?])?;
        tx.execute("DELETE FROM entries", [])?;
        {
            let mut put = tx.prepare("INSERT INTO entries (i, e) VALUES (?1, ?2)")?;
            for (i, e) in self.entries.iter().enumerate() {
                put.execute(rusqlite::params![i as i64, crate::vault::lock_for(&self.row_purpose(i), &serde_json::to_vec(e)?)?])?;
            }
        }
        tx.commit()?;
        Self::drop_legacy(dir);
        Ok(())
    }

    /// The id of the saved job, without reading its items.
    pub(super) fn saved_id(dir: &Path) -> Option<String> {
        if !Self::path(dir).exists() {
            return None;
        }
        let head: Vec<u8> = Self::db(dir).ok()?.query_row("SELECT job FROM head WHERE one = 1", [], |r| r.get(0)).ok()?;
        let head: serde_json::Value = serde_json::from_slice(&crate::vault::unlock_for(HEAD_PURPOSE, &head).ok()?).ok()?;
        head["id"].as_str().map(str::to_owned)
    }

    /// What row `i` is bound to when encrypted: this job and this position, so a row can't be
    /// moved to another place or another plan without failing to open.
    pub(super) fn row_purpose(&self, i: usize) -> String {
        format!("job:{}:row:{i}", self.id)
    }

    /// Record one entry's new state: one sealed row, committed before we go on.
    pub(crate) fn journal(&self, dir: &Path, i: usize) -> Result<()> {
        Self::db(dir)?.execute(
            "INSERT OR REPLACE INTO entries (i, e) VALUES (?1, ?2)",
            rusqlite::params![i as i64, crate::vault::lock_for(&self.row_purpose(i), &serde_json::to_vec(&self.entries[i])?)?],
        )?;
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Option<Job>> {
        if !Self::path(dir).exists() {
            // A plan saved by an earlier version: read it once, save it here, drop the old files.
            let Some(job) = Self::load_legacy(dir)? else { return Ok(None) };
            job.save(dir)?;
            return Ok(Some(job));
        }
        let c = Self::db(dir)?;
        let head: Option<Vec<u8>> = c.query_row("SELECT job FROM head WHERE one = 1", [], |r| r.get(0)).optional()?;
        let Some(head) = head else { return Ok(None) };
        let mut head: serde_json::Value = serde_json::from_slice(&crate::vault::unlock_for(HEAD_PURPOSE, &head)?)?;
        head["entries"] = serde_json::Value::Array(vec![]);
        let mut job: Job = serde_json::from_value(head)?;
        let mut rows = c.prepare("SELECT i, e FROM entries ORDER BY i")?;
        let mut rows = rows.query([])?;
        while let Some(r) = rows.next()? {
            let (i, e): (i64, Vec<u8>) = (r.get(0)?, r.get(1)?);
            ensure!(i as usize == job.entries.len(), "The saved plan is missing item {}. Plan again.", job.entries.len());
            let row = crate::vault::unlock_for(&job.row_purpose(job.entries.len()), &e)
                .with_context(|| format!("Saved plan item {} does not belong to this plan or was changed. Plan again.", job.entries.len() + 1))?;
            job.entries.push(serde_json::from_slice(&row)?);
        }
        Ok(Some(job))
    }

    /// The saved job, to look at. Kept in this process: only the rows that changed since the last
    /// call are decrypted, so a page of a big job opens at once (F-216). Anything that changes a
    /// job uses `load`.
    pub fn view(dir: &Path) -> Result<Option<Arc<Job>>> {
        struct Kept {
            path: PathBuf,
            rows: Vec<u64>,
            job: Arc<Job>,
        }
        static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
        static SEED: LazyLock<std::hash::RandomState> = LazyLock::new(Default::default);
        let mut slot = KEPT.lock().unwrap_or_else(|p| p.into_inner());
        let kept = slot.take();
        let path = Self::path(dir);
        if !path.exists() {
            return Ok(Self::load(dir)?.map(Arc::new));
        }
        let mut c = Self::db(dir)?;
        let c = c.transaction()?; // the head and its rows from the same moment
        let head: Option<Vec<u8>> = c.query_row("SELECT job FROM head WHERE one = 1", [], |r| r.get(0)).optional()?;
        let Some(head) = head else { return Ok(None) };
        let mut head: serde_json::Value = serde_json::from_slice(&crate::vault::unlock_for(HEAD_PURPOSE, &head)?)?;
        head["entries"] = serde_json::Value::Array(vec![]);
        let mut job: Job = serde_json::from_value(head)?;
        let (mut seen, mut old) = match kept {
            Some(k) if k.path == path && k.job.id == job.id => (k.rows, k.job),
            _ => (vec![], Arc::new(job.clone())),
        };
        job.entries = std::mem::take(&mut Arc::make_mut(&mut old).entries);
        let mut count = 0;
        {
            let mut rows = c.prepare("SELECT i, e FROM entries ORDER BY i")?;
            let mut rows = rows.query([])?;
            while let Some(r) = rows.next()? {
                let i: i64 = r.get(0)?;
                ensure!(i as usize == count, "The saved plan is missing item {count}. Plan again.");
                let sealed = r.get_ref(1)?.as_blob()?;
                let mark = SEED.hash_one(sealed);
                if seen.get(count) != Some(&mark) {
                    let row = crate::vault::unlock_for(&job.row_purpose(count), sealed)
                        .with_context(|| format!("Saved plan item {} does not belong to this plan or was changed. Plan again.", count + 1))?;
                    let e = serde_json::from_slice(&row)?;
                    if count < job.entries.len() { job.entries[count] = e } else { job.entries.push(e) }
                    if count < seen.len() { seen[count] = mark } else { seen.push(mark) }
                }
                count += 1;
            }
        }
        job.entries.truncate(count);
        seen.truncate(count);
        let job = Arc::new(job);
        *slot = Some(Kept { path, rows: seen, job: job.clone() });
        Ok(Some(job))
    }

    /// Before SQLite: a sealed JSON snapshot plus a journal of sealed lines.
    pub(super) fn load_legacy(dir: &Path) -> Result<Option<Job>> {
        use base64::Engine;
        let p = dir.join(LEGACY);
        if !p.exists() {
            return Ok(None);
        }
        let mut job: Job = serde_json::from_slice(&crate::vault::unlock_for(LEGACY, &std::fs::read(p)?)?)?;
        if let Ok(text) = std::fs::read_to_string(dir.join(LEGACY_JOURNAL)) {
            for line in text.lines() {
                // A line cut by a crash fails to decode or decrypt: it and anything after it are
                // dropped, and that entry resumes from its previous state.
                let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(line) else { break };
                let Ok(plain) = crate::vault::unlock_for(LEGACY_JOURNAL, &raw) else { break };
                let Ok(rec) = serde_json::from_slice::<serde_json::Value>(&plain) else { break };
                let (Some(i), Ok(e)) = (rec["i"].as_u64(), serde_json::from_value::<Entry>(rec["e"].clone())) else { break };
                if let Some(slot) = job.entries.get_mut(i as usize) {
                    *slot = e;
                }
            }
        }
        Ok(Some(job))
    }

    pub(super) fn drop_legacy(dir: &Path) {
        for f in [LEGACY, LEGACY_JOURNAL, "job.sdv.tmp"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
    }
}

pub(super) const DB: &str = "job.db";

pub(super) const LEGACY: &str = "job.sdv";

pub(super) const LEGACY_JOURNAL: &str = "job.log";

/// What the job.db head row is bound to when encrypted (see `vault::lock_for`).
pub(super) const HEAD_PURPOSE: &str = "job-head";
