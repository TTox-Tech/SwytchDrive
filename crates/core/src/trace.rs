//! What the agent did while it answered: its thinking and each tool step, in order (F-188).
//!
//! The gateway names a step only when it starts and reports every step as completed, even one the
//! app refused. The app serves the tools, so it knows both: `title` names a step, `outcome` says
//! what came back in counts. No file names, addresses or ids: the trace is saved with the chat.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

/// Thinking kept per reply. Longer thinking is cut here, not while it streams.
const MAX_THINKING: usize = 40_000;
const MAX_STEPS: usize = 200;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Step {
    /// "thinking" or "tool".
    pub kind: String,
    /// The thinking itself, or the step's name.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// What the tool answered, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// "running", "completed" or "failed". Thinking has none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub status: String,
    #[serde(default)]
    pub ms: u64,
}

/// One reply's trace while it is being made.
#[derive(Default)]
pub struct Trace {
    steps: Vec<Step>,
    /// The gateway's call id and start of each entry, same order as `steps`.
    calls: Vec<(String, Option<Instant>)>,
    thought: usize,
}

impl Trace {
    pub fn think(&mut self, text: &str) {
        let room = MAX_THINKING.saturating_sub(self.thought);
        let part: String = text.chars().take(room).collect();
        if part.is_empty() {
            return;
        }
        self.thought += part.chars().count();
        let full = self.steps.len() >= MAX_STEPS;
        match self.steps.last_mut() {
            Some(s) if s.kind == "thinking" => s.text.push_str(&part),
            _ if !full => {
                self.steps.push(Step { kind: "thinking".into(), text: part, ..Step::default() });
                self.calls.push((String::new(), None));
            }
            _ => {}
        }
    }

    /// A step started or ended. Returns it as it stands now.
    pub fn tool(&mut self, id: &str, tool: &str, label: &str, status: &str) -> Option<Step> {
        let id = if id.is_empty() { tool } else { id };
        let at = match self.calls.iter().rposition(|(c, _)| c == id) {
            Some(at) => at,
            None if self.steps.len() < MAX_STEPS => {
                let text = title(tool).map(str::to_owned).unwrap_or_else(|| if label.is_empty() { tool.into() } else { label.into() });
                self.steps.push(Step { kind: "tool".into(), text, tool: Some(tool.into()), status: "running".into(), ..Step::default() });
                self.calls.push((id.into(), Some(Instant::now())));
                self.steps.len() - 1
            }
            None => return None,
        };
        let s = &mut self.steps[at];
        if status != "running" {
            // A step the app refused stays failed: the gateway calls it completed.
            if s.status != "failed" {
                s.status = if status == "failed" { "failed" } else { "completed" }.into();
            }
            s.ms = self.calls[at].1.map_or(0, |t| t.elapsed().as_millis() as u64);
        }
        Some(s.clone())
    }

    /// The app's own answer to a tool call. It arrives before the gateway reports the step's end,
    /// without the gateway's id: it belongs to the oldest running step of that name without one.
    pub fn answered(&mut self, name: &str, answer: Result<&Value, &str>) -> Option<(String, Step)> {
        let at = self.steps.iter().position(|s| s.status == "running" && s.outcome.is_none() && s.tool.as_deref().is_some_and(|t| short(t) == name))?;
        let s = &mut self.steps[at];
        match answer {
            Ok(v) => s.outcome = outcome(name, v),
            Err(why) => {
                s.status = "failed".into();
                s.outcome = Some(why.chars().take(300).collect());
            }
        }
        Some((self.calls[at].0.clone(), s.clone()))
    }

    /// The finished trace. Key-shaped text is taken out: a model can repeat what it was told.
    pub fn done(self) -> Vec<Step> {
        self.steps.into_iter().map(|mut s| {
            if s.kind == "thinking" {
                s.text = crate::redact::redact(s.text.trim()).0;
            } else if s.status == "running" {
                s.status = "failed".into();
            }
            s
        }).filter(|s| !s.text.is_empty()).collect()
    }
}

/// The tool's own name: gateways put the server's name in front (`mcp_swytchdrive_status`).
fn short(tool: &str) -> &str {
    tool.rsplit_once("swytchdrive_").map_or(tool, |(_, name)| name)
}

/// A step in plain words. None for a tool SwytchDrive doesn't serve.
pub fn title(tool: &str) -> Option<&'static str> {
    Some(match short(tool) {
        "list_setups" => "Look at what is set up",
        "next_step" => "Work out the next step",
        "study_source" => "Study what is there",
        "ask_person" => "Ask you a question",
        "status" => "Check the current state",
        "check_accounts" => "Check both accounts",
        "scan_source" => "Scan the source",
        "job_status" => "Wait for the background task",
        "cancel_job" => "Stop the background task",
        "list_folder" => "Open a folder in the scan",
        "preview_copy_all" => "Count a full copy",
        "draft_copy_plan" | "plan_from_spec" => "Build the plan",
        "get_spec" => "Read the saved move",
        "draft_spec" => "Save the move you described",
        "request_move" => "Ask you to approve the move",
        "pause_move" => "Pause the move",
        "verify" => "Check the copies",
        "list_policies" => "Read your rules",
        "draft_policy_preset" => "Propose new rules",
        _ => return None,
    })
}

