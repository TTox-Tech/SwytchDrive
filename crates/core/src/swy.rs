//! The only door to Google. Every call goes through the Swytchcode CLI (`swy`),
//! so its allowlist, policies, approvals and audit log apply to all of it.

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

/// Longest one `swy exec` may take before we stop waiting. One Google page or one copy can be
/// slow, but a call that hangs (network, an auth prompt) must not hold the writer lease forever.
/// Override with SWYTCHDRIVE_SWY_TIMEOUT_SECS (10 to 3600).
pub const EXEC_TIMEOUT: Duration = Duration::from_secs(120);
/// Setup-type commands (auth, get, add method, policy validate).
pub const RUN_TIMEOUT: Duration = Duration::from_secs(60);

fn exec_timeout() -> Duration {
    std::env::var("SWYTCHDRIVE_SWY_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| Duration::from_secs(s.clamp(10, 3600)))
        .unwrap_or(EXEC_TIMEOUT)
}

/// Run a command with a deadline. On timeout the process is killed and reaped, and the error
/// kind is `TimedOut`. `input` is written to stdin (then closed); otherwise stdin is empty, so
/// a prompt fails fast instead of waiting for a terminal that isn't there.
pub fn output_within(mut c: Command, limit: Duration, input: Option<&[u8]>) -> std::io::Result<Output> {
    use std::io::{Read, Write};
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let mut child = c.spawn()?;
    if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
        // A command that asks nothing closes stdin early; that is not an error.
        let _ = stdin.write_all(bytes);
    }
    let drain = |mut r: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        buf
    });
    let out = drain(Box::new(child.stdout.take().expect("piped")));
    let err = drain(Box::new(child.stderr.take().expect("piped")));
    let deadline = std::time::Instant::now() + limit;
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if std::time::Instant::now() >= deadline {
            stop_tree(&mut child);
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("Swytchcode did not answer within {} s and was stopped", limit.as_secs()),
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    Ok(Output { status, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

/// End a program and whatever it started: npm's `swy` is a script that runs the real one, and
/// killing only the script would let the call go on (F-219).
fn stop_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    let tree = Command::new("kill").args(["-KILL", "--", &format!("-{}", child.id())]).stderr(Stdio::null()).status();
    #[cfg(windows)]
    let tree = Command::new("taskkill").args(["/PID", &child.id().to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = tree;
    let _ = child.kill();
    let _ = child.wait();
}

/// Why a call did not run. Policy outcomes are first-class: the UI shows them as-is.
#[derive(Debug)]
pub enum SwyError {
    /// A policy blocked the request or withheld its response (exit 6).
    Blocked(String),
    /// One of our own speed policies said "not yet" (exit 6 with `retry_after`, F-198). The call
    /// did not run; it may be sent again after this many seconds.
    Wait(String, u64),
    /// The call is held until a human approves it (exit 7).
    NeedsApproval(String),
    /// Google answered with an error status.
    Http(u16, String),
    /// Swytchcode cut the response at `max_response_bytes` (100 KB by default). Ask for less.
    Truncated,
    Other(anyhow::Error),
}

impl std::fmt::Display for SwyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SwyError::Blocked(m) => write!(f, "blocked by Swytchcode policy: {m}"),
            SwyError::Wait(m, s) => write!(f, "held by a Swytchcode speed policy for {s} more seconds: {m}"),
            SwyError::NeedsApproval(m) => write!(f, "waiting for approval: {m}"),
            SwyError::Http(c, m) => write!(f, "Google returned HTTP {c}: {m}"),
            SwyError::Truncated => write!(f, "Swytchcode cut the response at its size limit"),
            SwyError::Other(e) => write!(f, "{e:#}"),
        }
    }
}
impl std::error::Error for SwyError {}

/// List files the policy pack reads (paths relative to the policies.json folder).
/// swy's default `max_response_bytes`.
pub const DEFAULT_RESPONSE_LIMIT: u64 = 100 * 1024;
/// The answer size SwytchDrive asks for: a 1,000-file Drive page is about 400 KB.
pub const RESPONSE_LIMIT: i64 = 1024 * 1024;
/// The same for Gmail: one answer holds one whole message, and base64 adds a third to the 50 MB
/// Gmail can receive.
pub const MAIL_RESPONSE_LIMIT: i64 = 72 * 1024 * 1024;

/// A manifest.json entry for this provider: keyed by its slug, or by the namespace of one of
/// the method ids SwytchDrive calls (`drive.file.list` -> `drive`).
fn entry_matches(key: &str, provider: &str, methods: &[&str]) -> bool {
    let head = key.split(['.', '@']).next().unwrap_or(key);
    head == provider || methods.iter().any(|m| m.split('.').next() == Some(head))
}

pub const LIST_FILES: &[&str] = &["lists/dest_accounts.txt", JOB_FILES, CLEANUP_FILES, REVOKE_PERMISSIONS, SHARE_PEOPLE, SHARE_EMAILS];
/// The file ids the approved plan may write to. Empty when no job is running.
pub const JOB_FILES: &str = "lists/job_files.txt";
/// Permission ids a finished copy may remove from A's files, open only while it does (F-158).
pub const REVOKE_PERMISSIONS: &str = "lists/revoke_permissions.txt";
/// The people B may share this plan's copies with, open only while it does (F-212).
pub const SHARE_PEOPLE: &str = "lists/share_people.txt";
/// Of those, the ones Google may mail about it.
pub const SHARE_EMAILS: &str = "lists/share_emails.txt";
/// The one source file an approved cleanup is trashing right now. Empty otherwise.
pub const CLEANUP_FILES: &str = "lists/cleanup_files.txt";

pub struct Swy {
    pub bin: PathBuf,
    /// Swytchcode project folder owned by SwytchDrive (tooling.json, policies.json).
    pub project: PathBuf,
    /// Optional Swytchcode token, passed as SWYTCHCODE_TOKEN. Never logged.
    pub token: Option<String>,
    /// Folder for the per-call audit log (`audit::FILE`). None = don't record.
    pub audit_dir: Option<PathBuf>,
    /// Extra environment for every call, e.g. the per-run base URL of SwytchDrive's own provider.
    pub env: Vec<(String, String)>,
}

/// One Google call: path inputs, query params, optional JSON body.
#[derive(Default)]
pub struct Call<'a> {
    pub inputs: Vec<(&'a str, String)>,
    pub params: Vec<(&'a str, String)>,
    pub body: Option<Value>,
}

// Only account fields describe login. Provider credentials can still be "not set".
fn browser_session(text: &str) -> Option<String> {
    let field = |name: &str| text.lines().find_map(|line| line.trim().strip_prefix(name).map(str::trim));
    if field("auth:")? != "user session" || field("session:")?.split_whitespace().next()? != "valid" {
        return None;
    }
    let email = field("email:")?;
    email.contains('@').then(|| email.to_owned())
}

// Wait for a delimiter. One stdout read may end halfway through a device code.
fn device_link(text: &str) -> Option<&str> {
    let complete = text.get(..text.rfind(char::is_whitespace)?)?;
    complete.split_whitespace().find(|word| {
        word.starts_with("https://") && url::Url::parse(word).is_ok_and(|u| {
            u.username().is_empty() && u.password().is_none() && u.port().is_none()
                && u.domain().is_some_and(|host| host == "swytchcode.com" || host.ends_with(".swytchcode.com"))
        })
    })
}

impl Swy {
    /// Find `swy`: $SWYTCHDRIVE_SWY, next to our own executable (bundled sidecar), then PATH.
    pub fn locate() -> Result<PathBuf> {
        if let Ok(p) = std::env::var("SWYTCHDRIVE_SWY") {
            return Ok(PathBuf::from(p));
        }
        let exe = if cfg!(windows) { "swy.exe" } else { "swy" };
        if let Ok(me) = std::env::current_exe() {
            if let Some(dir) = me.parent() {
                for name in [exe, if cfg!(windows) { "swytchcode.exe" } else { "swytchcode" }] {
                    let p = dir.join(name);
                    if p.is_file() {
                        return Ok(p);
                    }
                }
            }
        }
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                for name in [exe, if cfg!(windows) { "swytchcode.exe" } else { "swytchcode" }] {
                    let p = dir.join(name);
                    if p.is_file() {
                        return Ok(p);
                    }
                }
            }
        }
        Err(anyhow!("Swytchcode CLI not found. Install it (npm i -g swytchcode) or set SWYTCHDRIVE_SWY"))
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.bin);
        c.current_dir(&self.project)
            // Our users' file names are nobody's analytics.
            .env("SWYTCHCODE_NO_TELEMETRY", "1");
        if let Some(t) = &self.token {
            c.env("SWYTCHCODE_TOKEN", t);
        }
        c.envs(self.env.iter().map(|(k, v)| (k, v)));
        c
    }

    /// Who swy is signed in as with its own browser login (not the API key), if anyone.
    pub fn session(&self) -> Option<String> {
        let mut c = Command::new(&self.bin);
        c.arg("whoami").env("SWYTCHCODE_NO_TELEMETRY", "1").env_remove("SWYTCHCODE_TOKEN");
        let out = output_within(c, Duration::from_secs(20), None).ok()?;
        if !out.status.success() {
            return None;
        }
        browser_session(&String::from_utf8_lossy(&out.stdout))
    }

    /// End swy's own browser sign-in on this device. A saved API key is not part of it.
    pub fn logout(&self) -> Result<()> {
        let mut c = Command::new(&self.bin);
        c.arg("logout").env("SWYTCHCODE_NO_TELEMETRY", "1").env_remove("SWYTCHCODE_TOKEN");
        let ended = output_within(c, RUN_TIMEOUT, None).is_ok_and(|out| out.status.success());
        if !ended || self.session().is_some() {
            return Err(anyhow!("Could not sign out of Swytchcode. Check the CLI."));
        }
        Ok(())
    }

    /// Start swy's browser sign-in (device code). Answers its prompts (no usage data; has an
    /// account) and returns the link to open, or None when already signed in. swy keeps
    /// waiting in the background until the browser step is done; poll `session`.
    pub fn login_start(&self) -> Result<Option<String>> {
        use std::io::{Read, Write};
        let mut child = Command::new(&self.bin)
            .arg("login")
            .env("SWYTCHCODE_NO_TELEMETRY", "1")
            .env_remove("SWYTCHCODE_TOKEN")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("running {}", self.bin.display()))?;
        let mut stdin = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        // Read what swy prints, answer each [y/N] by what it asks, hand back the first link.
        std::thread::spawn(move || {
            let (mut seen, mut buf, mut sent) = (String::new(), [0u8; 512], false);
            while let Ok(n) = stdout.read(&mut buf) {
                if n == 0 {
                    break;
                }
                seen.push_str(&String::from_utf8_lossy(&buf[..n]));
                if let Some(q) = seen.rfind("[y/N]") {
                    let asked = seen[..q].to_ascii_lowercase();
                    let tail = &asked[asked.floor_char_boundary(asked.len().saturating_sub(200))..];
                    let answer = if tail.contains("account") { "y\n" } else { "n\n" };
                    let _ = stdin.write_all(answer.as_bytes());
                    let _ = stdin.flush();
                    seen.replace_range(q..q + 5, "[ans]");
                }
                if !sent {
                    if seen.to_ascii_lowercase().contains("already logged in") {
                        let _ = tx.send(Ok(None));
                        sent = true;
                    } else if let Some(url) = device_link(&seen) {
                        let _ = tx.send(Ok(Some(url.to_string())));
                        sent = true;
                    }
                }
            }
            let _ = child.wait();
            if !sent {
                seen.push('\n');
                let _ = tx.send(device_link(&seen).map(|link| Some(link.to_owned())).ok_or(()));
            }
        });
        match rx.recv_timeout(std::time::Duration::from_secs(30)) {
            Ok(Ok(link)) => Ok(link),
            _ => Err(anyhow!("Swytchcode login did not return a usable device link.")),
        }
    }

    /// Run a non-exec swy command (auth, init, policy...) and return stdout.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        let mut c = self.command();
        c.args(args);
        let out = output_within(c, RUN_TIMEOUT, None).with_context(|| format!("running swy {}", args.first().unwrap_or(&"")))?;
        if !out.status.success() {
            if args.starts_with(&["auth", "connect"]) {
                let why = said(&out.stdout, &out.stderr);
                crate::applog::warn(format!("swy auth connect failed: {}", without_links(&why)));
                return Err(anyhow!("{}", connection_failure(&why, self.token.is_some())));
            }
            return Err(anyhow!("swy {} failed: {}", args.first().unwrap_or(&""), said(&out.stdout, &out.stderr)));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Like `run`, for a command that asks "[y/N]" before it changes something (auth
    /// disconnect). Answers yes on stdin: without a terminal swy would read no answer and stop.
    pub fn run_confirmed(&self, args: &[&str]) -> Result<String> {
        let mut c = self.command();
        c.args(args);
        let out = output_within(c, RUN_TIMEOUT, Some(b"y\n")).with_context(|| format!("running swy {}", args.first().unwrap_or(&"")))?;
        if !out.status.success() {
            return Err(anyhow!("swy {} failed: {}", args.first().unwrap_or(&""), said(&out.stdout, &out.stderr)));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Execute one canonical method for one tenant (source or destination account).
    pub fn exec(&self, tool: &str, tenant: &str, call: &Call) -> std::result::Result<Value, SwyError> {
        let started = std::time::Instant::now();
        let r = self.exec_raw(tool, tenant, call, &[]);
        let ms = started.elapsed().as_millis();
        // The app log keeps failures and slow calls, never inputs or answers (BE-12).
        match &r {
            Err(err) => crate::applog::warn(format!("swy exec {tool} as {tenant} after {ms} ms: {}", crate::errors::explain(&err.to_string()))),
            Ok(_) if ms >= 10_000 => crate::applog::info(format!("swy exec {tool} as {tenant} took {ms} ms")),
            Ok(_) => {}
        }
        // Billed by Swytchcode: every call that got an answer from the provider (F-134).
        if matches!(r, Ok(_) | Err(SwyError::Http(..)) | Err(SwyError::Truncated)) {
            crate::usage::record(self.audit_dir.as_deref());
        }
        self.log(tool, tenant, call, &r, started)?;
        r
    }

    /// Ask the installed policies about a call without making it (`swy exec --explain`): nothing is
    /// sent and nothing is billed. A refusal goes in the audit log like that of a real call.
    pub fn would_allow(&self, tool: &str, tenant: &str, call: &Call) -> std::result::Result<(), SwyError> {
        let started = std::time::Instant::now();
        let r = self.exec_raw(tool, tenant, call, &["--explain"]);
        if r.is_err() {
            self.log(tool, tenant, call, &r, started)?;
        }
        r.map(|_| ())
    }

    fn log(&self, tool: &str, tenant: &str, call: &Call, r: &std::result::Result<Value, SwyError>, started: std::time::Instant) -> std::result::Result<(), SwyError> {
        if let Some(dir) = &self.audit_dir {
            let (decision, result, code) = match r {
                Ok(_) => ("ALLOW", "Succeeded", None),
                Err(SwyError::Blocked(_)) => ("BLOCK", "Blocked or withheld", None),
                Err(SwyError::Wait(..)) => ("BLOCK", "Told to wait", None),
                Err(SwyError::NeedsApproval(_)) => ("REQUIRES APPROVAL", "Held", None),
                Err(SwyError::Http(c, _)) => ("ALLOW", "Failed", Some(*c)),
                Err(SwyError::Truncated) => ("ALLOW", "Failed", None),
                Err(SwyError::Other(_)) => ("UNAVAILABLE", "Outcome unknown", None),
            };
            let ev = crate::audit::Event {
                at: crate::audit::now(),
                actor: if tenant.ends_with("dest") { "B" } else { "A" }.into(),
                tool: tool.into(),
                target: call.inputs.iter().find(|(k, _)| *k == "fileId").map(|(_, v)| v.clone()),
                decision: decision.into(),
                result: result.into(),
                code,
                ms: started.elapsed().as_millis() as u64,
                account: crate::history::current(dir),
                prev: None,
            };
            // No log, no writes: a call whose record can't be kept is reported as failed.
            if let Err(e) = crate::audit::append(dir, &ev) {
                return Err(SwyError::Other(anyhow!("Audit log unavailable, new writes are paused: {e:#}")));
            }
        }
        Ok(())
    }

    /// `exec`, sent again after a wait when the call was refused before it ran (see `hold`).
    pub fn exec_patient(&self, tool: &str, tenant: &str, call: &Call) -> std::result::Result<Value, SwyError> {
        let mut attempt = 0;
        loop {
            let r = self.exec(tool, tenant, call);
            let Some(wait) = r.as_ref().err().and_then(|e| hold(e, attempt)) else { return r };
            std::thread::sleep(wait);
            attempt += 1;
        }
    }

    fn exec_raw(&self, tool: &str, tenant: &str, call: &Call, extra: &[&str]) -> std::result::Result<Value, SwyError> {
        let mut c = self.command();
        c.args(["exec", tool, "--tenant", tenant, "--json", "--fail-on-http-error"]).args(extra);
        for (k, v) in &call.inputs {
            c.arg("--input").arg(format!("{k}={v}"));
        }
        for (k, v) in &call.params {
            c.arg("--param").arg(format!("{k}={v}"));
        }
        // A body holds file names, people's addresses or a whole email. Other users of this
        // computer can read a program's arguments, and one argument is capped at 128 KiB, so it
        // goes through a private temp file that is removed right after the call (F-218).
        let mut body_file = None;
        if let Some(b) = &call.body {
            let f = BodyFile::write(&self.project, &b.to_string()).map_err(SwyError::Other)?;
            c.arg("--body").arg(&f.0);
            body_file = Some(f);
        }
        // A timed-out write may or may not have reached Google: it is reported as unknown
        // ("Outcome unknown" in the audit log), and the job's retry looks for it first.
        let out = output_within(c, exec_timeout(), None).map_err(|e| match e.kind() {
            std::io::ErrorKind::TimedOut => SwyError::Other(anyhow!("swy exec {tool}: {e}")),
            _ => SwyError::Other(anyhow!("cannot start swy: {e}")),
        })?;
        drop(body_file);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = || first_message(&stdout, &stderr);
        if was_truncated(&stdout, &stderr) {
            // Never act on part of an answer: a cut file listing silently loses files.
            return Err(SwyError::Truncated);
        }
        match out.status.code() {
            Some(0) => parse_response(&stdout).map_err(SwyError::Other),
            Some(6) => Err(match retry_after(&stdout, &stderr) {
                Some(secs) => SwyError::Wait(msg(), secs),
                None => SwyError::Blocked(msg()),
            }),
            Some(7) => Err(SwyError::NeedsApproval(msg())),
            Some(4) => {
                let v: Value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
                let code = v.get("status_code").and_then(Value::as_u64).unwrap_or(0) as u16;
                Err(SwyError::Http(code, msg()))
            }
            _ => Err(SwyError::Other(anyhow!(
                "swy exec {tool} failed: {}. If the method name is wrong, run `swytchdrive methods`",
                msg()
            ))),
        }
    }

    /// The Swytchcode workspace this project names, if one is set.
    pub fn workspace(&self) -> Option<String> {
        let bytes = std::fs::read(self.project.join(".swytchcode/tooling.json")).ok()?;
        let config: Value = serde_json::from_slice(&bytes).ok()?;
        let name = config["workspace"].as_str()?.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    /// Create the local project before choosing a workspace.
    pub fn init_project(&self) -> Result<()> {
        std::fs::create_dir_all(&self.project)?;
        if !self.project.join(".swytchcode").join("tooling.json").exists() {
            let dir = self.project.to_string_lossy().into_owned();
            self.run(&["init", "--non-interactive", "--mode", "production", "--editor", "none", "--project", &dir])?;
        }
        Ok(())
    }

    /// Setup must never silently replace a stricter or locally edited policy.
    pub fn check_existing_pack(&self, policies: &str) -> Result<()> {
        let path = self.policy_file("policies.json");
        if path.try_exists()? && std::fs::read_to_string(path)? != policies {
            return Err(anyhow!("Local policy pack differs from this build. Review it before setup."));
        }
        Ok(())
    }

    /// The person chose to replace an installed pack that differs from this build's (an older
    /// version, or edited). The old file is kept as `backups/policies-<unix time>.json` next to
    /// it, then this build's pack is written. Returns the backup path, or None when nothing
    /// differed. Never deletes a pack.
    pub fn replace_pack(&self, policies: &str) -> Result<Option<PathBuf>> {
        let path = self.policy_file("policies.json");
        match std::fs::read_to_string(&path) {
            Ok(current) if current == policies => return Ok(None),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        }
        let dir = self.policy_file("backups");
        std::fs::create_dir_all(&dir)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
        let backup = dir.join(format!("policies-{stamp}.json"));
        std::fs::copy(&path, &backup)?;
        let tmp = self.policy_file("policies.json.new");
        std::fs::write(&tmp, policies)?;
        std::fs::rename(&tmp, &path)?;
        Ok(Some(backup))
    }

    /// Set up SwytchDrive's private Swytchcode project once (idempotent).
    pub fn ensure_project(&self, provider: &str, methods: &[&str], optional: &[&str], policies: &str) -> Result<()> {
        self.check_existing_pack(policies)?;
        self.init_project()?;
        self.enable(provider, methods)?;
        self.enable_optional(optional);
        self.raise_response_limit(provider, methods, RESPONSE_LIMIT)?;
        // swy reads .swytchcode/integrations/policies.json; list files resolve next to it.
        let pol = self.policy_file("policies.json");
        std::fs::create_dir_all(self.policy_file("lists"))?;
        match std::fs::File::create_new(&pol) {
            Ok(mut file) => {
                std::io::Write::write_all(&mut file, policies.as_bytes())?;
                file.sync_all()?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => self.check_existing_pack(policies)?,
            Err(e) => return Err(e.into()),
        }
        // A list file that can't be read stops every call, so each one exists from the start.
        // Empty means "nobody yet": no destination connected, no plan approved.
        for list in LIST_FILES {
            let p = self.policy_file(list);
            if !p.exists() {
                std::fs::write(p, "")?;
            }
        }
        Ok(())
    }

    /// Let one answer of `provider` be up to `limit` bytes (manifest.json
    /// `execution_policy.max_response_bytes`, 100 KB by default). Swytchcode bills every call,
    /// so a Drive listing of 1,000 files per page costs a fifth of the calls of 200 (F-131).
    /// Raises only: a bigger limit, or none (0 or less), that someone set stays. Returns how many
    /// manifest entries matched; none is fine (the listing then keeps small pages).
    pub fn raise_response_limit(&self, provider: &str, methods: &[&str], limit: i64) -> Result<usize> {
        let file = self.policy_file("manifest.json");
        let mut root: Value = match std::fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).with_context(|| format!("parsing {}", file.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e.into()),
        };
        let Some(entries) = root.as_object_mut() else { return Ok(0) };
        let mut matched = 0;
        for (key, entry) in entries.iter_mut().filter(|(k, _)| entry_matches(k, provider, methods)) {
            let Some(entry) = entry.as_object_mut() else { continue };
            matched += 1;
            let policy = entry.entry("execution_policy").or_insert_with(|| Value::Object(Default::default()));
            let Some(policy) = policy.as_object_mut() else {
                anyhow::bail!("{} has an execution_policy for {key} that is not an object", file.display());
            };
            let now = policy.get("max_response_bytes").and_then(Value::as_i64);
            if now.is_none_or(|n| n > 0 && n < limit) {
                policy.insert("max_response_bytes".into(), limit.into());
            }
        }
        if matched > 0 {
            let tmp = file.with_extension("json.tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&root)?)?;
            std::fs::rename(tmp, &file)?;
        }
        Ok(matched)
    }

    /// The smallest answer size swy allows for `provider` (100 KB when nothing is set, `None`
    /// when no limit applies).
    pub fn response_limit(&self, provider: &str, methods: &[&str]) -> Option<u64> {
        let bytes = std::fs::read(self.policy_file("manifest.json")).unwrap_or_default();
        let root: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let mut limits = root.as_object().into_iter().flatten()
            .filter(|(k, _)| entry_matches(k, provider, methods))
            .map(|(_, v)| v["execution_policy"]["max_response_bytes"].as_i64().unwrap_or(DEFAULT_RESPONSE_LIMIT as i64))
            .peekable();
        if limits.peek().is_none() {
            return Some(DEFAULT_RESPONSE_LIMIT);
        }
        limits.map(|n| if n <= 0 { None } else { Some(n as u64) }).min_by_key(|n| n.unwrap_or(u64::MAX)).flatten()
    }

    pub fn missing_methods<'a>(&self, methods: &[&'a str]) -> Vec<&'a str> {
        let tooling = std::fs::read(self.project.join(".swytchcode/tooling.json")).unwrap_or_default();
        let config: Value = serde_json::from_slice(&tooling).unwrap_or_default();
        methods.iter().copied().filter(|id| !config["tools"][*id].is_object()).collect()
    }

    /// Validate the installed pack and the Drive body schemas before opening a write list.
    /// The CLI can warn about an unknown field and still return success.
    pub fn validate_drive_policy(&self, methods: &crate::methods::Methods) -> Result<()> {
        let expected = methods.policies(crate::POLICIES);
        let installed = std::fs::read_to_string(self.policy_file("policies.json"))?;
        if installed != expected {
            return Err(anyhow!(
                "Local policy pack differs from this build (installed {}, expected {}). Review it before setup.",
                &crate::pack_sha256(&installed)[..12],
                &crate::pack_sha256(&expected)[..12]
            ));
        }
        let config: Value = serde_json::from_slice(&std::fs::read(self.project.join(".swytchcode/tooling.json"))?)?;
        check_drive_schema(&config, methods)?;
        let mut c = self.command();
        c.args(["policy", "validate"]);
        let out = output_within(c, RUN_TIMEOUT, None)?;
        let warnings = [out.stdout, out.stderr].iter().any(|buf| String::from_utf8_lossy(buf).contains("is not an input of the target"));
        if !out.status.success() || warnings {
            return Err(anyhow!("Local policy validation failed. Check swy policy validate before continuing."));
        }
        Ok(())
    }

    /// Enable methods SwytchDrive can do without. One the catalog lacks stays off; callers
    /// check `missing_methods` before using it.
    pub fn enable_optional(&self, methods: &[&str]) {
        for id in methods {
            let mut c = self.command();
            c.args(["add", "method", id]);
            let _ = output_within(c, RUN_TIMEOUT, None);
        }
    }

    /// Fetch a provider and enable the methods we call. swy exec only runs methods listed in
    /// tooling.json. swy can report a missing id on stdout and still exit 0: check the file.
    pub fn enable(&self, provider: &str, methods: &[&str]) -> Result<()> {
        // Keep what swy said: "could not enable" alone doesn't tell a bad key from a wrong id.
        let got = self.run(&["get", provider]);
        // swy exec only runs methods listed in tooling.json, so enable each one SwytchDrive calls.
        // swy can report a missing id on stdout and still exit 0: check tooling.json itself.
        let mut first_reason = None;
        for id in methods {
            let mut c = self.command();
            c.args(["add", "method", id]);
            let r = output_within(c, RUN_TIMEOUT, None);
            if first_reason.is_none() {
                if let Ok(o) = &r {
                    let text = said(&o.stdout, &o.stderr);
                    if text.to_ascii_lowercase().contains("error") || !o.status.success() {
                        first_reason = Some(text);
                    }
                }
            }
        }
        let missing = self.missing_methods(methods);
        if !missing.is_empty() {
            if let Err(e) = got {
                return Err(anyhow!("Swytchcode couldn't fetch the {provider} provider. {e}"));
            }
            return Err(anyhow!(
                "Swytchcode could not enable {}. swy said: {}. If an id is wrong, run `swytchdrive methods` and fix it in methods.toml",
                missing.join(", "),
                first_reason.unwrap_or_else(|| "nothing".into())
            ));
        }
        Ok(())
    }

    /// Replace a policy list file in one step (write a temp file, then rename), so swy never
    /// reads half a list.
    pub fn set_list(&self, rel: &str, values: &[&str]) -> Result<()> {
        let p = self.policy_file(rel);
        std::fs::create_dir_all(p.parent().context("no folder")?)?;
        let mut body = values.join("\n");
        if !body.is_empty() {
            body.push('\n');
        }
        crate::files::write(&p, body.as_bytes())
    }

    /// A file in the folder swy loads policies from (`.swytchcode/integrations/`).
    pub fn policy_file(&self, rel: &str) -> PathBuf {
        self.project.join(".swytchcode").join("integrations").join(rel)
    }
}

/// Why swy could not start a connection, in our own words: its text can carry a one-time link.
/// `key` is whether a saved API key was used, which swy prefers over the browser sign-in.
pub(crate) fn connection_failure(message: &str, key: bool) -> &'static str {
    for word in message.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        match word {
            "setup_required" => return "setup_required",
            "plan_limit" => return "plan_limit",
            _ => {}
        }
    }
    let m = message.to_ascii_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| m.contains(w));
    if says(&["login required", "not logged in", "not signed in", "not authenticated", "session expired", "unauthorized", "http 401"]) {
        return if key { "Swytchcode refused the saved API key." } else { "Not signed in to Swytchcode." };
    }
    // The last one is the server's 403 when the project's workspace is another account's (F-234).
    if says(&["no workspace linked", "no workspace found", "no workspace named", "do not have access to this workspace"]) {
        return "No Swytchcode workspace is linked on this device.";
    }
    if says(&["no such host", "connection refused", "network is unreachable", "i/o timeout", "could not reach the registry"]) {
        return "Swytchcode can't be reached.";
    }
    UNKNOWN_FAILURE
}

