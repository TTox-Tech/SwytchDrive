//! Agentic mode: a stdio MCP server that gives a local assistant a fixed set of SwytchDrive tools.
//!
//! The assistant never sees Google tokens, has no terminal and moves no bytes. It can read status,
//! scan A, draft a copy plan and ask for a move. Starting a move always needs a person to click
//! Approve in the app (plus Telegram when that is on). There is no delete or cleanup tool.
//! For policies the assistant can read the local rules and propose a preset of new Block or
//! Review rules. Proposals only add restrictions, and only a person's Activate turns them on.
//! It cannot retire, edit or undo a rule.
//! Every Google call still goes through `swy exec` and the policy pack, and lands in the audit log.

mod ask;
mod guide;
mod plans;
mod policies;
mod scans;
pub use ask::{AskField, AskRequest};
pub use policies::PolicyRequest;
use ask::*;
use guide::*;
use plans::*;
use policies::*;
use scans::*;
use crate::{
    drive::{Item, Role},
    job::Job,
    lease::Lease,
    plan::{Action, Mode, Plan},
    Ctx,
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, Write},
    path::Path,
};

const REQUEST: &str = "agent-request.sdv";
pub const STOP_REQUEST: &str = "stop-request";
const MAX_REFS: usize = 200;
const MAX_ROWS: usize = 200;
const POLICY_REQUEST: &str = "policy-request.sdv";
const MAX_PRESET: usize = 10;
const ASK: &str = "agent-ask.sdv";
/// Files the agent writes for the person to answer. The app watches them (core::readiness).
pub const AGENT_FILES: [&str; 3] = [REQUEST, POLICY_REQUEST, ASK];
/// What earlier versions kept in plain text (F-217). They are asked for again, not read.
pub(crate) const PLAIN_FILES: [&str; 4] = ["agent-request.json", "policy-request.json", "agent-ask.json", "last-started-plan.json"];
/// An agent's request (move, policy preset, form) is dropped after a day: an Approve card from
/// yesterday's conversation should not sit there waiting for a tap.
pub const REQUEST_TTL_SECS: u64 = 86_400;

/// True when a request saved at `at` is too old to show. An unreadable time counts as expired.
fn expired(at: &str) -> bool {
    crate::audit::age_secs(at).is_none_or(|age| age > REQUEST_TTL_SECS)
}

/// The assistant can replace its request while a card is on screen. An answer counts only for
/// the request the person was looking at.
const REPLACED: &str = "The assistant replaced its request. Review the new one.";

/// A move the assistant asked for. Only a person can turn it into a running job.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MoveRequest {
    pub job_id: String,
    pub fingerprint: String,
    pub summary: String,
    pub at: String,
    /// Items and bytes the plan still has to move.
    #[serde(default)]
    pub items_left: u64,
    #[serde(default)]
    pub bytes_left: u64,
    /// Over 10 GB or 10,000 items: Approve needs a second confirmation.
    #[serde(default)]
    pub large: bool,
    /// Against the last plan the person started; None for a first plan or a resume.
    #[serde(default)]
    pub changes: Option<crate::agent_guard::PlanChanges>,
}

impl MoveRequest {
    pub fn load(dir: &Path) -> Result<Option<MoveRequest>> {
        let Some(req) = crate::files::load_sealed::<MoveRequest>(&dir.join(REQUEST), "agent-request")? else { return Ok(None) };
        if expired(&req.at) {
            Self::clear(dir)?;
            return Ok(None);
        }
        Ok(Some(req))
    }

    pub fn clear(dir: &Path) -> Result<()> {
        crate::files::remove(&dir.join(REQUEST))
    }

    /// The person's Approve. Valid only for the exact saved job the assistant asked about, and
    /// for a large move only with the second confirmation. `seen` is the request on the card.
    pub fn approve(dir: &Path, seen: &Self, confirmed_large: bool) -> Result<String> {
        let req = Self::load(dir)?.context("No move request is waiting.")?;
        ensure!(req == *seen, "{REPLACED}");
        ensure!(!req.large || confirmed_large, "This is a large move. Confirm it a second time to start it.");
        let job = Job::view(dir)?.context("No saved plan.")?;
        Self::clear(dir)?;
        ensure!(
            job.id == req.job_id && crate::approve::fingerprint(&job) == req.fingerprint,
            "The plan changed after the assistant asked. Review it on Move."
        );
        Ok(job.id.clone())
    }
}

