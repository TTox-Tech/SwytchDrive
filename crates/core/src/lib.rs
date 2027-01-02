//! SwytchDrive core, shared by the desktop app and the CLI.
//!
//! Flow: connect A and B (each a Swytchcode tenant) -> check space -> scan A -> plan ->
//! run the job (resumable) -> verify. Every Google call goes through `swy exec`.

pub mod agent;
pub mod applog;
pub mod approve;
pub mod agent_guard;
pub mod audit;
pub mod bg;
pub mod chats;
pub mod cleanup;
pub mod daytona;
pub mod diagnostics;
pub mod draft;
pub mod lease;
pub mod mail;
pub mod drive;
pub mod endpoints;
pub mod errors;
pub mod files;
pub mod history;
pub mod filter;
pub mod job;
pub mod keys;
pub mod mcp;
pub mod methods;
pub mod objects_gate;
pub mod objects_plan;
pub mod people;
pub mod plan;
pub mod preflight;
pub mod readiness;
pub mod redact;
pub mod report;
pub mod settings;
pub mod spec;
pub mod pairs;
pub mod studio;
pub mod summary;
#[cfg(unix)]
pub mod jail;
#[cfg(unix)]
pub mod sandbox;
pub mod swy;
pub mod tls;
pub mod trace;
pub mod usage;
pub mod vault;
pub mod workspaces;

use anyhow::{anyhow, Context, Result};
use drive::{Drive, Role};
use std::path::PathBuf;

/// Default policy pack installed into SwytchDrive's Swytchcode project.
pub const POLICIES: &str = include_str!("../../../policies/policies.json");

/// SHA-256 of every policy pack, as reviewed (gap SE-5). A change to a pack must change this
/// file in the same commit, so the policy gate in CI and a reviewer both see it. The build
/// refuses (test `packs_match_their_pinned_hashes`) when the two disagree.
pub const PACK_PINS: &str = include_str!("../../../policies/PACK.sha256");

