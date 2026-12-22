//! Object storage plans from the migration spec (gap AR-5, part): the same spec the chat and the
//! wizard write for Drive also plans endpoint to endpoint, so nobody has to switch to
//! `swytchdrive objects plan` and type prefixes again. The plan file lands under
//! `<data>/objects-plans/`, named by the spec's fingerprint; `objects copy` runs it once a
//! person approves its hash. Listing only: nothing in either bucket changes here.

use crate::spec::{Conflicts, Method, MigrationSpec, Place};
use anyhow::{bail, ensure, Context, Result};
use std::sync::atomic::AtomicBool;
use serde::Serialize;
use std::path::{Path, PathBuf};
use swytchdrive_objects::{keys::Scope, run, store::Route, Plan, Store};

pub const DIR: &str = "objects-plans";

/// What a person needs to approve the plan: counts, the route, the hash and the command.
#[derive(Debug, Clone, Serialize)]
pub struct Planned {
    pub path: String,
    pub source: String,
    pub dest: String,
    pub prefix: String,
    pub items: u64,
    pub bytes: u64,
    pub skipped: u64,
    /// The first skipped objects with the reason (at most 20).
    pub skips: Vec<(String, String)>,
    /// "server_side" or "streamed".
    pub route: &'static str,
    /// Bytes this machine reads and writes on a streamed route (0 server-side).
    pub source_reads: u64,
    pub dest_writes: u64,
    pub verify_reads: u64,
    pub hash: String,
    pub command: String,
    /// Plain notes on how the spec's settings apply to object storage.
    pub notes: Vec<String>,
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

/// The plan file a spec writes; the same spec always maps to the same file.
pub fn path(data_dir: &Path, spec: &MigrationSpec) -> PathBuf {
    dir(data_dir).join(format!("{}.db", &spec.fingerprint()[..12]))
}

/// The two endpoint names of an endpoint to endpoint spec.
pub fn endpoint_parts(spec: &MigrationSpec) -> Option<(&str, &str)> {
    match (&spec.source, &spec.destination) {
        (Place::Endpoint { name: a }, Place::Endpoint { name: b }) => Some((a, b)),
        _ => None,
    }
}

/// One folder is the prefix on both sides. Several folders, or folders left out, become the plan's scope.
fn scope(spec: &MigrationSpec) -> (String, Scope) {
    let s = Scope { include: spec.scope.include.clone(), exclude: spec.scope.exclude.clone() };
    match s.include.as_slice() {
        [p] => (p.clone(), Scope { include: vec![], exclude: s.exclude }),
        _ => (String::new(), s),
    }
}

/// How far a copy has come, for the window and `objects status`.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Status {
    pub hash: String,
    pub source: String,
    pub dest: String,
    pub items: u64,
    pub bytes: u64,
    pub done: u64,
    pub failed: u64,
    pub bytes_done: u64,
    pub skipped: u64,
    /// Checked at the destination and equal, and checked and different.
    pub verified: u64,
    pub different: u64,
    /// The first 50 objects that failed, with the reason, and the first 50 that differ.
    pub failures: Vec<(String, String)>,
    pub differ: Vec<String>,
}

/// The state of the plan this spec wrote, or None when there is none.
pub fn status(data_dir: &Path, spec: &MigrationSpec) -> Result<Option<Status>> {
    if endpoint_parts(spec).is_none() || !path(data_dir, spec).is_file() {
        return Ok(None);
    }
    Ok(Some(state(&Plan::open(&path(data_dir, spec))?)?))
}

fn state(p: &Plan) -> Result<Status> {
    let (sum, (done, failed, bytes_done), (verified, different)) = (p.summary()?, p.counts()?, p.checked()?);
    Ok(Status {
        hash: p.hash()?,
        source: p.source().name.clone(),
        dest: p.dest().name.clone(),
        items: sum.items,
        bytes: sum.bytes,
        done,
        failed,
        bytes_done,
        skipped: sum.skipped,
        verified,
        different,
        failures: p.failures(50)?,
        differ: p.different(50)?,
    })
}

