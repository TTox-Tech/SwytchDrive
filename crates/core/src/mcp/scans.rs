//! Accounts, status, the scan and its folders.
use super::*;

pub(super) fn list_setups(ctx: &Ctx) -> Result<Value> {
    let d = ctx.drive();
    let email = |r| d.account(r).ok().map(|a| a.email);
    let presets = ctx.workspace()
        .and_then(|w| crate::pairs::Book::read(&ctx.data_dir, &w).ok())
        .map(|b| b.active().into_iter().map(|(n, s, t)| json!({"name": n, "source": s, "destination": t})).collect::<Vec<_>>())
        .unwrap_or_default();
    let approved = crate::objects_gate::destinations(&ctx.objects_swy()).unwrap_or_default();
    let objects: Vec<String> = crate::endpoints::list(&ctx.data_dir).into_iter().filter(|e| approved.contains(&e.approval)).map(|e| e.name).collect();
    Ok(json!({
        "google": {"source_a": email(Role::Source), "destination_b": email(Role::Dest)},
        "drive_presets": presets,
        "object_storage_destinations_approved": objects,
        "saved_endpoints": crate::endpoints::list(&ctx.data_dir).into_iter().map(|e| json!({"name": e.name, "kind": e.kind, "bucket": e.bucket, "region": e.region,
            "keys": if e.key_vars.is_empty() { "not needed" } else if crate::endpoints::keys_saved(&e) { "saved in the keychain" } else { "missing" }})).collect::<Vec<_>>(),
        "saved_plan": Job::view(&ctx.data_dir)?.map(|j| json!({"plan_id": j.id, "from": j.source_email, "to": j.dest_email, "unfinished": j.needs_resume()})),
        "supported": {
            "in_app_with_you": ["Google Drive to Google Drive", "Gmail to Gmail (part of a Google source)"],
            "planned_here_started_by_the_person": ["Amazon S3", "Cloudflare R2", "Oracle OCI Object Storage", "other S3-compatible storage", "Google Cloud Storage", "Azure Blob Storage", "local folder"]
        },
        "note": "You can plan a copy between two storage endpoints with draft_spec and plan_from_spec. The person starts it on the Plan screen; you cannot. Never take keys in chat: ask with one endpoint_keys field and the app saves them in the keychain."
    }))
}

/// Both accounts, asked of Google at most every 5 minutes: each question is a billed call and the
/// agent looks at `status` often (F-215). Connecting or disconnecting one asks again at once.
pub(super) fn accounts(ctx: &Ctx) -> (Option<crate::drive::AccountInfo>, Option<crate::drive::AccountInfo>) {
    type Seen = (std::time::Instant, Option<std::time::SystemTime>, crate::drive::AccountInfo, crate::drive::AccountInfo);
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    let changed = ctx.accounts_changed();
    if let Some((at, then, a, b)) = &*seen {
        if at.elapsed() < std::time::Duration::from_secs(300) && *then == changed {
            return (Some(a.clone()), Some(b.clone()));
        }
    }
    let d = ctx.drive();
    let (a, b) = (d.account(Role::Source).ok(), d.account(Role::Dest).ok());
    *seen = a.clone().zip(b.clone()).map(|(a, b)| (std::time::Instant::now(), changed, a, b));
    (a, b)
}

pub(super) fn status(ctx: &Ctx) -> Result<Value> {
    let (a, b) = accounts(ctx);
    let job = Job::view(&ctx.data_dir)?.map(|j| {
        let p = j.progress();
        json!({"plan_id": j.id, "total_items_including_folders": p.total, "done": p.done, "failed": p.failed,
               "waiting": p.waiting, "started": j.needs_resume() || p.done > 0})
    });
    let request = MoveRequest::load(&ctx.data_dir)?.map(|r| json!({"plan_id": r.job_id, "summary": r.summary, "waiting_since": r.at}));
    let missing: Vec<&str> = [("source_account", a.is_none()), ("dest_account", b.is_none())].into_iter().filter(|m| m.1).map(|m| m.0).collect();
    Ok(json!({
        "next": (!missing.is_empty()).then(|| format!("Not connected yet. Call ask_person now with these fields: {}. The form signs the person in.", missing.join(", "))),
        "source": a.as_ref().map(|x| &x.email),
        "destination": b.as_ref().map(|x| &x.email),
        "destination_free_bytes": b.as_ref().and_then(|x| x.storage.free()),
        "saved_plan": job,
        "move_request_waiting_for_person": request,
        "busy": crate::lease::holder(&ctx.data_dir),
        "background_jobs": crate::bg::list(&ctx.data_dir).iter().take(5).map(|t| t.view()).collect::<Vec<_>>(),
    }))
}

