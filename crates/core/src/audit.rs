//! Per-call audit log: one encrypted line per `swy exec`, written before the result is used.
//! Holds ids, tools and outcomes only: no file names, no tokens, no request bodies.
//!
//! The lines form a hash chain (F-107): each event carries the SHA-256 of the line before it,
//! so removing, reordering or editing a line in the middle shows up in `verify`. Lines cut off
//! at the end can't be seen from the log alone, so `calls.head` keeps the line count and the
//! last line's hash, sealed with the data key, and the keychain remembers that a log was
//! started here (F-183). Putting back an older copy of both files still passes: only a signed
//! move report, which carries the chain head, shows that.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    /// RFC 3339, UTC.
    pub at: String,
    /// "A" or "B" (the Swytchcode tenant the call ran as).
    pub actor: String,
    pub tool: String,
    /// The file or permission id the call was about, if it had one.
    pub target: Option<String>,
    /// Swytchcode's decision: ALLOW, BLOCK or REQUIRES APPROVAL.
    pub decision: String,
    /// The observed outcome. An unknown or withheld response does not prove non-delivery.
    pub result: String,
    /// Google's HTTP status when it answered with an error.
    pub code: Option<u16>,
    pub ms: u64,
    /// The Swytchcode account in use, as a hash (see `history`). None in lines from before F-190.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// SHA-256 (hex) of the previous line as stored. None only in logs from before the chain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev: Option<String>,
}

pub const FILE: &str = "calls.log";

/// What `prev` holds for the first line of a new log.
pub const GENESIS: &str = "genesis";
/// What each audit line is bound to when encrypted (see `vault::lock_for`).
const PURPOSE: &str = "audit";

