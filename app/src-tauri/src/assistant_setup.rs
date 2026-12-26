//! Local discovery only. Never execute a program found via PATH to identify it.
use super::{agent::Agent, blocking, demo_home, R};
use serde::Serialize;
use std::path::{Path, PathBuf};
use swytchdrive_core::settings::Settings;

fn name(a: Agent) -> &'static str {
    match a {
        Agent::Hermes => "hermes",
        Agent::OpenClaw => "openclaw",
    }
}

fn found(a: Agent, dirs: impl Iterator<Item = PathBuf>) -> bool {
    dirs.filter(|d| d.is_absolute()).any(|dir| {
        let path = dir.join(name(a));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        {
            path.with_extension("exe").is_file() || path.with_extension("cmd").is_file()
        }
    })
}

/// Hermes shipped inside the VM desktop image (packaging/container). Pinned at image build.
const BUNDLED_HERMES: &str = "/opt/hermes/venv/bin/hermes";

fn bundled(a: Agent) -> bool {
    a == Agent::Hermes && demo_home() && Path::new(BUNDLED_HERMES).is_file()
}

fn installed(a: Agent) -> bool {
    if bundled(a) {
        return true;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let local = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin"));
    found(a, std::env::split_paths(&path).chain(local))
}

fn can_install() -> bool {
    cfg!(target_os = "linux")
        && !demo_home()
        && Path::new("/usr/bin/bash").is_file()
        && std::env::var_os("XDG_RUNTIME_DIR").is_some()
}

#[tauri::command]
pub fn assistant_cli(which: String) -> R<(bool, bool)> {
    let a = Agent::parse(&which).map_err(super::e)?;
    Ok((installed(a), can_install() || bundled(a)))
}

use std::process::{Command, Stdio};
use swytchdrive_core::vault;

fn desktop(program: &Path) -> R<Command> {
    if !can_install() {
        return Err("Desktop setup unavailable.".into());
    }
    Ok(clean(program))
}

/// Ways into the desktop session. Sign-in needs them to open a browser; the gateway doesn't.
const DESKTOP_ENV: [&str; 7] =
    ["DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP"];

/// A child with only the variables a desktop session needs. No webview input reaches it.
fn clean(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for var in ["HOME", "USER", "LANG"].into_iter().chain(DESKTOP_ENV) {
        if let Some(v) = std::env::var_os(var) {
            cmd.env(var, v);
        }
    }
    cmd.env("PATH", "/usr/bin:/bin");
    cmd
}

fn hermes() -> R<Command> {
    if bundled(Agent::Hermes) {
        return Ok(clean(Path::new(BUNDLED_HERMES)));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|h| h.is_absolute())
        .ok_or("Cannot locate Hermes.")?;
    let dir = home.join(".local/bin");
    if !found(Agent::Hermes, std::iter::once(dir.clone())) {
        return Err("Check the user installation of Hermes.".into());
    }
    desktop(&dir.join("hermes"))
}

const MODEL: &str = "gpt-6.1-sol";
/// Google's recommended Flash model for agentic work (Gemini API models page, Dec 2026).
const GEMINI_MODEL: &str = "gemini-3.8-flash";
/// Vault entry for a Gemini API key. When present, Hermes runs on Gemini instead of ChatGPT.
pub const GEMINI_KEY: &str = "hermes-gemini-key";

/// Which model account Hermes uses. A saved Gemini key wins over the ChatGPT sign-in.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Provider {
    ChatGpt,
    Gemini,
}

impl Provider {
    fn saved() -> Provider {
        match vault::secret_get(GEMINI_KEY) {
            Ok(Some(_)) => Provider::Gemini,
            _ => Provider::ChatGpt,
        }
    }
    /// Keep the person's own model choice only when it belongs to this provider.
    fn model(self, current: String) -> String {
        match self {
            Provider::Gemini if current.starts_with("gemini-") => current,
            Provider::Gemini => GEMINI_MODEL.to_owned(),
            Provider::ChatGpt if current.starts_with("gemini-") => MODEL.to_owned(),
            Provider::ChatGpt => current,
        }
    }
}
const TOOLS: [&str; 20] = [
    "next_step", "study_source", "list_setups", "ask_person", "status", "check_accounts", "scan_source", "job_status", "cancel_job", "list_folder",
    "preview_copy_all", "draft_copy_plan", "get_spec", "draft_spec", "plan_from_spec", "request_move", "pause_move", "verify", "list_policies", "draft_policy_preset",
];

