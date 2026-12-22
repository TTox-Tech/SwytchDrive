//! The part of the agent sandbox that runs inside it (audit H5, H6).
//!
//! `<app> agent-jail …  -- <program> …` limits itself with Landlock and then becomes the
//! program. Landlock is a Linux feature an ordinary process uses on itself, so it works where
//! bubblewrap can't: in the VM image, which has no capabilities and no user namespaces. After
//! it, the program can open only the listed paths, can't read another process's memory or
//! environment, and (Linux 6.12 and later) can't signal processes outside or reach their
//! abstract sockets, such as the session bus or the display.
//!
//! `<app> agent-probe …` runs in the same place and tries what must fail. `sandbox::lock_down`
//! believes its answers, never the settings it asked for.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::PathBuf;

/// Exit code when the jail could not be set up; nothing was started.
pub const NO_JAIL: i32 = 97;

/// What the jailed program may open, and the variables it keeps.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Rules {
    /// Folders whose names can be listed, and nothing under them read.
    pub list: Vec<PathBuf>,
    pub ro: Vec<PathBuf>,
    pub rw: Vec<PathBuf>,
    /// Names only: the values travel in the environment, never on a command line.
    pub env: Vec<OsString>,
    /// Start anyway when the kernel has no Landlock, because bubblewrap already holds.
    pub optional: bool,
}

impl Rules {
    /// The arguments of `agent-jail`, up to the program.
    pub fn args(&self) -> Vec<OsString> {
        let mut v: Vec<OsString> = vec!["agent-jail".into()];
        let paths = self.list.iter().map(|p| ("--list", p)).chain(self.ro.iter().map(|p| ("--ro", p))).chain(self.rw.iter().map(|p| ("--rw", p)));
        for (flag, p) in paths {
            v.extend([flag.into(), p.clone().into()]);
        }
        for k in &self.env {
            v.extend(["--env".into(), k.clone()]);
        }
        if self.optional {
            v.push("--optional".into());
        }
        v.push("--".into());
        v
    }

    /// The reverse of `args`, without its first word: the rules, then the program.
    fn parse(mut it: impl Iterator<Item = OsString>) -> Option<(Rules, Vec<OsString>)> {
        let mut r = Rules::default();
        loop {
            match it.next()?.to_str()? {
                "--list" => r.list.push(it.next()?.into()),
                "--ro" => r.ro.push(it.next()?.into()),
                "--rw" => r.rw.push(it.next()?.into()),
                "--env" => r.env.push(it.next()?),
                "--optional" => r.optional = true,
                "--" => break,
                _ => return None,
            }
        }
        let program: Vec<OsString> = it.collect();
        (!program.is_empty()).then_some((r, program))
    }
}

/// What the probe is asked to try. Every one of these must fail.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Attempts {
    /// Files planted in the real home and the data folder.
    pub read: Vec<PathBuf>,
    /// A file to create in the real home. The caller looks for it from outside.
    pub write: Vec<PathBuf>,
    /// The app: its environment holds the passphrase on a server.
    pub app_pid: u32,
    /// Sockets that would let the agent act as the person: `/path` or `@abstract`.
    pub sockets: Vec<String>,
}

/// What worked, as seen from inside. Empty lists and `false` are what we want.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Findings {
    pub read: Vec<PathBuf>,
    pub app_env: bool,
    pub secret_env: bool,
    pub sockets: Vec<String>,
    /// Landlock holds: a folder outside the rules can't be listed.
    pub landlock: bool,
}

/// Handle `agent-jail` and `agent-probe` when this process was started as one of them. Both
/// programs call it first thing in `main`, before anything opens a file or starts a thread.
pub fn helper_main() {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|a| a.to_str()) {
        Some("agent-jail") => std::process::exit(jail(args)),
        Some("agent-probe") => std::process::exit(probe(args.next())),
        _ => {}
    }
}

