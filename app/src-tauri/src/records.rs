// Doctor, policies, the call log and everything that can be exported.
use super::*;

#[derive(Serialize)]
pub(crate) struct Doctor {
    runtime: String,
    manual_login: bool,
    demo: bool,
    relay: bool,
    environment: bool,
    workspace: Option<String>,
    missing: Option<usize>,
    configured: bool,
    cli: Option<String>,
    token: bool,
    /// The keychain (or the passphrase files) did not open, so nothing saved can be read.
    locked: bool,
    session: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct ErrorCode {
    code: &'static str,
    title: &'static str,
    fix: &'static str,
}

/// The error catalogue, for the messages in the window and the list in Settings.
#[tauri::command]
pub(crate) fn error_codes() -> Vec<ErrorCode> {
    swytchdrive_core::errors::all().map(|x| ErrorCode { code: x.code, title: x.title, fix: x.fix }).collect()
}

/// First run: is the Swytchcode CLI there, and is a key saved?
#[tauri::command]
pub(crate) async fn doctor() -> R<Doctor> {
    blocking(|| Ok(doctor_now())).await
}

pub(crate) fn doctor_now() -> Doctor {
    let cli = swytchdrive_core::swy::Swy::locate().ok().and_then(|p| {
        Some(format!("{} {}", p.display(), swytchdrive_core::diagnostics::swy_version()?))
    });
    let context = ctx().ok();
    let session = context.as_ref().and_then(|c| c.swy.session());
    // Refused while a move runs; the next check does it.
    if let Some(Err(why)) = context.as_ref().map(|c| c.note_account(session.as_deref())) {
        swytchdrive_core::applog::warn(format!("history was not switched to this account: {why}"));
    }
    let configured = context.as_ref().is_some_and(ready);
    let runtime = format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH);
    let demo = demo_home();
    let relay = relay_present();
    let saved = vault::secret_get("swytchcode-token");
    let missing = context.as_ref().map(|c| c.swy.missing_methods(&c.methods.all()).len());
    Doctor { configured, cli, token: matches!(saved, Ok(Some(_))), locked: saved.is_err(), session, runtime, manual_login: manual_login(), demo, relay, environment: environment_key(), workspace: context.as_ref().and_then(workspace), missing }
}

#[derive(Serialize)]
pub(crate) struct Rule {
    id: String,
    effect: String,
    text: String,
    targets: Vec<String>,
}