const UNKNOWN_FAILURE: &str = "Swytchcode did not start the connection.";

/// Whether `connection_failure` knew the reason.
pub(crate) fn is_known_failure(message: &str) -> bool {
    message != UNKNOWN_FAILURE && !message.contains("could not be read")
}

/// swy's own words for the app log, without links or addresses (the log removes keys itself).
fn without_links(text: &str) -> String {
    text.split(' ').map(|w| if w.contains("://") || w.contains('@') { "[removed]" } else { w }).collect::<Vec<_>>().join(" ")
}

fn check_drive_schema(config: &Value, methods: &crate::methods::Methods) -> Result<()> {
    for (tool, field, kind) in [
        (&methods.permissions_create, "type", "string"),
        (&methods.permissions_create, "emailAddress", "string"),
        (&methods.files_update, "trashed", "boolean"),
        (&methods.files_update, "name", "string"),
        (&methods.files_update, "appProperties", "map[STRING]STRING"),
    ] {
        let inputs = config["tools"][tool]["inputs"].as_array();
        let body = inputs.and_then(|items| items.iter().find_map(|item| item.get("body")));
        if !body.is_some_and(|b| b["LOCATION"] == "body" && b["schema"]["properties"][field]["type"] == kind) {
            return Err(anyhow!("Drive schema mismatch for body.{field}. Review the installed catalog."));
        }
    }
    Ok(())
}

