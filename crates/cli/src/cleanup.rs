//! `swytchdrive cleanup`.
use super::*;

pub(crate) fn cleanup_cmd(ctx: &Ctx, c: CleanupCmd) -> Result<()> {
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
