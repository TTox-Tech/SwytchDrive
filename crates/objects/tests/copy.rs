//! End-to-end copies through real connectors. Local disk always runs. S3 runs when a test server is
//! configured: SWYTCHDRIVE_TEST_S3_ENDPOINT (http://127.0.0.1:PORT), SWYTCHDRIVE_TEST_S3_BUCKET and
//! SWYTCHDRIVE_TEST_S3_ACCESS_KEY_ID / _SECRET_ACCESS_KEY. CI starts one (see .github/workflows/ci.yml).

use std::sync::atomic::AtomicBool;
use swytchdrive_objects::{
    plan::Plan,
    run::{self, Gate, Intent},
    Endpoint, Location, Provider, Store,
};

/// Records every intent and allows it.
#[derive(Default)]
struct Record(Vec<Intent>);
impl Gate for Record {
    fn allow(&mut self, i: &Intent) -> anyhow::Result<()> {
        self.0.push(i.clone());
        Ok(())
    }
}

/// Refuses from the given batch on.
struct BlockFrom(u64, Vec<Intent>);
impl Gate for BlockFrom {
    fn allow(&mut self, i: &Intent) -> anyhow::Result<()> {
        self.1.push(i.clone());
        anyhow::ensure!(i.batch < self.0, "blocked by policy");
        Ok(())
    }
}

fn local(name: &str, root: &std::path::Path) -> Endpoint {
    Endpoint { name: name.into(), location: Location::Local { root: root.to_path_buf() } }
}

fn no_env(_: &str) -> Option<String> {
    None
}

fn fill(dir: &std::path::Path) {
    std::fs::create_dir_all(dir.join("photos/2024")).unwrap();
    std::fs::write(dir.join("photos/2024/a.jpg"), b"alpha").unwrap();
    std::fs::write(dir.join("photos/empty.txt"), b"").unwrap();
    // Bigger than one chunk, so the read loop and multipart writes both run.
    let big: Vec<u8> = (0..(swytchdrive_objects::store::CHUNK + 12345)).map(|i| (i % 251) as u8).collect();
    std::fs::write(dir.join("photos/big.bin"), big).unwrap();
}

/// Plan, approve, copy, verify, then resume and re-run: nothing is copied twice and nothing is
/// overwritten.
fn round_trip(src_ep: Endpoint, dst_ep: Endpoint, env: &dyn Fn(&str) -> Option<String>, state_dir: &std::path::Path) {
    let src = Store::open(&src_ep, env).unwrap();
    let dst = Store::open(&dst_ep, env).unwrap();
    let listed = src.list("photos/").unwrap();
    assert_eq!(listed.len(), 3, "{listed:?}");
    let plan = Plan::build(src_ep.clone(), dst_ep.clone(), "photos/", "moved/", &listed, &dst.list("moved/").unwrap()).unwrap();
    assert_eq!(plan.items.len(), 3);
    let state = state_dir.join("plan.json.state.json");
    let stop = AtomicBool::new(false);

    assert!(run::copy(&plan, "not-the-hash", &src, &dst, &state, &mut Record::default(), &stop, |_, _| {}).is_err(), "wrong approval must not copy");
    assert!(!dst.exists("moved/2024/a.jpg").unwrap());

    let p = run::copy(&plan, &plan.hash(), &src, &dst, &state, &mut Record::default(), &stop, |_, _| {}).unwrap();
    assert_eq!((p.done, p.failed), (3, 0));
    let v = run::verify(&plan, &dst, &state).unwrap();
    assert_eq!((v.ok, v.missing.len(), v.mismatched.len()), (3, 0, 0));
    assert_eq!(dst.digest("moved/big.bin").unwrap(), src.digest("photos/big.bin").unwrap());

    // Lost state after a finished write: recovery accepts identical bytes instead of overwriting.
    std::fs::remove_file(&state).unwrap();
    let p = run::copy(&plan, &plan.hash(), &src, &dst, &state, &mut Record::default(), &stop, |_, _| {}).unwrap();
    assert_eq!((p.done, p.failed), (3, 0));

    // A fresh plan now sees every object already there and plans nothing.
    let again = Plan::build(src_ep, dst_ep, "photos/", "moved/", &src.list("photos/").unwrap(), &dst.list("moved/").unwrap()).unwrap();
    assert!(again.items.is_empty());
    assert_eq!(again.skipped.len(), 3);
}

