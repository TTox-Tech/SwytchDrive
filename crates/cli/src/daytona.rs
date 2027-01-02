//! `swytchdrive daytona`: archived Daytona v0 sandboxes to the new Daytona.
use super::*;
use swytchdrive_core::daytona::{self as dt, api, Entry, Plan, Status as State};

pub(crate) fn daytona(c: DaytonaCmd) -> Result<()> {
    let ctx = Ctx::open()?;
    let data = &ctx.data_dir;
    let stop = Arc::new(AtomicBool::new(false));
    let client = || -> Result<api::Client> {
        let s2 = stop.clone();
        ctrlc::set_handler(move || {
            eprintln!("\nstopping after this step...");
            s2.store(true, Ordering::SeqCst);
        })?;
        api::Client::open(stop.clone())
    };
    let gate = || dt::SwyGate::new(ctx.daytona_swy());
    match c {
        DaytonaCmd::Setup => {
            let swy = ctx.daytona_swy();
            dt::setup(&swy)?;
            println!("Ready. Swytchcode project: {}", swy.project.display());
            println!("Next: swytchdrive daytona key, then swytchdrive daytona plan");
        }
        DaytonaCmd::Key { forget: true } => {
            api::forget_key()?;
            println!("The Daytona key is removed from the keychain. To make it useless, revoke it on the Daytona dashboard.");
        }
        DaytonaCmd::Key { forget: false } => {
            api::save_key(&read_stdin_secret("Daytona API key: ")?)?;
            println!("Daytona key saved in the keychain.");
        }
        DaytonaCmd::Scan => {
            dt::Gate::allow(&mut gate()?, &dt::Step::Scan)?;
            let all = client()?.list()?;
            for s in &all {
                let state = match &s.imported_sandbox_id {
                    Some(id) => format!("imported as {id}"),
                    None if s.importable => "can be imported".into(),
                    None => format!("not now: {}", s.reason.as_deref().unwrap_or(&s.status)),
                };
                println!("{:<38} {:<24} {:<10} {} CPU, {} GiB, disk {} GiB  {}", s.v0_id.escape_debug(), s.name.escape_debug().to_string(), s.status.escape_debug(), s.cpu, s.memory_gib, s.disk_gib, state.escape_debug());
            }
            println!("{} sandboxes, {} can be imported.", all.len(), all.iter().filter(|s| s.importable && s.imported_sandbox_id.is_none()).count());
        }
        DaytonaCmd::Plan { select } => {
            let mut gate = gate()?;
            let plan = Plan::make(&client()?, &mut gate, &select, |n, all| eprint!("\rreading {n} of {all}"))?;
            eprintln!();
            let hash = dt::keep(data, &plan)?;
            for e in &plan.entries {
                let s = &e.sandbox;
                match &e.skip {
                    Some(why) => println!("  leave   {} ({}): {}", s.name.escape_debug(), s.v0_id.escape_debug(), why.escape_debug()),
                    None => {
                        println!("  import  {} ({}), backup of {}", s.name.escape_debug(), s.v0_id, s.last_backup_at.as_deref().unwrap_or("unknown time").escape_debug());
                        lines(&e.notes);
                    }
                }
            }
            println!("For every sandbox:");
            lines(dt::GENERAL_NOTES);
            println!("{} to import, {} left out. Nothing changed yet.", plan.to_import(), plan.entries.len() - plan.to_import());
            println!("Plan hash {hash}");
            if plan.to_import() > 0 {
                println!("Import it with: swytchdrive daytona import --approve {hash}");
            }
        }
        DaytonaCmd::Import { approve, keep_running } => {
            let opts = dt::Options { keep_running, ..Default::default() };
            let mut gate = gate()?;
            let plan = dt::import(data, &approve, &client()?, &mut gate, &opts, tell)?;
            finish(&plan, stop.load(Ordering::SeqCst))?;
        }
        DaytonaCmd::Verify { plan } => {
            let mut gate = gate()?;
            let plan = dt::verify(data, plan.as_deref(), &client()?, &mut gate, &Default::default(), tell)?;
            finish(&plan, stop.load(Ordering::SeqCst))?;
        }
        DaytonaCmd::Report { plan, out } => {
            let (hash, plan) = dt::load(data, plan.as_deref())?;
            for e in &plan.entries {
                tell(e);
                lines(&dt::by_hand(e));
            }
            summary_line(&plan);
            if let Some(out) = out {
                let signed = swytchdrive_core::report::sign(&dt::report(data, &hash, &plan)?, &*swytchdrive_core::report::device_seed()?)?;
                std::fs::write(&out, serde_json::to_vec_pretty(&signed)?)?;
                println!("Wrote {}, signed by {}", out.display(), signed.signer.line());
            }
        }
        DaytonaCmd::Explain { v0_id, plan, force } => {
            let (hash, _) = dt::load(data, plan.as_deref())?;
            dt::explain(&ctx.daytona_swy(), &v0_id, &hash, force)?;
            println!("Swytchcode would allow this import now.");
        }
    }
    Ok(())
}

fn lines<T: AsRef<str>>(all: &[T]) {
    for l in all {
        println!("          - {}", l.as_ref().escape_debug());
    }
}

/// One sandbox's state, as it is reached.
fn tell(e: &Entry) {
    let p = &e.progress;
    let word = match p.status {
        State::Planned | State::Asked => "waiting",
        State::Imported => "starting",
        State::Verified => "ok",
        State::Failed => "FAILED",
        State::Skipped => "left",
    };
    let id = p.sandbox_id.as_deref().map(|id| format!(" -> {id}")).unwrap_or_default();
    let why = p.error.as_ref().or(e.skip.as_ref()).map(|w| format!(": {}", w.escape_debug())).unwrap_or_default();
    println!("{word:<8} {} ({}){id}{}{why}", e.sandbox.name.escape_debug(), e.sandbox.v0_id.escape_debug(), if p.stopped { ", stopped" } else { "" });
}

fn summary_line(p: &Plan) {
    let waiting = p.count(State::Planned) + p.count(State::Asked);
    println!("{} of {} imported and checked. {} starting, {} failed, {waiting} waiting, {} left out.", p.count(State::Verified), p.to_import(), p.count(State::Imported), p.count(State::Failed), p.count(State::Skipped));
}

fn finish(p: &Plan, stopped: bool) -> Result<()> {
    summary_line(p);
    if stopped {
        println!("Stopped. Run the same command again to go on.");
    }
    println!("What is left to do by hand: swytchdrive daytona report");
    if p.count(State::Failed) > 0 {
        bail!("{} of {} sandboxes failed. Run the same command again to retry.", p.count(State::Failed), p.to_import());
    }
    Ok(())
}