/// The rule pack SwytchDrive installs into Swytchcode, for the read-only Rules view.
#[tauri::command]
pub(crate) fn rules() -> R<Vec<Rule>> {
    let v: serde_json::Value = serde_json::from_str(swytchdrive_core::POLICIES).map_err(e)?;
    let list = v["policies"].as_array().ok_or("rule pack has no policies")?;
    Ok(list
        .iter()
        .map(|p| Rule {
            id: p["id"].as_str().unwrap_or("").into(),
            effect: match p["action"]["type"].as_str().unwrap_or("") {
                "POLICY_BLOCKED" => "BLOCK".into(),
                "REQUIRE_APPROVAL" | "REQUIRES_APPROVAL" => "REQUIRES APPROVAL".into(),
                other => other.replace('_', " "),
            },
            text: p["description"].as_str().or(p["action"]["message"].as_str()).unwrap_or("").into(),
            targets: p["target"].as_array().map(|t| t.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        })
        .collect())
}

#[derive(Serialize)]
pub(crate) struct SettingsInfo {
    data_dir: String,
    project: String,
    telegram: bool,
    version: &'static str,
}

#[tauri::command]
pub(crate) async fn settings_info() -> R<SettingsInfo> {
    blocking(|| {
        let c = ctx()?;
        Ok(SettingsInfo { data_dir: c.data_dir.display().to_string(), project: c.swy.project.display().to_string(), telegram: swytchdrive_core::approve::Telegram::load().map_err(e)?.is_some(), version: env!("CARGO_PKG_VERSION") })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Usage {
    #[serde(flatten)]
    meter: swytchdrive_core::usage::Meter,
    /// What this computer's calls were for, most first.
    used_for: Vec<(&'static str, u64)>,
}

/// Swytchcode calls this month against the plan's limit, for the small circle (F-189). Reads two
/// small files and what is new in the call log: no swy process and no call.
#[tauri::command]
pub(crate) async fn swytchcode_usage() -> R<Usage> {
    blocking(|| {
        let dir = ctx()?.data_dir;
        let meter = swytchdrive_core::usage::meter(&dir);
        let used_for = swytchdrive_core::audit::recent(&dir).map(|log| swytchdrive_core::usage::used_for(&log, &meter.month)).unwrap_or_default();
        Ok(Usage { meter, used_for })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Export {
    count: usize,
    path: String,
}

/// Redacted CSV of the job's items: ids, actions and outcomes, no file names or tokens.
#[tauri::command]
pub(crate) async fn export_audit(filter: String) -> R<Export> {
    blocking(move || {
        let c = ctx()?;
        let job = Job::view(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
        let mut out = String::from("job,item_id,action,status,note\n");
        let mut count = 0;
        for x in job.entries.iter().filter(|x| row_matches(x, &filter, "", &job.trial)) {
            let status = serde_json::to_value(x.status).map_err(e)?;
            let row = [job.id.as_str(), x.item.id.as_str(), action_name(&x.action), status.as_str().unwrap_or(""), x.note.as_deref().unwrap_or("")];
            out.push_str(&row.map(swytchdrive_core::audit::csv_cell).join(","));
            out.push('\n');
            count += 1;
        }
        let dir = c.data_dir.join("exports");
        std::fs::create_dir_all(&dir).map_err(e)?;
        let path = dir.join(format!("audit-{}.csv", job.id));
        std::fs::write(&path, out).map_err(e)?;
        Ok(Export { count, path: path.display().to_string() })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct Calls {
    /// Calls that belong to another Swytchcode account, not listed.
    others: usize,
    total: usize,
    matched: usize,
    rows: Vec<swytchdrive_core::audit::Event>,
}

/// The calls of the account in use, with those that name no account, and how many are left out.
pub(crate) fn my_calls<'a>(log: &'a [swytchdrive_core::audit::Event], dir: &std::path::Path) -> (Vec<&'a swytchdrive_core::audit::Event>, usize) {
    let now = swytchdrive_core::history::current(dir);
    let mine: Vec<_> = log.iter().filter(|x| swytchdrive_core::history::mine(x.account.as_deref(), now.as_deref())).collect();
    let others = log.len() - mine.len();
    (mine, others)
}

/// One row per Swytchcode call, newest first. `decision`: all, ALLOW, BLOCK or REQUIRES APPROVAL.
/// `query` keeps calls whose target id or method contains it.
#[tauri::command]
pub(crate) async fn calls(decision: String, query: Option<String>, offset: usize, limit: usize) -> R<Calls> {
    blocking(move || {
        let c = ctx()?;
        let log = swytchdrive_core::audit::recent(&c.data_dir).map_err(e)?;
        let (all, others) = my_calls(&log, &c.data_dir);
        let total = all.len();
        let query = query.unwrap_or_default().trim().to_lowercase();
        let found = |x: &swytchdrive_core::audit::Event| query.is_empty() || x.tool.to_lowercase().contains(&query) || x.target.as_ref().is_some_and(|t| t.to_lowercase().contains(&query));
        let hit: Vec<_> = all.into_iter().rev().filter(|x| (decision == "all" || x.decision == decision) && found(x)).collect();
        let matched = hit.len();
        Ok(Calls { total, others, matched, rows: hit.into_iter().skip(offset).take(limit.min(500)).cloned().collect() })
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct SignedExport {
    path: String,
    signer: String,
}

/// A one-page move report signed with ML-DSA-65 and Ed25519 (F-108), in exports/.
#[tauri::command]
pub(crate) async fn signed_report() -> R<SignedExport> {
    blocking(move || {
        let c = ctx()?;
        let seed = swytchdrive_core::report::device_seed().map_err(e)?;
        let signed = swytchdrive_core::report::sign(&swytchdrive_core::report::body(&c.data_dir).map_err(e)?, &seed).map_err(e)?;
        let dir = c.data_dir.join("exports");
        std::fs::create_dir_all(&dir).map_err(e)?;
        let path = dir.join(format!("report-{}.json", swytchdrive_core::audit::now().replace(':', "")));
        std::fs::write(&path, serde_json::to_vec_pretty(&signed).map_err(e)?).map_err(e)?;
        Ok(SignedExport { path: path.display().to_string(), signer: signed.signer.line() })
    })
    .await
}

/// Versions, states and counts for support; nothing personal (F-109).
#[tauri::command]
pub(crate) async fn export_diagnostics() -> R<Export> {
    blocking(move || {
        let c = ctx()?;
        let v = swytchdrive_core::diagnostics::collect(&c.data_dir, swytchdrive_core::diagnostics::swy_version().as_deref());
        let dir = c.data_dir.join("exports");
        std::fs::create_dir_all(&dir).map_err(e)?;
        let path = dir.join(format!("diagnostics-{}.json", swytchdrive_core::audit::now().replace(':', "")));
        std::fs::write(&path, serde_json::to_vec_pretty(&v).map_err(e)?).map_err(e)?;
        Ok(Export { count: 1, path: path.display().to_string() })
    })
    .await
}

/// The data key's id (never the key), for Settings › Data and privacy.
#[tauri::command]
pub(crate) async fn data_key() -> R<String> {
    blocking(move || swytchdrive_core::vault::key_id_hex().map_err(e)).await
}

/// Make a new data key and rewrite state with it (SE-2). Refused while a move or scan holds the lease.
#[tauri::command]
pub(crate) async fn rotate_data_key(state: State<'_, AppState>) -> R<swytchdrive_core::keys::Rotation> {
    if state.running.load(Ordering::SeqCst) {
        return Err("Pause the move before rotating the key.".into());
    }
    blocking(move || {
        let c = ctx()?;
        swytchdrive_core::keys::rotate(&c.data_dir).map_err(e)
    })
    .await
}

/// Walk the calls log's hash chain (F-107).
#[tauri::command]
pub(crate) async fn audit_integrity() -> R<swytchdrive_core::audit::Integrity> {
    blocking(move || swytchdrive_core::audit::verify(&ctx()?.data_dir).map_err(|_| "Cannot read the calls log. Check the data folder.".into())).await
}

/// Every call as redacted CSV or JSON Lines in the data folder's exports.
#[tauri::command]
pub(crate) async fn export_calls(format: String) -> R<Export> {
    blocking(move || {
        let c = ctx()?;
        let log = swytchdrive_core::audit::recent(&c.data_dir).map_err(e)?;
        let events: Vec<_> = my_calls(&log, &c.data_dir).0.into_iter().cloned().collect();
        let (body, ext) = match format.as_str() {
            "csv" => (swytchdrive_core::audit::to_csv(&events), "csv"),
            "jsonl" => (swytchdrive_core::audit::to_jsonl(&events), "jsonl"),
            _ => return Err("format must be csv or jsonl".into()),
        };
        let dir = c.data_dir.join("exports");
        std::fs::create_dir_all(&dir).map_err(e)?;
        let path = dir.join(format!("calls-{}.{ext}", swytchdrive_core::audit::now().replace(':', "")));
        std::fs::write(&path, body).map_err(e)?;
        Ok(Export { count: events.len(), path: path.display().to_string() })
    })
    .await
}
