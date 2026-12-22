//! Keep the agent away from what it must never touch (gap SE-3).
//!
//! The agent's gateway used to start SwytchDrive's tool server as its own child, so it had to
//! run with the data folder, the passphrase and the keychain session in reach. Now:
//!
//! * The app serves the tools itself on a Unix socket in a private folder (`ToolSocket`). The
//!   agent's tool command is `<app> mcp --socket <path>`: a bridge that only copies bytes
//!   between its stdio and that socket (`bridge`). It opens no state and needs no secret.
//! * The gateway runs in a closed box (`lock_down`). Under bubblewrap it sees the system's
//!   programs read-only, an empty home and `/tmp`, and only its own profile and the tool socket
//!   for writing. Inside that, Landlock limits it again (`jail`). Where bubblewrap can't start,
//!   as in the VM image, Landlock alone does the same job. Network stays on: the model is
//!   remote.
//! * A probe then runs in the same box and tries to read planted files, write to the real home,
//!   read the app's environment and reach the session bus. The app says "sandboxed" only when
//!   all of that failed.
//!
//! Windows and macOS have neither: there the bridge still keeps the passphrase and data folder
//! out of the agent's environment, and Settings says the agent is not sandboxed.

use anyhow::{bail, Context, Result};
use std::io::{BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Environment variables the agent's processes never get.
pub const PRIVATE_ENV: &[&str] = &["SWYTCHDRIVE_HOME", "SWYTCHDRIVE_PASSPHRASE", "SWYTCHDRIVE_PASSPHRASE_FILE", "SWYTCHDRIVE_SWY", "SWYTCHCODE_TOKEN", "DBUS_SESSION_BUS_ADDRESS"];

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

/// System folders the agent's programs need. Nothing else of the disk exists in the sandbox:
/// other drives, other people's homes and `/var` are not there.
const SYSTEM: &[&str] = &[
    "/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/etc", "/opt", "/nix/store",
    // Where resolv.conf and the CA bundle really live on some systems.
    "/run/systemd/resolve", "/run/resolvconf", "/run/NetworkManager", "/var/lib/ca-certificates",
];
/// What a program may use when bubblewrap can't give it its own `/dev` and `/proc`. Other
/// processes can be listed (Hermes checks for a second copy of itself) but not read.
const DEVICES: &[&str] = &["/dev/null", "/dev/zero", "/dev/full", "/dev/random", "/dev/urandom"];
const PROC_FILES: &[&str] = &["/proc/self", "/proc/stat", "/proc/meminfo", "/proc/cpuinfo", "/proc/uptime", "/proc/loadavg", "/proc/version", "/proc/filesystems"];
/// In the person's own Hermes folder, only these stay as they are. See `Agent::shared`.
const SHARED_KEEP: &[&str] = &["auth.json", "auth.lock", "profiles"];
/// Things Hermes runs or obeys. Covered even when missing, so the agent can't add one.
const SHARED_FILES: &[&str] = &[".env", "config.yaml"];
const SHARED_DIRS: &[&str] = &["plugins", "hooks", "skills", "cron"];

/// The agent's program and the few places it may use.
pub struct Agent<'a> {
    /// The start of a command that ends up in `jail::helper_main`: this app.
    pub helper: PathBuf,
    /// Its program files, read-only (see `program_paths`).
    pub program: Vec<PathBuf>,
    /// Its own profile. The only folder it can change that stays.
    pub profile: &'a Path,
    /// The folder of the tool socket.
    pub tools: Option<&'a Path>,
    /// The person's own Hermes folder, when their sign-in there is used. Hermes must be able to
    /// renew that sign-in in place, so the folder is writable, with everything but the sign-in
    /// covered. Needs bubblewrap.
    pub shared: Option<&'a Path>,
    /// Where bubblewrap is, from `bwrap()`. None leaves Landlock alone.
    pub bwrap: Option<PathBuf>,
    /// SwytchDrive's own state, which must stay out of reach.
    pub data_dir: &'a Path,
}

/// The agent's lock-down, as found from inside the sandbox.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Lockdown {
    /// Everything the probe tried failed. `layers` says what holds it.
    Sandboxed { layers: Vec<&'static str> },
    /// Something is still in reach, or no sandbox starts here.
    Open { why: String },
}