/// Hex SHA-256 of a policy pack's text.
pub fn pack_sha256(pack: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(pack.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod pack_tests {
    #[test]
    fn packs_match_their_pinned_hashes() {
        for (file, pack) in [("policies.json", super::POLICIES), ("objects/policies.json", crate::objects_gate::POLICIES), ("daytona/policies.json", crate::daytona::POLICIES)] {
            let pinned = super::PACK_PINS.lines().find_map(|l| l.split_once("  ").filter(|(_, f)| *f == file).map(|(h, _)| h));
            assert_eq!(pinned, Some(super::pack_sha256(pack).as_str()), "update policies/PACK.sha256 for {file} (and say why in policies/CHANGES.md if it loosens a rule)");
        }
    }
}

pub struct Ctx {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub swy: swy::Swy,
    pub methods: methods::Methods,
}

impl Ctx {
    pub fn open() -> Result<Ctx> {
        let dirs = directories::ProjectDirs::from("tech", "TTox", "SwytchDrive").ok_or_else(|| anyhow!("no home folder"))?;
        let data_dir = std::env::var_os("SWYTCHDRIVE_HOME").map(PathBuf::from).unwrap_or_else(|| dirs.data_dir().to_path_buf());
        let config_dir = std::env::var_os("SWYTCHDRIVE_HOME").map(PathBuf::from).unwrap_or_else(|| dirs.config_dir().to_path_buf());
        for d in [&data_dir, &config_dir] {
            std::fs::create_dir_all(d).with_context(|| format!("creating {}", d.display()))?;
            restrict(d);
        }
        applog::init(&data_dir);
        for old in mcp::PLAIN_FILES {
            let _ = files::remove(&data_dir.join(old));
        }
        let token = vault::secret_get("swytchcode-token").ok().flatten();
        Ok(Ctx {
            swy: swy::Swy { bin: swy::Swy::locate()?, project: data_dir.join("swy-project"), token, audit_dir: Some(data_dir.clone()), env: vec![] },
            methods: methods::Methods::load(&config_dir.join("methods.toml"))?,
            data_dir,
            config_dir,
        })
    }

    /// The last read-only scan of A, encrypted at rest.
    pub fn save_scan(&self, items: &[drive::Item]) -> Result<()> {
        files::save_sealed(&self.data_dir.join(SCAN), "scan", &items)
    }

    pub fn load_scan(&self) -> Result<Vec<drive::Item>> {
        let data = std::fs::read(self.data_dir.join(SCAN)).context("No scan yet. Scan the source account first.")?;
        Ok(serde_json::from_slice(&vault::unlock_for("scan", &data)?)?)
    }

    /// The saved scan, when it is recent enough to use instead of listing A again, with its
    /// age. Every listing page is a billed Swytchcode call (F-132). Not reused once older than
    /// [`scan_reuse_window`], or once something that changes what A holds happened after it:
    /// a move started (a transfer changes owners in A) or account A was connected or
    /// disconnected (see [`Ctx::mark_scan_stale`]).
    pub fn reusable_scan(&self) -> Option<(Vec<drive::Item>, std::time::Duration)> {
        let modified = |name| std::fs::metadata(self.data_dir.join(name)).and_then(|m| m.modified()).ok();
        let at = modified(SCAN)?;
        let age = scan_reuse_age(at, modified(SCAN_STALE), std::time::SystemTime::now(), scan_reuse_window())?;
        Some((self.load_scan().ok()?, age))
    }

    /// List A, with its shared drives when the person asked for them.
    pub fn list_source(&self, progress: impl FnMut(usize)) -> Result<Vec<drive::Item>> {
        self.drive().scan(drive::Role::Source, settings::Settings::load(&self.data_dir).shared_drives, progress)
    }

    /// The next scan must list A again (the saved one stays for `ls` and the plan screens).
    pub fn mark_scan_stale(&self) {
        mark_scan_stale(&self.data_dir);
    }

    /// When an account was last connected, disconnected or changed by a move.
    pub(crate) fn accounts_changed(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.data_dir.join(SCAN_STALE)).and_then(|m| m.modified()).ok()
    }

    /// The Swytchcode workspace this device's project uses, if one is set.
    pub fn workspace(&self) -> Option<String> {
        self.swy.workspace()
    }

    /// A Swytchcode handle for the separate object storage project.
    pub fn objects_swy(&self) -> swy::Swy {
        self.swy_in(objects_gate::project_dir(&self.data_dir))
    }

    /// The same for the Daytona project.
    pub fn daytona_swy(&self) -> swy::Swy {
        self.swy_in(daytona::project_dir(&self.data_dir))
    }

    fn swy_in(&self, project: PathBuf) -> swy::Swy {
        swy::Swy { bin: self.swy.bin.clone(), project, token: self.swy.token.clone(), audit_dir: Some(self.data_dir.clone()), env: vec![] }
    }

    pub fn drive(&self) -> Drive<'_> {
        Drive { swy: &self.swy, m: &self.methods }
    }

    /// Back up an installed pack that differs from this build's and install this build's.
    /// Only on the person's explicit choice; run `setup` afterwards.
    pub fn replace_pack(&self) -> Result<Option<PathBuf>> {
        let _lease = lease::Lease::take_for(&self.data_dir, "replacing the policy pack")?;
        self.swy.replace_pack(&self.methods.policies(POLICIES))
    }

    /// First-run setup of the private Swytchcode project + policy pack. `workspace` is the
    /// person's choice of one of their Swytchcode workspaces, `create` makes it when it is new.
    pub fn setup(&self, workspace: Option<&str>, create: bool) -> Result<()> {
        let _lease = lease::Lease::take_for(&self.data_dir, "setting up the Swytchcode project")?;
        self.swy.check_existing_pack(&self.methods.policies(POLICIES))?;
        if let workspaces::Linked::Choose(all) = self.link_workspace(workspace, create)? {
            return Err(anyhow!("Your Swytchcode account has these workspaces: {}. Run `swytchdrive setup --workspace NAME` with one of them, or add --create for a new one.", all.join(", ")));
        }
        self.swy.ensure_project(&self.methods.provider, &self.methods.all(), &self.methods.optional(), &self.methods.policies(POLICIES))?;
        self.swy.validate_drive_policy(&self.methods)
    }

    /// Explicit workspace operator setup. Never substitute this for either tenant.
    pub fn operator_link(&self) -> Result<String> {
        let _lease = lease::Lease::take_for(&self.data_dir, "authorizing the Drive app")?;
        self.need_workspace()?;
        let out = self.swy.run(&["auth", "connect", &self.methods.provider, "--json"])?;
        drive_url(&out, &self.methods.provider, None)
            .ok_or_else(|| anyhow!("No usable HTTPS operator link. Check the workspace and CLI."))
    }

    /// Start connecting a Google account. Returns the one-time link (valid 10 minutes) to open
    /// in the user's normal browser.
    pub fn connect_link(&self, role: Role) -> Result<String> {
        let _lease = lease::Lease::take_for(&self.data_dir, "connecting an account")?;
        self.need_workspace()?;
        let out = self.swy.run(&["auth", "connect", &self.methods.provider, "--tenant", role.tenant(), "--json"])?;
        drive_url(&out, &self.methods.provider, Some(role.tenant())).ok_or_else(|| anyhow!("No usable HTTPS sign-in link from Swytchcode. Check the CLI version and retry."))
    }

    /// After the browser step: read the account and make sure it's the one the user typed.
    pub fn confirm(&self, role: Role, expected_email: &str) -> Result<drive::About> {
        let about = self.drive().about(role)?;
        let info = about.account();
        if !info.email.eq_ignore_ascii_case(expected_email.trim()) {
            let ended = self.disconnect(role);
            return Err(wrong_account(expected_email, &info.email, ended));
        }
        if role == Role::Source {
            self.mark_scan_stale();
        }
        if role == Role::Dest {
            // The policy pack only lets files be shared with this address.
            let list = self.swy.policy_file("lists/dest_accounts.txt");
            std::fs::create_dir_all(list.parent().context("no folder")?)?;
            std::fs::write(list, format!("{}\n", info.email))?;
        }
        Ok(about)
    }

    pub fn mail(&self) -> mail::Mail<'_> {
        mail::Mail { swy: &self.swy, m: &self.methods.mail }
    }

    /// Enable Gmail in the private Swytchcode project. Separate from `setup`: Drive works
    /// without it.
    pub fn setup_mail(&self) -> Result<()> {
        self.setup(None, false)?;
        self.swy.enable(&self.methods.mail.provider, &self.methods.mail.all())
    }

    /// Gmail is its own Swytchcode connection, even for the same Google account.
    pub fn connect_mail_link(&self, role: Role) -> Result<String> {
        let _lease = lease::Lease::take_for(&self.data_dir, "connecting Gmail")?;
        self.need_workspace()?;
        let out = self.swy.run(&["auth", "connect", &self.methods.mail.provider, "--tenant", role.tenant(), "--json"])?;
        find_url(&out).ok_or_else(|| anyhow!("No usable HTTPS sign-in link from Swytchcode. Check the CLI version and retry."))
    }

    /// After the browser step: the mailbox must be the one the user typed.
    pub fn confirm_mail(&self, role: Role, expected_email: &str) -> Result<(String, u64)> {
        let (email, total) = self.mail().profile(role)?;
        if !email.eq_ignore_ascii_case(expected_email.trim()) {
            let ended = self.end_connection(role, &self.methods.mail.provider);
            return Err(wrong_account(expected_email, &email, ended));
        }
        Ok((email, total))
    }

    pub fn disconnect(&self, role: Role) -> Result<()> {
        let _lease = lease::Lease::take_for(&self.data_dir, "disconnecting an account")?;
        if role == Role::Source {
            self.mark_scan_stale();
        }
        self.end_connection(role, &self.methods.provider)
    }

    fn end_connection(&self, role: Role, provider: &str) -> Result<()> {
        match self.drop_account(role, provider) {
            Dropped::Yes => Ok(()),
            Dropped::HereOnly => Err(anyhow!("The {} account was removed from this device, but Swytchcode could not be reached and may still have it connected. Try again when you are online and signed in.", role.label())),
            Dropped::NotHere | Dropped::Unsure => Err(anyhow!("The {} account may still be connected: Swytchcode did not confirm the disconnect. Try again.", role.label())),
        }
    }

    /// Disconnect one account and say what is certain about it. An account that was never
    /// connected counts as gone.
    fn drop_account(&self, role: Role, provider: &str) -> Dropped {
        let args = ["auth", "disconnect", provider, "--tenant", role.tenant()];
        let err = match self.swy.run_confirmed(&args) {
            Ok(_) => return Dropped::Yes,
            Err(e) => e.to_string(),
        };
        if not_connected(&err) {
            return Dropped::Yes;
        }
        if unreachable(&err) {
            let here = [args.as_slice(), &["--local"]].concat();
            return if self.swy.run_confirmed(&here).is_ok() { Dropped::HereOnly } else { Dropped::NotHere };
        }
        // swy's wording can change: a provider that is no longer listed is gone, whatever the
        // disconnect said.
        match self.swy.run(&["auth", "status", "--tenant", role.tenant()]) {
            Ok(listed) if !lists_provider(&listed, provider) => Dropped::Yes,
            _ => Dropped::Unsure,
        }
    }

    /// Whose browser sign-in Swytchcode calls run under. `None` with a key: swy uses the key
    /// first, and does not say which account a key belongs to.
    pub fn active_session(&self) -> Option<String> {
        let key = self.swy.token.is_some() || std::env::var("SWYTCHCODE_TOKEN").is_ok_and(|v| !v.trim().is_empty());
        if key { None } else { self.swy.session() }
    }

    /// Keep one Swytchcode sign-in on this device and remove the other. The one to keep must
    /// be there first, so this never leaves the device without any.
    pub fn keep_sign_in(&self, keep: SignIn) -> Result<()> {
        let _lease = lease::Lease::take_for(&self.data_dir, "changing the Swytchcode sign-in")?;
        match keep {
            SignIn::Browser => {
                if self.swy.session().is_none() {
                    return Err(anyhow!("Not signed in to Swytchcode."));
                }
                vault::secret_delete("swytchcode-token")?;
            }
            SignIn::Key => {
                if self.swy.token.is_none() {
                    return Err(anyhow!("No API key is saved."));
                }
                if self.swy.session().is_some() {
                    self.swy.logout()?;
                }
            }
        }
        // The other sign-in can have other Google accounts connected.
        self.mark_scan_stale();
        Ok(())
    }

    /// Note which Swytchcode account is in use, given its browser sign-in if there is one, so
    /// history is kept apart (F-190). Does nothing when signed out, or while a move runs: that
    /// move belongs to the account that started it.
    pub fn note_account(&self, session: Option<&str>) -> Result<()> {
        let key = self.swy.token.is_some() || std::env::var("SWYTCHCODE_TOKEN").is_ok_and(|v| !v.trim().is_empty());
        if !key && session.is_none() {
            return Ok(());
        }
        let account = chats::owner_key(if key { None } else { session }, self.workspace().as_deref());
        if history::current(&self.data_dir).as_deref() == Some(account.as_str()) {
            return Ok(());
        }
        let _lease = lease::Lease::take_for(&self.data_dir, "changing the Swytchcode account")?;
        history::switch_to(&self.data_dir, &account)
    }

    /// Start fresh on this device: disconnect both Google accounts (Drive and Gmail), empty
    /// the destination share list and drop the assistant's waiting move request and question.
    /// With `sign_out`, also end the Swytchcode browser session and forget the saved key.
    /// The move goes to this account's history and the scan and spec are cleared. Files in Google
    /// and the audit log are not touched.
    ///
    /// An account that was never connected is not a failure. When Swytchcode can't be reached
    /// with this device's sign-in, only the local copies can go: the result says so in
    /// `server_kept`, and the next connect for that account replaces the server copy.
    pub fn start_fresh(&self, sign_out: bool) -> Result<Fresh> {
        let _lease = lease::Lease::take_for(&self.data_dir, "starting fresh")?;
        self.mark_scan_stale();
        let mut out = Fresh::default();
        for role in [Role::Source, Role::Dest] {
            for provider in [&self.methods.provider, &self.methods.mail.provider] {
                match self.drop_account(role, provider) {
                    Dropped::Yes => {}
                    Dropped::HereOnly => out.server_kept = true,
                    Dropped::NotHere => {
                        out.failed.push(format!("{} {provider} (this device)", role.label()));
                        out.server_kept = true;
                    }
                    Dropped::Unsure => out.failed.push(format!("{} {provider}", role.label())),
                }
            }
        }
        let list = self.swy.policy_file("lists/dest_accounts.txt");
        if list.is_file() && std::fs::write(&list, "").is_err() {
            out.failed.push("destination share list".into());
        }
        // A waiting request names the old accounts; approving it after a fresh start would
        // move between people who are no longer signed in.
        if mcp::MoveRequest::clear(&self.data_dir).is_err() || mcp::AskRequest::clear(&self.data_dir).is_err() {
            out.failed.push("assistant's waiting request".into());
        }
        if history::put_away(&self.data_dir).is_err() {
            out.failed.push("last move".into());
        }
        if sign_out {
            if self.swy.session().is_some() && self.swy.logout().is_err() {
                out.failed.push("Swytchcode sign-out".into());
            }
            if vault::secret_delete("swytchcode-token").is_err() {
                out.failed.push("saved Swytchcode key".into());
            }
        }
        Ok(out)
    }
}