fn count(n: u64, one: &str) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out} {one}{}", if n == 1 { "" } else { "s" })
}

/// What came back, in counts. None when the step's name already says it all.
fn outcome(name: &str, v: &Value) -> Option<String> {
    let num = |v: &Value, k: &str| v[k].as_u64();
    let len = |k: &str| v[k].as_array().map(|a| a.len() as u64);
    let scanned = |r: &Value| Some(format!("{}, {}", count(num(r, "files")?, "file"), crate::human_bytes(num(r, "owned_bytes")?)));
    let plan = |p: &Value| Some(format!("{}, {}{}", count(num(p, "files").or(num(p, "items"))?, "file"), crate::human_bytes(num(p, "bytes")?),
        num(p, "skipped").filter(|n| *n > 0).map(|n| format!(", {} skipped", count(n, "item"))).unwrap_or_default()));
    let task = || match v["state"].as_str()? {
        "running" => Some(num(v, "seen").filter(|n| *n > 0).map_or("Running".into(), |n| format!("Running, {} so far", count(n, "item")))),
        "done" => {
            let r = &v["result"];
            scanned(r).map(|s| if v["reused"] == true { format!("{s}, from the last scan") } else { s })
                .or_else(|| Some(format!("{} of {} checked", num(r, "verified")?, count(num(r, "total")?, "item"))))
        }
        "failed" => Some("The task failed".into()),
        "cancelled" => Some("Stopped".into()),
        _ => None,
    };
    match name {
        "scan_source" | "job_status" | "verify" | "cancel_job" => task(),
        "list_folder" => Some(count(len("rows")?, "item")),
        "study_source" => Some(format!("{}, {}", count(num(&v["all"], "files")?, "file"), crate::human_bytes(num(&v["all"], "bytes")?))),
        "draft_copy_plan" => plan(&v["plan"]),
        "plan_from_spec" => plan(if v["plan"].is_object() { &v["plan"] } else { &v["objects_plan"] }),
        "status" => {
            let p = &v["saved_plan"];
            Some(match (num(p, "done"), num(p, "total_items_including_folders")) {
                (Some(done), Some(total)) => format!("{done} of {} done", count(total, "item")),
                _ => "No saved plan".into(),
            })
        }
        "list_policies" => Some(count(len("active_local_rules")?, "active rule")),
        "request_move" | "draft_policy_preset" => Some("Waiting for you".into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn thinking_and_steps_keep_their_order_name_and_result() {
        let mut t = Trace::default();
        t.think("First I look ");
        t.think("at the source.");
        let tool = "mcp_swytchdrive_scan_source";
        assert_eq!(t.tool("c1", tool, tool, "running").unwrap().text, "Scan the source");
        let (id, s) = t.answered("scan_source", Ok(&json!({"state": "done", "reused": true, "result": {"files": 1204, "owned_bytes": 2048}, "top_level": [{"name": "Taxes"}]}))).unwrap();
        assert_eq!(id, "c1");
        assert!(s.outcome.as_deref().unwrap().starts_with("1,204 files, "), "{s:?}");
        // Hermes' end event has no label: the name must not turn into the raw tool name.
        assert_eq!(t.tool("c1", tool, "", "completed").unwrap().text, "Scan the source");
        t.think("Now the plan.");
        let steps = t.done();
        assert_eq!(steps.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(), ["thinking", "tool", "thinking"]);
        assert_eq!(steps[0].text, "First I look at the source.");
        assert_eq!(steps[1].status, "completed");
        assert!(!format!("{steps:?}").contains("Taxes"), "no file names in the trace");
    }

    #[test]
    fn a_refused_step_stays_failed_with_its_reason() {
        let mut t = Trace::default();
        t.tool("c1", "mcp_swytchdrive_request_move", "", "running");
        t.answered("request_move", Err("No saved plan. Draft one first.")).unwrap();
        let s = t.tool("c1", "mcp_swytchdrive_request_move", "", "completed").unwrap();
        assert_eq!((s.status.as_str(), s.outcome.as_deref()), ("failed", Some("No saved plan. Draft one first.")));
    }

    #[test]
    fn two_calls_of_one_tool_get_their_own_answers() {
        let mut t = Trace::default();
        t.tool("a", "list_folder", "", "running");
        t.tool("b", "list_folder", "", "running");
        assert_eq!(t.answered("list_folder", Ok(&json!({"rows": [1]}))).unwrap().0, "a");
        assert_eq!(t.answered("list_folder", Ok(&json!({"rows": [1, 2]}))).unwrap().0, "b");
        assert!(t.answered("list_folder", Ok(&json!({"rows": []}))).is_none());
        let s = t.done();
        assert_eq!(s[0].outcome.as_deref(), Some("1 item"));
        assert_eq!(s[1].outcome.as_deref(), Some("2 items"));
    }

    #[test]
    fn long_thinking_is_cut_and_every_tool_has_a_name() {
        let mut t = Trace::default();
        for _ in 0..50 {
            t.think(&"x".repeat(1000));
        }
        assert_eq!(t.done()[0].text.len(), MAX_THINKING);
        for tool in crate::mcp::tools().as_array().unwrap() {
            let name = tool["name"].as_str().unwrap();
            assert!(title(name).is_some(), "{name} needs a name for the chat");
        }
    }
}
