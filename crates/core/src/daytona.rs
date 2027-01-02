//! Moving archived Daytona v0 sandboxes to the new Daytona, in bulk and with one approval.
//!
//! Scan, plan, approve, import, check, report. Daytona makes each copy itself, from the last
//! backup of the v0 sandbox. SwytchDrive decides which ones, asks Swytchcode before every import
//! and every stop (see `policies/daytona`), and writes down what Daytona answers.
//!
//! * The approval is the plan's hash. A changed plan has another hash.
//! * `force` is never sent, so repeating an import finds the first one's sandbox.
//! * The names of secret variables come only in the answer that makes the sandbox. They are saved
//!   before anything else happens. If that answer is lost, the report says so.
//! * Nothing is deleted. Daytona adds the label `daytona.io/migrated-to` to the v0 sandbox.

pub mod api;

use crate::objects_gate::{ask, install, Listener, Provider};
use crate::swy::{Call, Swy};
use anyhow::{anyhow, bail, ensure, Context, Result};
use api::{plain_id, Client, Failure, Rules, Sandbox, Settings, V0Sandbox};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub const POLICIES: &str = include_str!("../../../policies/daytona/policies.json");
const SCAN: &str = "swytchdrive.daytona.intent.scan";
const IMPORT: &str = "swytchdrive.daytona.intent.import_sandbox";
const STOP: &str = "swytchdrive.daytona.intent.stop_sandbox";
const APPROVED: &str = "lists/daytona_sandboxes.txt";
const IMPORTED: &str = "lists/daytona_imported.txt";
const TENANT: &str = "swytchdrive-daytona";
const BASE_URL_ENV: &str = "SWYTCHCODE_BASE_URL_SWYTCHDRIVE_DAYTONA_PRODUCTION";
/// How long one import may take to start: its image is converted first.
const START_SECONDS: u64 = 15 * 60;

const PROVIDER: Provider = Provider {
    name: "swytchdrive.daytona",
    library: "swytchdrive/daytona",
    version: "1.0.0",
    wrekenfile: include_str!("../../../policies/daytona/wrekenfile.yaml"),
    methods: include_str!("../../../policies/daytona/methods.json"),
    tools: &[SCAN, IMPORT, STOP],
    policies: POLICIES,
    lists: &[APPROVED, IMPORTED],
};

/// The Daytona project has its own rule pack, so no other pack can loosen it.
pub fn project_dir(data: &Path) -> PathBuf {
    data.join("swy-daytona")
}

pub fn setup(swy: &Swy) -> Result<()> {
    install(swy, &PROVIDER)
}

fn ready(swy: &Swy) -> Result<()> {
    ensure!(
        swy.missing_methods(PROVIDER.tools).is_empty() && swy.policy_file("policies.json").exists(),
        "Daytona moves are not set up with Swytchcode yet. Run: swytchdrive daytona setup"
    );
    swy.check_existing_pack(POLICIES)
}

// ---------- the policy check before each step ----------

/// A step that needs a yes from Swytchcode.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Scan,
    /// `<v0 id>@<plan hash>`
    Import(String),
    /// The new sandbox's id.
    Stop(String),
}

pub trait Gate {
    fn allow(&mut self, step: &Step) -> Result<()>;
    /// What may be imported and stopped from now on.
    fn open(&mut self, approved: &[String], imported: &[String]) -> Result<()>;
}

pub struct SwyGate {
    swy: Swy,
    listener: Listener,
}

impl SwyGate {
    pub fn new(mut swy: Swy) -> Result<SwyGate> {
        ready(&swy)?;
        let listener = Listener::start()?;
        swy.env.push((BASE_URL_ENV.into(), listener.base_url()));
        Ok(SwyGate { swy, listener })
    }
}

impl Gate for SwyGate {
    fn allow(&mut self, step: &Step) -> Result<()> {
        let (tool, path, body) = match step {
            Step::Scan => (SCAN, "/v1/intents/scan", json!({ "limit": api::PAGE })),
            Step::Import(s) => (IMPORT, "/v1/intents/import-sandbox", json!({ "sandbox": s, "force": false })),
            Step::Stop(s) => (STOP, "/v1/intents/stop-sandbox", json!({ "sandbox": s })),
        };
        ask(&self.swy, &self.listener, tool, TENANT, path, body)
    }

    fn open(&mut self, approved: &[String], imported: &[String]) -> Result<()> {
        let list = |file, v: &[String]| self.swy.set_list(file, &v.iter().map(String::as_str).collect::<Vec<_>>());
        list(APPROVED, approved)?;
        list(IMPORTED, imported)
    }
}

