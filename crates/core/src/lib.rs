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
pub mod job;
pub mod methods;
pub mod plan;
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
            swy: swy::Swy { bin: swy::Swy::locate()?, project: data_dir.join("swy-project"), token, audit_dir: Some(data_dir.clone()) },
            methods: methods::Methods::load(&config_dir.join("methods.toml"))?,
            data_dir,
            config_dir,
        })
    }

    pub fn drive(&self) -> Drive<'_> {
        Drive { swy: &self.swy, m: &self.methods }
    }

    /// First-run setup of the private Swytchcode project + policy pack.
    pub fn setup(&self) -> Result<()> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        self.swy.ensure_project(&self.methods.provider, &self.methods.all(), &self.methods.policies(POLICIES))
    }

    /// Explicit workspace operator setup. Never substitute this for either tenant.
    pub fn operator_link(&self) -> Result<String> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        let out = self.swy.run(&["auth", "connect", &self.methods.provider, "--json"])?;
        operator_url(&out)
            .ok_or_else(|| anyhow!("No usable HTTPS operator link. Check the workspace and CLI."))
    }

    /// Start connecting a Google account. Returns the one-time link (valid 10 minutes) to open
    /// in the user's normal browser.
    pub fn connect_link(&self, role: Role) -> Result<String> {
        let _lease = lease::Lease::take(&self.data_dir)?;
        let out = self.swy.run(&["auth", "connect", &self.methods.provider, "--tenant", role.tenant(), "--json"])?;
        find_url(&out).ok_or_else(|| anyhow!("No usable HTTPS sign-in link from Swytchcode. Check the CLI version and retry."))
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
    let status = if cfg!(windows) {
        std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).status()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).status()
    } else {
        std::process::Command::new("xdg-open").arg(url).status()
    };
    status.map(|_| ()).map_err(|e| anyhow!("could not open the browser: {e}"))
}

fn operator_url(text: &str) -> Option<String> {
    find_url(text).filter(|s| s.starts_with("https://auth.swytchcode.com/?") && s.bytes().all(|b| b.is_ascii_graphic()))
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
    fn bytes_and_links() {
        assert_eq!(human_bytes(15 * (1 << 30)), "15 GB");
        assert_eq!(human_bytes(2 * (1u64 << 40)), "2 TB");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(find_url(r#"{"url":"https://app.swytchcode.com/c/abc"}"#).unwrap(), "https://app.swytchcode.com/c/abc");
        assert_eq!(find_url("Open https://x.test/y to connect").unwrap(), "https://x.test/y");
        // The shape swy 2.28.3 really returns (seen on a real run).
        let real = r#"{"authorization_url":"https://auth.swytchcode.com/?state=eyJ\u0026api=https%3A%2F%2Fapi-v2.swytchcode.com%2Fv3","connected_account_uuid":"1f71443b","provider_slug":"google-drive","tenant_id":"swytchdrive-source"}"#;
        assert_eq!(operator_url(real), find_url(real));
        assert_eq!(operator_url("https://auth.swytchcode.com.evil.invalid/?state=x"), None);
        assert_eq!(operator_url(r#"{"url":"https://auth.swytchcode.com/?state=x y"}"#), None);
        assert_eq!(find_url(real).unwrap(), "https://auth.swytchcode.com/?state=eyJ&api=https%3A%2F%2Fapi-v2.swytchcode.com%2Fv3");
        assert_eq!(find_url(r#"{"authorization_url":"javascript:alert(1)"}"#), None);
    }
}
