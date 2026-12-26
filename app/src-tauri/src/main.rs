// SwytchDrive desktop app. The window only calls the commands below; all logic is in
// swytchdrive-core, shared with the CLI. Secrets never reach the webview.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod power;
mod studio;
mod assistant_setup;
mod chat;
mod live;
mod specs;
mod account;
mod assistant;
mod cleanup;
mod mail;
mod moving;
mod planning;
mod records;
mod storage;
mod updates;
use account::*;
use moving::*;
use planning::*;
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
/// Every raw error the window shows carries its code and fix (B6b); the window keeps the text
/// itself behind Details.
fn e<E: std::fmt::Display>(x: E) -> String {
    let msg = swytchdrive_core::errors::explain_in_window(&format!("{x:#}"));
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
    // A command's own plain messages come here without `e`, so they get their code here.
    tauri::async_runtime::spawn_blocking(work).await.map_err(e)?.map_err(|why| swytchdrive_core::errors::explain_in_window(&why))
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
        .manage(updates::Found::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            account::assistant_copy_preview, account::drive_preflight, account::drive_pairs, account::save_drive_pair, account::pair_progress, account::add_drive_pairs, account::has_token, account::clear_token, account::replace_policy_pack, account::workspaces, account::check_workspace, assistant::agent_ask, assistant::agent_ask_clear, storage::list_endpoints, storage::endpoint_test, storage::endpoint_destination, storage::endpoint_remove, storage::save_endpoint, storage::save_endpoint_keys, storage::forget_endpoint_keys, account::swytchcode_logout, account::keep_sign_in, account::change_workspace, account::operator_login, account::swytchcode_login, account::swytchcode_session, account::setup, account::connect, account::confirm, account::disconnect, account::start_fresh, planning::scan, planning::scan_saved, planning::children, planning::plan, planning::filter_count, assistant::agent_pick, assistant::agent_key_status, assistant::forget_agent_key, assistant::test_agent, assistant::agent_port_open, chat::agent_chat, chat::chat_list, chat::chat_open, chat::chat_note, chat::chat_delete, chat::chat_rename, chat::chat_stop, live::app_settings, live::save_app_settings, live::save_private_names, live::save_agent_model, live::save_shared_drives, live::readiness, assistant::agent_request, assistant::agent_request_decide, assistant::policy_request, assistant::policy_request_decide, moving::start_move, moving::stop_move, moving::verify, moving::copy_again, moving::remove_access, moving::share_people, moving::share_again, specs::spec_current, specs::spec_save, specs::plan_from_spec, specs::objects_plan_from_spec, specs::objects_status, specs::objects_start, specs::objects_verify,
            assistant_setup::start_hermes, assistant_setup::hermes_status, assistant_setup::stop_hermes, assistant_setup::hermes_sign_in, assistant_setup::save_gemini_key, assistant_setup::gemini_key_status, assistant_setup::forget_gemini_key, assistant_setup::assistant_cli, assistant_setup::assistant_install, power::console, moving::job_view, moving::mail_line, moving::past_moves, moving::resume_past, records::doctor, account::accounts, records::rules, records::settings_info, records::swytchcode_usage, records::export_audit, assistant::save_agent_key,
            records::error_codes, records::calls, records::export_calls, records::audit_integrity, records::data_key, records::rotate_data_key, records::signed_report, records::export_diagnostics, moving::ownership_review, moving::accept_ownership,
            updates::updates_offered, updates::update_check, updates::update_install, updates::update_continues,
            cleanup::cleanup_info, cleanup::cleanup_enable, cleanup::cleanup_keep, cleanup::cleanup_trash,
            mail::mail_accounts, mail::mail_connect, mail::mail_confirm, mail::mail_plan, mail::mail_status, mail::mail_start, mail::mail_verify, mail::mail_settle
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
        const SYNC_OK: &[&str] = &["start_move", "stop_move", "rules", "error_codes", "mail_start", "assistant_cli", "objects_start", "objects_verify"];
        // agent_pick takes the lease and reads the scan first (quick), then calls the model via blocking().
        for src in [include_str!("main.rs"), include_str!("chat.rs"), include_str!("assistant_setup.rs"), include_str!("studio.rs"), include_str!("power.rs"), include_str!("live.rs"), include_str!("account.rs"), include_str!("assistant.rs"), include_str!("cleanup.rs"), include_str!("mail.rs"), include_str!("moving.rs"), include_str!("planning.rs"), include_str!("records.rs"), include_str!("specs.rs"), include_str!("storage.rs"), include_str!("updates.rs")] {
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

    /// The command runtime as Tauri's own, as in `main`. It can be set only once per process.
    pub(crate) fn commands() -> &'static tokio::runtime::Runtime {
        static COMMANDS: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
        COMMANDS.get_or_init(|| {
            let rt = super::runtime().unwrap();
            tauri::async_runtime::set(rt.handle().clone());
            rt
        })
    }

    // More slow calls than workers must all run at once: they live on the blocking pool.
    #[test]
    fn slow_work_runs_off_the_command_workers() {
        use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
        let rt = commands();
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
