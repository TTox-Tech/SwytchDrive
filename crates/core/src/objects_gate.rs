//! Object copies behind Swytchcode policies.
//!
//! Swytchcode's catalog has no S3, R2 or OCI provider, and `swy exec` is not built to carry file
//! bytes. So before each batch the engine sends a small, name-free description of it (an
//! [`Intent`]) through `swy exec` to SwytchDrive's own provider, `swytchdrive.engine`. Its endpoint
//! is a listener inside this process on a random loopback port. Swytchcode only forwards the call
//! if every policy allows it; the listener then hands back a one-time grant, and the batch runs
//! only if that grant comes back through `swy`. A blocked call never reaches the listener.
//!
//! The objects project is separate from the Drive project, so neither rule pack can loosen the
//! other.

use crate::swy::{Call, Swy, SwyError};
use anyhow::{anyhow, bail, ensure, Context, Result};
use rand_core::{OsRng, RngCore};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use swytchdrive_objects::{run::{Gate, Intent}, Endpoint};

pub const PROVIDER: &str = "swytchdrive.engine";
pub const VERSION: &str = "1.0.0";
pub const TOOL: &str = "swytchdrive.engine.intent.copy_batch";
/// swy reads this per call; without it the provider points at the discard port and fails closed.
pub const BASE_URL_ENV: &str = "SWYTCHCODE_BASE_URL_SWYTCHDRIVE_ENGINE_PRODUCTION";
pub const DEST_LIST: &str = "lists/objects_destinations.txt";
const TENANT: &str = "swytchdrive-objects";
const PATH: &str = "/v1/intents/copy-batch";
const MAX_BODY: usize = 16 * 1024;

pub const POLICIES: &str = include_str!("../../../policies/objects/policies.json");
const WREKENFILE: &str = include_str!("../../../policies/objects/wrekenfile.yaml");
const METHODS: &str = include_str!("../../../policies/objects/methods.json");

/// The objects project lives next to the Drive project, with its own rule pack.
pub fn project_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("swy-objects")
}

/// One of SwytchDrive's own Swytchcode providers: its definition, its tools and its rule pack.
pub(crate) struct Provider {
    pub name: &'static str,
    /// Its folder under `.swytchcode/integrations/`, without the version.
    pub library: &'static str,
    pub version: &'static str,
    pub wrekenfile: &'static str,
    pub methods: &'static str,
    pub tools: &'static [&'static str],
    pub policies: &'static str,
    pub lists: &'static [&'static str],
}

const ENGINE: Provider = Provider {
    name: PROVIDER,
    library: "swytchdrive/engine",
    version: VERSION,
    wrekenfile: WREKENFILE,
    methods: METHODS,
    tools: &[TOOL],
    policies: POLICIES,
    lists: &[DEST_LIST],
};

pub fn setup(swy: &Swy) -> Result<()> {
    install(swy, &ENGINE)
}

/// Install the provider, its methods and the rule pack (idempotent). Never replaces a rule pack
/// that differs from this build's.
pub(crate) fn install(swy: &Swy, p: &Provider) -> Result<()> {
    swy.check_existing_pack(p.policies)?;
    swy.init_project()?;
    let lib = swy.policy_file(&format!("{}/{}", p.library, p.version));
    std::fs::create_dir_all(&lib)?;
    std::fs::write(lib.join("wrekenfile.yaml"), p.wrekenfile)?;
    std::fs::write(lib.join("methods.json"), p.methods)?;
    merge_json(&swy.policy_file("manifest.json"), &[p.name], json!({
        "version": p.version,
        // Port 9 (discard): if the per-run base URL is ever missing, the call fails instead of
        // reaching anything.
        "sandbox_endpoint": "http://127.0.0.1:9",
        "production_endpoint": "http://127.0.0.1:9",
        "methods": p.tools.len(),
        "auth": {"type": "none"}
    }))?;
    merge_json(&swy.project.join(".swytchcode/tooling.json"), &["integrations", p.name], json!({"version": p.version}))?;
    for tool in p.tools {
        swy.run(&["add", "method", tool])?;
        ensure!(swy.missing_methods(&[tool]).is_empty(), "Swytchcode did not enable {tool}");
    }
    let pack = swy.policy_file("policies.json");
    if !pack.exists() {
        std::fs::write(&pack, p.policies)?;
    }
    for list in p.lists {
        if !swy.policy_file(list).exists() {
            swy.set_list(list, &[])?;
        }
    }
    swy.run(&["policy", "validate"])?;
    Ok(())
}

