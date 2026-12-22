// SwytchDrive desktop app. The window only calls the commands below; all logic is in
// swytchdrive-core, shared with the CLI. Secrets never reach the webview.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod power;
mod studio;
mod assistant_setup;
mod chat;
mod live;
mod specs;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use swytchdrive_core::{
    agent, drive::{AccountInfo, Item, Role}, human_bytes, job::{Job, Status}, plan::{Action, Mode, Plan}, summary, vault, Ctx,
};
use tauri::{Emitter, Manager, State};

#[derive(Default)]
struct AppState {
    scan: Mutex<Inventory>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

#[derive(Default, Clone)]
struct Inventory {
    source: String,
    items: Vec<Item>,
}

impl Inventory {
    fn verify(&self, source: &str) -> R<()> {
        if source.trim().is_empty() || !self.source.eq_ignore_ascii_case(source) {
            return Err("Source account changed. Scan again.".into());
        }
        Ok(())
    }
}

type R<T> = Result<T, String>;
/// Every error the window shows carries its code and fix when the catalogue knows it (B6b).
fn e<E: std::fmt::Display>(x: E) -> String {
    let msg = swytchdrive_core::errors::explain(&format!("{x:#}"));
    swytchdrive_core::applog::warn(format!("command failed: {msg}"));
    msg
}

/// Commands run on this runtime. Tokio gives it one worker per CPU, and the demo VM has one
/// CPU: a single command that blocks (a model reply can take minutes) then held the only
/// worker, and every other command, including the ones behind each screen, waited behind it.
/// A floor of workers keeps the window usable; long calls also go to the blocking pool.
const MIN_WORKERS: usize = 4;

fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(cpus.max(MIN_WORKERS))
        .thread_name("swytchdrive-cmd")
        .enable_all()
        .build()
}

/// Run blocking work (model calls, `swy`, Drive) on the blocking pool, never on a worker.
pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(e)?
}
fn ctx() -> R<Ctx> {
    Ctx::open().map_err(e)
}
fn role(s: &str) -> R<Role> {
    match s {
        "source" => Ok(Role::Source),
        "dest" => Ok(Role::Dest),
        _ => Err("unknown account".into()),
    }
}

#[derive(Serialize)]
struct Account {
    email: String,
    plan: String,
    used: String,
    drive: String,
    free: Option<String>,
    free_bytes: Option<u64>,
    used_bytes: u64,
    limit: Option<String>,
    limit_bytes: Option<u64>,
}
impl From<AccountInfo> for Account {
    fn from(a: AccountInfo) -> Self {
        Account {
            plan: a.plan_label(),
            used: human_bytes(a.usage),
            drive: human_bytes(a.usage_in_drive),
            free: a.free().map(human_bytes),
            free_bytes: a.free(),
            used_bytes: a.usage,
            limit: a.limit.map(human_bytes),
            limit_bytes: a.limit,
            email: a.email,
        }
    }
}

fn token_saved() -> bool {
    vault::secret_get("swytchcode-token").ok().flatten().is_some()
}

#[tauri::command]
async fn has_token() -> R<bool> {
    blocking(|| Ok(token_saved())).await
}

/// Forgets the saved key, so a browser sign-in (`swy login`) is used instead.
#[tauri::command]
async fn clear_token() -> R<()> {
    blocking(|| vault::secret_delete("swytchcode-token").map_err(e)).await
}

/// No pending login means the device already has a session.
#[derive(Serialize)]
struct PendingLogin {
    manual: Option<String>,
}

#[tauri::command]
async fn swytchcode_login() -> R<Option<PendingLogin>> {
    blocking(move || {
        let Some(link) = ctx()?.swy.login_start().map_err(e)? else { return Ok(None) };
        let manual = browser_handoff(link, manual_provider_login(), swytchdrive_core::open_in_browser)?;
        Ok(Some(PendingLogin { manual }))
    })
    .await
}

/// The Swytchcode account this device is signed in to with `swy login`, if any.
#[tauri::command]
async fn swytchcode_session() -> R<Option<String>> {
    blocking(move || {
        chat::forget_owner();
        Ok(ctx()?.swy.session())
    })
    .await
}

#[tauri::command]
async fn setup(token: Option<String>, workspace_name: Option<String>) -> R<()> {
    blocking(move || {
        chat::forget_owner();
        let mut c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let pack = c.methods.policies(swytchdrive_core::POLICIES);
        c.swy.check_existing_pack(&pack).map_err(|_| "Policy pack differs. The installed policy pack is from another SwytchDrive version or was edited. No rules replaced.".to_string())?;
        let candidate = candidate_key(token.as_deref())?;
        if let Some(t) = candidate {
            c.swy.token = Some(t.into());
        }
        if let Some(name) = workspace_name.as_deref() {
            validate_workspace(name)?;
            c.swy.init_project().map_err(|_| "Project setup failed. Check the local project.")?;
            if workspace(&c).is_some() {
                return Err("Workspace selection failed. Recheck the current workspace.".into());
            }
            c.swy.run(&["workspace", "use", name]).map_err(|_| "Workspace selection failed. Check the existing name and credentials.")?;
            if workspace(&c).as_deref() != Some(name) {
                return Err("Workspace selection failed. Recheck the local project.".into());
            }
        }
        c.swy.ensure_project(&c.methods.provider, &c.methods.all(), &c.methods.optional(), &pack)
            .map_err(|_| "Project setup failed. Check access, network, provider methods and workspace rules.")?;
        c.swy.validate_drive_policy(&c.methods).map_err(e)?;
        if !ready(&c) {
            return Err("Check the project workspace, methods and rule files.".into());
        }
        if c.swy.token.is_some() || environment_key() {
            c.swy.run(&["auth", "status", "--tenant", Role::Source.tenant()])
                .map_err(|_| "Tenant status failed. Check the workspace key, plan and network. No new key saved.")?;
        }
        if let Some(t) = candidate {
            vault::secret_set("swytchcode-token", t).map_err(|_| "Unlock credential storage and retry.")?;
            // One sign-in at a time. If this fails, the window finds both and asks which to keep.
            if c.swy.session().is_some() && c.swy.logout().is_err() {
                swytchdrive_core::applog::warn("the browser sign-in stayed after a key was saved");
            }
        }
        Ok(())
    })
    .await
}

