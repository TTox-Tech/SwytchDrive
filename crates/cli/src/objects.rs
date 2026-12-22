//! `swytchdrive objects`: copies between object storage places.
use super::*;

pub(crate) fn objects(c: ObjCmd) -> Result<()> {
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