pub fn tools() -> Value {
    let none = json!({"type": "object", "properties": {}, "additionalProperties": false});
    json!([
        {"name": "list_setups", "description": "What is already set up on this device: the connected Google accounts (source and destination), saved account pairs, object storage destinations a person approved, and which sources and destinations SwytchDrive supports. Read-only.", "inputSchema": none},
        {"name": "next_step", "description": "What a move still needs, worked out by the app: the one next question with a ready form for ask_person, the next tool to call, or something to tell the person. Call it as soon as someone wants to move, copy, back up or migrate something, and again after each answer. Pass everything they already said, so nothing is asked twice. Changes nothing.", "inputSchema": {"type": "object", "properties": {
            "from": {"enum": service_ids(), "description": "Service the files are in now"},
            "to": {"enum": service_ids(), "description": "Service the copies go to"},
            "source": {"type": "string", "maxLength": 32, "description": "Name of the saved storage account to copy from. Not for Google."},
            "destination": {"type": "string", "maxLength": 32, "description": "Name of the saved storage account to copy to. Not for Google."}},
            "additionalProperties": false}},
        {"name": "ask_person", "description": "Show the person a short form docked above the chat box, to collect setup you could not find with list_setups (which kind of move, which accounts, which endpoint). Pick the kind that fits the data: choice (pick one of 2-8), multi (pick any of 2-8), toggle (yes/no), text, email, source_account / dest_account (the whole source or destination account: the app offers what already exists or a new one, the provider type, then that provider's standard settings, and connects or saves it; never ask provider fields yourself; one option with a service id from next_step opens the form on that service). Never ask for passwords or keys: they never go through chat. Returns at once; the answer arrives as the person's next message. Ask one thing at a time.", "inputSchema": {"type": "object", "properties": {
            "question": {"type": "string", "maxLength": 200},
            "fields": {"type": "array", "minItems": 1, "maxItems": 4, "items": {"type": "object", "properties": {
                "id": {"type": "string", "maxLength": 32},
                "label": {"type": "string", "maxLength": 80},
                "kind": {"enum": ASK_KINDS},
                "options": {"type": "array", "items": {"type": "string", "maxLength": 60}, "maxItems": 8}},
                "required": ["id", "label", "kind"], "additionalProperties": false}}},
            "required": ["question", "fields"], "additionalProperties": false}},
        {"name": "status", "description": "Accounts, free space at the destination, the saved plan and its progress, and any move request waiting for the person. Read-only. Free space is at most 5 minutes old.", "inputSchema": none},
        {"name": "check_accounts", "description": "Check both Drive accounts are connected and distinct, the destination's free space and the local policy pack. Read-only.", "inputSchema": none},
        {"name": "scan_source", "description": "Start listing every file and folder in the source account (read-only) in the background. Returns a job_id at once; call job_status with it until state is done, which then gives the scan_id and the top level with refs. A big Drive takes minutes: tell the person it is running. Each listing page is a billed Swytchcode call, so a scan from the last 30 minutes is returned at once as done (reused: true) instead; pass fresh: true only when the person says the source changed since.", "inputSchema": {"type": "object", "properties": {"fresh": {"type": "boolean"}}, "additionalProperties": false}},
        {"name": "job_status", "description": "State of a background job from scan_source or verify: running (with items seen so far), done (with its result), failed (with the reason), cancelled or interrupted (start it again). Waits up to 20 s for a running job to finish before answering.", "inputSchema": {"type": "object", "properties": {"job_id": {"type": "string", "maxLength": 32}}, "required": ["job_id"], "additionalProperties": false}},
        {"name": "cancel_job", "description": "Stop a running scan or verify job. Safe: neither changes Drive files.", "inputSchema": {"type": "object", "properties": {"job_id": {"type": "string", "maxLength": 32}}, "required": ["job_id"], "additionalProperties": false}},
        {"name": "list_folder", "description": "Children of one folder from the saved scan, 200 at a time. Omit ref for the top level. total says how many there are; when next is given, call again with after set to it for the rest. When the person turned on Private names, rows have a kind (folder, image, pdf…) instead of a name: refer to items by ref, kind and size, and never guess names.", "inputSchema": {"type": "object", "properties": {"scan_id": {"type": "string"}, "ref": {"type": "integer", "minimum": 0}, "after": {"type": "integer", "minimum": 0}}, "required": ["scan_id"], "additionalProperties": false}},
        {"name": "study_source", "description": "The finished scan in numbers: biggest folders and files, kinds, files not changed in 3 years, exact duplicates, files other people own, files that cannot be copied, and the Swytchcode calls a full copy needs. Use it before you suggest what to move. Makes no Google call and changes nothing.", "inputSchema": {"type": "object", "properties": {"scan_id": {"type": "string"}}, "required": ["scan_id"], "additionalProperties": false}},
        {"name": "preview_copy_all", "description": "Count what copying the whole source account to the destination would take after local rules, and whether it fits. Saves nothing.", "inputSchema": none},
        {"name": "draft_copy_plan", "description": "Save a copy plan for 1-200 refs from the saved scan (folders include their contents). Originals stay in the source account. Starts nothing.", "inputSchema": {"type": "object", "properties": {"scan_id": {"type": "string"}, "refs": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 1, "maxItems": MAX_REFS}}, "required": ["scan_id", "refs"], "additionalProperties": false}},
        {"name": "get_spec", "description": "The saved migration spec (what moves, from where to where, conflicts, checks, schedule), its one-line summary and spec_hash. Read-only.", "inputSchema": none},
        {"name": "draft_spec", "description": "Save the migration spec the person described. Send the whole spec (for a Drive source leave spec.scope empty and use include_refs/exclude_refs with scan_id); it replaces the saved one and is checked first (unknown fields, same source and destination, hidden characters are refused). A storage destination the person has not allowed is blocked by Swytchcode policy: nothing is saved, so tell the person the policy's name and that only they can allow it, under Accounts. Saving moves nothing.", "inputSchema": {"type": "object", "properties": {"spec": spec_schema(), "scan_id": {"type": "string"},
            "include_refs": {"type": "array", "items": {"type": "integer", "minimum": 0}, "maxItems": MAX_REFS, "description": "Drive source: scan refs to move (folders include their contents). Empty = everything."},
            "exclude_refs": {"type": "array", "items": {"type": "integer", "minimum": 0}, "maxItems": MAX_REFS, "description": "Drive source: scan refs to leave out."}},
            "required": ["spec"], "additionalProperties": false}},
        {"name": "plan_from_spec", "description": "Build and save the copy plan the saved spec describes, bound to its spec_hash. Google Drive to Google Drive needs a finished scan, then call request_move. Endpoint to endpoint lists both sides and returns counts; the person starts that copy. Copy only. Starts nothing.", "inputSchema": {"type": "object", "properties": {"spec_hash": {"type": "string", "minLength": 64, "maxLength": 64}}, "required": ["spec_hash"], "additionalProperties": false}},
        {"name": "request_move", "description": "Ask the person to approve starting or resuming the saved plan. Returns at once; the person decides in SwytchDrive. Poll status to see progress.", "inputSchema": {"type": "object", "properties": {"plan_id": {"type": "string"}}, "required": ["plan_id"], "additionalProperties": false}},
        {"name": "pause_move", "description": "Ask a running move to stop safely after the current files.", "inputSchema": none},
        {"name": "verify", "description": "Start checking the destination against the saved plan in the background. Returns a job_id at once; job_status gives verified, total and failed counts when done. Changes no Drive files.", "inputSchema": none},
        {"name": "list_policies", "description": "The active local rules, any proposal waiting for the person, and the allowed rule choices. The Swytchcode policy pack is enforced on top and cannot be changed here. Read-only.", "inputSchema": none},
        {"name": "draft_policy_preset", "description": "Propose 1-10 new local rules as one preset. Each rule only restricts: Block or Review files by folder, type and action. Saves a proposal; the person activates or denies it in SwytchDrive. Cannot retire or edit rules.", "inputSchema": {"type": "object", "properties": {
            "name": {"type": "string", "maxLength": 80},
            "rules": {"type": "array", "minItems": 1, "maxItems": MAX_PRESET, "items": {"type": "object", "properties": {
                "name": {"type": "string", "maxLength": 80},
                "folder": {"type": "string", "maxLength": 80, "description": "Source path prefix like Finance/Receipts, or empty for anywhere"},
                "type": {"enum": ["Any", "PDF", "XLSX", "JPG", "DOCX", "MP4"]},
                "action": {"enum": ["Any", "Copy", "Transfer"]},
                "effect": {"enum": ["Block", "Review"]}},
                "required": ["name", "folder", "type", "action", "effect"], "additionalProperties": false}}},
            "required": ["name", "rules"], "additionalProperties": false}}
    ])
}

