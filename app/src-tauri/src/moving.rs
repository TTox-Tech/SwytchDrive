// The move: start, stop, verify, what is left to do, and its page.
use super::*;

/// Start (or resume) the move in the background. Progress arrives as "progress" events. With
/// `first`, only that many files are copied and checked, before the full move (F-209).
#[tauri::command]
pub(crate) fn start_move(plan: String, first: Option<usize>, app: tauri::AppHandle, state: State<'_, AppState>) -> R<()> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("already running".into());
    }
    state.stop.store(false, Ordering::SeqCst);
    let (stop, running) = (state.stop.clone(), state.running.clone());
    std::thread::spawn(move || {
        let result = (|| -> anyhow::Result<Job> {
            let c = Ctx::open()?;
            let mut job = Job::load(&c.data_dir)?.ok_or_else(|| anyhow::anyhow!("no plan saved"))?;
            if plan != job.id {
                anyhow::bail!("Drive plan changed. Reopen Move and review the current plan.");
            }
            if let Some(tg) = swytchdrive_core::approve::Telegram::load()? {
                let mut p = job.progress();
                let fp = swytchdrive_core::approve::fingerprint(&job);
                p.current = format!("Waiting for Approve on Telegram (plan {fp})");
                let _ = app.emit("progress", &p);
                let only = first.map(|n| format!("Only {n} files first, to try. ")).unwrap_or_default();
                let summary = format!("SwytchDrive move request. {only}{}", swytchdrive_core::approve::describe(&job));
                match tg.ask(&summary, &fp, std::time::Duration::from_secs(600))? {
                    swytchdrive_core::approve::Decision::Approved => {}
                    d => anyhow::bail!("not approved ({d:?}); nothing was moved"),
                }
            }
            // The next agent request is compared with this plan (SE-6).
            swytchdrive_core::agent_guard::remember_started(&c.data_dir, &job)?;
            let first = first.map(|n| n.clamp(1, 100));
            job.run_first(&c.drive(), &c.data_dir, &stop, first, |p| {
                let _ = app.emit("progress", p);
            })?;
            if first.is_some() && !stop.load(Ordering::SeqCst) {
                job.verify(&c.drive(), &c.data_dir)?;
            }
            Ok(job)
        })();
        running.store(false, Ordering::SeqCst);
        let _ = match result {
            Ok(job) => {
                let notes: Vec<String> = job.entries.iter().filter_map(|x| x.note.as_ref().map(|n| format!("{}: {n}", x.path))).take(50).collect();
                app.emit("finished", serde_json::json!({ "progress": job.progress(), "notes": notes }))
            }
            // At Google's daily copy limit the window says when it can go on, and starts again
            // by itself then if it is still open.
            Err(err) => match err.downcast_ref::<swytchdrive_core::job::DailyLimit>() {
                Some(limit) => app.emit("paused-until", serde_json::json!({ "until": limit.until, "message": swytchdrive_core::errors::explain_in_window(&format!("{err:#}")) })),
                None => app.emit("failed", e(format!("{err:#}"))),
            },
        };
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn stop_move(state: State<'_, AppState>) {
    state.stop.store(true, Ordering::SeqCst);
}

/// Check B against the job. Read the outcome with `job_view`.
#[tauri::command]
pub(crate) async fn verify() -> R<()> {
    blocking(move || {
        let c = ctx()?;
        let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
        job.verify(&c.drive(), &c.data_dir).map_err(e)?;
        Ok(())
    })
    .await
}

/// Plan another copy of the files Verify refused. `start_move` then makes them.
#[tauri::command]
pub(crate) async fn copy_again(ids: Vec<String>, app: tauri::AppHandle) -> R<usize> {
    blocking(move || {
        if app.state::<AppState>().running.load(Ordering::SeqCst) {
            return Err("Wait for the current run to stop.".into());
        }
        let c = ctx()?;
        Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?.copy_again(&c.data_dir, &ids).map_err(e)
    })
    .await
}

/// Take back the read access this move gave the destination, finished or not. Returns how many
/// shares are still there.
#[tauri::command]
pub(crate) async fn remove_access(app: tauri::AppHandle) -> R<usize> {
    blocking(move || {
        if app.state::<AppState>().running.load(Ordering::SeqCst) {
            return Err("Pause the move first.".into());
        }
        let c = ctx()?;
        Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?.remove_access(&c.drive(), &c.data_dir).map_err(e)
    })
    .await
}

/// Who can open the files the saved plan copies. At most one listing of A per scan (F-212).
#[tauri::command]
pub(crate) async fn share_people() -> R<Vec<swytchdrive_core::people::Person>> {
    blocking(move || {
        let c = ctx()?;
        let job = Job::view(&c.data_dir).map_err(e)?.ok_or("Build a plan first.")?;
        Ok(swytchdrive_core::people::table(&job, &swytchdrive_core::people::listing(&c, |_| {}).map_err(e)?))
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Refused {
    path: String,
    who: String,
    why: String,
}

/// Give people the planned access the move did not get to, and say who is still without it.
#[tauri::command]
pub(crate) async fn share_again(app: tauri::AppHandle) -> R<Vec<Refused>> {
    blocking(move || {
        if app.state::<AppState>().running.load(Ordering::SeqCst) {
            return Err("Pause the move first.".into());
        }
        let c = ctx()?;
        let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
        job.share_again(&c.drive(), &c.data_dir, &std::sync::atomic::AtomicBool::new(false)).map_err(e)?;
        Ok(job.access_refused().into_iter().take(200).map(|(path, who, why)| Refused { path, who, why }).collect())
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct GroupView {
    name: String,
    id: String,
    method: &'static str,
    items: usize,
    size: String,
    transfer: usize,
    copy: usize,
    skipped: usize,
    verified: usize,
    failed: usize,
    waiting: usize,
    mismatch: usize,
    unhashed: usize,
}

impl From<summary::Group> for GroupView {
    fn from(g: summary::Group) -> Self {
        GroupView {
            method: g.method(),
            size: human_bytes(g.bytes),
            name: g.name,
            id: g.id,
            items: g.items,
            transfer: g.transfer,
            copy: g.copy,
            skipped: g.skipped,
            verified: g.verified,
            failed: g.failed,
            waiting: g.waiting,
            mismatch: g.mismatch,
            unhashed: g.unhashed,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Row {
    id: String,
    path: String,
    action: &'static str,
    status: Status,
    note: Option<String>,
    size: String,
    checksum: bool,
}

#[derive(Serialize)]
pub(crate) struct JobView {
    id: String,
    source: String,
    dest: String,
    progress: swytchdrive_core::job::Progress,
    /// A copy actually began and stopped part way. Only then does the app open on Move.
    resumable: bool,
    /// When it last did something, and whether it names the account that ran it.
    at: String,
    recorded: bool,
    groups: Vec<GroupView>,
    /// Rows matching the filter, before paging.
    matched: usize,
    rows: Vec<Row>,
}

pub(crate) fn action_name(a: &Action) -> &'static str {
    match a {
        Action::Folder => "folder",
        Action::Transfer => "transfer",
        Action::Copy => "copy",
        Action::Shortcut => "shortcut",
        Action::Skip(_) => "skip",
    }
}

/// The Gmail move that is planned or under way, as a line in the list of moves, once it began.
#[tauri::command]
pub(crate) async fn mail_line() -> R<Option<swytchdrive_core::history::Past>> {
    use swytchdrive_core::mail::MailJob;
    blocking(|| {
        let dir = ctx()?.data_dir;
        let job = MailJob::load(&dir).map_err(e)?.filter(|j| j.begun());
        Ok(job.map(|j| swytchdrive_core::history::Past::of_mail(&j, MailJob::last_at(&dir))))
    })
    .await
}

/// Earlier moves of the Swytchcode account in use, newest first.
#[tauri::command]
pub(crate) async fn past_moves() -> R<Vec<swytchdrive_core::history::Past>> {
    blocking(|| Ok(swytchdrive_core::history::list(&ctx()?.data_dir))).await
}

/// Take an unfinished earlier move up again.
#[tauri::command]
pub(crate) async fn resume_past(id: String) -> R<()> {
    blocking(move || swytchdrive_core::history::resume(&ctx()?.data_dir, &id).map_err(e)).await
}

/// Keep the rows a screen asked for: all, failed, waiting, done or skipped, plus a text search.
pub(crate) fn row_matches(x: &swytchdrive_core::job::Entry, filter: &str, query: &str, trial: &[String]) -> bool {
    let f = match filter {
        "failed" => x.status == Status::Failed,
        "waiting" => x.status == Status::Waiting,
        "unchecked" => x.status == Status::Placed,
        "mismatch" => x.status == Status::Mismatch,
        "done" => matches!(x.status, Status::Placed | Status::Verified),
        "skipped" => x.status == Status::Skipped,
        "trial" => trial.contains(&x.item.id),
        _ => true,
    };
    f && (query.is_empty() || x.path.to_lowercase().contains(&query.to_lowercase()) || x.item.id == query)
}

/// The saved job, one page of its items at a time. Folders are left out of the rows.
#[tauri::command]
pub(crate) async fn job_view(filter: String, query: String, offset: usize, limit: usize, past: Option<String>) -> R<Option<JobView>> {
    blocking(move || {
        let c = ctx()?;
        let job = match past {
            Some(id) => swytchdrive_core::history::open(&c.data_dir, &id).map(|j| Some(j.into())),
            None => Job::view(&c.data_dir),
        };
        let Some(job) = job.map_err(e)? else { return Ok(None) };
        let line = swytchdrive_core::history::Past::of(&job);
        let hits: Vec<_> = job.entries.iter().filter(|x| x.action != Action::Folder && row_matches(x, &filter, &query, &job.trial)).collect();
        let rows = hits
            .iter()
            .skip(offset)
            .take(limit.min(500))
            .map(|x| Row {
                id: x.item.id.clone(),
                path: x.path.clone(),
                action: action_name(&x.action),
                status: x.status,
                // Only a failure is an error; other notes are remarks.
                note: x.note.as_deref().map(|n| if x.status == Status::Failed { swytchdrive_core::errors::explain(n) } else { n.into() }),
                size: human_bytes(x.item.bytes),
                checksum: x.item.md5.is_some(),
            })
            .collect();
        Ok(Some(JobView {
            groups: summary::of_job(&job).into_iter().map(Into::into).collect(),
            progress: job.progress(),
            resumable: line.resumable,
            at: line.at,
            recorded: line.recorded,
            matched: hits.len(),
            rows,
            id: job.id.clone(),
            source: job.source_email.clone(),
            dest: job.dest_email.clone(),
        }))
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Review {
    id: String,
    actor: String,
    source: String,
    rows: Vec<ReviewRow>,
}

#[derive(Serialize)]
pub(crate) struct ReviewRow {
    item: String,
    path: String,
}

/// Ownership requests waiting for B: the exact list B reviews, and its id.
#[tauri::command]
pub(crate) async fn ownership_review() -> R<Option<Review>> {
    blocking(move || {
        let c = ctx()?;
        let Some(job) = Job::view(&c.data_dir).map_err(e)? else { return Ok(None) };
        let reqs = job.requests();
        if reqs.is_empty() {
            return Ok(None);
        }
        Ok(Some(Review {
            id: Job::review_id(&reqs),
            actor: job.dest_email.clone(),
            source: job.source_email.clone(),
            rows: reqs.into_iter().map(|r| ReviewRow { item: r.item, path: r.path }).collect(),
        }))
    })
    .await
}

/// B accepts the list it reviewed. Refused if the list changed since.
#[tauri::command]
pub(crate) async fn accept_ownership(review: String, app: tauri::AppHandle) -> R<usize> {
    blocking(move || {
        let state = app.state::<AppState>();
        if state.running.load(Ordering::SeqCst) {
            return Err("Wait for the current run to stop.".into());
        }
        let c = ctx()?;
        let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
        job.accept(&review, &c.data_dir).map_err(e)
    })
    .await
}
