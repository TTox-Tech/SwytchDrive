//! Local Drive address pairs. These are never provider credentials or job inputs.
use crate::{job::new_id, lease::Lease, vault};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

/// What the presets file is bound to when encrypted (see `vault::lock_for`).
const PURPOSE: &str = "drive-pairs";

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
        let data = vault::lock_for(PURPOSE, &serde_json::to_vec(&book)?)?;
        let tmp = dir.join(format!("pairs-{}.tmp", new_id()));
        let mut file = fs::File::create_new(&tmp)?;
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, dir.join("drive-pairs.sdv"))?;
        Ok(book)
    }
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