/// The form the assistant wants shown above the chat box, if any.
#[tauri::command]
async fn agent_ask() -> R<Option<swytchdrive_core::mcp::AskRequest>> {
    blocking(move || {
        swytchdrive_core::mcp::AskRequest::load(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// Saved object storage endpoints (no keys exist in them).
#[tauri::command]
async fn list_endpoints() -> R<Vec<EndpointView>> {
    blocking(move || {
        let c = ctx()?;
        // The approved list lives in the objects Swytchcode project; none set up yet = none approved.
        let approved = swytchdrive_core::objects_gate::destinations(&c.objects_swy()).unwrap_or_default();
        Ok(swytchdrive_core::endpoints::list(&c.data_dir)
            .into_iter()
            .map(|saved| EndpointView { keys_saved: swytchdrive_core::endpoints::keys_saved(&saved), approved: approved.contains(&saved.approval), changed: !approved.contains(&saved.approval) && approved.iter().any(|x| swytchdrive_core::objects_gate::name_of(x) == saved.name), saved })
            .collect())
    })
    .await
}

#[derive(Serialize)]
struct EndpointView {
    #[serde(flatten)]
    saved: swytchdrive_core::endpoints::Saved,
    /// Both keys are in the keychain (never the keys themselves).
    keys_saved: bool,
    /// On the approved destination list the objects policy pack checks.
    approved: bool,
    /// Approved once, but its settings are different now. Copies to it are blocked.
    changed: bool,
}

/// Accounts › Test connection: one listing and one read, nothing written.
#[tauri::command]
async fn endpoint_test(name: String) -> R<swytchdrive_core::endpoints::Tested> {
    blocking(move || swytchdrive_core::endpoints::test(&ctx()?.data_dir, &name).map_err(e)).await
}

/// Approve an endpoint as a copy destination, or take the approval back. A person's click only:
/// the agent has no tool for it.
#[tauri::command]
async fn endpoint_destination(name: String, approved: bool) -> R<Vec<String>> {
    blocking(move || {
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let endpoint = swytchdrive_core::endpoints::load(&c.data_dir, &name).map_err(e)?;
        let swy = c.objects_swy();
        swytchdrive_core::objects_gate::setup(&swy).map_err(e)?;
        if approved { swytchdrive_core::objects_gate::approve(&swy, &endpoint) } else { swytchdrive_core::objects_gate::withdraw(&swy, &name) }.map_err(e)
    })
    .await
}

/// Forget a saved endpoint: its file, its keys and its approval. Nothing in the storage changes.
#[tauri::command]
async fn endpoint_remove(name: String) -> R<()> {
    blocking(move || {
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let swy = c.objects_swy();
        if swytchdrive_core::objects_gate::destinations(&swy).unwrap_or_default().iter().any(|x| swytchdrive_core::objects_gate::name_of(x) == name) {
            swytchdrive_core::objects_gate::withdraw(&swy, &name).map_err(e)?;
        }
        swytchdrive_core::endpoints::remove(&c.data_dir, &name).map(|_| ()).map_err(e)
    })
    .await
}

/// The key card: the person typed the access key pair into the app. Straight to the keychain
/// (or the passphrase vault); nothing is returned, logged or shown to the agent.
#[tauri::command]
async fn save_endpoint_keys(name: String, key_id: String, secret: String) -> R<()> {
    blocking(move || swytchdrive_core::endpoints::save_keys(&ctx()?.data_dir, &name, &key_id, &secret).map_err(e)).await
}

#[tauri::command]
async fn forget_endpoint_keys(name: String) -> R<()> {
    blocking(move || {
        let c = ctx()?;
        let saved = swytchdrive_core::endpoints::list(&c.data_dir).into_iter().find(|x| x.name == name).ok_or("No saved endpoint by that name.")?;
        swytchdrive_core::endpoints::forget_keys(&saved).map_err(e)
    })
    .await
}

#[derive(Serialize)]
struct EndpointSaved {
    saved: swytchdrive_core::endpoints::Saved,
    /// Destination only: added to the approved list the objects rule pack checks.
    approved: Option<bool>,
}

/// The person filled the account form for object storage. Same checks as an endpoint file;
/// a destination is also added to the approved list (a person's action, never the agent's).
#[tauri::command]
async fn save_endpoint(fields: serde_json::Map<String, serde_json::Value>, role: String) -> R<EndpointSaved> {
    blocking(move || {
        let c = ctx()?;
        let dest = match role.as_str() { "source" => false, "dest" => true, _ => return Err("Unknown account role.".into()) };
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let saved = swytchdrive_core::endpoints::save(&c.data_dir, fields).map_err(e)?;
        let approved = dest.then(|| {
            let swy = c.objects_swy();
            swytchdrive_core::objects_gate::setup(&swy).and_then(|_| swytchdrive_core::objects_gate::approve(&swy, &swytchdrive_core::endpoints::load(&c.data_dir, &saved.name)?)).is_ok()
        });
        Ok(EndpointSaved { saved, approved })
    })
    .await
}

/// The person answered (or dismissed) the form. The answer goes to the assistant as a message.
#[tauri::command]
async fn agent_ask_clear() -> R<()> {
    blocking(move || {
        swytchdrive_core::mcp::AskRequest::clear(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// "Not you?": end the Swytchcode browser session on this device. A saved key is kept;
/// forget it separately.
#[tauri::command]
async fn swytchcode_logout() -> R<()> {
    blocking(move || {
        chat::forget_owner();
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        if c.swy.session().is_some() {
            c.swy.logout().map_err(e)?;
        }
        Ok(())
    })
    .await
}

/// Both a key and a browser sign-in were found: keep the one the person chose.
#[tauri::command]
async fn keep_sign_in(keep: swytchdrive_core::SignIn) -> R<()> {
    blocking(move || {
        ctx()?.keep_sign_in(keep).map_err(e)?;
        chat::forget_owner();
        Ok(())
    })
    .await
}

/// Switch this device's project to another existing Swytchcode workspace, then reinstall the
/// methods and rules there. The policy pack is never replaced silently (see setup).
#[tauri::command]
async fn change_workspace(name: String) -> R<()> {
    blocking(move || {
        let name = name.trim().to_owned();
        validate_workspace(&name)?;
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        c.swy.init_project().map_err(|_| "Project setup failed. Check the local project.")?;
        c.swy.run(&["workspace", "use", &name]).map_err(|_| "Workspace selection failed. Check the name and your access.")?;
        if workspace(&c).as_deref() != Some(name.as_str()) {
            return Err("Workspace selection failed. Recheck the local project.".into());
        }
        let pack = c.methods.policies(swytchdrive_core::POLICIES);
        c.swy.ensure_project(&c.methods.provider, &c.methods.all(), &c.methods.optional(), &pack)
            .map_err(|_| "Workspace changed, but setup there failed. Open Setup and press Continue.")?;
        Ok(())
    })
    .await
}

/// The person chose to replace a differing pack: back it up, install this build's. Returns
/// the backup file name, if a pack was replaced. Setup runs again afterwards.
#[tauri::command]
async fn replace_policy_pack() -> R<Option<String>> {
    blocking(move || {
        let backup = ctx()?.replace_pack().map_err(|_| "Could not replace the policy pack. Stop active work and retry.")?;
        Ok(backup.and_then(|b| b.file_name().map(|n| n.to_string_lossy().into_owned())))
    })
    .await
}

fn candidate_key(token: Option<&str>) -> R<Option<&str>> {
    let value = token.map(str::trim);
    if value.is_some_and(|t| t.len() < 8 || t.chars().any(|c| c.is_whitespace() || c.is_control())) {
        return Err("Check the API key format.".into());
    }
    Ok(value)
}

fn environment_key() -> bool {
    std::env::var("SWYTCHCODE_TOKEN").is_ok_and(|v| !v.trim().is_empty())
}

fn validate_workspace(name: &str) -> R<()> {
    if name.is_empty() || name.len() > 128 || name.starts_with('-') || name.trim() != name || name.chars().any(char::is_control) {
        return Err("Workspace selection failed. Check the workspace name.".into());
    }
    Ok(())
}

pub(crate) fn workspace(c: &Ctx) -> Option<String> {
    let bytes = std::fs::read(c.swy.project.join(".swytchcode/tooling.json")).ok()?;
    let config: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let name = config["workspace"].as_str()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[tauri::command]
async fn drive_pairs() -> R<swytchdrive_core::pairs::Book> {
    blocking(move || {
        let c = ctx()?;
        let name = workspace(&c).ok_or("Workspace unavailable")?;
        swytchdrive_core::pairs::Book::read(&c.data_dir, &name).map_err(|_| "Cannot open presets for this workspace.".into())
    })
    .await
}

#[tauri::command]
async fn save_drive_pair(workspace_name: String, revision: String, index: Option<usize>, pair: swytchdrive_core::pairs::Pair) -> R<swytchdrive_core::pairs::Book> {
    blocking(move || {
        let c = ctx()?;
        if workspace(&c).as_deref() != Some(&workspace_name) {
            return Err("Workspace changed.".into());
        }
        swytchdrive_core::pairs::Book::save(&c.data_dir, &workspace_name, &revision, index, pair)
            .map_err(|_| "Cannot save preset. Check the fields or reopen presets when idle.".into())
    })
    .await
}

#[derive(Serialize)]
struct PairLine {
    #[serde(flatten)]
    line: swytchdrive_core::pairs::Line,
    size_text: Option<String>,
}

#[derive(Serialize)]
struct PairList {
    lines: Vec<PairLine>,
    items: usize,
    size: String,
}

/// Where the move of every saved pair stands (F-213). No Google call.
#[tauri::command]
async fn pair_progress() -> R<PairList> {
    blocking(move || {
        let c = ctx()?;
        let name = workspace(&c).ok_or("Workspace unavailable")?;
        let lines = swytchdrive_core::pairs::Book::read(&c.data_dir, &name).and_then(|b| b.progress(&c.data_dir)).map_err(e)?;
        Ok(PairList {
            items: lines.iter().filter_map(|l| l.items).sum(),
            size: human_bytes(lines.iter().filter_map(|l| l.size).fold(0, u64::saturating_add)),
            lines: lines.into_iter().map(|line| PairLine { size_text: line.size.map(human_bytes), line }).collect(),
        })
    })
    .await
}

/// Add pairs from the text of a CSV file the person picked.
#[tauri::command]
async fn add_drive_pairs(text: String) -> R<swytchdrive_core::pairs::Added> {
    blocking(move || {
        if text.len() > 1024 * 1024 {
            return Err("The file is larger than 1 MB. Is it the right one?".into());
        }
        let c = ctx()?;
        let name = workspace(&c).ok_or("Workspace unavailable")?;
        swytchdrive_core::pairs::Book::add_csv(&c.data_dir, &name, &text).map(|(_, added)| added).map_err(e)
    })
    .await
}

fn ready(c: &Ctx) -> bool {
    workspace(c).is_some() && c.swy.missing_methods(&c.methods.all()).is_empty()
        && std::fs::read_to_string(c.swy.policy_file("policies.json")).is_ok_and(|s| s == c.methods.policies(swytchdrive_core::POLICIES))
        && swytchdrive_core::swy::LIST_FILES.iter().all(|p| c.swy.policy_file(p).is_file())
}

#[tauri::command]
async fn operator_login() -> R<Option<String>> {
    blocking(move || {
        let c = ctx()?;
        if !ready(&c) {
            return Err("setup_required".into());
        }
        browser_handoff(c.operator_link().map_err(e)?, manual_provider_login(), swytchdrive_core::open_in_browser)
    })
    .await
}

/// Drive links are single-use. Return a manual link only on a remote desktop
/// without an opener. A successful dispatch never sends the URL to the webview.
#[tauri::command]
async fn connect(account: String) -> R<Option<String>> {
    blocking(move || {
        let c = ctx()?;
        let link = c.connect_link(role(&account)?).map_err(e)?;
        browser_handoff(link, manual_provider_login(), swytchdrive_core::open_in_browser)
    })
    .await
}

fn browser_handoff(link: String, manual: bool, open: impl FnOnce(&str) -> anyhow::Result<()>) -> R<Option<String>> {
    if manual {
        offer_link(&link);
        return Ok(Some(link));
    }
    open(&link).map_err(|_| "Browser launch failed.")?;
    Ok(None)
}

/// On the demo desktop no client may be listening for links. Copying the link hands it to the
/// viewer: the browser view then opens it, and TigerVNC leaves it ready to paste.
fn offer_link(link: &str) {
    #[cfg(target_os = "linux")]
    if demo_home() {
        let link = link.to_owned();
        gtk::glib::MainContext::default().invoke(move || {
            gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&link);
        });
    }
    let _ = link;
}

fn manual_login() -> bool {
    std::env::var("SWYTCHDRIVE_MANUAL_LOGIN").as_deref() == Ok("1")
}

fn manual_provider_login() -> bool {
    use_private_link(manual_login(), demo_home(), relay_present())
}

fn use_private_link(explicit: bool, demo: bool, relay: bool) -> bool {
    explicit || (demo && !relay)
}

fn demo_home() -> bool {
    std::env::var("SWYTCHDRIVE_HOME").as_deref() == Ok("/data/swytchdrive")
}

/// True while a client is listening for sign-in links. A killed client can leave the pipe behind,
/// and a link written there is lost, so ask the pipe itself: with no reader the open fails.
#[cfg(unix)]
fn listening(pipe: &std::path::Path) -> bool {
    use rustix::fs::{fstat, open, FileType, Mode, OFlags};
    open(pipe, OFlags::WRONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())
        .is_ok_and(|fd| fstat(&fd).is_ok_and(|s| FileType::from_raw_mode(s.st_mode).is_fifo()))
}

fn relay_present() -> bool {
    #[cfg(unix)]
    return listening(std::path::Path::new("/tmp/swytchdrive-browser/requests"));
    #[cfg(not(unix))]
    false
}

/// Polled by the UI after `connect`: succeeds once the right account is signed in.
#[tauri::command]
async fn confirm(account: String, email: String) -> R<Account> {
    blocking(move || {
        ctx()?.confirm(role(&account)?, &email).map(Into::into).map_err(e)
    })
    .await
}

#[tauri::command]
async fn disconnect(account: String) -> R<()> {
    blocking(move || {
        ctx()?.disconnect(role(&account)?).map_err(e)
    })
    .await
}

/// Start fresh: disconnect both Google accounts (Drive and Gmail) and drop the assistant's
/// waiting move request. With `sign_out`, also end the Swytchcode session and forget the saved
/// key. Files in Google and local records stay. Returns a note when only this device could be
/// reset because Swytchcode was out of reach.
#[tauri::command]
async fn start_fresh(sign_out: bool) -> R<Option<String>> {
    blocking(move || {
        let done = ctx()?.start_fresh(sign_out).map_err(e)?;
        if !done.failed.is_empty() {
            return Err(format!("Not fully reset: {}. Check access and retry.", done.failed.join(", ")));
        }
        Ok(done.server_kept.then(|| {
            "Signed out on this device. Swytchcode could not be reached with this sign-in, so it still holds the old Google connections until you connect again, which replaces them.".to_owned()
        }))
    })
    .await
}

#[derive(Serialize)]
struct Node {
    id: String,
    name: String,
    folder: bool,
    size: String,
    bytes: u64,
    /// Files inside (1 for a file) and how many of them can't move.
    files: usize,
    restricted: usize,
    /// Why the item itself stays in A, if it does.
    reason: Option<String>,
}

#[derive(Serialize)]
struct ScanView {
    files: usize,
    size: String,
    restricted: usize,
    top: Vec<Node>,
    /// Billed Swytchcode calls this scan made (0 when a saved scan was reused, F-134).
    calls: u64,
}

/// Scan A (read-only) and return the totals and the top level.
#[tauri::command]
async fn scan(app: tauri::AppHandle) -> R<ScanView> {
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
async fn scan_saved(app: tauri::AppHandle) -> R<Option<ScanView>> {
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

fn scan_view(items: &[Item]) -> R<ScanView> {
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
async fn children(folder: Option<String>, app: tauri::AppHandle) -> R<Vec<Node>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let items = state.scan.lock().unwrap_or_else(|p| p.into_inner());
        inventory_rows(&items.items, folder.as_deref())
    })
    .await
}

fn inventory_rows(items: &[Item], folder: Option<&str>) -> R<Vec<Node>> {
    rows_from_plan(items, folder, &Plan::build(items, &[], Mode::Transfer))
}

fn rows_from_plan(items: &[Item], folder: Option<&str>, plan: &Plan) -> R<Vec<Node>> {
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
struct PlanView {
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
fn plan_view(job: String, p: &Plan, fit: &swytchdrive_core::plan::Fit) -> PlanView {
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
async fn plan(select: Vec<String>, copy: bool, per: Option<HashMap<String, String>>, owned_only: Option<bool>, filter: Option<swytchdrive_core::filter::Filter>, app: tauri::AppHandle) -> R<PlanView> {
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
        let fit = p.fit(&b);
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
struct Matching {
    items: usize,
    size: String,
    of: usize,
}

/// How many files of a selection a filter keeps, from the scan in hand. No Google call.
#[tauri::command]
async fn filter_count(select: Vec<String>, filter: swytchdrive_core::filter::Filter, app: tauri::AppHandle) -> R<Matching> {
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

/// Ask a local agent to pick items. Returns only ids that exist in the scan.
#[tauri::command]
async fn agent_pick(which: String, ask: String, scope: Vec<String>, state: State<'_, AppState>) -> R<Vec<String>> {
    let a = agent::Agent::parse(&which).map_err(e)?;
    if state.running.load(Ordering::SeqCst) { return Err("A move is running.".into()); }
    let key = vault::secret_get(a.key_name()).map_err(e)?.ok_or("add the agent's API key first")?;
    let items = {
        let c = ctx()?;
        // The selection helper works on names; with Private names on it is off (SE-7).
        if swytchdrive_core::settings::Settings::load(&c.data_dir).private_names {
            return Err("Names are hidden from the agent, so it cannot pick by name. Choose folders in Scan, or change that in Settings, under Agent.".into());
        }
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        let source = c.drive().account(Role::Source).map_err(e)?;
        let inventory = state.scan.lock().unwrap_or_else(|p| p.into_inner());
        inventory.verify(&source.email)?;
        agent::selection_scope(&inventory.items, &scope).map_err(e)?
    };
    blocking(move || agent::pick(a.default_url(), a.model(), &key, &ask, &items).map_err(e)).await
}

/// Connect only to the selected built-in loopback port. No credentials or HTTP.
#[tauri::command]
async fn agent_port_open(which: String) -> R<bool> {
    blocking(move || {
        let agent = agent::Agent::parse(&which).map_err(e)?;
        Ok(agent.port_open())
    })
    .await
}

#[tauri::command]
async fn agent_key_status(which: String) -> R<bool> {
    blocking(move || {
        let a = agent::Agent::parse(&which).map_err(e)?;
        Ok(vault::secret_get(a.key_name()).map_err(e)?.is_some())
    })
    .await
}

#[tauri::command]
async fn forget_agent_key(which: String) -> R<()> {
    blocking(move || {
        let a = agent::Agent::parse(&which).map_err(e)?;
        let _lease = swytchdrive_core::lease::Lease::take(&ctx()?.data_dir).map_err(e)?;
        vault::secret_delete(a.key_name()).map_err(e)
    })
    .await
}

#[tauri::command]
async fn test_agent(which: String) -> R<()> {
    let a = agent::Agent::parse(&which).map_err(e)?;
    blocking(move || {
        let key = vault::secret_get(a.key_name()).map_err(e)?.ok_or("Save a gateway key first.")?;
        agent::probe(a, &key).map_err(e)
    })
    .await
}

/// Save the local assistant's API key in the keychain. The window never reads it back.
#[tauri::command]
async fn save_agent_key(which: String, key: String) -> R<()> {
    blocking(move || save_agent_key_now(&which, &key)).await
}

fn save_agent_key_now(which: &str, key: &str) -> R<()> {
    let a = agent::Agent::parse(which).map_err(e)?;
    let k = key.trim();
    if k.is_empty() {
        return Err("Enter the assistant's API key.".into());
    }
    let _lease = swytchdrive_core::lease::Lease::take(&ctx()?.data_dir).map_err(e)?;
    vault::secret_set(a.key_name(), k).map_err(e)
}

/// The move the assistant asked for, if any. Shown as an Approve/Deny card.
#[tauri::command]
async fn agent_request() -> R<Option<swytchdrive_core::mcp::MoveRequest>> {
    blocking(move || {
        swytchdrive_core::mcp::MoveRequest::load(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// The person's answer to the assistant's request. Approve returns the plan id to pass to
/// `start_move`, which still asks Telegram when it is set up. Deny just removes the request.
/// `seen` is the request the card showed; if the assistant replaced it since, nothing starts.
#[tauri::command]
async fn agent_request_decide(approve: bool, seen: swytchdrive_core::mcp::MoveRequest, confirmed_large: Option<bool>) -> R<Option<String>> {
    blocking(move || {
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        if approve {
            swytchdrive_core::mcp::MoveRequest::approve(&c.data_dir, &seen, confirmed_large.unwrap_or(false)).map(Some).map_err(e)
        } else {
            swytchdrive_core::mcp::MoveRequest::clear(&c.data_dir).map(|_| None).map_err(e)
        }
    })
    .await
}

#[tauri::command]
async fn policy_request() -> R<Option<swytchdrive_core::mcp::PolicyRequest>> {
    blocking(move || {
        swytchdrive_core::mcp::PolicyRequest::load(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// The person's answer to a policy preset the assistant proposed. Activate turns on exactly
/// those rules (only restrictions); Deny removes the proposal.
#[tauri::command]
async fn policy_request_decide(activate: bool, seen: swytchdrive_core::mcp::PolicyRequest, app: tauri::AppHandle) -> R<usize> {
    blocking(move || {
        let state = app.state::<AppState>();
        if state.running.load(Ordering::SeqCst) {
            return Err("Wait for the move to finish or pause it first.".into());
        }
        let c = ctx()?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(e)?;
        if activate {
            swytchdrive_core::mcp::PolicyRequest::approve(&c.data_dir, &seen).map_err(e)
        } else {
            swytchdrive_core::mcp::PolicyRequest::clear(&c.data_dir).map(|_| 0).map_err(e)
        }
    })
    .await
}

/// Start (or resume) the move in the background. Progress arrives as "progress" events. With
/// `first`, only that many files are copied and checked, before the full move (F-209).
#[tauri::command]
fn start_move(plan: String, first: Option<usize>, app: tauri::AppHandle, state: State<'_, AppState>) -> R<()> {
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
                Some(limit) => app.emit("paused-until", serde_json::json!({ "until": limit.until, "message": swytchdrive_core::errors::explain(&format!("{err:#}")) })),
                None => app.emit("failed", format!("{err:#}")),
            },
        };
    });
    Ok(())
}

#[tauri::command]
fn stop_move(state: State<'_, AppState>) {
    state.stop.store(true, Ordering::SeqCst);
}

/// Check B against the job. Read the outcome with `job_view`.
#[tauri::command]
async fn verify() -> R<()> {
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
async fn copy_again(ids: Vec<String>, app: tauri::AppHandle) -> R<usize> {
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
async fn remove_access(app: tauri::AppHandle) -> R<usize> {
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
async fn share_people() -> R<Vec<swytchdrive_core::people::Person>> {
    blocking(move || {
        let c = ctx()?;
        let job = Job::view(&c.data_dir).map_err(e)?.ok_or("Build a plan first.")?;
        Ok(swytchdrive_core::people::table(&job, &swytchdrive_core::people::listing(&c, |_| {}).map_err(e)?))
    })
    .await
}

#[derive(Serialize)]
struct Refused {
    path: String,
    who: String,
    why: String,
}

/// Give people the planned access the move did not get to, and say who is still without it.
#[tauri::command]
async fn share_again(app: tauri::AppHandle) -> R<Vec<Refused>> {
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
struct GroupView {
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
struct Row {
    id: String,
    path: String,
    action: &'static str,
    status: Status,
    note: Option<String>,
    size: String,
    checksum: bool,
}

#[derive(Serialize)]
struct JobView {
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

fn action_name(a: &Action) -> &'static str {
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
async fn mail_line() -> R<Option<swytchdrive_core::history::Past>> {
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
async fn past_moves() -> R<Vec<swytchdrive_core::history::Past>> {
    blocking(|| Ok(swytchdrive_core::history::list(&ctx()?.data_dir))).await
}

/// Take an unfinished earlier move up again.
#[tauri::command]
async fn resume_past(id: String) -> R<()> {
    blocking(move || swytchdrive_core::history::resume(&ctx()?.data_dir, &id).map_err(e)).await
}

/// Keep the rows a screen asked for: all, failed, waiting, done or skipped, plus a text search.
fn row_matches(x: &swytchdrive_core::job::Entry, filter: &str, query: &str, trial: &[String]) -> bool {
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
async fn job_view(filter: String, query: String, offset: usize, limit: usize, past: Option<String>) -> R<Option<JobView>> {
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
                note: x.note.clone(),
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
struct Doctor {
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

/// First run: is the Swytchcode CLI there, and is a key saved?
#[tauri::command]
async fn doctor() -> R<Doctor> {
    blocking(|| Ok(doctor_now())).await
}

fn doctor_now() -> Doctor {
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
struct Accounts {
    source_issue: bool,
    dest_issue: bool,
    source: Option<Account>,
    dest: Option<Account>,
}

/// Fresh read-only assessment independent of the saved job.
#[tauri::command]
async fn assistant_copy_preview() -> R<swytchdrive_core::preflight::Report> {
    blocking(move || {
        ctx()?.preview_all_copies().map_err(|_| "Cannot preview. Check accounts, rules and active jobs.".into())
    })
    .await
}

#[tauri::command]
async fn drive_preflight() -> R<swytchdrive_core::preflight::Report> {
    blocking(move || {
        let c = ctx()?;
        c.preflight(None).map_err(|_| "Drive checks incomplete. Review the local pack, write lists and both connections.".into())
    })
    .await
}

#[tauri::command]
async fn accounts() -> R<Accounts> {
    blocking(move || {
        let c = ctx()?;
        let d = c.drive();
        let source = d.account(Role::Source);
        let dest = d.account(Role::Dest);
        Ok(Accounts {
            source_issue: source.is_err(), dest_issue: dest.is_err(),
            source: source.ok().map(Into::into), dest: dest.ok().map(Into::into),
        })
    })
    .await
}

#[derive(Serialize)]
struct Rule {
    id: String,
    effect: String,
    text: String,
    targets: Vec<String>,
}

/// The rule pack SwytchDrive installs into Swytchcode, for the read-only Rules view.
#[tauri::command]
fn rules() -> R<Vec<Rule>> {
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
struct SettingsInfo {
    data_dir: String,
    project: String,
    telegram: bool,
    version: &'static str,
}

#[tauri::command]
async fn settings_info() -> R<SettingsInfo> {
    blocking(|| {
        let c = ctx()?;
        Ok(SettingsInfo { data_dir: c.data_dir.display().to_string(), project: c.swy.project.display().to_string(), telegram: swytchdrive_core::approve::Telegram::load().map_err(e)?.is_some(), version: env!("CARGO_PKG_VERSION") })
    })
    .await
}

/// Swytchcode calls this month against the plan's limit, for the small indicator (F-189). Reads
/// two small files: no swy process and no call.
#[tauri::command]
async fn swytchcode_usage() -> R<swytchdrive_core::usage::Meter> {
    blocking(|| Ok(swytchdrive_core::usage::meter(&ctx()?.data_dir))).await
}

#[derive(Serialize)]
struct Export {
    count: usize,
    path: String,
}

/// Redacted CSV of the job's items: ids, actions and outcomes, no file names or tokens.
#[tauri::command]
async fn export_audit(filter: String) -> R<Export> {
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
struct Calls {
    /// Calls that belong to another Swytchcode account, not listed.
    others: usize,
    total: usize,
    matched: usize,
    rows: Vec<swytchdrive_core::audit::Event>,
}

/// The calls of the account in use, with those that name no account, and how many are left out.
fn my_calls<'a>(log: &'a [swytchdrive_core::audit::Event], dir: &std::path::Path) -> (Vec<&'a swytchdrive_core::audit::Event>, usize) {
    let now = swytchdrive_core::history::current(dir);
    let mine: Vec<_> = log.iter().filter(|x| swytchdrive_core::history::mine(x.account.as_deref(), now.as_deref())).collect();
    let others = log.len() - mine.len();
    (mine, others)
}

/// One row per Swytchcode call, newest first. `decision`: all, ALLOW, BLOCK or REQUIRES APPROVAL.
/// `query` keeps calls whose target id or method contains it.
#[tauri::command]
async fn calls(decision: String, query: Option<String>, offset: usize, limit: usize) -> R<Calls> {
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
struct SignedExport {
    path: String,
    signer: String,
}

/// A one-page move report signed with ML-DSA-65 and Ed25519 (F-108), in exports/.
#[tauri::command]
async fn signed_report() -> R<SignedExport> {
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
async fn export_diagnostics() -> R<Export> {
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
async fn data_key() -> R<String> {
    blocking(move || swytchdrive_core::vault::key_id_hex().map_err(e)).await
}

/// Make a new data key and rewrite state with it (SE-2). Refused while a move or scan holds the lease.
#[tauri::command]
async fn rotate_data_key(state: State<'_, AppState>) -> R<swytchdrive_core::keys::Rotation> {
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
async fn audit_integrity() -> R<swytchdrive_core::audit::Integrity> {
    blocking(move || swytchdrive_core::audit::verify(&ctx()?.data_dir).map_err(|_| "Cannot read the calls log. Check the data folder.".into())).await
}

/// Every call as redacted CSV or JSON Lines in the data folder's exports.
#[tauri::command]
async fn export_calls(format: String) -> R<Export> {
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

#[derive(Serialize)]
struct Review {
    id: String,
    actor: String,
    source: String,
    rows: Vec<ReviewRow>,
}
#[derive(Serialize)]
struct ReviewRow {
    item: String,
    path: String,
}

/// Ownership requests waiting for B: the exact list B reviews, and its id.
#[tauri::command]
async fn ownership_review() -> R<Option<Review>> {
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
async fn accept_ownership(review: String, app: tauri::AppHandle) -> R<usize> {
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

// ---- Cleanup of A (optional, off by default) ----

#[derive(Serialize)]
struct CleanupInfo {
    enabled: bool,
    trashed: usize,
    kept: usize,
    source: String,
    dest: String,
    groups: Vec<swytchdrive_core::cleanup::Group>,
}

#[tauri::command]
async fn cleanup_info() -> R<Option<CleanupInfo>> {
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
async fn cleanup_enable(on: bool) -> R<()> {
    blocking(move || {
        swytchdrive_core::cleanup::set_enabled(&ctx()?.config_dir, on).map_err(e)
    })
    .await
}

/// Keep a reviewed group's originals in A.
#[tauri::command]
async fn cleanup_keep(review: String) -> R<usize> {
    blocking(move || {
        let c = ctx()?;
        let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
        job.keep_group(&review, &c.data_dir).map_err(e)
    })
    .await
}

/// Trash a reviewed group's originals in A, rechecking each file first. `stop_move` pauses it.
#[tauri::command]
async fn cleanup_trash(review: String, app: tauri::AppHandle) -> R<swytchdrive_core::cleanup::Report> {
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

// ---- Gmail ----

#[derive(Serialize)]
struct Mailbox {
    email: String,
    total: u64,
}

#[derive(Serialize)]
struct Mailboxes {
    source: Option<Mailbox>,
    dest: Option<Mailbox>,
}

/// Which Gmail mailboxes are connected. A mailbox that can't be read shows as not connected.
#[tauri::command]
async fn mail_accounts() -> R<Mailboxes> {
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
async fn mail_connect(account: String) -> R<Option<String>> {
    blocking(move || {
        let c = ctx()?;
        c.setup_mail().map_err(e)?;
        let link = c.connect_mail_link(role(&account)?).map_err(e)?;
        browser_handoff(link, manual_provider_login(), swytchdrive_core::open_in_browser)
    })
    .await
}

#[tauri::command]
async fn mail_confirm(account: String, email: String) -> R<Mailbox> {
    blocking(move || {
        let (email, total) = ctx()?.confirm_mail(role(&account)?, &email).map_err(e)?;
        Ok(Mailbox { email, total })
    })
    .await
}

#[derive(Serialize, Clone)]
struct MailView {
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

fn mail_view(j: &swytchdrive_core::mail::MailJob) -> MailView {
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
async fn mail_settle(ids: Vec<String>, found: swytchdrive_core::mail::Found, app: tauri::AppHandle) -> R<MailView> {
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
async fn mail_plan(query: String, app: tauri::AppHandle) -> R<MailView> {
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
async fn mail_status() -> R<Option<MailView>> {
    blocking(move || {
        let c = ctx()?;
        Ok(swytchdrive_core::mail::MailJob::load(&c.data_dir).map_err(e)?.as_ref().map(mail_view))
    })
    .await
}

/// Run the mail move in the background. Events: mail-progress, mail-finished, mail-failed.
#[tauri::command]
fn mail_start(plan: String, app: tauri::AppHandle, state: State<'_, AppState>) -> R<()> {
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
            Err(err) => app.emit("mail-failed", format!("{err:#}")),
        };
    });
    Ok(())
}

#[tauri::command]
async fn mail_verify(app: tauri::AppHandle) -> R<MailView> {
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

// Xvnc runs without a window manager. React to server geometry, never to
// window resize events, so a viewer resize cannot feed back into itself.
#[cfg(target_os = "linux")]
fn fit_vnc(window: gtk::ApplicationWindow) {
    use gtk::prelude::*;
    let Some(screen) = GtkWindowExt::screen(&window) else { return };
    let weak = window.downgrade();
    let fit = move |screen: &gtk::gdk::Screen| {
        let Some(window) = weak.upgrade() else { return };
        if let Some(monitor) = screen.display().monitor(0) {
            let bounds = monitor.geometry();
            window.move_(bounds.x(), bounds.y());
            window.resize(bounds.width(), bounds.height());
        }
    };
    fit(&screen);
    screen.connect_size_changed(fit);
}

fn main() {
    // The agent sandbox runs this program inside itself (see core::jail).
    #[cfg(unix)]
    swytchdrive_core::jail::helper_main();
    swytchdrive_core::applog::set_source(match std::env::args().nth(1).as_deref() {
        Some("mcp") => "mcp",
        Some("bg-run") => "bg",
        _ => "app",
    });
    // Agentic mode: Hermes starts this binary as its only tool server. With --socket it is
    // only a bridge to the tools this app already serves; it opens no state of its own.
    #[cfg(unix)]
    if std::env::args().nth(1).as_deref() == Some("mcp") && std::env::args().nth(2).as_deref() == Some("--socket") {
        let socket = std::path::PathBuf::from(std::env::args_os().nth(3).unwrap_or_default());
        if let Err(err) = swytchdrive_core::sandbox::check_socket(&socket).and_then(|()| swytchdrive_core::sandbox::bridge(&socket)) {
            eprintln!("{err:#}");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        if let Err(err) = swytchdrive_core::mcp::serve(std::io::stdin().lock(), std::io::stdout().lock()) {
            eprintln!("{err:#}");
            std::process::exit(1);
        }
        return;
    }
    // A background scan or verify the agent started runs here, detached (see core::bg).
    if std::env::args().nth(1).as_deref() == Some("bg-run") {
        if let Err(err) = swytchdrive_core::mcp::run_background(&std::env::args().nth(2).unwrap_or_default()) {
            eprintln!("{err:#}");
            std::process::exit(1);
        }
        return;
    }
    let commands = runtime().expect("start the command runtime");
    tauri::async_runtime::set(commands.handle().clone());
    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|_app| {
            live::watch(_app.handle().clone());
            #[cfg(target_os = "linux")]
            if std::env::var("SWYTCHDRIVE_FIT_VNC").as_deref() == Ok("1") {
                use tauri::Manager;
                if let Some(main) = _app.get_webview_window("main") {
                    fit_vnc(main.gtk_window()?);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            studio::studio_library, studio::studio_validate, studio::studio_update, studio::studio_preview, studio::studio_suggest,
            assistant_copy_preview, drive_preflight, drive_pairs, save_drive_pair, pair_progress, add_drive_pairs, has_token, clear_token, replace_policy_pack, agent_ask, agent_ask_clear, list_endpoints, endpoint_test, endpoint_destination, endpoint_remove, save_endpoint, save_endpoint_keys, forget_endpoint_keys, swytchcode_logout, keep_sign_in, change_workspace, operator_login, swytchcode_login, swytchcode_session, setup, connect, confirm, disconnect, start_fresh, scan, scan_saved, children, plan, filter_count, agent_pick, agent_key_status, forget_agent_key, test_agent, agent_port_open, chat::agent_chat, chat::chat_list, chat::chat_open, chat::chat_note, chat::chat_delete, chat::chat_rename, chat::chat_stop, live::app_settings, live::save_app_settings, live::save_private_names, live::save_shared_drives, live::readiness, agent_request, agent_request_decide, policy_request, policy_request_decide, start_move, stop_move, verify, copy_again, remove_access, share_people, share_again, specs::spec_current, specs::spec_save, specs::plan_from_spec, specs::objects_plan_from_spec, specs::objects_status, specs::objects_start, specs::objects_verify,
            assistant_setup::start_hermes, assistant_setup::hermes_status, assistant_setup::stop_hermes, assistant_setup::hermes_sign_in, assistant_setup::save_gemini_key, assistant_setup::gemini_key_status, assistant_setup::forget_gemini_key, assistant_setup::assistant_cli, assistant_setup::assistant_install, power::console, job_view, mail_line, past_moves, resume_past, doctor, accounts, rules, settings_info, swytchcode_usage, export_audit, save_agent_key,
            calls, export_calls, audit_integrity, data_key, rotate_data_key, signed_report, export_diagnostics, ownership_review, accept_ownership,
            cleanup_info, cleanup_enable, cleanup_keep, cleanup_trash,
            mail_accounts, mail_connect, mail_confirm, mail_plan, mail_status, mail_start, mail_verify, mail_settle
        ])
        .build(tauri::generate_context!())
        .expect("failed to start SwytchDrive")
        .run(|_, event| {
            // A gateway started by this app must not outlive it.
            if let tauri::RunEvent::Exit = event {
                assistant_setup::stop_gateway();
            }
        });
}

#[cfg(test)]
mod tests {
    /// F-89: every async command runs its work through `blocking`, so slow swy, Drive, keychain
    /// or file work can't use up the command workers either. Sync commands run on the window's
    /// main thread, so only instant ones may stay sync.
    #[test]
    fn commands_never_block_the_window() {
        const SYNC_OK: &[&str] = &["start_move", "stop_move", "rules", "mail_start", "assistant_cli", "objects_start", "objects_verify"];
        // agent_pick takes the lease and reads the scan first (quick), then calls the model via blocking().
        for src in [include_str!("main.rs"), include_str!("chat.rs"), include_str!("assistant_setup.rs"), include_str!("studio.rs"), include_str!("power.rs"), include_str!("live.rs")] {
            for (at, _) in src.match_indices("#[tauri::command]\n") {
                let rest = &src[at..];
                let head = rest.lines().nth(1).unwrap();
                let name = head.split("fn ").nth(1).unwrap().split('(').next().unwrap();
                let body = &rest[..rest.find("\n}\n").unwrap()];
                if head.contains("async fn") {
                    assert!(body.contains("blocking("), "{name} must run its work through blocking()");
                } else {
                    assert!(SYNC_OK.contains(&name), "{name} runs on the main thread; make it async with blocking()");
                }
            }
        }
    }

    // F-88: on a one-CPU machine a chat turn that blocked its worker froze every other command.
    // Here one task blocks a worker until a second task runs; with a single worker it never would.
    #[test]
    fn a_blocked_command_does_not_stall_the_others() {
        let rt = super::runtime().unwrap();
        assert!(rt.metrics().num_workers() >= super::MIN_WORKERS);
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let stuck = rt.spawn(async move { rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok() });
        std::thread::sleep(std::time::Duration::from_millis(50));
        rt.spawn(async move { tx.send(()).unwrap() });
        assert!(rt.block_on(stuck).unwrap(), "second command waited behind the blocked one");
    }

    // More slow calls than workers must all run at once: they live on the blocking pool.
    #[test]
    fn slow_work_runs_off_the_command_workers() {
        use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
        let rt = super::runtime().unwrap();
        tauri::async_runtime::set(rt.handle().clone());
        let n = rt.metrics().num_workers() + 1;
        let started = Arc::new(AtomicUsize::new(0));
        let calls: Vec<_> = (0..n).map(|_| {
            let started = started.clone();
            rt.spawn(super::blocking(move || {
                started.fetch_add(1, Ordering::SeqCst);
                let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while started.load(Ordering::SeqCst) < n && std::time::Instant::now() < until {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Ok(started.load(Ordering::SeqCst) >= n)
            }))
        }).collect();
        for call in calls {
            assert!(rt.block_on(call).unwrap().unwrap(), "slow calls queued behind each other");
        }
    }
    #[test]
    fn scans_require_the_original_source() {
        let inventory = super::Inventory { source: "a@example.com".into(), items: vec![] };
        assert!(inventory.verify("A@example.com").is_ok());
        assert!(inventory.verify("b@example.com").is_err());
        assert!(super::Inventory::default().verify("").is_err());
    }

    #[test]
    fn manual_override_takes_priority_over_demo_relay() {
        for demo in [false, true] {
            for relay in [false, true] {
                assert!(super::use_private_link(true, demo, relay));
            }
        }
        assert!(!super::use_private_link(false, false, false));
        assert!(!super::use_private_link(false, false, true));
        assert!(super::use_private_link(false, true, false));
        assert!(!super::use_private_link(false, true, true));
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_nobody_reads_is_not_a_listener() {
        let dir = std::env::temp_dir().join(format!("sd-relay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pipe = dir.join("requests");
        assert!(!super::listening(&pipe));
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        assert!(!super::listening(&pipe), "left behind by a killed client");
        let reader = std::fs::OpenOptions::new().read(true).write(true).open(&pipe).unwrap();
        assert!(super::listening(&pipe));
        drop(reader);
        std::fs::write(dir.join("plain"), "").unwrap();
        assert!(!super::listening(&dir.join("plain")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn browser_handoff_uses_one_channel() {
        let manual = super::browser_handoff("private".into(), true, |_| panic!("manual mode must not dispatch"));
        assert_eq!(manual.unwrap().as_deref(), Some("private"));
        let mut sent = false;
        let auto = super::browser_handoff("private".into(), false, |_| { sent = true; Ok(()) });
        assert!(sent && auto.unwrap().is_none());
        let failure = super::browser_handoff("private".into(), false, |_| anyhow::bail!("private"));
        assert_eq!(failure.unwrap_err(), "Browser launch failed.");
    }

    #[test]
    fn workspace_is_a_single_name_and_never_a_flag() {
        assert!(super::validate_workspace("my-drive").is_ok());
        for bad in ["", " --create", "--create", "one\ntwo", "work\0space"] {
            assert!(super::validate_workspace(bad).is_err());
        }
    }

    #[test]
    fn keys_are_optional_and_errors_do_not_echo_input() {
        assert_eq!(super::candidate_key(None).unwrap(), None);
        assert_eq!(super::candidate_key(Some(" abcdefgh ")).unwrap(), Some("abcdefgh"));
        for bad in ["short", "secret value", "secret\0value"] {
            assert_eq!(super::candidate_key(Some(bad)).unwrap_err(), "Check the API key format.");
        }
    }
}