fn line_hash(line: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(line.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The last complete line of the log, read from its end only.
fn last_line(f: &mut std::fs::File) -> Result<Option<String>> {
    use std::io::{Read, Seek, SeekFrom};
    let len = f.metadata()?.len();
    let mut back = 4096u64;
    loop {
        let from = len.saturating_sub(back);
        f.seek(SeekFrom::Start(from))?;
        let mut tail = String::new();
        f.read_to_string(&mut tail)?;
        let body = tail.strip_suffix('\n').unwrap_or(&tail);
        if let Some(at) = body.rfind('\n') {
            return Ok(Some(body[at + 1..].to_owned()));
        }
        if from == 0 {
            return Ok((!body.is_empty()).then(|| body.to_owned()));
        }
        back *= 4;
    }
}

const HEAD: &str = "calls.head";
const HEAD_PURPOSE: &str = "audit-head";

/// Where the log ended after the last append.
#[derive(Serialize, Deserialize)]
struct Head {
    lines: usize,
    hash: String,
    /// When lines were first found missing. Stays, so later appends can't hide it.
    cut: Option<String>,
}

/// The keychain entry that says a log was started in this folder.
fn started(dir: &Path) -> String {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    format!("audit-started-{}", &line_hash(&dir.to_string_lossy())[..16])
}

/// None: no head and none was ever written here (a log from an older version, or no log).
/// Some(None): there was one and it is gone or doesn't open.
fn read_head(dir: &Path) -> Option<Option<Head>> {
    match std::fs::read(dir.join(HEAD)) {
        Ok(b) => Some(crate::vault::unlock_for(HEAD_PURPOSE, &b).ok().and_then(|p| serde_json::from_slice(&p).ok())),
        Err(_) => crate::vault::secret_get(&started(dir)).ok().flatten().map(|_| None),
    }
}

/// Whether the log still holds every line the head knows. More lines are fine: a crash can
/// come between the log write and the head write.
fn cut_since(head: &Option<Option<Head>>, text: &str) -> bool {
    match head {
        None => false,
        Some(None) => true,
        Some(Some(h)) => h.cut.is_some() || h.lines.checked_sub(1).and_then(|i| text.lines().nth(i)).is_none_or(|l| line_hash(l) != h.hash),
    }
}

fn write_head(dir: &Path, head: &Head) -> Result<()> {
    let tmp = dir.join("calls.head.tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&crate::vault::lock_for(HEAD_PURPOSE, &serde_json::to_vec(head)?)?)?;
    f.sync_all()?;
    std::fs::rename(tmp, dir.join(HEAD))?;
    Ok(())
}

fn ends_torn(f: &mut std::fs::File) -> Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    if f.metadata()?.len() == 0 {
        return Ok(false);
    }
    f.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    f.read_exact(&mut last)?;
    Ok(last != *b"\n")
}

/// Append one event, chained to the line before it. A torn last line (crash mid-write) is
/// skipped when reading. Every process appends under one file lock, so the chain never forks.
pub fn append(dir: &Path, ev: &Event) -> Result<()> {
    use base64::Engine;
    let mut f = std::fs::OpenOptions::new().create(true).read(true).append(true).open(dir.join(FILE))?;
    f.lock()?;
    let head = read_head(dir);
    let prev = last_line(&mut f)?.map_or_else(|| GENESIS.to_owned(), |l| line_hash(&l));
    let (lines, cut) = match &head {
        // The usual case: the log ends where the last append left it. No full read.
        Some(Some(h)) if h.cut.is_none() && h.hash == prev => (h.lines, None),
        _ => {
            let text = std::fs::read_to_string(dir.join(FILE))?;
            let since = head.as_ref().and_then(|h| h.as_ref()).and_then(|h| h.cut.clone());
            (text.lines().count(), since.or_else(|| cut_since(&head, &text).then(now)))
        }
    };
    let ev = Event { prev: Some(prev), ..ev.clone() };
    let line = base64::engine::general_purpose::STANDARD.encode(crate::vault::lock_for(PURPOSE, &serde_json::to_vec(&ev)?)?);
    // A torn line keeps its own line, so it doesn't swallow this one.
    if ends_torn(&mut f)? {
        f.write_all(b"\n")?;
    }
    f.write_all(format!("{line}\n").as_bytes())?;
    f.sync_data()?;
    write_head(dir, &Head { lines: lines + 1, hash: line_hash(&line), cut })?;
    if head.is_none() {
        crate::vault::secret_set(&started(dir), "1").ok(); // no keychain: the head alone still guards the log
    }
    Ok(())
}

/// All events, oldest first. Lines that fail to decode are skipped, not fatal.
pub fn read(dir: &Path) -> Result<Vec<Event>> {
    use base64::Engine;
    let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else { return Ok(vec![]) };
    Ok(text
        .lines()
        .filter_map(|l| base64::engine::general_purpose::STANDARD.decode(l).ok())
        .filter_map(|raw| crate::vault::unlock_for(PURPOSE, &raw).ok())
        .filter_map(|plain| serde_json::from_slice(&plain).ok())
        .collect())
}

/// What `verify` found. `breaks` are 1-based line numbers where the chain does not hold.
#[derive(Debug, Serialize, PartialEq)]
pub struct Integrity {
    pub lines: usize,
    /// Lines written before the chain existed (older SwytchDrive versions).
    pub before_chain: usize,
    pub unreadable: usize,
    pub breaks: Vec<usize>,
    /// Lines are missing from the end, or the whole log was deleted or replaced.
    pub cut: bool,
    /// SHA-256 of the last line: the value a report signs so a cut-off tail shows too.
    pub head: Option<String>,
}

impl Integrity {
    pub fn intact(&self) -> bool {
        self.breaks.is_empty() && !self.cut
    }
}

/// Walk the chain. A line that can't be decrypted is counted, and the next line must still
/// point at it, so a torn line from a crash is not a break but a removed or edited line is.
pub fn verify(dir: &Path) -> Result<Integrity> {
    use base64::Engine;
    // Locked, so the log and its head are read from the same moment.
    let (text, head) = match std::fs::File::open(dir.join(FILE)) {
        Ok(f) => {
            f.lock_shared()?;
            (std::io::read_to_string(&f)?, read_head(dir))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), read_head(dir)),
        Err(e) => return Err(e.into()),
    };
    let mut out = Integrity { lines: 0, before_chain: 0, unreadable: 0, breaks: vec![], cut: cut_since(&head, &text), head: None };
    let mut prev: Option<String> = None;
    let mut chained = false;
    for (i, line) in text.lines().enumerate() {
        out.lines += 1;
        let ev: Option<Event> = base64::engine::general_purpose::STANDARD.decode(line).ok()
            .and_then(|raw| crate::vault::unlock_for(PURPOSE, &raw).ok())
            .and_then(|plain| serde_json::from_slice(&plain).ok());
        match ev {
            None => out.unreadable += 1,
            Some(Event { prev: None, .. }) if !chained => out.before_chain += 1,
            Some(Event { prev: None, .. }) => out.breaks.push(i + 1),
            Some(Event { prev: Some(p), .. }) => {
                let expected = prev.as_ref().map_or_else(|| GENESIS.to_owned(), |l| line_hash(l));
                if p != expected {
                    out.breaks.push(i + 1);
                }
                chained = true;
            }
        }
        prev = Some(line.to_owned());
    }
    out.head = prev.map(|l| line_hash(&l));
    Ok(out)
}

/// Spreadsheet apps run cells that start with these. Prefix a quote so they stay text.
pub fn csv_cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Redacted CSV: every field is an id, a tool name or an outcome.
pub fn to_csv(events: &[Event]) -> String {
    let mut out = String::from("time_utc,actor,tool,target,decision,result,http,ms\n");
    for e in events {
        let code = e.code.map(|c| c.to_string()).unwrap_or_default();
        let row = [e.at.as_str(), &e.actor, &e.tool, e.target.as_deref().unwrap_or(""), &e.decision, &e.result, &code, &e.ms.to_string()];
        out.push_str(&row.map(csv_cell).join(","));
        out.push('\n');
    }
    out
}

/// Redacted JSON Lines: one event per line, the same fields as the CSV.
pub fn to_jsonl(events: &[Event]) -> String {
    events.iter().filter_map(|e| serde_json::to_string(e).ok()).map(|l| l + "\n").collect()
}

/// Seconds since the epoch as RFC 3339 UTC, without a date crate.
pub fn rfc3339(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil-from-days (Howard Hinnant), valid for every date this app will see.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Parse what `rfc3339` writes ("2026-12-13T09:52:08Z") back to seconds since the epoch.
pub fn parse_rfc3339(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() != 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    // Days-from-civil (Howard Hinnant), the inverse of `rfc3339`.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// Seconds since `at` (an `rfc3339` time). None if it can't be read.
pub fn age_secs(at: &str) -> Option<u64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(now.saturating_sub(parse_rfc3339(at)?))
}

pub fn now() -> String {
    rfc3339(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_utc_rfc3339() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339(1_797_155_528), "2026-12-13T09:52:08Z");
        for t in [0, 951_782_400, 1_797_155_528, 4_102_444_799] {
            assert_eq!(parse_rfc3339(&rfc3339(t)), Some(t));
        }
        assert_eq!(parse_rfc3339("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_rfc3339("yesterday"), None);
    }

    #[test]
    fn csv_cells_never_run_as_formulas() {
        assert_eq!(csv_cell("=HYPERLINK(1)"), "\"'=HYPERLINK(1)\"");
        assert_eq!(csv_cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }

    #[test]
    fn log_round_trips_and_skips_torn_lines() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = std::env::temp_dir().join(format!("sd-audit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ev = Event { at: now(), actor: "B".into(), tool: "google-drive.files.copy".into(), target: Some("f1".into()), decision: "ALLOW".into(), result: "Succeeded".into(), code: None, ms: 12, account: None, prev: None };
        append(&dir, &ev).unwrap();
        std::fs::OpenOptions::new().append(true).open(dir.join(FILE)).unwrap().write_all(b"AAAA\n").unwrap();
        append(&dir, &ev).unwrap();
        let back = read(&dir).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].prev.as_deref(), Some(GENESIS));
        let ev = Event { prev: None, ..back[1].clone() };
        let jl = to_jsonl(&[ev.clone(), ev.clone()]);
        assert_eq!(jl.lines().count(), 2);
        assert_eq!(serde_json::from_str::<Event>(jl.lines().next().unwrap()).unwrap(), ev);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_chain_shows_a_removed_or_edited_line_but_not_a_torn_one() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = tempfile::tempdir().unwrap();
        let ev = |t: &str| Event { at: now(), actor: "A".into(), tool: t.into(), target: None, decision: "ALLOW".into(), result: "Succeeded".into(), code: None, ms: 1, account: None, prev: None };
        // A log from before the chain: two old lines, then new ones chain onto them.
        use base64::Engine;
        let old = |e: &Event| base64::engine::general_purpose::STANDARD.encode(crate::vault::lock_v1_for_tests(&serde_json::to_vec(e).unwrap()).unwrap());
        std::fs::write(dir.path().join(FILE), format!("{}\n{}\n", old(&ev("old1")), old(&ev("old2")))).unwrap();
        for t in ["a", "b", "c", "d"] {
            append(dir.path(), &ev(t)).unwrap();
        }
        let ok = verify(dir.path()).unwrap();
        assert_eq!((ok.lines, ok.before_chain, ok.unreadable), (6, 2, 0));
        assert!(ok.intact(), "{ok:?}");
        // A crash leaves a torn line; the next append points at it, so the chain still holds.
        std::fs::OpenOptions::new().append(true).open(dir.path().join(FILE)).unwrap().write_all(b"AAAA\n").unwrap();
        append(dir.path(), &ev("e")).unwrap();
        let torn = verify(dir.path()).unwrap();
        assert!(torn.intact() && torn.unreadable == 1, "{torn:?}");
        assert_ne!(torn.head, ok.head);
        // Remove line 4 ("b"): line 5 no longer points at its neighbour.
        let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        let mut lines: Vec<&str> = text.lines().collect();
        lines.remove(3);
        std::fs::write(dir.path().join(FILE), lines.join("\n") + "\n").unwrap();
        assert_eq!(verify(dir.path()).unwrap().breaks, vec![4]);
        // Swap two lines.
        let mut swapped: Vec<&str> = text.lines().collect();
        swapped.swap(3, 4);
        std::fs::write(dir.path().join(FILE), swapped.join("\n") + "\n").unwrap();
        assert!(!verify(dir.path()).unwrap().intact());
        // No log at all is an empty, intact chain.
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(verify(empty.path()).unwrap(), Integrity { lines: 0, before_chain: 0, unreadable: 0, breaks: vec![], cut: false, head: None });
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
    }

    #[test]
    fn lines_cut_from_the_end_and_a_deleted_log_show_and_stay_shown() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let ev = |t: &str| Event { at: now(), actor: "A".into(), tool: t.into(), target: None, decision: "ALLOW".into(), result: "Succeeded".into(), code: None, ms: 1, account: None, prev: None };
        let filled = || {
            let dir = tempfile::tempdir().unwrap();
            for t in ["a", "b", "c"] {
                append(dir.path(), &ev(t)).unwrap();
            }
            assert!(verify(dir.path()).unwrap().intact());
            dir
        };
        // The last line goes: the chain itself still holds, the head shows it, and so does every
        // check after the next append.
        let dir = filled();
        let log = dir.path().join(FILE);
        let text = std::fs::read_to_string(&log).unwrap();
        let two: String = text.lines().take(2).map(|l| format!("{l}\n")).collect();
        std::fs::write(&log, &two).unwrap();
        let i = verify(dir.path()).unwrap();
        assert!(i.breaks.is_empty() && i.cut && !i.intact(), "{i:?}");
        for t in ["d", "e"] {
            append(dir.path(), &ev(t)).unwrap();
            assert!(verify(dir.path()).unwrap().cut);
        }
        // The log goes, then the log and its head. A fresh start doesn't hide it.
        let dir = filled();
        std::fs::remove_file(dir.path().join(FILE)).unwrap();
        assert!(verify(dir.path()).unwrap().cut);
        std::fs::remove_file(dir.path().join(HEAD)).unwrap();
        assert!(verify(dir.path()).unwrap().cut);
        append(dir.path(), &ev("d")).unwrap();
        assert!(verify(dir.path()).unwrap().cut);
        // A crash after the log write, before the head write: one line more than the head knows.
        let dir = filled();
        let head = std::fs::read(dir.path().join(HEAD)).unwrap();
        append(dir.path(), &ev("d")).unwrap();
        std::fs::write(dir.path().join(HEAD), head).unwrap();
        assert!(verify(dir.path()).unwrap().intact());
        // A crash in the middle of a line: the next event gets its own line and is readable.
        std::fs::OpenOptions::new().append(true).open(dir.path().join(FILE)).unwrap().write_all(b"AAAA").unwrap();
        append(dir.path(), &ev("e")).unwrap();
        assert!(verify(dir.path()).unwrap().intact());
        assert_eq!(read(dir.path()).unwrap().last().unwrap().tool, "e");
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
    }
}
