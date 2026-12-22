// Assistant chats: saved per Swytchcode account (see swytchdrive_core::chats), so a reload or
// a restart never loses a conversation, and the work done in each chat stays with it.
use super::{blocking, ctx, e, workspace, R};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::Emitter;
use std::time::{Duration, Instant};
use swytchdrive_core::{agent, chats::{Chat, Store, Summary}, job::Job, trace::{Step, Trace}, vault, Ctx};

// `swy whoami` is a process start, so the account behind the chats is cached briefly and
// forgotten whenever someone signs in, signs out or runs setup.
static OWNER: Mutex<Option<(Instant, String)>> = Mutex::new(None);
// One chat file is read and replaced at a time, so a note saved during a long reply survives.
static WRITE: Mutex<()> = Mutex::new(());

// Set by Stop. The streaming turn checks it between events and closes the connection.
static STOP: AtomicBool = AtomicBool::new(false);

/// Stop the reply that is streaming now. The gateway ends its run when the connection closes.
#[tauri::command]
pub async fn chat_stop() -> R<()> {
    blocking(|| {
        STOP.store(true, Ordering::Relaxed);
        Ok(())
    })
    .await
}

#[derive(Serialize, Clone)]
struct Progress {
    chat: String,
    #[serde(flatten)]
    live: agent::Live,
}

/// A tool step as it stands now, in plain words.
#[derive(Serialize, Clone)]
struct StepNow {
    chat: String,
    id: String,
    #[serde(flatten)]
    step: Step,
}

/// The reply being made: its window, its chat and what the agent did so far. The gateway's stream
/// and the app's own tool server both add to it (F-188).
struct Running {
    app: tauri::AppHandle,
    chat: String,
    trace: Trace,
}
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

impl Running {
    fn show(&self, id: String, step: Step) {
        let _ = self.app.emit("chat-live", StepNow { chat: self.chat.clone(), id, step });
    }
}

/// The app's tool server answered the agent: say in the chat what came back.
pub fn tool_answered(name: &str, answer: Result<&serde_json::Value, &str>) {
    if let Some(r) = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
        if let Some((id, step)) = r.trace.answered(name, answer) {
            r.show(id, step);
        }
    }
}

