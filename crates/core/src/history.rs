//! Whose history this is (F-190). Moves and Swytchcode calls are kept per Swytchcode account, so
//! a person sees their own past moves and not those of whoever used this computer before.
//!
//! `<data>/account` holds a hash of the account in use, the same one chats are filed under.
//! `<data>/moves/<account>/<id>.sdv` is a past move, `<id>.head.sdv` its line in the list. Both
//! are encrypted. This sorts records for the window; it does not guard them from someone who
//! can use this computer account and its keychain.

use crate::job::{Job, Progress, Status};
use crate::mail::MailJob;
use crate::files::write;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const ACCOUNT: &str = "account";
pub const DIR: &str = "moves";
/// The specs put away beside the moves, by name.
const SPEC: &str = "spec-";
/// Moves from before accounts were recorded. Shown to everyone, and labelled.
const UNRECORDED: &str = "unrecorded";

/// The account in use, or None before the first sign-in was seen.
pub fn current(dir: &Path) -> Option<String> {
    let s = std::fs::read_to_string(dir.join(ACCOUNT)).ok()?;
    plain(&s).then_some(s)
}

/// Ids and account hashes become file names.
fn plain(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Whether a record belongs in this account's history: its own, or one that names no account.
pub fn mine(record: Option<&str>, current: Option<&str>) -> bool {
    record.is_none() || record == current
}

/// `account` is in use from now on. Another account's move, scan and spec are put away first.
/// The caller holds the lease.
pub fn switch_to(dir: &Path, account: &str) -> Result<()> {
    ensure!(plain(account), "not an account hash");
    let before = current(dir);
    if before.as_deref() == Some(account) {
        return Ok(());
    }
    if before.is_some() {
        put_away(dir)?;
    }
    write(&dir.join(ACCOUNT), account.as_bytes())
}

/// A past move's line in the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Past {
    pub id: String,
    pub source: String,
    pub dest: String,
    /// When it last did something, RFC 3339.
    pub at: String,
    pub resumable: bool,
    /// What was ticked, by name.
    pub names: Vec<String>,
    pub progress: Progress,
    /// False for a move from before accounts were recorded.
    pub recorded: bool,
    /// A Gmail move. `names` then holds its search, if it had one.
    #[serde(default)]
    pub mail: bool,
}

impl Past {
    pub fn of(job: &Job) -> Past {
        let at = job.finished_at.or_else(|| job.entries.iter().filter_map(|e| e.copied_at).max());
        Past {
            id: job.id.clone(),
            source: job.source_email.clone(),
            dest: job.dest_email.clone(),
            at: at.map_or_else(crate::audit::now, crate::audit::rfc3339),
            resumable: job.needs_resume(),
            names: crate::summary::of_job(job).into_iter().filter(|g| g.items > g.skipped).map(|g| g.name).collect(),
            progress: job.progress(),
            recorded: job.account.is_some(),
            mail: false,
        }
    }

    pub fn of_mail(job: &MailJob, at: Option<u64>) -> Past {
        let p = job.progress();
        Past {
            id: job.id.clone(),
            source: job.source_email.clone(),
            dest: job.dest_email.clone(),
            at: at.map_or_else(crate::audit::now, crate::audit::rfc3339),
            resumable: job.half_done(),
            names: Some(job.query.clone()).filter(|q| !q.is_empty()).into_iter().collect(),
            progress: Progress { done: p.done, total: p.total - p.skipped, failed: p.failed, waiting: p.unsure, ..Default::default() },
            recorded: job.account.is_some(),
            mail: true,
        }
    }
}

/// Whether a move did anything, so it is history and not only a draft.
pub fn begun(job: &Job) -> bool {
    job.needs_resume() || job.finished_at.is_some() || job.entries.iter().any(|e| e.tries > 0 && e.status != Status::Skipped)
}

fn folder(dir: &Path, account: Option<&str>) -> PathBuf {
    dir.join(DIR).join(account.unwrap_or(UNRECORDED))
}

/// Keep a copy of a move in its account's history.
pub fn keep(dir: &Path, job: &Job) -> Result<()> {
    ensure!(plain(&job.id) && job.account.as_deref().is_none_or(plain), "not a move id");
    let to = folder(dir, job.account.as_deref());
    std::fs::create_dir_all(&to)?;
    let seal = |purpose: String, v: Vec<u8>| crate::vault::lock_for(&purpose, &v);
    // The list line last: a move in the list can always be opened.
    write(&to.join(format!("{}.sdv", job.id)), &seal(format!("move:{}", job.id), serde_json::to_vec(job)?)?)?;
    write(&to.join(format!("{}.head.sdv", job.id)), &seal(format!("move:{}.head", job.id), serde_json::to_vec(&Past::of(job))?)?)
}

