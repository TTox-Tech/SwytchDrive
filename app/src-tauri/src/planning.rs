// The scan, its folder list and the plan made from it.
use super::*;

#[derive(Serialize)]
pub(crate) struct Node {
    pub(crate) id: String,
    name: String,
    folder: bool,
    size: String,
    pub(crate) bytes: u64,
    /// Files inside (1 for a file) and how many of them can't move.
    pub(crate) files: usize,
    pub(crate) restricted: usize,
    /// Why the item itself stays in A, if it does.
    reason: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct ScanView {
    pub(crate) files: usize,
    pub(crate) size: String,
    pub(crate) restricted: usize,
    pub(crate) top: Vec<Node>,
    /// Billed Swytchcode calls this scan made (0 when a saved scan was reused, F-134).
    calls: u64,
}

/// Scan A (read-only) and return the totals and the top level.
#[tauri::command]
pub(crate) async fn scan(app: tauri::AppHandle) -> R<ScanView> {
    blocking(move || {
        let state = app.state::<AppState>();
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let drive = c.drive();
        let before = swytchdrive_core::usage::this_run();
        let source = drive.account(Role::Source).map_err(e)?.email;
        let items = c.list_source(|_| {}).map_err(e)?;
        let mut view = scan_view(&items)?;
        // One more for the account check below.
        view.calls = swytchdrive_core::usage::this_run().saturating_sub(before) + 1;
        // Saved encrypted too, so a spec, the CLI and the agent build from the same scan.
        c.save_scan(&items).map_err(e)?;
        let inventory = Inventory { source, items };
        inventory.verify(&drive.account(Role::Source).map_err(e)?.email)?;
        *state.scan.lock().unwrap_or_else(|p| p.into_inner()) = inventory;
        Ok(view)
    })
    .await
}

/// The scan this app session already holds, so a window reload doesn't ask for a rescan.
/// After a restart, a saved scan young enough to reuse (F-132): one account check instead of
/// listing A again.
#[tauri::command]
pub(crate) async fn scan_saved(app: tauri::AppHandle) -> R<Option<ScanView>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let items = state.scan.lock().unwrap_or_else(|p| p.into_inner()).items.clone();
        if !items.is_empty() { return scan_view(&items).map(Some) }
        let c = ctx()?;
        let Some((items, _)) = c.reusable_scan() else { return Ok(None) };
        let Ok(source) = c.drive().account(Role::Source) else { return Ok(None) };
        let mut view = scan_view(&items)?;
        view.calls = 1;
        *state.scan.lock().unwrap_or_else(|p| p.into_inner()) = Inventory { source: source.email, items };
        Ok(Some(view))
    })
    .await
}

pub(crate) fn scan_view(items: &[Item]) -> R<ScanView> {
    let plan = Plan::build(items, &[], Mode::Transfer);
    let top = rows_from_plan(items, None, &plan)?;
    let files = plan.items.iter().filter(|p| p.action != Action::Folder);
    let bytes = files.clone().map(|p| p.item.bytes).fold(0, u64::saturating_add);
    Ok(ScanView {
        files: files.count(),
        size: human_bytes(bytes),
        restricted: plan.count(|a| matches!(a, Action::Skip(_))),
        top,
        calls: 0,
    })
}

/// Folder contents with total sizes (a folder's size includes everything inside it).
#[tauri::command]
pub(crate) async fn children(folder: Option<String>, app: tauri::AppHandle) -> R<Vec<Node>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let items = state.scan.lock().unwrap_or_else(|p| p.into_inner());
        inventory_rows(&items.items, folder.as_deref())
    })
    .await
}

pub(crate) fn inventory_rows(items: &[Item], folder: Option<&str>) -> R<Vec<Node>> {
    rows_from_plan(items, folder, &Plan::build(items, &[], Mode::Transfer))
}

