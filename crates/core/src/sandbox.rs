//! Keep the agent away from what it must never touch (gap SE-3).
//!
//! The agent's gateway used to start SwytchDrive's tool server as its own child, so it had to
//! run with the data folder, the passphrase and the keychain session in reach. Now:
//!
//! * The app serves the tools itself on a Unix socket in a private folder (`ToolSocket`). The
//!   agent's tool command is `<app> mcp --socket <path>`: a bridge that only copies bytes
//!   between its stdio and that socket (`bridge`). It opens no state and needs no secret.
//! * The gateway runs under bubblewrap when it is installed (`wrap`): the data and config
//!   folders, `~/.swytchcode`, the keyring files and the session bus are empty folders inside,
//!   and SwytchDrive's variables are gone from its environment. Network stays on (the model is
//!   remote). `probe` checks that from inside before the app says "sandboxed".
//!
//! Without bubblewrap (Windows, macOS, most containers) the bridge still keeps the passphrase
//! and data folder out of the agent's environment, and Settings says the agent is not sandboxed.

use anyhow::{bail, Context, Result};
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Environment variables the agent's processes never get.
pub const PRIVATE_ENV: &[&str] = &["SWYTCHDRIVE_HOME", "SWYTCHDRIVE_PASSPHRASE", "SWYTCHDRIVE_SWY", "SWYTCHCODE_TOKEN", "DBUS_SESSION_BUS_ADDRESS"];

/// The tool server, listening on a socket only this user can reach.
pub struct ToolSocket {
    pub path: PathBuf,
}

impl ToolSocket {
    /// Bind a socket in a new 0700 folder and serve each connection with `serve` on its own
    /// thread. The listener lives as long as the process.
    pub fn start(serve: fn(BufReader<UnixStream>, UnixStream) -> Result<()>) -> Result<ToolSocket> {
        let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("swytchdrive-tools-{}", crate::job::new_id()));
        std::fs::create_dir(&dir).with_context(|| format!("cannot make {}", dir.display()))?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
        let path = dir.join("tools.sock");
        let listener = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        std::thread::Builder::new().name("agent-tools".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                if !same_user(&stream) {
                    continue;
                }
                let _ = std::thread::Builder::new().name("agent-tools-conn".into()).spawn(move || {
                    let Ok(read) = stream.try_clone() else { return };
                    crate::lease::as_agent();
                    if let Err(e) = serve(BufReader::new(read), stream) {
                        eprintln!("agent tools: {e:#}");
                    }
                });
            }
        })?;
        Ok(ToolSocket { path })
    }

    /// The folder holding the socket; the sandbox binds only this.
    pub fn dir(&self) -> &Path {
        self.path.parent().expect("socket has a folder")
    }
}

/// Only processes of this user may use the tools. The folder is 0700 already; this also
/// refuses a socket handed to another user.
fn same_user(stream: &UnixStream) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        #[repr(C)]
        struct Ucred {
            pid: i32,
            uid: u32,
            gid: u32,
        }
        extern "C" {
            fn getsockopt(fd: i32, level: i32, name: i32, val: *mut Ucred, len: *mut u32) -> i32;
            fn getuid() -> u32;
        }
        const SOL_SOCKET: i32 = 1;
        const SO_PEERCRED: i32 = 17;
        let mut cred = Ucred { pid: 0, uid: u32::MAX, gid: 0 };
        let mut len = std::mem::size_of::<Ucred>() as u32;
        // SAFETY: a valid socket fd and a correctly sized out-buffer for SO_PEERCRED.
        let ok = unsafe { getsockopt(stream.as_raw_fd(), SOL_SOCKET, SO_PEERCRED, &mut cred, &mut len) } == 0;
        // SAFETY: getuid has no preconditions.
        ok && cred.uid == unsafe { getuid() }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = stream;
        true
    }
}