/// The files of a program that lives in a home folder: its launcher, the Python environment the
/// launcher starts and that environment's interpreter. Never the home itself.
pub fn program_paths(launcher: &Path) -> Vec<PathBuf> {
    let real = launcher.canonicalize().unwrap_or_else(|_| launcher.to_path_buf());
    let mut starts = vec![real.clone()];
    // A launcher is a small script: a shebang, or a line that execs the real program.
    if std::fs::metadata(&real).is_ok_and(|m| m.len() <= 64 * 1024) {
        if let Ok(text) = std::fs::read_to_string(&real) {
            let words = text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '!' | '='));
            starts.extend(words.filter(|w| w.starts_with('/')).map(PathBuf::from).filter(|p| p.is_file()));
        }
    }
    let mut v = vec![launcher.to_path_buf(), real];
    for p in starts {
        let Some(venv) = p.ancestors().skip(1).find(|d| d.join("pyvenv.cfg").is_file()) else { continue };
        // Hermes keeps its source beside the environment, in the folder that holds both.
        let named = venv.file_name().is_some_and(|n| n == "venv" || n == ".venv");
        v.push(venv.parent().filter(|_| named).unwrap_or(venv).to_path_buf());
        v.push(venv.to_path_buf());
        // bin/python points at the interpreter's own folder: <root>/bin/python3.
        if let Some(root) = venv.join("bin/python").canonicalize().ok().and_then(|p| p.ancestors().nth(2).map(Path::to_path_buf)) {
            v.push(root);
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    v.retain(|p| p.components().count() > 1 && !home.starts_with(p));
    v.sort();
    v.dedup();
    v
}

/// bubblewrap from the system, never from a folder the person can write.
pub fn bwrap() -> Option<PathBuf> {
    ["/usr/bin/bwrap", "/bin/bwrap", "/usr/local/bin/bwrap"].iter().map(PathBuf::from).find(|p| p.is_file())
}

fn existing(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).filter(|p| p.exists()).collect()
}

impl Agent<'_> {
    fn read_only(&self) -> Vec<PathBuf> {
        let mut v = existing(SYSTEM);
        v.extend(self.program.iter().cloned());
        v.push(self.helper.clone());
        v
    }

    fn writable(&self) -> Vec<PathBuf> {
        let own = [Some(self.profile), self.tools, self.shared];
        own.into_iter().flatten().map(Path::to_path_buf).collect()
    }

    /// `cmd` behind the Landlock helper.
    fn jailed(&self, cmd: &Command, more: Vec<PathBuf>, boxed: bool) -> Command {
        let mut rw = self.writable();
        rw.extend(more);
        let env = cmd.get_envs().filter(|(k, v)| v.is_some() && !PRIVATE_ENV.iter().any(|p| k == p)).map(|(k, _)| k.to_owned()).collect();
        let (mut ro, mut list) = (self.read_only(), vec![]);
        if !boxed {
            ro.extend(existing(PROC_FILES));
            list.push(PathBuf::from("/proc"));
        }
        let rules = crate::jail::Rules { list, ro, rw, env, optional: boxed };
        let mut j = Command::new(&self.helper);
        j.args(rules.args()).arg(cmd.get_program()).args(cmd.get_args());
        // Only what the caller set explicitly; nothing of this process leaks in.
        j.env_clear();
        for (k, v) in cmd.get_envs() {
            if let Some(v) = v.filter(|_| !PRIVATE_ENV.iter().any(|p| k == *p)) {
                j.env(k, v);
            }
        }
        j
    }

    /// Landlock alone. Nothing is hidden by name, so `/tmp` is the agent's own folder.
    fn with_landlock(&self, cmd: &Command) -> Result<Command> {
        let tmp = self.profile.join("tmp");
        std::fs::create_dir_all(&tmp)?;
        let mut j = self.jailed(cmd, existing(DEVICES), false);
        j.env("TMPDIR", &tmp).current_dir("/");
        Ok(j)
    }

    /// bubblewrap, with the Landlock helper inside it.
    fn with_bubblewrap(&self, cmd: &Command, bwrap: &Path) -> Result<Command> {
        let mut w = Command::new(bwrap);
        w.args(["--die-with-parent", "--new-session", "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]);
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute());
        if let Some(h) = &home {
            w.arg("--tmpfs").arg(h);
        }
        let covered = match self.shared {
            Some(dir) => self.cover_shared(&mut w, dir)?,
            None => vec![],
        };
        for p in self.read_only() {
            w.arg("--ro-bind").arg(&p).arg(&p);
        }
        for p in [Some(self.profile), self.tools].into_iter().flatten() {
            w.arg("--bind").arg(p).arg(p);
        }
        // Last, because the binds above may need a mount point inside one of them.
        for d in covered {
            w.arg("--remount-ro").arg(d);
        }
        w.args(["--chdir", "/", "--"]);
        let mut open: Vec<PathBuf> = ["/tmp", "/dev", "/proc"].iter().map(PathBuf::from).collect();
        open.extend(home);
        let j = self.jailed(cmd, open, true);
        w.arg(j.get_program()).args(j.get_args()).env_clear();
        for (k, v) in j.get_envs() {
            if let Some(v) = v {
                w.env(k, v);
            }
        }
        Ok(w)
    }

    /// The person's own Hermes folder with only its sign-in left. Everything else reads as empty
    /// and can't be changed, so nothing the agent does there reaches their own Hermes. Returns
    /// the covered folders, to be made read-only once everything is mounted.
    fn cover_shared(&self, w: &mut Command, dir: &Path) -> Result<Vec<PathBuf>> {
        w.arg("--bind").arg(dir).arg(dir);
        let nothing = self.data_dir.join("agent-empty");
        std::fs::write(&nothing, b"")?;
        let mut dirs: Vec<PathBuf> = SHARED_DIRS.iter().map(|n| dir.join(n)).collect();
        let mut files: Vec<PathBuf> = SHARED_FILES.iter().map(|n| dir.join(n)).collect();
        dirs.push(dir.join("profiles"));
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let (path, kind) = (entry.path(), entry.file_type()?);
            if SHARED_KEEP.iter().any(|k| entry.file_name() == *k) && !kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file() {
                files.push(path);
            } else {
                // A link can be swapped for a file; it can't be covered.
                bail!("{} is a link", path.display());
            }
        }
        dirs.sort();
        dirs.dedup();
        files.sort();
        files.dedup();
        for d in &dirs {
            w.arg("--tmpfs").arg(d);
        }
        for f in files {
            w.arg("--ro-bind").arg(&nothing).arg(f);
        }
        Ok(dirs)
    }
}

