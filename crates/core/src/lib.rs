//! SwytchDrive core, shared by the desktop app and the CLI.
//!
//! Flow: connect A and B (each a Swytchcode tenant) -> check space -> scan A -> plan ->
//! run the job (resumable) -> verify. Every Google call goes through `swy exec`.

pub mod agent;
pub mod approve;
pub mod audit;
pub mod cleanup;
pub mod lease;
pub mod mail;
pub mod drive;
pub mod endpoints;
pub mod job;
pub mod mcp;
pub mod methods;
pub mod objects_gate;
pub mod plan;
pub mod preflight;
pub mod pairs;
pub mod studio;
pub mod summary;
pub mod swy;
pub mod vault;

use anyhow::{anyhow, Context, Result};
use drive::{Drive, Role};
use std::path::PathBuf;

/// Default policy pack installed into SwytchDrive's Swytchcode project.
pub const POLICIES: &str = include_str!("../../../policies/policies.json");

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
        std::fs::write(self.data_dir.join("scan.sdv"), vault::lock(&serde_json::to_vec(items)?)?)?;
        Ok(())
    }

    pub fn load_scan(&self) -> Result<Vec<drive::Item>> {
        let data = std::fs::read(self.data_dir.join("scan.sdv")).context("No scan yet. Scan account A first.")?;
        Ok(serde_json::from_slice(&vault::unlock(&data)?)?)
    }

    /// The Swytchcode workspace this device's project uses, if one is set.
    pub fn workspace(&self) -> Option<String> {
        let bytes = std::fs::read(self.swy.project.join(".swytchcode/tooling.json")).ok()?;
        let config: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        let name = config["workspace"].as_str()?.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    /// A Swytchcode handle for the separate object storage project.
    pub fn objects_swy(&self) -> swy::Swy {
        swy::Swy {
            bin: self.swy.bin.clone(),
            project: objects_gate::project_dir(&self.data_dir),
            token: self.swy.token.clone(),
            audit_dir: Some(self.data_dir.clone()),
            env: vec![],
        }
    }

    pub fn drive(&self) -> Drive<'_> {
        Drive { swy: &self.swy, m: &self.methods }
    }

    /// First-run setup of the private Swytchcode project + policy pack.
    /// Back up an installed pack that differs from this build's and install this build's.
    /// Only on the person's explicit choice; run `setup` afterwards.
    pub fn replace_pack(&self) -> Result<Option<PathBuf>> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        self.swy.replace_pack(&self.methods.policies(POLICIES))
    }

    pub fn setup(&self) -> Result<()> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        self.swy.ensure_project(&self.methods.provider, &self.methods.all(), &self.methods.policies(POLICIES))?;
        self.swy.validate_drive_policy(&self.methods)
    }

    /// Explicit workspace operator setup. Never substitute this for either tenant.
    pub fn operator_link(&self) -> Result<String> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        let out = self.swy.run(&["auth", "connect", &self.methods.provider, "--json"])?;
        drive_url(&out, &self.methods.provider, None)
            .ok_or_else(|| anyhow!("No usable HTTPS operator link. Check the workspace and CLI."))
    }

    /// Start connecting a Google account. Returns the one-time link (valid 10 minutes) to open
    /// in the user's normal browser.
    pub fn connect_link(&self, role: Role) -> Result<String> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        let out = self.swy.run(&["auth", "connect", &self.methods.provider, "--tenant", role.tenant(), "--json"])?;
        drive_url(&out, &self.methods.provider, Some(role.tenant())).ok_or_else(|| anyhow!("No usable HTTPS sign-in link from Swytchcode. Check the CLI version and retry."))
    }

    /// After the browser step: read the account and make sure it's the one the user typed.
    pub fn confirm(&self, role: Role, expected_email: &str) -> Result<drive::AccountInfo> {
        let info = self.drive().account(role)?;
        if !info.email.eq_ignore_ascii_case(expected_email.trim()) {
            self.disconnect(role).ok();
            return Err(anyhow!("you typed {} but signed in as {}; disconnected, please try again", expected_email.trim(), info.email));
        }
        if role == Role::Dest {
            // The policy pack only lets files be shared with this address.
            let list = self.swy.policy_file("lists/dest_accounts.txt");
            std::fs::create_dir_all(list.parent().unwrap())?;
            std::fs::write(list, format!("{}\n", info.email))?;
        }
        Ok(info)
    }

    pub fn mail(&self) -> mail::Mail<'_> {
        mail::Mail { swy: &self.swy, m: &self.methods.mail }
    }

    /// Enable Gmail in the private Swytchcode project. Separate from `setup`: Drive works
    /// without it.
    pub fn setup_mail(&self) -> Result<()> {
        self.setup()?;
        self.swy.enable(&self.methods.mail.provider, &self.methods.mail.all())
    }

    /// Gmail is its own Swytchcode connection, even for the same Google account.
    pub fn connect_mail_link(&self, role: Role) -> Result<String> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        let out = self.swy.run(&["auth", "connect", &self.methods.mail.provider, "--tenant", role.tenant(), "--json"])?;
        find_url(&out).ok_or_else(|| anyhow!("No usable HTTPS sign-in link from Swytchcode. Check the CLI version and retry."))
    }

    /// After the browser step: the mailbox must be the one the user typed.
    pub fn confirm_mail(&self, role: Role, expected_email: &str) -> Result<(String, u64)> {
        let (email, total) = self.mail().profile(role)?;
        if !email.eq_ignore_ascii_case(expected_email.trim()) {
            self.swy.run(&["auth", "disconnect", &self.methods.mail.provider, "--tenant", role.tenant()]).ok();
            return Err(anyhow!("you typed {} but signed in to Gmail as {email}; disconnected, please try again", expected_email.trim()));
        }
        Ok((email, total))
    }

    pub fn disconnect(&self, role: Role) -> Result<()> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        self.swy.run(&["auth", "disconnect", &self.methods.provider, "--tenant", role.tenant()]).map(|_| ())
    }

    /// Start fresh on this device: disconnect both Google accounts (Drive and Gmail) and empty
    /// the destination share list. With `sign_out`, also end the Swytchcode browser session and
    /// forget the saved key. Files in Google and local records (scan, plan, journal, audit log)
    /// are not touched. Returns the steps that failed; an account that was never connected is
    /// not a failure.
    pub fn start_fresh(&self, sign_out: bool) -> Result<Vec<String>> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        let mut failed = Vec::new();
        for role in [Role::Source, Role::Dest] {
            for provider in [&self.methods.provider, &self.methods.mail.provider] {
                if let Err(e) = self.swy.run(&["auth", "disconnect", provider, "--tenant", role.tenant()]) {
                    if !not_connected(&e.to_string()) {
                        failed.push(format!("{} {provider}", role.label()));
                    }
                }
            }
        }
        let list = self.swy.policy_file("lists/dest_accounts.txt");
        if list.is_file() && std::fs::write(&list, "").is_err() {
            failed.push("destination share list".into());
        }
        if sign_out {
            if self.swy.session().is_some() && self.swy.run(&["logout"]).is_err() {
                failed.push("Swytchcode sign-out".into());
            }
            if vault::secret_delete("swytchcode-token").is_err() {
                failed.push("saved Swytchcode key".into());
            }
        }
        Ok(failed)
    }
}

/// swy's answer when there is nothing to disconnect for that tenant.
fn not_connected(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    ["not connected", "no connected", "not found", "no connection"].iter().any(|s| e.contains(s))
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_start_ignores_accounts_that_were_never_connected() {
        assert!(not_connected("swy auth failed: Error: no connected account for tenant swytchdrive-dest"));
        assert!(not_connected("Account NOT FOUND"));
        assert!(!not_connected("swy auth failed: network unreachable"));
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
