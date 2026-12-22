//! `swytchdrive mail`.
use super::*;

pub(crate) fn mail_cmd(ctx: &Ctx, m: MailCmd) -> Result<()> {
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
            println!("A  {}  ->  B  {}", short_addresses(&a), short_addresses(&b));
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
                println!("UNSURE    {} messages were sent but the answer was lost. Look for them in {}, then run `swytchdrive mail settle --found there|missing|skip`.", p.unsure, short_addresses(&job.dest_email));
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
                println!("{} -> {}: {} of {} imported, {} verified, {} failed", short_addresses(&job.source_email), short_addresses(&job.dest_email), p.done, p.total, p.verified, p.failed);
            }
        },
    }
    Ok(())
}
