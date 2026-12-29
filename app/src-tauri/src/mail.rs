// The Gmail move.
use super::*;

#[derive(Serialize)]
pub(crate) struct Mailbox {
    email: String,
    total: u64,
}

#[derive(Serialize)]
pub(crate) struct Mailboxes {
    source: Option<Mailbox>,
    dest: Option<Mailbox>,
}

/// Which Gmail mailboxes are connected. A mailbox that can't be read shows as not connected.
#[tauri::command]
pub(crate) async fn mail_accounts() -> R<Mailboxes> {
    blocking(move || {
        let c = ctx()?;
        let m = c.mail();
        let get = |r| m.profile(r).ok().map(|(email, total)| Mailbox { email, total });
        Ok(Mailboxes { source: get(Role::Source), dest: get(Role::Dest) })
    })
    .await
}

/// Enable Gmail and request a single browser handoff.
#[tauri::command]
pub(crate) async fn mail_connect(account: String) -> R<Option<String>> {
    blocking(move || {
        let c = ctx()?;
        c.setup_mail().map_err(e)?;
        let link = c.connect_mail_link(role(&account)?).map_err(e)?;
        browser_handoff(link, manual_provider_login(), swytchdrive_core::open_in_browser)
    })
    .await
}

#[tauri::command]
pub(crate) async fn mail_confirm(account: String, email: String) -> R<Mailbox> {
    blocking(move || {
        let (email, total) = ctx()?.confirm_mail(role(&account)?, &email).map_err(e)?;
        Ok(Mailbox { email, total })
    })
    .await
}

#[derive(Serialize, Clone)]
pub(crate) struct MailView {
    id: String,
    source: String,
    dest: String,
    query: String,
    progress: swytchdrive_core::mail::MailProgress,
    /// Failed messages: Gmail id and why. No subjects or senders.
    notes: Vec<(String, String)>,
    /// Sent, answer lost: Gmail id in the old mailbox and the Message-ID to search for, if any.
    unsure: Vec<(String, Option<String>)>,
}

pub(crate) fn mail_view(j: &swytchdrive_core::mail::MailJob) -> MailView {
    MailView {
        id: j.id.clone(),
        source: j.source_email.clone(),
        dest: j.dest_email.clone(),
        query: j.query.clone(),
        progress: j.progress(),
        notes: j.entries.iter().filter_map(|x| Some((x.id.clone(), x.note.clone()?))).filter(|x| !j.unsure().any(|u| u.id == x.0)).take(50).collect(),
        unsure: j.unsure().take(50).map(|x| (x.id.clone(), x.message_id.clone())).collect(),
    }
}

/// The person looked for unsure messages in the new mailbox: there, missing or skip.
#[tauri::command]
pub(crate) async fn mail_settle(ids: Vec<String>, found: swytchdrive_core::mail::Found, app: tauri::AppHandle) -> R<MailView> {
    blocking(move || {
        if app.state::<AppState>().running.load(Ordering::SeqCst) {
            return Err("Wait for the current run to stop.".into());
        }
        let c = ctx()?;
        let mut job = swytchdrive_core::mail::MailJob::load(&c.data_dir).map_err(e)?.ok_or("no mail move yet")?;
        job.answer(&c.data_dir, &ids, found).map_err(e)?;
        Ok(mail_view(&job))
    })
    .await
}

/// List the messages in A to move (read-only) and save the plan.
#[tauri::command]
pub(crate) async fn mail_plan(query: String, app: tauri::AppHandle) -> R<MailView> {
    blocking(move || {
        let state = app.state::<AppState>();
        use swytchdrive_core::mail::MailJob;
        if state.running.load(Ordering::SeqCst) {
            return Err("Wait for the current run to stop.".into());
        }
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        if let Some(old) = MailJob::load(&c.data_dir).map_err(e)? {
            if old.half_done() {
                return Err("A mail move is half done. Resume it before planning a new one.".into());
            }
        }
        let m = c.mail();
        let (a, _) = m.profile(Role::Source).map_err(e)?;
        let (b, _) = m.profile(Role::Dest).map_err(e)?;
        if a.eq_ignore_ascii_case(&b) {
            return Err("Source and destination are the same mailbox.".into());
        }
        let mut job = MailJob::new(m.list(&query).map_err(e)?, &query, &a, &b);
        job.account = swytchdrive_core::history::current(&c.data_dir);
        job.save(&c.data_dir).map_err(e)?;
        Ok(mail_view(&job))
    })
    .await
}

#[tauri::command]
pub(crate) async fn mail_status() -> R<Option<MailView>> {
    blocking(move || {
        let c = ctx()?;
        Ok(swytchdrive_core::mail::MailJob::load(&c.data_dir).map_err(e)?.as_ref().map(mail_view))
    })
    .await
}

/// Run the mail move in the background. Events: mail-progress, mail-finished, mail-failed.
#[tauri::command]
pub(crate) fn mail_start(plan: String, app: tauri::AppHandle, state: State<'_, AppState>) -> R<()> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("already running".into());
    }
    state.stop.store(false, Ordering::SeqCst);
    let (stop, running) = (state.stop.clone(), state.running.clone());
    std::thread::spawn(move || {
        let result = (|| -> anyhow::Result<swytchdrive_core::mail::MailJob> {
            let c = Ctx::open()?;
            let mut job = swytchdrive_core::mail::MailJob::load(&c.data_dir)?.ok_or_else(|| anyhow::anyhow!("no mail plan saved"))?;
            if job.id != plan {
                anyhow::bail!("The mail plan changed. Reopen Gmail and review the new plan.");
            }
            job.run(&c.mail(), &c.data_dir, &stop, |p| {
                let _ = app.emit("mail-progress", p);
            })?;
            Ok(job)
        })();
        running.store(false, Ordering::SeqCst);
        let _ = match result {
            Ok(job) => app.emit("mail-finished", mail_view(&job)),
            Err(err) => app.emit("mail-failed", e(format!("{err:#}"))),
        };
    });
    Ok(())
}

#[tauri::command]
pub(crate) async fn mail_verify(app: tauri::AppHandle) -> R<MailView> {
    blocking(move || {
        let state = app.state::<AppState>();
        if state.running.load(Ordering::SeqCst) {
            return Err("Wait for the current run to stop.".into());
        }
        let c = ctx()?;
        let mut job = swytchdrive_core::mail::MailJob::load(&c.data_dir).map_err(e)?.ok_or("no mail move yet")?;
        job.verify(&c.mail(), &c.data_dir).map_err(e)?;
        Ok(mail_view(&job))
    })
    .await
}
