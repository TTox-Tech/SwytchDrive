//! Data key rotation: `vault::rotate` makes a new key, then `rekey` rewrites every state file
//! this device keeps so the old key protects as little as possible. The audit log is the one
//! exception: its hash chain covers each encrypted line, so rewriting it would break the chain.
//! Its lines keep opening with the retired key, which stays in the keychain.

use crate::vault;
use anyhow::{Context, Result};
use std::path::Path;

/// What `rotate` did, for the CLI and the app.
#[derive(Debug, serde::Serialize, PartialEq)]
pub struct Rotation {
    pub retired: String,
    pub current: String,
    /// State files rewritten with the new key.
    pub rewritten: usize,
}

/// Rotate the data key and rewrite state. Holds the device lease, so no move, scan or other
/// writer runs at the same time.
pub fn rotate(dir: &Path) -> Result<Rotation> {
    let _lease = crate::lease::Lease::take_for(dir, "rotating the data key")?;
    // Read everything first: a file that doesn't open stops the rotation before anything changes.
    let plan = collect(dir)?;
    let (retired, current) = vault::rotate()?;
    let mut rewritten = 0;
    for (path, purpose, kind) in plan {
        let data = std::fs::read(&path)?;
        let out = match kind {
            Kind::Whole => vault::rewrap(&purpose, &data)?,
            Kind::Lines => rewrap_lines(&purpose, &data)?,
        };
        crate::files::write(&path, &out)?;
        rewritten += 1;
    }
    if let Some(job) = crate::job::Job::load(dir)? {
        job.save(dir).context("rewriting the move plan with the new key")?;
        rewritten += 1;
    }
    Ok(Rotation { retired, current, rewritten })
}

enum Kind {
    /// One encrypted blob.
    Whole,
    /// A journal: one base64 encrypted record per line.
    Lines,
}

/// Every file to rewrite with its purpose, checked to open now.
fn collect(dir: &Path) -> Result<Vec<(std::path::PathBuf, String, Kind)>> {
    let mut out = vec![];
    for (name, purpose, kind) in [
        ("scan.sdv", "scan", Kind::Whole),
        ("drive-pairs.sdv", "drive-pairs", Kind::Whole),
        ("studio.sdv", "studio", Kind::Whole),
        (crate::spec::FILE, crate::spec::PURPOSE, Kind::Whole),
        (crate::agent_guard::STARTED, crate::agent_guard::STARTED_PURPOSE, Kind::Whole),
        ("people.sdv", "people", Kind::Whole),
        ("pair-results.sdv", "pair-results", Kind::Whole),
        ("mail.sdv", "mail-job", Kind::Whole),
        ("mail.log", "mail-journal", Kind::Lines),
        ("calls.head", "audit-head", Kind::Whole),
    ] {
        let p = dir.join(name);
        if p.is_file() {
            out.push((p, purpose.to_owned(), kind));
        }
    }
    out.extend(crate::history::sealed(dir).into_iter().map(|(p, purpose)| (p, purpose, Kind::Whole)));
    out.extend(crate::daytona::sealed(dir).into_iter().map(|(p, purpose)| (p, purpose, Kind::Whole)));
    if let Ok(owners) = std::fs::read_dir(dir.join("chats")) {
        for owner in owners.flatten().filter(|o| o.path().is_dir()) {
            for f in std::fs::read_dir(owner.path())?.flatten() {
                let p = f.path();
                if p.extension().is_some_and(|e| e == "sdv") {
                    let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
                    out.push((p, format!("chat:{id}"), Kind::Whole));
                }
            }
        }
    }
    for (path, purpose, kind) in &out {
        let data = std::fs::read(path)?;
        let ok = match kind {
            Kind::Whole => vault::unlock_for(purpose, &data).map(drop),
            Kind::Lines => rewrap_lines(purpose, &data).map(drop),
        };
        ok.with_context(|| format!("{} doesn't open, so the key was not rotated", path.display()))?;
    }
    Ok(out)
}

/// A journal's complete lines, each re-encrypted. A torn last line (from a crash) is dropped,
/// as reading it would.
fn rewrap_lines(purpose: &str, data: &[u8]) -> Result<Vec<u8>> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut out = vec![];
    for line in String::from_utf8_lossy(data).lines() {
        let Ok(raw) = b64.decode(line) else { break };
        let Ok(fresh) = vault::rewrap(purpose, &raw) else { break };
        out.extend_from_slice(b64.encode(fresh).as_bytes());
        out.push(b'\n');
    }
    Ok(out)
}

/// Write next to the file, then rename over it, so a crash leaves the old or the new file.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_rewrites_state_with_the_new_key_and_everything_still_opens() {
        let _env = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let home = tempfile::tempdir().unwrap();
        std::env::set_var("SWYTCHDRIVE_HOME", home.path());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "rotate me");
        vault::forget_keys();
        let dir = home.path();
        let key_of = |p: &Path| std::fs::read(p).unwrap()[4..12].to_vec();

        std::fs::write(dir.join("scan.sdv"), vault::lock_for("scan", b"[]").unwrap()).unwrap();
        // An older file and a chat, both in the formats earlier versions wrote.
        std::fs::write(dir.join("studio.sdv"), vault::lock_v1_for_tests(b"{}").unwrap()).unwrap();
        std::fs::create_dir_all(dir.join("chats/owner1")).unwrap();
        std::fs::write(dir.join("chats/owner1/c1.sdv"), vault::lock_for("chat:c1", b"chat").unwrap()).unwrap();
        use base64::Engine;
        let line = |s: &[u8]| base64::engine::general_purpose::STANDARD.encode(vault::lock_for("mail-journal", s).unwrap());
        std::fs::write(dir.join("mail.log"), format!("{}\n{}\nTORN", line(b"one"), line(b"two"))).unwrap();
        crate::audit::append(dir, &crate::audit::Event { at: crate::audit::now(), actor: "A".into(), tool: "t".into(), target: None, decision: "ALLOW".into(), result: "ok".into(), code: None, ms: 1, account: None, prev: None }).unwrap();
        let old = key_of(&dir.join("scan.sdv"));

        let r = rotate(dir).unwrap();
        assert_eq!(r.rewritten, 5);
        assert_ne!(r.retired, r.current);
        vault::forget_keys();
        assert_ne!(key_of(&dir.join("scan.sdv")), old);
        assert_eq!(&std::fs::read(dir.join("studio.sdv")).unwrap()[..4], b"SDV2");
        assert_eq!(vault::unlock_for("scan", &std::fs::read(dir.join("scan.sdv")).unwrap()).unwrap(), b"[]");
        assert_eq!(vault::unlock_for("chat:c1", &std::fs::read(dir.join("chats/owner1/c1.sdv")).unwrap()).unwrap(), b"chat");
        assert_eq!(std::fs::read_to_string(dir.join("mail.log")).unwrap().lines().count(), 2, "the torn line is dropped");
        // The audit log is untouched and still verifies and reads with the retired key.
        assert!(crate::audit::verify(dir).unwrap().intact());
        assert_eq!(crate::audit::read(dir).unwrap().len(), 1);

        // A file that doesn't open stops the next rotation before the key changes.
        std::fs::write(dir.join("drive-pairs.sdv"), b"SDV2 broken").unwrap();
        let before = vault::key_id_hex().unwrap();
        assert!(rotate(dir).is_err());
        assert_eq!(vault::key_id_hex().unwrap(), before);

        vault::forget_keys();
        std::env::remove_var("SWYTCHDRIVE_HOME");
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
    }
}