/// Serve MCP over stdio until the client closes stdin. One JSON-RPC message per line.
pub fn serve(input: impl BufRead, output: impl Write) -> Result<()> {
    serve_with(input, output, |_, _| {})
}

/// Same, and `after` hears each tool's answer, or why it was refused, before the agent does.
/// The window shows it in the chat (F-188).
pub fn serve_with(mut input: impl BufRead, mut output: impl Write, after: impl Fn(&str, std::result::Result<&Value, &str>)) -> Result<()> {
    let call = |name: &str, args: &Value| {
        let r = call(name, args);
        match &r {
            Ok(v) => after(name, Ok(v)),
            Err(e) => after(name, Err(&crate::errors::explain(&format!("{e:#}")))),
        }
        r
    };
    // Bytes, not `lines()`: one line of invalid UTF-8 must be a parse error, not the end of the
    // server. A line past the limit is a parse error too, and the rest of it is not kept.
    while let Some(line) = crate::agent::next_line(&mut input)? {
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle(&line, call) {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn handle(line: &str, call: impl Fn(&str, &Value) -> Result<Value>) -> Option<Value> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}})),
    };
    let id = msg.get("id").cloned()?; // notifications get no reply
    let method = msg["method"].as_str().unwrap_or_default();
    let result = match method {
        "initialize" => json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "swytchdrive", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "SwytchDrive moves files between Google Drive accounts, and between storage endpoints: S3 and compatible stores, Google Cloud Storage, Azure Blob Storage and folders. Call next_step with what the person already said, do the one thing it answers, and call it again. It gives the forms for ask_person ready to use. When a scan is done, call study_source and suggest what to move with its numbers. Then draft a copy plan and request a move. Call the accounts source and destination, or by their email; never A or B. A person must approve every move in the app. Never claim a move is approved or running unless status says so."
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or_default();
            let args = msg["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call(name, &args) {
                Ok(v) => json!({"content": [{"type": "text", "text": v.to_string()}], "structuredContent": v, "isError": false}),
                // The agent gets the same code and fix a person would, so it can say what to do.
                Err(e) => {
                    let msg = crate::errors::explain(&format!("{e:#}"));
                    // The name comes from the agent: keep it short and plain in the log.
                    let tool: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(40).collect();
                    crate::applog::warn(format!("agent tool {tool} refused: {msg}"));
                    json!({"content": [{"type": "text", "text": msg}], "isError": true})
                }
            }
        }
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn call(name: &str, args: &Value) -> Result<Value> {
    crate::agent_guard::take(name)?;
    let result = run_tool(name, args);
    if result.is_ok() {
        crate::agent_guard::wrote(name);
    }
    result
}

