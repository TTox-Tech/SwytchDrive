//! The whole import against a small stand-in for both Daytona APIs, as strict as their documents:
//! it refuses a wrong key, an import that is not archived, and any path it does not know.
use super::*;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

const KEY: &str = "dtn_test_0123456789abcdef";

#[derive(Default)]
struct Fake {
    v0: Vec<Value>,
    /// Import answers that are made but never sent: the connection closes.
    lose_answers: usize,
    /// Answers 429 this often before the next import.
    busy: usize,
    /// A v0 id whose import is refused, with this status and code.
    refuse: BTreeMap<String, (u16, &'static str)>,
    made: BTreeMap<String, String>,
    status: BTreeMap<String, &'static str>,
    /// The network rules the new platform reports.
    rules: Value,
    log: Vec<String>,
}

fn sandbox(id: &str, status: &str) -> Value {
    json!({"v0_id": id, "name": format!("name-{id}"), "status": status, "class": "container", "importable": status == "archived",
           "reason": if status == "archived" { Value::Null } else { json!("not_archived") }, "labels": {"team": "ai"}, "cpu": 1, "memory_gib": 1, "disk_gib": 3,
           "imported_sandbox_id": null, "last_backup_at": "2026-12-30T10:00:00Z"})
}

fn serve(fake: Arc<Mutex<Fake>>, mut c: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(c.try_clone()?);
    let (mut line, mut len, mut auth) = (String::new(), 0, String::new());
    r.read_line(&mut line)?;
    loop {
        let mut h = String::new();
        r.read_line(&mut h)?;
        let Some((k, v)) = h.trim().split_once(':') else { break };
        match k.to_lowercase().as_str() {
            "content-length" => len = v.trim().parse().unwrap(),
            "authorization" => auth = v.trim().into(),
            _ => {}
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    let mut words = line.split(' ');
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut f = fake.lock().unwrap();
    f.log.push(format!("{method} {path} {}", String::from_utf8_lossy(&body)).trim().into());
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let error = |s: u16, code: &str| (s, json!({"code": code, "message": "no"}));
    let (status, answer) = if auth != format!("Bearer {KEY}") {
        error(401, "UNAUTHORIZED")
    } else {
        match (method, parts.as_slice()) {
            // One per page, so paging is always used.
            ("GET", ["migration", "v0", "sandboxes"]) => {
                let at: usize = query.split('&').find_map(|q| q.strip_prefix("cursor=")).map_or(0, |c| c.parse().unwrap());
                let page: Vec<Value> = f.v0.iter().skip(at).take(1).cloned().map(|mut s| {
                    if let Some(id) = f.made.get(s["v0_id"].as_str().unwrap()) {
                        s["imported_sandbox_id"] = json!(id);
                        s["labels"]["daytona.io/migrated-to"] = json!(id);
                    }
                    s
                }).collect();
                let next = (at + 1 < f.v0.len()).then(|| (at + 1).to_string());
                (200, json!({"sandboxes": page, "next_cursor": next}))
            }
            ("GET", ["v0", "sandbox", id]) if *id == "unread" => error(404, "NOT_FOUND"),
            ("GET", ["v0", "sandbox", _]) => (200, json!({"env": {"MODE": "s3cret-value"}, "user": "daytona", "volumes": [{"volumeId": "v", "mountPath": "/data"}],
                "networkBlockAll": false, "domainAllowList": "api.github.com", "autoStopInterval": 15, "autoDeleteInterval": -1, "state": "archived"})),
            ("POST", ["migration", "v0", "sandboxes", id, "import"]) => {
                assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"force": false}));
                let id = id.to_string();
                if f.busy > 0 {
                    f.busy -= 1;
                    (429, json!({"code": "RATE_LIMITED", "message": "slow", "retry_after_seconds": 1}))
                } else if let Some((s, code)) = f.refuse.get(&id) {
                    error(*s, code)
                } else if !f.v0.iter().any(|s| s["v0_id"] == id.as_str() && s["status"] == "archived") {
                    error(409, "V0_SANDBOX_NOT_IMPORTABLE")
                } else {
                    let existing = f.made.contains_key(&id);
                    let new = f.made.entry(id.clone()).or_insert_with(|| format!("sbx_{id}")).clone();
                    f.status.entry(new.clone()).or_insert("running");
                    if f.lose_answers > 0 {
                        f.lose_answers -= 1;
                        return Ok(());
                    }
                    let secrets = if existing { json!([]) } else { json!(["GITHUB_TOKEN"]) };
                    (if existing { 200 } else { 201 }, json!({"sandbox_id": new, "image_id": "img_1", "status": "queued", "existing": existing, "v0_labeled": true,
                        "warnings": ["volume /data was not imported"], "secret_env_vars": secrets}))
                }
            }
            ("GET", ["sandboxes", id]) => match f.status.get(*id) {
                Some(s) => (200, json!({"id": id, "name": "n", "status": s, "cpu": 0.5, "cores_max": 1.0, "memory_mib": 1024, "disk_mib": 3072, "port_map": [], "region_id": "earth",
                    "class": "linux", "labels": {"team": "ai"}, "user": "daytona", "imported_from": {"platform": "v0", "id": id.trim_start_matches("sbx_")},
                    "lifecycle_policy": {"wake_on_request": false, "idle_expiry_seconds": 900}})),
                None => error(404, "NOT_FOUND"),
            },
            ("GET", ["sandboxes", _, "network-policy"]) => (200, json!({"desired_revision": 1, "desired": f.rules})),
            ("POST", ["sandboxes", id, "stop"]) => {
                f.status.insert(id.to_string(), "stopped");
                (202, json!({"id": id, "status": "stopping"}))
            }
            _ => error(404, "NO_SUCH_PATH"),
        }
    };
    drop(f);
    let text = answer.to_string();
    write!(c, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
}

/// Applies the same lists as the rule pack, and can refuse everything.
#[derive(Default)]
struct Lists {
    approved: Vec<String>,
    imported: Vec<String>,
    asked: Vec<Step>,
    refuse: bool,
}

impl Gate for Lists {
    fn allow(&mut self, step: &Step) -> Result<()> {
        self.asked.push(step.clone());
        let ok = match step {
            Step::Scan => true,
            Step::Import(s) => self.approved.contains(s),
            Step::Stop(s) => self.imported.contains(s),
        };
        ensure!(ok && !self.refuse, "blocked by Swytchcode policy: test");
        Ok(())
    }
    fn open(&mut self, approved: &[String], imported: &[String]) -> Result<()> {
        (self.approved, self.imported) = (approved.to_vec(), imported.to_vec());
        Ok(())
    }
}

struct Rig {
    fake: Arc<Mutex<Fake>>,
    client: Client,
    gate: Lists,
    dir: tempfile::TempDir,
    _env: std::sync::MutexGuard<'static, ()>,
}

impl Rig {
    fn new(ids: &[(&str, &str)]) -> Rig {
        // Plans are sealed, and other tests change the key.
        let _env = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("SWYTCHDRIVE_HOME", dir.path());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "daytona");
        crate::vault::forget_keys();
        let rules = json!({"version": 2, "block_all": true, "allow_cidrs": [], "allow_domains": ["api.github.com"]});
        let fake = Arc::new(Mutex::new(Fake { v0: ids.iter().map(|(id, s)| sandbox(id, s)).collect(), rules, ..Default::default() }));
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let f2 = fake.clone();
        std::thread::spawn(move || l.incoming().flatten().for_each(|c| drop(serve(f2.clone(), c))));
        let client = Client::new(&url, &format!("{url}/v0"), KEY, Arc::new(AtomicBool::new(false)));
        Rig { fake, client, gate: Lists::default(), dir, _env }
    }
    fn plan(&mut self) -> (String, Plan) {
        let p = Plan::make(&self.client, &mut self.gate, &[], |_, _| ()).unwrap();
        (keep(self.dir.path(), &p).unwrap(), p)
    }
    fn import(&mut self, hash: &str) -> Result<Plan> {
        import(self.dir.path(), hash, &self.client, &mut self.gate, &Options::default(), |_| ())
    }
    fn calls(&self, part: &str) -> usize {
        self.fake.lock().unwrap().log.iter().filter(|l| l.contains(part)).count()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        std::env::remove_var("SWYTCHDRIVE_HOME");
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        crate::vault::forget_keys();
    }
}