/// Put `cmd` in the strongest sandbox that starts here, and say what a probe inside it found.
/// The command keeps only the variables set on it. When no sandbox starts, `cmd` comes back as
/// it was, with the reason.
pub fn lock_down(mut cmd: Command, agent: &Agent) -> (Command, Lockdown) {
    for k in PRIVATE_ENV {
        cmd.env_remove(k);
    }
    let mut why = "bubblewrap is not installed".to_owned();
    if let Some(b) = &agent.bwrap {
        match tried(agent, true, |c| agent.with_bubblewrap(c, b)) {
            Ok(state) => match agent.with_bubblewrap(&cmd, b) {
                Ok(w) => return (w, state),
                Err(e) => why = e.to_string(),
            },
            Err(e) => why = e,
        }
    }
    if agent.shared.is_some() {
        return (cmd, Lockdown::Open { why });
    }
    match tried(agent, false, |c| agent.with_landlock(c)) {
        Ok(state) => match agent.with_landlock(&cmd) {
            Ok(j) => (j, state),
            Err(e) => (cmd, Lockdown::Open { why: e.to_string() }),
        },
        Err(_) => (cmd, Lockdown::Open { why }),
    }
}

/// Sockets that would let a program act as the person: the session bus and the display.
fn person_sockets() -> Vec<String> {
    let mut v = Vec::new();
    let bus = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
    for part in bus.split([';', ',']) {
        if let Some(p) = part.strip_prefix("unix:path=") {
            v.push(p.to_owned());
        } else if let Some(n) = part.strip_prefix("unix:abstract=") {
            v.push(format!("@{n}"));
        }
    }
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
        v.push(Path::new(&run).join("bus").to_string_lossy().into_owned());
    }
    if let Some(n) = std::env::var("DISPLAY").ok().and_then(|d| Some(d.strip_prefix(':')?.split('.').next()?.to_owned())) {
        v.push(format!("@/tmp/.X11-unix/X{n}"));
    }
    v.sort();
    v.dedup();
    // One that nobody listens on proves nothing.
    v.retain(|s| crate::jail::reachable(s));
    v
}