/// The two ways to be signed in to Swytchcode on a device.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SignIn {
    Browser,
    Key,
}

/// How a disconnect ended.
enum Dropped {
    Yes,
    /// Gone from this device; Swytchcode was out of reach and may still have it.
    HereOnly,
    /// Swytchcode was out of reach and the local copy did not go either.
    NotHere,
    Unsure,
}

fn wrong_account(typed: &str, got: &str, ended: Result<()>) -> anyhow::Error {
    match ended {
        Ok(()) => anyhow!("you typed {} but signed in as {got}; disconnected, please try again", typed.trim()),
        Err(e) => anyhow!("you typed {} but signed in as {got}. {e}", typed.trim()),
    }
}

/// What `start_fresh` could not finish.
#[derive(Debug, Default)]
pub struct Fresh {
    /// Steps that failed on this device or on Swytchcode.
    pub failed: Vec<String>,
    /// Swytchcode was out of reach (no valid sign-in or no network): local copies are gone,
    /// its copy of the Google connections stays until the next connect replaces it.
    pub server_kept: bool,
}

/// swy's answer when there is nothing to disconnect for that tenant.
fn not_connected(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    ["not connected", "no connected", "not found", "no connection", "has not connected", "tenant_not_connected"].iter().any(|s| e.contains(s))
}