/// The model the person last chose with `hermes model`, if it looks like a model name.
/// Hermes may rewrite our JSON as YAML, so read `default:` either way.
fn current_model(text: &str) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v["model"]["default"].as_str().map(str::to_owned));
    let from_yaml = || {
        text.lines()
            .find_map(|l| l.trim().strip_prefix("default:"))
            .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_owned())
    };
    parsed
        .or_else(from_yaml)
        .filter(|m| swytchdrive_core::settings::model_name(m))
        .unwrap_or_else(|| MODEL.to_owned())
}

/// The whole managed profile, rewritten before every start so edits cannot add tools.
/// JSON is valid YAML. Chat mode: no tools at all. Agentic mode: only SwytchDrive's own tool
/// server. Listing mobile_device as known stops Hermes enabling that plugin as "new".
fn profile_config(provider: Provider, model: &str, thinking: &str, agent: Option<&ToolCommand>) -> String {
    let model = match provider {
        Provider::ChatGpt => serde_json::json!({"provider": "openai-codex", "default": model}),
        Provider::Gemini => serde_json::json!({"provider": "gemini", "default": model,
            "base_url": "https://generativelanguage.googleapis.com/v1beta"}),
    };
    // standalone: a gateway the person runs themselves never picks this profile up.
    let mut v = serde_json::json!({
        "gateway": {"standalone": true},
        "model": model,
        // Hermes thinks at "medium" unless told otherwise, whatever the model can do.
        "agent": {"reasoning_effort": thinking},
        "platform_toolsets": {"api_server": if agent.is_some() { vec!["swytchdrive"] } else { vec![] }},
        "known_plugin_toolsets": {"api_server": ["mobile_device"]},
        // Hermes would fetch these programs by itself, unpinned. Its tools here don't need them.
        "security": {"tirith_enabled": false, "allow_lazy_installs": false},
    });
    if let Some(tool) = agent {
        // Through the app's socket the bridge needs nothing: no data folder, no passphrase,
        // no session bus. Only the old in-process server (no socket) still needs them.
        let (args, env) = match &tool.socket {
            Some(sock) => (serde_json::json!(["mcp", "--socket", sock]), serde_json::json!({})),
            None => {
                let mut env = serde_json::json!({"DBUS_SESSION_BUS_ADDRESS": "${DBUS_SESSION_BUS_ADDRESS}"});
                for var in ["SWYTCHDRIVE_HOME", "SWYTCHDRIVE_PASSPHRASE", "SWYTCHDRIVE_SWY"] {
                    env[var] = format!("${{{var}}}").into();
                }
                (serde_json::json!(["mcp"]), env)
            }
        };
        v["mcp_servers"] = serde_json::json!({"swytchdrive": {
            "command": tool.exe, "args": args, "trust": "full", "env": env,
            "tools": {"include": TOOLS, "resources": false, "prompts": false},
            "sampling": {"enabled": false}, "elicitation": {"enabled": false},
        }});
    }
    serde_json::to_string_pretty(&v).unwrap() + "\n"
}

/// How Hermes starts SwytchDrive's tools: this app's binary, and the socket the app serves
/// them on (None where Unix sockets are not available).
pub struct ToolCommand {
    exe: PathBuf,
    socket: Option<PathBuf>,
}

/// Our own sign-in lives here. Only `hermes_sign_in` adds one.
fn managed(dir: &Path) -> PathBuf {
    dir.join("hermes-chat")
}

/// Does this Hermes home hold a ChatGPT (openai-codex) sign-in? Reads key names only.
fn chatgpt_signed_in(home: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(home.join("auth.json")) else { return false };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    v["providers"]["openai-codex"].as_object().is_some_and(|o| !o.is_empty())
        || v["credential_pool"]["openai-codex"].as_array().is_some_and(|a| !a.is_empty())
}

/// The person's own Hermes (~/.hermes), on a desktop only. Never inside the VM image.
fn own_hermes() -> Option<PathBuf> {
    if demo_home() {
        return None;
    }
    std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()).map(|h| h.join(".hermes"))
}