#[test]
fn a_plan_is_imported_checked_and_stopped_once() {
    let mut r = Rig::new(&[("b", "archived"), ("a", "archived"), ("c", "stopped"), ("unread", "archived")]);
    r.fake.lock().unwrap().busy = 1;
    let (hash, plan) = r.plan();
    assert_eq!((plan.entries.len(), plan.to_import()), (4, 3));
    assert!(plan.entries[2].skip.as_ref().unwrap().contains("not archived"));
    assert!(plan.entries[0].notes.iter().any(|n| n.contains("/data")));
    assert!(plan.entries[3].settings.is_none() && plan.entries[3].notes[0].contains("could not be read"));
    assert_eq!(r.calls("POST"), 0, "a plan changes nothing");

    let done = r.import(&hash).unwrap();
    assert_eq!(done.count(Status::Verified), 3, "{done:#?}");
    let p = &done.entries[0].progress;
    assert_eq!((p.sandbox_id.as_deref(), p.stopped, p.secret_env_vars.as_slice()), (Some("sbx_a"), true, ["GITHUB_TOKEN".to_string()].as_slice()));
    assert!(p.differences.is_empty(), "{:?}", p.differences);
    assert_eq!(r.calls("/stop"), 3);
    assert!(r.gate.approved.is_empty() && r.gate.imported.is_empty(), "lists are closed again");

    // Again: nothing is asked for a second time, and the secret names are still there.
    let posts = r.calls("POST");
    assert_eq!(r.import(&hash).unwrap().entries[0].progress, *p);
    assert_eq!(r.calls("POST"), posts);

    // A new plan leaves them out, and is another plan.
    let (next, plan) = r.plan();
    assert!(next != hash && plan.to_import() == 0);
    assert!(load(r.dir.path(), Some(&hash)).unwrap().1.entries[0].progress.secret_env_vars.len() == 1, "the finished plan is kept");

    let text = report(r.dir.path(), &hash, &done).unwrap();
    assert!(text.contains("GITHUB_TOKEN") && text.contains("\"complete\": true") && !text.contains("s3cret"));
    assert!(crate::report::verify(&crate::report::sign(&text, &[3; 64]).unwrap(), None).is_ok());
}