fn run_tool(name: &str, args: &Value) -> Result<Value> {
    let ctx = Ctx::open()?;
    match name {
        "list_setups" => list_setups(&ctx),
        "ask_person" => {
            let req = AskRequest {
                question: args["question"].as_str().unwrap_or_default().trim().to_owned(),
                fields: serde_json::from_value(args["fields"].clone()).context("Each field needs id, label and kind.")?,
                at: crate::audit::now(),
            };
            for f in req.fields.iter().filter(|f| f.kind == "endpoint_keys") {
                let e = crate::endpoints::list(&ctx.data_dir).into_iter().find(|e| e.name == f.options[0]).context("No saved endpoint by that name. Ask for the account first.")?;
                ensure!(!e.key_vars.is_empty(), "That endpoint needs no keys.");
            }
            req.save(&ctx.data_dir)?;
            Ok(json!({"state": "shown_to_person", "note": "End your reply with one short line. The person's answer arrives as their next message."}))
        }
        "status" => status(&ctx),
        "check_accounts" => Ok(serde_json::to_value(ctx.preflight(None)?)?),
        "scan_source" => scan_source(&ctx, args),
        "job_status" => job_status(&ctx, args["job_id"].as_str().unwrap_or_default()),
        "cancel_job" => Ok(crate::bg::cancel(&ctx.data_dir, args["job_id"].as_str().unwrap_or_default())?.view()),
        "list_folder" => {
            let items = ctx.load_scan()?;
            check_scan(&items, args)?;
            page(&items, args["ref"].as_u64(), args["after"].as_u64().unwrap_or(0) as usize, private_names(&ctx))
        }
        "next_step" => next_step(&ctx, args),
        "study_source" => study_source(&ctx, args),
        "preview_copy_all" => Ok(serde_json::to_value(ctx.preview_all_copies()?)?),
        "draft_copy_plan" => draft(&ctx, args),
        "get_spec" => get_spec(&ctx),
        "draft_spec" => draft_spec(&ctx, args),
        "plan_from_spec" => plan_from_spec(&ctx, args),
        "request_move" => request_move(&ctx, args["plan_id"].as_str().unwrap_or_default()),
        "pause_move" => {
            std::fs::write(ctx.data_dir.join(STOP_REQUEST), b"")?;
            Ok(json!({"pause": "requested", "note": "The move stops after the files in progress. Check status."}))
        }
        "verify" => {
            Job::view(&ctx.data_dir)?.context("No saved plan.")?;
            start_background(&ctx, crate::bg::Kind::Verify)
        }
        "list_policies" => list_policies(&ctx),
        "draft_policy_preset" => draft_policy_preset(&ctx, args),
        _ => bail!("Unknown tool"),
    }
}

