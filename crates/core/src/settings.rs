//! Preferences that the app, the CLI and the agent tool server all need: which agent the person
//! picked and whether they work in Agentic (chat) or Manual mode.
//!
//! These used to live in the window's localStorage, so only the window knew them: the app could
//! not tell at launch whether to start the agent, and the CLI could not show them. Now they are one
//! small file, `<data>/settings.json` (0600). Secrets never go here; they stay in the keychain.
//! An unreadable or unknown value falls back to the default instead of failing.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "settings.json";
/// Agents the app can pair with. "none" means no agent calls at all.
pub const AGENTS: [&str; 3] = ["none", "hermes", "openclaw"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Chat: the agent works with SwytchDrive's tools; every move waits for Approve.
    #[default]
    Agentic,
    /// No chat anywhere; the person uses the screens.
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    #[serde(default = "none")]
    pub agent: String,
    #[serde(default)]
    pub mode: Mode,
    /// False until something was saved, so the window can bring over its old local values once.
    #[serde(default)]
    pub stored: bool,
    /// Private names (SE-7): the agent's tools give refs, kinds and sizes, never file or folder
    /// names, and the selection helper is off.
    #[serde(default)]
    pub private_names: bool,
    /// Scan also lists the shared drives the source account is a member of (F-214).
    #[serde(default)]
    pub shared_drives: bool,
    /// The ChatGPT model Hermes uses. None: the one chosen with `hermes model`, or the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// How deeply the model thinks before it answers, one of [`THINKING`].
    #[serde(default = "thinking")]
    pub thinking: String,
}

/// Thinking levels every model we offer accepts.
pub const THINKING: [&str; 4] = ["low", "medium", "high", "xhigh"];

fn thinking() -> String {
    "high".into()
}

