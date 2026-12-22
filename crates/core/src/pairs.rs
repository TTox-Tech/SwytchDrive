//! Local Drive address pairs. These are never provider credentials or job inputs.
use crate::{job::new_id, lease::Lease, vault};
use crate::job::{Job, Status};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::Path};

/// What the presets file is bound to when encrypted (see `vault::lock_for`).
const PURPOSE: &str = "drive-pairs";
const RESULTS: &str = "pair-results.sdv";
const RESULTS_PURPOSE: &str = "pair-results";
/// Most pairs one list holds.
pub const MAX_PAIRS: usize = 1000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    name: String,
    source: String,
    dest: String,
    archived: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Book {
    workspace: String,
    revision: String,
    pairs: Vec<Pair>,
}

impl Book {
    /// Saved Drive presets that are not archived: (name, source email, destination email).
    pub fn active(&self) -> Vec<(&str, &str, &str)> {
        self.pairs.iter().filter(|p| !p.archived).map(|p| (p.name.as_str(), p.source.as_str(), p.dest.as_str())).collect()
    }

    pub fn read(dir: &Path, workspace: &str) -> Result<Self> {
        let bytes = match fs::read(dir.join("drive-pairs.sdv")) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self {
                    workspace: workspace.into(),
                    revision: String::new(),
                    pairs: vec![],
                });
            }
            Err(e) => return Err(e.into()),
        };
        let book: Self = serde_json::from_slice(&vault::unlock_for(PURPOSE, &bytes)?)?;
        ensure!(book.workspace == workspace, "Different workspace");
        Ok(book)
    }

    fn put(&mut self, index: Option<usize>, pair: Pair) -> Result<()> {
        let valid = |s: &str| {
            s.len() <= 254
                && !s.chars().any(|c| c.is_whitespace() || c.is_control())
                && s.split_once('@')
                    .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('@'))
        };
        ensure!(
            valid(&pair.source)
                && valid(&pair.dest)
                && !pair.source.eq_ignore_ascii_case(&pair.dest),
            "Invalid pair"
        );
        ensure!(
            !pair.name.is_empty()
                && pair.name.trim() == pair.name
                && pair.name.chars().count() <= 64
                && !pair.name.chars().any(char::is_control),
            "Invalid name"
        );
        ensure!(
            !self
                .pairs
                .iter()
                .enumerate()
                .any(|(i, p)| Some(i) != index && p.name.eq_ignore_ascii_case(&pair.name)),
            "Duplicate name"
        );
        match index {
            Some(i) => {
                *self
                    .pairs
                    .get_mut(i)
                    .ok_or_else(|| anyhow::anyhow!("Unknown pair"))? = pair
            }
            None => self.pairs.push(pair),
        }
        self.revision = new_id();
        Ok(())
    }

    pub fn save(
        dir: &Path,
        workspace: &str,
        revision: &str,
        index: Option<usize>,
        pair: Pair,
    ) -> Result<Self> {
        let _lease = Lease::take(dir)?;
        let mut book = Self::read(dir, workspace)?;
        ensure!(book.revision == revision, "Stale revision");
        book.put(index, pair)?;
        book.write(dir)?;
        Ok(book)
    }

    /// Add pairs from CSV text: `from,to` or `from,to,name`, one per line, with or without a
    /// header. Lines that are wrong are left out and returned with their number and the reason;
    /// a pair that is already on the list is skipped, so the same file can be added again after
    /// a correction.
    pub fn add_csv(dir: &Path, workspace: &str, text: &str) -> Result<(Self, Added)> {
        let _lease = Lease::take(dir)?;
        let mut book = Self::read(dir, workspace)?;
        let mut out = Added::default();
        let text = text.trim_start_matches('\u{FEFF}');
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let cells: Vec<String> = line.split([',', ';', '\t']).map(|c| c.trim().trim_matches('"').trim().to_string()).collect();
            if n == 0 && !cells.iter().any(|c| c.contains('@')) {
                continue; // the header
            }
            let (source, dest) = (cells[0].clone(), cells.get(1).cloned().unwrap_or_default());
            if let Some(old) = book.pairs.iter_mut().find(|p| p.source.eq_ignore_ascii_case(&source) && p.dest.eq_ignore_ascii_case(&dest)) {
                old.archived = false;
                out.already += 1;
                continue;
            }
            let mut wrong = |why: &str| out.wrong.push(Wrong { line: n + 1, text: line.chars().filter(|c| !crate::hidden_char(*c)).take(120).collect(), why: why.into() });
            if !crate::spec::email_ok(&source) || !crate::spec::email_ok(&dest) {
                wrong("needs two email addresses");
                continue;
            }
            if source.eq_ignore_ascii_case(&dest) {
                wrong("both addresses are the same");
                continue;
            }
            if book.pairs.len() >= MAX_PAIRS {
                wrong("the list is full");
                continue;
            }
            let name = cells.get(2).filter(|c| !c.is_empty()).cloned().unwrap_or_else(|| source.chars().take(64).collect());
            match book.put(None, Pair { name, source, dest, archived: false }) {
                Ok(()) => out.added += 1,
                Err(e) if e.to_string() == "Duplicate name" => wrong("another pair has this name"),
                Err(_) => wrong("the name can't be used"),
            }
        }
        ensure!(out.added + out.already + out.wrong.len() > 0, "The file has no pairs. Each line needs the old address, a comma and the new address.");
        book.write(dir)?;
        Ok((book, out))
    }

    fn write(&self, dir: &Path) -> Result<()> {
        let data = vault::lock_for(PURPOSE, &serde_json::to_vec(self)?)?;
        let tmp = dir.join(format!("pairs-{}.tmp", new_id()));
        let mut file = fs::File::create_new(&tmp)?;
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, dir.join("drive-pairs.sdv"))?;
        Ok(())
    }

    /// Every pair that is not archived, in order, with where its move stands. The saved plan
    /// says it for the pair it belongs to; for the others, what was kept when theirs last ran.
    pub fn progress(&self, dir: &Path) -> Result<Vec<Line>> {
        let kept = results(dir)?;
        let now = Job::view(dir)?.map(|j| (key(&j.source_email, &j.dest_email), Outcome::of(&j)));
        Ok(self.pairs.iter().enumerate().filter(|(_, p)| !p.archived).map(|(index, p)| {
            let k = key(&p.source, &p.dest);
            let outcome = match &now {
                Some((at, o)) if *at == k => Some(o.clone()),
                _ => kept.get(&k).cloned(),
            };
            Line { index, state: outcome.as_ref().map_or(State::Waiting, |o| o.state), items: outcome.as_ref().map(|o| o.items), size: outcome.map(|o| o.bytes) }
        }).collect())
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Added {
    pub added: usize,
    pub already: usize,
    pub wrong: Vec<Wrong>,
}

#[derive(Debug, Serialize)]
pub struct Wrong {
    pub line: usize,
    pub text: String,
    pub why: String,
}

/// Where one pair's move stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Nothing planned yet.
    Waiting,
    /// A plan is saved and nobody started it.
    Planned,
    /// Started and not finished.
    Partly,
    /// Everything arrived; Verify has not confirmed all of it.
    Copied,
    /// Files that failed or whose copy is not right.
    Problem,
    Verified,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Outcome {
    state: State,
    items: usize,
    bytes: u64,
}

impl Outcome {
    fn of(job: &Job) -> Outcome {
        let p = job.progress();
        let verified = job.entries.iter().filter(|e| e.status == Status::Verified).count();
        let started = job.dest_root.is_some() || job.entries.iter().any(|e| e.tries > 0);
        let state = match () {
            _ if !started || !job.trial.is_empty() => State::Planned,
            _ if p.failed + p.mismatch > 0 => State::Problem,
            _ if p.done < p.total => State::Partly,
            _ if verified == p.total => State::Verified,
            _ => State::Copied,
        };
        let bytes = job.entries.iter().filter(|e| e.status != Status::Skipped).map(|e| e.item.bytes).fold(0, u64::saturating_add);
        Outcome { state, items: p.total, bytes }
    }
}

#[derive(Debug, Serialize)]
pub struct Line {
    /// Place in the book, for saving.
    pub index: usize,
    pub state: State,
    pub items: Option<usize>,
    pub size: Option<u64>,
}

fn key(source: &str, dest: &str) -> String {
    format!("{} {}", source.trim().to_lowercase(), dest.trim().to_lowercase())
}

fn results(dir: &Path) -> Result<BTreeMap<String, Outcome>> {
    match fs::read(dir.join(RESULTS)) {
        Ok(b) => serde_json::from_slice(&vault::unlock_for(RESULTS_PURPOSE, &b)?).context("The results of earlier accounts could not be read"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e.into()),
    }
}

/// Keep where this job's pair stands, so the list still knows it once the next account's plan
/// replaces the job. The caller holds the lease.
pub(crate) fn keep(dir: &Path, job: &Job) -> Result<()> {
    let mut all = results(dir)?;
    all.insert(key(&job.source_email, &job.dest_email), Outcome::of(job));
    let tmp = dir.join(format!("pairs-{}.tmp", new_id()));
    fs::write(&tmp, vault::lock_for(RESULTS_PURPOSE, &serde_json::to_vec(&all)?)?)?;
    fs::rename(tmp, dir.join(RESULTS))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair(name: &str, dest: &str) -> Pair {
        Pair {
            name: name.into(),
            source: "a@example.org".into(),
            dest: dest.into(),
            archived: false,
        }
    }

    #[test]
    fn shared_source_and_distinct_destinations() {
        let dir = tempfile::tempdir().unwrap();
        let mut b = Book::read(dir.path(), "demo").unwrap();
        b.put(None, pair("Home", "b@example.org")).unwrap();
        b.put(None, pair("Office", "c@example.org")).unwrap();
        for bad in [
            pair("home", "d@example.org"),
            pair("Same", "A@example.org"),
            pair("Bad", "b@@example.org"),
            pair(" ", "b@example.org"),
        ] {
            assert!(b.put(None, bad).is_err());
        }
        assert!(b.put(Some(3), pair("New", "b@example.org")).is_err());
        let mut old = b.pairs[0].clone();
        old.archived = true;
        b.put(Some(0), old).unwrap();
        assert!(b.pairs[0].archived && !b.pairs[1].archived);
    }

    #[test]
    fn a_list_from_csv_keeps_the_good_lines_and_each_pair_keeps_its_result() {
        let _guard = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "fixture");
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let text = "\u{FEFF}From,To,Name\nasha@old.io,asha@new.io\n\"ravi@old.io\";\"ravi@new.io\";Ravi\nomar@old.io,\nmei@old.io,MEI@old.io\n=cmd()@x,a@new.io\nlena@old.io,lena@new.io,ravi\n";
        let (book, r) = Book::add_csv(dir, "demo", text).unwrap();
        assert_eq!((r.added, r.already), (2, 0));
        assert_eq!(r.wrong.iter().map(|w| (w.line, w.why.as_str())).collect::<Vec<_>>(), [(4, "needs two email addresses"), (5, "both addresses are the same"), (6, "needs two email addresses"), (7, "another pair has this name")]);
        assert_eq!(book.active(), [("asha@old.io", "asha@old.io", "asha@new.io"), ("Ravi", "ravi@old.io", "ravi@new.io")]);
        let (book, r) = Book::add_csv(dir, "demo", "asha@old.io,asha@new.io\nomar@old.io,omar@new.io").unwrap();
        assert_eq!((r.added, r.already, book.pairs.len()), (1, 1, 3), "adding a corrected file again");
        assert!(Book::add_csv(dir, "demo", "from,to\n").is_err());

        let item = crate::drive::Item { id: "a".into(), name: "a".into(), mime: "text/plain".into(), bytes: 7, owned_by_me: true, can_copy: true, ..Default::default() };
        let plan = crate::plan::Plan::build(&[item], &[], crate::plan::Mode::Copy);
        let states = |b: &Book| b.progress(dir).unwrap().into_iter().map(|l| (l.state, l.items)).collect::<Vec<_>>();
        assert_eq!(states(&book), [(State::Waiting, None); 3]);
        let mut job = Job::new(&plan, "Asha@old.io", "asha@new.io");
        job.save(dir).unwrap();
        assert_eq!(states(&book)[0], (State::Planned, Some(1)));
        job.dest_root = Some("r".into());
        job.entries[0].status = Status::Verified;
        keep(dir, &job).unwrap();
        // The next account's plan takes the job's place.
        Job::new(&plan, "ravi@old.io", "ravi@new.io").save(dir).unwrap();
        assert_eq!(states(&book), [(State::Verified, Some(1)), (State::Planned, Some(1)), (State::Waiting, None)]);
    }

    #[test]
    fn encrypted_pairs_reject_stale_edits_and_workspace_changes() {
        let _guard = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var_os("SWYTCHDRIVE_PASSPHRASE");
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "fixture");
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let p = pair("Home", "b@example.org");
        Book::save(dir, "demo", "", None, p.clone()).unwrap();
        let path = dir.join("drive-pairs.sdv");
        let bytes = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("example.org"));
        assert_eq!(Book::read(dir, "demo").unwrap().pairs[0].name, "Home");
        assert!(Book::read(dir, "other").is_err());
        assert!(Book::save(dir, "demo", "", Some(0), p).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        if let Some(v) = previous {
            std::env::set_var("SWYTCHDRIVE_PASSPHRASE", v);
        } else {
            std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        }
    }
}
