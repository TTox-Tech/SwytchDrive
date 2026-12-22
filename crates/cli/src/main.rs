//! swytchdrive: the command-line face of SwytchDrive (Linux and Windows).

use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use swytchdrive_core::{
    agent, approve, drive::{AccountInfo, Item, Role}, human_bytes, job::{Job, Status}, objects_gate, plan::{Action, Mode, Plan}, summary, vault, Ctx,
};

#[derive(Parser)]
#[command(name = "swytchdrive", version, about = "SwytchDrive by TTox.Tech: move your Google Drive to another account, every step governed by Swytchcode")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum Side {
    Source,
    Dest,
}
impl From<Side> for Role {
    fn from(s: Side) -> Role {
        match s {
            Side::Source => Role::Source,
            Side::Dest => Role::Dest,
        }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// One-time setup: private Swytchcode project + SwytchDrive policy pack.
    Setup {
        /// The installed pack differs from this version's (older or edited): back it up under
        /// integrations/backups/ and install this version's pack.
        #[arg(long)]
        replace_pack: bool,
    },
    /// Sign in to Swytchcode in your browser (instead of an API key).
    Login,
    /// Check that the agent's sandbox works on this machine: starts one and tries to get out.
    #[cfg(unix)]
    Sandbox,
    /// Save a Swytchcode token in the OS keychain (read from stdin).
    Token {
        /// Remove the saved key instead, so the browser sign-in (`swytchdrive login`) is used.
        #[arg(long)]
        clear: bool,
    },
    /// Connect a Google account: opens your browser, then checks it's the email you typed.
    Connect { side: Side, #[arg(long)] email: String },
    /// Show both accounts and their storage.
    Status,
    /// Check the installed pack, closed write lists and both Drive identities.
    /// --folder reads source metadata and summarizes one uniquely named subtree.
    Preflight { #[arg(long)] folder: Option<String> },
    /// Read-only scan of everything in the source Drive. A scan from the last 30 minutes is
    /// reused (each listing page is a billed Swytchcode call) unless you pass --fresh.
    Scan {
        #[arg(long)]
        fresh: bool,
        /// Also list the shared drives the source account is a member of: `on` or `off`. Kept for
        /// later scans; changing it lists the account again.
        #[arg(long, value_parser = ["on", "off"])]
        shared_drives: Option<String>,
    },
    /// Show the top level of the scan (ids to use with `plan --select`).
    Ls { #[arg(long)] folder: Option<String> },
    /// Build the move plan and check it fits in the destination. Nothing changes yet.
    Plan {
        /// Ids of files/folders to move. Default: everything.
        #[arg(long = "select")]
        select: Vec<String>,
        #[arg(long, value_enum, default_value = "copy")]
        mode: ModeArg,
        /// Leave out files other people own. They are copied otherwise.
        #[arg(long)]
        owned_only: bool,
        /// A different method for one folder and what's inside it: --method <id>=copy|transfer
        #[arg(long = "method", value_parser = parse_method)]
        per: Vec<(String, ModeArg)>,
        /// Let a local agent pick items from a plain-English instruction.
        #[arg(long)]
        agent: Option<String>,
        #[arg(long, requires = "agent")]
        ask: Option<String>,
        #[arg(long, requires = "agent")]
        agent_url: Option<String>,
        /// Build the plan from the saved migration spec (`swytchdrive spec`) and bind it to the
        /// spec's hash. Takes no other plan flags.
        #[arg(long, conflicts_with_all = ["select", "mode", "per", "agent", "owned_only"])]
        spec: bool,
    },
    /// Run (or resume) the move. Ctrl-C stops safely after the current file.
    Move {
        /// At Google's 750 GB a day copy limit, wait for the window to reopen and go on
        /// instead of stopping. Ctrl-C still stops.
        #[arg(long)]
        wait: bool,
        /// Copy and check only this many files of different types and sizes first. The full
        /// move goes on from there.
        #[arg(long, value_name = "FILES", value_parser = clap::value_parser!(u8).range(1..=100))]
        first: Option<u8>,
    },
    /// Check the destination against the plan.
    Verify,
    /// Copy again the files whose copy did not match in Verify. The copies made before stay.
    CopyAgain,
    /// Take back the read access the move gave the destination, now, even if it is not finished.
    RemoveAccess,
    /// List the saved account pairs and where each move stands. They run one after another: sign in
    /// to a pair with `connect`, then scan, plan, move and verify.
    Pairs {
        /// Add pairs from a CSV file first: old address, new address and, if you like, a name.
        #[arg(long)]
        add: Option<String>,
    },
    /// List who can open the files of the saved plan today. Put the ones who should get the same
    /// access to the copies under `share.people` in the spec.
    People,
    /// Give people the planned access to the copies that the move did not get to.
    ShareAgain,
    /// Review the ownership requests waiting for B and accept them as B.
    Approve,
    /// Show the audit log: one line per call with its rule decision and result.
    Log {
        /// How many of the latest calls to show.
        #[arg(long, default_value_t = 50)]
        last: usize,
        /// Write every call to this file as redacted CSV instead.
        #[arg(long)]
        csv: Option<String>,
        /// Write every call to this file as redacted JSON Lines instead.
        #[arg(long, conflicts_with = "csv")]
        jsonl: Option<String>,
        /// Check the log's hash chain instead: fails if a line was removed, moved or edited.
        #[arg(long, conflicts_with_all = ["csv", "jsonl"])]
        verify: bool,
    },
    /// Write a one-page move report signed with ML-DSA-65 and Ed25519 (counts, plan fingerprint,
    /// audit chain head; no file names). --full writes the whole plan instead (it has names), and
    /// --seal-to encrypts that for one recipient. --verify checks a signed report.
    Report {
        #[arg(long, required_unless_present_any = ["verify", "signer"])]
        out: Option<String>,
        #[arg(long, requires = "out")]
        full: bool,
        #[arg(long, requires = "full")]
        seal_to: Option<String>,
        /// Check this signed report instead of writing one.
        #[arg(long, conflicts_with_all = ["out", "full"])]
        verify: Option<String>,
        /// With --verify: the signer line it must come from. Alone: print this device's signer line.
        #[arg(long)]
        signer: Option<Option<String>>,
    },
    /// Make a post-quantum key pair for receiving sealed reports.
    Keygen,
    /// Decrypt a sealed report with the key from `keygen`.
    Unseal { file: String },
    /// Serve SwytchDrive's fixed assistant tools over MCP on stdin/stdout (Agentic mode).
    /// No start, delete or cleanup tool: a person approves every move.
    Mcp,
    /// Background scan and verify jobs the agent started, newest first.
    Jobs {
        /// Stop a running job by its id.
        #[arg(long)]
        cancel: Option<String>,
    },
    /// Show or change the agent and mode the app uses (no flags: show them).
    Settings {
        /// none, hermes or openclaw.
        #[arg(long)]
        agent: Option<String>,
        /// agentic (chat) or manual (screens only).
        #[arg(long)]
        mode: Option<String>,
        /// on: the agent sees refs, kinds and sizes, never file or folder names.
        #[arg(long, value_parser = ["on", "off"])]
        private_names: Option<String>,
    },
    /// The migration spec: what moves, where, conflicts, checks and schedule (no flags: show the
    /// saved one). Schema: docs/schema/migration-spec.v1.json
    Spec {
        /// Check a spec file (or - for stdin) and save it.
        #[arg(long, value_name = "FILE")]
        set: Option<String>,
        /// Only check a spec file (or -); nothing is saved.
        #[arg(long, value_name = "FILE")]
        check: Option<String>,
    },
    /// Error codes and their fixes (docs/ERRORS.md). With a code, only that one.
    Errors { code: Option<String> },
    /// What state SwytchDrive is in, from local files only, as JSON.
    Ready,
    /// A support bundle with no personal data: versions, platform, readiness, jobs, audit state.
    Diagnostics {
        #[arg(long)]
        out: Option<String>,
    },
    /// The last lines of the local app log (redacted: no emails, keys, ids or home folder).
    Logs {
        /// How many lines.
        #[arg(short = 'n', long, default_value_t = 50)]
        lines: usize,
        /// Print the log folder instead.
        #[arg(long)]
        path: bool,
        /// Lines of every Swytchcode account used here, not only this one's.
        #[arg(long)]
        all: bool,
    },
    /// Save an agent API key (Hermes or OpenClaw) in the keychain (read from stdin).
    AgentKey { agent: String },
    /// Check that the Swytchcode methods SwytchDrive needs are installed.
    Methods {
        /// Include the Gmail bundle after enabling Gmail.
        #[arg(long)]
        mail: bool,
    },
    /// Log out of a Google account (or both) and forget it.
    Disconnect { side: Option<Side> },
    /// Start fresh: disconnect both Google accounts (Drive and Gmail) on this device.
    /// Files in Google and local records stay as they are.
    Reset {
        /// Also sign out of Swytchcode and forget the saved key.
        #[arg(long)]
        sign_out: bool,
    },
    /// Ask on your phone before every move: `approvals telegram` (bot token from stdin) or `approvals off`.
    Approvals { how: ApprovalArg },
    /// The data key that encrypts this device's state: show its id, or `keys rotate` to make a
    /// new one and rewrite state with it (the audit log keeps opening with the retired key).
    Keys {
        #[arg(value_parser = ["rotate"])]
        action: Option<String>,
    },
    /// Move Gmail: connect, plan, move, verify, status.
    #[command(subcommand)]
    Mail(MailCmd),
    /// Optional: move verified originals in A to Trash, one reviewed group at a time. Off by default.
    #[command(subcommand)]
    Cleanup(CleanupCmd),
    /// Preview: copy between object stores (Amazon S3, Cloudflare R2, Oracle OCI, other
    /// S3-compatible, Google Cloud Storage, Azure Blob, local disk). Keys come from the keychain
    /// (`objects keys`) or the environment (see `objects check`). Copy only: never overwrites,
    /// never deletes. Every batch is checked by Swytchcode policy first.
    #[command(subcommand)]
    Objects(ObjCmd),
}

#[derive(Subcommand)]
enum ObjCmd {
    /// Install the Swytchcode provider and rule pack that check every copy batch. Run once.
    Setup,
    /// Save a saved endpoint's secret in the OS keychain, or --forget it: an access key pair (one
    /// per line), a GCS service account key file (`< key.json`) or an Azure account key or SAS
    /// token. Keys there are used before environment variables.
    Keys { name: String, #[arg(long)] forget: bool },
    /// Put a destination endpoint on the approved list (or take it off with --remove).
    /// Copies to any other destination are blocked by Swytchcode policy.
    Allow { endpoint: std::path::PathBuf, #[arg(long)] remove: bool },
    /// Saved endpoints with their keys and approval, as on Accounts.
    Endpoints,
    /// Forget a saved endpoint: its file, its keys and its approval. Nothing in the storage changes.
    Forget { name: String },
    /// Preflight an endpoint before planning: credentials, region, bucket, listing and reading one
    /// object. Read-only; writes are not tried, so nothing is left behind.
    Check { endpoint: std::path::PathBuf, #[arg(long, default_value = "")] prefix: String },
    /// List objects under a prefix. Read-only.
    Ls { endpoint: std::path::PathBuf, #[arg(long, default_value = "")] prefix: String },
    /// List both sides into a new plan file (SQLite) and print the plan hash to approve. Objects
    /// already at the destination are skipped and reported. Changes nothing in either store.
    Plan {
        #[arg(long)]
        from: std::path::PathBuf,
        #[arg(long)]
        to: std::path::PathBuf,
        #[arg(long, default_value = "")]
        from_prefix: String,
        #[arg(long, default_value = "")]
        to_prefix: String,
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Copy what the plan lists. --approve must be the plan hash from `objects plan`. Each batch
    /// (up to 100 objects or 1 GiB) is checked by Swytchcode policy before any byte moves. Progress
    /// is saved in the plan file after every object; run it again to resume or retry failures.
    Copy {
        plan: std::path::PathBuf,
        #[arg(long)]
        approve: String,
        /// Objects copied at the same time (1-64).
        #[arg(long, default_value_t = swytchdrive_objects::run::DEFAULT_PARALLEL)]
        parallel: usize,
    },
    /// Check every copied object at the destination: re-read and compare SHA-256, or compare the
    /// service's checksum for a server-side copy.
    Verify { plan: std::path::PathBuf },
}

#[derive(Subcommand)]
enum CleanupCmd {
    /// Allow cleanup of A. Each group still needs its own yes.
    On,
    /// Turn cleanup off again.
    Off,
    /// List the groups of originals that may go to Trash. Changes nothing.
    Review,
    /// Show one group's exact files, ask, then move those originals to Trash in A.
    Trash { group: String },
    /// Keep one group's originals in A. They are not offered again.
    Keep { group: String },
}

#[derive(Subcommand)]
enum MailCmd {
    /// Connect a Gmail mailbox (its own sign-in, even for an account already connected for Drive).
    Connect { side: Side, #[arg(long)] email: String },
    /// List the messages in A to move. Read-only. `--query` takes Gmail search, e.g. "after:2020/01/01".
    Plan { #[arg(long, default_value = "")] query: String },
    /// Import the planned messages into B, with their labels and dates. Asks first.
    Move,
    /// Check each imported message exists in B.
    Verify,
    /// Say what happened to messages whose import lost its answer: `there` (count them as
    /// imported), `missing` (import them again) or `skip`. All of them, or only `--id`.
    Settle { #[arg(long, value_enum)] found: FoundArg, #[arg(long)] id: Vec<String> },
    /// Progress of the mail move.
    Status,
}

#[derive(Clone, Copy, ValueEnum)]
enum FoundArg {
    There,
    Missing,
    Skip,
}

impl From<FoundArg> for swytchdrive_core::mail::Found {
    fn from(f: FoundArg) -> Self {
        match f {
            FoundArg::There => Self::There,
            FoundArg::Missing => Self::Missing,
            FoundArg::Skip => Self::Skip,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum ApprovalArg {
    Telegram,
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Transfer,
    Copy,
}

impl From<ModeArg> for Mode {
    fn from(m: ModeArg) -> Mode {
        match m {
            ModeArg::Transfer => Mode::Transfer,
            ModeArg::Copy => Mode::Copy,
        }
    }
}

fn parse_method(s: &str) -> Result<(String, ModeArg), String> {
    let (id, m) = s.split_once('=').ok_or("use <id>=copy or <id>=transfer")?;
    let m = ModeArg::from_str(m, true)?;
    Ok((id.to_string(), m))
}

fn main() {
    // The agent sandbox runs this program inside itself (see core::jail).
    #[cfg(unix)]
    swytchdrive_core::jail::helper_main();
    // A background job started by the agent's tools runs here, detached (see core::bg).
    let args: Vec<String> = std::env::args().collect();
    swytchdrive_core::applog::set_source(match args.get(1).map(String::as_str) {
        Some("bg-run") => "bg",
        Some("mcp") => "mcp",
        _ => "cli",
    });
    if args.get(1).map(String::as_str) == Some("bg-run") {
        if let Err(e) = swytchdrive_core::mcp::run_background(args.get(2).map(String::as_str).unwrap_or_default()) {
            eprintln!("error: {e:#}");
            std::process::exit(1);
        }
        return;
    }
    let r = run(Cli::parse());
    calls_note();
    if let Err(e) = r {
        let msg = swytchdrive_core::errors::explain(&format!("{e:#}"));
        swytchdrive_core::applog::error(format!("{} failed: {msg}", args.get(1).map(String::as_str).unwrap_or("command")));
        eprintln!("error: {msg}");
        std::process::exit(1);
    }
}

fn errors(code: Option<&str>) -> Result<()> {
    use swytchdrive_core::errors::CATALOGUE;
    let want = code.map(|c| c.trim().to_ascii_uppercase());
    let list: Vec<_> = CATALOGUE.iter().filter(|e| want.as_deref().is_none_or(|w| e.code == w)).collect();
    anyhow::ensure!(!list.is_empty(), "No error code {}. Run `swytchdrive errors` for the list.", code.unwrap_or_default());
    for e in list {
        println!("{}  {}\n       {}", e.code, e.title, e.fix);
    }
    Ok(())
}

fn objects(c: ObjCmd) -> Result<()> {
    use swytchdrive_objects::{plan::Plan, run, Endpoint, Store};
    // Keychain first (the key card and `objects keys` save there), then the environment.
    let env = swytchdrive_core::endpoints::credential;
    let open = |p: &std::path::Path| -> Result<(Endpoint, Store)> {
        let e = Endpoint::load(p)?;
        let s = Store::open(&e, env)?;
        Ok((e, s))
    };
    let stores = |plan: &Plan| -> Result<(Store, Store)> { Ok((Store::open(plan.source(), env)?, Store::open(plan.dest(), env)?)) };
    match c {
        ObjCmd::Keys { name, forget } => {
            let data = Ctx::open()?.data_dir;
            if forget {
                let saved = swytchdrive_core::endpoints::list(&data).into_iter().find(|x| x.name == name).context("No saved endpoint by that name.")?;
                swytchdrive_core::endpoints::forget_keys(&saved)?;
                println!("Keys for {name} removed from the keychain.");
            } else {
                let saved = swytchdrive_core::endpoints::list(&data).into_iter().find(|x| x.name == name).context("No saved endpoint by that name.")?;
                match (saved.kind.as_str(), saved.key_vars.first()) {
                    ("gcs", _) => {
                        // A key file is many lines: `swytchdrive objects keys <name> < key.json`.
                        eprintln!("Service account key file (JSON), then end of input:");
                        let mut json = String::new();
                        std::io::stdin().lock().read_to_string(&mut json)?;
                        swytchdrive_core::endpoints::save_keys(&data, &name, "", &json)?;
                    }
                    ("azure", Some(v)) => {
                        let what = if v.ends_with("_SAS_TOKEN") { "SAS token: " } else { "Storage account key: " };
                        swytchdrive_core::endpoints::save_keys(&data, &name, "", &read_stdin_secret(what)?)?;
                    }
                    _ => {
                        let id = read_stdin_secret("Access key ID: ")?;
                        let secret = read_stdin_secret("Secret access key: ")?;
                        swytchdrive_core::endpoints::save_keys(&data, &name, &id, &secret)?;
                    }
                }
                println!("Keys for {name} saved in the keychain.");
            }
        }
        ObjCmd::Setup => {
            let swy = Ctx::open()?.objects_swy();
            objects_gate::setup(&swy)?;
            let list = objects_gate::destinations(&swy)?;
            println!("Ready. Swytchcode project: {}", swy.project.display());
            if list.is_empty() {
                println!("No approved destinations yet. Add one with: swytchdrive objects allow <endpoint.toml>");
            } else {
                println!("Approved destinations: {}", list.iter().map(|x| objects_gate::name_of(x)).collect::<Vec<_>>().join(", "));
            }
        }
        ObjCmd::Allow { endpoint, remove } => {
            let e = Endpoint::load(&endpoint)?;
            let swy = Ctx::open()?.objects_swy();
            let list = if remove { objects_gate::withdraw(&swy, &e.name)? } else { objects_gate::approve(&swy, &e)? };
            let list: Vec<&str> = list.iter().map(|x| objects_gate::name_of(x)).collect();
            println!("{} {}.", e.name, if remove { "removed" } else { "approved" });
            println!("Approved destinations: {}", if list.is_empty() { "none".to_string() } else { list.join(", ") });
        }
        ObjCmd::Endpoints => {
            let c = Ctx::open()?;
            let approved = objects_gate::destinations(&c.objects_swy()).unwrap_or_default();
            let all = swytchdrive_core::endpoints::list(&c.data_dir);
            if all.is_empty() {
                println!("No saved endpoints. Add one in the app's account form.");
            }
            for e in all {
                let keys = if e.key_vars.is_empty() { "no keys needed" } else if swytchdrive_core::endpoints::keys_saved(&e) { "keys saved" } else { "keys missing" };
                let dest = if approved.contains(&e.approval) {
                    "approved destination"
                } else if approved.iter().any(|x| objects_gate::name_of(x) == e.name) {
                    "settings changed since the approval: allow it again"
                } else {
                    "not a destination"
                };
                println!("{:<20} {:<6} {:<28} {keys:<15} {dest}", e.name, e.kind, e.bucket.as_deref().unwrap_or("-"));
            }
        }
        ObjCmd::Forget { name } => {
            let c = Ctx::open()?;
            let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir)?;
            let swy = c.objects_swy();
            if objects_gate::destinations(&swy).unwrap_or_default().iter().any(|x| objects_gate::name_of(x) == name) {
                objects_gate::withdraw(&swy, &name)?;
            }
            swytchdrive_core::endpoints::remove(&c.data_dir, &name)?;
            println!("{name} forgotten: its file, keys and approval are gone. Nothing in the storage changed.");
        }
        ObjCmd::Check { endpoint, prefix } => {
            let (e, s) = open(&endpoint)?;
            println!("{}", e.describe());
            for (what, value) in e.settings() {
                println!("  {what:<14} {value}");
            }
            let c = s.check(&prefix)?;
            let n = if c.more { "1,000+".to_string() } else { c.listed.to_string() };
            println!("  {:<14} ok, {n} objects under {:?}", "list", prefix);
            match &c.read {
                Some(k) => println!("  {:<14} ok, first byte of {}", "read", k.escape_debug()),
                None => println!("  {:<14} not tried (no objects under the prefix)", "read"),
            }
            let yes = |b: bool| if b { "yes" } else { "no" };
            println!("  {:<14} {}", "no-overwrite", yes(c.guards_overwrite));
            println!("  {:<14} {}", "metadata", yes(c.keeps_metadata));
            println!("  {:<14} {}", "pinned reads", yes(c.pins_reads));
            println!("Writes are not tried here. As a destination, the first copy batch stops on a denied write.");
        }
        ObjCmd::Ls { endpoint, prefix } => {
            let (_, s) = open(&endpoint)?;
            let (mut n, mut bytes) = (0u64, 0u64);
            s.list_pages(&prefix, |page| {
                for o in page {
                    println!("{:>10}  {}", human_bytes(o.bytes), o.key.escape_debug());
                    n += 1;
                    bytes += o.bytes;
                }
                Ok(())
            })?;
            println!("{n} objects, {}", human_bytes(bytes));
        }
        ObjCmd::Plan { from, to, from_prefix, to_prefix, out } => {
            let ((se, ss), (de, ds)) = (open(&from)?, open(&to)?);
            let plan = run::plan(&out, &se, &de, &from_prefix, &to_prefix, &ss, &ds)?;
            let sum = plan.summary()?;
            for k in plan.skipped(20)? {
                println!("  skip {}: {}", k.src.escape_debug(), k.reason.escape_debug());
            }
            println!("From {} {from_prefix}", se.describe());
            println!("To   {} {to_prefix}", de.describe());
            println!("{} objects, {} to copy. {} skipped. Nothing changed yet.", sum.items, human_bytes(sum.bytes), sum.skipped);
            let t = run::traffic(&plan, &ss, &ds)?;
            match t.route {
                swytchdrive_objects::store::Route::ServerSide => {
                    println!("Route: server-side copy inside {}. No bytes pass through this machine.", se.describe());
                    println!("Verify compares the service's checksums; it reads both copies only where the service keeps none.");
                }
                swytchdrive_objects::store::Route::Streamed => {
                    println!("Route: streamed through this machine.");
                    println!("  read from {:<12} {} ({})", se.name, human_bytes(t.source_reads), se.egress());
                    println!("  write to {:<13} {}", de.name, human_bytes(t.dest_writes));
                    println!("  verify reads back  {} ({})", human_bytes(t.verify_reads), de.egress());
                }
            }
            let hash = plan.hash()?;
            println!("Plan hash {hash}");
            println!("Copy it with: swytchdrive objects copy {} --approve {hash}", out.display());
        }
        ObjCmd::Copy { plan, approve, parallel } => {
            let p = Plan::open(&plan)?;
            let (src, dst) = stores(&p)?;
            let ctx = Ctx::open()?;
            // A plan the app keeps is also the window's: only one of them runs it at a time.
            let kept = plan.canonicalize()?.parent().map(std::path::Path::to_path_buf) == swytchdrive_core::objects_plan::dir(&ctx.data_dir).canonicalize().ok();
            let _lease = if kept { Some(swytchdrive_core::lease::Lease::take_for(&ctx.data_dir, "a storage copy")?) } else { None };
            let mut gate = objects_gate::SwyGate::new(ctx.objects_swy())?;
            let stop = Arc::new(AtomicBool::new(false));
            let s2 = stop.clone();
            ctrlc::set_handler(move || {
                eprintln!("\nstopping after the objects in flight...");
                s2.store(true, Ordering::SeqCst);
            })?;
            let opts = run::Options { parallel, stop: &stop };
            let r = run::copy(&p, approve.trim(), &src, &dst, &mut gate, &opts, |pr, key| {
                eprint!("\r{}/{} done, {} failed  {:<60.60}", pr.done, pr.total, pr.failed, key.escape_debug().to_string());
            })?;
            eprintln!();
            for (key, err) in p.failures(20)? {
                println!("  FAILED {}: {}", key.escape_debug(), err.escape_debug());
            }
            println!("{} of {} copied ({}). {} failed. Run the same command again to retry.", r.done, r.total, human_bytes(r.bytes_done), r.failed);
        }
        ObjCmd::Verify { plan } => {
            let p = Plan::open(&plan)?;
            let dst = Store::open(p.dest(), env)?;
            let v = run::verify(&p, &dst)?;
            for k in v.mismatched.iter().take(20) {
                println!("  MISMATCH {}", k.escape_debug());
            }
            println!("{} verified, {} not copied yet, {} mismatched.", v.ok, v.missing, v.mismatched_total);
            if v.mismatched_total > 0 {
                bail!("verification failed");
            }
        }
    }
    Ok(())
}

/// A token or key. Typed on a terminal it is not shown (F-224); from a pipe the first line counts.
fn read_stdin_secret(prompt: &str) -> Result<String> {
    use std::io::IsTerminal;
    let s = if std::io::stdin().is_terminal() {
        rpassword::prompt_password(prompt)?
    } else {
        let mut s = String::new();
        std::io::stdin().lock().read_line(&mut s)?;
        s
    };
    let s = s.trim().to_string();
    if s.is_empty() {
        bail!("nothing entered");
    }
    Ok(s)
}

fn save_scan(ctx: &Ctx, items: &[Item]) -> Result<()> {
    ctx.save_scan(items)
}
fn load_scan(ctx: &Ctx) -> Result<Vec<Item>> {
    ctx.load_scan()
}

/// Spec: `swytchdrive plan` prints a dry run. Same words and columns as the desktop Plan screen.
fn print_plan(plan: &Plan, a: &AccountInfo, b: &AccountInfo, fit: &swytchdrive_core::plan::Fit) {
    let quota = |x: &AccountInfo| match x.limit {
        Some(l) => format!("{} used / {}", human_bytes(x.usage), human_bytes(l)),
        None => format!("{} used", human_bytes(x.usage)),
    };
    println!("DRY RUN");
    println!("A  {:<40} {:>24}", a.email, quota(a));
    println!("B  {:<40} {:>24}", b.email, quota(b));
    println!("B  free space {:>52}", fit.free.map(human_bytes).unwrap_or_else(|| "unlimited".into()));
    println!();
    println!("{:<24} {:<20} {:>8} {:>11}   REVIEW", "SOURCE", "METHOD", "ITEMS", "SIZE");
    for g in summary::of_plan(plan) {
        let review = if g.skipped == g.items && g.items > 0 {
            "BLOCK".to_string()
        } else if g.skipped > 0 {
            format!("{} stay in A", g.skipped)
        } else if g.transfer > 0 {
            "B must accept".into()
        } else {
            "Ready".into()
        };
        let name: String = g.name.chars().take(24).collect();
        println!("{:<24} {:<20} {:>8} {:>11}   {review}", name, g.method(), g.items, human_bytes(g.bytes));
    }
    let skipped = plan.count(|x| matches!(x, Action::Skip(_)));
    let files = plan.items.iter().filter(|p| p.action != Action::Folder).count();
    println!();
    println!("Files    {:>8}    In scope  {:>8}    Excluded  {:>6}", files, files - skipped, skipped);
    println!("Planned  {:>8}    Spare kept {:>7}    Folders   {:>6}", human_bytes(fit.needed), human_bytes(fit.margin), plan.count(|x| *x == Action::Folder));
    if fit.copy_days > 1 {
        println!("Copies   {:>8}    Google allows 750 GB of copies a day into B: at least {} days. The move pauses at the limit and says when to resume.", human_bytes(fit.copy), fit.copy_days);
    }
    let unchanged = plan.count(|x| matches!(x, Action::Skip(r) if r == swytchdrive_core::draft::UNCHANGED));
    if unchanged > 0 {
        println!("Delta    {unchanged} items unchanged since the last run are left out.");
    }
    for p in plan.items.iter().filter(|p| matches!(&p.action, Action::Skip(r) if r != swytchdrive_core::draft::UNCHANGED)).take(20) {
        if let Action::Skip(r) = &p.action {
            println!("BLOCK    {} ({r})", p.path);
        }
    }
    let others = plan.others();
    if others > 0 {
        println!("OTHERS   {others} of these files belong to other people and will be copied. Leave them out with --owned-only.");
    }
    let left = plan.left_behind();
    if left.copies > 0 {
        println!("COPIES   Comments and older versions stay with the originals.{}", if left.shared > 0 { format!(" {} files are shared with other people; the copies start private.", left.shared) } else { String::new() });
    }
    let transfers = plan.count(|x| *x == Action::Transfer);
    if transfers > 0 {
        println!("REQUIRES APPROVAL   B must accept {transfers} ownership requests.");
    }
    println!("Nothing is deleted from A. Cleanup is not part of a move.");
}

/// Spec: starting a move asks on the controlling terminal, defaults to No, and has no yes flag.
/// With no terminal (and no phone approvals) nothing starts.
fn confirm_start(job: &Job) -> Result<()> {
    let p = job.progress();
    let text = format!("{} -> {}\n{} items left of {}   No source deletion\nStart move? [y/N] ", job.source_email, job.dest_email, p.total - p.done, p.total);
    match ask_tty(&text) {
        None => bail!("HELD  Start move needs a yes on a terminal (or `swytchdrive approvals telegram`). Nothing was moved"),
        Some(false) => bail!("not started; nothing was moved"),
        Some(true) => Ok(()),
    }
}

fn cleanup_cmd(ctx: &Ctx, c: CleanupCmd) -> Result<()> {
    use swytchdrive_core::cleanup;
    let pick = |job: &Job, id: &str| job.cleanup_groups().into_iter().find(|g| g.id.eq_ignore_ascii_case(id)).with_context(|| format!("no cleanup group {id}; run `swytchdrive cleanup review`"));
    match c {
        CleanupCmd::On => {
            cleanup::set_enabled(&ctx.config_dir, true)?;
            println!("Cleanup on. Nothing is trashed until you approve a group with `swytchdrive cleanup trash TR-01`.");
        }
        CleanupCmd::Off => {
            cleanup::set_enabled(&ctx.config_dir, false)?;
            println!("Cleanup off. Originals stay in A.");
        }
        CleanupCmd::Review => {
            let job = Job::load(&ctx.data_dir)?.context("no move yet")?;
            let groups = job.cleanup_groups();
            println!("Cleanup is {}. {} originals already in Trash, {} kept.", if cleanup::enabled(&ctx.config_dir) { "on" } else { "off" }, job.trashed.len(), job.kept.len());
            if groups.is_empty() {
                println!("No originals qualify. Only verified copies with a matching checksum, owned by A, are offered.");
            }
            for g in &groups {
                println!("{}   {:>3} files   {}   review {}", g.id, g.files.len(), g.folder, g.review);
            }
        }
        CleanupCmd::Keep { group } => {
            let mut job = Job::load(&ctx.data_dir)?.context("no move yet")?;
            let g = pick(&job, &group)?;
            let n = job.keep_group(&g.review, &ctx.data_dir)?;
            println!("Kept {n} originals in A.");
        }
        CleanupCmd::Trash { group } => {
            if !cleanup::enabled(&ctx.config_dir) {
                bail!("cleanup is off; run `swytchdrive cleanup on` first");
            }
            let mut job = Job::load(&ctx.data_dir)?.context("no move yet")?;
            let g = pick(&job, &group)?;
            println!("REQUIRES APPROVAL   {}·{}   {} exact calls", g.id, g.review, g.files.len());
            println!("Actor     A · {}", job.source_email);
            println!("Copies    B · {} (verified, checksum matches)", job.dest_email);
            println!("Method    drive.files.update");
            println!("Change    trashed=true · one call per file · no permanent deletion");
            for (n, f) in g.files.iter().enumerate() {
                println!("{}-{:03}   {}   md5 {}   {}", g.id, n + 1, f.source, f.md5, f.path);
            }
            match ask_tty(&format!("Move {} originals to Trash in A? [y/N] ", g.files.len())) {
                None => bail!("HELD  {} needs a yes on a terminal. Nothing was trashed", g.id),
                Some(false) => println!("Deferred. Originals remain in A."),
                Some(true) => {
                    let stop = Arc::new(AtomicBool::new(false));
                    let s = stop.clone();
                    let _ = ctrlc::set_handler(move || s.store(true, Ordering::SeqCst));
                    let r = job.trash_group(&g.review, &ctx.drive(), &ctx.data_dir, &ctx.config_dir, &stop)?;
                    println!("APPROVE   {} trashed · {} kept in A · Trash keeps them 30 days", r.trashed, r.kept_back.len());
                    for (path, why) in &r.kept_back {
                        println!("KEPT      {path}: {why}");
                    }
                    if let Some(why) = r.stopped {
                        println!("STOPPED   {why}. Run the same command again to finish this group.");
                    }
                }
            }
        }
    }
    Ok(())
}

fn mail_cmd(ctx: &Ctx, m: MailCmd) -> Result<()> {
    use swytchdrive_core::mail::MailJob;
    match m {
        MailCmd::Connect { side, email } => {
            ctx.setup_mail()?;
            let role: Role = side.into();
            let link = ctx.connect_mail_link(role)?;
            swytchdrive_core::open_in_browser(&link)?;
            println!("Gmail sign-in sent to the browser. Waiting for confirmation.");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(600);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                match ctx.confirm_mail(role, &email) {
                    Ok((e, total)) => {
                        println!("{}: {e}, {total} messages", role.label());
                        return Ok(());
                    }
                    Err(e) if e.to_string().contains("you typed") => return Err(e),
                    Err(e) if std::time::Instant::now() > deadline => bail!("timed out waiting for sign-in: {e}"),
                    Err(_) => {}
                }
            }
        }
        MailCmd::Plan { query } => {
            let _lease = swytchdrive_core::lease::Lease::take(&ctx.data_dir)?;
            if let Some(old) = MailJob::load(&ctx.data_dir)? {
                if old.half_done() {
                    bail!("a mail move is half done; finish it with `swytchdrive mail move`");
                }
            }
            let mail = ctx.mail();
            let (a, _) = mail.profile(Role::Source)?;
            let (b, _) = mail.profile(Role::Dest)?;
            if a.eq_ignore_ascii_case(&b) {
                bail!("source and destination are the same mailbox");
            }
            let ids = mail.list(&query)?;
            let mut job = MailJob::new(ids, &query, &a, &b);
            job.account = swytchdrive_core::history::current(&ctx.data_dir);
            job.save(&ctx.data_dir)?;
            println!("DRY RUN   mail");
            println!("A  {a}  ->  B  {b}");
            println!("Messages  {}{}", job.entries.len(), if query.is_empty() { String::new() } else { format!("   (search: {query})") });
            println!("Labels and dates are kept. Spam and trash stay in A. Nothing is sent, changed or deleted.");
            println!("No account data changed. To start, run swytchdrive mail move.");
        }
        MailCmd::Move => {
            let mut job = MailJob::load(&ctx.data_dir)?.context("no mail plan yet; run `swytchdrive mail plan`")?;
            let p = job.progress();
            let text = format!("{} -> {}\n{} messages left of {}   Nothing sent or deleted\nStart mail move? [y/N] ", job.source_email, job.dest_email, p.total - p.done, p.total);
            match ask_tty(&text) {
                None => bail!("HELD  the mail move needs a yes on a terminal. Nothing was imported"),
                Some(false) => {
                    println!("Mail move not started.");
                    return Ok(());
                }
                Some(true) => {}
            }
            let stop = Arc::new(AtomicBool::new(false));
            let s2 = stop.clone();
            ctrlc::set_handler(move || {
                eprintln!("\nstopping after the current message...");
                s2.store(true, Ordering::Relaxed);
            })?;
            job.run(&ctx.mail(), &ctx.data_dir, &stop, |p| eprint!("\r{}/{} imported, {} failed   ", p.done, p.total, p.failed))?;
            eprintln!();
            for e in job.entries.iter().filter(|e| e.note.is_some()).take(20) {
                println!("  {}: {}", e.id, e.note.as_deref().unwrap_or_default());
            }
            let p = job.progress();
            println!("{} of {} imported. {} failed. Run `swytchdrive mail move` again to retry.", p.done, p.total, p.failed);
            if p.unsure > 0 {
                println!("UNSURE    {} messages were sent but the answer was lost. Look for them in {}, then run `swytchdrive mail settle --found there|missing|skip`.", p.unsure, job.dest_email);
            }
        }
        MailCmd::Verify => {
            let mut job = MailJob::load(&ctx.data_dir)?.context("no mail move yet")?;
            let p = job.verify(&ctx.mail(), &ctx.data_dir)?;
            println!("{} of {} messages verified in B. {} failed.", p.verified, p.total, p.failed);
        }
        MailCmd::Settle { found, id } => {
            let mut job = MailJob::load(&ctx.data_dir)?.context("no mail move yet")?;
            let n = job.answer(&ctx.data_dir, &id, found.into())?;
            println!("{n} messages settled. {} still unsure.", job.progress().unsure);
        }
        MailCmd::Status => match MailJob::load(&ctx.data_dir)? {
            None => println!("No mail plan yet."),
            Some(job) => {
                let p = job.progress();
                println!("{} -> {}: {} of {} imported, {} verified, {} failed", job.source_email, job.dest_email, p.done, p.total, p.verified, p.failed);
            }
        },
    }
    Ok(())
}

/// Ask on the controlling terminal, never stdin. None = no terminal. Only "y" or "yes" is a yes.
fn ask_tty(text: &str) -> Option<bool> {
    let mut tty = std::fs::OpenOptions::new().read(true).write(true).open(if cfg!(windows) { "CONIN$" } else { "/dev/tty" }).ok()?;
    write!(tty, "{text}").ok()?;
    tty.flush().ok()?;
    let mut answer = String::new();
    std::io::BufReader::new(&mut tty).read_line(&mut answer).ok()?;
    Some(matches!(answer.trim(), "y" | "Y" | "yes"))
}

fn show(role: Role, a: &AccountInfo) {
    let free = a.free().map(human_bytes).unwrap_or_else(|| "unlimited".into());
    println!(
        "{}: {}\n  {} · used {} (Drive {}, trash {}) · free {}",
        role.label(),
        a.email,
        a.plan_label(),
        human_bytes(a.usage),
        human_bytes(a.usage_in_drive),
        human_bytes(a.usage_in_trash),
        free
    );
}

/// After a command that called Swytchcode: how many billed calls it made (F-134).
fn calls_note() {
    let run = swytchdrive_core::usage::this_run();
    if run == 0 {
        return;
    }
    let month = Ctx::open().map(|c| swytchdrive_core::usage::this_month(&c.data_dir).calls).unwrap_or(0);
    eprintln!("Swytchcode calls: {run} this run, {month} this month on this device.");
}

fn run(cli: Cli) -> Result<()> {
    if let Cmd::Mcp = cli.cmd {
        return swytchdrive_core::mcp::serve(std::io::stdin().lock(), std::io::stdout().lock());
    }
    if let Cmd::Objects(c) = cli.cmd {
        return objects(c);
    }
    if let Cmd::Errors { code } = &cli.cmd {
        return errors(code.as_deref());
    }
    let ctx = Ctx::open()?;
    match cli.cmd {
        Cmd::Setup { replace_pack } => {
            if replace_pack {
                if let Some(b) = ctx.replace_pack()? {
                    println!("Old policy pack kept at {}", b.display());
                }
            }
            ctx.setup().map_err(|e| if e.to_string().contains("policy pack differs") {
                anyhow!("{e} To keep a backup and install this version's pack: swytchdrive setup --replace-pack")
            } else { e })?;
            println!("Ready. Swytchcode project: {}", ctx.swy.project.display());
            println!("Policy pack installed. Validate it with: swy policy validate (in that folder)");
        }
        Cmd::Login => {
            if let Some(who) = ctx.swy.session() {
                println!("Signed in to Swytchcode as {who}.");
                if ctx.swy.token.is_some() {
                    println!("A saved API key is used before this sign-in. Remove it with `swytchdrive token --clear` to use the sign-in.");
                }
                return Ok(());
            }
            match ctx.swy.login_start()? {
                None => {}
                Some(link) => {
                    swytchdrive_core::open_in_browser(&link)?;
                    println!("Confirm sign-in in your browser.");
                }
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(600);
            loop {
                if let Some(who) = ctx.swy.session() {
                    let _ = ctx.note_account(Some(&who)); // busy: the app does it later
                    println!("Signed in to Swytchcode as {who}.");
                    if vault::secret_get("swytchcode-token")?.is_some() {
                        println!("A saved API key is used before this sign-in. Remove it with `swytchdrive token --clear` to use the sign-in.");
                    }
                    break;
                }
                if std::time::Instant::now() > deadline {
                    bail!("timed out waiting for the Swytchcode sign-in");
                }
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        }
        Cmd::Token { clear: true } => {
            vault::secret_delete("swytchcode-token")?;
            let ctx = Ctx::open()?;
            let _ = ctx.note_account(ctx.swy.session().as_deref());
            println!("Saved key removed. Swytchcode now uses your browser sign-in, if any (`swytchdrive login`).");
        }
        Cmd::Token { clear: false } => {
            vault::secret_set("swytchcode-token", &read_stdin_secret("Swytchcode token: ")?)?;
            let _ = Ctx::open()?.note_account(None);
            println!("Saved (OS keychain, or an encrypted file when SWYTCHDRIVE_PASSPHRASE is set).");
        }
        Cmd::Connect { side, email } => {
            let role: Role = side.into();
            let link = ctx.connect_link(role)?;
            swytchdrive_core::open_in_browser(&link)?;
            println!("Sign-in sent to the browser. Open it only once. Waiting for account confirmation.");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(600);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                match ctx.confirm(role, &email) {
                    Ok(info) => {
                        show(role, &info);
                        break;
                    }
                    Err(e) if e.to_string().contains("you typed") => return Err(e),
                    Err(e) if std::time::Instant::now() > deadline => bail!("timed out waiting for sign-in: {e}"),
                    Err(_) => {}
                }
            }
        }
        Cmd::Jobs { cancel } => {
            if let Some(id) = cancel {
                let t = swytchdrive_core::bg::cancel(&ctx.data_dir, &id)?;
                println!("{} {:?}", t.id, t.state);
                return Ok(());
            }
            let all = swytchdrive_core::bg::list(&ctx.data_dir);
            if all.is_empty() {
                println!("No background jobs.");
            }
            for t in all {
                let detail = t.error.clone().unwrap_or_else(|| t.result.as_ref().map(|r| r.to_string()).unwrap_or_default());
                println!("{}  {:?}  {:?}  {} seen  {} s  {}", t.id, t.kind, t.state, t.seen, t.elapsed_secs(), detail);
            }
        }
        Cmd::Settings { agent, mode, private_names } => {
            use swytchdrive_core::settings::Settings;
            let mut s = if agent.is_some() || mode.is_some() {
                Settings::update(&ctx.data_dir, agent.as_deref(), mode.as_deref())?
            } else {
                Settings::load(&ctx.data_dir)
            };
            if let Some(p) = private_names {
                s = Settings::set_private_names(&ctx.data_dir, p == "on")?;
            }
            println!("agent {}  mode {:?}  private names {}", s.agent, s.mode, if s.private_names { "on" } else { "off" });
        }
        Cmd::Spec { set, check } => {
            use swytchdrive_core::spec::{self, MigrationSpec};
            let read = |f: &str| -> Result<MigrationSpec> {
                let text = if f == "-" { std::io::read_to_string(std::io::stdin())? } else { std::fs::read_to_string(f).with_context(|| format!("reading {f}"))? };
                MigrationSpec::parse(&text)
            };
            let shown = match (set, check) {
                (Some(_), Some(_)) => bail!("use --set or --check, not both"),
                (Some(f), None) => {
                    let s = read(&f)?;
                    spec::save(&ctx.data_dir, &s)?;
                    println!("Saved.");
                    s
                }
                (None, Some(f)) => {
                    let s = read(&f)?;
                    println!("Valid. Nothing saved.");
                    s
                }
                (None, None) => spec::load(&ctx.data_dir)?.context("No migration spec saved yet. Save one with `swytchdrive spec --set FILE`.")?,
            };
            println!("{}\nspec {}", shown.summary(), shown.fingerprint());
            let last = Job::load(&ctx.data_dir)?.filter(|j| j.spec.as_deref() == Some(shown.fingerprint().as_str()));
            if let Some(at) = shown.next_run(last.and_then(|j| j.finished_at)) {
                println!("next delta run due {} (scan, then `swytchdrive plan --spec`)", swytchdrive_core::audit::rfc3339(at));
            }
        }
        #[cfg(unix)]
        Cmd::Sandbox => {
            use swytchdrive_core::sandbox::{bwrap, lock_down, Agent, Lockdown};
            let profile = ctx.data_dir.join(format!("sandbox-check-{}", swytchdrive_core::job::new_id()));
            std::fs::create_dir_all(&profile)?;
            let helper = std::env::current_exe()?;
            let agent = Agent { helper, program: vec![], profile: &profile, tools: None, shared: None, bwrap: bwrap(), data_dir: &ctx.data_dir };
            let (_, state) = lock_down(std::process::Command::new("/bin/true"), &agent);
            let _ = std::fs::remove_dir_all(&profile);
            match state {
                Lockdown::Sandboxed { layers } => println!("The agent runs in a sandbox here ({}).", layers.join(" and ")),
                Lockdown::Open { why } => bail!("the agent would not be sandboxed here: {why}"),
            }
        }
        Cmd::Diagnostics { out } => {
            let v = serde_json::to_string_pretty(&swytchdrive_core::diagnostics::collect(&ctx.data_dir, swytchdrive_core::diagnostics::swy_version().as_deref()))?;
            match out {
                Some(path) => {
                    std::fs::write(&path, v)?;
                    println!("Wrote {path}. It holds no emails, file names or keys.");
                }
                None => println!("{v}"),
            }
        }
        Cmd::Logs { lines, path, all } => {
            if path {
                println!("{}", swytchdrive_core::applog::dir(&ctx.data_dir).display());
            } else {
                let (mine, others) = swytchdrive_core::applog::tail_of(&ctx.data_dir, lines, all);
                for l in mine {
                    println!("{l}");
                }
                if others > 0 {
                    eprintln!("{others} lines belong to another Swytchcode account. Show them with --all.");
                }
            }
        }
        Cmd::Ready => println!("{}", serde_json::to_string_pretty(&swytchdrive_core::readiness::check(&ctx.data_dir))?),
        Cmd::Status => {
            let d = ctx.drive();
            for role in [Role::Source, Role::Dest] {
                match d.account(role) {
                    Ok(a) => show(role, &a),
                    Err(e) => println!("{}: not connected ({e})", role.label()),
                }
            }
        }
        Cmd::Preflight { folder } => {
            let report = ctx.preflight(folder.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            eprintln!("Local policies validated. Workspace enforcement remains unverified.");
        }
        Cmd::Scan { fresh, shared_drives } => {
            if let Some(v) = &shared_drives {
                swytchdrive_core::settings::Settings::set_shared_drives(&ctx.data_dir, v == "on")?;
            }
            let reused = if fresh || shared_drives.is_some() { None } else { ctx.reusable_scan() };
            let items = match reused {
                Some((items, age)) => {
                    eprintln!("Using the scan from {}: nothing listed again. Run `swytchdrive scan --fresh` if A changed since.", swytchdrive_core::ago(age));
                    items
                }
                None => {
                    let items = ctx.list_source(|n| eprint!("\rscanned {n} items"))?;
                    eprintln!();
                    save_scan(&ctx, &items)?;
                    items
                }
            };
            let owned: u64 = items.iter().filter(|i| i.owned_by_me).map(|i| i.bytes).fold(0, u64::saturating_add);
            println!("{} items, {} owned by the source account.", items.len(), human_bytes(owned));
        }
        Cmd::Ls { folder } => {
            let items = load_scan(&ctx)?;
            let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
            for i in items.iter().filter(|i| match &folder {
                Some(f) => i.parents.iter().any(|p| p == f),
                None => !i.parents.iter().any(|p| ids.contains(p.as_str())),
            }) {
                println!("{}  {:>9}  {}{}", i.id, human_bytes(i.bytes), i.name, if i.is_folder() { "/" } else { "" });
            }
        }
        Cmd::Plan { spec: true, .. } => {
            let spec = swytchdrive_core::spec::load(&ctx.data_dir)?.context("No migration spec saved. Save one with `swytchdrive spec --set FILE`.")?;
            if swytchdrive_core::objects_plan::endpoint_parts(&spec).is_some() {
                // Counts come from the planner; every string printed is rebuilt here from the spec,
                // the endpoint files and the plan file, so nothing that touched a key is echoed.
                let p = swytchdrive_core::objects_plan::from_spec(&ctx.data_dir, &spec)?;
                let (a, b) = swytchdrive_core::objects_plan::endpoint_parts(&spec).context("not an endpoint spec")?;
                let describe = |name: &str| -> Result<String> {
                    let saved = swytchdrive_core::endpoints::list(&ctx.data_dir).into_iter().find(|e| e.name == name).context("No saved endpoint by that name.")?;
                    Ok(swytchdrive_objects::Endpoint::load(std::path::Path::new(&saved.path))?.describe())
                };
                let path = swytchdrive_core::objects_plan::path(&ctx.data_dir, &spec);
                let plan = swytchdrive_objects::Plan::open(&path)?;
                for k in plan.skipped(20)? {
                    println!("  skip {}: {}", k.src.escape_debug(), k.reason.escape_debug());
                }
                let prefix = spec.scope.include.join(", ");
                println!("From {} {prefix}", describe(a)?);
                println!("To   {} {prefix}", describe(b)?);
                println!("{} objects, {} to copy. {} skipped. Nothing changed yet.", p.items, human_bytes(p.bytes), p.skipped);
                if p.route == "streamed" {
                    println!("Route: streamed through this machine (reads {}, writes {}, verify reads {}).", human_bytes(p.source_reads), human_bytes(p.dest_writes), human_bytes(p.verify_reads));
                } else {
                    println!("Route: server-side copy. No bytes pass through this machine.");
                }
                for n in swytchdrive_core::objects_plan::notes(&spec) {
                    println!("Note: {n}");
                }
                let hash = plan.hash()?;
                println!("From spec {}\nPlan hash {hash}", spec.summary());
                println!("Copy it with: swytchdrive objects copy {} --approve {hash}", path.display());
                return Ok(());
            }
            let (job, p) = swytchdrive_core::draft::from_spec(&ctx, &spec)?;
            print_plan(&p.plan, &p.source, &p.dest, &p.fit);
            println!("From spec {}\nPlan {} bound to spec {}", spec.summary(), job.id, spec.fingerprint());
            println!("No account data changed. To start, run swytchdrive move.");
        }
        Cmd::Plan { select, mode, owned_only, per, agent: agent_name, ask, agent_url, .. } => {
            let items = load_scan(&ctx)?;
            let mut select = select;
            if let Some(name) = agent_name {
                let a = agent::Agent::parse(&name)?;
                let key = vault::secret_get(a.key_name())?.context("no agent key; run `swytchdrive agent-key <agent>`")?;
                let url = agent_url.unwrap_or_else(|| a.default_url().into());
                let picked = agent::pick(&url, a.model(), &key, ask.as_deref().unwrap_or("everything"), &items)?;
                println!("Agent picked {} item(s); only ids from the scan were kept.", picked.len());
                if picked.is_empty() {
                    bail!("the agent picked nothing");
                }
                select.extend(picked);
            }
            let mode: Mode = mode.into();
            let per = per.into_iter().map(|(id, m)| (id, m.into())).collect();
            let mut plan = Plan::build_with(&items, &select, mode, &per);
            if owned_only {
                plan.leave_out_others();
            }
            let p = swytchdrive_core::draft::prepare(&ctx, plan, &items)?;
            print_plan(&p.plan, &p.source, &p.dest, &p.fit);
            p.save(&ctx, None)?;
            println!("No account data changed. To start, run swytchdrive move.");
        }
        Cmd::Move { wait, first } => {
            let mut job = Job::load(&ctx.data_dir)?.context("no plan; run `swytchdrive plan` first")?;
            if let Some(tg) = approve::Telegram::load()? {
                let only = first.map(|n| format!("Only {n} files first, to try. ")).unwrap_or_default();
                let summary = format!("SwytchDrive move request. {only}{}", approve::describe(&job));
                let fp = approve::fingerprint(&job);
                eprintln!("Waiting for Approve on Telegram (plan {fp}, 10 min)...");
                match tg.ask(&summary, &fp, std::time::Duration::from_secs(600))? {
                    approve::Decision::Approved => eprintln!("Approved."),
                    d => bail!("not approved ({d:?}); nothing was moved"),
                }
            } else {
                if let Some(n) = first {
                    eprintln!("Only {n} files first, to try. The full plan:");
                }
                confirm_start(&job)?;
            }
            let stop = Arc::new(AtomicBool::new(false));
            let s2 = stop.clone();
            ctrlc::set_handler(move || {
                eprintln!("\nstopping after the current file...");
                s2.store(true, Ordering::Relaxed);
            })?;
            let p = job.progress();
            if p.done > 0 && p.done < p.total {
                eprintln!("Resuming from item {} of {}.", p.done + 1, p.total);
            }
            swytchdrive_core::agent_guard::remember_started(&ctx.data_dir, &job)?;
            loop {
                let r = job.run_first(&ctx.drive(), &ctx.data_dir, &stop, first.map(usize::from), |p| {
                    eprint!("\r{}/{} done, {} failed, {} waiting  {:<60.60}", p.done, p.total, p.failed, p.waiting, p.current);
                });
                let Err(err) = r else { break };
                let Some(limit) = err.downcast_ref::<swytchdrive_core::job::DailyLimit>().filter(|_| wait) else {
                    return Err(err);
                };
                eprintln!("\n{limit}\nWaiting for it (Ctrl-C stops; `swytchdrive move` resumes later too)...");
                // Sleep in short steps so Ctrl-C is answered at once; a minute of slack
                // keeps the first copy after the wait from landing on the window's edge.
                let until = limit.until + 60;
                while !stop.load(Ordering::Relaxed) && std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) < until {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                if stop.load(Ordering::Relaxed) {
                    return Err(err);
                }
                eprintln!("Going on with the move.");
            }
            eprintln!();
            if first.is_some() && !stop.load(Ordering::Relaxed) {
                let p = job.verify(&ctx.drive(), &ctx.data_dir)?;
                let right = job.entries.iter().filter(|e| e.status == Status::Verified && job.trial.contains(&e.item.id)).count();
                for e in job.entries.iter().filter(|e| e.status != Status::Verified && job.trial.contains(&e.item.id)) {
                    println!("  {}: {}", e.path, e.note.as_deref().unwrap_or("not copied"));
                }
                println!("TEST      {right} of {} files are right in {}. Run `swytchdrive move` for the full move; they are not copied again.", p.trial_total, job.dest_email);
                return Ok(());
            }
            let p = job.progress();
            for e in job.entries.iter().filter(|e| e.note.is_some() && !matches!(e.action, Action::Skip(_))).take(20) {
                println!("  {}: {}", e.path, e.note.as_deref().unwrap_or_default());
            }
            println!("{} of {} done. {} failed, {} waiting for approval. Run `swytchdrive move` again to retry.", p.done, p.total, p.failed, p.waiting);
            if p.awaiting_b > 0 {
                println!("WAITING   {} ownership requests need B. Review them with `swytchdrive approve`.", p.awaiting_b);
            }
            if p.access_left > 0 {
                println!("SHARES    {} shares with other people are still missing. Give them with `swytchdrive share-again`.", p.access_left);
            }
            let open = job.open_shares();
            if open > 0 && p.done == p.total {
                println!("ACCESS    B can still read {open} of A's originals through this move's shares. Run `swytchdrive setup` (it enables removing them if Swytchcode offers it), then `swytchdrive move` again.");
            }
        }
        Cmd::Approve => {
            let mut job = Job::load(&ctx.data_dir)?.context("no move yet")?;
            let reqs = job.requests();
            if reqs.is_empty() {
                println!("No requests need your decision.");
                return Ok(());
            }
            let id = Job::review_id(&reqs);
            println!("REQUIRES APPROVAL   OW-{id}   {} exact calls", reqs.len());
            println!("Actor     B · {}", job.dest_email);
            println!("From      A · {}", job.source_email);
            println!("Method    drive.permissions.update");
            println!("Change    role=owner · transferOwnership=true");
            println!("Effect    B becomes owner. A keeps editor access.");
            for (n, r) in reqs.iter().enumerate() {
                println!("OW-{id}-{:03}   {}   {}   {}", n + 1, r.item, r.permission, r.path);
            }
            match ask_tty(&format!("Accept {} ownership requests as B? [y/N] ", reqs.len())) {
                None => bail!("HELD  OW-{id} needs a yes on a terminal. Nothing was accepted"),
                Some(false) => println!("Deferred. Ownership stays in A until B accepts."),
                Some(true) => {
                    let n = job.accept(&id, &ctx.data_dir)?;
                    println!("APPROVE   {n} call-specific decisions recorded. Run `swytchdrive move` to finish them.");
                    println!("No source files deleted. Verification is still required.");
                }
            }
        }
        Cmd::Log { verify: true, .. } => {
            let i = swytchdrive_core::audit::verify(&ctx.data_dir)?;
            println!("{} lines · {} from before the chain · {} unreadable (torn by a crash) · head {}", i.lines, i.before_chain, i.unreadable, i.head.as_deref().unwrap_or("none"));
            if i.cut {
                eprintln!("Lines are missing from the end of the log, or the log was deleted or replaced.");
            }
            if !i.breaks.is_empty() {
                bail!("the chain breaks at line {}: a line was removed, moved or edited", i.breaks.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "));
            }
            if i.cut {
                bail!("the log was cut");
            }
            println!("Chain intact.");
        }
        Cmd::Log { last, csv, jsonl, .. } => {
            let events = swytchdrive_core::audit::read(&ctx.data_dir)?;
            if let Some(path) = jsonl {
                std::fs::write(&path, swytchdrive_core::audit::to_jsonl(&events))?;
                println!("Saved {} redacted events to {path}", events.len());
                return Ok(());
            }
            if let Some(path) = csv {
                std::fs::write(&path, swytchdrive_core::audit::to_csv(&events))?;
                println!("Saved {} redacted events to {path}", events.len());
                return Ok(());
            }
            if events.is_empty() {
                println!("No calls recorded yet.");
            }
            println!("{:<20}  {:<5}  {:<36}  {:<17}  RESULT", "TIME UTC", "ACTOR", "TOOL", "DECISION");
            for e in events.iter().skip(events.len().saturating_sub(last)) {
                let result = match e.code {
                    Some(c) => format!("{} / {c}", e.result),
                    None => e.result.clone(),
                };
                println!("{:<20}  {:<5}  {:<36}  {:<17}  {result}", e.at, e.actor, e.tool, e.decision);
            }
        }
        Cmd::Verify => {
            let mut job = Job::load(&ctx.data_dir)?.context("no job")?;
            job.verify(&ctx.drive(), &ctx.data_dir)?;
            let checked = job.entries.iter().filter(|e| e.status == swytchdrive_core::job::Status::Verified).count();
            let p = job.progress();
            println!("{checked} of {} items verified in {}.", p.total, job.dest_email);
            if p.mismatch > 0 {
                println!("DIFFERENT {} copies do not match their originals. Copy them again with `swytchdrive copy-again`.", p.mismatch);
                for e in job.entries.iter().filter(|e| e.status == swytchdrive_core::job::Status::Mismatch).take(20) {
                    println!("  {}: {}", e.path, e.note.as_deref().unwrap_or_default());
                }
            }
            if p.no_checksum > 0 {
                println!("{} of them are Google Docs, Sheets or other files Drive keeps no checksum for: B has them, same type, owned by B; their content was not compared.", p.no_checksum);
            }
        }
        Cmd::CopyAgain => {
            let mut job = Job::load(&ctx.data_dir)?.context("no job")?;
            let n = job.copy_again(&ctx.data_dir, &[])?;
            println!("{n} files will be copied again. Start with `swytchdrive move`. The copies made before stay in {}; remove them there if you want.", job.dest_email);
        }
        Cmd::RemoveAccess => {
            let mut job = Job::load(&ctx.data_dir)?.context("no job")?;
            let left = job.remove_access(&ctx.drive(), &ctx.data_dir)?;
            if left > 0 {
                bail!("{left} files are still shared with {}. Try again, or remove the access in Google Drive.", job.dest_email);
            }
            println!("{} can no longer read A's originals through this move.", job.dest_email);
        }
        Cmd::Pairs { add } => {
            use swytchdrive_core::pairs::{Book, State};
            let workspace = ctx.workspace().context("No Swytchcode workspace yet. Run `swytchdrive setup` first.")?;
            let mut wrong = 0;
            if let Some(path) = add {
                let text = std::fs::read_to_string(&path).with_context(|| format!("Could not read {path}"))?;
                let (_, r) = Book::add_csv(&ctx.data_dir, &workspace, &text)?;
                println!("{} pairs added, {} were there already.", r.added, r.already);
                for w in &r.wrong {
                    println!("  line {}: {}: {}", w.line, w.why, w.text);
                }
                wrong = r.wrong.len();
            }
            let book = Book::read(&ctx.data_dir, &workspace)?;
            for ((_, from, to), l) in book.active().into_iter().zip(book.progress(&ctx.data_dir)?) {
                let state = match l.state {
                    State::Waiting => "waiting",
                    State::Planned => "planned",
                    State::Partly => "not finished",
                    State::Copied => "not verified yet",
                    State::Problem => "has problems",
                    State::Verified => "verified",
                };
                println!("{state:<17} {:>9}  {from} -> {to}", l.items.map_or("-".into(), |n| n.to_string()));
            }
            if wrong > 0 {
                bail!("{wrong} lines were left out. Correct them and add the file again.");
            }
        }
        Cmd::People => {
            use swytchdrive_core::{drive::Reach, people};
            let job = Job::load(&ctx.data_dir)?.context("no job")?;
            let rows = people::table(&job, &people::listing(&ctx, |_| {})?);
            if rows.is_empty() {
                println!("Nobody else can open the files in this plan.");
            }
            for p in rows {
                let who = match p.reach {
                    Reach::Link => "anyone with the link".to_string(),
                    Reach::Domain => format!("everyone at {}", p.who),
                    _ => p.who,
                };
                println!("{:>8} files  {:9}  {who}", p.files, if p.from == p.to { p.to.role() } else { "mixed" });
            }
        }
        Cmd::ShareAgain => {
            let mut job = Job::load(&ctx.data_dir)?.context("no job")?;
            let left = job.share_again(&ctx.drive(), &ctx.data_dir, &AtomicBool::new(false))?;
            for (path, who, why) in job.access_refused().iter().take(50) {
                println!("  {path}: {who}: {why}");
            }
            if left > 0 {
                bail!("{left} shares are still missing. Run this again, or share those copies in Google Drive.");
            }
            println!("Everyone in the plan has access to the copies.");
        }
        Cmd::Report { verify: Some(file), signer, .. } => {
            let signed: swytchdrive_core::report::Signed = serde_json::from_slice(&std::fs::read(&file)?).context("not a signed report")?;
            let body = swytchdrive_core::report::verify(&signed, signer.flatten().as_deref())?;
            println!("Signatures OK (ML-DSA-65 and Ed25519). Signer {}", signed.signer.line());
            println!("{}", serde_json::to_string_pretty(&body)?);
        }
        Cmd::Report { out: None, signer: Some(_), .. } => {
            println!("{}", swytchdrive_core::report::signer(&*swytchdrive_core::report::device_seed()?).line());
        }
        Cmd::Report { out: Some(out), full: true, seal_to, .. } => {
            let job = Job::load(&ctx.data_dir)?.context("no job")?;
            let json = serde_json::to_vec_pretty(&job)?;
            let data = match seal_to {
                Some(pk) => vault::seal(&pk, &json)?,
                None => json,
            };
            std::fs::write(&out, data)?;
            println!("Wrote {out} (the whole plan, with file names)");
        }
        Cmd::Report { out: Some(out), .. } => {
            let signed = swytchdrive_core::report::sign(&swytchdrive_core::report::body(&ctx.data_dir)?, &*swytchdrive_core::report::device_seed()?)?;
            std::fs::write(&out, serde_json::to_vec_pretty(&signed)?)?;
            println!("Wrote {out}, signed by {}", signed.signer.line());
        }
        Cmd::Report { .. } => bail!("give --out, --verify or --signer"),
        Cmd::Keygen => {
            let r = vault::keygen();
            vault::secret_set("recipient-secret", &r.secret_b64())?;
            println!("{}", r.public);
            eprintln!("Secret key saved in the OS keychain. Share the line above to receive sealed reports.");
        }
        Cmd::Unseal { file } => {
            let secret = vault::secret_get("recipient-secret")?.context("no key; run `swytchdrive keygen` on this machine")?;
            std::io::stdout().write_all(&vault::open(&secret, &std::fs::read(file)?)?)?;
        }
        Cmd::Approvals { how: ApprovalArg::Telegram } => {
            let token = read_stdin_secret("Telegram bot token (from @BotFather, a bot used only for this): ")?;
            approve::Telegram::bind(&token, |line| eprintln!("{line}"))?;
            println!("Approvals on. `swytchdrive move` now waits for Approve on your phone.");
        }
        Cmd::Keys { action: None } => {
            println!("Data key {} · retired keys stay in the keychain so older files open", vault::key_id_hex()?);
        }
        Cmd::Keys { action: Some(_) } => {
            let r = swytchdrive_core::keys::rotate(&ctx.data_dir)?;
            println!("Rotated: data key {} replaces {} · {} state files rewritten", r.current, r.retired, r.rewritten);
            println!("The audit log keeps its lines as written (its chain covers them); they open with the retired key.");
        }
        Cmd::Approvals { how: ApprovalArg::Off } => {
            approve::Telegram::forget()?;
            println!("Approvals off.");
        }
        Cmd::Mcp | Cmd::Objects(_) | Cmd::Errors { .. } => unreachable!("served before opening the context"),
        Cmd::AgentKey { agent: name } => {
            let a = agent::Agent::parse(&name)?;
            vault::secret_set(a.key_name(), &read_stdin_secret("Agent API key: ")?)?;
            println!("Saved (OS keychain, or an encrypted file when SWYTCHDRIVE_PASSPHRASE is set).");
        }
        Cmd::Methods { mail } => {
            let listing = ctx.swy.run(&["list", "methods"])?;
            let mut required = ctx.methods.all();
            if mail {
                required.extend(ctx.methods.mail.all());
            }
            let missing = swytchdrive_core::methods::Methods::missing_from(&required, &listing);
            if missing.is_empty() {
                println!("All {} methods found in local bundles.", required.len());
            } else {
                println!("Not found in `swy list methods`:\n  {}", missing.join("\n  "));
                bail!("Check the fetched bundles and ids in {}", ctx.config_dir.join("methods.toml").display());
            }
        }
        Cmd::Mail(m) => mail_cmd(&ctx, m)?,
        Cmd::Cleanup(c) => cleanup_cmd(&ctx, c)?,
        Cmd::Disconnect { side } => {
            let roles = match side {
                Some(s) => vec![Role::from(s)],
                None => vec![Role::Source, Role::Dest],
            };
            for r in roles {
                ctx.disconnect(r)?;
                println!("{} disconnected.", r.label());
            }
        }
        Cmd::Reset { sign_out } => {
            let done = ctx.start_fresh(sign_out)?;
            if !done.failed.is_empty() {
                bail!("not fully reset; check access and retry: {}", done.failed.join(", "));
            }
            if done.server_kept {
                println!("Swytchcode could not be reached with this sign-in: only this device was reset. Connecting again replaces the old connections.");
            }
            println!("Both Google accounts disconnected{}. Files in Google were not touched.",
                if sign_out { ", signed out of Swytchcode" } else { "" });
        }
    }
    Ok(())
}
