// Object storage places: the list, their keys and the connection test.
use super::*;

/// Saved object storage endpoints (no keys exist in them).
#[tauri::command]
pub(crate) async fn list_endpoints() -> R<Vec<EndpointView>> {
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
pub(crate) struct EndpointView {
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
pub(crate) async fn endpoint_test(name: String) -> R<swytchdrive_core::endpoints::Tested> {
    blocking(move || swytchdrive_core::endpoints::test(&ctx()?.data_dir, &name).map_err(e)).await
}

/// Approve an endpoint as a copy destination, or take the approval back. A person's click only:
/// the agent has no tool for it.
#[tauri::command]
pub(crate) async fn endpoint_destination(name: String, approved: bool) -> R<Vec<String>> {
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
pub(crate) async fn endpoint_remove(name: String) -> R<()> {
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
pub(crate) async fn save_endpoint_keys(name: String, key_id: String, secret: String) -> R<()> {
    blocking(move || swytchdrive_core::endpoints::save_keys(&ctx()?.data_dir, &name, &key_id, &secret).map_err(e)).await
}

#[tauri::command]
pub(crate) async fn forget_endpoint_keys(name: String) -> R<()> {
    blocking(move || {
        let c = ctx()?;
        let saved = swytchdrive_core::endpoints::list(&c.data_dir).into_iter().find(|x| x.name == name).ok_or("No saved endpoint by that name.")?;
        swytchdrive_core::endpoints::forget_keys(&saved).map_err(e)
    })
    .await
}

#[derive(Serialize)]
pub(crate) struct EndpointSaved {
    saved: swytchdrive_core::endpoints::Saved,
    /// Destination only: added to the approved list the objects rule pack checks.
    approved: Option<bool>,
}

/// The person filled the account form for object storage. Same checks as an endpoint file;
/// a destination is also added to the approved list (a person's action, never the agent's).
#[tauri::command]
pub(crate) async fn save_endpoint(fields: serde_json::Map<String, serde_json::Value>, role: String) -> R<EndpointSaved> {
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