/// A model name goes into the agent's own settings file: letters, digits and `._-` only.
pub fn model_name(m: &str) -> bool {
    !m.is_empty() && m.len() <= 64 && m.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn none() -> String {
    "none".into()
}

impl Default for Settings {
    fn default() -> Self {
        Settings { agent: none(), mode: Mode::Agentic, stored: false, private_names: false, shared_drives: false, model: None, thinking: thinking() }
    }
}

fn path(data: &Path) -> PathBuf {
    data.join(FILE)
}

impl Settings {
    pub fn load(data: &Path) -> Settings {
        let Ok(bytes) = std::fs::read(path(data)) else { return Settings::default() };
        let raw: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let agent = raw["agent"].as_str().filter(|a| AGENTS.contains(a)).unwrap_or("none").to_owned();
        let mode = serde_json::from_value(raw["mode"].clone()).unwrap_or_default();
        let private_names = raw["private_names"].as_bool().unwrap_or(false);
        let shared_drives = raw["shared_drives"].as_bool().unwrap_or(false);
        let model = raw["model"].as_str().filter(|m| model_name(m)).map(str::to_owned);
        let thinking = raw["thinking"].as_str().filter(|l| THINKING.contains(l)).map_or_else(thinking, str::to_owned);
        Settings { agent, mode, stored: true, private_names, shared_drives, model, thinking }
    }

    /// The agent's model and how deeply it thinks. What is not given stays.
    pub fn set_model(data: &Path, model: Option<&str>, thinking: Option<&str>) -> Result<Settings> {
        let mut s = Settings::load(data);
        if let Some(m) = model {
            anyhow::ensure!(model_name(m), "that is not a model name");
            s.model = Some(m.into());
        }
        if let Some(l) = thinking {
            anyhow::ensure!(THINKING.contains(&l), "thinking is one of {}", THINKING.join(", "));
            s.thinking = l.into();
        }
        s.stored = true;
        s.save(data)?;
        Ok(s)
    }

    /// Turn Private names on or off, keeping everything else.
    pub fn set_private_names(data: &Path, on: bool) -> Result<Settings> {
        let mut s = Settings::load(data);
        s.private_names = on;
        s.stored = true;
        s.save(data)?;
        Ok(s)
    }

    /// Whether the next scan lists shared drives too, keeping everything else.
    pub fn set_shared_drives(data: &Path, on: bool) -> Result<Settings> {
        let mut s = Settings::load(data);
        s.shared_drives = on;
        s.save(data)?;
        Ok(s)
    }

    /// Change what is given, keep the rest. Unknown values are refused, not guessed.
    pub fn update(data: &Path, agent: Option<&str>, mode: Option<&str>) -> Result<Settings> {
        let mut s = Settings::load(data);
        if let Some(a) = agent {
            if !AGENTS.contains(&a) {
                bail!("unknown agent {a:?}: use one of {}", AGENTS.join(", "));
            }
            s.agent = a.into();
        }
        if let Some(m) = mode {
            s.mode = match m {
                "agentic" => Mode::Agentic,
                "manual" => Mode::Manual,
                _ => bail!("unknown mode {m:?}: use agentic or manual"),
            };
        }
        s.stored = true;
        s.save(data)?;
        Ok(s)
    }

    fn save(&self, data: &Path) -> Result<()> {
        std::fs::create_dir_all(data)?;
        crate::files::write(&path(data), &serde_json::to_vec_pretty(self)?)
    }

    /// The chat exists only with an agent picked and Agentic mode on.
    pub fn chat_on(&self) -> bool {
        self.agent != "none" && self.mode == Mode::Agentic
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_and_thinking_are_kept_and_checked() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!((Settings::load(dir.path()).model, Settings::load(dir.path()).thinking.as_str()), (None, "high"));
        Settings::set_model(dir.path(), Some("gpt-6.3-astra"), Some("xhigh")).unwrap();
        Settings::update(dir.path(), Some("hermes"), None).unwrap();
        let s = Settings::load(dir.path());
        assert_eq!((s.model.as_deref(), s.thinking.as_str()), (Some("gpt-6.3-astra"), "xhigh"), "another setting must not reset them");
        assert!(Settings::set_model(dir.path(), Some("a\nb: c"), None).is_err());
        assert!(Settings::set_model(dir.path(), None, Some("endless")).is_err());
        std::fs::write(path(dir.path()), r#"{"model":"$(x)","thinking":"endless"}"#).unwrap();
        let s = Settings::load(dir.path());
        assert_eq!((s.model, s.thinking.as_str()), (None, "high"));
    }

    #[test]
    fn defaults_until_saved_then_kept() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(dir.path());
        assert_eq!(s, Settings::default());
        assert!(!s.stored && !s.chat_on());
        let s = Settings::update(dir.path(), Some("hermes"), None).unwrap();
        assert!(s.stored && s.chat_on());
        let s = Settings::update(dir.path(), None, Some("manual")).unwrap();
        assert_eq!((s.agent.as_str(), s.mode), ("hermes", Mode::Manual));
        assert_eq!(Settings::load(dir.path()), s);
        assert!(!s.chat_on(), "manual means no chat");
        assert!(!s.private_names);
        let p = Settings::set_private_names(dir.path(), true).unwrap();
        assert!(p.private_names && p.mode == Mode::Manual && p.agent == "hermes");
        assert!(Settings::load(dir.path()).private_names);
        assert!(Settings::update(dir.path(), None, Some("agentic")).unwrap().private_names, "other changes keep it");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.path().join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn bad_values_are_refused_or_ignored() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Settings::update(dir.path(), Some("gpt"), None).is_err());
        assert!(Settings::update(dir.path(), None, Some("auto")).is_err());
        assert!(!dir.path().join(FILE).exists(), "nothing saved on a refused change");
        std::fs::write(dir.path().join(FILE), r#"{"agent":"../x","mode":"turbo"}"#).unwrap();
        let s = Settings::load(dir.path());
        assert_eq!((s.agent.as_str(), s.mode), ("none", Mode::Agentic));
        std::fs::write(dir.path().join(FILE), "not json").unwrap();
        assert_eq!(Settings::load(dir.path()).agent, "none");
    }
}
