//! The local app log (gap BE-12): what went wrong and when, for support, with nothing personal
//! in it. Lines are redacted before they reach the disk: email addresses, key- and token-shaped
//! words, Google-style ids and the home folder are replaced, so a log can be attached to a bug
//! report as it is. Callers log their own messages, never file names or request bodies.
//!
//! Each line carries a short mark of the Swytchcode account in use, so `tail` can leave out what
//! belongs to another account (F-228).
//!
//! `<data>/logs/swytchdrive.log`, 0600 in a 0700 folder, rotated at 1 MiB with three older
//! files kept (`.1` newest). `SWYTCHDRIVE_LOG=off` turns it off. Logging never fails a caller.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const FILE: &str = "swytchdrive.log";
const DIR: &str = "logs";
const ROTATE_AT: u64 = 1 << 20;
const KEEP: usize = 3;
/// One line never grows past this, so a huge error message cannot fill the file at once.
const LINE_MAX: usize = 2000;

struct Log {
    dir: PathBuf,
    source: &'static str,
}

static LOG: OnceLock<Mutex<Option<Log>>> = OnceLock::new();
static SOURCE: OnceLock<&'static str> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Log>> {
    LOG.get_or_init(|| Mutex::new(None))
}

/// Name the process in every line (`cli`, `app`, `mcp`, `bg`). Call once, early.
pub fn set_source(source: &'static str) {
    let _ = SOURCE.set(source);
}

/// Start logging under `data`. Called by `Ctx::open`; later calls keep the first folder.
pub fn init(data: &Path) {
    if off() {
        return;
    }
    let mut g = slot().lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(Log { dir: data.join(DIR), source: SOURCE.get().copied().unwrap_or("core") });
        drop(g);
        install_panic_hook();
    }
}

fn off() -> bool {
    std::env::var("SWYTCHDRIVE_LOG").is_ok_and(|v| v.eq_ignore_ascii_case("off"))
}

pub fn info(msg: impl AsRef<str>) {
    write("INFO", msg.as_ref());
}
pub fn warn(msg: impl AsRef<str>) {
    write("WARN", msg.as_ref());
}
pub fn error(msg: impl AsRef<str>) {
    write("ERROR", msg.as_ref());
}

fn write(level: &str, msg: &str) {
    let g = slot().lock().unwrap_or_else(|e| e.into_inner());
    let Some(log) = g.as_ref() else { return };
    let data = log.dir.parent().unwrap_or(&log.dir);
    let whose = mark(data).map(|m| format!(" {m}")).unwrap_or_default();
    let mut line = format!("{} {level} {}{whose} {}", crate::audit::now(), log.source, clean(msg));
    if line.len() > LINE_MAX {
        let mut cut = LINE_MAX;
        while !line.is_char_boundary(cut) {
            cut -= 1;
        }
        line.truncate(cut);
        line.push('…');
    }
    // Several processes share the file: append whole lines and rotate under a file lock.
    let _ = append(&log.dir, &line);
}

fn append(dir: &Path, line: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    crate::restrict(dir);
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(".lock"))?;
    lock.lock()?;
    let path = dir.join(FILE);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() >= ROTATE_AT) {
        for n in (1..KEEP).rev() {
            let _ = std::fs::rename(dir.join(format!("{FILE}.{n}")), dir.join(format!("{FILE}.{}", n + 1)));
        }
        std::fs::rename(&path, dir.join(format!("{FILE}.1")))?;
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&path)?;
    f.write_all(format!("{line}\n").as_bytes())
}

/// The account in use as it stands in a line: `@` and the start of its hash.
fn mark(data: &Path) -> Option<String> {
    crate::history::current(data).map(|a| format!("@{}", &a[..a.len().min(8)]))
}

/// The mark in a line: its fourth word, as `write` puts it there.
fn marked(line: &str) -> Option<&str> {
    line.split(' ').nth(3).filter(|w| w.len() > 1 && w.starts_with('@') && w[1..].bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The last `n` lines, oldest first, and how many lines belong to other accounts. Those are left
/// out unless `all`.
pub fn tail_of(data: &Path, n: usize, all: bool) -> (Vec<String>, usize) {
    let lines = tail(data, usize::MAX);
    let now = mark(data);
    let (mut mine, others): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| all || crate::history::mine(marked(l), now.as_deref()));
    let skip = mine.len().saturating_sub(n);
    (mine.split_off(skip), others.len())
}

/// The last `n` lines of every account, oldest first, across the current file and the newest rotated one.
/// Read back through the same redaction, in case a line came from an older version.
pub fn tail(data: &Path, n: usize) -> Vec<String> {
    let dir = data.join(DIR);
    let mut lines: Vec<String> = Vec::new();
    for name in [format!("{FILE}.1"), FILE.to_string()] {
        if let Ok(text) = std::fs::read_to_string(dir.join(name)) {
            lines.extend(text.lines().map(clean));
        }
    }
    let skip = lines.len().saturating_sub(n);
    lines.split_off(skip)
}

pub fn dir(data: &Path) -> PathBuf {
    data.join(DIR)
}

fn install_panic_hook() {
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
        let what = info.payload().downcast_ref::<&str>().map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        error(format!("panic{at}: {what}"));
        earlier(info);
    }));
}

