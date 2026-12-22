// What the assistant asks for, its key, and the person's answer.
use super::*;

/// The form the assistant wants shown above the chat box, if any.
#[tauri::command]
pub(crate) async fn agent_ask() -> R<Option<swytchdrive_core::mcp::AskRequest>> {
    blocking(move || {
        swytchdrive_core::mcp::AskRequest::load(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// The person answered (or dismissed) the form. The answer goes to the assistant as a message.
#[tauri::command]
pub(crate) async fn agent_ask_clear() -> R<()> {
    blocking(move || {
        swytchdrive_core::mcp::AskRequest::clear(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// Ask a local agent to pick items. Returns only ids that exist in the scan.
#[tauri::command]
pub(crate) async fn agent_pick(which: String, ask: String, scope: Vec<String>, state: State<'_, AppState>) -> R<Vec<String>> {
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
pub(crate) async fn agent_port_open(which: String) -> R<bool> {
    blocking(move || {
        let agent = agent::Agent::parse(&which).map_err(e)?;
        Ok(agent.port_open())
    })
    .await
}

#[tauri::command]
pub(crate) async fn agent_key_status(which: String) -> R<bool> {
    blocking(move || {
        let a = agent::Agent::parse(&which).map_err(e)?;
        Ok(vault::secret_get(a.key_name()).map_err(e)?.is_some())
    })
    .await
}

#[tauri::command]
pub(crate) async fn forget_agent_key(which: String) -> R<()> {
    blocking(move || {
        let a = agent::Agent::parse(&which).map_err(e)?;
        let _lease = swytchdrive_core::lease::Lease::take(&ctx()?.data_dir).map_err(e)?;
        vault::secret_delete(a.key_name()).map_err(e)
    })
    .await
}

#[tauri::command]
pub(crate) async fn test_agent(which: String) -> R<()> {
    let a = agent::Agent::parse(&which).map_err(e)?;
    blocking(move || {
        let key = vault::secret_get(a.key_name()).map_err(e)?.ok_or("Save a gateway key first.")?;
        agent::probe(a, &key).map_err(e)
    })
    .await
}

/// Save the local assistant's API key in the keychain. The window never reads it back.
#[tauri::command]
pub(crate) async fn save_agent_key(which: String, key: String) -> R<()> {
    blocking(move || save_agent_key_now(&which, &key)).await
}

pub(crate) fn save_agent_key_now(which: &str, key: &str) -> R<()> {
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
pub(crate) async fn agent_request() -> R<Option<swytchdrive_core::mcp::MoveRequest>> {
    blocking(move || {
        swytchdrive_core::mcp::MoveRequest::load(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// The person's answer to the assistant's request. Approve returns the plan id to pass to
/// `start_move`, which still asks Telegram when it is set up. Deny just removes the request.
/// `seen` is the request the card showed; if the assistant replaced it since, nothing starts.
#[tauri::command]
pub(crate) async fn agent_request_decide(approve: bool, seen: swytchdrive_core::mcp::MoveRequest, confirmed_large: Option<bool>) -> R<Option<String>> {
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
pub(crate) async fn policy_request() -> R<Option<swytchdrive_core::mcp::PolicyRequest>> {
    blocking(move || {
        swytchdrive_core::mcp::PolicyRequest::load(&ctx()?.data_dir).map_err(e)
    })
    .await
}

/// The person's answer to a policy preset the assistant proposed. Activate turns on exactly
/// those rules (only restrictions); Deny removes the proposal.
#[tauri::command]
pub(crate) async fn policy_request_decide(activate: bool, seen: swytchdrive_core::mcp::PolicyRequest, app: tauri::AppHandle) -> R<usize> {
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
