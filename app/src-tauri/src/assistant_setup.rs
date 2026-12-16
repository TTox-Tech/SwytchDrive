//! Local discovery only. Never execute a program found via PATH to identify it.
use super::{agent::Agent, demo_home, R};
use std::path::{Path, PathBuf};

fn name(a: Agent) -> &'static str {
    match a {
        Agent::Hermes => "hermes",
        Agent::OpenClaw => "openclaw",
    }
}

fn found(a: Agent, dirs: impl Iterator<Item = PathBuf>) -> bool {
    dirs.filter(|d| d.is_absolute()).any(|dir| {
        let path = dir.join(name(a));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        {
            path.with_extension("exe").is_file() || path.with_extension("cmd").is_file()
        }
    })
}

fn installed(a: Agent) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let local = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin"));
    found(a, std::env::split_paths(&path).chain(local))
}

fn can_install() -> bool {
    cfg!(target_os = "linux")
        && !demo_home()
        && Path::new("/usr/bin/bash").is_file()
        && std::env::var_os("XDG_RUNTIME_DIR").is_some()
}

#[tauri::command]
pub fn assistant_cli(which: String) -> R<(bool, bool)> {
    let a = Agent::parse(&which).map_err(super::e)?;
    Ok((installed(a), can_install()))
}

use std::process::{Command, Stdio};
use swytchdrive_core::vault;

fn desktop(program: &Path) -> R<Command> {
    if !can_install() {
        return Err("Desktop setup unavailable.".into());
    }
    let mut cmd = Command::new(program);
    cmd.env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for var in [
        "HOME",
        "USER",
        "LANG",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XAUTHORITY",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
        "XDG_SESSION_TYPE",
        "XDG_CURRENT_DESKTOP",
    ] {
        if let Some(v) = std::env::var_os(var) {
            cmd.env(var, v);
        }
    }
    cmd.env("PATH", "/usr/bin:/bin");
    Ok(cmd)
}

fn hermes() -> R<Command> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|h| h.is_absolute())
        .ok_or("Cannot locate Hermes.")?;
    let dir = home.join(".local/bin");
    if !found(Agent::Hermes, std::iter::once(dir.clone())) {
        return Err("Check the user installation of Hermes.".into());
    }
    desktop(&dir.join("hermes"))
}

// Tools stay off for the API server. Listing mobile_device as known stops Hermes from
// enabling that plugin there as "new". The model is only a starting default: users may
// switch it with `hermes model` (Hermes retires ChatGPT models over time).
const TOOLS_OFF: &str = "platform_toolsets:\n  api_server: []\nknown_plugin_toolsets:\n  api_server: [mobile_device]\n";
const MODEL: &str = "model:\n  provider: openai-codex\n  default: gpt-6.1-sol\n";

fn safe_config(text: &str) -> bool {
    text.contains(TOOLS_OFF)
        && text.matches("api_server").count() == 2
        && text.contains("provider: openai-codex")
}

fn chat_profile(dir: &Path) -> R<PathBuf> {
    let profile = dir.join("hermes-chat");
    let file = profile.join("config.yaml");
    if !profile.exists() {
        std::fs::create_dir(&profile).map_err(super::e)?;
        std::fs::File::create_new(&file)
            .and_then(|mut f| std::io::Write::write_all(&mut f, format!("{MODEL}{TOOLS_OFF}").as_bytes()))
            .map_err(super::e)?;
    }
    if !safe_config(&std::fs::read_to_string(file).map_err(super::e)?) {
        return Err("Managed profile changed. Review the configuration.".into());
    }
    Ok(profile)
}

static SETUP: std::sync::Mutex<()> = std::sync::Mutex::new(());
static GATEWAY: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

/// Run blocking setup work off the async runtime so other commands stay responsive.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(super::e)?
}