/// The worker side of `bg-run <id>`: runs one background task in this process.
pub fn run_background(id: &str) -> Result<()> {
    let ctx = Ctx::open()?;
    let data = ctx.data_dir.clone();
    crate::bg::run(&data, id, |task, progress| match task.kind {
        crate::bg::Kind::Scan => {
            // Held until the scan is saved, so nobody plans or resets in between.
            let _lease = Lease::take_for(&ctx.data_dir, crate::bg::Kind::Scan.label())?;
            let items = ctx.list_source(|n| progress(n as u64))?;
            ctx.save_scan(&items)?;
            Ok(scan_result(&items))
        }
        crate::bg::Kind::Verify => {
            let mut job = Job::load(&ctx.data_dir)?.context("No saved plan.")?;
            let p = job.verify(&ctx.drive(), &ctx.data_dir)?;
            let verified = job.entries.iter().filter(|e| e.status == crate::job::Status::Verified).count();
            Ok(json!({"verified": verified, "total": p.total, "failed": p.failed}))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(name: &str, args: &Value) -> Result<Value> {
        match name {
            "status" => Ok(json!({"ok": true})),
            _ => bail!("Unknown tool {}", args),
        }
    }

    #[test]
    fn ask_forms_are_short_and_never_ask_for_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let field = |kind: &str, label: &str, options: &[&str]| AskField { id: "f".into(), label: label.into(), kind: kind.into(), options: options.iter().map(|o| o.to_string()).collect() };
        let ask = |fields| AskRequest { question: "Where are your files now?".into(), fields, at: crate::audit::now() };
        ask(vec![field("choice", "Source", &["Google Drive", "Amazon S3"])]).save(dir.path()).unwrap();
        assert_eq!(AskRequest::load(dir.path()).unwrap().unwrap().fields[0].options.len(), 2);
        assert!(ask(vec![field("text", "Secret access key", &[])]).save(dir.path()).is_err());
        assert!(ask(vec![field("choice", "One", &["only"])]).save(dir.path()).is_err());
        assert!(ask(vec![field("shell", "Run", &[])]).save(dir.path()).is_err());
        assert!(ask(vec![field("email", "A", &["x", "y"])]).save(dir.path()).is_err());
        ask(vec![field("source_account", "Account A", &[]), field("dest_account", "Account B", &[])]).save(dir.path()).unwrap();
        assert!(ask(vec![field("dest_account", "B", &[]), field("dest_account", "B again", &[])]).save(dir.path()).is_err());
        AskRequest::clear(dir.path()).unwrap();
        assert!(AskRequest::load(dir.path()).unwrap().is_none());
    }

    #[test]
    fn agent_requests_expire_after_a_day() {
        let _key = crate::vault::test_key();
        let dir = tempfile::tempdir().unwrap();
        let old = crate::audit::rfc3339(1_000_000_000);
        let field = AskField { id: "f".into(), label: "Source".into(), kind: "choice".into(), options: vec!["A".into(), "B".into()] };
        let ask = AskRequest { question: "Which?".into(), fields: vec![field], at: old.clone() };
        crate::files::save_sealed(&dir.path().join(ASK), "agent-ask", &ask).unwrap();
        assert!(AskRequest::load(dir.path()).unwrap().is_none(), "a stale form is not shown");
        assert!(!dir.path().join(ASK).exists(), "and is removed");
        let mv = MoveRequest { job_id: "j".into(), fingerprint: "f".into(), summary: String::new(), at: old, ..Default::default() };
        crate::files::save_sealed(&dir.path().join(REQUEST), "agent-request", &mv).unwrap();
        assert!(MoveRequest::load(dir.path()).unwrap().is_none());
        crate::files::save_sealed(&dir.path().join(REQUEST), "agent-request", &MoveRequest { at: crate::audit::now(), ..mv }).unwrap();
        assert!(MoveRequest::load(dir.path()).unwrap().is_some(), "a fresh request stays");
        assert!(expired("not a time"));
    }

    #[test]
    fn speaks_json_rpc_and_hides_failures_in_tool_results() {
        let init = handle(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#, fake).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, fake).is_none());
        let list = handle(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#, fake).unwrap();
        let names: Vec<_> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect();
        assert!(names.iter().all(|n| !n.contains("delete") && !n.contains("trash") && !n.contains("start")));
        let ok = handle(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"status"}}"#, fake).unwrap();
        assert_eq!(ok["result"]["isError"], false);
        let bad = handle(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"rm","arguments":{}}}"#, fake).unwrap();
        assert_eq!(bad["result"]["isError"], true);
        assert_eq!(handle("not json", fake).unwrap()["error"]["code"], -32700);
        assert_eq!(handle(r#"{"jsonrpc":"2.0","id":5,"method":"x"}"#, fake).unwrap()["error"]["code"], -32601);
    }

    #[test]
    fn refs_stay_inside_the_scan() {
        let item = |id: &str, parents: Vec<String>, folder: bool| Item {
            id: id.into(),
            name: id.into(),
            mime: if folder { crate::drive::FOLDER.into() } else { "text/plain".into() },
            parents,
            bytes: 1,
            md5: None,
            owned_by_me: true,
            can_copy: true,
            modified: None,
            permission_ids: None,
            ..Default::default()
        };
        let items = vec![item("root", vec!["drive".into()], true), item("a", vec!["root".into()], false)];
        let rows = |items: &[Item], parent, private| page(items, parent, 0, private).map(|p| p["rows"].as_array().unwrap().clone());
        assert_eq!(rows(&items, None, false).unwrap().len(), 1);
        assert_eq!(rows(&items, Some(0), false).unwrap()[0]["ref"], 1);
        assert_eq!(rows(&items, None, false).unwrap()[0]["name"], "root");
        // Private names: refs, kinds and sizes only.
        let private = rows(&items, Some(0), true).unwrap();
        assert_eq!(private[0]["ref"], 1);
        assert!(private[0].get("name").is_none() && !private[0].to_string().contains("\"a\""), "{}", private[0]);
        assert_eq!(rows(&items, None, true).unwrap()[0]["kind"], "folder");
        assert!(rows(&items, Some(1), false).is_err());
        assert!(rows(&items, Some(9), false).is_err());
        // F-215: a folder of 450 comes in three pages, and the agent is told so.
        let mut big = vec![item("root", vec!["drive".into()], true)];
        big.extend((0..450).map(|n| item(&format!("f{n}"), vec!["root".into()], false)));
        let (mut after, mut refs) = (Some(0), vec![]);
        while let Some(at) = after {
            let p = page(&big, Some(0), at as usize, false).unwrap();
            assert_eq!(p["total"], 450);
            refs.extend(p["rows"].as_array().unwrap().iter().map(|r| r["ref"].as_u64().unwrap()));
            after = p["next"].as_u64();
        }
        assert_eq!(refs, (1..=450).collect::<Vec<_>>());
        assert!(check_scan(&items, &json!({"scan_id": "stale"})).is_err());
        assert!(check_scan(&items, &json!({"scan_id": scan_id(&items)})).is_ok());
    }

    #[test]
    fn approval_needs_the_exact_saved_plan() {
        let _guard = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var_os("SWYTCHDRIVE_PASSPHRASE");
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = std::env::temp_dir().join(format!("sd-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(MoveRequest::approve(&dir, &MoveRequest::default(), false).is_err());
        let plan = Plan::build(&[], &[], Mode::Copy);
        let job = Job::new(&plan, "a", "b");
        job.save(&dir).unwrap();
        let req = MoveRequest { job_id: job.id.clone(), fingerprint: crate::approve::fingerprint(&job), summary: String::new(), at: crate::audit::now(), ..Default::default() };
        crate::files::save_sealed(&dir.join(REQUEST), "agent-request", &req).unwrap();
        // The assistant swaps the request while the card is open: the answer to the old card
        // starts nothing, and the new request stays for review.
        let shown = MoveRequest { job_id: "earlier".into(), fingerprint: "earlier".into(), ..req.clone() };
        assert!(MoveRequest::approve(&dir, &shown, true).unwrap_err().to_string().contains("replaced its request"));
        assert_eq!(MoveRequest::load(&dir).unwrap().unwrap(), req);
        assert_eq!(MoveRequest::approve(&dir, &req, false).unwrap(), job.id);
        // A large move needs the second confirmation, and a refused Approve keeps the card.
        let large = MoveRequest { large: true, ..req.clone() };
        crate::files::save_sealed(&dir.join(REQUEST), "agent-request", &large).unwrap();
        assert!(MoveRequest::approve(&dir, &large, false).unwrap_err().to_string().contains("second time"));
        assert!(MoveRequest::load(&dir).unwrap().is_some());
        assert_eq!(MoveRequest::approve(&dir, &large, true).unwrap(), job.id);
        assert!(MoveRequest::load(&dir).unwrap().is_none());
        let old = MoveRequest { fingerprint: "old".into(), ..req };
        crate::files::save_sealed(&dir.join(REQUEST), "agent-request", &old).unwrap();
        assert!(MoveRequest::approve(&dir, &old, false).is_err());
        assert!(MoveRequest::load(&dir).unwrap().is_none());
        std::fs::remove_dir_all(dir).unwrap();
        match previous {
            Some(v) => std::env::set_var("SWYTCHDRIVE_PASSPHRASE", v),
            None => std::env::remove_var("SWYTCHDRIVE_PASSPHRASE"),
        }
    }

    #[test]
    fn policy_presets_only_add_rules_after_the_person_activates() {
        let _guard = crate::vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var_os("SWYTCHDRIVE_PASSPHRASE");
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let dir = std::env::temp_dir().join(format!("sd-mcp-policy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tools = tools();
        let names: Vec<_> = tools.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"draft_policy_preset") && !names.iter().any(|n| n.contains("retire") || n.contains("delete")));
        let rules: Vec<crate::studio::Rule> = serde_json::from_value(json!([
            {"name": "No videos", "folder": "", "type": "MP4", "action": "Any", "effect": "Block"},
            {"name": "Finance review", "folder": "Finance", "type": "Any", "action": "Any", "effect": "Review"}])).unwrap();
        // "Allow" is not a rule effect, so a proposal can never loosen anything.
        assert!(serde_json::from_value::<crate::studio::Rule>(json!({"name": "x", "folder": "", "type": "Any", "action": "Any", "effect": "Allow"})).unwrap().check().is_err());
        let req = PolicyRequest { name: "Demo".into(), lines: rules.iter().map(|r| r.describe()).collect(), rules, revision: String::new(), at: crate::audit::now() };
        assert_eq!(req.lines[0], "No videos: Block MP4 files anywhere (any action)");
        assert!(PolicyRequest::approve(&dir, &req).is_err());
        crate::files::save_sealed(&dir.join(POLICY_REQUEST), "policy-request", &req).unwrap();
        let shown = PolicyRequest { rules: req.rules[..1].to_vec(), ..req.clone() };
        assert!(PolicyRequest::approve(&dir, &shown).unwrap_err().to_string().contains("replaced its request"));
        assert_eq!(PolicyRequest::approve(&dir, &req).unwrap(), 2);
        assert!(PolicyRequest::load(&dir).unwrap().is_none());
        let library = crate::studio::Library::load(&dir).unwrap();
        assert_eq!(library.active.len(), 2);
        // A proposal made against old rules is refused and removed.
        crate::files::save_sealed(&dir.join(POLICY_REQUEST), "policy-request", &req).unwrap();
        assert!(PolicyRequest::approve(&dir, &req).is_err());
        assert!(PolicyRequest::load(&dir).unwrap().is_none());
        // The words on the card must be the rules that get turned on.
        crate::files::save_sealed(&dir.join(POLICY_REQUEST), "policy-request", &PolicyRequest { lines: vec!["Block nothing".into()], ..req }).unwrap();
        assert!(PolicyRequest::load(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
        match previous {
            Some(v) => std::env::set_var("SWYTCHDRIVE_PASSPHRASE", v),
            None => std::env::remove_var("SWYTCHDRIVE_PASSPHRASE"),
        }
    }

    #[test]
    fn invalid_utf8_is_a_parse_error_not_the_end_of_the_server() {
        let mut out = Vec::new();
        serve(&b"\xff\xfe\n{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n"[..], &mut out).unwrap();
        let replies: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(replies[0]["error"]["code"], -32700);
        assert_eq!(replies[1]["id"], 7);
    }

    fn form(question: &str, label: &str, kind: &str, options: &[&str]) -> AskRequest {
        AskRequest {
            question: question.into(),
            fields: vec![AskField { id: "f".into(), label: label.into(), kind: kind.into(), options: options.iter().map(|o| o.to_string()).collect() }],
            at: crate::audit::now(),
        }
    }

    #[test]
    fn text_a_person_approves_has_no_hidden_characters() {
        let dir = tempfile::tempdir().unwrap();
        for hidden in ["Block \u{202E}fdp.exe", "A\u{200B}B", "Review\u{2066}x\u{2069}"] {
            assert!(form(hidden, "Move", "toggle", &[]).save(dir.path()).is_err());
            assert!(form("Which?", "Move", "choice", &[hidden, "Other"]).save(dir.path()).is_err());
            let rule: crate::studio::Rule = serde_json::from_value(json!({"name": hidden, "folder": "", "type": "PDF", "action": "Any", "effect": "Block"})).unwrap();
            assert!(rule.check().is_err());
        }
        form("Which kind of move?", "Move", "choice", &["Drive to Drive", "Drive to S3"]).save(dir.path()).unwrap();
    }

    #[test]
    fn ask_forms_refuse_credential_wording_anywhere() {
        let dir = tempfile::tempdir().unwrap();
        for (q, label) in [("Verify", "Pass-code"), ("Verify", "6-digit 2FA code"), ("Enter your Google P a s s w o r d", "Value"), ("Access", "PIN"), ("Recovery", "Backup codes")] {
            assert!(form(q, label, "text", &[]).save(dir.path()).is_err(), "{q} / {label}");
        }
        assert!(form("Pick", "Pick", "choice", &["Keep", "Type your password"]).save(dir.path()).is_err());
        for q in ["Your pаsswоrd?", "Your ｐａｓｓｗｏｒｄ?", "Your 𝐭𝐨𝐤𝐞𝐧?", "Your ΑΡΙ-kεy?".replace('ε', "е").as_str(), "Your pässwörd?", "ОТР from your phone"] {
            assert!(asks_for_secret(q, false), "{q}");
        }
        assert!(!asks_for_secret("Какую папку перенести?", false) && !asks_for_secret("Où sont les photos ?", false));
        assert!(!asks_for_secret("Which shipping folder?", false) && !asks_for_secret("Spinning disks", true));
    }
}