/// Run the probe inside the sandbox `wrap` makes. Err when that sandbox doesn't start.
fn tried(agent: &Agent, boxed: bool, wrap: impl Fn(&Command) -> Result<Command>) -> Result<Lockdown, String> {
    let name = format!(".swytchdrive-probe-{}", crate::job::new_id());
    let mut folders = vec![agent.data_dir.to_path_buf()];
    folders.extend(std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()));
    folders.dedup();
    let planted: Vec<PathBuf> = folders.iter().map(|d| d.join(&name)).collect();
    let written: Vec<PathBuf> = folders.iter().map(|d| d.join(format!("{name}-w"))).collect();
    for p in &planted {
        std::fs::write(p, b"x").map_err(|_| "cannot plant a test file".to_owned())?;
    }
    let ask = crate::jail::Attempts { read: planted.clone(), write: written.clone(), app_pid: std::process::id(), sockets: person_sockets() };
    let mut probe = Command::new(&agent.helper);
    probe.arg("agent-probe").arg(serde_json::to_string(&ask).unwrap_or_default());
    // Set on purpose: the sandbox must take it away.
    probe.env("SWYTCHDRIVE_PASSPHRASE", "probe").env("PATH", "/usr/bin:/bin");
    let out = wrap(&probe).map(|mut c| c.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output());
    let escaped = written.iter().any(|p| p.exists());
    for p in planted.iter().chain(&written) {
        let _ = std::fs::remove_file(p);
    }
    let out = out.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let found: crate::jail::Findings = serde_json::from_slice(&out.stdout).map_err(|_| "bubblewrap cannot start here (user namespaces may be off or restricted)".to_owned())?;
    Ok(judge(&found, escaped, boxed))
}

fn judge(f: &crate::jail::Findings, wrote_home: bool, boxed: bool) -> Lockdown {
    let open = |why: &str| Lockdown::Open { why: why.into() };
    if !f.read.is_empty() || wrote_home {
        return open("it can still reach your files");
    }
    if f.app_env || f.secret_env {
        return open("it can still read SwytchDrive's secrets");
    }
    if !f.sockets.is_empty() {
        return open("it can still reach your desktop session");
    }
    let layers = [(boxed, "bubblewrap"), (f.landlock, "landlock")];
    Lockdown::Sandboxed { layers: layers.into_iter().filter(|l| l.0).map(|l| l.1).collect() }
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
    fn a_probe_that_got_anything_is_never_called_sandboxed() {
        use crate::jail::Findings;
        let clean = Findings { landlock: true, ..Default::default() };
        assert_eq!(judge(&clean, false, true), Lockdown::Sandboxed { layers: vec!["bubblewrap", "landlock"] });
        assert_eq!(judge(&clean, false, false), Lockdown::Sandboxed { layers: vec!["landlock"] });
        let bad = [
            (Findings { read: vec!["/home/x/f".into()], ..Default::default() }, false),
            (Findings::default(), true),
            (Findings { app_env: true, ..Default::default() }, false),
            (Findings { secret_env: true, ..Default::default() }, false),
            (Findings { sockets: vec!["/run/user/1/bus".into()], ..Default::default() }, false),
        ];
        for (f, wrote) in bad {
            assert!(matches!(judge(&f, wrote, true), Lockdown::Open { .. }), "{f:?}");
        }
    }

    /// The layout Hermes' installer makes: a shell launcher, `hermes-agent/venv`, uv's Python.
    #[test]
    fn the_program_files_of_an_installed_agent_are_found() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        let (agent, py) = (root.join(".hermes/hermes-agent"), root.join("uv/python/cpython-3.13"));
        std::fs::create_dir_all(agent.join("venv/bin")).unwrap();
        std::fs::create_dir_all(py.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(agent.join("venv/pyvenv.cfg"), "").unwrap();
        std::fs::write(agent.join("venv/bin/hermes"), "").unwrap();
        std::fs::write(py.join("bin/python3.13"), "").unwrap();
        std::os::unix::fs::symlink(py.join("bin/python3.13"), agent.join("venv/bin/python")).unwrap();
        let launcher = root.join("bin/hermes");
        std::fs::write(&launcher, format!("#!/usr/bin/env bash\nunset PYTHONPATH\nexec \"{}/venv/bin/hermes\" \"$@\"\n", agent.display())).unwrap();
        let found = program_paths(&launcher);
        for p in [&launcher, &agent, &py] {
            assert!(found.contains(p), "{} missing in {found:?}", p.display());
        }
        assert!(!found.contains(&root) && !found.contains(&root.join(".hermes")));
    }
}
