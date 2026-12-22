// Cleanup of A: optional, off by default.
use super::*;

#[derive(Serialize)]
pub(crate) struct CleanupInfo {
    enabled: bool,
    trashed: usize,
    kept: usize,
    source: String,
    dest: String,
    groups: Vec<swytchdrive_core::cleanup::Group>,
}

#[tauri::command]
pub(crate) async fn cleanup_info() -> R<Option<CleanupInfo>> {
    blocking(move || {
        let c = ctx()?;
        let Some(job) = Job::view(&c.data_dir).map_err(e)? else { return Ok(None) };
        Ok(Some(CleanupInfo {
            enabled: swytchdrive_core::cleanup::enabled(&c.config_dir),
            trashed: job.trashed.len(),
            kept: job.kept.len(),
            groups: job.cleanup_groups(),
            source: job.source_email.clone(),
            dest: job.dest_email.clone(),
        }))
    })
    .await
}

#[tauri::command]
pub(crate) async fn cleanup_enable(on: bool) -> R<()> {
    blocking(move || {
        swytchdrive_core::cleanup::set_enabled(&ctx()?.config_dir, on).map_err(e)
    })
    .await
}

/// Keep a reviewed group's originals in A.
#[tauri::command]
pub(crate) async fn cleanup_keep(review: String) -> R<usize> {
    blocking(move || {
        let c = ctx()?;
        let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
        job.keep_group(&review, &c.data_dir).map_err(e)
    })
    .await
}

/// Trash a reviewed group's originals in A, rechecking each file first. `stop_move` pauses it.
#[tauri::command]
pub(crate) async fn cleanup_trash(review: String, app: tauri::AppHandle) -> R<swytchdrive_core::cleanup::Report> {
    blocking(move || {
        let state = app.state::<AppState>();
        if state.running.swap(true, Ordering::SeqCst) {
            return Err("Wait for the current run to stop.".into());
        }
        state.stop.store(false, Ordering::SeqCst);
        let r = (|| {
            let c = ctx()?;
            let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
            job.trash_group(&review, &c.drive(), &c.data_dir, &c.config_dir, &state.stop).map_err(e)
        })();
        state.running.store(false, Ordering::SeqCst);
        r
    })
    .await
}