/// Would the installed policies allow this import now? Nothing is sent to Daytona or billed.
/// `force` shows that a forced import is refused; SwytchDrive has no way to send one.
pub fn explain(swy: &Swy, v0_id: &str, plan: &str, force: bool) -> Result<()> {
    ready(swy)?;
    let body = json!({ "sandbox": format!("{v0_id}@{plan}"), "force": force });
    Ok(swy.would_allow(IMPORT, TENANT, &Call { body: Some(body), ..Default::default() })?)
}

// ---------- the plan ----------

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Planned,
    /// The import was asked for and no answer is saved.
    Asked,
    Imported,
    /// It started, and its settings are at least as strict as planned.
    Verified,
    Failed,
    /// Left out by the plan.
    Skipped,
}

/// What happened to one sandbox. Not part of the plan's hash.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub status: Status,
    pub sandbox_id: Option<String>,
    /// Daytona said an earlier import exists, so this run did not make the sandbox and does not
    /// stop it, and its secret names are unknown.
    pub existing: bool,
    pub secret_env_vars: Vec<String>,
    /// Daytona's own list of what it did not carry over.
    pub warnings: Vec<String>,
    pub v0_labeled: bool,
    pub differences: Vec<String>,
    pub stopped: bool,
    /// The person asked to keep it running, so a later check does not stop it either.
    pub left_running: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub sandbox: V0Sandbox,
    /// None when v0 did not answer for it.
    pub settings: Option<Settings>,
    /// Why it is left out.
    pub skip: Option<String>,
    /// What will not be the same after the import.
    pub notes: Vec<String>,
    #[serde(default)]
    pub progress: Progress,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub made_at: String,
    pub entries: Vec<Entry>,
}

/// True for every sandbox, so it is said once.
pub const GENERAL_NOTES: &[&str] = &[
    "Each import is a copy of the last backup. Changes after that time are not in it.",
    "The sandbox id and its preview addresses change. Code that uses them needs the new id.",
    "Running programs and memory are not carried over.",
    "Secret values are not carried over. Their names are shown after the import; set them again on the new sandbox.",
    "A limit that Daytona v0 puts on the network of a whole organization is not a setting of the sandbox, so it is not in this plan. Set a network policy if you rely on it.",
    "Daytona adds the label daytona.io/migrated-to to the v0 sandbox. Nothing else on v0 changes.",
];

fn why_not(s: &V0Sandbox) -> Option<String> {
    if !plain_id(&s.v0_id) {
        return Some("Its id has an unknown form.".into());
    }
    if let Some(id) = &s.imported_sandbox_id {
        return Some(format!("Already imported as {id}."));
    }
    if s.importable {
        return None;
    }
    if !s.status.eq_ignore_ascii_case("archived") && s.class.eq_ignore_ascii_case("container") {
        return Some(format!("It is {}, not archived. Stop and archive it on Daytona v0, then plan again.", s.status));
    }
    Some(s.reason.clone().unwrap_or_else(|| format!("Daytona cannot import it (class {}, {}).", s.class, s.status)))
}

fn notes(s: &V0Sandbox, settings: Option<&Settings>) -> Vec<String> {
    let mut out = vec![];
    if s.last_backup_at.is_none() {
        out.push("Daytona names no backup time for it.".into());
    }
    let Some(x) = settings else {
        out.push("Its settings could not be read from Daytona v0, so volumes, network rules and timers cannot be compared.".into());
        return out;
    };
    for p in &x.volume_paths {
        out.push(format!("The volume at {p} is not carried over."));
    }
    if x.proxy {
        out.push("Its outbound proxy is not carried over. Set it in the new sandbox's network policy.".into());
    }
    if let Some(m) = x.auto_delete_min {
        out.push(format!("It deletes itself {m} minutes after a stop on v0. The new one will not."));
    }
    out
}

