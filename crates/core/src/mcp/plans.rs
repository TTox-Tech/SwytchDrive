//! Specs, plans and the request to move.
use super::*;

pub(super) fn draft(ctx: &Ctx, args: &Value) -> Result<Value> {
    let items = ctx.load_scan()?;
    check_scan(&items, args)?;
    let refs: Vec<usize> = args["refs"].as_array().context("refs required")?.iter().map(|r| r.as_u64().map(|n| n as usize)).collect::<Option<_>>().context("refs must be numbers")?;
    ensure!((1..=MAX_REFS).contains(&refs.len()), "Choose 1 to {MAX_REFS} refs.");
    let mut select = Vec::new();
    for r in refs {
        let id = items.get(r).context("Unknown ref.")?.id.clone();
        ensure!(!select.contains(&id), "Duplicate ref.");
        select.push(id);
    }
    let p = crate::draft::prepare(ctx, Plan::build(&items, &select, Mode::Copy), &items)?;
    let summary = plan_summary(&p);
    ensure!(p.fit.fits, "Not enough space in the destination: {summary}");
    let job = p.save(ctx, None)?;
    Ok(json!({"plan_id": job.id, "plan": summary, "next": "Call request_move with this plan_id. Nothing has started."}))
}

pub(super) fn plan_summary(p: &crate::draft::Prepared) -> Value {
    json!({"files": p.plan.count(|x| matches!(x, Action::Copy | Action::Transfer)), "folders": p.plan.count(|x| *x == Action::Folder),
        "skipped": p.plan.count(|x| matches!(x, Action::Skip(_))), "bytes": p.fit.needed, "destination_free_bytes": p.fit.free, "fits": p.fit.fits,
        "shortcuts": p.plan.count(|x| *x == Action::Shortcut), "owned_by_other_people": p.plan.others(), "not_carried_over": p.plan.left_behind(),
        "copy_bytes": p.fit.copy, "min_days_at_googles_750gb_daily_copy_limit": p.fit.copy_days})
}

/// The spec's JSON Schema as the tool's input schema: one source of truth with docs/schema.
pub(super) fn spec_schema() -> Value {
    let mut v: Value = serde_json::from_str(include_str!("../../../../docs/schema/migration-spec.v1.json")).expect("the spec schema is valid JSON");
    if let Some(o) = v.as_object_mut() {
        o.remove("$schema");
        o.remove("$id");
    }
    v
}

/// The agent writes the whole spec; SwytchDrive checks it. Saving a spec moves nothing.
/// For a Drive source the agent names folders by scan refs, never Drive ids (they stay on
/// this machine); the ids are filled in here.
pub(super) fn draft_spec(ctx: &Ctx, args: &Value) -> Result<Value> {
    let mut spec: crate::spec::MigrationSpec = serde_json::from_value(args.get("spec").context("spec required")?.clone()).context("not a valid migration spec")?;
    // Opening files to people is the person's choice, made on Plan.
    ensure!(spec.share.is_empty(), "Sharing the copies with people is set up by the person on Plan. Leave share out.");
    let refs = |key: &str| -> Result<Vec<usize>> {
        args[key].as_array().map_or(Ok(vec![]), |a| a.iter().map(|r| r.as_u64().map(|n| n as usize).context("refs must be numbers")).collect())
    };
    let (inc, exc) = (refs("include_refs")?, refs("exclude_refs")?);
    if matches!(spec.source, crate::spec::Place::GoogleDrive { .. }) {
        ensure!(spec.scope.include.is_empty() && spec.scope.exclude.is_empty(), "For a Drive source, name folders with include_refs and exclude_refs from the scan, not in spec.scope.");
        if !inc.is_empty() || !exc.is_empty() {
            let items = ctx.load_scan()?;
            check_scan(&items, args)?;
            let ids = |rs: &[usize]| rs.iter().map(|r| items.get(*r).map(|i| i.id.clone()).context("Unknown ref.")).collect::<Result<Vec<_>>>();
            spec.scope.include = ids(&inc)?;
            spec.scope.exclude = ids(&exc)?;
        }
    } else {
        ensure!(inc.is_empty() && exc.is_empty(), "Object storage scopes are key prefixes in spec.scope; refs are for Drive scans.");
    }
    spec.check()?;
    // A storage destination nobody allowed is refused here, by the policy that would stop the copy,
    // and the move saved before stays as it was (F-237).
    if let Some((from, to)) = crate::objects_plan::endpoint_parts(&spec) {
        crate::objects_gate::check(&ctx.objects_swy(), &crate::endpoints::load(&ctx.data_dir, from)?, &crate::endpoints::load(&ctx.data_dir, to)?)?;
    }
    crate::spec::save(&ctx.data_dir, &spec)?;
    Ok(json!({"saved": true, "summary": spec.summary(), "spec_hash": spec.fingerprint(),
        "next": "Read the summary back to the person. For Drive to Drive, call plan_from_spec with spec_hash, then request_move. Nothing has started."}))
}