/// Remove what must not be in a log: addresses, keys and tokens, ids, the home folder.
pub fn clean(text: &str) -> String {
    let home = std::env::var("HOME").ok().filter(|h| h.len() > 1);
    let text = match &home {
        Some(h) => text.replace(h.as_str(), "~"),
        None => text.to_string(),
    };
    let (text, _) = crate::redact::redact(&text);
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut String| {
        out.push_str(&scrub(w));
        w.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || "@._-+%=/".contains(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(if c == '\n' || c == '\r' { ' ' } else { c });
        }
    }
    flush(&mut word, &mut out);
    out
}

fn scrub(w: &str) -> String {
    let core = w.trim_end_matches(['.', ',']);
    let tail = &w[core.len()..];
    if core.contains('@') && core.split('@').nth(1).is_some_and(|d| d.contains('.')) {
        return format!("<email>{tail}");
    }
    // Bearer and OAuth tokens (ya29.…, 1//…) and anything long, mixed and opaque: Drive file
    // ids are 25 to 44 such characters. Our own short codes (E-109, F-158) and words stay.
    let opaque = core.len() >= 24
        && core.bytes().any(|b| b.is_ascii_digit())
        && core.bytes().any(|b| b.is_ascii_alphabetic())
        && !core.contains('/') || core.starts_with("ya29.") || core.starts_with("1//");
    if opaque {
        return format!("<id>{tail}");
    }
    w.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_lose_addresses_keys_ids_and_the_home_folder() {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home/someone".into());
        let msg = format!(
            "copy of 1AbCdEfGhIjKlMnOpQrStUvWxYz0123456 for ana.lima@example.com failed: Google returned HTTP 404 (E-109). \
             token ya29.a0AfH6SMBxyz key AKIAIOSFODNN7EXAMPLE in {home}/.config/x\nsecond line"
        );
        let out = clean(&msg);
        for gone in ["1AbCdEfGhIjKlMnOpQrStUvWxYz0123456", "ana.lima", "example.com", "ya29.a0AfH6SMBxyz", "AKIAIOSFODNN7EXAMPLE", home.as_str(), "\n"] {
            assert!(!out.contains(gone), "{gone} left in {out}");
        }
        for kept in ["HTTP 404", "E-109", "<email>", "<id>", "~/.config/x", "second line"] {
            assert!(out.contains(kept), "{kept} missing from {out}");
        }
    }

    #[test]
    fn another_accounts_lines_are_left_out_and_counted() {
        let home = tempfile::tempdir().unwrap();
        let data = home.path();
        let add = |whose: &str, msg: &str| append(&data.join(DIR), &format!("2026-12-22T10:00:00Z WARN app{whose} {msg}")).unwrap();
        add("", "from before");
        crate::history::switch_to(data, "aaaabbbbcccc").unwrap();
        add(&format!(" {}", mark(data).unwrap()), "mine");
        add(" @ddddeeee", "theirs");
        let (lines, others) = tail_of(data, 50, false);
        assert_eq!((lines.len(), others), (2, 1), "{lines:?}");
        assert!(lines[1].ends_with("@aaaabbbb mine"), "{lines:?}");
        assert_eq!(tail_of(data, 1, true).0, tail(data, 1));
    }

    #[test]
    fn the_log_rotates_and_keeps_three_older_files() {
        let dir = std::env::temp_dir().join(format!("sd-log-{}", crate::job::Job::new(&crate::plan::Plan { mode: crate::plan::Mode::Copy, items: vec![] }, "a", "b").id));
        let line = "x".repeat(1000);
        for _ in 0..(5 * ROTATE_AT as usize / 1000) {
            append(&dir, &line).unwrap();
        }
        let names: Vec<_> = (1..=KEEP + 1).map(|n| dir.join(format!("{FILE}.{n}")).exists()).collect();
        assert_eq!(names, vec![true, true, true, false]);
        assert!(std::fs::metadata(dir.join(FILE)).unwrap().len() < ROTATE_AT);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