impl Plan {
    /// List every sandbox and read the settings of those that can be imported. Changes nothing.
    /// `select` keeps only these v0 ids.
    pub fn make(client: &Client, gate: &mut dyn Gate, select: &[String], mut seen: impl FnMut(usize, usize)) -> Result<Plan> {
        gate.allow(&Step::Scan)?;
        let mut all = client.list()?;
        if let Some(missing) = select.iter().find(|id| !all.iter().any(|s| s.v0_id == **id)) {
            bail!("Daytona v0 has no sandbox {missing}.");
        }
        all.retain(|s| select.is_empty() || select.contains(&s.v0_id));
        all.sort_by(|a, b| a.v0_id.cmp(&b.v0_id));
        let total = all.len();
        let mut entries = vec![];
        for (i, sandbox) in all.into_iter().enumerate() {
            seen(i + 1, total);
            let skip = why_not(&sandbox);
            let settings = if skip.is_none() {
                match client.settings(&sandbox.v0_id) {
                    Ok(s) => Some(s),
                    Err(e) => {
                        ensure!(!client.stop.load(Ordering::SeqCst), STOPPED);
                        crate::applog::warn(format!("Daytona v0 settings not read: {:#}", anyhow::Error::from(e)));
                        None
                    }
                }
            } else {
                None
            };
            let notes = if skip.is_none() { notes(&sandbox, settings.as_ref()) } else { vec![] };
            let status = if skip.is_some() { Status::Skipped } else { Status::Planned };
            entries.push(Entry { sandbox, settings, skip, notes, progress: Progress { status, ..Default::default() } });
        }
        Ok(Plan { made_at: crate::audit::now(), entries })
    }

    /// Everything a person sees in the plan, and nothing that changes while it runs.
    pub fn hash(&self) -> Result<String> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(b"swytchdrive daytona plan v1\n");
        for e in &self.entries {
            h.update(serde_json::to_vec(&(&e.sandbox, &e.settings, &e.skip, &e.notes))?);
            h.update(b"\n");
        }
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    pub fn to_import(&self) -> usize {
        self.entries.iter().filter(|e| e.skip.is_none()).count()
    }

    pub fn count(&self, s: Status) -> usize {
        self.entries.iter().filter(|e| e.progress.status == s).count()
    }

    // ponytail: the whole plan is rewritten after each step. Fine for some thousand sandboxes;
    // one sealed row per sandbox, as in job.db, if someone has more.
    fn save(&self, dir: &Path, hash: &str) -> Result<()> {
        let dir = dir.join(DIR);
        std::fs::create_dir_all(&dir)?;
        crate::files::save_sealed(&dir.join(format!("{hash}.sdv")), &purpose(hash), self)
    }
}

const DIR: &str = "daytona-plans";
/// The person pressed Ctrl-C. Not an error: everything done so far is saved.
pub(crate) const STOPPED: &str = "Stopped.";

fn purpose(hash: &str) -> String {
    format!("daytona-plan:{hash}")
}

/// The saved plans with what each file is sealed for, for the key rotation.
pub(crate) fn sealed(data: &Path) -> Vec<(PathBuf, String)> {
    let files = std::fs::read_dir(data.join(DIR)).into_iter().flatten().flatten().map(|f| f.path());
    files.filter(|p| p.extension().is_some_and(|e| e == "sdv")).filter_map(|p| Some((p.clone(), purpose(p.file_stem()?.to_str()?)))).collect()
}

/// Save a new plan and return its hash. The same plan made again keeps what already happened.
pub fn keep(data: &Path, plan: &Plan) -> Result<String> {
    let hash = plan.hash()?;
    if !data.join(DIR).join(format!("{hash}.sdv")).exists() {
        plan.save(data, &hash)?;
    }
    Ok(hash)
}

/// The plan with this hash, or the latest one.
pub fn load(data: &Path, hash: Option<&str>) -> Result<(String, Plan)> {
    const NONE: &str = "No saved plan for Daytona. Make one with: swytchdrive daytona plan";
    let read = |h: &str| -> Result<Option<Plan>> { crate::files::load_sealed(&data.join(DIR).join(format!("{h}.sdv")), &purpose(h)) };
    let found = match hash.map(str::trim) {
        Some(h) => {
            ensure!(h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()), "A plan hash has 64 characters. `swytchdrive daytona plan` prints it.");
            Some((h.to_owned(), read(h)?.context("No saved plan has this hash. Plan again, and approve the hash it prints.")?))
        }
        None => {
            let mut all = vec![];
            for (path, _) in sealed(data) {
                let h = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
                all.extend(read(&h)?.map(|p| (h, p)));
            }
            all.into_iter().max_by(|a, b| a.1.made_at.cmp(&b.1.made_at))
        }
    };
    let (h, p) = found.context(NONE)?;
    ensure!(p.hash()? == h, "The plan file was changed. Plan again.");
    Ok((h, p))
}

// ---------- the import ----------

pub struct Options {
    /// Leave the new sandboxes running after the check.
    pub keep_running: bool,
    pub start_seconds: u64,
}

