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
        && Path::new("/usr/bin/konsole").is_file()
        && Path::new("/usr/bin/bash").is_file()
        && std::env::var_os("XDG_RUNTIME_DIR").is_some()
}

#[tauri::command]
pub fn assistant_cli(which: String) -> R<(bool, bool)> {
    let a = Agent::parse(&which).map_err(super::e)?;
    Ok((installed(a), can_install()))
}

#[tauri::command]
pub fn assistant_install(which: String) -> R<()> {
    let a = Agent::parse(&which).map_err(super::e)?;
    if !can_install() || installed(a) {
        return Err("Recheck the CLI or use the official install guide.".into());
    }
    let mut term = std::process::Command::new("/usr/bin/konsole");
    term.env_clear();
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
    ] {
        if let Some(v) = std::env::var_os(var) {
            term.env(var, v);
        }
    }
    let mut child = term
        .env("PATH", "/usr/bin:/bin")
        .current_dir("/")
        .args([
            "--separate",
            "--noclose",
            "-e",
            "/usr/bin/bash",
            "--noprofile",
            "--norc",
            "-c",
            include_str!("assistant_install.sh"),
            "swytchdrive-install",
            name(a),
        ])
        .spawn()
        .map_err(|_| "Could not open Konsole.")?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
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
        assert!(assistant_install("other".into()).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