/// The saved spec as the agent may see it: Drive ids become scan refs.
pub(super) fn get_spec(ctx: &Ctx) -> Result<Value> {
    let Some(spec) = crate::spec::load(&ctx.data_dir)? else {
        return Ok(json!({"spec": null, "note": "No spec saved. Ask the person what to move, then call draft_spec."}));
    };
    let mut shown = serde_json::to_value(&spec)?;
    if matches!(spec.source, crate::spec::Place::GoogleDrive { .. }) {
        let items = ctx.load_scan().unwrap_or_default();
        let to_refs = |ids: &[String]| ids.iter().map(|id| items.iter().position(|i| &i.id == id).map_or(json!("not in the current scan"), |r| json!(r))).collect::<Vec<_>>();
        shown["scope"]["include"] = json!([]);
        shown["scope"]["exclude"] = json!([]);
        shown["include_refs"] = json!(to_refs(&spec.scope.include));
        shown["exclude_refs"] = json!(to_refs(&spec.scope.exclude));
        shown["scan_id"] = json!(scan_id(&items));
    }
    Ok(json!({"spec": shown, "summary": spec.summary(), "spec_hash": spec.fingerprint()}))
}

pub(super) fn plan_from_spec(ctx: &Ctx, args: &Value) -> Result<Value> {
    let spec = crate::spec::load(&ctx.data_dir)?.context("No spec saved. Call draft_spec first.")?;
    ensure!(args["spec_hash"].as_str() == Some(spec.fingerprint().as_str()), "The saved spec changed. Call get_spec and check it with the person again.");
    // The agent copies; ownership transfer is the person's choice in SwytchDrive.
    ensure!(spec.method == crate::spec::Method::Copy, "Ownership transfer is set up by the person in SwytchDrive. Plans from chat copy only.");
    if crate::objects_plan::endpoint_parts(&spec).is_some() {
        // Object keys are the person's data: the agent hears counts, not names, and can't start it.
        let p = crate::objects_plan::from_spec(&ctx.data_dir, &spec)?;
        return Ok(json!({"objects_plan": {"items": p.items, "bytes": p.bytes, "skipped": p.skipped, "route": p.route, "notes": p.notes},
            "plan_hash": p.hash, "spec_hash": spec.fingerprint(),
            "next": "Read the counts back to the person. They approve and start an object storage copy themselves in SwytchDrive; request_move is for Drive plans. Nothing has started."}));
    }
    let (job, p) = crate::draft::from_spec(ctx, &spec)?;
    Ok(json!({"plan_id": job.id, "plan": plan_summary(&p), "spec_hash": spec.fingerprint(), "next": "Call request_move with this plan_id. Nothing has started."}))
}

/// The spec's name, only when the saved spec is the one this plan was built from.
pub(super) fn spec_name(ctx: &Ctx, job: &Job) -> Option<String> {
    let spec = crate::spec::load(&ctx.data_dir).ok().flatten()?;
    (job.spec.as_deref() == Some(spec.fingerprint().as_str())).then(|| spec.name.trim().to_string())
}

pub(super) fn request_move(ctx: &Ctx, plan_id: &str) -> Result<Value> {
    let job = Job::view(&ctx.data_dir)?.context("No saved plan. Draft one first.")?;
    ensure!(job.id == plan_id, "That plan is no longer the saved plan. Check status.");
    let (items_left, bytes_left) = crate::agent_guard::left(&job);
    let req = MoveRequest {
        items_left,
        bytes_left,
        large: crate::agent_guard::is_large(items_left, bytes_left),
        changes: crate::agent_guard::changes_since_started(&ctx.data_dir, &job),
        job_id: job.id.clone(),
        fingerprint: crate::approve::fingerprint(&job),
        summary: format!(
            "{}{}",
            spec_name(ctx, &job).map(|n| format!("{n}: ")).unwrap_or_default(),
            crate::approve::describe(&job)
        ),
        at: crate::audit::now(),
    };
    crate::files::save_sealed(&ctx.data_dir.join(REQUEST), "agent-request", &req)?;
    Ok(json!({"state": "waiting_for_person", "note": "The person approves or denies this in SwytchDrive. Nothing runs until then. Check status later."}))
}
