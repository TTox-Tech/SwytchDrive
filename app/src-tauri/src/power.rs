// Only these complete phrases can run. Input is never forwarded as arguments.
use super::{blocking, ctx, human_bytes, AppState, Role, R};
use tauri::Manager;
use std::sync::atomic::{AtomicBool, Ordering};

const BUSY: &str = "Another task is running. Wait for it to finish.";
const FAILED: &str = "Check access, workspace rules and connectivity.";

struct Reservation<'a>(&'a AtomicBool);

impl<'a> Reservation<'a> {
    fn take(flag: &'a AtomicBool) -> R<Self> {
        flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| BUSY)?;
        Ok(Self(flag))
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, PartialEq)]
enum Action {
    Identity,
    Policy,
    Status(Role),
    Scan,
}

fn parse(input: &str) -> R<Action> {
    match input {
        "swy whoami" => Ok(Action::Identity),
        "swy policy validate" => Ok(Action::Policy),
        "swytchdrive status source" => Ok(Action::Status(Role::Source)),
        "swytchdrive status dest" => Ok(Action::Status(Role::Dest)),
        "swytchdrive scan" => Ok(Action::Scan),
        _ => Err("Choose a command from the gallery.".into()),
    }
}

#[tauri::command]
pub async fn console(input: String, app: tauri::AppHandle) -> R<String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let action = parse(&input)?;
        let _busy = Reservation::take(&state.running)?;
        let c = ctx().map_err(|_| FAILED)?;
        let _lease = swytchdrive_core::lease::Lease::take(&c.data_dir).map_err(|e| e.to_string())?;
        match action {
            Action::Identity => {
                let key = if c.swy.token.is_some() {
                    "Saved key"
                } else if super::environment_key() {
                    "Environment key"
                } else {
                    "No key"
                };
                let session = if c.swy.session().is_some() {
                    "valid"
                } else {
                    "unavailable"
                };
                Ok(format!("{key} · Browser session {session}"))
            }
            Action::Policy => {
                c.swy
                    .validate_drive_policy(&c.methods)
                    .map_err(|_| "Local rule validation failed.")?;
                Ok("Local policy validation passed. Workspace rules may differ.".into())
            }
            Action::Status(role) => {
                let account = c.drive().account(role).map_err(|_| FAILED)?;
                Ok(format!(
                    "{} used · {} in Drive",
                    human_bytes(account.usage),
                    human_bytes(account.usage_in_drive)
                ))
            }
            Action::Scan => {
                let items = c.drive().scan(Role::Source, |_| {}).map_err(|_| FAILED)?;
                Ok(format!("{} source items. Plan unchanged.", items.len()))
            }
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gallery_phrases() {
        assert_eq!(parse("swy whoami").unwrap(), Action::Identity);
        assert_eq!(parse("swy policy validate").unwrap(), Action::Policy);
        assert_eq!(
            parse("swytchdrive status source").unwrap(),
            Action::Status(Role::Source)
        );
        assert_eq!(
            parse("swytchdrive status dest").unwrap(),
            Action::Status(Role::Dest)
        );
        assert_eq!(parse("swytchdrive scan").unwrap(), Action::Scan);
        for input in [
            "swy whoami; id",
            "swy exec",
            "swy whoami\n",
            "swytchdrive scan --write",
            "swy policy validate --help",
        ] {
            assert!(parse(input).is_err());
        }
    }

    #[test]
    fn shared_migration_flag_is_exclusive_and_released_on_drop() {
        let flag = AtomicBool::new(true);
        assert!(Reservation::take(&flag).is_err());
        assert!(flag.load(Ordering::SeqCst));
        flag.store(false, Ordering::SeqCst);
        let task = Reservation::take(&flag).unwrap();
        assert!(Reservation::take(&flag).is_err());
        drop(task);
        assert!(!flag.load(Ordering::SeqCst));
    }
}