// Hermes owns PKCE and the callback. No CLI output, OAuth code or token goes to the renderer.
// Sign-in always uses the managed profile, never the user's own ~/.hermes.
#[tauri::command]
pub async fn hermes_sign_in() -> R<()> {
    let dir = super::ctx()?.data_dir;
    blocking(move || {
        let _guard = SETUP.try_lock().map_err(|_| "Setup is busy.")?;
        let mut cmd = hermes()?;
        cmd.env("HERMES_HOME", chat_profile(&dir)?);
        let ok = cmd
            .args([
                "auth",
                "add",
                "openai-codex",
                "--type",
                "oauth",
                "--browser",
                "--timeout",
                "300",
            ])
            .status()
            .map_err(super::e)?;
        if !ok.success() {
            return Err("Browser sign-in did not complete. Close other sign-in tabs and retry.".into());
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn start_hermes() -> R<()> {
    let _guard = SETUP.try_lock().map_err(|_| "Setup is busy.")?;
    let a = Agent::Hermes;
    let dir = super::ctx()?.data_dir;
    let mut gateway = GATEWAY.lock().unwrap();
    if let Some(child) = gateway.as_mut() {
        if child.try_wait().map_err(super::e)?.is_none() {
            return Err("Hermes is already running. Test the saved connection.".into());
        }
    }
    if a.port_open() {
        return Err("Gateway port already in use. Test the saved connection.".into());
    }
    if !dir.join("hermes-chat").exists() {
        return Err("Sign in with ChatGPT first, or start your existing gateway yourself.".into());
    }
    let mut cmd = hermes()?;
    cmd.env("HERMES_HOME", chat_profile(&dir)?);
    let key = match vault::secret_get(a.key_name()).map_err(super::e)? {
        Some(k) => k,
        None => {
            let mut bytes = [0u8; 32];
            std::io::Read::read_exact(
                &mut std::fs::File::open("/dev/urandom").map_err(super::e)?,
                &mut bytes,
            )
            .map_err(super::e)?;
            let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            vault::secret_set(a.key_name(), &key).map_err(super::e)?;
            key
        }
    };
    let child = cmd
        .env("API_SERVER_KEY", key)
        .env("API_SERVER_HOST", "127.0.0.1")
        .env("API_SERVER_PORT", "8642")
        .args(["gateway", "run"])
        .spawn()
        .map_err(super::e)?;
    *gateway = Some(child);
    Ok(())
}

/// Stop the gateway this app started. Gateways started elsewhere are left alone.
#[tauri::command]
pub async fn stop_hermes() -> R<bool> {
    Ok(stop_gateway())
}

pub fn stop_gateway() -> bool {
    let Some(mut child) = GATEWAY.lock().unwrap_or_else(|p| p.into_inner()).take() else {
        return false;
    };
    let running = matches!(child.try_wait(), Ok(None));
    if running {
        let _ = child.kill();
    }
    let _ = child.wait();
    running
}

/// KDialog on KDE, Zenity on GNOME and most other desktops.
fn confirm(details: &str) -> R<bool> {
    let mut cmd = if Path::new("/usr/bin/kdialog").is_file() {
        let mut c = desktop(Path::new("/usr/bin/kdialog"))?;
        c.args(["--title", "SwytchDrive", "--yesno", details]);
        c
    } else if Path::new("/usr/bin/zenity").is_file() {
        let mut c = desktop(Path::new("/usr/bin/zenity"))?;
        c.args(["--question", "--title=SwytchDrive", "--text", details]);
        c
    } else {
        return Err("Install KDialog or Zenity, or use the official install guide.".into());
    };
    Ok(cmd.status().map_err(super::e)?.success())
}

#[tauri::command]
pub async fn assistant_install(which: String) -> R<()> {
    let a = Agent::parse(&which).map_err(super::e)?;
    let log = super::ctx()?.data_dir.join("assistant-install.log");
    blocking(move || install(a, &log)).await
}

fn install(a: Agent, log: &Path) -> R<()> {
    use std::io::Write;
    if installed(a) {
        return Err("Already installed.".into());
    }
    let details = match a {
        Agent::Hermes => "Install Hermes stable from hermesagent.com? The installer can download dependencies and edit shell startup files.",
        Agent::OpenClaw => "Install OpenClaw from registry.npmjs.org? npm will run the package installer under your account.",
    };
    if !confirm(details)? {
        return Err("Installation cancelled.".into());
    }
    let out = {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(log)
            .map_err(super::e)?
    };
    let err = out.try_clone().map_err(super::e)?;
    let mut child = desktop(Path::new("/usr/bin/bash"))?
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(err)
        .args([
            "--noprofile",
            "--norc",
            "-c",
            include_str!("assistant_install.sh"),
            "swytchdrive-install",
            name(a),
        ])
        .spawn()
        .map_err(super::e)?;
    let sent = writeln!(child.stdin.take().unwrap(), "{}", name(a));
    if !child.wait().map_err(super::e)?.success() || sent.is_err() || !installed(a) {
        return Err(format!("Installation incomplete. See {}", log.display()));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn discovery_only_checks_selected_executable() {
        let root = std::env::temp_dir().join(format!("sd-cli-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dirs = || std::iter::once(root.clone());
        std::fs::write(root.join("hermes"), b"plain file").unwrap();
        assert!(!found(Agent::Hermes, dirs()));
        std::os::unix::fs::symlink("/bin/false", root.join("openclaw")).unwrap();
        assert!(found(Agent::OpenClaw, dirs()));
        assert!(!found(Agent::Hermes, dirs()));
        assert!(Agent::parse("other").is_err());
        let profile = chat_profile(&root).unwrap();
        assert_eq!(chat_profile(&root).unwrap(), profile);
        let config = profile.join("config.yaml");
        let text = std::fs::read_to_string(&config).unwrap();
        std::fs::write(&config, text.replace("gpt-6.1-sol", "gpt-6-luna")).unwrap();
        assert!(chat_profile(&root).is_ok());
        std::fs::write(&config, format!("{text}platform_toolsets:\n  api_server: [terminal]\n")).unwrap();
        assert!(chat_profile(&root).is_err());
        std::fs::write(&config, "changed").unwrap();
        assert!(chat_profile(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