/// Copy what the spec's plan lists. `approved` is the hash the person saw. Objects already copied
/// are not copied again, so the same call resumes and retries.
pub fn copy(data_dir: &Path, spec: &MigrationSpec, approved: &str, gate: &mut dyn run::Gate, stop: &AtomicBool, bytes_per_sec: Option<u64>, on_progress: impl FnMut(&run::Progress, &str)) -> Result<Status> {
    let _lease = crate::lease::Lease::take_for(data_dir, "a storage copy")?;
    let plan = Plan::open(&path(data_dir, spec))?;
    let (mut src, dst) = (Store::open(plan.source(), crate::endpoints::credential)?, Store::open(plan.dest(), crate::endpoints::credential)?);
    src.limit(bytes_per_sec);
    run::copy(&plan, approved, &src, &dst, gate, &run::Options { parallel: run::DEFAULT_PARALLEL, stop }, on_progress)?;
    state(&plan)
}

/// Check every copy at the destination against what was recorded while copying. Reads only.
pub fn verify(data_dir: &Path, spec: &MigrationSpec, stop: &AtomicBool, on_progress: impl FnMut(u64)) -> Result<Status> {
    let _lease = crate::lease::Lease::take_for(data_dir, "checking a storage copy")?;
    let plan = Plan::open(&path(data_dir, spec))?;
    run::verify_with(&plan, &Store::open(plan.dest(), crate::endpoints::credential)?, stop, on_progress)?;
    state(&plan)
}

/// How the spec's settings apply to object storage, in plain words.
pub fn notes(spec: &MigrationSpec) -> Vec<String> {
    let mut notes = vec!["An object already at the destination is never overwritten: it is listed as skipped.".to_string()];
    if spec.conflicts == Conflicts::KeepBoth {
        notes.push("Keep both works for Drive only; object storage skips names that already exist instead.".into());
    }
    notes.push("Copies keep the name and the bytes. Tags, access lists, older versions and locks are not copied.".into());
    notes
}

