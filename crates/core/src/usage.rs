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
    /// When swy last read the account's own count, and what `calls` was then (F-189).
    #[serde(default)]
    pub checked_at: i64,
    #[serde(default)]
    pub at_check: u64,
}

/// The account's monthly limit and use, as swy itself last read them. swy asks Swytchcode at most
/// once a day (every 10 minutes at the limit) and keeps the answer in its cache folder.
#[derive(Debug, Default, Deserialize, PartialEq, Clone)]
#[serde(default)]
struct Plan {
    plan_name: String,
    cli_execs_per_month: i64,
    executions_used: i64,
    execution_limit_reached: bool,
    exec_checked_at: i64,
    exec_month: String,
}

/// What the usage indicator shows.
#[derive(Debug, Serialize, PartialEq)]
pub struct Meter {
    /// `YYYY-MM`, UTC.
    pub month: String,
    /// Billed calls this month: the account's count plus this computer's calls since it was
    /// read, or only this computer's when swy has not read it yet.
    pub used: u64,
    /// Calls the plan includes each month. None: not known yet, or no limit.
    pub limit: Option<u64>,
    pub plan: Option<String>,
    /// Of these, from this computer.
    pub here: u64,
    /// Swytchcode said the limit is reached: it stops new calls.
    pub reached: bool,
}

/// The newest answer in swy's cache, one folder per Swytchcode server. The file is swy's own and
/// may change: anything unexpected reads as "not known".
fn plan(swy_home: &Path) -> Option<Plan> {
    std::fs::read_dir(swy_home.join("cache")).ok()?.flatten()
        .filter_map(|d| serde_json::from_slice::<Plan>(&std::fs::read(d.path().join("plan_check.json")).ok()?).ok())
        .filter(|p| p.exec_checked_at > 0)
        .max_by_key(|p| p.exec_checked_at)
}

fn swy_home() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(Path::new(&home).join(".swytchcode"))
}

pub fn meter(dir: &Path) -> Meter {
    meter_of(this_month(dir), swy_home().and_then(|h| plan(&h)))
}

fn meter_of(u: Usage, p: Option<Plan>) -> Meter {
    let Some(p) = p else { return Meter { used: u.calls, here: u.calls, month: u.month, limit: None, plan: None, reached: false } };
    // Last month's count says nothing about this month. The limit still holds.
    let current = p.exec_month == u.month;
    let since = if p.exec_checked_at == u.checked_at { u.calls.saturating_sub(u.at_check) } else { 0 };
    let account = if current { p.executions_used.max(0) as u64 + since } else { 0 };
    Meter {
        // swy reports calls in batches, so its count can be behind what this computer knows.
        used: account.max(u.calls),
        limit: u64::try_from(p.cli_execs_per_month).ok().filter(|n| *n > 0),
        plan: Some(p.plan_name.chars().filter(|c| !c.is_control()).take(40).collect::<String>()).filter(|n| !n.is_empty()),
        here: u.calls,
        reached: current && p.execution_limit_reached,
        month: u.month,
    }
}

/// What this month's calls from this computer were for, most first: `storage`, `mail`, `copy` or
/// `look`. Counted from the call log, so a call a policy stopped is left out.
pub fn used_for(calls: &[crate::audit::Event], month: &str) -> Vec<(&'static str, u64)> {
    let mut out = [("copy", 0), ("look", 0), ("mail", 0), ("storage", 0)];
    for c in calls.iter().rev().take_while(|c| c.at.get(..7).is_none_or(|m| m >= month)).filter(|c| c.decision == "ALLOW") {
        let what = if c.tool.starts_with("gmail.") {
            "mail"
        } else if !c.tool.starts_with("drive.") {
            "storage"
        } else if c.tool.ends_with(".list") || c.tool.ends_with(".get") {
            "look"
        } else {
            "copy"
        };
        if let Some(n) = out.iter_mut().find(|o| o.0 == what) {
            n.1 += 1;
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o.1));
    out.into_iter().filter(|o| o.1 > 0).collect()
}

/// Billed calls this process made.
pub fn this_run() -> u64 {
    RUN.load(Ordering::Relaxed)
}

/// Billed calls this month from this device.
pub fn this_month(dir: &Path) -> Usage {
    let month = month_now();
    let saved: Usage = std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if saved.month == month { saved } else { Usage { month, ..Usage::default() } }
}

