// SwytchDrive desktop app. The window only calls the commands below; all logic is in
// swytchdrive-core, shared with the CLI. Secrets never reach the webview.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use swytchdrive_core::{
    agent, drive::{AccountInfo, Item, Role}, human_bytes, job::Job, plan::{Action, Mode, Plan}, vault, Ctx,
};
use tauri::{Emitter, State};

#[derive(Default)]
struct AppState {
    scan: Mutex<Vec<Item>>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

type R<T> = Result<T, String>;
fn e<E: std::fmt::Display>(x: E) -> String {
    format!("{x:#}")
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
}
impl From<AccountInfo> for Account {
    fn from(a: AccountInfo) -> Self {
        Account {
            plan: a.plan_label(),
            used: human_bytes(a.usage),
            drive: human_bytes(a.usage_in_drive),
            free: a.free().map(human_bytes),
            free_bytes: a.free(),
            email: a.email,
        }
    }
}

#[tauri::command]
fn has_token() -> bool {
    vault::secret_get("swytchcode-token").ok().flatten().is_some()
}

#[tauri::command]
fn save_token(token: String) -> R<()> {
    let t = token.trim();
    if t.len() < 8 {
        return Err("that doesn't look like a Swytchcode token".into());
    }
    vault::secret_set("swytchcode-token", t).map_err(e)
}

#[tauri::command]
async fn setup() -> R<()> {
    ctx()?.setup().map_err(e)
}

/// Opens Google sign-in (via Swytchcode) in the user's normal browser. Returns the link too,
/// so the window can show it if no browser could be opened.
#[tauri::command]
async fn connect(account: String) -> R<String> {
    let c = ctx()?;
    let link = c.connect_link(role(&account)?).map_err(e)?;
    let _ = swytchdrive_core::open_in_browser(&link);
    Ok(link)
}

/// Polled by the UI after `connect`: succeeds once the right account is signed in.
#[tauri::command]
async fn confirm(account: String, email: String) -> R<Account> {
    ctx()?.confirm(role(&account)?, &email).map(Into::into).map_err(e)
}

#[tauri::command]
async fn disconnect(account: String) -> R<()> {
    ctx()?.disconnect(role(&account)?).map_err(e)
}

#[derive(Serialize)]
struct Node {
    id: String,
    name: String,
    folder: bool,
    size: String,
    bytes: u64,
}

/// Scan A (read-only) and return the top level.
#[tauri::command]
async fn scan(state: State<'_, AppState>) -> R<Vec<Node>> {
    let items = ctx()?.drive().scan(Role::Source, |_| {}).map_err(e)?;
    *state.scan.lock().unwrap() = items;
    children(None, state)
}

/// Folder contents with total sizes (a folder's size includes everything inside it).
#[tauri::command]
fn children(folder: Option<String>, state: State<'_, AppState>) -> R<Vec<Node>> {
    let items = state.scan.lock().unwrap();
    let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    let mut out: Vec<Node> = items
        .iter()
        .filter(|i| match &folder {
            Some(f) => i.parents.iter().any(|p| p == f),
            None => !i.parents.iter().any(|p| ids.contains(p.as_str())),
        })
        .map(|i| {
            let bytes = if i.is_folder() { Plan::build(&items, std::slice::from_ref(&i.id), Mode::Transfer).bytes() } else { i.bytes };
            Node { id: i.id.clone(), name: i.name.clone(), folder: i.is_folder(), size: human_bytes(bytes), bytes }
        })
        .collect();
    out.sort_by(|a, b| b.folder.cmp(&a.folder).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

#[derive(Serialize)]
struct PlanView {
    folders: usize,
    transfer: usize,
    copy: usize,
    skipped: Vec<String>,
    needed: String,
    free: Option<String>,
    margin: String,
    fits: bool,
}

/// Build the plan for the ticked ids and check B's space. Saves it if it fits. Changes nothing in Drive.
#[tauri::command]
async fn plan(select: Vec<String>, copy: bool, state: State<'_, AppState>) -> R<PlanView> {
    let c = ctx()?;
    let items = state.scan.lock().unwrap().clone();
    if items.is_empty() {
        return Err("scan first".into());
    }
    let p = Plan::build(&items, &select, if copy { Mode::Copy } else { Mode::Transfer });
    let d = c.drive();
    let (a, b) = (d.account(Role::Source).map_err(e)?, d.account(Role::Dest).map_err(e)?);
    if a.email == b.email {
        return Err("source and destination are the same account".into());
    }
    let fit = p.fit(&b);
    if fit.fits {
        Job::new(&p, &a.email, &b.email).save(&c.data_dir).map_err(e)?;
    }
    Ok(PlanView {
        folders: p.count(|x| *x == Action::Folder),
        transfer: p.count(|x| *x == Action::Transfer),
        copy: p.count(|x| *x == Action::Copy),
        skipped: p.items.iter().filter_map(|i| if let Action::Skip(r) = &i.action { Some(format!("{}: {r}", i.path)) } else { None }).take(50).collect(),
        needed: human_bytes(fit.needed),
        free: fit.free.map(human_bytes),
        margin: human_bytes(fit.margin),
        fits: fit.fits,
    })
}

/// Ask a local agent to pick items. Returns only ids that exist in the scan.
#[tauri::command]
async fn agent_pick(which: String, ask: String, url: Option<String>, key: Option<String>, state: State<'_, AppState>) -> R<Vec<String>> {
    let a = agent::Agent::parse(&which).map_err(e)?;
    if let Some(k) = key.filter(|k| !k.trim().is_empty()) {
        vault::secret_set(a.key_name(), k.trim()).map_err(e)?;
    }
    let key = vault::secret_get(a.key_name()).map_err(e)?.ok_or("add the agent's API key first")?;
    let items = state.scan.lock().unwrap().clone();
    agent::pick(url.as_deref().unwrap_or(a.default_url()), &key, &ask, &items).map_err(e)
}

/// One chat turn with the local assistant. It sees the job's counts and error notes only.
#[tauri::command]
async fn agent_chat(which: String, history: Vec<(String, String)>) -> R<String> {
    let a = agent::Agent::parse(&which).map_err(e)?;
    let key = vault::secret_get(a.key_name()).map_err(e)?.ok_or("add the agent's API key first (step 3)")?;
    let c = ctx()?;
    let context = match Job::load(&c.data_dir).map_err(e)? {
        Some(job) => {
            let notes: Vec<String> = job.entries.iter().filter_map(|x| x.note.as_ref().map(|n| format!("{}: {n}", x.path))).take(20).collect();
            serde_json::json!({ "progress": job.progress(), "problems": notes })
        }
        None => serde_json::json!({ "progress": "no plan yet" }),
    };
    agent::chat(a.default_url(), &key, &context, &history).map_err(e)
}

/// Start (or resume) the move in the background. Progress arrives as "progress" events.
#[tauri::command]
fn start_move(app: tauri::AppHandle, state: State<'_, AppState>) -> R<()> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("already running".into());
    }
    state.stop.store(false, Ordering::SeqCst);
    let (stop, running) = (state.stop.clone(), state.running.clone());
    std::thread::spawn(move || {
        let result = (|| -> anyhow::Result<Job> {
            let c = Ctx::open()?;
            let mut job = Job::load(&c.data_dir)?.ok_or_else(|| anyhow::anyhow!("no plan saved"))?;
            if let Some(tg) = swytchdrive_core::approve::Telegram::load()? {
                let mut p = job.progress();
                let fp = swytchdrive_core::approve::fingerprint(&job);
                p.current = format!("Waiting for Approve on Telegram (plan {fp})");
                let _ = app.emit("progress", &p);
                let summary = format!("SwytchDrive wants to move {} items ({} left) from {} to {}.", p.total, p.total - p.done, job.source_email, job.dest_email);
                match tg.ask(&summary, &fp, std::time::Duration::from_secs(600))? {
                    swytchdrive_core::approve::Decision::Approved => {}
                    d => anyhow::bail!("not approved ({d:?}); nothing was moved"),
                }
            }
            job.run(&c.drive(), &c.data_dir, &stop, |p| {
                let _ = app.emit("progress", p);
            })?;
            Ok(job)
        })();
        running.store(false, Ordering::SeqCst);
        let _ = match result {
            Ok(job) => {
                let notes: Vec<String> = job.entries.iter().filter_map(|x| x.note.as_ref().map(|n| format!("{}: {n}", x.path))).take(50).collect();
                app.emit("finished", serde_json::json!({ "progress": job.progress(), "notes": notes }))
            }
            Err(err) => app.emit("failed", format!("{err:#}")),
        };
    });
    Ok(())
}

#[tauri::command]
fn stop_move(state: State<'_, AppState>) {
    state.stop.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn verify() -> R<String> {
    let c = ctx()?;
    let mut job = Job::load(&c.data_dir).map_err(e)?.ok_or("no move yet")?;
    job.verify(&c.drive(), &c.data_dir).map_err(e)?;
    let ok = job.entries.iter().filter(|x| x.status == swytchdrive_core::job::Status::Verified).count();
    Ok(format!("{ok} of {} items verified in {}", job.progress().total, job.dest_email))
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            has_token, save_token, setup, connect, confirm, disconnect, scan, children, plan, agent_pick, agent_chat, start_move, stop_move, verify
        ])
        .run(tauri::generate_context!())
        .expect("failed to start SwytchDrive");
}