/// swy could not ask its server: no valid sign-in or key, no workspace, or no network.
fn unreachable(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    ["cannot reach the server", "not logged in", "no workspace", "not authenticated", "unauthorized", "401", "network is unreachable", "no such host", "connection refused"]
        .iter()
        .any(|s| e.contains(s))
}

/// Whether `swy auth status` output still lists this provider (a whole word, so gmail does not
/// match a longer slug).
fn lists_provider(status: &str, provider: &str) -> bool {
    if status.to_ascii_lowercase().contains("no connected accounts") {
        return false;
    }
    status.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).any(|w| w.eq_ignore_ascii_case(provider))
}

/// Owner-only permissions on our folders (Unix). Windows profile folders are already per-user.
fn restrict(p: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
    }
    let _ = p;
}

/// Open a link in the user's normal browser.
pub fn open_in_browser(url: &str) -> Result<()> {
    if !url.starts_with("https://") {
        return Err(anyhow!("refusing to open a non-https link"));
    }
    let mut opener = std::process::Command::new(if cfg!(windows) { "rundll32" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
    if cfg!(windows) {
        opener.arg("url.dll,FileProtocolHandler");
    }
    dispatch(opener.arg(url))
}

// An opener may echo its arguments. Never forward its output to the terminal.
fn dispatch(opener: &mut std::process::Command) -> Result<()> {
    use std::process::Stdio;
    let status = opener.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if status.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err(anyhow!("Browser launch failed. Check the default browser and retry with a fresh link."))
    }
}

// Check the pinned CLI response before sending a single-use link to the OS.
// Preserve the original bytes. Parsing the query must never request the URL.
fn drive_url(text: &str, provider: &str, tenant: Option<&str>) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Authorization {
        authorization_url: String,
        provider_slug: Option<String>,
        tenant_id: Option<String>,
    }
    let reply: Authorization = serde_json::from_str(text).ok()?;
    if reply.tenant_id.as_deref() != tenant || reply.provider_slug.as_deref().is_some_and(|slug| slug != provider)
        || (tenant.is_some() && reply.provider_slug.is_none()) {
        return None;
    }
    let link = reply.authorization_url;
    let query = link.strip_prefix("https://auth.swytchcode.com/?")?;
    if link.len() >= 4096 || !query.bytes().all(|b| b.is_ascii_graphic()) || query.contains(['#', '\\']) {
        return None;
    }
    let (mut state, mut api) = (false, false);
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "state" if !state && !value.is_empty() && value.bytes().all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c)) => state = true,
            "api" if !api && value == "https://api-v2.swytchcode.com/v3" => api = true,
            _ => return None,
        }
    }
    state.then_some(link)
}

