//! One answer to "what state is SwytchDrive in?", from local files only (no Drive or Swytchcode
//! calls, so it is cheap enough to ask every few seconds). The window, the CLI (`swytchdrive
//! ready`) and the app's event watcher all read the same thing instead of each guessing.

use crate::job::Job;
use crate::mcp::{AskRequest, MoveRequest, PolicyRequest};
use crate::settings::Settings;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// No agent picked, or Manual mode.
    Off,
    /// Picked, but nothing answers on its local port.
    Stopped,
    Running,
}

#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum PlanState {
    None,
    /// Saved, not started.
    Ready,
    /// Started and not finished: resume it.
    Resumable,
    Finished,
}

#[derive(Debug, Serialize)]
pub struct Readiness {
    pub settings: Settings,
    pub agent: AgentState,
    pub plan: PlanState,
    pub plan_id: Option<String>,
    /// Waiting for the person: a move to approve, policies to activate, a form to answer.
    pub move_request: bool,
    pub policy_request: bool,
    pub question: bool,
    /// Running or recently finished background tasks (counts only).
    pub background: Vec<Value>,
    /// Who holds the writer lease, when someone does.
    pub busy: Option<String>,
    /// Billed Swytchcode calls from this device this month (F-134).
    pub swytchcode_calls: crate::usage::Usage,
}

pub fn agent_state(s: &Settings) -> AgentState {
    if !s.chat_on() {
        return AgentState::Off;
    }
    match crate::agent::Agent::parse(&s.agent) {
        Ok(a) if a.port_open() => AgentState::Running,
        _ => AgentState::Stopped,
    }
}

pub fn check(data: &Path) -> Readiness {
    let settings = Settings::load(data);
    let job = Job::view(data).ok().flatten();
    let plan = match &job {
        None => PlanState::None,
        Some(j) if j.needs_resume() => PlanState::Resumable,
        Some(j) => {
            let p = j.progress();
            if p.total > 0 && p.done >= p.total { PlanState::Finished } else { PlanState::Ready }
        }
    };
    Readiness {
        agent: agent_state(&settings),
        settings,
        plan,
        plan_id: job.map(|j| j.id.clone()),
        // Loading also drops requests older than a day (F-101).
        move_request: MoveRequest::load(data).ok().flatten().is_some(),
        policy_request: PolicyRequest::load(data).ok().flatten().is_some(),
        question: AskRequest::load(data).ok().flatten().is_some(),
        background: crate::bg::list(data).iter().take(5).map(|t| t.view()).collect(),
        busy: crate::lease::holder(data),
        swytchcode_calls: crate::usage::this_month(data),
    }
}

/// Changes whenever a file the window waits on changes: an agent request, a background task,
/// the settings. Only file sizes and times are read, so it is cheap to check twice a second.
pub fn signature(data: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut stamp = |p: &Path| {
        p.file_name().hash(&mut h);
        if let Ok(m) = std::fs::metadata(p) {
            m.len().hash(&mut h);
            m.modified().ok().hash(&mut h);
        }
    };
    // The spec too, so the window sees a spec the agent or the CLI saved. Not the job: it is
    // rewritten per item during a move.
    for f in crate::mcp::AGENT_FILES.iter().chain([&crate::settings::FILE, &crate::spec::FILE]) {
        stamp(&data.join(f));
    }
    let mut tasks: Vec<_> = std::fs::read_dir(data.join(crate::bg::DIR)).into_iter().flatten().flatten().map(|e| e.path()).collect();
    tasks.sort();
    for t in &tasks {
        stamp(t);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_folder_is_off_with_nothing_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let r = check(dir.path());
        assert_eq!((r.agent, r.plan), (AgentState::Off, PlanState::None));
        assert!(!r.move_request && !r.policy_request && !r.question && r.background.is_empty() && r.busy.is_none());
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["agent"], "off");
        assert_eq!(v["settings"]["mode"], "agentic");
    }

    #[test]
    fn the_signature_moves_when_a_watched_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let empty = signature(dir.path());
        assert_eq!(empty, signature(dir.path()), "stable while nothing changes");
        std::fs::write(dir.path().join("agent-ask.json"), "{}").unwrap();
        let asked = signature(dir.path());
        assert_ne!(empty, asked);
        std::fs::write(dir.path().join("unrelated.log"), "x").unwrap();
        assert_eq!(asked, signature(dir.path()), "other files are ignored");
        std::fs::create_dir(dir.path().join(crate::bg::DIR)).unwrap();
        std::fs::write(dir.path().join(crate::bg::DIR).join("a.json"), "{}").unwrap();
        let tasks = signature(dir.path());
        assert_ne!(asked, tasks);
        std::fs::write(dir.path().join(crate::spec::FILE), "{}").unwrap();
        assert_ne!(tasks, signature(dir.path()), "a spec saved by the agent or the CLI shows up");
    }

    #[test]
    fn a_picked_agent_with_no_server_is_stopped_and_manual_is_off() {
        let dir = tempfile::tempdir().unwrap();
        // Nothing listens on OpenClaw's port in tests.
        let s = Settings::update(dir.path(), Some("openclaw"), None).unwrap();
        if crate::agent::Agent::OpenClaw.port_open() {
            return;
        }
        assert_eq!(agent_state(&s), AgentState::Stopped);
        let s = Settings::update(dir.path(), None, Some("manual")).unwrap();
        assert_eq!(agent_state(&s), AgentState::Off);
    }
}