/// Set `value` at `path` inside a JSON file, creating the file and objects on the way.
fn merge_json(file: &Path, path: &[&str], value: Value) -> Result<()> {
    let mut root: Value = match std::fs::read(file) {
        Ok(b) => serde_json::from_slice(&b).with_context(|| format!("parsing {}", file.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(e.into()),
    };
    let mut at = &mut root;
    for (i, key) in path.iter().enumerate() {
        let obj = at.as_object_mut().with_context(|| format!("{} is not a JSON object at {key}", file.display()))?;
        if i + 1 == path.len() {
            obj.insert(key.to_string(), value);
            break;
        }
        at = obj.entry(key.to_string()).or_insert_with(|| json!({}));
    }
    std::fs::write(file, serde_json::to_vec_pretty(&root)?)?;
    Ok(())
}

/// The destinations a person approved: `<name>@<hash of its settings>`, see [`Endpoint::approval`].
/// An entry from before F-205 is a bare name and no longer allows anything.
pub fn destinations(swy: &Swy) -> Result<Vec<String>> {
    match std::fs::read_to_string(swy.policy_file(DEST_LIST)) {
        Ok(s) => Ok(s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

/// The endpoint name of an entry on the approved list.
pub fn name_of(entry: &str) -> &str {
    entry.split('@').next().unwrap_or(entry)
}

/// Approve this endpoint, as it is set up now, as a copy destination. A person's action only: no
/// assistant tool calls this.
pub fn approve(swy: &Swy, e: &Endpoint) -> Result<Vec<String>> {
    e.check()?;
    change(swy, &e.name, Some(e.approval()))
}

/// Take the approval back, whatever settings it was given for.
pub fn withdraw(swy: &Swy, name: &str) -> Result<Vec<String>> {
    change(swy, name, None)
}

fn change(swy: &Swy, name: &str, entry: Option<String>) -> Result<Vec<String>> {
    let mut list = destinations(swy)?;
    list.retain(|n| name_of(n) != name);
    list.extend(entry);
    list.sort();
    swy.set_list(DEST_LIST, &list.iter().map(String::as_str).collect::<Vec<_>>())?;
    Ok(list)
}

/// Would Swytchcode let anything be copied from `src` to `dst`? The same question as before a
/// batch, asked before the agent may save such a move. Nothing is sent and nothing is billed.
pub fn check(swy: &Swy, src: &Endpoint, dst: &Endpoint) -> Result<()> {
    ensure!(swy.missing_methods(&[TOOL]).is_empty() && swy.policy_file("policies.json").exists(), "No storage destination is allowed yet. The person allows one on its page under Accounts.");
    let intent = Intent {
        job_id: "0".repeat(64),
        batch: 1,
        source: src.name.clone(),
        source_kind: src.kind().into(),
        source_bucket: src.bucket().into(),
        dest: dst.approval(),
        dest_kind: dst.kind().into(),
        dest_bucket: dst.bucket().into(),
        dest_prefix: String::new(),
        objects: 1,
        bytes: 1,
    };
    Ok(swy.would_allow(TOOL, TENANT, &Call { body: Some(serde_json::to_value(intent)?), ..Default::default() })?)
}

#[derive(Default)]
struct Slot {
    /// The path and body of the one request it may answer.
    expected: Option<(&'static str, Value)>,
    grant: Option<String>,
}

/// One-request-at-a-time HTTP listener on 127.0.0.1. It answers only the intent it was told to
/// expect, once, with a fresh random grant.
pub struct Listener {
    addr: SocketAddr,
    slot: Arc<Mutex<Slot>>,
}

impl Listener {
    pub fn start() -> Result<Listener> {
        let l = TcpListener::bind("127.0.0.1:0").context("opening the local policy listener")?;
        let addr = l.local_addr()?;
        let slot = Arc::new(Mutex::new(Slot::default()));
        let s2 = slot.clone();
        std::thread::spawn(move || {
            for conn in l.incoming().flatten() {
                let _ = serve(conn, &s2);
            }
        });
        Ok(Listener { addr, slot })
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    fn expect(&self, path: &'static str, body: Value) {
        *self.slot.lock().expect("slot") = Slot { expected: Some((path, body)), grant: None };
    }

    fn take_grant(&self) -> Option<String> {
        let mut s = self.slot.lock().expect("slot");
        s.expected = None;
        s.grant.take()
    }
}

fn serve(conn: TcpStream, slot: &Mutex<Slot>) -> Result<()> {
    conn.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut r = BufReader::new(conn.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut len = None;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse::<usize>().ok();
            }
        }
    }
    let (status, reply) = match len {
        Some(n) if n <= MAX_BODY && line.starts_with("POST /v1/intents/") => {
            let mut body = vec![0; n];
            r.read_exact(&mut body)?;
            let got: Option<Value> = serde_json::from_slice(&body).ok();
            let path = line.split(' ').nth(1).unwrap_or_default();
            let mut s = slot.lock().expect("slot");
            if s.grant.is_none() && matches!((&got, &s.expected), (Some(g), Some((p, e))) if g == e && *p == path) {
                let mut b = [0u8; 32];
                OsRng.fill_bytes(&mut b);
                let g: String = b.iter().map(|x| format!("{x:02x}")).collect();
                s.grant = Some(g.clone());
                ("200 OK", json!({ "grant": g }))
            } else {
                ("409 Conflict", json!({ "error": "this intent was not expected" }))
            }
        }
        _ => ("400 Bad Request", json!({ "error": "unsupported request" })),
    };
    let text = reply.to_string();
    let mut w = conn;
    write!(w, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())?;
    Ok(())
}

/// The real gate: every batch goes through `swy exec` and the objects rule pack.
pub struct SwyGate {
    swy: Swy,
    listener: Listener,
}

impl SwyGate {
    /// `swy` must point at the objects project (see [`project_dir`]).
    pub fn new(mut swy: Swy) -> Result<SwyGate> {
        ensure!(
            swy.missing_methods(&[TOOL]).is_empty() && swy.policy_file("policies.json").exists(),
            "Object copies are not set up with Swytchcode yet. Run: swytchdrive objects setup"
        );
        let listener = Listener::start()?;
        swy.env.retain(|(k, _)| k != BASE_URL_ENV);
        swy.env.push((BASE_URL_ENV.into(), listener.base_url()));
        Ok(SwyGate { swy, listener })
    }
}

impl Gate for SwyGate {
    fn allow(&mut self, intent: &Intent) -> Result<()> {
        ask(&self.swy, &self.listener, TOOL, TENANT, PATH, serde_json::to_value(intent)?)
    }
}

/// Ask Swytchcode about one step: Ok only if every policy allowed it and this step's own grant
/// came back through `swy`. `swy` must have the listener as the provider's base URL.
pub(crate) fn ask(swy: &Swy, listener: &Listener, tool: &str, tenant: &str, path: &'static str, body: Value) -> Result<()> {
    listener.expect(path, body.clone());
    let r = swy.exec(tool, tenant, &Call { body: Some(body), ..Default::default() });
    let issued = listener.take_grant();
    match r {
        Ok(v) => match (issued, v.get("grant").and_then(Value::as_str)) {
            (Some(a), Some(b)) if a == b => Ok(()),
            _ => bail!("Swytchcode answered, but not with this step's grant; nothing was done"),
        },
        // swy reports its anonymous quota with the same exit code as a policy block.
        Err(SwyError::Blocked(m)) if m.contains("anonymous use is limited") => {
            Err(anyhow!("Swytchcode needs a sign-in or API key for more checks: run `swytchdrive login` or `swytchdrive token`"))
        }
        Err(SwyError::Blocked(m)) => Err(anyhow!("blocked by Swytchcode policy: {m}")),
        Err(SwyError::NeedsApproval(m)) => Err(anyhow!("waiting for approval in Swytchcode: {m}. Run it again once it is approved")),
        Err(e) => Err(anyhow!("the Swytchcode policy check did not complete: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(addr: &str, body: &str) -> String {
        let mut c = TcpStream::connect(addr).unwrap();
        write!(c, "POST {PATH} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn listener_grants_only_the_expected_intent_once() {
        let l = Listener::start().unwrap();
        let addr = l.base_url().trim_start_matches("http://").to_string();
        assert!(post(&addr, r#"{"dest":"x"}"#).starts_with("HTTP/1.1 409"), "nothing expected yet");
        l.expect("/v1/intents/other", json!({"dest": "x", "bytes": 1}));
        assert!(post(&addr, r#"{"dest":"x","bytes":1}"#).starts_with("HTTP/1.1 409"), "another step's path");
        l.expect(PATH, json!({"dest": "x", "bytes": 1}));
        assert!(post(&addr, r#"{"dest":"y","bytes":1}"#).starts_with("HTTP/1.1 409"));
        let ok = post(&addr, r#"{"bytes":1,"dest":"x"}"#);
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(post(&addr, r#"{"bytes":1,"dest":"x"}"#).starts_with("HTTP/1.1 409"), "one grant per intent");
        let g = l.take_grant().unwrap();
        assert!(ok.contains(&g) && g.len() == 64);
        assert!(l.take_grant().is_none());
    }

    #[test]
    fn listener_refuses_other_paths_and_big_bodies() {
        let l = Listener::start().unwrap();
        l.expect(PATH, json!({}));
        let addr = l.base_url().trim_start_matches("http://").to_string();
        let mut c = TcpStream::connect(&addr).unwrap();
        write!(c, "POST /other HTTP/1.1\r\nContent-Length: 2\r\n\r\n{{}}").unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 400"));
        let mut c = TcpStream::connect(&addr).unwrap();
        write!(c, "POST {PATH} HTTP/1.1\r\nContent-Length: {}\r\n\r\n", MAX_BODY + 1).unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 400"));
        assert!(l.take_grant().is_none());
    }

    #[test]
    fn destinations_are_validated_and_kept_sorted() {
        let dir = tempfile::tempdir().unwrap();
        let swy = Swy { bin: PathBuf::new(), project: dir.path().to_owned(), token: None, audit_dir: None, env: vec![] };
        let disk = |name: &str, root: &str| -> Endpoint { serde_json::from_value(json!({"name": name, "kind": "local", "root": root})).unwrap() };
        let (a, b) = (disk("aws-a", "/x"), disk("r2-b", "/y"));
        swy.set_list(DEST_LIST, &["aws-a"]).unwrap();
        assert_eq!(approve(&swy, &b).unwrap(), ["aws-a".to_string(), b.approval()]);
        assert_eq!(approve(&swy, &a).unwrap(), [a.approval(), b.approval()], "replaces the old bare name");
        // The same name pointing somewhere else is not approved, and approving it drops the old one.
        let moved = disk("aws-a", "/elsewhere");
        assert!(!destinations(&swy).unwrap().contains(&moved.approval()));
        assert_eq!(approve(&swy, &moved).unwrap(), [moved.approval(), b.approval()]);
        assert_eq!(withdraw(&swy, "r2-b").unwrap(), [moved.approval()]);
        assert!(approve(&swy, &disk("Evil\nname", "/z")).is_err());
        assert_eq!(destinations(&swy).unwrap(), [moved.approval()]);
    }

    #[test]
    fn merge_json_keeps_other_entries() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("m.json");
        std::fs::write(&f, r#"{"google.drive":{"version":"9"},"integrations":{"a":1}}"#).unwrap();
        merge_json(&f, &["integrations", PROVIDER], json!({"version": VERSION})).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(v["google.drive"]["version"], "9");
        assert_eq!(v["integrations"]["a"], 1);
        assert_eq!(v["integrations"][PROVIDER]["version"], VERSION);
    }
}
