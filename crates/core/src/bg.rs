//! Background tasks for long agent work (scan, verify).
//!
//! An agent tool used to run a whole Drive scan inside one chat request, so a big Drive timed
//! out the chat while the scan went on unseen. Now the tool starts a task and returns its id at
//! once; the agent (or the person) checks `job_status` until it is done.
//!
//! A task runs in its own detached process (`<this binary> bg-run <id>`), so it survives the
//! agent's tool server being restarted. Its state is one small JSON file in `<data>/bg/` holding
//! counts only, never file names. A task whose process is gone without finishing shows as
//! interrupted; scan and verify are safe to run again.

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const DIR: &str = "bg";
/// Finished tasks older than this are removed when a new one starts.
const KEEP_SECS: u64 = 7 * 86_400;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Scan,
    Verify,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Scan => "scanning the source for the agent",
            Kind::Verify => "verifying the copy for the agent",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    Done,
    Failed,
    Cancelled,
    /// The process ended without saying how (crash, reboot, killed from outside).
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Task {
    pub id: String,
    pub kind: Kind,
    pub state: State,
    pub started: String,
    pub updated: String,
    /// Process running it; 0 until it has started.
    pub pid: u32,
    /// Items listed or checked so far.
    pub seen: u64,
    /// Counts only (no names): scan_id, items, files, bytes; or verified, total, failed.
    pub result: Option<Value>,
    pub error: Option<String>,
}

fn dir(data: &Path) -> PathBuf {
    data.join(DIR)
}

fn path(data: &Path, id: &str) -> Result<PathBuf> {
    ensure!(!id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "Unknown job id.");
    Ok(dir(data).join(format!("{id}.json")))
}

impl Task {
    pub fn load(data: &Path, id: &str) -> Result<Task> {
        let p = path(data, id)?;
        let b = std::fs::read(&p).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => anyhow::anyhow!("Unknown job id."),
            _ => e.into(),
        })?;
        let mut t: Task = serde_json::from_slice(&b).context("Unreadable job file.")?;
        if t.state == State::Running && t.pid != 0 && !alive(t.pid, &t.id) {
            t.state = State::Interrupted;
            t.error = Some("The process running this job stopped before it finished. Start it again.".into());
        }
        Ok(t)
    }

    fn save(&self, data: &Path) -> Result<()> {
        std::fs::create_dir_all(dir(data))?;
        let p = path(data, &self.id)?;
        // Each writer gets its own temp file. With one shared name, the worker and the tool server
        // could truncate it under each other and rename an empty file into place (F-104).
        let tmp = p.with_file_name(format!("{}.{}.tmp", self.id, new_id()));
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        std::io::Write::write_all(&mut o.open(&tmp)?, &serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, p)?;
        Ok(())
    }

    pub fn elapsed_secs(&self) -> u64 {
        crate::audit::age_secs(&self.started).unwrap_or(0)
    }

    /// What an agent or a screen needs: no names, no paths.
    pub fn view(&self) -> Value {
        serde_json::json!({
            "job_id": self.id, "kind": self.kind, "state": self.state, "seen": self.seen,
            "elapsed_s": self.elapsed_secs(), "result": self.result, "error": self.error,
        })
    }
}

/// Held while a task is read, changed and written back. The worker, the app and the tool server
/// all write the same file: without this, a slow writer puts back a state another one has already
/// moved past, and a finished job shows as running again (F-177).
fn locked(data: &Path) -> Result<std::fs::File> {
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(data.join("bg.lock"))?;
    f.lock()?;
    Ok(f)
}

/// Every task, newest first.
pub fn list(data: &Path) -> Vec<Task> {
    let mut out: Vec<Task> = std::fs::read_dir(dir(data))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Task::load(data, name.strip_suffix(".json")?).ok()
        })
        .collect();
    out.sort_by(|a, b| b.started.cmp(&a.started).then(b.id.cmp(&a.id)));
    out
}

/// Start `kind`, or return the one of that kind still running. `spawn(id)` starts the worker
/// process and returns its pid.
pub fn start(data: &Path, kind: Kind, spawn: impl FnOnce(&str) -> Result<u32>) -> Result<Task> {
    if let Some(t) = list(data).into_iter().find(|t| t.kind == kind && t.state == State::Running) {
        return Ok(t);
    }
    prune(data);
    let now = crate::audit::now();
    let mut t = Task { id: new_id(), kind, state: State::Running, started: now.clone(), updated: now, pid: 0, seen: 0, result: None, error: None };
    t.save(data)?;
    match spawn(&t.id) {
        Ok(pid) => {
            // The worker may already have written its own pid and progress, or have finished.
            let _lock = locked(data)?;
            let mut latest = Task::load(data, &t.id).unwrap_or(t);
            if latest.pid == 0 {
                latest.pid = pid;
                latest.save(data)?;
            }
            Ok(latest)
        }
        Err(e) => {
            t.state = State::Failed;
            t.error = Some(format!("Could not start: {e:#}"));
            t.save(data)?;
            Err(e)
        }
    }
}