#[test]
fn local_to_local() {
    let (a, b, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fill(a.path());
    round_trip(local("disk-a", a.path()), local("disk-b", b.path()), &no_env, s.path());
}

#[test]
fn different_bytes_at_the_destination_are_never_overwritten() {
    let (a, b, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fill(a.path());
    let (sa, sb) = (local("disk-a", a.path()), local("disk-b", b.path()));
    let (src, dst) = (Store::open(&sa, no_env).unwrap(), Store::open(&sb, no_env).unwrap());
    let plan = Plan::build(sa, sb, "photos/", "moved/", &src.list("photos/").unwrap(), &[]).unwrap();
    // Someone writes to the destination after planning.
    std::fs::create_dir_all(b.path().join("moved/2024")).unwrap();
    std::fs::write(b.path().join("moved/2024/a.jpg"), b"theirs").unwrap();
    let state = s.path().join("state.json");
    let p = run::copy(&plan, &plan.hash(), &src, &dst, &state, &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!((p.done, p.failed), (2, 1));
    assert_eq!(std::fs::read(b.path().join("moved/2024/a.jpg")).unwrap(), b"theirs");
}

#[test]
fn a_source_that_changed_after_planning_is_not_copied() {
    let (a, b, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fill(a.path());
    let (sa, sb) = (local("disk-a", a.path()), local("disk-b", b.path()));
    let (src, dst) = (Store::open(&sa, no_env).unwrap(), Store::open(&sb, no_env).unwrap());
    let plan = Plan::build(sa, sb, "photos/", "moved/", &src.list("photos/").unwrap(), &[]).unwrap();
    std::fs::write(a.path().join("photos/2024/a.jpg"), b"alpha, edited").unwrap();
    let p = run::copy(&plan, &plan.hash(), &src, &dst, &s.path().join("state.json"), &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!((p.done, p.failed), (2, 1));
    assert!(!dst.exists("moved/2024/a.jpg").unwrap());
}

#[test]
fn s3_compatible_server() {
    let Ok(endpoint) = std::env::var("SWYTCHDRIVE_TEST_S3_ENDPOINT") else {
        eprintln!("skipped: SWYTCHDRIVE_TEST_S3_ENDPOINT not set");
        return;
    };
    let bucket = std::env::var("SWYTCHDRIVE_TEST_S3_BUCKET").expect("SWYTCHDRIVE_TEST_S3_BUCKET");
    let s3 = |name: &str| Endpoint {
        name: name.into(),
        location: Location::S3 { provider: Provider::Other, bucket: bucket.clone(), region: None, endpoint: Some(endpoint.clone()), account_id: None, namespace: None, ambient_credentials: false },
    };
    // Each side gets its own variable names; the test maps both to the one test key.
    let env = |var: &str| {
        let suffix = var.rsplit_once("_ACCESS_KEY_ID").map(|_| "ACCESS_KEY_ID").or_else(|| var.ends_with("_SECRET_ACCESS_KEY").then_some("SECRET_ACCESS_KEY"))?;
        std::env::var(format!("SWYTCHDRIVE_TEST_S3_{suffix}")).ok()
    };
    let (a, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fill(a.path());
    let run_id = format!("run-{}/", std::process::id());
    // Upload the fixtures into the bucket first (local -> S3), then copy S3 -> S3 inside it.
    let disk = local("disk-a", a.path());
    let seed = Store::open(&disk, no_env).unwrap();
    let up = s3("s3-seed");
    let s3_seed = Store::open(&up, env).unwrap();
    let plan = Plan::build(disk, up, "photos/", &format!("{run_id}photos/"), &seed.list("photos/").unwrap(), &[]).unwrap();
    let p = run::copy(&plan, &plan.hash(), &seed, &s3_seed, &s.path().join("seed.json"), &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!((p.done, p.failed), (3, 0));

    let (src, dst) = (Store::open(&s3("s3-src"), env).unwrap(), Store::open(&s3("s3-dst"), env).unwrap());
    let listed = src.list(&format!("{run_id}photos/")).unwrap();
    assert_eq!(listed.len(), 3, "{listed:?}");
    let plan = Plan::build(s3("s3-src"), s3("s3-dst"), &format!("{run_id}photos/"), &format!("{run_id}moved/"), &listed, &[]).unwrap();
    let p = run::copy(&plan, &plan.hash(), &src, &dst, &s.path().join("copy.json"), &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!((p.done, p.failed), (3, 0));
    let v = run::verify(&plan, &dst, &s.path().join("copy.json")).unwrap();
    assert_eq!((v.ok, v.mismatched.len()), (3, 0));
    // A second identical plan over the same keys must refuse to overwrite.
    let p2 = run::copy(&plan, &plan.hash(), &src, &dst, &s.path().join("again.json"), &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!(p2.done, 3, "identical bytes are recognised, not rewritten");

    // Different bytes already at a destination key stay as they are.
    let theirs_ep = local("disk-t", a.path());
    std::fs::create_dir_all(a.path().join("t")).unwrap();
    std::fs::write(a.path().join("t/x.bin"), b"theirs").unwrap();
    std::fs::write(a.path().join("t/y.bin"), b"mine!!").unwrap();
    let theirs = Store::open(&theirs_ep, no_env).unwrap();
    let put = Plan::build(theirs_ep.clone(), s3("s3-dst"), "t/", &format!("{run_id}t/"), &theirs.list("t/").unwrap()[..1], &[]).unwrap();
    run::copy(&put, &put.hash(), &theirs, &dst, &s.path().join("put.json"), &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    let clash = Plan {
        items: vec![swytchdrive_objects::plan::Item { src: "t/y.bin".into(), dst: format!("{run_id}t/x.bin"), bytes: 6 }],
        ..put.clone()
    };
    let p3 = run::copy(&clash, &clash.hash(), &theirs, &dst, &s.path().join("clash.json"), &mut Record::default(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!((p3.done, p3.failed), (0, 1));
    assert_eq!(dst.digest(&format!("{run_id}t/x.bin")).unwrap(), theirs.digest("t/x.bin").unwrap());
}

#[test]
fn every_batch_is_checked_first_and_a_refusal_stops_before_any_byte() {
    let (a, b, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::create_dir_all(a.path().join("p")).unwrap();
    for n in 0..150 {
        std::fs::write(a.path().join(format!("p/{n:03}.txt")), n.to_string()).unwrap();
    }
    let (sa, sb) = (local("disk-a", a.path()), local("disk-b", b.path()));
    let (src, dst) = (Store::open(&sa, no_env).unwrap(), Store::open(&sb, no_env).unwrap());
    let plan = Plan::build(sa, sb, "p/", "q/", &src.list("p/").unwrap(), &[]).unwrap();
    let state = s.path().join("state.json");

    // Refused at batch 1: nothing is written at all.
    let mut gate = BlockFrom(1, vec![]);
    assert!(run::copy(&plan, &plan.hash(), &src, &dst, &state, &mut gate, &AtomicBool::new(false), |_, _| {}).is_err());
    assert!(dst.list("q/").unwrap().is_empty());

    // Refused at batch 2: exactly the first 100 objects arrive.
    let mut gate = BlockFrom(2, vec![]);
    let err = run::copy(&plan, &plan.hash(), &src, &dst, &state, &mut gate, &AtomicBool::new(false), |_, _| {}).unwrap_err();
    assert!(format!("{err:#}").contains("batch 2"), "{err:#}");
    assert_eq!(dst.list("q/").unwrap().len(), 100);
    let first = &gate.1[0];
    assert_eq!((first.objects, first.dest.as_str(), first.dest_kind.as_str(), first.job_id.as_str()), (100, "disk-b", "local", plan.hash().as_str()));
    assert_eq!(gate.1[1].objects, 50);

    // Allowed later: the run resumes and asks only about what is left.
    let mut gate = Record::default();
    let p = run::copy(&plan, &plan.hash(), &src, &dst, &state, &mut gate, &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!(p.done, 150);
    assert_eq!(gate.0.iter().map(|i| i.objects).collect::<Vec<_>>(), [50]);
}