/// What a failed swy command printed, without colour codes, cut to a readable length.
fn said(stdout: &[u8], stderr: &[u8]) -> String {
    let text = format!("{} {}", String::from_utf8_lossy(stderr).trim(), String::from_utf8_lossy(stdout).trim());
    let mut out = String::new();
    let mut esc = false;
    for c in text.chars() {
        match (esc, c) {
            (_, '\u{1b}') => esc = true,
            (true, c) if c.is_ascii_alphabetic() => esc = false,
            (true, _) => {}
            _ => out.push(c),
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.chars().count() > 400 { format!("{}…", out.chars().take(400).collect::<String>()) } else { out }
}


/// A request body on disk, readable only by us, deleted when dropped.
struct BodyFile(PathBuf);

impl BodyFile {
    fn write(dir: &Path, text: &str) -> Result<BodyFile> {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        static SWEPT: std::sync::Once = std::sync::Once::new();
        SWEPT.call_once(|| sweep_bodies(dir, exec_timeout() + Duration::from_secs(60)));
        let p = dir.join(format!(".body-{}-{}.json", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let mut f = o.open(&p)?;
        let f2 = BodyFile(p);
        f.write_all(text.as_bytes())?;
        Ok(f2)
    }
}

/// A crash or kill between writing a body and the end of its call leaves the file behind, and
/// for mail that is a whole email in the clear. Remove other processes' bodies once they are
/// older than any call could run.
fn sweep_bodies(dir: &Path, older_than: Duration) {
    let mine = format!(".body-{}-", std::process::id());
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let stale = f.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age >= older_than);
        if name.starts_with(".body-") && name.ends_with(".json") && !name.starts_with(&mine) && stale {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

impl Drop for BodyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// What `parse_response` says about an answer with no body at all.
pub const EMPTY_ANSWER: &str = "swy returned an empty answer";

/// swy --json wraps the provider response. Accept the common shapes.
fn parse_response(stdout: &str) -> Result<Value> {
    if stdout.trim().is_empty() {
        return Err(anyhow!(EMPTY_ANSWER));
    }
    let v: Value = serde_json::from_str(stdout.trim()).context("swy returned non-JSON output")?;
    for key in ["data", "body", "response", "result"] {
        if let Some(inner) = v.get(key) {
            if inner.is_object() || inner.is_array() {
                return Ok(inner.clone());
            }
            if let Some(s) = inner.as_str() {
                if let Ok(parsed) = serde_json::from_str(s) {
                    return Ok(parsed);
                }
            }
        }
    }
    Ok(v)
}

/// swy marks a cut response with an `X-Swytchcode-Truncated` header, and says so when the cut
/// stops a response policy from checking it.
fn was_truncated(stdout: &str, stderr: &str) -> bool {
    let hit = |t: &str| {
        let t = t.to_ascii_lowercase();
        t.contains("x-swytchcode-truncated") || t.contains("cut off at the provider's max_response_bytes")
    };
    hit(stdout) || hit(stderr)
}

/// Seconds until one of our own speed policies lets this call through. swy reports a
/// RATE_LIMITED policy with the same exit code as a block; `category` and `retry_after` tell
/// them apart. Only a limit from a policy counts: it means the call never left this computer.
fn retry_after(stdout: &str, stderr: &str) -> Option<u64> {
    let v = refusal(stdout, stderr)?;
    (v["source"] == "policy" && v["category"] == "rate_limit").then(|| v["retry_after"].as_u64()).flatten()
}

/// How long to hold a refused call before sending it again, or None: give the error back.
/// Only for refusals that prove nothing ran: Google's "slow down" and our own speed policies.
/// `attempt` counts from 0.
pub(crate) fn hold(err: &SwyError, attempt: u32) -> Option<Duration> {
    let secs = |s: u64| Duration::from_millis(s * 1000 + crate::drive::jitter(1000));
    match err {
        SwyError::Http(code, msg) if attempt < 6 && crate::drive::slow_down(*code, msg) => {
            let ms = 1000u64 << attempt;
            Some(Duration::from_millis(ms + crate::drive::jitter(ms)))
        }
        // The speed policies look back one minute. A longer wait is a daily cap: say so instead.
        SwyError::Wait(_, s) if attempt < 6 && *s <= 120 => Some(secs((*s).max(1))),
        _ => None,
    }
}

/// swy's own answer about a call it did not make. It is one JSON line on stderr, between log lines.
fn refusal(stdout: &str, stderr: &str) -> Option<Value> {
    let one = |s: &str| serde_json::from_str::<Value>(s.trim()).ok().filter(Value::is_object);
    one(stdout).or_else(|| stderr.lines().filter_map(one).find(|v| v["error"].is_string()))
}

fn first_message(stdout: &str, stderr: &str) -> String {
    if let Some(v) = refusal(stdout, stderr) {
        for key in ["message", "error", "reason"] {
            if let Some(s) = v.get(key).and_then(Value::as_str) {
                // The errors above already say "blocked by Swytchcode policy".
                return s.strip_prefix("blocked by policy ").unwrap_or(s).to_string();
            }
        }
    }
    let s = stderr.trim();
    if s.is_empty() { stdout.trim().chars().take(300).collect() } else { s.chars().take(300).collect() }
}

#[cfg(test)]
mod tests {
    /// Both answers are swy 2.28.5's own, for a RATE_LIMITED and a POLICY_BLOCKED policy: same
    /// exit code, so only the fields tell a wait from a refusal (F-198).
    #[test]
    fn a_speed_policy_is_a_wait_and_a_block_is_not() {
        let limited = r#"{"error":"blocked by policy \"rate\": Slowing down","category":"rate_limit","source":"policy","retry_after":51}"#;
        let blocked = r#"{"error":"blocked by policy \"rep\": already","category":"policy_denied","source":"policy"}"#;
        assert_eq!(retry_after(limited, ""), Some(51));
        assert_eq!(retry_after(blocked, ""), None);
        assert_eq!(retry_after(r#"{"category":"rate_limit","source":"provider","retry_after":5}"#, ""), None, "Google's answer: the call was made");
        assert_eq!(retry_after(r#"{"category":"rate_limit","source":"policy"}"#, ""), None, "no end in sight: report it");
        let secs = |e: SwyError, n| hold(&e, n).map(|d| d.as_secs());
        assert!(matches!(secs(SwyError::Wait(String::new(), 51), 0), Some(51 | 52)));
        assert_eq!(secs(SwyError::Wait(String::new(), 3600), 0), None, "a daily cap is not waited out in a call");
        assert_eq!(secs(SwyError::Wait(String::new(), 5), 6), None);
        assert_eq!(secs(SwyError::Blocked(String::new()), 0), None);
        assert_eq!(secs(SwyError::Http(500, String::new()), 0), None, "it may have run");
        assert!(secs(SwyError::Http(429, String::new()), 0).is_some());
    }

    /// What swy 2.28.5 really prints for a refused call: nothing on stdout, and its JSON between
    /// log lines on stderr (F-238).
    #[test]
    fn a_refusal_is_read_from_the_line_swy_prints_it_on() {
        let around = |json: &str| format!("2026/12/24 11:36:32 [swytchcode exec] request tool=t\n{json}\n2026/12/24 11:36:32 [swytchcode exec] failed tool=t exit_code=6 error=policy violation\n");
        let blocked = around(r#"{"error":"blocked by policy \"so-approved-destinations\": This destination is not on the approved list","category":"policy_denied","source":"policy"}"#);
        assert_eq!(first_message("", &blocked), r#""so-approved-destinations": This destination is not on the approved list"#);
        assert_eq!(retry_after("", &blocked), None);
        let limited = around(r#"{"error":"blocked by policy \"rate\": Slowing down","category":"rate_limit","source":"policy","retry_after":51}"#);
        assert_eq!(retry_after("", &limited), Some(51));
        assert_eq!(first_message("", "plain words"), "plain words");
    }

    #[test]
    fn response_limit_is_raised_only_for_this_provider_and_never_lowered() {
        let dir = std::env::temp_dir().join(format!("sd-limit-{}", std::process::id()));
        let swy = Swy { bin: "swy".into(), project: dir.clone(), token: None, audit_dir: None, env: vec![] };
        let file = swy.policy_file("manifest.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let methods = ["drive.file.list", "gmail.users.messages.get"];
        assert_eq!(swy.raise_response_limit("google-drive", &methods, RESPONSE_LIMIT).unwrap(), 0, "no manifest yet is fine");
        assert_eq!(swy.response_limit("google-drive", &methods), Some(DEFAULT_RESPONSE_LIMIT));
        std::fs::write(&file, r#"{"google-drive.drive@v3": {"version": "v3"},
            "gmail.gmail": {"execution_policy": {"max_response_bytes": 5000000, "max_retries": 2}},
            "stripe.stripe": {"execution_policy": {"max_response_bytes": 1000}}}"#).unwrap();
        assert_eq!(swy.response_limit("google-drive", &methods), Some(DEFAULT_RESPONSE_LIMIT));
        assert_eq!(swy.raise_response_limit("google-drive", &methods, RESPONSE_LIMIT).unwrap(), 2);
        let v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(v["google-drive.drive@v3"]["execution_policy"]["max_response_bytes"], RESPONSE_LIMIT);
        assert_eq!(v["google-drive.drive@v3"]["version"], "v3");
        assert_eq!(v["gmail.gmail"]["execution_policy"], serde_json::json!({"max_response_bytes": 5000000, "max_retries": 2}), "a bigger limit stays");
        assert_eq!(v["stripe.stripe"]["execution_policy"]["max_response_bytes"], 1000, "other providers untouched");
        assert_eq!(swy.response_limit("google-drive", &methods), Some(RESPONSE_LIMIT as u64));
        std::fs::write(&file, r#"{"drive.files": {"execution_policy": {"max_response_bytes": 0}}}"#).unwrap();
        swy.raise_response_limit("google-drive", &methods, RESPONSE_LIMIT).unwrap();
        assert_eq!(swy.response_limit("google-drive", &methods), None, "0 means no limit and stays so");
        std::fs::remove_dir_all(dir).ok();
    }

    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_hung_command_is_stopped_at_the_deadline() {
        let mut c = Command::new("sh");
        c.args(["-c", "sleep 30"]);
        let t = std::time::Instant::now();
        let e = output_within(c, Duration::from_millis(300), None).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        assert!(t.elapsed() < Duration::from_secs(5), "must not wait for the child: {:?}", t.elapsed());
    }

    #[cfg(unix)]
    #[test]
    fn a_stopped_command_takes_what_it_started_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let late = dir.path().join("late");
        let mut c = Command::new("sh");
        c.args(["-c", "(sleep 1; echo x > \"$0\") & wait"]).arg(&late);
        assert_eq!(output_within(c, Duration::from_millis(300), None).unwrap_err().kind(), std::io::ErrorKind::TimedOut);
        std::thread::sleep(Duration::from_millis(1200));
        assert!(!late.exists(), "the call went on after it was reported as stopped");
    }

    #[cfg(unix)]
    #[test]
    fn output_within_keeps_output_and_feeds_stdin() {
        let mut c = Command::new("sh");
        c.args(["-c", "read a; echo got:$a; echo warn >&2; exit 3"]);
        let o = output_within(c, Duration::from_secs(10), Some(b"y\n")).unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "got:y\n");
        assert_eq!(String::from_utf8_lossy(&o.stderr), "warn\n");
        assert_eq!(o.status.code(), Some(3));
        let mut c = Command::new("sh");
        c.args(["-c", "read a || echo no-terminal"]);
        let o = output_within(c, Duration::from_secs(10), None).unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout), "no-terminal\n", "a prompt must not wait for input");
    }

    #[test]
    fn method_ids_must_be_enabled_in_tools() {
        let dir = tempfile::tempdir().unwrap();
        let s = Swy { bin: PathBuf::new(), project: dir.path().to_owned(), token: None, audit_dir: None, env: vec![] };
        std::fs::create_dir(dir.path().join(".swytchcode")).unwrap();
        std::fs::write(dir.path().join(".swytchcode/tooling.json"), r#"{"tools":{"a.get":{}},"notes":"b.get"}"#).unwrap();
        assert_eq!(s.missing_methods(&["a.get", "b.get"]), ["b.get"]);
    }

    #[test]
    fn replacing_a_different_pack_keeps_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let s = Swy { bin: PathBuf::new(), project: dir.path().to_owned(), token: None, audit_dir: None, env: vec![] };
        assert!(s.replace_pack("new").unwrap().is_none(), "nothing installed: nothing to replace");
        std::fs::create_dir_all(s.policy_file("")).unwrap();
        std::fs::write(s.policy_file("policies.json"), "new").unwrap();
        assert!(s.replace_pack("new").unwrap().is_none(), "same pack: untouched");
        std::fs::write(s.policy_file("policies.json"), "old").unwrap();
        assert!(s.check_existing_pack("new").is_err());
        let backup = s.replace_pack("new").unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(backup).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(s.policy_file("policies.json")).unwrap(), "new");
        assert!(s.check_existing_pack("new").is_ok());
    }

    #[test]
    fn swy_errors_are_kept_readable() {
        let s = said(b"", b"\x1b[31m\xc3\x97 Failed to fetch\x1b[0m\n  hint: check   network\n");
        assert_eq!(s, "× Failed to fetch hint: check network");
    }

    #[test]
    fn connection_failures_expose_only_known_codes() {
        for code in ["setup_required", "plan_limit"] {
            assert_eq!(connection_failure(&format!(r#"{{"code":"{code}","state":"private"}}"#), false), code);
        }
        let other = connection_failure("private plan_limit_suffix", false);
        assert!(!other.contains("private") && !other.contains("plan_limit"));
        // The words of swy 2.28.5 without a sign-in.
        let out = "error: login required to connect OAuth providers - run `swytchcode login`: not authenticated";
        assert_eq!(connection_failure(out, false), "Not signed in to Swytchcode.");
        assert_eq!(connection_failure(out, true), "Swytchcode refused the saved API key.");
        assert_eq!(connection_failure("no workspace linked for this directory", false), "No Swytchcode workspace is linked on this device.");
        // Both from another account's workspace: the first from swy, the second from its server.
        for out in ["error: no workspace named \"swy-project\" - create it with `swytchcode workspace use swy-project --create`",
                    r#"error: start connect: backend returned status 403: {"error":"Access denied - you do not have access to this workspace"}"#] {
            assert_eq!(connection_failure(out, false), "No Swytchcode workspace is linked on this device.");
        }
        assert_eq!(connection_failure("list workspaces: could not reach the registry after 3 attempts", false), "Swytchcode can't be reached.");
        assert_eq!(connection_failure("dial tcp: lookup x: no such host", true), "Swytchcode can't be reached.");
        assert_eq!(without_links("open https://auth.swytchcode.com/?state=abc for a@b.c now"), "open [removed] for [removed] now");
    }

    #[test]
    fn device_links_wait_for_complete_trusted_urls() {
        let partial = "Sign in at https://app.swytchcode.com/device?code=part";
        assert_eq!(device_link(partial), None);
        assert_eq!(device_link(&format!("{partial}ial\n")), Some("https://app.swytchcode.com/device?code=partial"));
        assert_eq!(device_link("https://swytchcode.com.other.invalid/\n"), None);
        assert_eq!(device_link("https://other.invalid@swytchcode.com/\n"), None);
    }

    #[test]
    fn browser_session_ignores_provider_status() {
        let account = "auth:   user session\nemail:   a@example.org\nsession: valid (expires in 50 minutes)";
        for note in ["Google Drive not set", "not inside a Swytchcode project"] {
            let output = format!("{account}\nProvider credentials: {note}");
            assert_eq!(browser_session(&output).as_deref(), Some("a@example.org"));
        }
        assert_eq!(browser_session(&account.replace("valid", "expired")), None);
        assert_eq!(browser_session(&account.replace("user session", "API key")), None);
        assert_eq!(browser_session("Not logged in.\nProvider credentials: a@example.org"), None);
    }

    #[test]
    fn big_bodies_go_through_a_private_file_that_is_removed() {
        let dir = std::env::temp_dir().join(format!("sd-body-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = BodyFile::write(&dir, "{\"raw\":\"x\"}").unwrap();
        let p = f.0.clone();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"raw\":\"x\"}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        }
        drop(f);
        assert!(!p.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bodies_left_by_a_crashed_process_are_removed_ours_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join(".body-999999999-0.json");
        let ours = dir.path().join(format!(".body-{}-7.json", std::process::id()));
        let other = dir.path().join("policies.json");
        for p in [&left, &ours, &other] {
            std::fs::write(p, "x").unwrap();
        }
        sweep_bodies(dir.path(), Duration::from_secs(3600));
        assert!(left.exists(), "a fresh body may belong to a call still running");
        sweep_bodies(dir.path(), Duration::ZERO);
        assert!(!left.exists() && ours.exists() && other.exists());
    }

    #[test]
    fn pack_lists_are_all_created() {
        // Every { "file": ... } list in the shipped pack must be one setup creates,
        // or swy stops every call when the file is missing.
        let pack: Value = serde_json::from_str(crate::POLICIES).unwrap();
        for (name, list) in pack["lists"].as_object().unwrap() {
            if let Some(f) = list.get("file").and_then(Value::as_str) {
                assert!(LIST_FILES.contains(&f), "list {name} reads {f}, which setup does not create");
            }
        }
    }
    #[test]
    fn spots_cut_responses() {
        assert!(was_truncated(r#"{"headers":{"X-Swytchcode-Truncated":"true"}}"#, ""));
        assert!(was_truncated("", "its response was cut off at the provider's max_response_bytes, so ..."));
        assert!(!was_truncated(r#"{"data":{"files":[]}}"#, ""));
    }

    #[test]
    fn unwraps_common_shapes() {
        assert_eq!(parse_response(r#"{"status_code":200,"data":{"a":1}}"#).unwrap()["a"], 1);
        assert_eq!(parse_response(r#"{"body":"{\"a\":2}"}"#).unwrap()["a"], 2);
        assert_eq!(parse_response(r#"{"a":3}"#).unwrap()["a"], 3);
    }
}
