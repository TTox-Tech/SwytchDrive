//! The migration spec from the window: Manual's wizard writes it, Agentic's status panel shows
//! it, and both build the plan from the same saved file (F-110, B6a).

use crate::{blocking, ctx, e, plan_view, AppState, PlanView, R};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use swytchdrive_core::{objects_plan, spec::{self, MigrationSpec}};
use tauri::Emitter;

#[derive(Serialize)]
pub struct SpecView {
    spec: MigrationSpec,
    hash: String,
    summary: String,
    /// The current plan was built from this exact spec.
    planned: bool,
    /// Delta specs: when the next run is due (Unix seconds), once a run from this spec finished.
    next_run: Option<u64>,
}

fn view(s: MigrationSpec, data: &std::path::Path) -> SpecView {
    let hash = s.fingerprint();
    let job = swytchdrive_core::job::Job::view(data).ok().flatten().filter(|j| j.spec.as_deref() == Some(hash.as_str()));
    let next_run = s.next_run(job.as_ref().and_then(|j| j.finished_at));
    SpecView { summary: s.summary(), hash, planned: job.is_some(), next_run, spec: s }
}

/// The saved spec, or None. A hand-edited file that no longer passes the checks is an error.
#[tauri::command]
pub async fn spec_current() -> R<Option<SpecView>> {
    blocking(|| {
        let c = ctx()?;
        Ok(spec::load(&c.data_dir).map_err(e)?.map(|s| view(s, &c.data_dir)))
    })
    .await
}

/// Check a spec and, with `save`, store it. The same parser as the CLI and the agent, so
/// unknown fields and broken rules are refused the same way everywhere.
#[tauri::command]
pub async fn spec_save(spec: serde_json::Value, save: bool) -> R<SpecView> {
    blocking(move || {
        let c = ctx()?;
        let s = MigrationSpec::parse(&spec.to_string()).map_err(e)?;
        if save {
            spec::save(&c.data_dir, &s).map_err(e)?;
        }
        Ok(view(s, &c.data_dir))
    })
    .await
}

/// Build and save the Drive plan the saved spec describes. `hash` must be the spec the person
/// reviewed: a spec changed elsewhere since (by the agent or the CLI) is refused.
#[tauri::command]
pub async fn plan_from_spec(hash: String, changes: Option<bool>) -> R<PlanView> {
    blocking(move || {
        let c = ctx()?;
        let s = spec::load(&c.data_dir).map_err(e)?.ok_or("No migration spec saved yet.")?;
        if s.fingerprint() != hash {
            return Err("The spec changed since you reviewed it. Review it again.".into());
        }
        let prepared = swytchdrive_core::draft::prepare_run(&c, &s, changes.unwrap_or(false)).map_err(e)?;
        // A plan that does not fit is shown with what is missing, and never saved as a job.
        let job = if prepared.fit.fits { prepared.save(&c, Some(hash)).map_err(e)?.id } else { String::new() };
        Ok(plan_view(job, &prepared.plan, &prepared.fit))
    })
    .await
}

/// Build the object storage plan the saved spec describes (endpoint to endpoint). Same hash
/// check as the Drive plan. Lists both sides; nothing in either bucket changes.
#[tauri::command]
pub async fn objects_plan_from_spec(hash: String) -> R<swytchdrive_core::objects_plan::Planned> {
    blocking(move || {
        let c = ctx()?;
        let s = spec::load(&c.data_dir).map_err(e)?.ok_or("No migration spec saved yet.")?;
        if s.fingerprint() != hash {
            return Err("The spec changed since you reviewed it. Review it again.".into());
        }
        swytchdrive_core::objects_plan::from_spec(&c.data_dir, &s).map_err(e)
    })
    .await
}

fn storage_spec(c: &swytchdrive_core::Ctx) -> anyhow::Result<spec::MigrationSpec> {
    spec::load(&c.data_dir)?.ok_or_else(|| anyhow::anyhow!("No migration spec saved yet."))
}

/// The storage copy the saved spec describes: how far it is and what failed. Null when it was
/// never planned or the spec is a Google one.
#[tauri::command]
pub async fn objects_status() -> R<Option<objects_plan::Status>> {
    blocking(move || {
        let c = ctx()?;
        match spec::load(&c.data_dir).map_err(e)? {
            Some(s) => {
                let mut status = objects_plan::status(&c.data_dir, &s).map_err(e)?;
                for (_, why) in status.iter_mut().flat_map(|x| x.failures.iter_mut()) {
                    *why = swytchdrive_core::errors::explain(why);
                }
                Ok(status)
            }
            None => Ok(None),
        }
    })
    .await
}

/// Start, resume or retry the storage copy. `plan` is the hash the person saw on Plan. Every batch
/// asks Swytchcode first. Events: objects-progress, then objects-finished or objects-failed.
/// `stop_move` pauses it after the objects in flight.
#[tauri::command]
pub fn objects_start(plan: String, limit_mb: Option<u32>, app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> R<()> {
    background(app, &state, move |c, s, stop, tell| {
        let mut gate = swytchdrive_core::objects_gate::SwyGate::new(c.objects_swy())?;
        let mut last = std::time::Instant::now() - TICK;
        objects_plan::copy(&c.data_dir, s, &plan, &mut gate, stop, limit_mb.filter(|m| *m > 0).map(|m| u64::from(m) * 1_000_000), |p, key| {
            // Thousands of small objects a second would flood the window.
            if last.elapsed() >= TICK || p.done + p.failed == p.total {
                last = std::time::Instant::now();
                tell(serde_json::json!({"phase": "copy", "done": p.done, "failed": p.failed, "total": p.total, "bytes_done": p.bytes_done, "current": key}));
            }
        })
    })
}

/// Check every copy at the destination. Same events, with phase "verify". Reads only.
#[tauri::command]
pub fn objects_verify(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> R<()> {
    background(app, &state, move |c, s, stop, tell| {
        let mut last = std::time::Instant::now() - TICK;
        objects_plan::verify(&c.data_dir, s, stop, |checked| {
            if last.elapsed() >= TICK {
                last = std::time::Instant::now();
                tell(serde_json::json!({"phase": "verify", "done": checked}));
            }
        })
    })
}

const TICK: std::time::Duration = std::time::Duration::from_millis(250);

fn background<F>(app: tauri::AppHandle, state: &AppState, work: F) -> R<()>
where
    F: FnOnce(&swytchdrive_core::Ctx, &spec::MigrationSpec, &AtomicBool, &dyn Fn(serde_json::Value)) -> anyhow::Result<objects_plan::Status> + Send + 'static,
{
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("already running".into());
    }
    state.stop.store(false, Ordering::SeqCst);
    let (stop, running) = (state.stop.clone(), state.running.clone());
    std::thread::spawn(move || {
        let result = swytchdrive_core::Ctx::open().and_then(|c| {
            let s = storage_spec(&c)?;
            work(&c, &s, &stop, &|v| {
                let _ = app.emit("objects-progress", v);
            })
        });
        running.store(false, Ordering::SeqCst);
        let _ = match result {
            Ok(status) => app.emit("objects-finished", status),
            Err(err) => app.emit("objects-failed", e(format!("{err:#}"))),
        };
    });
    Ok(())
}