fn find_url(text: &str) -> Option<String> {
    // Only https links are ever opened.
    let https = |u: &str| u.starts_with("https://").then(|| u.to_string());
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text.trim()) {
        // swy 2.28.3 answers `auth connect --json` with {"authorization_url": ...}.
        for k in ["authorization_url", "url", "link", "connect_url", "auth_url"] {
            if let Some(u) = v.get(k).and_then(|x| x.as_str()) {
                return https(u);
            }
        }
    }
    text.split_whitespace().find(|w| w.starts_with("https://")).map(|w| w.trim_matches(|c| c == '"' || c == ',').to_string())
}

/// Characters that hide or reorder text a person reads: controls, bidi overrides and isolates,
/// zero-width marks and line separators. Agent-written text that a person approves must not
/// contain them, so what is shown is what is stored (Trojan Source, CVE-2021-42574).
pub fn hidden_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
}

pub fn human_bytes(b: u64) -> String {
    const U: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else if v >= 100.0 || v.fract() < 0.05 { format!("{v:.0} {}", U[i]) } else { format!("{v:.1} {}", U[i]) }
}

const SCAN: &str = "scan.sdv";
const SCAN_STALE: &str = "scan.stale";
/// How long a saved scan is used instead of listing A again (F-132).
pub const SCAN_REUSE_MINUTES: u64 = 30;