/// Which ChatGPT sign-in Hermes will use: SwytchDrive's own, or the one the person already
/// made in their own Hermes. None means a sign-in is still needed.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
enum SignIn {
    App,
    Hermes,
}

fn sign_in(dir: &Path, own: Option<&Path>) -> Option<SignIn> {
    if chatgpt_signed_in(&managed(dir)) {
        Some(SignIn::App)
    } else if own.is_some_and(chatgpt_signed_in) {
        Some(SignIn::Hermes)
    } else {
        None
    }
}

/// Where the gateway's profile lives. To reuse the person's own ChatGPT sign-in it must be a
/// named profile of their Hermes (~/.hermes/profiles/swytchdrive): Hermes then reads that
/// sign-in read-only and rotates its refresh token in place, so the two never diverge. Nothing
/// else in ~/.hermes is written. Without that sign-in, our own folder is used as before.
fn profile_home(dir: &Path, own: Option<&Path>) -> PathBuf {
    match (sign_in(dir, own), own) {
        (Some(SignIn::Hermes), Some(root)) => root.join("profiles").join("swytchdrive"),
        _ => managed(dir),
    }
}

/// The model of the next start: the one picked in Settings, else the profile's own.
fn chosen_model(profile: &Path, provider: Provider, chosen: &Settings) -> String {
    provider.model(chosen.model.clone().unwrap_or_else(|| current_model(&std::fs::read_to_string(profile.join("config.yaml")).unwrap_or_default())))
}

fn write_profile(profile: &Path, provider: Provider, chosen: &Settings, agent: Option<&ToolCommand>) -> R<PathBuf> {
    let profile = profile.to_path_buf();
    let file = profile.join("config.yaml");
    if !profile.exists() {
        std::fs::create_dir_all(&profile).map_err(super::e)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o700)).map_err(super::e)?;
        }
    }
    let model = chosen_model(profile.as_path(), provider, chosen);
    let tmp = profile.join("config.yaml.tmp");
    std::fs::write(&tmp, profile_config(provider, &model, &chosen.thinking, agent)).map_err(super::e)?;
    std::fs::rename(tmp, file).map_err(super::e)?;
    Ok(profile)
}

/// The folder a running AppImage is mounted at. It lasts as long as this app, and so does the
/// gateway this app starts.
fn app_dir() -> Option<PathBuf> {
    std::env::var_os("APPDIR").map(PathBuf::from).filter(|p| p.is_absolute() && p.join("AppRun").is_file())
}

/// Where Hermes can start this app again as a tool server. The image file itself can't mount
/// inside the sandbox (no FUSE there), so use the launcher in the folder it is mounted at.
fn tool_server() -> R<PathBuf> {
    app_dir().map(|d| Ok(d.join("AppRun"))).unwrap_or_else(|| std::env::current_exe().map_err(super::e))
}

/// The app serves the agent's tools itself, on a private socket, from the first agentic start.
#[cfg(unix)]
static TOOL_SOCKET: std::sync::Mutex<Option<swytchdrive_core::sandbox::ToolSocket>> = std::sync::Mutex::new(None);
/// What the last gateway start found about its sandbox. None until one starts.
static LOCKDOWN: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

#[cfg(unix)]
fn serve_tools(input: std::io::BufReader<std::os::unix::net::UnixStream>, output: std::os::unix::net::UnixStream) -> anyhow::Result<()> {
    swytchdrive_core::mcp::serve_with(input, output, super::chat::tool_answered)
}

fn tool_command() -> R<ToolCommand> {
    let exe = tool_server()?;
    #[cfg(unix)]
    {
        let mut slot = TOOL_SOCKET.lock().unwrap_or_else(|p| p.into_inner());
        if slot.as_ref().is_none_or(|s| !s.path.exists()) {
            *slot = Some(swytchdrive_core::sandbox::ToolSocket::start(serve_tools).map_err(super::e)?);
        }
        let socket = slot.as_ref().map(|s| s.path.clone());
        Ok(ToolCommand { exe, socket })
    }
    #[cfg(not(unix))]
    Ok(ToolCommand { exe, socket: None })
}

static SETUP: std::sync::Mutex<()> = std::sync::Mutex::new(());
static GATEWAY: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);


/// A Hermes home for one sign-in, removed afterwards.
struct FreshHome(PathBuf);