impl Default for Options {
    fn default() -> Self {
        Options { keep_running: false, start_seconds: START_SECONDS }
    }
}

/// Import what the approved plan lists, one sandbox at a time: import, save the answer, check,
/// stop. Run it again to go on after an interruption or to try failed ones again.
pub fn import(data: &Path, approve: &str, client: &Client, gate: &mut dyn Gate, opts: &Options, mut tell: impl FnMut(&Entry)) -> Result<Plan> {
    let (hash, mut plan) = load(data, Some(approve))?;
    ensure!(plan.to_import() > 0, "Nothing in this plan can be imported.");
    let _lease = crate::lease::Lease::take_for(data, "a Daytona import")?;
    // Read again under the lease: another run may have just finished.
    plan = load(data, Some(&hash))?.1;
    if plan.entries.iter().any(needs_import) {
        gate.allow(&Step::Scan)?;
        still_the_same(&mut plan, &client.list()?);
        plan.save(data, &hash)?;
    }
    run(data, &hash, &mut plan, client, gate, opts, true, &mut tell)?;
    Ok(plan)
}

/// Check every imported sandbox again, and finish those whose check did not complete. Imports nothing.
pub fn verify(data: &Path, hash: Option<&str>, client: &Client, gate: &mut dyn Gate, opts: &Options, mut tell: impl FnMut(&Entry)) -> Result<Plan> {
    let (hash, _) = load(data, hash)?;
    let _lease = crate::lease::Lease::take_for(data, "a Daytona check")?;
    let mut plan = load(data, Some(&hash))?.1;
    for e in &mut plan.entries {
        if e.progress.sandbox_id.is_some() {
            e.progress.status = Status::Imported;
        }
    }
    run(data, &hash, &mut plan, client, gate, opts, false, &mut tell)?;
    Ok(plan)
}

fn needs_import(e: &Entry) -> bool {
    e.skip.is_none() && e.progress.sandbox_id.is_none()
}

/// A person approved these sandboxes as they were. One that changed since is not imported.
fn still_the_same(plan: &mut Plan, now: &[V0Sandbox]) {
    for e in plan.entries.iter_mut().filter(|e| needs_import(e)) {
        let error = match now.iter().find(|s| s.v0_id == e.sandbox.v0_id) {
            // Asked before, answer lost, and Daytona did make it: asking again finds it.
            Some(s) if e.progress.status == Status::Asked && s.imported_sandbox_id.is_some() => continue,
            Some(s) if *s == e.sandbox => None,
            Some(s) if s.imported_sandbox_id.is_some() => Some("Someone imported it after the plan was made. Plan again to see it."),
            Some(_) => Some("It changed after the plan was made. Plan again and approve the new plan."),
            None => Some("Daytona v0 no longer lists it."),
        };
        e.progress.status = if error.is_some() { Status::Failed } else { Status::Planned };
        e.progress.error = error.map(String::from);
    }
}

#[allow(clippy::too_many_arguments)]
fn run(data: &Path, hash: &str, plan: &mut Plan, client: &Client, gate: &mut dyn Gate, opts: &Options, importing: bool, tell: &mut dyn FnMut(&Entry)) -> Result<()> {
    let done = (0..plan.entries.len()).try_for_each(|i| {
        let p = &plan.entries[i].progress;
        let wanted = match p.status {
            Status::Planned | Status::Asked => importing,
            Status::Imported => true,
            Status::Failed => importing && p.sandbox_id.is_some(),
            Status::Verified | Status::Skipped => false,
        };
        if !wanted {
            return Ok(());
        }
        ensure!(!client.stop.load(Ordering::SeqCst), STOPPED);
        let r = one(data, hash, plan, i, client, gate, opts);
        if let Err(Failure::Item(e)) = &r {
            plan.entries[i].progress.status = Status::Failed;
            plan.entries[i].progress.error = Some(format!("{e:#}"));
        }
        plan.save(data, hash)?;
        tell(&plan.entries[i]);
        match r {
            Err(Failure::All(e)) => Err(e),
            _ => Ok(()),
        }
    });
    // The lists are open only while this runs.
    let closed = gate.open(&[], &[]);
    match done {
        Err(e) if e.to_string() == STOPPED => Ok(()),
        Err(e) => Err(e),
        Ok(()) => closed,
    }
}

