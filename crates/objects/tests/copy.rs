//! End-to-end copies through real connectors. Local disk always runs. The others run when a local
//! test server is configured, and CI starts all three (see .github/workflows/ci.yml):
//! - S3: SWYTCHDRIVE_TEST_S3_ENDPOINT (http://127.0.0.1:PORT), SWYTCHDRIVE_TEST_S3_BUCKET and
//!   SWYTCHDRIVE_TEST_S3_ACCESS_KEY_ID / _SECRET_ACCESS_KEY.
//! - Google Cloud Storage (fake-gcs-server): SWYTCHDRIVE_TEST_GCS_ENDPOINT, SWYTCHDRIVE_TEST_GCS_BUCKET.
//! - Azure Blob (Azurite): SWYTCHDRIVE_TEST_AZURE_ENDPOINT (http://127.0.0.1:10000/devstoreaccount1),
//!   SWYTCHDRIVE_TEST_AZURE_CONTAINER (created first by tests/azurite_container.py).

use std::path::Path;
use std::sync::atomic::AtomicBool;
use swytchdrive_objects::{
    plan::Plan,
    run::{self, Gate, Intent, Options, Progress},
    store::Route,
    endpoint::{Encryption, EncryptionMode},
    Endpoint, Location, Provider, Store,
};

static GO: AtomicBool = AtomicBool::new(false);

fn opts() -> Options<'static> {
    Options { parallel: 4, stop: &GO }
}

/// Plan `from` -> `to` into a fresh file in `dir`.
fn plan(dir: &Path, file: &str, (se, src): (&Endpoint, &Store), (de, dst): (&Endpoint, &Store), from: &str, to: &str) -> Plan {
    run::plan(&dir.join(file), se, de, from, to, src, dst).unwrap()
}

fn copy(p: &Plan, src: &Store, dst: &Store, gate: &mut dyn Gate) -> anyhow::Result<Progress> {
    run::copy(p, &p.hash().unwrap(), src, dst, gate, &opts(), |_, _| {})
}

fn done_failed(p: &Progress) -> (u64, u64) {
    (p.done, p.failed)
}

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

/// Plan, approve, copy, verify, then lose the progress and re-run: nothing is copied twice and
/// nothing is overwritten.
fn round_trip(src_ep: Endpoint, dst_ep: Endpoint, env: &dyn Fn(&str) -> Option<String>, dir: &Path) {
    let src = Store::open(&src_ep, env).unwrap();
    let dst = Store::open(&dst_ep, env).unwrap();
    let listed = src.list("photos/").unwrap();
    assert_eq!(listed.len(), 3, "{listed:?}");
    let p = plan(dir, "a.plan", (&src_ep, &src), (&dst_ep, &dst), "photos/", "moved/");
    assert_eq!(p.summary().unwrap().items, 3);

    assert!(run::copy(&p, "not-the-hash", &src, &dst, &mut Record::default(), &opts(), |_, _| {}).is_err(), "wrong approval must not copy");
    assert!(!dst.exists("moved/2024/a.jpg").unwrap());

    assert_eq!(done_failed(&copy(&p, &src, &dst, &mut Record::default()).unwrap()), (3, 0));
    let v = run::verify(&p, &dst).unwrap();
    assert_eq!((v.ok, v.missing, v.mismatched_total), (3, 0, 0));
    assert_eq!(dst.digest("moved/big.bin").unwrap(), src.digest("photos/big.bin").unwrap());

    // Progress lost after finished writes (a second plan of the same objects, made before the
    // copy): recovery accepts identical bytes instead of overwriting.
    let stale = Plan::create(&dir.join("b.plan"), src_ep.clone(), dst_ep.clone(), "photos/", "moved/").unwrap();
    let mut stale = stale;
    stale.add_source(&listed).unwrap();
    stale.finish().unwrap();
    assert_eq!(done_failed(&copy(&stale, &src, &dst, &mut Record::default()).unwrap()), (3, 0));

    // A fresh plan now sees every object already there and plans nothing.
    let again = plan(dir, "c.plan", (&src_ep, &src), (&dst_ep, &dst), "photos/", "moved/");
    assert_eq!((again.summary().unwrap().items, again.summary().unwrap().skipped), (0, 3));
}