/// The same for a Gmail move: its list of messages and where each one stands, never their text.
pub fn keep_mail(dir: &Path, job: &MailJob) -> Result<()> {
    ensure!(plain(&job.id) && job.account.as_deref().is_none_or(plain), "not a move id");
    let to = folder(dir, job.account.as_deref());
    std::fs::create_dir_all(&to)?;
    crate::files::save_sealed(&to.join(format!("{}.mail.sdv", job.id)), &format!("move:{}.mail", job.id), job)?;
    let line = Past::of_mail(job, MailJob::last_at(dir));
    crate::files::save_sealed(&to.join(format!("{}.head.sdv", job.id)), &format!("move:{}.head", job.id), &line)
}

fn put_mail_away(dir: &Path) -> Result<()> {
    match MailJob::load(dir) {
        Ok(Some(job)) if job.begun() => keep_mail(dir, &job)?,
        Ok(_) => {}
        // As with a Drive move: out of the way, but not gone.
        Err(_) => std::fs::rename(MailJob::path(dir), dir.join(format!("mail-unreadable-{}.sdv", crate::audit::now().replace(':', ""))))?,
    }
    MailJob::remove(dir)
}

/// Start with nothing planned: the Drive and Gmail moves go to history if they began, the spec
/// beside them, and the scan is dropped. The caller holds the lease.
pub fn put_away(dir: &Path) -> Result<()> {
    let job = Job::load(dir).unwrap_or_else(|_| {
        // It can't be shown or resumed. Out of the way, but not gone.
        let _ = std::fs::rename(Job::path(dir), dir.join(format!("job-unreadable-{}.db", crate::audit::now().replace(':', ""))));
        None
    });
    let account = job.as_ref().and_then(|j| j.account.clone()).or_else(|| current(dir));
    if let Some(job) = &job {
        if begun(job) {
            keep(dir, job)?;
        }
        std::fs::remove_file(Job::path(dir))?;
    }
    // Loading seals a spec from before F-217. One that doesn't load is put away as it is, under a
    // name the data key's rotation leaves alone.
    let good = crate::spec::load(dir).is_ok();
    for (spec, kind) in [(crate::spec::path(dir), if good { "sdv" } else { "unreadable" }), (dir.join(crate::spec::PLAIN), "json")] {
        if spec.is_file() {
            let to = folder(dir, account.as_deref());
            std::fs::create_dir_all(&to)?;
            std::fs::rename(spec, to.join(format!("{SPEC}{}.{kind}", crate::audit::now().replace(':', ""))))?;
        }
    }
    put_mail_away(dir)?;
    crate::files::remove(&dir.join(crate::SCAN))
}

/// This account's past moves, newest first, then the ones that name no account.
pub fn list(dir: &Path) -> Vec<Past> {
    let read = |account: Option<&str>| {
        let files = std::fs::read_dir(folder(dir, account)).into_iter().flatten().flatten();
        let mut found: Vec<Past> = files.filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let purpose = format!("move:{}", name.strip_suffix(".sdv").filter(|s| s.ends_with(".head"))?);
            serde_json::from_slice(&crate::vault::unlock_for(&purpose, &std::fs::read(f.path()).ok()?).ok()?).ok()
        }).collect();
        found.sort_by(|a, b| b.at.cmp(&a.at));
        found
    };
    let mut all = current(dir).map_or_else(Vec::new, |a| read(Some(&a)));
    all.extend(read(None));
    all
}

fn find(dir: &Path, id: &str, kind: &str) -> Result<PathBuf> {
    ensure!(plain(id), "not a move id");
    [current(dir), None].iter().map(|a| folder(dir, a.as_deref()).join(format!("{id}{kind}.sdv"))).find(|p| p.is_file())
        .context("That move is not in this account's history.")
}

/// One past move of this account.
pub fn open(dir: &Path, id: &str) -> Result<Job> {
    let data = std::fs::read(find(dir, id, "")?)?;
    Ok(serde_json::from_slice(&crate::vault::unlock_for(&format!("move:{id}"), &data)?)?)
}

/// Make an unfinished past move the current one again. The current one goes to history.
pub fn resume(dir: &Path, id: &str) -> Result<()> {
    let _lease = crate::lease::Lease::take_for(dir, "opening an earlier move")?;
    if let Ok(path) = find(dir, id, ".mail") {
        let job: MailJob = crate::files::load_sealed(&path, &format!("move:{id}.mail"))?.context("That move is gone.")?;
        ensure!(job.half_done(), "That move is finished.");
        job.save(dir)?;
        crate::files::remove(&path.with_file_name(format!("{id}.head.sdv")))?;
        return crate::files::remove(&path);
    }
    let (path, job) = (find(dir, id, "")?, open(dir, id)?);
    ensure!(job.needs_resume(), "That move is finished.");
    job.save(dir)?;
    std::fs::remove_file(path.with_extension("head.sdv"))?;
    std::fs::remove_file(path)?;
    Ok(())
}

