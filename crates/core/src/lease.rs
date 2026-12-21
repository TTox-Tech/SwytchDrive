//! One writer at a time. The CLI and the desktop app share one job; only the holder of this
//! lease may run or verify it. The OS drops the lock if the process dies, so no stale leases.
//!
//! The holder writes what it is doing into the lock file, so a refused second writer can say
//! "scanning the source for the agent, 40 s" instead of a guess about a move.

use anyhow::{bail, Result};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FILE: &str = "writer.lock";

/// Held while it lives. Drop it to let another process write.
pub struct Lease(#[allow(dead_code)] File);

impl Lease {
    /// Take the lease for unnamed work. Prefer `take_for` so a refusal can say what runs.
    pub fn take(dir: &Path) -> Result<Lease> {
        Self::take_for(dir, "another change")
    }

    /// Take the lease for `what` ("copying files", "scanning the source"...).
    pub fn take_for(dir: &Path, what: &str) -> Result<Lease> {
        let mut f = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(FILE))?;
        match f.try_lock() {
            Ok(()) => {
                // Best effort: a lease without its note still guards the data.
                let note = format!("{}\n{}\n{}\n{}\n", now_secs(), std::process::id(), who(), one_line(what));
                let _ = f.set_len(0).and_then(|_| f.seek(SeekFrom::Start(0))).and_then(|_| f.write_all(note.as_bytes()));
                Ok(Lease(f))
            }
            Err(TryLockError::WouldBlock) => bail!("{}", busy_message(&mut f)),
            Err(TryLockError::Error(e)) => Err(e.into()),
        }
    }
}

/// What the current holder is doing, if the lease is held. None when it is free.
pub fn holder(dir: &Path) -> Option<String> {
    let mut f = OpenOptions::new().read(true).write(true).open(dir.join(FILE)).ok()?;
    match f.try_lock() {
        Ok(()) => None,
        Err(_) => Some(busy_message(&mut f)),
    }
}

fn busy_message(f: &mut File) -> String {
    let mut s = String::new();
    let _ = f.seek(SeekFrom::Start(0)).and_then(|_| f.read_to_string(&mut s));
    let mut lines = s.lines();
    let (Some(at), Some(_pid), Some(by), Some(what)) = (lines.next(), lines.next(), lines.next(), lines.next()) else {
        return "SwytchDrive is busy with another change (in the app or the CLI). Try again when it finishes.".into();
    };
    let age = at.parse::<u64>().ok().map(|t| now_secs().saturating_sub(t));
    let since = match age {
        Some(s) if s < 90 => format!(", {s} s so far"),
        Some(s) if s < 5400 => format!(", {} min so far", s / 60),
        Some(s) => format!(", {} h so far", s / 3600),
        None => String::new(),
    };
    format!("SwytchDrive is busy: {what} ({by}{since}). Try again when it finishes, or stop it there.")
}

thread_local! {
    static AGENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Mark this thread as serving the agent's tools inside the app, so a busy message names the
/// agent rather than the app.
pub fn as_agent() {
    AGENT.with(|a| a.set(true));
}

/// Which SwytchDrive took the lease: the agent's tool server, the desktop app or the CLI.
fn who() -> &'static str {
    if AGENT.with(|a| a.get()) || matches!(std::env::args().nth(1).as_deref(), Some("mcp" | "bg-run")) {
        return "the agent";
    }
    let exe = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    if exe.contains("app") || exe.eq_ignore_ascii_case("SwytchDrive") {
        "the app"
    } else {
        "the CLI"
    }
}

fn one_line(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).take(80).collect();
    if s.trim().is_empty() { "another change".into() } else { s }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sd-lease-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_one_writer_and_dropping_frees_it() {
        let dir = tmp("one");
        let first = Lease::take(&dir).unwrap();
        assert!(Lease::take(&dir).is_err(), "second writer must be refused");
        drop(first);
        assert!(Lease::take(&dir).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refusal_names_the_work_that_holds_the_lease() {
        let dir = tmp("named");
        let first = Lease::take_for(&dir, "scanning the source").unwrap();
        let err = Lease::take_for(&dir, "copying files").err().unwrap().to_string();
        assert!(err.contains("busy: scanning the source"), "{err}");
        assert!(err.contains("s so far"), "{err}");
        assert!(!err.contains("move"), "a scan must not be called a move: {err}");
        assert_eq!(holder(&dir).as_deref(), Some(err.as_str()));
        drop(first);
        assert_eq!(holder(&dir), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
