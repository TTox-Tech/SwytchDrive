//! Billed Swytchcode calls made from this device (F-134).
//!
//! Swytchcode bills every `swy exec` that reaches the provider and gets an answer, whatever the
//! answer; calls a policy blocks or holds for approval are not billed (its usage metering docs).
//! This counts the same calls: per process ("this run") and per calendar month (UTC) in
//! `usage.json` in the data folder, so a person can see where the monthly limit goes before
//! Swytchcode's dashboard catches up. It is this device's count only; other devices and the
//! dashboard's own total can differ.

use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const FILE: &str = "usage.json";
static RUN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq, Clone)]
pub struct Usage {
    /// `YYYY-MM`, UTC.
    pub month: String,
    pub calls: u64,
}

/// Billed calls this process made.
pub fn this_run() -> u64 {
    RUN.load(Ordering::Relaxed)
}

/// Billed calls this month from this device.
pub fn this_month(dir: &Path) -> Usage {
    let month = month_now();
    let saved: Usage = std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if saved.month == month { saved } else { Usage { month, calls: 0 } }
}

/// Count one billed call. `dir` is the data folder (`None`: this process only). A count that
/// can't be saved is not an error: the call itself already happened.
pub fn record(dir: Option<&Path>) {
    RUN.fetch_add(1, Ordering::Relaxed);
    if let Some(dir) = dir {
        let _ = add(dir, &month_now());
    }
}

fn add(dir: &Path, month: &str) -> std::io::Result<()> {
    // Several processes call swy at once (the app, the mover's workers, the agent's tools):
    // read, add and write under one file lock.
    let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(FILE))?;
    f.lock()?;
    let mut text = String::new();
    f.read_to_string(&mut text)?;
    let mut u: Usage = serde_json::from_str(&text).unwrap_or_default();
    if u.month != month {
        u = Usage { month: month.into(), calls: 0 };
    }
    u.calls += 1;
    f.set_len(0)?;
    f.rewind()?;
    f.write_all(&serde_json::to_vec(&u)?)?;
    Ok(())
}

fn month_now() -> String {
    crate::audit::now().chars().take(7).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_add_up_per_month_and_a_new_month_starts_at_zero() {
        let dir = std::env::temp_dir().join(format!("sd-usage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let before = this_run();
        record(Some(&dir));
        record(Some(&dir));
        record(None);
        assert!(this_run() >= before + 3);
        assert_eq!(this_month(&dir).calls, 2);
        assert_eq!(this_month(&dir).month.len(), 7);
        std::fs::write(dir.join(FILE), r#"{"month":"1999-01","calls":900}"#).unwrap();
        assert_eq!(this_month(&dir).calls, 0, "last month's count is not this month's");
        add(&dir, &month_now()).unwrap();
        assert_eq!(this_month(&dir).calls, 1);
        std::fs::write(dir.join(FILE), "not json").unwrap();
        add(&dir, &month_now()).unwrap();
        assert_eq!(this_month(&dir).calls, 1, "a broken file starts again");
        std::fs::remove_dir_all(dir).ok();
    }
}