/// Count one billed call. `dir` is the data folder (`None`: this process only). A count that
/// can't be saved is not an error: the call itself already happened.
pub fn record(dir: Option<&Path>) {
    RUN.fetch_add(1, Ordering::Relaxed);
    if let Some(dir) = dir {
        let _ = add(dir, &month_now(), swy_home().and_then(|h| plan(&h)).map(|p| p.exec_checked_at));
    }
}

fn add(dir: &Path, month: &str, checked_at: Option<i64>) -> std::io::Result<()> {
    // Several processes call swy at once (the app, the mover's workers, the agent's tools):
    // read, add and write under one file lock.
    let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(FILE))?;
    f.lock()?;
    let mut text = String::new();
    f.read_to_string(&mut text)?;
    let mut u: Usage = serde_json::from_str(&text).unwrap_or_default();
    if u.month != month {
        u = Usage { month: month.into(), ..Usage::default() };
    }
    if let Some(at) = checked_at.filter(|at| *at != u.checked_at) {
        (u.checked_at, u.at_check) = (at, u.calls);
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
    fn calls_are_counted_by_what_they_were_for_this_month() {
        let call = |at: &str, tool: &str, decision: &str| crate::audit::Event { at: at.into(), actor: "A".into(), tool: tool.into(), target: None, decision: decision.into(), result: String::new(), code: None, ms: 1, account: None, prev: None };
        let log = [
            call("2026-11-30T10:00:00Z", "drive.file.list", "ALLOW"),
            call("2026-12-01T10:00:00Z", "drive.file.list", "ALLOW"),
            call("2026-12-01T10:00:00Z", "drive.file.copy.create", "ALLOW"),
            call("2026-12-01T10:00:00Z", "drive.file.permissions.create", "ALLOW"),
            call("2026-12-01T10:00:00Z", "drive.file.copy.create", "BLOCK"),
            call("2026-12-02T10:00:00Z", "swytchdrive.engine.intent.copy_batch", "ALLOW"),
        ];
        assert_eq!(used_for(&log, "2026-12"), [("copy", 2), ("look", 1), ("storage", 1)]);
        assert!(used_for(&log, "2027-01").is_empty());
    }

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
        add(&dir, &month_now(), None).unwrap();
        assert_eq!(this_month(&dir).calls, 1);
        std::fs::write(dir.join(FILE), "not json").unwrap();
        add(&dir, &month_now(), None).unwrap();
        assert_eq!(this_month(&dir).calls, 1, "a broken file starts again");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_meter_adds_this_computers_calls_to_the_accounts_count() {
        let dir = std::env::temp_dir().join(format!("sd-meter-{}", crate::job::new_id()));
        let cache = dir.join("swy/cache/api.example.com");
        std::fs::create_dir_all(&cache).unwrap();
        let month = month_now();
        add(&dir, &month, None).unwrap();
        let m = meter_of(this_month(&dir), plan(&dir.join("swy")));
        assert_eq!((m.used, m.limit, m.here), (1, None, 1), "without swy's answer only our own count is known");
        // The shape swy 2.28.5 writes.
        let write = |used: i64, at: i64, month: &str| std::fs::write(cache.join("plan_check.json"), format!(
            r#"{{"plan_name":"Free","payment_status":"","checked_at":{at},"cli_execs_per_month":1000,"executions_used":{used},"execution_limit_reached":false,"exec_checked_at":{at},"exec_month":"{month}"}}"#)).unwrap();
        write(850, 100, &month);
        let read = || plan(&dir.join("swy"));
        for _ in 0..3 {
            add(&dir, &month, read().map(|p| p.exec_checked_at)).unwrap();
        }
        let m = meter_of(this_month(&dir), read());
        assert_eq!((m.used, m.limit, m.here, m.plan.as_deref()), (853, Some(1000), 4, Some("Free")));
        write(853, 200, &month);  // read again: our calls are in it now
        assert_eq!(meter_of(this_month(&dir), read()).used, 853);
        write(990, 300, "1999-01");
        let m = meter_of(this_month(&dir), read());
        assert_eq!((m.used, m.limit), (4, Some(1000)), "last month's count is not this month's");
        std::fs::write(cache.join("plan_check.json"), "[]").unwrap();
        assert_eq!(meter_of(this_month(&dir), read()).limit, None);
        std::fs::remove_dir_all(dir).ok();
    }
}