/// List both sides and write the plan for an endpoint to endpoint spec. A plan for the same
/// spec is replaced: the new listing sees what earlier runs already copied and skips it.
pub fn from_spec(data_dir: &Path, spec: &MigrationSpec) -> Result<Planned> {
    spec.check()?;
    let Some((a, b)) = endpoint_parts(spec) else {
        bail!("This builds object storage plans. A Google Drive spec is planned with Plan › Build plan.");
    };
    ensure!(spec.method == Method::Copy, "Object storage only copies.");
    let _lease = crate::lease::Lease::take_for(data_dir, "planning a storage copy")?;
    let (prefix, folders) = scope(spec);
    let (se, de) = (crate::endpoints::load(data_dir, a)?, crate::endpoints::load(data_dir, b)?);
    let (ss, ds) = (Store::open(&se, crate::endpoints::credential)?, Store::open(&de, crate::endpoints::credential)?);

    let folder = dir(data_dir);
    std::fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700))?;
    }
    let out = path(data_dir, spec);
    let tmp = out.with_extension("db.new");
    let _ = std::fs::remove_file(&tmp);
    let plan = match run::plan_scoped(&tmp, &se, &de, &prefix, &prefix, folders, &ss, &ds) {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    let sum = plan.summary()?;
    if let Some(max) = spec.scope.max_items {
        if sum.items > max {
            drop(plan);
            let _ = std::fs::remove_file(&tmp);
            bail!("The scope holds {} objects to copy, over the spec's max_items {max}. Narrow the prefix or raise the cap.", sum.items);
        }
    }
    let skips = plan.skipped(20)?.into_iter().map(|k| (k.src, k.reason)).collect();
    let t = run::traffic(&plan, &ss, &ds)?;
    let hash = plan.hash()?;
    drop(plan);
    std::fs::rename(&tmp, &out).with_context(|| format!("saving {}", out.display()))?;
    // Re-open from its final path so the hash is the file's, not the temp file's.
    let hash2 = Plan::open(&out)?.hash()?;
    ensure!(hash == hash2, "the plan file changed while saving it; plan again");

    let notes = notes(spec);
    let route = match t.route {
        Route::ServerSide => "server_side",
        Route::Streamed => "streamed",
    };
    Ok(Planned {
        command: format!("swytchdrive objects copy {} --approve {hash}", out.display()),
        path: out.display().to_string(),
        source: se.describe(),
        dest: de.describe(),
        prefix: spec.scope.include.join(", "),
        items: sum.items,
        bytes: sum.bytes,
        skipped: sum.skipped,
        skips,
        route,
        source_reads: t.source_reads,
        dest_writes: t.dest_writes,
        verify_reads: t.verify_reads,
        hash,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn disk(data: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = data.join(format!("disk-{name}"));
        std::fs::create_dir_all(&root).unwrap();
        for (k, v) in files {
            let p = root.join(k);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, v).unwrap();
        }
        crate::endpoints::save(data, json!({"name": name, "kind": "local", "root": root}).as_object().unwrap().clone()).unwrap();
        root
    }

    fn spec(include: &[&str]) -> MigrationSpec {
        MigrationSpec {
            version: 1,
            name: "archive".into(),
            source: Place::Endpoint { name: "old".into() },
            destination: Place::Endpoint { name: "new".into() },
            scope: crate::spec::Scope { include: include.iter().map(|s| s.to_string()).collect(), ..Default::default() },
            method: Default::default(),
            methods: Default::default(),
            conflicts: Default::default(),
            verify: Default::default(),
            schedule: Default::default(),
            share: Default::default(),
        }
    }

    #[test]
    fn plans_one_prefix_between_endpoints_and_refuses_what_it_cannot_express() {
        let d = tempfile::tempdir().unwrap();
        disk(d.path(), "old", &[("photos/a.jpg", "aaaa"), ("photos/b.jpg", "bb"), ("docs/c.txt", "c")]);
        disk(d.path(), "new", &[("photos/b.jpg", "bb")]);

        let p = from_spec(d.path(), &spec(&["photos/"])).unwrap();
        assert_eq!((p.items, p.bytes, p.skipped), (1, 4, 1), "b.jpg is already there");
        assert_eq!(p.prefix, "photos/");
        assert!(p.command.ends_with(&format!("--approve {}", p.hash)));
        assert_eq!(Plan::open(Path::new(&p.path)).unwrap().hash().unwrap(), p.hash);
        // The same spec replaces its plan; a fresh listing gives the same hash.
        assert_eq!(from_spec(d.path(), &spec(&["photos/"])).unwrap().hash, p.hash);
        assert!(!Path::new(&p.path).with_extension("db.new").exists());

        let all = from_spec(d.path(), &spec(&[])).unwrap();
        assert_eq!(all.items, 2, "everything outside photos/b.jpg");

        let mut capped = spec(&[]);
        capped.scope.max_items = Some(1);
        assert!(from_spec(d.path(), &capped).unwrap_err().to_string().contains("max_items 1"));
        assert!(!path(d.path(), &capped).exists(), "a refused plan leaves no file");
        // Folders can be left out, and several can go in one plan.
        let mut excl = spec(&[]);
        excl.scope.exclude = vec!["docs/".into()];
        assert_eq!((from_spec(d.path(), &excl).unwrap().items, from_spec(d.path(), &spec(&["photos/", "docs/"])).unwrap().items), (1, 2));
        assert!(from_spec(d.path(), &spec(&["photos"])).unwrap_err().to_string().contains("must end with /"));
        let mut gone = spec(&[]);
        gone.destination = Place::Endpoint { name: "missing".into() };
        assert!(from_spec(d.path(), &gone).unwrap_err().to_string().contains("No saved endpoint called missing"));
        struct Yes(Vec<run::Intent>);
        impl run::Gate for Yes {
            fn allow(&mut self, i: &run::Intent) -> Result<()> {
                self.0.push(i.clone());
                Ok(())
            }
        }
        // The window's whole path: plan, start with the hash that was shown, check, find a change.
        let (s, stop, mut gate) = (spec(&["photos/", "docs/"]), AtomicBool::new(false), Yes(vec![]));
        assert_eq!(status(d.path(), &spec(&["music/"])).unwrap(), None);
        let p = from_spec(d.path(), &s).unwrap();
        assert!(copy(d.path(), &s, &"0".repeat(64), &mut gate, &stop, None, |_, _| {}).is_err(), "another hash is another plan");
        let r = copy(d.path(), &s, &p.hash, &mut gate, &stop, None, |_, _| {}).unwrap();
        assert_eq!((r.items, r.done, r.failed, r.verified), (2, 2, 0, 0));
        assert_eq!(gate.0[0].dest, crate::endpoints::load(d.path(), "new").unwrap().approval(), "policy sees the settings, not only the name");
        std::fs::write(d.path().join("disk-new/docs/c.txt"), "X").unwrap();
        let v = verify(d.path(), &s, &stop, |_| {}).unwrap();
        assert_eq!((v.verified, v.different, v.differ), (1, 1, vec!["docs/c.txt".to_string()]));
        assert_eq!(status(d.path(), &s).unwrap().unwrap().different, 1);
        let mut drive = spec(&[]);
        drive.source = Place::GoogleDrive { account: "a@example.com".into() };
        assert!(from_spec(d.path(), &drive).is_err());
    }
}