pub(crate) fn rows_from_plan(items: &[Item], folder: Option<&str>, plan: &Plan) -> R<Vec<Node>> {
    if plan.items.len() != items.len() || items.iter().any(|item| item.parents.len() > 1) {
        return Err("Ambiguous inventory hierarchy. Scan again before planning.".into());
    }
    let mut totals: HashMap<&str, (usize, usize, u64)> = HashMap::new();
    let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    let mut out = vec![];
    for entry in plan.items.iter().rev() {
        let i = &entry.item;
        let reason = match &entry.action {
            Action::Skip(r) => Some(r.clone()),
            _ => None,
        };
        let (files, restricted, bytes) = if i.is_folder() {
            totals.remove(i.id.as_str()).unwrap_or_default()
        } else {
            (1, usize::from(reason.is_some()), i.bytes)
        };
        let parent = i.parents.first().map(String::as_str).filter(|id| ids.contains(id));
        if let Some(id) = parent {
            let total = totals.entry(id).or_default();
            total.0 += files;
            total.1 += restricted;
            if reason.is_none() { total.2 = total.2.saturating_add(bytes); }
        }
        if parent == folder {
            out.push(Node { id: i.id.clone(), name: i.name.clone(), folder: i.is_folder(), size: human_bytes(bytes), bytes, files, restricted, reason });
        }
    }
    out.sort_by(|a, b| b.folder.cmp(&a.folder).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

#[derive(Serialize)]
pub(crate) struct PlanView {
    job: String,
    groups: Vec<GroupView>,
    in_scope: usize,
    excluded: usize,
    folders: usize,
    transfer: usize,
    copy: usize,
    skipped: Vec<String>,
    needed: String,
    free: Option<String>,
    /// What B has left once this plan is done.
    free_after: Option<String>,
    margin: String,
    fits: bool,
    copy_size: String,
    copy_days: u64,
    /// Delta runs: items left out because the last run already has them.
    unchanged: usize,
    shortcuts: usize,
    /// Copies of files other people own; `owned_only` leaves them out.
    others: usize,
    left_behind: swytchdrive_core::plan::LeftBehind,
}

/// What the Plan screen shows for a built plan. `job` is empty when it was not saved.
pub(crate) fn plan_view(job: String, p: &Plan, fit: &swytchdrive_core::plan::Fit) -> PlanView {
    PlanView {
        job,
        groups: summary::of_plan(p).into_iter().map(Into::into).collect(),
        in_scope: p.count(|x| matches!(x, Action::Transfer | Action::Copy | Action::Shortcut)),
        excluded: p.count(|x| matches!(x, Action::Skip(r) if r != swytchdrive_core::draft::UNCHANGED)),
        folders: p.count(|x| *x == Action::Folder),
        transfer: p.count(|x| *x == Action::Transfer),
        copy: p.count(|x| *x == Action::Copy),
        skipped: p.items.iter().filter_map(|i| match &i.action {
            Action::Skip(r) if r != swytchdrive_core::draft::UNCHANGED => Some(format!("{}: {r}", i.path)),
            _ => None,
        }).take(50).collect(),
        unchanged: p.count(|x| matches!(x, Action::Skip(r) if r == swytchdrive_core::draft::UNCHANGED)),
        shortcuts: p.count(|x| *x == Action::Shortcut),
        others: p.others(),
        left_behind: p.left_behind(),
        needed: human_bytes(fit.needed),
        free: fit.free.map(human_bytes),
        free_after: fit.free.map(|f| human_bytes(f.saturating_sub(fit.needed))),
        margin: human_bytes(fit.margin),
        fits: fit.fits,
        copy_size: human_bytes(fit.copy),
        copy_days: fit.copy_days,
    }
}

/// Build the plan for the ticked ids and check B's space. Saves it if it fits. Changes nothing in Drive.
#[tauri::command]
pub(crate) async fn plan(select: Vec<String>, copy: bool, per: Option<HashMap<String, String>>, owned_only: Option<bool>, filter: Option<swytchdrive_core::filter::Filter>, app: tauri::AppHandle) -> R<PlanView> {
    blocking(move || {
        let state = app.state::<AppState>();
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let inventory = state.scan.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let items = &inventory.items;
        if items.is_empty() {
            return Err("scan first".into());
        }
        let library = swytchdrive_core::studio::Library::load(&c.data_dir).map_err(e)?;
        let mut p = studio::scoped(items, &select, copy, per.unwrap_or_default(), &library.active)?;
        if owned_only.unwrap_or(false) {
            p.leave_out_others();
        }
        if let Some(f) = filter {
            f.check().map_err(e)?;
            f.apply(&mut p);
        }
        if !p.items.iter().any(|i| matches!(i.action, Action::Copy | Action::Transfer)) {
            return Err("No eligible files. Review holds, exclusions and active local rules.".into());
        }
        let d = c.drive();
        let (a, b) = (d.account(Role::Source).map_err(e)?, d.account(Role::Dest).map_err(e)?);
        inventory.verify(&a.email)?;
        if b.email.trim().is_empty() || a.email.eq_ignore_ascii_case(&b.email) {
            return Err("source and destination are the same account".into());
        }
        let fit = p.fit(&b.storage);
        let mut job = String::new();
        if fit.fits {
            if let Some(old) = Job::load(&c.data_dir).map_err(e)? {
                if old.needs_resume() {
                    return Err("A move is half done. Finish or resume it on Move before planning a new one.".into());
                }
            }
            swytchdrive_core::studio::Library::load(&c.data_dir).map_err(e)?.check_revision(&library.revision).map_err(e)?;
            let mut j = Job::new(&p, &a.email, &b.email);
            j.rule_revision = library.revision;
            j.account = swytchdrive_core::history::current(&c.data_dir);
            j.save(&c.data_dir).map_err(e)?;
            job = j.id;
        }
        Ok(plan_view(job, &p, &fit))
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Matching {
    items: usize,
    size: String,
    of: usize,
}

/// How many files of a selection a filter keeps, from the scan in hand. No Google call.
#[tauri::command]
pub(crate) async fn filter_count(select: Vec<String>, filter: swytchdrive_core::filter::Filter, app: tauri::AppHandle) -> R<Matching> {
    blocking(move || {
        filter.check().map_err(e)?;
        let items = app.state::<AppState>().scan.lock().unwrap_or_else(|p| p.into_inner()).items.clone();
        let mut p = Plan::build(&items, &select, swytchdrive_core::plan::Mode::Copy);
        let files = |p: &Plan| p.count(|a| matches!(a, Action::Copy | Action::Transfer));
        let of = files(&p);
        filter.apply(&mut p);
        Ok(Matching { items: files(&p), size: human_bytes(p.bytes()), of })
    })
    .await
}