pub fn forget_owner() {
    *OWNER.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

fn store(c: &Ctx) -> R<Store> {
    let mut cached = OWNER.lock().unwrap_or_else(|p| p.into_inner());
    let owner = match cached.as_ref() {
        Some((at, owner)) if at.elapsed() < Duration::from_secs(60) => owner.clone(),
        _ => {
            let owner = swytchdrive_core::chats::owner_key(c.active_session().as_deref(), workspace(c).as_deref());
            *cached = Some((Instant::now(), owner.clone()));
            owner
        }
    };
    Store::open(&c.data_dir, &owner).map_err(|_| "Cannot open saved chats.".into())
}

/// Saved chats for the signed-in Swytchcode account, newest first.
#[tauri::command]
pub async fn chat_list(query: Option<String>) -> R<Vec<Summary>> {
    blocking(move || store(&ctx()?)?.list(query.as_deref()).map_err(|_| "Cannot read saved chats.".into())).await
}

/// Give a chat the person's own title.
#[tauri::command]
pub async fn chat_rename(id: String, title: String) -> R<()> {
    blocking(move || {
        let s = store(&ctx()?)?;
        let _w = WRITE.lock().unwrap_or_else(|p| p.into_inner());
        let mut chat = s.load(&id).map_err(|_| "That chat is gone.")?;
        Store::set_title(&mut chat, &title).map_err(e)?;
        s.save(&mut chat).map_err(|_| "Cannot save the chat.".into())
    })
    .await
}

/// One chat. Without an id, the chat opened last (None when there is none yet).
#[tauri::command]
pub async fn chat_open(id: Option<String>) -> R<Option<Chat>> {
    blocking(move || {
        let s = store(&ctx()?)?;
        let Some(id) = id.or_else(|| s.last()) else { return Ok(None) };
        let chat = s.load(&id).map_err(|_| "That chat is gone or can't be opened on this device.")?;
        s.remember(&id).map_err(e)?;
        Ok(Some(chat))
    })
    .await
}

/// Remove one of this account's chats from this device. Nothing else is touched.
#[tauri::command]
pub async fn chat_delete(id: String) -> R<()> {
    blocking(move || {
        let _w = WRITE.lock().unwrap_or_else(|p| p.into_inner());
        store(&ctx()?)?.delete(&id).map_err(|_| "Cannot remove that chat.".into())
    })
    .await
}

fn load_or_new(s: &Store, id: Option<&str>, agent: &str) -> R<Chat> {
    match id {
        Some(id) => s.load(id).map_err(|_| "That chat is gone. Start a new one.".into()),
        None => Ok(Store::new_chat(agent)),
    }
}

/// Something the app said or did in a chat (a check result, Approve, Deny, Activate). Kind
/// "work" puts it on the chat's timeline. Returns the chat id (a new chat when none was open).
#[tauri::command]
pub async fn chat_note(id: Option<String>, agent: String, text: String, work: bool) -> R<String> {
    blocking(move || {
        let s = store(&ctx()?)?;
        let _w = WRITE.lock().unwrap_or_else(|p| p.into_inner());
        let mut chat = load_or_new(&s, id.as_deref(), &agent)?;
        Store::push(&mut chat, "assistant", &text, work.then_some("work")).map_err(e)?;
        s.save(&mut chat).map_err(|_| "Cannot save the chat.")?;
        Ok(chat.id)
    })
    .await
}

#[derive(Serialize)]
pub struct Turn {
    chat: String,
    reply: String,
    /// A key-shaped value was taken out of the message before it was saved or sent (SE-4).
    keys_removed: bool,
    /// The agent's thinking and steps, as saved with the reply.
    trace: Vec<Step>,
    took_ms: u64,
}

/// One chat turn with the local assistant. The question is saved before the model is asked, so
/// a reload while it thinks keeps it; on failure it is taken back out and the box gets it again.
/// The model sees the chat so far and the job's counts, never file contents or account emails.
#[tauri::command]
pub async fn agent_chat(app: tauri::AppHandle, which: String, chat: Option<String>, text: String, agentic: Option<bool>) -> R<Turn> {
    // An agentic turn runs Hermes tools and can take minutes (F-88).
    blocking(move || {
        let a = agent::Agent::parse(&which).map_err(e)?;
        let key = vault::secret_get(a.key_name()).map_err(e)?.ok_or("add the agent's API key first (step 3)")?;
        // Keys never reach the hosted model or the saved chat; the key card is the way in.
        let (text, keys_removed) = swytchdrive_core::redact::redact(&text);
        // Each message from the person gives the agent a fresh tool budget (SE-6).
        swytchdrive_core::agent_guard::new_turn();
        let c = ctx()?;
        let s = store(&c)?;
        let (id, history) = {
            let _w = WRITE.lock().unwrap_or_else(|p| p.into_inner());
            let mut current = load_or_new(&s, chat.as_deref(), &which)?;
            Store::push(&mut current, "user", &text, None).map_err(e)?;
            s.save(&mut current).map_err(|_| "Cannot save the chat.")?;
            let history: Vec<(String, String)> = current.messages.iter().map(|m| (m.role.clone(), m.text.clone())).collect();
            (current.id, history)
        };
        let job = Job::view(&c.data_dir).map_err(e)?;
        let rules = swytchdrive_core::studio::Library::load(&c.data_dir).map_err(e)?;
        let context = serde_json::json!({
            "drive_review": a == agent::Agent::Hermes,
            "agentic": a == agent::Agent::Hermes && agentic == Some(true),
            "active_local_rules": rules.active.len(),
            "plan": job.map(|j| {
                let p = j.progress();
                serde_json::json!({"total_items_including_folders":p.total,"done":p.done,"failed":p.failed,"waiting":p.waiting,
                    "rules_current": j.rule_revision == rules.revision})
            })
        });
        // Text, thinking and tool steps reach the window as they happen ("chat-live") and are saved
        // with the reply. Finished steps are also work items on the chat's timeline.
        STOP.store(false, Ordering::Relaxed);
        let started = Instant::now();
        let running = || RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        *running() = Some(Running { app: app.clone(), chat: id.clone(), trace: Trace::default() });
        let answer = agent::chat_stream(a.default_url(), a.model(), &key, &context, &history, &STOP, |live| {
            if let Some(r) = running().as_mut() {
                match &live {
                    agent::Live::Tool { id, tool, label, status } => {
                        if let Some(step) = r.trace.tool(id, tool, label, status) {
                            r.show(if id.is_empty() { tool.clone() } else { id.clone() }, step);
                        }
                        return;
                    }
                    agent::Live::Thinking { text } => r.trace.think(text),
                    _ => {}
                }
            }
            let _ = app.emit("chat-live", Progress { chat: id.clone(), live });
        });
        let trace = running().take().map(|r| r.trace.done()).unwrap_or_default();
        let took_ms = started.elapsed().as_millis() as u64;
        let steps: Vec<(String, String)> = trace.iter().filter(|s| s.status == "completed")
            .filter_map(|s| Some((s.text.clone(), s.tool.clone()?))).collect();
        // Read the file again: notes may have been added while the model worked.
        let _w = WRITE.lock().unwrap_or_else(|p| p.into_inner());
        let mut current = s.load(&id).map_err(|_| "That chat is gone. Start a new one.")?;
        match answer {
            Ok(reply) => {
                for (label, tool) in &steps {
                    Store::push_step(&mut current, label, tool).map_err(e)?;
                }
                // The window may turn a bare action word into a check; it records that itself.
                if !matches!(reply.trim(), "CHECK_DRIVE" | "PREVIEW_COPY_ALL") {
                    Store::push_reply(&mut current, &reply, trace.clone(), took_ms).map_err(e)?;
                    s.save(&mut current).map_err(|_| "Cannot save the chat.")?;
                }
                Ok(Turn { chat: id, reply, keys_removed, trace, took_ms })
            }
            Err(err) => {
                // Steps that already ran stay on record even when the reply didn't come.
                for (label, tool) in &steps {
                    Store::push_step(&mut current, label, tool).map_err(e)?;
                }
                if let Some(at) = current.messages.iter().rposition(|m| m.role == "user" && m.kind.is_none() && m.text == text.trim()) {
                    current.messages.remove(at);
                }
                if current.messages.is_empty() {
                    let _ = s.delete(&id);
                } else {
                    s.save(&mut current).map_err(|_| "Cannot save the chat.")?;
                }
                Err(e(err))
            }
        }
    })
    .await
}