/// `mcp --socket <path>`: copy stdin to the socket and the socket to stdout until either ends.
pub fn bridge(socket: &Path) -> Result<()> {
    let stream = UnixStream::connect(socket).with_context(|| "SwytchDrive's tools are not running. Start the agent from SwytchDrive.")?;
    let mut to_server = stream.try_clone()?;
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut to_server);
        let _ = to_server.shutdown(std::net::Shutdown::Write);
    });
    let mut from_server = stream;
    let mut out = std::io::stdout().lock();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = from_server.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n])?;
        out.flush()?;
    }
}

/// Folders the agent must not see: this device's SwytchDrive state and config, Swytchcode's
/// sign-in, the keyring files and the session bus (the Secret Service keychain).
pub fn private_paths(data_dir: &Path) -> Vec<PathBuf> {
    let mut v = vec![data_dir.to_path_buf()];
    if let Some(d) = directories::ProjectDirs::from("tech", "TTox", "SwytchDrive") {
        v.push(d.config_dir().to_path_buf());
        v.push(d.data_dir().to_path_buf());
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for p in [".swytchcode", ".local/share/keyrings", ".local/share/kwalletd", ".gnupg", ".ssh", ".config/swytchdrive", ".local/share/swytchdrive"] {
            v.push(home.join(p));
        }
    }
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
        v.push(PathBuf::from(run));
    }
    v.sort();
    v.dedup();
    // Only folders that exist can be covered; a nested one is already inside its parent.
    let existing: Vec<PathBuf> = v.into_iter().filter(|p| p.is_dir()).collect();
    existing.iter().filter(|p| !existing.iter().any(|q| q != *p && p.starts_with(q))).cloned().collect()
}

fn bwrap() -> Option<PathBuf> {
    ["/usr/bin/bwrap", "/bin/bwrap", "/usr/local/bin/bwrap"].iter().map(PathBuf::from).find(|p| p.is_file())
}

/// `cmd` under bubblewrap with `hide` covered and `keep` (the agent's own home, the tool
/// socket's folder) bound back in. None when bubblewrap is not installed. The sandboxed
/// process gets only the variables set on `cmd`, minus `PRIVATE_ENV`; stdio is the caller's.
pub fn wrap(cmd: &Command, hide: &[PathBuf], keep: &[&Path]) -> Option<Command> {
    let mut w = Command::new(bwrap()?);
    w.args(["--bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--die-with-parent", "--new-session", "--unshare-pid"]);
    for p in hide {
        w.arg("--tmpfs").arg(p);
    }
    for p in keep {
        w.arg("--bind").arg(p).arg(p);
    }
    w.arg("--").arg(cmd.get_program()).args(cmd.get_args());
    // Only what the caller set explicitly; nothing of this process leaks in.
    w.env_clear();
    for (k, v) in cmd.get_envs() {
        match v {
            Some(v) => w.env(k, v),
            None => w.env_remove(k),
        };
    }
    if let Some(d) = cmd.get_current_dir() {
        w.current_dir(d);
    }
    for k in PRIVATE_ENV {
        w.env_remove(k);
    }
    Some(w)
}

/// The agent's lock-down, as checked from inside the sandbox.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Lockdown {
    /// bubblewrap runs and the data folder is empty inside it.
    Sandboxed,
    /// Running without a sandbox, and why.
    Open { why: String },
}

/// Run a shell in the same sandbox and check that a marker file in the data folder is gone.
pub fn probe(data_dir: &Path, keep: &[&Path]) -> Lockdown {
    let open = |why: &str| Lockdown::Open { why: why.into() };
    if bwrap().is_none() {
        return open("bubblewrap is not installed");
    }
    let marker = data_dir.join(".agent-sandbox-probe");
    if std::fs::write(&marker, b"x").is_err() {
        return open("cannot write the data folder");
    }
    let mut sh = Command::new("/bin/sh");
    // "inside" proves bubblewrap started the shell; only then does a failed test mean a leak.
    sh.args(["-c", "echo inside; test ! -e \"$1\" && test -z \"$SWYTCHDRIVE_PASSPHRASE\"", "probe"]).arg(&marker);
    // Set on purpose: the sandbox must take it away.
    sh.env("SWYTCHDRIVE_PASSPHRASE", "probe");
    let out = wrap(&sh, &private_paths(data_dir), keep).map(|mut c| c.stderr(std::process::Stdio::null()).output());
    let _ = std::fs::remove_file(&marker);
    match out {
        Some(Ok(o)) if o.stdout != b"inside\n" => open("bubblewrap cannot start here (user namespaces may be off or restricted)"),
        Some(Ok(o)) if o.status.success() => Lockdown::Sandboxed,
        Some(Ok(_)) => open("the sandbox still shows SwytchDrive's data"),
        _ => open("bubblewrap cannot start here (user namespaces may be off or restricted)"),
    }
}