fn one(data: &Path, hash: &str, plan: &mut Plan, i: usize, client: &Client, gate: &mut dyn Gate, opts: &Options) -> Result<(), Failure> {
    let v0_id = plan.entries[i].sandbox.v0_id.clone();
    if needs_import(&plan.entries[i]) {
        let approval = format!("{v0_id}@{hash}");
        gate.open(std::slice::from_ref(&approval), &[]).map_err(Failure::All)?;
        gate.allow(&Step::Import(approval)).map_err(Failure::All)?;
        plan.entries[i].progress = Progress { status: Status::Asked, ..Default::default() };
        plan.save(data, hash).map_err(Failure::All)?;
        let r = client.import(&v0_id)?;
        plan.entries[i].progress = Progress {
            status: Status::Imported,
            sandbox_id: Some(r.sandbox_id),
            existing: r.existing,
            secret_env_vars: r.secret_env_vars,
            warnings: r.warnings,
            v0_labeled: r.v0_labeled,
            ..Default::default()
        };
        // First of all: this answer is the only one with the secret names.
        plan.save(data, hash).map_err(Failure::All)?;
    }
    let id = plan.entries[i].progress.sandbox_id.clone().ok_or_else(|| Failure::Item(anyhow!("no sandbox to check")))?;
    plan.entries[i].progress.error = None;
    let now = client.sandbox(&id, opts.start_seconds)?;
    if now.is_broken() {
        let why = now.error.as_ref().map(|e| format!(" ({})", e.as_str().map_or_else(|| e.to_string(), String::from))).unwrap_or_default();
        return Err(Failure::Item(anyhow!("The new sandbox is {}{why}.", now.status)));
    }
    if !now.started() {
        // Not a failure: a big image takes long. It stays Imported, and `verify` goes on from here.
        plan.entries[i].progress.error = Some(format!("Still {} on Daytona. Check it later with: swytchdrive daytona verify", now.status));
        return Ok(());
    }
    let compared = client.network(&id).map(|rules| compare(&plan.entries[i], &now, rules.as_ref()));
    // Stop it even when the check finds something: a running sandbox costs money.
    let p = &mut plan.entries[i].progress;
    p.left_running |= opts.keep_running;
    let mut still_running = None;
    if now.is_running() && !p.existing && !p.stopped && !p.left_running {
        gate.open(&[], std::slice::from_ref(&id)).map_err(Failure::All)?;
        gate.allow(&Step::Stop(id.clone())).map_err(Failure::All)?;
        match client.stop_sandbox(&id) {
            Ok(()) => plan.entries[i].progress.stopped = true,
            Err(Failure::Item(e)) => still_running = Some(format!("It could not be stopped and may still run: {e:#}")),
            Err(all) => return Err(all),
        }
    }
    let (differences, wrong) = compared?;
    let p = &mut plan.entries[i].progress;
    p.differences = differences.into_iter().chain(still_running).collect();
    if let Some(w) = wrong {
        return Err(Failure::Item(anyhow!(w)));
    }
    p.status = Status::Verified;
    Ok(())
}

/// What is different from v0, and, if the copy must not count as good, why. Files are not
/// compared: Daytona makes the copy and offers no checksum of it.
fn compare(e: &Entry, s: &Sandbox, rules: Option<&Rules>) -> (Vec<String>, Option<String>) {
    let mut out = vec![];
    let v0 = &e.sandbox;
    if !s.imported_from.as_ref().is_some_and(|f| f.platform == "v0" && f.id == v0.v0_id) {
        return (out, Some("Daytona does not say that the new sandbox comes from this v0 sandbox.".into()));
    }
    if s.cores_max < v0.cpu as f64 {
        // 1 core = 2 vCPUs on the new platform; v0's number is not explained there.
        out.push(format!("CPU: {} on v0, {} cores now.", v0.cpu, s.cores_max));
    }
    for (what, was, now) in [("Memory", v0.memory_gib, s.memory_max_mib.unwrap_or(0).max(s.memory_mib)), ("Disk", v0.disk_gib, s.disk_max_mib.unwrap_or(0).max(s.disk_mib))] {
        if now < was * 1024 {
            out.push(format!("{what}: {was} GiB on v0, {:.1} GiB now.", now as f64 / 1024.0));
        }
    }
    let empty = Default::default();
    let labels = s.labels.as_ref().unwrap_or(&empty);
    for (k, v) in &v0.labels {
        if k != "daytona.io/migrated-to" && labels.get(k) != Some(v) {
            out.push(format!("Label {k} is not the same."));
        }
    }
    let Some(x) = &e.settings else {
        out.push("Network rules, user and idle time were not compared: v0 did not give them.".into());
        return (out, None);
    };
    if s.user.as_deref().is_some_and(|u| u != x.user) {
        out.push(format!("User: {} on v0, {} now.", x.user, s.user.as_deref().unwrap_or_default()));
    }
    let idle = s.lifecycle_policy.as_ref().and_then(|l| l.idle_expiry_seconds).unwrap_or(0);
    if x.auto_stop_min.is_some_and(|m| m * 60 != idle) {
        out.push(format!("Stops when idle: after {} s on v0, {idle} s now (0 is never).", x.auto_stop_min.unwrap_or(0) * 60));
    }
    let wrong = network(x, rules, &mut out);
    (out, wrong)
}