impl FreshHome {
    fn new(dir: &Path) -> R<FreshHome> {
        let home = dir.join(format!("hermes-signin-{}", swytchdrive_core::job::new_id()));
        write_profile(&home, Provider::ChatGpt, &Settings::load(dir), None)?;
        Ok(FreshHome(home))
    }

    /// Put the new sign-in in the managed profile. Rename, so a half-written file never counts.
    fn keep_sign_in(&self, dir: &Path) -> R<()> {
        if !chatgpt_signed_in(&self.0) {
            return Err("Sign-in did not complete. Try again.".into());
        }
        let profile = managed(dir);
        write_profile(&profile, Provider::ChatGpt, &Settings::load(dir), None)?;
        std::fs::rename(self.0.join("auth.json"), profile.join("auth.json")).map_err(super::e)
    }
}

impl Drop for FreshHome {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// Hermes owns PKCE and the callback. No CLI output, OAuth code or token goes to the renderer.
// Sign-in always uses the managed profile, never the user's own ~/.hermes.
#[tauri::command]
pub async fn hermes_sign_in(app: tauri::AppHandle) -> R<()> {
    let dir = super::ctx()?.data_dir;
    blocking(move || {
        let _guard = SETUP.try_lock().map_err(|_| "Setup is busy.")?;
        // Sign-in runs outside the sandbox, because it opens a browser. So it never starts from
        // the profile the agent can write: a new folder each time, and only the sign-in is kept.
        let fresh = FreshHome::new(&dir)?;
        let mut cmd = hermes()?;
        cmd.env("HERMES_HOME", &fresh.0);
        if bundled(Agent::Hermes) {
            device_sign_in(cmd, &app)?;
            return fresh.keep_sign_in(&dir);
        }
        let ok = cmd
            .args([
                "auth",
                "add",
                "openai-codex",
                "--type",
                "oauth",
                "--browser",
                "--timeout",
                "300",
            ])
            .status()
            .map_err(super::e)?;
        if !ok.success() {
            return Err("Browser sign-in did not complete. Close other sign-in tabs and retry.".into());
        }
        fresh.keep_sign_in(&dir)
    })
    .await
}

/// The only page the device code may be entered on. Hermes prints it; we never show another.
const DEVICE_PAGE: &str = "https://auth.openai.com/codex/device";

/// A sign-in code like ABCD-1234: upper-case letters and digits in dash-separated groups.
fn device_code(line: &str) -> Option<String> {
    let clean: String = strip_ansi(line).trim().to_owned();
    let groups: Vec<&str> = clean.split('-').collect();
    let ok = clean.len() <= 20
        && groups.len() >= 2
        && groups.iter().all(|g| (3..=8).contains(&g.len()) && g.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    ok.then_some(clean)
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Headless ChatGPT sign-in (VM image): Hermes' device-code flow. The app shows the fixed
/// OpenAI page and the code; the person approves on any device. No token reaches the webview.
fn device_sign_in(mut cmd: Command, app: &tauri::AppHandle) -> R<()> {
    use std::io::BufRead;
    use tauri::Emitter;
    // Python buffers a piped stdout; the code must arrive while Hermes waits.
    let mut child = cmd
        .env("PYTHONUNBUFFERED", "1")
        .stdout(Stdio::piped())
        .args(["auth", "add", "openai-codex", "--type", "oauth", "--no-browser", "--timeout", "600"])
        .spawn()
        .map_err(super::e)?;
    let out = child.stdout.take().ok_or("Sign-in did not start.")?;
    let mut page_ok = false;
    let mut shown = false;
    for line in std::io::BufReader::new(out).lines().map_while(Result::ok).take(200) {
        let plain = strip_ansi(&line);
        if plain.trim() == DEVICE_PAGE {
            page_ok = true;
        } else if page_ok && !shown {
            if let Some(code) = device_code(&plain) {
                shown = true;
                // Best effort: without a listening client the page address stays on screen.
                let opened = super::relay_present() && swytchdrive_core::open_in_browser(DEVICE_PAGE).is_ok();
                let _ = app.emit("hermes-device-code", serde_json::json!({"page": DEVICE_PAGE, "code": code, "opened": opened}));
            }
        }
    }
    let ok = child.wait().map_err(super::e)?.success();
    let _ = app.emit("hermes-device-code", serde_json::Value::Null);
    if !shown {
        return Err("Hermes did not offer a sign-in code. Update the image and retry.".into());
    }
    if !ok {
        return Err("Sign-in did not complete. Start again for a new code.".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn start_hermes(agentic: Option<bool>) -> R<()> {
    blocking(move || {
        let _guard = SETUP.try_lock().map_err(|_| "Setup is busy.")?;
        let a = Agent::Hermes;
        let dir = super::ctx()?.data_dir;
        let mut gateway = GATEWAY.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(child) = gateway.as_mut() {
            if child.try_wait().map_err(super::e)?.is_none() {
                return Err("Hermes is already running. Test the saved connection.".into());
            }
        }
        if a.port_open() {
            return Err("Gateway port already in use. Test the saved connection.".into());
        }
        let provider = Provider::saved();
        let own = own_hermes();
        if provider == Provider::ChatGpt && sign_in(&dir, own.as_deref()).is_none() {
            return Err("Sign in with ChatGPT or save a Gemini API key first.".into());
        }
        let mut cmd = hermes()?;
        let tools = if agentic.unwrap_or(false) { Some(tool_command()?) } else { None };
        let home = match provider {
            Provider::ChatGpt => profile_home(&dir, own.as_deref()),
            Provider::Gemini => managed(&dir),
        };
        let home = write_profile(&home, provider, &Settings::load(&dir), tools.as_ref())?;
        cmd.env("HERMES_HOME", &home);
        // The Gemini key goes to the gateway process only. It is never written to the profile.
        if provider == Provider::Gemini {
            let k = vault::secret_get(GEMINI_KEY).map_err(super::e)?.ok_or("Gemini key missing.")?;
            cmd.env("GEMINI_API_KEY", k);
        }
        if tools.as_ref().is_some_and(|t| t.socket.is_none()) {
            // No socket on this platform: the tool server runs as Hermes's child and needs the
            // same data folder and unlock settings as this app.
            for var in ["SWYTCHDRIVE_HOME", "SWYTCHDRIVE_PASSPHRASE", "SWYTCHDRIVE_SWY"] {
                if let Some(v) = std::env::var_os(var) {
                    cmd.env(var, v);
                }
            }
        }
        let key = match vault::secret_get(a.key_name()).map_err(super::e)? {
            Some(k) => k,
            None => {
                let mut bytes = [0u8; 32];
                std::io::Read::read_exact(
                    &mut std::fs::File::open("/dev/urandom").map_err(super::e)?,
                    &mut bytes,
                )
                .map_err(super::e)?;
                let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                vault::secret_set(a.key_name(), &key).map_err(super::e)?;
                key
            }
        };
        cmd.env("API_SERVER_KEY", key)
            .env("API_SERVER_HOST", "127.0.0.1")
            .env("API_SERVER_PORT", "8642")
            .args(["gateway", "run"]);
        // Only the person's own ~/.hermes needs more than the profile: its sign-in is renewed there.
        let shared = own.as_deref().filter(|o| home.starts_with(o));
        if bundled(a) {
            // In the VM image HOME is the data volume, which the agent can't open.
            cmd.env("HOME", &home);
        }
        for k in DESKTOP_ENV {
            cmd.env_remove(k);
        }
        let (mut cmd, lockdown) = lock_down(cmd, &dir, &home, shared, tools.as_ref())?;
        *LOCKDOWN.lock().unwrap_or_else(|p| p.into_inner()) = Some(lockdown);
        let child = cmd.spawn().map_err(super::e)?;
        *gateway = Some(child);
        Ok(())
    })
    .await
}

/// Run the gateway in a closed box: it gets its own profile, the tool socket and its program
/// files, never the person's home, SwytchDrive's data or this app's environment. The state says
/// what a probe inside that box found (see core::sandbox).
#[cfg(unix)]
fn lock_down(cmd: Command, dir: &Path, home: &Path, shared: Option<&Path>, tools: Option<&ToolCommand>) -> R<(Command, serde_json::Value)> {
    use swytchdrive_core::sandbox;
    let helper = tool_server()?;
    let mut program = sandbox::program_paths(Path::new(cmd.get_program()));
    // An AppImage runs from its mounted folder.
    program.extend(app_dir());
    let agent = sandbox::Agent {
        helper,
        program,
        profile: home,
        tools: tools.and_then(|t| t.socket.as_deref()).and_then(Path::parent),
        shared,
        bwrap: sandbox::bwrap(),
        data_dir: dir,
    };
    let (mut cmd, state) = sandbox::lock_down(cmd, &agent);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Ok((cmd, serde_json::to_value(state).map_err(super::e)?))
}

#[cfg(not(unix))]
fn lock_down(cmd: Command, _dir: &Path, _home: &Path, _shared: Option<&Path>, _tools: Option<&ToolCommand>) -> R<(Command, serde_json::Value)> {
    Ok((cmd, serde_json::json!({"state": "open", "why": "no sandbox on this system"})))
}

#[derive(Serialize)]
pub struct HermesStatus {
    installed: bool,
    /// "app" or "hermes" when a ChatGPT sign-in is ready; null when one is needed.
    signed_in: Option<SignIn>,
    gemini: bool,
    running: bool,
    /// {"state":"sandboxed"} or {"state":"open","why":…} for the gateway this app started.
    sandbox: Option<serde_json::Value>,
    /// The model and thinking level of the next start.
    model: String,
    thinking: String,
}

/// Everything onboarding needs to show one line per question. Reads files and a port only.
#[tauri::command]
pub async fn hermes_status() -> R<HermesStatus> {
    blocking(move || {
        let dir = super::ctx()?.data_dir;
        let own = own_hermes();
        let (provider, chosen) = (Provider::saved(), Settings::load(&dir));
        let home = match provider {
            Provider::ChatGpt => profile_home(&dir, own.as_deref()),
            Provider::Gemini => managed(&dir),
        };
        Ok(HermesStatus {
            model: chosen_model(&home, provider, &chosen),
            thinking: chosen.thinking,
            installed: installed(Agent::Hermes),
            signed_in: sign_in(&dir, own.as_deref()),
            gemini: vault::secret_get(GEMINI_KEY).ok().flatten().is_some(),
            running: Agent::Hermes.port_open(),
            sandbox: LOCKDOWN.lock().unwrap_or_else(|p| p.into_inner()).clone(),
        })
    })
    .await
}

/// A Gemini API key from Google AI Studio. Kept in the OS keychain, like other secrets.
fn gemini_key_ok(k: &str) -> bool {
    (30..=128).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
}

#[tauri::command]
pub async fn save_gemini_key(key: String) -> R<()> {
    blocking(move || {
        let k = key.trim();
        if !gemini_key_ok(k) {
            return Err("That does not look like a Gemini API key.".into());
        }
        let _lease = swytchdrive_core::lease::Lease::take(&super::ctx()?.data_dir).map_err(super::e)?;
        vault::secret_set(GEMINI_KEY, k).map_err(super::e)
    })
    .await
}

#[tauri::command]
pub async fn gemini_key_status() -> R<bool> {
    blocking(move || {
        Ok(vault::secret_get(GEMINI_KEY).map_err(super::e)?.is_some())
    })
    .await
}

#[tauri::command]
pub async fn forget_gemini_key() -> R<()> {
    blocking(move || {
        let _lease = swytchdrive_core::lease::Lease::take(&super::ctx()?.data_dir).map_err(super::e)?;
        vault::secret_delete(GEMINI_KEY).map_err(super::e)
    })
    .await
}

/// Stop the gateway this app started. Gateways started elsewhere are left alone.
#[tauri::command]
pub async fn stop_hermes() -> R<bool> {
    blocking(move || {
        Ok(stop_gateway())
    })
    .await
}

pub fn stop_gateway() -> bool {
    let Some(mut child) = GATEWAY.lock().unwrap_or_else(|p| p.into_inner()).take() else {
        return false;
    };
    let running = matches!(child.try_wait(), Ok(None));
    if running {
        let _ = child.kill();
    }
    let _ = child.wait();
    running
}

/// KDialog on KDE, Zenity on GNOME and most other desktops.
fn confirm(details: &str) -> R<bool> {
    let mut cmd = if Path::new("/usr/bin/kdialog").is_file() {
        let mut c = desktop(Path::new("/usr/bin/kdialog"))?;
        c.args(["--title", "SwytchDrive", "--yesno", details]);
        c
    } else if Path::new("/usr/bin/zenity").is_file() {
        let mut c = desktop(Path::new("/usr/bin/zenity"))?;
        c.args(["--question", "--title=SwytchDrive", "--text", details]);
        c
    } else {
        return Err("Install KDialog or Zenity, or use the official install guide.".into());
    };
    Ok(cmd.status().map_err(super::e)?.success())
}

#[tauri::command]
pub async fn assistant_install(which: String) -> R<()> {
    let a = Agent::parse(&which).map_err(super::e)?;
    let log = super::ctx()?.data_dir.join("assistant-install.log");
    blocking(move || install(a, &log)).await
}

fn install(a: Agent, log: &Path) -> R<()> {
    use std::io::Write;
    if installed(a) {
        return Err("Already installed.".into());
    }
    let details = match a {
        Agent::Hermes => "Install Hermes v0.21.5 from its GitHub release? The installer can download dependencies and edit shell startup files.",
        Agent::OpenClaw => "Install OpenClaw from registry.npmjs.org? npm will run the package installer under your account.",
    };
    if !confirm(details)? {
        return Err("Installation cancelled.".into());
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).write(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let out = options.open(log).map_err(super::e)?;
    let err = out.try_clone().map_err(super::e)?;
    let mut child = desktop(Path::new("/usr/bin/bash"))?
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(err)
        .args([
            "--noprofile",
            "--norc",
            "-c",
            include_str!("assistant_install.sh"),
            "swytchdrive-install",
            name(a),
        ])
        .spawn()
        .map_err(super::e)?;
    let sent = writeln!(child.stdin.take().unwrap(), "{}", name(a));
    if !child.wait().map_err(super::e)?.success() || sent.is_err() || !installed(a) {
        return Err(format!("Installation incomplete. See {}", log.display()));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_agent_profile_allows_exactly_the_tool_server_tools() {
        let served: std::collections::BTreeSet<String> = swytchdrive_core::mcp::tools().as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect();
        let allowed: std::collections::BTreeSet<String> = TOOLS.iter().map(|t| t.to_string()).collect();
        assert_eq!(served, allowed, "a tool missing here is invisible to the agent");
    }

    #[test]
    fn discovery_only_checks_selected_executable() {
        let root = std::env::temp_dir().join(format!("sd-cli-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dirs = || std::iter::once(root.clone());
        std::fs::write(root.join("hermes"), b"plain file").unwrap();
        assert!(!found(Agent::Hermes, dirs()));
        std::os::unix::fs::symlink("/bin/false", root.join("openclaw")).unwrap();
        assert!(found(Agent::OpenClaw, dirs()));
        assert!(!found(Agent::Hermes, dirs()));
        assert!(Agent::parse("other").is_err());
        let profile = write_profile(&managed(&root), Provider::ChatGpt, &Settings::default(), None).unwrap();
        let tool = ToolCommand { exe: "/opt/sd/swytchdrive-app".into(), socket: Some("/run/user/1000/swytchdrive-tools-x/tools.sock".into()) };
        let config = profile.join("config.yaml");
        let chat: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(chat["platform_toolsets"]["api_server"], serde_json::json!([]));
        assert!(chat.get("mcp_servers").is_none());
        // A YAML rewrite by `hermes model` keeps the model but not any added tools.
        std::fs::write(&config, "model:\n  provider: openai-codex\n  default: gpt-6-luna\nplatform_toolsets:\n  api_server: [terminal]\n").unwrap();
        write_profile(&managed(&root), Provider::ChatGpt, &Settings::default(), Some(&tool)).unwrap();
        let agent: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(agent["model"]["default"], "gpt-6-luna");
        assert_eq!(agent["platform_toolsets"]["api_server"], serde_json::json!(["swytchdrive"]));
        assert_eq!(agent["mcp_servers"].as_object().unwrap().len(), 1);
        assert_eq!(agent["mcp_servers"]["swytchdrive"]["args"], serde_json::json!(["mcp", "--socket", "/run/user/1000/swytchdrive-tools-x/tools.sock"]));
        // The bridge gets no data folder, passphrase or session bus.
        assert_eq!(agent["mcp_servers"]["swytchdrive"]["env"], serde_json::json!({}));
        let old = ToolCommand { exe: "/opt/sd/swytchdrive-app".into(), socket: None };
        let direct: serde_json::Value = serde_json::from_str(&profile_config(Provider::ChatGpt, MODEL, "high", Some(&old))).unwrap();
        assert_eq!(direct["mcp_servers"]["swytchdrive"]["args"], serde_json::json!(["mcp"]));
        assert_eq!(current_model("default: \"$(rm -rf ~)\""), MODEL);
        // Gemini: a ChatGPT model is replaced, tools stay the same, and no key lands on disk.
        write_profile(&managed(&root), Provider::Gemini, &Settings::default(), Some(&tool)).unwrap();
        let text = std::fs::read_to_string(&config).unwrap();
        let gem: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(gem["model"]["provider"], "gemini");
        assert_eq!(gem["model"]["default"], GEMINI_MODEL);
        assert_eq!(gem["platform_toolsets"]["api_server"], serde_json::json!(["swytchdrive"]));
        assert!(!text.contains("API_KEY="));
        // Back to ChatGPT: a Gemini model must not be sent to the ChatGPT provider.
        write_profile(&managed(&root), Provider::ChatGpt, &Settings::default(), None).unwrap();
        let back: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(back["model"]["default"], MODEL);
        // What was picked in Settings wins over the profile, except where the provider has no such model.
        let picked = Settings { model: Some("gpt-6.3-astra".into()), thinking: "xhigh".into(), ..Default::default() };
        for (provider, model) in [(Provider::ChatGpt, "gpt-6.3-astra"), (Provider::Gemini, GEMINI_MODEL)] {
            write_profile(&managed(&root), provider, &picked, Some(&tool)).unwrap();
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
            assert_eq!((v["model"]["default"].as_str(), v["agent"]["reasoning_effort"].as_str()), (Some(model), Some("xhigh")));
            assert_eq!(v["mcp_servers"].as_object().unwrap().len(), 1, "a model choice adds no tools");
        }
        assert!(gemini_key_ok("AIzaSyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q"));
        assert!(!gemini_key_ok("AIza key; rm -rf"));
        assert_eq!(device_code("     \u{1b}[94mAB12-CD34\u{1b}[0m").as_deref(), Some("AB12-CD34"));
        assert!(device_code("https://evil.example/AB12-CD34").is_none());
        assert!(device_code("Enter this code:").is_none());
        assert_eq!(strip_ansi("\u{1b}[94mhttps://auth.openai.com/codex/device\u{1b}[0m"), DEVICE_PAGE);
        assert_eq!(chat["gateway"]["standalone"], true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reuses_the_persons_own_chatgpt_sign_in_only_when_present() {
        let root = std::env::temp_dir().join(format!("sd-signin-{}", std::process::id()));
        let own = root.join("own");
        std::fs::create_dir_all(&own).unwrap();
        // Nothing signed in: our own folder, and a sign-in is needed.
        assert_eq!(sign_in(&root, Some(&own)), None);
        assert_eq!(profile_home(&root, Some(&own)), managed(&root));
        // A different provider in the person's Hermes does not count.
        std::fs::write(own.join("auth.json"), r#"{"providers":{"nous":{"x":1}}}"#).unwrap();
        assert_eq!(sign_in(&root, Some(&own)), None);
        // Their ChatGPT sign-in: reuse it through a named profile of their Hermes.
        std::fs::write(own.join("auth.json"), r#"{"credential_pool":{"openai-codex":[{"id":"a"}]}}"#).unwrap();
        assert_eq!(sign_in(&root, Some(&own)), Some(SignIn::Hermes));
        assert_eq!(profile_home(&root, Some(&own)), own.join("profiles/swytchdrive"));
        // Inside the VM image there is no own Hermes to borrow from.
        assert_eq!(sign_in(&root, None), None);
        // Our own sign-in wins once it exists.
        std::fs::create_dir_all(managed(&root)).unwrap();
        std::fs::write(managed(&root).join("auth.json"), r#"{"providers":{"openai-codex":{"tokens":{}}}}"#).unwrap();
        assert_eq!(sign_in(&root, Some(&own)), Some(SignIn::App));
        assert_eq!(profile_home(&root, Some(&own)), managed(&root));
        // A broken file is "not signed in", never a crash.
        std::fs::write(own.join("auth.json"), "not json").unwrap();
        assert!(!chatgpt_signed_in(&own));
        std::fs::remove_dir_all(root).unwrap();
    }
}
