// Settings, readiness and pushed events (gap register AR-3, AR-6, UX-3).
//
// The window used to ask for agent requests every 5 s and kept the agent and mode in its own
// localStorage. Now the app watches the files the agent writes and tells the window when one
// changes ("agent-files"), and says when the agent comes up or goes away ("agent-health").
use super::{blocking, ctx, e, R};
use swytchdrive_core::readiness::{self, AgentState, Readiness};
use swytchdrive_core::settings::Settings;
use tauri::Emitter;

#[tauri::command]
pub async fn app_settings() -> R<Settings> {
    blocking(|| Ok(Settings::load(&ctx()?.data_dir))).await
}

#[tauri::command]
pub async fn save_app_settings(app: tauri::AppHandle, agent: Option<String>, mode: Option<String>) -> R<Settings> {
    blocking(move || {
        let s = Settings::update(&ctx()?.data_dir, agent.as_deref(), mode.as_deref()).map_err(e)?;
        let _ = app.emit("agent-health", readiness::agent_state(&s));
        Ok(s)
    })
    .await
}

/// The agent's model and how deeply it thinks. Hermes reads both when it starts.
#[tauri::command]
pub async fn save_agent_model(model: Option<String>, thinking: Option<String>) -> R<Settings> {
    blocking(move || Settings::set_model(&ctx()?.data_dir, model.as_deref(), thinking.as_deref()).map_err(e)).await
}

/// Private names (SE-7). Takes effect on the agent's next tool call; no restart needed.
/// Whether the next scan lists shared drives too (F-214).
#[tauri::command]
pub async fn save_shared_drives(on: bool) -> R<Settings> {
    blocking(move || Settings::set_shared_drives(&ctx()?.data_dir, on).map_err(e)).await
}

#[tauri::command]
pub async fn save_private_names(on: bool) -> R<Settings> {
    blocking(move || Settings::set_private_names(&ctx()?.data_dir, on).map_err(e)).await
}

#[tauri::command]
pub async fn readiness() -> R<Readiness> {
    blocking(|| Ok(readiness::check(&ctx()?.data_dir))).await
}

/// How often the watched files are compared, and every how many rounds the agent's port is tried.
const TICK: std::time::Duration = std::time::Duration::from_millis(500);
const HEALTH_EVERY: u32 = 6;

/// One thread for the app's lifetime. It only reads file sizes and times, and tries the agent's
/// local port every 3 s (400 ms timeout), so it costs next to nothing on a one-CPU VM.
pub fn watch(app: tauri::AppHandle) {
    std::thread::Builder::new()
        .name("swytchdrive-watch".into())
        .spawn(move || {
            let mut last_files = None;
            let mut last_health = None;
            let mut round = 0u32;
            loop {
                if let Ok(c) = ctx() {
                    let sig = readiness::signature(&c.data_dir);
                    if last_files.is_some_and(|l| l != sig) {
                        let _ = app.emit("agent-files", ());
                    }
                    last_files = Some(sig);
                    if round == 0 {
                        let state: AgentState = readiness::agent_state(&Settings::load(&c.data_dir));
                        if last_health != Some(state) {
                            let _ = app.emit("agent-health", state);
                        }
                        last_health = Some(state);
                    }
                }
                round = (round + 1) % HEALTH_EVERY;
                std::thread::sleep(TICK);
            }
        })
        .expect("start the file watcher");
}