/// The new sandbox must not reach more than the old one could.
fn network(x: &Settings, rules: Option<&Rules>, out: &mut Vec<String>) -> Option<String> {
    let rules = rules.cloned().unwrap_or_default();
    if !x.restricted() {
        if rules.block_all {
            out.push("Network: open on v0, limited now.".into());
        }
        return None;
    }
    let domains: BTreeSet<String> = rules.allow_domains.unwrap_or_default().iter().map(|d| d.to_lowercase()).collect();
    // Daytona rewrites an address range to its first address, so ranges are counted, not compared.
    let open = !rules.block_all || !domains.is_subset(&x.domains) || rules.allow_cidrs.len() > x.cidrs.len();
    if open {
        return Some("The new sandbox can reach more of the network than the one on v0. Set its network policy before you use it.".into());
    }
    if domains.len() < x.domains.len() || rules.allow_cidrs.len() < x.cidrs.len() {
        out.push("Network: some allowed addresses were not carried over.".into());
    }
    None
}

// ---------- the report ----------

pub const REPORT: &str = "swytchdrive-daytona-report/1";

/// What is left for a person, for one sandbox.
pub fn by_hand(e: &Entry) -> Vec<String> {
    let p = &e.progress;
    let Some(id) = &p.sandbox_id else { return vec![] };
    let mut out = vec![];
    if p.existing {
        out.push("The names of its secret variables are unknown: Daytona gives them only once. Look them up on the v0 sandbox.".into());
        out.push(format!("It was there before this import's answer arrived, so it was not stopped. Look at {id} on the dashboard."));
    } else if !p.secret_env_vars.is_empty() {
        out.push(format!("Set these secrets again: {}.", p.secret_env_vars.join(", ")));
    }
    if !p.v0_labeled {
        out.push("Daytona v0 did not take the migrated-to label. The copy is fine.".into());
    }
    out.extend(p.warnings.iter().map(|w| format!("Daytona: {w}")));
    out.extend(e.notes.iter().cloned());
    out.extend(p.differences.iter().cloned());
    out
}

/// The report's text. Unlike the Drive report it names each sandbox, because the work left is per
/// sandbox. It holds names of secrets, never values.
pub fn report(data: &Path, hash: &str, plan: &Plan) -> Result<String> {
    let audit = crate::audit::verify(data)?;
    let list: Vec<Value> = plan
        .entries
        .iter()
        .map(|e| {
            let p = &e.progress;
            json!({ "v0_id": e.sandbox.v0_id, "name": e.sandbox.name, "status": p.status, "sandbox_id": p.sandbox_id, "last_backup_at": e.sandbox.last_backup_at,
                    "stopped": p.stopped, "skipped": e.skip, "error": p.error, "secret_env_vars": p.secret_env_vars, "by_hand": by_hand(e) })
        })
        .collect();
    let body = json!({
        "format": REPORT,
        "generated_at": crate::audit::now(),
        "app_version": env!("CARGO_PKG_VERSION"),
        "plan": { "hash": hash, "made_at": plan.made_at },
        "policy_pack_sha256": crate::pack_sha256(POLICIES),
        "sandboxes": { "planned": plan.to_import(), "verified": plan.count(Status::Verified), "imported_not_checked": plan.count(Status::Imported),
                       "failed": plan.count(Status::Failed), "skipped": plan.count(Status::Skipped) },
        "complete": plan.to_import() > 0 && plan.count(Status::Verified) == plan.to_import(),
        "checked": "The new sandbox started, and its size, labels, user, idle time and network rules were compared. Files were not compared.",
        "for_every_sandbox": GENERAL_NOTES,
        "items": list,
        "audit_log": { "lines": audit.lines, "intact": audit.intact(), "head_sha256": audit.head },
    });
    Ok(serde_json::to_string_pretty(&body)?)
}

#[cfg(test)]
mod tests;