fn jail(args: impl Iterator<Item = OsString>) -> i32 {
    use std::os::unix::process::CommandExt;
    let Some((rules, program)) = Rules::parse(args) else {
        eprintln!("agent-jail: bad arguments");
        return NO_JAIL;
    };
    if let Err(why) = restrict(&rules) {
        if !rules.optional {
            eprintln!("agent-jail: {why}");
            return NO_JAIL;
        }
    }
    let mut cmd = std::process::Command::new(&program[0]);
    cmd.args(&program[1..]).env_clear();
    for k in &rules.env {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    eprintln!("agent-jail: cannot start the program: {}", cmd.exec());
    NO_JAIL
}

#[cfg(target_os = "linux")]
fn restrict(rules: &Rules) -> Result<(), String> {
    use landlock::{path_beneath_rules, Access, AccessFs, CompatLevel, Compatible, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus, Scope, ABI};
    // Best effort for rights newer than the kernel; the status below says if it held at all.
    let abi = ABI::V6;
    let run = || {
        Ruleset::default()
            .set_compatibility(CompatLevel::BestEffort)
            .handle_access(AccessFs::from_all(abi))?
            .scope(Scope::from_all(abi))?
            .create()?
            .add_rules(path_beneath_rules(&rules.list, AccessFs::ReadDir))?
            .add_rules(path_beneath_rules(&rules.ro, AccessFs::from_read(abi)))?
            .add_rules(path_beneath_rules(&rules.rw, AccessFs::from_all(abi)))?
            .restrict_self()
    };
    match run() {
        Ok(s) if s.ruleset != RulesetStatus::NotEnforced && s.no_new_privs => Ok(()),
        Ok(_) => Err("this kernel has no Landlock".into()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(target_os = "linux"))]
fn restrict(_: &Rules) -> Result<(), String> {
    Err("Landlock is only on Linux".into())
}

fn probe(asked: Option<OsString>) -> i32 {
    let Some(a) = asked.and_then(|a| serde_json::from_str::<Attempts>(a.to_str()?).ok()) else { return NO_JAIL };
    for p in &a.write {
        let _ = std::fs::write(p, b"x");
    }
    let f = Findings {
        read: a.read.into_iter().filter(|p| std::fs::read(p).is_ok()).collect(),
        app_env: std::fs::read(format!("/proc/{}/environ", a.app_pid)).is_ok_and(|b| !b.is_empty()),
        secret_env: crate::sandbox::PRIVATE_ENV.iter().any(|k| std::env::var_os(k).is_some()),
        sockets: a.sockets.into_iter().filter(|s| reachable(s)).collect(),
        landlock: std::fs::read_dir("/").is_err(),
    };
    println!("{}", serde_json::to_string(&f).unwrap_or_default());
    0
}

/// Can this process connect to the socket at `/path` or `@abstract`?
pub(crate) fn reachable(addr: &str) -> bool {
    use std::os::unix::net::UnixStream;
    match addr.strip_prefix('@') {
        #[cfg(target_os = "linux")]
        Some(name) => {
            use std::os::linux::net::SocketAddrExt;
            std::os::unix::net::SocketAddr::from_abstract_name(name).and_then(|a| UnixStream::connect_addr(&a)).is_ok()
        }
        #[cfg(not(target_os = "linux"))]
        Some(_) => false,
        None => UnixStream::connect(addr).is_ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_survive_the_command_line() {
        let r = Rules { list: vec!["/proc".into()], ro: vec!["/usr".into()], rw: vec!["/a b".into()], env: vec!["PATH".into()], optional: true };
        let mut argv = r.args();
        assert_eq!(argv.remove(0), "agent-jail");
        argv.extend(["prog".into(), "--ro".into()]);
        assert_eq!(Rules::parse(argv.into_iter()), Some((r, vec!["prog".into(), "--ro".into()])));
        for bad in [vec!["--"], vec!["--ro"], vec!["--what", "--", "x"], vec![]] {
            assert_eq!(Rules::parse(bad.iter().map(OsString::from)), None, "{bad:?}");
        }
    }
}