/// Every encrypted file here with its purpose, for a new data key.
pub fn sealed(dir: &Path) -> Vec<(PathBuf, String)> {
    let accounts = std::fs::read_dir(dir.join(DIR)).into_iter().flatten().flatten();
    accounts.flat_map(|a| std::fs::read_dir(a.path()).into_iter().flatten().flatten())
        .filter_map(|f| {
            let name = f.file_name();
            let id = name.to_str()?.strip_suffix(".sdv")?;
            Some((f.path(), if id.starts_with(SPEC) { crate::spec::PURPOSE.to_owned() } else { format!("move:{id}") }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Action, Mode, Plan, PlanItem};

    fn a_job(dir: &Path, begun: bool) -> Job {
        let item = crate::drive::Item { id: "f1".into(), name: "a.txt".into(), mime: "text/plain".into(), parents: vec![], bytes: 1, md5: None, owned_by_me: true, can_copy: true, modified: None, permission_ids: None, ..Default::default() };
        let mut job = Job::new(&Plan { mode: Mode::Copy, items: vec![PlanItem { item, action: Action::Copy, path: "Work/a.txt".into() }] }, "a@x", "b@x");
        job.account = current(dir);
        if begun {
            job.dest_root = Some("root".into());
            job.entries[0].tries = 1;
        }
        job.save(dir).unwrap();
        job
    }

    #[test]
    fn each_account_sees_its_own_past_moves() {
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let home = tempfile::tempdir().unwrap();
        std::env::set_var("SWYTCHDRIVE_HOME", home.path());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "history");
        crate::vault::forget_keys();
        let dir = home.path();
        let ids = || list(dir).into_iter().map(|p| p.id).collect::<Vec<_>>();

        // A move from before accounts were recorded belongs to nobody in particular.
        let old = a_job(dir, true);
        switch_to(dir, "aaa").unwrap();
        assert!(Job::load(dir).unwrap().is_some(), "the first account seen keeps what is open");
        // A new plan replaces it: a begun move goes to history, a draft does not.
        let draft = a_job(dir, false);
        let mine_ = a_job(dir, true);
        assert_eq!(ids(), [old.id.as_str()]);
        assert!(!list(dir)[0].recorded);

        std::fs::write(dir.join(crate::SCAN), "x").unwrap();
        std::fs::write(crate::spec::path(dir), "{}").unwrap();
        switch_to(dir, "bbb").unwrap();
        assert!(Job::load(dir).unwrap().is_none() && !dir.join(crate::SCAN).exists() && !crate::spec::path(dir).exists());
        assert_eq!(ids(), [old.id.as_str()], "another account's move is not listed");
        assert!(open(dir, &mine_.id).is_err() && resume(dir, &mine_.id).is_err());
        assert!(open(dir, "../aaa/x").is_err());

        // Back again: listed, opens with a new data key, and can be taken up again.
        switch_to(dir, "aaa").unwrap();
        assert_eq!(ids(), [mine_.id.as_str(), old.id.as_str()]);
        assert!(!ids().contains(&draft.id));
        crate::keys::rotate(dir).unwrap();
        assert_eq!(list(dir)[0].names, ["a.txt"]);
        resume(dir, &mine_.id).unwrap();
        assert_eq!(Job::load(dir).unwrap().unwrap().id, mine_.id);
        assert_eq!(ids(), [old.id.as_str()]);

        // Gmail moves too: a new one keeps the last, Start fresh puts it away, and it resumes.
        let mail = |sent: bool| {
            let mut m = MailJob::new(vec!["m1".into(), "m2".into()], "label:work", "a@x", "b@x");
            m.account = current(dir);
            if sent {
                m.entries[0].status = crate::mail::MailStatus::Imported;
            }
            m.save(dir).unwrap();
            m.id
        };
        let first = mail(true);
        mail(false);
        let line = list(dir).into_iter().find(|p| p.id == first).unwrap();
        assert!(line.mail && line.resumable && line.names == ["label:work"] && (line.progress.done, line.progress.total) == (1, 2));
        crate::keys::rotate(dir).unwrap();
        resume(dir, &first).unwrap();
        assert_eq!(MailJob::load(dir).unwrap().unwrap().id, first);
        assert!(!ids().contains(&first), "a draft was replaced and the move is current again");
        switch_to(dir, "bbb").unwrap();
        assert!(MailJob::load(dir).unwrap().is_none() && !ids().contains(&first) && resume(dir, &first).is_err());
        switch_to(dir, "aaa").unwrap();
        assert!(ids().contains(&first));

        // A plan that no longer opens does not block Start fresh, and is not deleted.
        std::fs::write(Job::path(dir), "not a database").unwrap();
        put_away(dir).unwrap();
        assert!(!Job::path(dir).exists() && std::fs::read_dir(dir).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with("job-unreadable-")));

        assert!(mine(None, Some("aaa")) && mine(Some("aaa"), Some("aaa")) && !mine(Some("bbb"), Some("aaa")) && !mine(Some("bbb"), None));
        std::env::remove_var("SWYTCHDRIVE_HOME");
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        crate::vault::forget_keys();
    }
}