#[test]
fn preflight_reads_without_writing() {
    let a = tempfile::tempdir().unwrap();
    fill(a.path());
    let store = Store::open(&local("disk-a", a.path()), no_env).unwrap();
    let before = store.list("").unwrap();
    let c = store.check("photos/").unwrap();
    assert_eq!((c.listed, c.more, c.keeps_metadata), (3, false, false));
    assert!(c.read.unwrap().starts_with("photos/"));
    assert_eq!(store.list("").unwrap(), before, "preflight writes nothing");
    assert!(store.check("../etc/").is_err(), "prefix rules still apply");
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
    let p = plan(s.path(), "p", (&sa, &src), (&sb, &dst), "photos/", "moved/");
    // Someone writes to the destination after planning.
    std::fs::create_dir_all(b.path().join("moved/2024")).unwrap();
    std::fs::write(b.path().join("moved/2024/a.jpg"), b"theirs").unwrap();
    assert_eq!(done_failed(&copy(&p, &src, &dst, &mut Record::default()).unwrap()), (2, 1));
    assert!(p.failures(10).unwrap()[0].1.contains("left untouched"));
    assert_eq!(std::fs::read(b.path().join("moved/2024/a.jpg")).unwrap(), b"theirs");
}

#[test]
fn a_source_that_changed_after_planning_is_not_copied() {
    let (a, b, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fill(a.path());
    let (sa, sb) = (local("disk-a", a.path()), local("disk-b", b.path()));
    let (src, dst) = (Store::open(&sa, no_env).unwrap(), Store::open(&sb, no_env).unwrap());
    let p = plan(s.path(), "p", (&sa, &src), (&sb, &dst), "photos/", "moved/");
    std::fs::write(a.path().join("photos/2024/a.jpg"), b"alpha, edited").unwrap();
    assert_eq!(done_failed(&copy(&p, &src, &dst, &mut Record::default()).unwrap()), (2, 1));
    assert!(!dst.exists("moved/2024/a.jpg").unwrap());
    // Fixed at the source: the next run retries only that one and clears the failure.
    std::fs::write(a.path().join("photos/2024/a.jpg"), b"alpha").unwrap();
    assert_eq!(done_failed(&copy(&p, &src, &dst, &mut Record::default()).unwrap()), (3, 0));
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
        location: Location::S3 { provider: Provider::Other, bucket: bucket.clone(), region: None, endpoint: Some(endpoint.clone()), account_id: None, namespace: None, ambient_credentials: false, profile: None, role: None, encryption: None, storage_class: None },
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
    let p = plan(s.path(), "seed", (&disk, &seed), (&up, &s3_seed), "photos/", &format!("{run_id}photos/"));
    assert_eq!(done_failed(&copy(&p, &seed, &s3_seed, &mut Record::default()).unwrap()), (3, 0));

    // The destination asks for SSE-S3 on every write, as a production bucket would.
    let mut de = s3("s3-dst");
    if let Location::S3 { encryption, .. } = &mut de.location {
        *encryption = Some(Encryption { mode: EncryptionMode::S3, kms_key_id: None });
    }
    let se = s3("s3-src");
    let (src, dst) = (Store::open(&se, env).unwrap(), Store::open(&de, env).unwrap());
    let pre = src.check(&format!("{run_id}photos/")).unwrap();
    assert_eq!((pre.listed, pre.more, pre.read.is_some()), (3, false, true));
    assert!(pre.guards_overwrite && pre.keeps_metadata);
    assert_eq!(src.check(&format!("{run_id}nothing-here/")).unwrap().read, None);
    let listed = src.list(&format!("{run_id}photos/")).unwrap();
    assert_eq!(listed.len(), 3, "{listed:?}");
    let p = plan(s.path(), "copy", (&se, &src), (&de, &dst), &format!("{run_id}photos/"), &format!("{run_id}moved/"));
    assert_eq!(done_failed(&copy(&p, &src, &dst, &mut Record::default()).unwrap()), (3, 0));
    let v = run::verify(&p, &dst).unwrap();
    assert_eq!((v.ok, v.mismatched_total), (3, 0));

    // Same endpoint, another prefix: CopyObject on the server, checked like any copy.
    let same = Store::open(&se, env).unwrap();
    assert_eq!(src.route(&same), Route::ServerSide);
    assert_eq!(src.route(&dst), Route::Streamed, "different endpoints stream even on one bucket");
    let inside = plan(s.path(), "inside", (&se, &src), (&se, &same), &format!("{run_id}photos/"), &format!("{run_id}inside/"));
    let r = copy(&inside, &src, &same, &mut Record::default()).unwrap();
    assert_eq!(done_failed(&r), (3, 0), "{:?}", inside.failures(5).unwrap());
    assert_eq!(run::verify(&inside, &same).unwrap().ok, 3);
    assert_eq!(same.digest(&format!("{run_id}inside/big.bin")).unwrap(), src.digest(&format!("{run_id}photos/big.bin")).unwrap());

    // A second plan made before that copy (it saw nothing at the destination) must not rewrite.
    let mut again = Plan::create(&s.path().join("again"), se.clone(), de.clone(), &format!("{run_id}photos/"), &format!("{run_id}moved/")).unwrap();
    again.add_source(&listed).unwrap();
    again.finish().unwrap();
    assert_eq!(copy(&again, &src, &dst, &mut Record::default()).unwrap().done, 3, "identical bytes are recognised, not rewritten");

    // Different bytes already at a destination key stay as they are.
    for (dir, body) in [("t", b"theirs"), ("u", b"mine!!")] {
        std::fs::create_dir_all(a.path().join(dir)).unwrap();
        std::fs::write(a.path().join(format!("{dir}/x.bin")), body).unwrap();
    }
    let disk_t = local("disk-t", a.path());
    let theirs = Store::open(&disk_t, no_env).unwrap();
    let put = plan(s.path(), "put", (&disk_t, &theirs), (&de, &dst), "t/", &format!("{run_id}t/"));
    copy(&put, &theirs, &dst, &mut Record::default()).unwrap();
    // Planned without looking at the destination, as if the other write happened after planning.
    let mut clash = Plan::create(&s.path().join("clash"), disk_t.clone(), de.clone(), "u/", &format!("{run_id}t/")).unwrap();
    clash.add_source(&theirs.list("u/").unwrap()).unwrap();
    clash.finish().unwrap();
    assert_eq!(done_failed(&copy(&clash, &theirs, &dst, &mut Record::default()).unwrap()), (0, 1));
    assert_eq!(dst.digest(&format!("{run_id}t/x.bin")).unwrap(), theirs.digest("t/x.bin").unwrap());

    // Headers and user metadata travel with the object between buckets; local disk just gets the bytes.
    let raw = opendal::Operator::new(
        opendal::services::S3::default()
            .bucket(&bucket)
            .endpoint(&endpoint)
            .region("us-east-1")
            .access_key_id(&std::env::var("SWYTCHDRIVE_TEST_S3_ACCESS_KEY_ID").unwrap())
            .secret_access_key(&std::env::var("SWYTCHDRIVE_TEST_S3_SECRET_ACCESS_KEY").unwrap())
            .disable_config_load()
            .disable_ec2_metadata(),
    )
    .unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        raw.write_with(&format!("{run_id}meta/index.html"), "<p>hi</p>")
            .content_type("text/html; charset=utf-8")
            .cache_control("max-age=60")
            .content_disposition("inline")
            .user_metadata([("owner".to_string(), "media-team".to_string())])
            .await
    })
    .unwrap();
    let p = plan(s.path(), "meta", (&se, &src), (&de, &dst), &format!("{run_id}meta/"), &format!("{run_id}meta-copy/"));
    assert_eq!(done_failed(&copy(&p, &src, &dst, &mut Record::default()).unwrap()), (1, 0));
    let m = rt.block_on(raw.stat(&format!("{run_id}meta-copy/index.html"))).unwrap();
    assert_eq!(m.content_type(), Some("text/html; charset=utf-8"));
    assert_eq!(m.cache_control(), Some("max-age=60"));
    assert_eq!(m.content_disposition(), Some("inline"));
    assert_eq!(m.user_metadata().and_then(|u| u.get("owner")), Some("media-team"));
    let out = tempfile::tempdir().unwrap();
    let disk_out = local("disk-out", out.path());
    let to_disk = Store::open(&disk_out, no_env).unwrap();
    let p = plan(s.path(), "meta-disk", (&se, &src), (&disk_out, &to_disk), &format!("{run_id}meta/"), "meta/");
    assert_eq!(done_failed(&copy(&p, &src, &to_disk, &mut Record::default()).unwrap()), (1, 0));
    assert_eq!(std::fs::read(out.path().join("meta/index.html")).unwrap(), b"<p>hi</p>");
}

