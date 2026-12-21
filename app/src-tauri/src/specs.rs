//! The migration spec from the window: Manual's wizard writes it, Agentic's status panel shows
//! it, and both build the plan from the same saved file (F-110, B6a).

use crate::{blocking, ctx, e, plan_view, PlanView, R};
use serde::Serialize;
use swytchdrive_core::spec::{self, MigrationSpec};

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
    let job = swytchdrive_core::job::Job::load(data).ok().flatten().filter(|j| j.spec.as_deref() == Some(hash.as_str()));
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
pub async fn plan_from_spec(hash: String) -> R<PlanView> {
    blocking(move || {
        let c = ctx()?;
        let s = spec::load(&c.data_dir).map_err(e)?.ok_or("No migration spec saved yet.")?;
        if s.fingerprint() != hash {
            return Err("The spec changed since you reviewed it. Review it again.".into());
        }
        let prepared = swytchdrive_core::draft::prepare_spec(&c, &s).map_err(e)?;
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