pub(super) fn scan_id(items: &[Item]) -> String {
    let mut h = Sha256::new();
    for i in items {
        h.update(i.id.as_bytes());
        h.update([0]);
    }
    h.finalize()[..6].iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn check_scan(items: &[Item], args: &Value) -> Result<()> {
    ensure!(args["scan_id"].as_str() == Some(scan_id(items).as_str()), "The scan changed. Call scan_source again.");
    Ok(())
}

/// Private names (SE-7): the person chose to keep file and folder names from the agent.
pub(super) fn private_names(ctx: &Ctx) -> bool {
    crate::settings::Settings::load(&ctx.data_dir).private_names
}

/// What a row is, without its name: enough for the agent to reason about a folder of photos.
pub(super) fn kind(i: &Item) -> &'static str {
    let m = i.mime.as_str();
    if i.is_folder() {
        "folder"
    } else if m.starts_with("application/vnd.google-apps.") {
        "google_doc"
    } else if m.starts_with("image/") {
        "image"
    } else if m.starts_with("video/") {
        "video"
    } else if m.starts_with("audio/") {
        "audio"
    } else if m == "application/pdf" {
        "pdf"
    } else if m.starts_with("text/") {
        "text"
    } else {
        "file"
    }
}

/// Refs are positions in the saved scan, so Drive IDs never leave the machine.
/// `after` rows are left out; `next` is there when more follow, so nothing is cut unseen (F-215).
pub(super) fn page(items: &[Item], parent: Option<u64>, after: usize, private: bool) -> Result<Value> {
    let parent_id = match parent {
        Some(r) => {
            let item = items.get(r as usize).context("Unknown ref.")?;
            ensure!(item.is_folder(), "That ref is a file.");
            Some(item.id.as_str())
        }
        None => None,
    };
    let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    let found: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, i)| match parent_id {
            Some(p) => i.parents.iter().any(|x| x == p),
            None => !i.parents.iter().any(|x| ids.contains(x.as_str())),
        })
        .collect();
    let rows: Vec<Value> = found
        .iter()
        .skip(after)
        .take(MAX_ROWS)
        .map(|&(n, i)| match private {
            true => json!({"ref": n, "kind": kind(i), "folder": i.is_folder(), "bytes": i.bytes, "owned_by_source": i.owned_by_me, "in_shared_drive": i.drive.is_some()}),
            false => json!({"ref": n, "name": i.name, "folder": i.is_folder(), "bytes": i.bytes, "owned_by_source": i.owned_by_me, "in_shared_drive": i.drive.is_some()}),
        })
        .collect();
    let mut out = json!({"rows": rows, "total": found.len()});
    if after + MAX_ROWS < found.len() {
        out["next"] = json!(after + MAX_ROWS);
    }
    Ok(out)
}

/// Start a scan or verify in its own process and answer at once (gap AR-1: a big Drive used to
/// time out the whole chat turn).
pub(super) fn start_background(ctx: &Ctx, kind: crate::bg::Kind) -> Result<Value> {
    if let Some(busy) = crate::lease::holder(&ctx.data_dir) {
        let running = crate::bg::list(&ctx.data_dir).into_iter().find(|t| t.kind == kind && t.state == crate::bg::State::Running);
        if running.is_none() {
            bail!("{busy}");
        }
    }
    let t = crate::bg::start(&ctx.data_dir, kind, crate::bg::spawn_self)?;
    let mut v = t.view();
    v["note"] = json!("Started in the background. Call job_status with this job_id; it waits up to 20 s per call. Tell the person it is running.");
    Ok(v)
}

/// A scan from the last 30 minutes is answered from disk: no billed call (F-132).
pub(super) fn scan_source(ctx: &Ctx, args: &Value) -> Result<Value> {
    let running = crate::bg::list(&ctx.data_dir).into_iter().any(|t| t.kind == crate::bg::Kind::Scan && t.state == crate::bg::State::Running);
    if args["fresh"].as_bool() != Some(true) && !running {
        if let Some((items, age)) = ctx.reusable_scan() {
            let top = page(&items, None, 0, private_names(ctx))?;
            return Ok(json!({
                "state": "done", "reused": true, "result": scan_result(&items), "top_level": top["rows"], "top_level_total": top["total"],
                "note": format!("Reused the scan from {}: nothing was listed again. Pass fresh: true only if the person says the source changed since.", crate::ago(age)),
            }));
        }
    }
    start_background(ctx, crate::bg::Kind::Scan)
}

pub(super) fn scan_result(items: &[Item]) -> Value {
    let files = items.iter().filter(|i| !i.is_folder()).count();
    let owned: u64 = items.iter().filter(|i| i.owned_by_me).map(|i| i.bytes).fold(0, u64::saturating_add);
    json!({"scan_id": scan_id(items), "items": items.len(), "files": files, "owned_bytes": owned})
}

pub(super) fn job_status(ctx: &Ctx, id: &str) -> Result<Value> {
    let t = crate::bg::wait(&ctx.data_dir, id, std::time::Duration::from_secs(20))?;
    let mut v = t.view();
    if t.kind == crate::bg::Kind::Scan && t.state == crate::bg::State::Done {
        // The scan itself is saved encrypted; names go to the agent only here, as before.
        let items = ctx.load_scan()?;
        if v["result"]["scan_id"].as_str() == Some(scan_id(&items).as_str()) {
            let mut top = page(&items, None, 0, private_names(ctx))?;
            v["top_level"] = top["rows"].take();
            v["top_level_total"] = top["total"].take();
        } else {
            v["note"] = json!("A newer scan replaced this one. Call scan_source again.");
        }
    }
    Ok(v)
}