/// Refuse a socket path that isn't one of ours, so `mcp --socket` can't be pointed elsewhere.
pub fn check_socket(path: &Path) -> Result<()> {
    let ok = path.file_name().is_some_and(|n| n == "tools.sock")
        && path.parent().and_then(Path::file_name).and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("swytchdrive-tools-"));
    if !ok {
        bail!("not a SwytchDrive tool socket");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo(mut input: BufReader<UnixStream>, mut output: UnixStream) -> Result<()> {
        use std::io::BufRead;
        let mut line = String::new();
        while input.read_line(&mut line)? > 0 {
            output.write_all(format!("got {line}").as_bytes())?;
            line.clear();
        }
        Ok(())
    }

    #[test]
    fn the_tool_socket_is_private_and_serves_each_connection() {
        let s = ToolSocket::start(echo).unwrap();
        assert_eq!(std::fs::metadata(s.dir()).unwrap().permissions().mode() & 0o777, 0o700);
        check_socket(&s.path).unwrap();
        assert!(check_socket(Path::new("/tmp/other/tools.sock")).is_err());
        for _ in 0..2 {
            let mut c = UnixStream::connect(&s.path).unwrap();
            c.write_all(b"ping\n").unwrap();
            c.shutdown(std::net::Shutdown::Write).unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            assert_eq!(out, "got ping\n");
        }
    }

    fn tools(input: BufReader<UnixStream>, output: UnixStream) -> Result<()> {
        crate::mcp::serve(input, output)
    }

    /// The real tool server answers through the socket, so the bridge needs no state.
    #[test]
    fn the_tool_server_answers_over_the_socket() {
        let s = ToolSocket::start(tools).unwrap();
        let mut c = UnixStream::connect(&s.path).unwrap();
        c.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n").unwrap();
        c.shutdown(std::net::Shutdown::Write).unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        assert!(out.contains("\"list_folder\""), "{out}");
    }

    #[test]
    fn private_paths_cover_state_and_skip_nested_or_missing_ones() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        std::fs::create_dir_all(data.join("inner")).unwrap();
        let p = private_paths(&data);
        assert!(p.contains(&data));
        assert!(!p.iter().any(|x| x.starts_with(&data) && x != &data));
        assert!(p.iter().all(|x| x.is_dir()));
    }

    /// Where bubblewrap works (it does on the build machine and CI runners), the data folder
    /// and the passphrase are gone inside, and a kept folder is still there.
    #[test]
    fn the_sandbox_hides_the_data_folder_and_secrets() {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        let keep = data.join("hermes-chat");
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(data.join("scan.sdv"), b"secret").unwrap();
        std::fs::write(keep.join("config.yaml"), b"ok").unwrap();
        match probe(&data, &[&keep]) {
            Lockdown::Open { why } => {
                eprintln!("bubblewrap unavailable here: {why}");
                assert!(why.contains("bubblewrap"), "{why}");
            }
            Lockdown::Sandboxed => {
                let mut sh = Command::new("/bin/sh");
                sh.args(["-c", "cat \"$1/config.yaml\"; test -e \"$2\" && echo LEAK; echo \"[$SWYTCHDRIVE_PASSPHRASE]\"", "x"]).arg(&keep).arg(data.join("scan.sdv"));
                sh.env("SWYTCHDRIVE_PASSPHRASE", "hunter2");
                let out = wrap(&sh, &private_paths(&data), &[&keep]).unwrap().output().unwrap();
                assert_eq!(String::from_utf8_lossy(&out.stdout), "ok[]\n");
            }
        }
    }
}
