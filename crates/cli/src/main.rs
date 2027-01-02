//! swytchdrive: the command-line face of SwytchDrive (Linux and Windows).

mod args;
mod cleanup;
mod mail;
mod daytona;
mod objects;
use args::*;
use cleanup::cleanup_cmd;
use mail::mail_cmd;
use daytona::daytona;
use objects::objects;
use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::io::{BufRead, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use swytchdrive_core::redact::short_addresses;
use swytchdrive_core::{
    agent, approve, drive::{About, Item, Role, Storage}, human_bytes, job::{Job, Status}, objects_gate, plan::{Action, Mode, Plan}, summary, vault, Ctx,
};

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
            eprintln!("error: {}", short_addresses(&format!("{e:#}")));
            std::process::exit(1);
        }
        return;
    }
    let r = run(Cli::parse());
    calls_note();
    if let Err(e) = r {
        let msg = swytchdrive_core::errors::explain(&format!("{e:#}"));
        swytchdrive_core::applog::error(format!("{} failed: {msg}", args.get(1).map(String::as_str).unwrap_or("command")));
        eprintln!("error: {}", short_addresses(&msg));
        std::process::exit(1);
    }
}

fn errors(code: Option<&str>) -> Result<()> {
    let want = code.map(|c| c.trim().to_ascii_uppercase());
    let list: Vec<_> = swytchdrive_core::errors::all().filter(|e| want.as_deref().is_none_or(|w| e.code == w)).collect();
    anyhow::ensure!(!list.is_empty(), "No error code {}. Run `swytchdrive errors` for the list.", code.unwrap_or_default());
    for e in list {
        println!("{}  {}\n       {}", e.code, e.title, e.fix);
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
fn print_plan(p: &swytchdrive_core::draft::Prepared) {
    let (plan, fit) = (&p.plan, &p.fit);
    let quota = |x: &Storage| match x.limit {
        Some(l) => format!("{} used / {}", human_bytes(x.usage), human_bytes(l)),
        None => format!("{} used", human_bytes(x.usage)),
    };
    println!("DRY RUN");
    println!("A  {:<40} {:>24}", short_addresses(&p.source.email), quota(&p.storage.0));
    println!("B  {:<40} {:>24}", short_addresses(&p.dest.email), quota(&p.storage.1));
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

/// Ask on the controlling terminal, never stdin. None = no terminal. Only "y" or "yes" is a yes.
fn ask_tty(text: &str) -> Option<bool> {
    let mut tty = std::fs::OpenOptions::new().read(true).write(true).open(if cfg!(windows) { "CONIN$" } else { "/dev/tty" }).ok()?;
    write!(tty, "{text}").ok()?;
    tty.flush().ok()?;
    let mut answer = String::new();
    std::io::BufReader::new(&mut tty).read_line(&mut answer).ok()?;
    Some(matches!(answer.trim(), "y" | "Y" | "yes"))
}

fn show(role: Role, about: &About) {
    let full = about.storage();
    let free = full.free().map(human_bytes).unwrap_or_else(|| "unlimited".into());
    println!(
        "{}: {}\n  {} · used {} (Drive {}, trash {}) · free {}",
        role.label(),
        short_addresses(&about.account().email),
        full.plan_label(),
        human_bytes(full.usage),
        human_bytes(full.usage_in_drive),
        human_bytes(full.usage_in_trash),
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
    if let Cmd::Daytona(c) = cli.cmd {
        return daytona(c);
    }
    if let Cmd::Errors { code } = &cli.cmd {
        return errors(code.as_deref());
    }
    let ctx = Ctx::open()?;
    match cli.cmd {
        Cmd::Setup { replace_pack, workspace, create } => {
            if replace_pack {
                if let Some(b) = ctx.replace_pack()? {
                    println!("Old policy pack kept at {}", b.display());
                }
            }
            ctx.setup(workspace.as_deref(), create).map_err(|e| if e.to_string().contains("policy pack differs") {
                anyhow!("{e} To keep a backup and install this version's pack: swytchdrive setup --replace-pack")
            } else { e })?;
            println!("Ready. Swytchcode project: {}", ctx.swy.project.display());
            println!("Policy pack installed. Validate it with: swy policy validate (in that folder)");
        }
        Cmd::Login => {
            if let Some(who) = ctx.swy.session() {
                println!("Signed in to Swytchcode as {}.", short_addresses(&who));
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
                    println!("Signed in to Swytchcode as {}.", short_addresses(&who));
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
            println!("{}\nspec {}", short_addresses(&shown.summary()), shown.fingerprint());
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
                match d.about(role) {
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
                println!("From spec {}\nPlan hash {hash}", short_addresses(&spec.summary()));
                println!("Copy it with: swytchdrive objects copy {} --approve {hash}", path.display());
                return Ok(());
            }
            let (job, p) = swytchdrive_core::draft::from_spec(&ctx, &spec)?;
            print_plan(&p);
            println!("From spec {}\nPlan {} bound to spec {}", short_addresses(&spec.summary()), job.id, spec.fingerprint());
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
            print_plan(&p);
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
                eprintln!("\n{}\nWaiting for it (Ctrl-C stops; `swytchdrive move` resumes later too)...", short_addresses(&limit.to_string()));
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
                println!("TEST      {right} of {} files are right in {}. Run `swytchdrive move` for the full move; they are not copied again.", p.trial_total, short_addresses(&job.dest_email));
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
            println!("{checked} of {} items verified in {}.", p.total, short_addresses(&job.dest_email));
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
            println!("{n} files will be copied again. Start with `swytchdrive move`. The copies made before stay in {}; remove them there if you want.", short_addresses(&job.dest_email));
        }
        Cmd::RemoveAccess => {
            let mut job = Job::load(&ctx.data_dir)?.context("no job")?;
            let left = job.remove_access(&ctx.drive(), &ctx.data_dir)?;
            if left > 0 {
                bail!("{left} files are still shared with {}. Try again, or remove the access in Google Drive.", job.dest_email);
            }
            println!("{} can no longer read A's originals through this move.", short_addresses(&job.dest_email));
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
        Cmd::Mcp | Cmd::Objects(_) | Cmd::Daytona(_) | Cmd::Errors { .. } => unreachable!("served before opening the context"),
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
