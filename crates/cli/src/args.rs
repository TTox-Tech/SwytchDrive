//! What can be typed on the command line.
use super::*;

#[derive(Parser)]
#[command(name = "swytchdrive", version, about = "SwytchDrive by TTox.Tech: move your Google Drive to another account, every step governed by Swytchcode")]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Side {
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
pub(crate) enum Cmd {
    /// One-time setup: private Swytchcode project + SwytchDrive policy pack.
    Setup {
        /// The installed pack differs from this version's (older or edited): back it up under
        /// integrations/backups/ and install this version's pack.
        #[arg(long)]
        replace_pack: bool,
        /// The Swytchcode workspace to use, when your account has several.
        #[arg(long, value_name = "NAME")]
        workspace: Option<String>,
        /// Make that workspace if your account does not have it.
        #[arg(long, requires = "workspace")]
        create: bool,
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
    /// Preview: bring archived Daytona v0 sandboxes to the new Daytona. One plan and one approval
    /// for all of them. Every import is checked by Swytchcode policy first. Nothing is deleted.
    #[command(subcommand)]
    Daytona(DaytonaCmd),
}

#[derive(Subcommand)]
pub(crate) enum DaytonaCmd {
    /// Install the Swytchcode provider and rule pack that check every import. Run once.
    Setup,
    /// Save a Daytona API key in the OS keychain (read from stdin), or --forget it. It needs
    /// read:sandboxes and write:sandboxes in the organization's default project, nothing more.
    Key { #[arg(long)] forget: bool },
    /// List every v0 sandbox and whether it can be imported. Read-only.
    Scan,
    /// Show what an import would carry over and what not, and print the plan hash to approve.
    Plan {
        /// Only these v0 sandbox ids. Default: all.
        #[arg(long = "select")]
        select: Vec<String>,
    },
    /// Import what the plan lists, one at a time: import, check, stop. --approve must be the plan
    /// hash from `daytona plan`. Ctrl-C stops safely; run it again to go on.
    Import {
        #[arg(long)]
        approve: String,
        /// Leave the new sandboxes running after the check. Daytona bills running sandboxes.
        #[arg(long)]
        keep_running: bool,
    },
    /// Check the imported sandboxes again and finish checks that were cut short.
    Verify { #[arg(long)] plan: Option<String> },
    /// Show what is done and what is left to do by hand, and write it to a signed file with --out
    /// (check that with `swytchdrive report --verify FILE`).
    Report { #[arg(long)] plan: Option<String>, #[arg(long)] out: Option<std::path::PathBuf> },
    /// Ask the installed policies whether this import would be allowed now. Sends nothing.
    Explain {
        v0_id: String,
        /// The plan hash. Default: the latest plan.
        #[arg(long)]
        plan: Option<String>,
        /// Ask about a forced import, which would make a duplicate. Always refused.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
pub(crate) enum ObjCmd {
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
pub(crate) enum CleanupCmd {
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
pub(crate) enum MailCmd {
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
pub(crate) enum FoundArg {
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
pub(crate) enum ApprovalArg {
    Telegram,
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ModeArg {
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

pub(crate) fn parse_method(s: &str) -> Result<(String, ModeArg), String> {
    let (id, m) = s.split_once('=').ok_or("use <id>=copy or <id>=transfer")?;
    let m = ModeArg::from_str(m, true)?;
    Ok((id.to_string(), m))
}