/// `SWYTCHDRIVE_SCAN_REUSE_MINUTES` overrides [`SCAN_REUSE_MINUTES`]; 0 turns reuse off.
pub fn scan_reuse_window() -> std::time::Duration {
    let minutes = std::env::var("SWYTCHDRIVE_SCAN_REUSE_MINUTES").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(SCAN_REUSE_MINUTES);
    std::time::Duration::from_secs(minutes * 60)
}

/// The age of a scan saved at `at` if it may still be used: younger than `window`, not from
/// the future, and saved after the last stale mark.
fn scan_reuse_age(at: std::time::SystemTime, stale: Option<std::time::SystemTime>, now: std::time::SystemTime, window: std::time::Duration) -> Option<std::time::Duration> {
    let age = now.duration_since(at).ok()?;
    (age < window && stale.is_none_or(|s| s < at)).then_some(age)
}

/// See [`Ctx::mark_scan_stale`]; the mover calls this with only the data folder.
pub fn mark_scan_stale(data_dir: &std::path::Path) {
    // Best effort: if the marker can't be written, the age limit still applies.
    std::fs::write(data_dir.join(SCAN_STALE), b"").ok();
}

/// "4 min ago", for messages about a reused scan.
pub fn ago(age: std::time::Duration) -> String {
    match age.as_secs() / 60 {
        0 => "less than a minute ago".into(),
        1 => "1 min ago".into(),
        m => format!("{m} min ago"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_scan_is_reused_only_while_young_and_before_anything_changed_a() {
        use std::time::{Duration, SystemTime};
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let min = |m: u64| Duration::from_secs(m * 60);
        let window = min(30);
        assert_eq!(scan_reuse_age(at, None, at + min(4), window), Some(min(4)));
        assert_eq!(scan_reuse_age(at, None, at + min(30), window), None, "too old");
        assert_eq!(scan_reuse_age(at, None, at - min(1), window), None, "clock went back");
        assert_eq!(scan_reuse_age(at, Some(at - min(1)), at + min(4), window), Some(min(4)), "marked before the scan");
        assert_eq!(scan_reuse_age(at, Some(at + min(2)), at + min(4), window), None, "a move or a new account A after the scan");
        assert_eq!(scan_reuse_age(at, Some(at), at + min(4), window), None, "same instant counts as after");
        assert_eq!(scan_reuse_age(at, None, at, Duration::ZERO), None, "0 minutes turns reuse off");
        assert_eq!(ago(min(1)), "1 min ago");
    }
    #[test]
    fn fresh_start_ignores_accounts_that_were_never_connected() {
        assert!(not_connected("swy auth failed: Error: no connected account for tenant swytchdrive-dest"));
        assert!(not_connected("Account NOT FOUND"));
        assert!(!not_connected("swy auth failed: network unreachable"));
        assert!(not_connected("No connected account for google-drive for end user \"swytchdrive-source\"."));
        assert!(not_connected("end user \"swytchdrive-dest\" has not connected gmail yet"));
    }
    #[test]
    fn fresh_start_tells_an_unreachable_server_apart() {
        assert!(unreachable("swy auth failed: error: cannot reach the server to disconnect google-drive for end user \"swytchdrive-source\" (not logged in or no workspace found)"));
        assert!(unreachable("HTTP 401 Unauthorized"));
        assert!(!unreachable("swy auth failed: permission denied"));
    }
    #[test]
    fn fresh_start_reads_auth_status() {
        assert!(!lists_provider("No connected accounts. Run `swytchcode auth connect <provider>`.", "gmail"));
        assert!(lists_provider("PROVIDER      ACCOUNT\ngoogle-drive  a@example.com", "google-drive"));
        assert!(!lists_provider("PROVIDER      ACCOUNT\ngoogle-drive  a@example.com", "gmail"));
        assert!(!lists_provider("google-drive-v2  a@example.com", "google-drive"));
    }
    #[test]
    #[cfg(unix)]
    fn opener_requires_a_successful_exit() {
        use std::process::Command;
        assert!(dispatch(&mut Command::new("true")).is_ok());
        for program in ["false", "missing-synthetic-opener"] {
            let error = dispatch(Command::new(program).arg("private-state")).unwrap_err();
            assert!(!error.to_string().contains("private-state"));
        }
    }

    #[test]
    fn hidden_characters() {
        for c in ['\n', '\u{202E}', '\u{2066}', '\u{200B}', '\u{200D}', '\u{FEFF}', '\u{2028}', '\u{E0041}'] {
            assert!(hidden_char(c), "{c:?}");
        }
        assert!(!"Finance review, Fotos 2024 é ü 日本".chars().any(hidden_char));
    }

    #[test]
    fn bytes_and_links() {
        assert_eq!(human_bytes(15 * (1 << 30)), "15 GB");
        assert_eq!(human_bytes(2 * (1u64 << 40)), "2 TB");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(find_url(r#"{"url":"https://app.swytchcode.com/c/abc"}"#).unwrap(), "https://app.swytchcode.com/c/abc");
        assert_eq!(find_url("Open https://x.test/y to connect").unwrap(), "https://x.test/y");
        // The shape swy 2.28.3 really returns (seen on a real run).
        let real = r#"{"authorization_url":"https://auth.swytchcode.com/?state=eyJ\u0026api=https%3A%2F%2Fapi-v2.swytchcode.com%2Fv3","connected_account_uuid":"1f71443b","provider_slug":"google-drive","tenant_id":"swytchdrive-source"}"#;
        let source = Some(Role::Source.tenant());
        assert_eq!(drive_url(real, "google-drive", source), find_url(real));
        assert!(drive_url(real, "google-drive", None).is_none());
        assert!(drive_url(real, "google-drive", Some(Role::Dest.tenant())).is_none());
        assert!(drive_url(real, "gmail", source).is_none());
        assert!(drive_url("not JSON", "google-drive", source).is_none());
        let operator = r#"{"authorization_url":"https://auth.swytchcode.com/?state=one"}"#;
        assert!(drive_url(operator, "google-drive", None).is_some());
        assert!(drive_url(operator, "google-drive", source).is_none());
        for bad in ["state=", "state=a&state=b", "state=x&%61pi=https://other.invalid", "state=x#y",
                    "state=x&next=y", "state=%0a", "state=x&api=https://api-v2.swytchcode.com/v3&api=x"] {
            assert!(drive_url(&operator.replace("state=one", bad), "google-drive", None).is_none());
        }
        assert!(drive_url(&operator.replace(".com/", ".com.evil.invalid/"), "google-drive", None).is_none());
        assert_eq!(find_url(real).unwrap(), "https://auth.swytchcode.com/?state=eyJ&api=https%3A%2F%2Fapi-v2.swytchcode.com%2Fv3");
        assert_eq!(find_url(r#"{"authorization_url":"javascript:alert(1)"}"#), None);
    }
}