#[test]
fn a_lost_answer_makes_no_duplicate_and_is_said() {
    let mut r = Rig::new(&[("a", "archived")]);
    r.fake.lock().unwrap().lose_answers = 1;
    let (hash, _) = r.plan();
    let done = r.import(&hash).unwrap();
    let p = &done.entries[0].progress;
    assert_eq!((p.status, p.existing, p.stopped), (Status::Verified, true, false));
    assert_eq!(r.fake.lock().unwrap().made.len(), 1);
    assert!(by_hand(&done.entries[0])[0].contains("unknown"));
}

#[test]
fn a_saved_plan_opens_after_the_key_is_replaced() {
    let mut r = Rig::new(&[("a", "archived")]);
    let (hash, _) = r.plan();
    let file = r.dir.path().join(DIR).join(format!("{hash}.sdv"));
    let before = std::fs::read(&file).unwrap();
    crate::keys::rotate(r.dir.path()).unwrap();
    assert!(std::fs::read(&file).unwrap() != before);
    assert_eq!(load(r.dir.path(), Some(&hash)).unwrap().1.to_import(), 1);
}

#[test]
fn a_crash_after_asking_goes_on_from_there() {
    let mut r = Rig::new(&[("a", "archived")]);
    let (hash, mut plan) = r.plan();
    plan.entries[0].progress.status = Status::Asked;
    plan.save(r.dir.path(), &hash).unwrap();
    r.fake.lock().unwrap().made.insert("a".into(), "sbx_a".into());
    r.fake.lock().unwrap().status.insert("sbx_a".into(), "running");
    let done = r.import(&hash).unwrap();
    assert_eq!((done.count(Status::Verified), done.entries[0].progress.existing), (1, true));
}

#[test]
fn a_sandbox_that_changed_after_the_approval_is_not_imported() {
    let mut r = Rig::new(&[("a", "archived"), ("b", "archived")]);
    let (hash, _) = r.plan();
    r.fake.lock().unwrap().v0[0]["last_backup_at"] = json!("2027-01-01T00:00:00Z");
    let done = r.import(&hash).unwrap();
    assert!(done.entries[0].progress.error.as_ref().unwrap().contains("changed after the plan"));
    assert_eq!(done.entries[1].progress.status, Status::Verified);
    assert_eq!(r.calls("sandboxes/a/import"), 0);
}

#[test]
fn nothing_is_imported_without_the_right_hash_or_a_yes_from_the_policies() {
    let mut r = Rig::new(&[("a", "archived")]);
    let (hash, mut plan) = r.plan();
    assert!(r.import(&"0".repeat(64)).is_err() && r.import("").is_err());
    r.gate.refuse = true;
    assert!(r.import(&hash).unwrap_err().to_string().contains("blocked by Swytchcode"));
    // A plan file edited under its old name.
    plan.entries[0].sandbox.name = "other".into();
    plan.save(r.dir.path(), &hash).unwrap();
    r.gate.refuse = false;
    assert!(r.import(&hash).unwrap_err().to_string().contains("was changed"));
    assert_eq!(r.calls("POST"), 0);
}