/// Run task `id` in this process: `work` gets a progress callback and returns the result.
/// Records Done or Failed. Called by the worker process (`bg-run`).
pub fn run(data: &Path, id: &str, work: impl FnOnce(&Task, &mut dyn FnMut(u64)) -> Result<Value>) -> Result<()> {
    let lock = locked(data)?;
    let mut t = Task::load(data, id)?;
    ensure!(t.state == State::Running || t.state == State::Interrupted, "This job already ended.");
    t.state = State::Running;
    t.pid = std::process::id();
    t.updated = crate::audit::now();
    t.save(data)?;
    drop(lock);
    let mut last = std::time::Instant::now();
    let snapshot = t.clone();
    let out = {
        let mut progress = |seen: u64| {
            // A few writes a second at most: progress, not a log.
            if last.elapsed() >= std::time::Duration::from_millis(500) {
                last = std::time::Instant::now();
                let _lock = locked(data);
                if let Ok(mut cur) = Task::load(data, id) {
                    if cur.state == State::Running {
                        cur.seen = seen;
                        cur.updated = crate::audit::now();
                        let _ = cur.save(data);
                    }
                }
            }
        };
        work(&snapshot, &mut progress)
    };
    let _lock = locked(data)?;
    let mut t = Task::load(data, id).unwrap_or(t);
    if t.state == State::Cancelled {
        return Ok(());
    }
    t.updated = crate::audit::now();
    match out {
        Ok(v) => {
            t.state = State::Done;
            if let Some(n) = v.get("items").or_else(|| v.get("total")).and_then(Value::as_u64) {
                t.seen = n;
            }
            t.result = Some(v);
        }
        Err(e) => {
            t.state = State::Failed;
            t.error = Some(format!("{e:#}"));
        }
    }
    t.save(data)
}

/// Stop a running task. Scan and verify only read Google, and verify saves through the job
/// journal, so stopping one mid-way loses nothing.
pub fn cancel(data: &Path, id: &str) -> Result<Task> {
    let lock = locked(data)?;
    let mut t = Task::load(data, id)?;
    if t.state != State::Running {
        return Ok(t);
    }
    t.state = State::Cancelled;
    t.updated = crate::audit::now();
    t.error = Some("Cancelled.".into());
    t.save(data)?;
    drop(lock);
    if t.pid != 0 && t.pid != std::process::id() && alive(t.pid, &t.id) {
        kill(t.pid)?;
    }
    Ok(t)
}

