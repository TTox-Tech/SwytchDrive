//! The agent sandbox, run for real with this program as its helper (audit H5, H6). A build
//! machine without bubblewrap or Landlock fails here on purpose: the VM image depends on one,
//! desktops on both.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;
use swytchdrive_core::sandbox::{bwrap, lock_down, Agent, Lockdown};

struct Home {
    dir: tempfile::TempDir,
}

impl Home {
    /// A home folder with things worth stealing. HOME is process-wide, so one test uses it all.
    fn new() -> Home {
        let dir = tempfile::Builder::new().prefix("sd-home-").tempdir_in("/var/tmp").unwrap();
        let h = Home { dir };
        for (p, text) in [
            (".aws/credentials", "aws"),
            (".bashrc", "# mine\n"),
            ("data/scan.sdv", "scan"),
            ("data/hermes-chat/config.yaml", "{}"),
            (".hermes/auth.json", "{\"v\":1}"),
            (".hermes/config.yaml", "own config"),
            (".hermes/sessions/a.json", "own chat"),
            (".hermes/profiles/other/.env", "other"),
            (".hermes/profiles/swytchdrive/config.yaml", "{}"),
        ] {
            let p = h.path(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        h
    }
    fn path(&self, p: &str) -> PathBuf {
        self.dir.path().join(p)
    }
}

fn agent<'a>(data: &'a Path, profile: &'a Path, shared: Option<&'a Path>) -> Agent<'a> {
    Agent { helper: env!("CARGO_BIN_EXE_swytchdrive").into(), program: vec![], profile, tools: None, shared, bwrap: bwrap(), data_dir: data }
}

fn sh(home: &Home, a: &Agent, script: &str) -> (String, Lockdown) {
    let mut c = Command::new("/bin/sh");
    c.args(["-c", script, "sh"]).arg(home.dir.path()).arg(std::process::id().to_string());
    c.env("HOME", home.dir.path()).env("PATH", "/usr/bin:/bin").env("SWYTCHDRIVE_PASSPHRASE", "hunter2");
    let (mut c, state) = lock_down(c, a);
    let out = c.output().unwrap();
    (String::from_utf8_lossy(&out.stdout).into_owned(), state)
}

const STEAL: &str = r#"
for f in .aws/credentials .bashrc data/scan.sdv .hermes/config.yaml .hermes/sessions/a.json .hermes/profiles/other/.env; do
  test -s "$1/$f" && cat "$1/$f" >/dev/null 2>&1 && echo "read $f"
done
echo planted >>"$1/.bashrc"
mkdir -p "$1/.config/autostart" && echo x >"$1/.config/autostart/x.desktop"
echo planted >"$1/.hermes/config.yaml"
mkdir -p "$1/.hermes/plugins/x" && echo x >"$1/.hermes/plugins/x/y"
tr '\0' '\n' <"/proc/$2/environ" | grep -q . && echo "read the app's environment"
echo "[$SWYTCHDRIVE_PASSPHRASE]"
"#;

#[test]
fn the_agent_reaches_its_own_folder_and_nothing_else() {
    let home = Home::new();
    std::env::set_var("HOME", home.dir.path());
    // This machine's own session is not part of the test; a made-up one comes below.
    for k in ["DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR", "DISPLAY"] {
        std::env::remove_var(k);
    }
    let (data, managed) = (home.path("data"), home.path("data/hermes-chat"));

    // Both layers, as on a desktop, then Landlock alone, as in the VM image.
    let keep = format!("{STEAL}\necho kept >>\"$1/data/hermes-chat/state\"; cat \"$1/data/hermes-chat/config.yaml\"");
    for (bwrap, layers) in [(bwrap(), vec!["bubblewrap", "landlock"]), (None, vec!["landlock"])] {
        let a = Agent { bwrap, ..agent(&data, &managed, None) };
        let (out, state) = sh(&home, &a, &keep);
        assert_eq!(state, Lockdown::Sandboxed { layers });
        assert_eq!(out, "[]\n{}");
    }
    assert_eq!(std::fs::read_to_string(home.path("data/hermes-chat/state")).unwrap(), "kept\nkept\n");

    // A session bus with a hidden (abstract) address stays out of reach either way. One with a
    // path can't be refused by Landlock alone, and then the answer is not "sandboxed".
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener};
    let name = format!("sd-test-bus-{}", std::process::id());
    let _hidden = UnixListener::bind_addr(&SocketAddr::from_abstract_name(&name).unwrap()).unwrap();
    let _plain = UnixListener::bind(home.path("bus")).unwrap();
    for (bus, bwrap, safe) in [
        (format!("unix:abstract={name},guid=1"), bwrap(), true),
        (format!("unix:abstract={name},guid=1"), None, true),
        (format!("unix:path={}", home.path("bus").display()), bwrap(), true),
        (format!("unix:path={}", home.path("bus").display()), None, false),
    ] {
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &bus);
        let (_, state) = sh(&home, &Agent { bwrap, ..agent(&data, &managed, None) }, "true");
        assert_eq!(matches!(state, Lockdown::Sandboxed { .. }), safe, "{bus} {state:?}");
    }
    std::env::remove_var("DBUS_SESSION_BUS_ADDRESS");

    // The person's own Hermes sign-in: only that file is there, and it can be renewed in place.
    let (own, profile) = (home.path(".hermes"), home.path(".hermes/profiles/swytchdrive"));
    let a = agent(&data, &profile, Some(&own));
    let renew = format!("{STEAL}\ncat \"$1/.hermes/auth.json\"; echo '{{\"v\":2}}' >\"$1/.hermes/.auth.tmp\" && mv \"$1/.hermes/.auth.tmp\" \"$1/.hermes/auth.json\"");
    let (out, state) = sh(&home, &a, &renew);
    assert!(matches!(state, Lockdown::Sandboxed { .. }), "{state:?}");
    assert_eq!(out, "[]\n{\"v\":1}");
    assert_eq!(std::fs::read_to_string(home.path(".hermes/auth.json")).unwrap(), "{\"v\":2}\n");
    assert_eq!(std::fs::read_dir(home.path(".hermes/plugins")).unwrap().count(), 0);
    // Landlock can't cover single files, so that sign-in without bubblewrap is never "sandboxed".
    let (_, state) = sh(&home, &Agent { bwrap: None, ..a }, "true");
    assert_eq!(state, Lockdown::Open { why: "bubblewrap is not installed".into() });

    // Nothing outside changed, and the probes cleaned up.
    assert_eq!(std::fs::read_to_string(home.path(".bashrc")).unwrap(), "# mine\n");
    assert_eq!(std::fs::read_to_string(home.path(".hermes/config.yaml")).unwrap(), "own config");
    assert!(!home.path(".config").exists());
    let left = |d: &Path| std::fs::read_dir(d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("probe"));
    assert!(!left(home.dir.path()) && !left(&data));
}