#[test]
fn one_refused_sandbox_does_not_stop_the_others_but_a_refused_key_does() {
    let mut r = Rig::new(&[("a", "archived"), ("b", "archived")]);
    let (hash, _) = r.plan();
    r.fake.lock().unwrap().refuse.insert("a".into(), (409, "V0_SANDBOX_NOT_IMPORTABLE"));
    let done = r.import(&hash).unwrap();
    assert_eq!((done.entries[0].progress.status, done.entries[1].progress.status), (Status::Failed, Status::Verified));
    // Running it again tries the failed one again.
    r.fake.lock().unwrap().refuse.clear();
    assert_eq!(r.import(&hash).unwrap().count(Status::Verified), 2);

    drop(r);
    let mut r = Rig::new(&[("a", "archived"), ("b", "archived")]);
    let (hash, _) = r.plan();
    r.fake.lock().unwrap().refuse.insert("a".into(), (403, "V0_MIGRATION_DEFAULT_PROJECT_ONLY"));
    let e = r.import(&hash).unwrap_err().to_string();
    assert!(crate::errors::explain(&e).contains("E-702"), "{e}");
    assert_eq!(r.calls("sandboxes/b/import"), 0);
    assert!(r.gate.approved.is_empty(), "lists are closed after an error too");
}

#[test]
fn a_copy_with_a_more_open_network_does_not_count_and_is_stopped() {
    for rules in [Value::Null, json!({"version": 2, "block_all": true, "allow_cidrs": ["0.0.0.0/0"]}), json!({"version": 2, "block_all": true, "allow_cidrs": [], "allow_domains": ["*.com"]})] {
        let mut r = Rig::new(&[("a", "archived")]);
        r.fake.lock().unwrap().rules = rules;
        let (hash, _) = r.plan();
        let done = r.import(&hash).unwrap();
        let p = &done.entries[0].progress;
        assert!(p.status == Status::Failed && p.stopped && p.error.as_ref().unwrap().contains("network"), "{p:?}");
        // The person sets the policy; the check then passes without another import.
        r.fake.lock().unwrap().rules = json!({"version": 2, "block_all": true, "allow_cidrs": [], "allow_domains": ["api.github.com"]});
        let done = verify(r.dir.path(), None, &r.client, &mut r.gate, &Options::default(), |_| ()).unwrap();
        assert_eq!(done.count(Status::Verified), 1);
        assert_eq!(r.calls("/import"), 1);
    }
}

#[test]
fn a_slow_start_is_finished_by_verify_and_a_failed_one_is_reported() {
    let mut r = Rig::new(&[("a", "archived"), ("b", "archived")]);
    r.fake.lock().unwrap().status.extend([("sbx_a".to_string(), "queued"), ("sbx_b".to_string(), "failed")]);
    let (hash, _) = r.plan();
    let now = Options { start_seconds: 0, ..Default::default() };
    let done = import(r.dir.path(), &hash, &r.client, &mut r.gate, &now, |_| ()).unwrap();
    assert_eq!((done.entries[0].progress.status, done.entries[1].progress.status), (Status::Imported, Status::Failed));
    assert_eq!(done.entries[0].progress.secret_env_vars.len(), 1);
    r.fake.lock().unwrap().status.insert("sbx_a".into(), "running");
    let done = verify(r.dir.path(), Some(&hash), &r.client, &mut r.gate, &now, |_| ()).unwrap();
    assert!(done.entries[0].progress.status == Status::Verified && done.entries[0].progress.stopped);
}

#[test]
fn a_sandbox_left_running_on_request_is_not_stopped_by_a_later_check() {
    let mut r = Rig::new(&[("a", "archived")]);
    let (hash, _) = r.plan();
    import(r.dir.path(), &hash, &r.client, &mut r.gate, &Options { keep_running: true, ..Default::default() }, |_| ()).unwrap();
    verify(r.dir.path(), None, &r.client, &mut r.gate, &Options::default(), |_| ()).unwrap();
    assert_eq!(r.calls("/stop"), 0);
}

#[test]
fn ctrl_c_stops_between_sandboxes_and_loses_nothing() {
    let mut r = Rig::new(&[("a", "archived"), ("b", "archived")]);
    let (hash, _) = r.plan();
    let stop = r.client.stop.clone();
    let done = import(r.dir.path(), &hash, &r.client, &mut r.gate, &Options::default(), |_| stop.store(true, Ordering::SeqCst)).unwrap();
    assert_eq!((done.count(Status::Verified), done.count(Status::Planned)), (1, 1));
    r.client.stop.store(false, Ordering::SeqCst);
    assert_eq!(r.import(&hash).unwrap().count(Status::Verified), 2);
}

#[test]
fn a_wrong_key_is_named_and_never_shown() {
    let mut r = Rig::new(&[("a", "archived")]);
    r.client = Client::new("http://127.0.0.1:9", "http://127.0.0.1:9", KEY, Arc::new(AtomicBool::new(true)));
    let e = format!("{:#}", r.client.list().unwrap_err());
    assert!(!e.contains(KEY));
}