/// Wait up to `max` for a running task to end, so an agent polls a few times, not hundreds.
pub fn wait(data: &Path, id: &str, max: std::time::Duration) -> Result<Task> {
    let until = std::time::Instant::now() + max;
    loop {
        let t = Task::load(data, id)?;
        if t.state != State::Running || std::time::Instant::now() >= until {
            return Ok(t);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// Spawn `<this binary> bg-run <id>` detached: its own process group, no terminal, no pipes.
pub fn spawn_self(id: &str) -> Result<u32> {
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().context("cannot find this program")?;
    let mut c = Command::new(exe);
    c.args(["bg-run", id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let child = c.spawn().context("cannot start the background job")?;
    Ok(child.id())
}

fn prune(data: &Path) {
    for t in list(data) {
        if t.state != State::Running && t.elapsed_secs() > KEEP_SECS {
            if let Ok(p) = path(data, &t.id) {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

fn new_id() -> String {
    use rand_core::RngCore;
    let mut b = [0u8; 6];
    rand_core::OsRng.fill_bytes(&mut b);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{t:x}-{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

/// Is `pid` still the worker for task `id`? Checks the command line where the OS shows it, so a
/// reused pid is not mistaken for our worker.
fn alive(pid: u32, id: &str) -> bool {
    if pid == std::process::id() {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        match std::fs::read(format!("/proc/{pid}/cmdline")) {
            Ok(b) => {
                // A zombie has an empty command line: it has finished.
                !b.is_empty() && String::from_utf8_lossy(&b).contains(id)
            }
            Err(_) => false,
        }
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let _ = id;
        std::process::Command::new("kill").args(["-0", &pid.to_string()]).status().is_ok_and(|s| s.success())
    }
    #[cfg(windows)]
    {
        let _ = id;
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
    }
}

fn kill(pid: u32) -> Result<()> {
    #[cfg(unix)]
    let st = std::process::Command::new("kill").args(["-TERM", "--", &format!("-{pid}")]).status();
    #[cfg(windows)]
    let st = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).status();
    match st {
        Ok(s) if s.success() => Ok(()),
        Ok(_) | Err(_) => bail!("Could not stop the background job (process {pid})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_task_runs_reports_and_finishes() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().to_owned();
        let t = start(&data, Kind::Scan, |id| {
            let (data, id) = (data.clone(), id.to_owned());
            std::thread::spawn(move || {
                run(&data, &id, |_, progress| {
                    progress(10);
                    Ok(json!({"items": 42, "files": 40}))
                })
                .unwrap()
            });
            Ok(std::process::id())
        })
        .unwrap();
        let done = wait(&data, &t.id, std::time::Duration::from_secs(10)).unwrap();
        assert_eq!(done.state, State::Done);
        assert_eq!(done.seen, 42);
        assert_eq!(done.result.unwrap()["files"], 40);
        assert_eq!(list(&data).len(), 1);
    }

    #[test]
    fn a_job_that_ends_while_it_is_being_started_stays_done() {
        let d = tempfile::tempdir().unwrap();
        for _ in 0..200 {
            let data = d.path().to_owned();
            let mut worker = None;
            let t = start(&data, Kind::Scan, |id| {
                let (data, id) = (data.clone(), id.to_owned());
                worker = Some(std::thread::spawn(move || run(&data, &id, |_, _| Ok(json!({"items": 1}))).unwrap()));
                Ok(std::process::id())
            })
            .unwrap();
            worker.unwrap().join().unwrap();
            assert_eq!(Task::load(d.path(), &t.id).unwrap().state, State::Done);
        }
    }

    #[test]
    fn writers_racing_on_one_task_never_leave_an_empty_file() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().to_owned();
        let t = start(&data, Kind::Scan, |_| Ok(std::process::id())).unwrap();
        let writers: Vec<_> = (0..4).map(|_| {
            let (data, t) = (data.clone(), t.clone());
            std::thread::spawn(move || for _ in 0..200 { t.save(&data).unwrap(); })
        }).collect();
        for _ in 0..400 {
            Task::load(&data, &t.id).expect("a reader always sees a whole file");
        }
        for w in writers {
            w.join().unwrap();
        }
        assert_eq!(std::fs::read_dir(dir(&data)).unwrap().count(), 1, "no temp files left behind");
    }

    #[test]
    fn one_running_task_per_kind_and_failures_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path();
        let first = start(data, Kind::Scan, |_| Ok(std::process::id())).unwrap();
        let again = start(data, Kind::Scan, |_| panic!("must not start a second scan")).unwrap();
        assert_eq!(first.id, again.id);
        run(data, &first.id, |_, _| bail!("Google said 500")).unwrap();
        let t = Task::load(data, &first.id).unwrap();
        assert_eq!(t.state, State::Failed);
        assert!(t.error.unwrap().contains("Google said 500"));
        let next = start(data, Kind::Scan, |_| Ok(std::process::id())).unwrap();
        assert_ne!(next.id, first.id, "a new scan may start once the old one ended");
    }

    #[test]
    fn a_dead_worker_shows_as_interrupted_and_cancel_is_final() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path();
        // A pid that is not our worker (pid 1 never runs our task id).
        let t = start(data, Kind::Verify, |_| Ok(1)).unwrap();
        assert_eq!(Task::load(data, &t.id).unwrap().state, State::Interrupted);
        let t = start(data, Kind::Verify, |_| Ok(std::process::id())).unwrap();
        let c = cancel(data, &t.id).unwrap();
        assert_eq!(c.state, State::Cancelled);
        run(data, &t.id, |_, _| Ok(json!({"total": 1}))).unwrap_err();
        assert_eq!(Task::load(data, &t.id).unwrap().state, State::Cancelled);
    }

    #[test]
    fn ids_cannot_reach_outside_the_folder() {
        let d = tempfile::tempdir().unwrap();
        assert!(Task::load(d.path(), "../job").is_err());
        assert!(Task::load(d.path(), "").is_err());
        assert!(cancel(d.path(), "a/b").is_err());
    }

    #[test]
    fn the_view_has_no_names() {
        let t = Task { id: "x".into(), kind: Kind::Scan, state: State::Done, started: crate::audit::now(), updated: crate::audit::now(),
            pid: 1, seen: 3, result: Some(json!({"items": 3})), error: None };
        let v = t.view();
        assert_eq!(v["state"], "done");
        assert_eq!(v["kind"], "scan");
        assert!(v["elapsed_s"].as_u64().unwrap() < 5);
    }
}