/// A cloud service end to end: seed it from disk, copy inside one bucket (server-side, nothing
/// through this machine), copy back out to disk (streamed), and between two endpoints on the same
/// bucket (streamed: different keys). `mk(name)` builds an endpoint for the service under test.
fn cloud_suite(mk: &dyn Fn(&str) -> Endpoint, env: &dyn Fn(&str) -> Option<String>) {
    let (a, s, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fill(a.path());
    let run_id = format!("run-{}-{}/", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis());
    let disk = local("disk-a", a.path());
    let seed = Store::open(&disk, no_env).unwrap();
    let main = mk("cloud-main");
    let cloud = Store::open(&main, env).unwrap();
    assert_eq!(seed.route(&cloud), Route::Streamed);
    let p = plan(s.path(), "seed", (&disk, &seed), (&main, &cloud), "photos/", &format!("{run_id}photos/"));
    assert_eq!(done_failed(&copy(&p, &seed, &cloud, &mut Record::default()).unwrap()), (3, 0));
    let pre = cloud.check(&format!("{run_id}photos/")).unwrap();
    assert_eq!((pre.listed, pre.read.is_some()), (3, true));
    assert!(pre.guards_overwrite, "writes refuse to replace an existing object");

    // Same endpoint, another prefix: the service copies.
    let other = Store::open(&main, env).unwrap();
    assert_eq!(cloud.route(&other), Route::ServerSide);
    let inside = plan(s.path(), "inside", (&main, &cloud), (&main, &other), &format!("{run_id}photos/"), &format!("{run_id}inside/"));
    let r = copy(&inside, &cloud, &other, &mut Record::default()).unwrap();
    assert_eq!(done_failed(&r), (3, 0), "{:?}", inside.failures(5).unwrap());
    let v = run::verify(&inside, &other).unwrap();
    assert_eq!((v.ok, v.mismatched_total), (3, 0));
    for (item, sum) in inside.copied(0, 10).unwrap() {
        eprintln!("server-side {} recorded as {}", item.dst, sum.split(':').next().filter(|_| sum.contains(':')).unwrap_or("sha256"));
        assert!(sum.len() == 64 || sum.starts_with("md5:") || sum.starts_with("etag:"), "{sum}");
    }
    assert_eq!(other.digest(&format!("{run_id}inside/big.bin")).unwrap(), seed.digest("photos/big.bin").unwrap());
    // A stale plan of the same copy recognises the objects already there and rewrites nothing.
    let mut stale = Plan::create(&s.path().join("stale"), main.clone(), main.clone(), &format!("{run_id}photos/"), &format!("{run_id}inside/")).unwrap();
    stale.add_source(&cloud.list(&format!("{run_id}photos/")).unwrap()).unwrap();
    stale.finish().unwrap();
    assert_eq!(done_failed(&copy(&stale, &cloud, &other, &mut Record::default()).unwrap()), (3, 0));
    // Different bytes at a server-side destination key stay as they are.
    std::fs::create_dir_all(a.path().join("t")).unwrap();
    std::fs::write(a.path().join("t/a.jpg"), b"theirs").unwrap();
    let theirs = plan(s.path(), "theirs", (&disk, &seed), (&main, &cloud), "t/", &format!("{run_id}clash/2024/"));
    assert_eq!(done_failed(&copy(&theirs, &seed, &cloud, &mut Record::default()).unwrap()), (1, 0));
    let mut clash = Plan::create(&s.path().join("clash"), main.clone(), main.clone(), &format!("{run_id}photos/"), &format!("{run_id}clash/")).unwrap();
    clash.add_source(&[swytchdrive_objects::store::Obj { key: format!("{run_id}photos/2024/a.jpg"), bytes: 5 }]).unwrap();
    clash.finish().unwrap();
    assert_eq!(done_failed(&copy(&clash, &cloud, &other, &mut Record::default()).unwrap()), (0, 1));
    assert_eq!(other.digest(&format!("{run_id}clash/2024/a.jpg")).unwrap(), seed.digest("t/a.jpg").unwrap(), "left untouched");

    // Out to disk, streamed, verified by SHA-256.
    let disk_out = local("disk-out", out.path());
    let to_disk = Store::open(&disk_out, no_env).unwrap();
    let back = plan(s.path(), "back", (&main, &cloud), (&disk_out, &to_disk), &format!("{run_id}inside/"), "back/");
    assert_eq!(done_failed(&copy(&back, &cloud, &to_disk, &mut Record::default()).unwrap()), (3, 0));
    assert_eq!(std::fs::read(out.path().join("back/2024/a.jpg")).unwrap(), b"alpha");
    assert_eq!(run::verify(&back, &to_disk).unwrap().ok, 3);

    // Two endpoints on one bucket are different identities: streamed, never server-side.
    let second = mk("cloud-second");
    let two = Store::open(&second, env).unwrap();
    assert_eq!(cloud.route(&two), Route::Streamed);
    let across = plan(s.path(), "across", (&main, &cloud), (&second, &two), &format!("{run_id}photos/"), &format!("{run_id}across/"));
    assert_eq!(done_failed(&copy(&across, &cloud, &two, &mut Record::default()).unwrap()), (3, 0));
    assert_eq!(run::verify(&across, &two).unwrap().ok, 3);
}

#[test]
fn google_cloud_storage_emulator() {
    let Ok(endpoint) = std::env::var("SWYTCHDRIVE_TEST_GCS_ENDPOINT") else {
        eprintln!("skipped: SWYTCHDRIVE_TEST_GCS_ENDPOINT not set");
        return;
    };
    let bucket = std::env::var("SWYTCHDRIVE_TEST_GCS_BUCKET").expect("SWYTCHDRIVE_TEST_GCS_BUCKET");
    let mk = |name: &str| Endpoint { name: name.into(), location: Location::Gcs { bucket: bucket.clone(), endpoint: Some(endpoint.clone()), ambient_credentials: false, storage_class: None } };
    // The emulator takes any bearer token; a real bucket gets a service account key or this machine's identity.
    let env = |var: &str| var.ends_with("_GCS_TOKEN").then(|| "emulator-token".to_string());
    assert!(Store::open(&mk("no-keys"), no_env).is_err(), "no key, no token and no ambient identity: refused");
    cloud_suite(&mk, &env);
}

#[test]
fn azure_blob_emulator() {
    let Ok(endpoint) = std::env::var("SWYTCHDRIVE_TEST_AZURE_ENDPOINT") else {
        eprintln!("skipped: SWYTCHDRIVE_TEST_AZURE_ENDPOINT not set");
        return;
    };
    let container = std::env::var("SWYTCHDRIVE_TEST_AZURE_CONTAINER").expect("SWYTCHDRIVE_TEST_AZURE_CONTAINER");
    let mk = |name: &str| Endpoint {
        name: name.into(),
        location: Location::Azure { account: "devstoreaccount1".into(), container: container.clone(), endpoint: Some(endpoint.clone()), ambient_credentials: false, sas: false },
    };
    // Azurite's published development key (local emulator only).
    const AZURITE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";
    let env = |var: &str| var.ends_with("_AZURE_ACCOUNT_KEY").then(|| AZURITE_KEY.to_string());
    assert!(Store::open(&mk("no-keys"), no_env).is_err(), "no key and no ambient identity: refused");
    assert!(Store::open(&mk("bad-key"), |_: &str| Some("not base64!".into())).is_err());
    cloud_suite(&mk, &env);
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
    let p = plan(s.path(), "p", (&sa, &src), (&sb, &dst), "p/", "q/");

    // Refused at batch 1: nothing is written at all.
    let mut gate = BlockFrom(1, vec![]);
    assert!(copy(&p, &src, &dst, &mut gate).is_err());
    assert!(dst.list("q/").unwrap().is_empty());

    // Refused at batch 2: exactly the first 100 objects arrive.
    let mut gate = BlockFrom(2, vec![]);
    let err = copy(&p, &src, &dst, &mut gate).unwrap_err();
    assert!(format!("{err:#}").contains("batch 2"), "{err:#}");
    assert_eq!(dst.list("q/").unwrap().len(), 100);
    let first = &gate.1[0];
    assert_eq!((first.objects, first.dest.split('@').next().unwrap(), first.dest_kind.as_str(), first.job_id.as_str()), (100, "disk-b", "local", p.hash().unwrap().as_str()));
    assert_eq!(gate.1[1].objects, 50);

    // Allowed later: the run resumes and asks only about what is left.
    let mut gate = Record::default();
    assert_eq!(copy(&p, &src, &dst, &mut gate).unwrap().done, 150);
    assert_eq!(gate.0.iter().map(|i| i.objects).collect::<Vec<_>>(), [50]);
}

#[test]
fn stop_finishes_what_is_in_flight_and_a_rerun_completes() {
    let (a, b, s) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::create_dir_all(a.path().join("p")).unwrap();
    for n in 0..40 {
        std::fs::write(a.path().join(format!("p/{n:03}.txt")), n.to_string()).unwrap();
    }
    let (sa, sb) = (local("disk-a", a.path()), local("disk-b", b.path()));
    let (src, dst) = (Store::open(&sa, no_env).unwrap(), Store::open(&sb, no_env).unwrap());
    let p = plan(s.path(), "p", (&sa, &src), (&sb, &dst), "p/", "q/");
    let stop = AtomicBool::new(false);
    let o = Options { parallel: 1, stop: &stop };
    let first = run::copy(&p, &p.hash().unwrap(), &src, &dst, &mut Record::default(), &o, |pr, _| {
        if pr.done == 10 {
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    })
    .unwrap();
    // The single worker may already have the next object in flight when the stop lands.
    assert!((10..=11).contains(&first.done), "{}", first.done);
    drop(p);
    // Reopened from disk, as after a restart: only the rest is copied.
    let p = Plan::open(&s.path().join("p")).unwrap();
    let mut gate = Record::default();
    assert_eq!(copy(&p, &src, &dst, &mut gate).unwrap().done, 40);
    assert_eq!(gate.0.iter().map(|i| i.objects).sum::<u64>(), 40 - first.done);
    assert_eq!(dst.list("q/").unwrap().len(), 40);
}

#[test]
fn a_speed_limit_slows_all_copies_together() {
    let (dir, a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for i in 0..4 {
        std::fs::write(a.path().join(format!("{i}")), vec![7u8; 50_000]).unwrap();
    }
    let ep = |n: &str, p: &std::path::Path| -> Endpoint { serde_json::from_value(serde_json::json!({"name": n, "kind": "local", "root": p})).unwrap() };
    let (ea, eb) = (ep("a", a.path()), ep("b", b.path()));
    let (mut src, dst) = (Store::open(&ea, |_| None).unwrap(), Store::open(&eb, |_| None).unwrap());
    let p = run::plan(&dir.path().join("p.db"), &ea, &eb, "", "", &src, &dst).unwrap();
    src.limit(Some(400_000)); // 200 KB at 400 KB a second
    let t = std::time::Instant::now();
    let r = copy(&p, &src, &dst, &mut BlockFrom(99, vec![])).unwrap();
    assert_eq!(r.done, 4);
    let took = t.elapsed().as_millis();
    assert!((400..3000).contains(&took), "{took} ms");
}
