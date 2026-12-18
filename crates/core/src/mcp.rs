//! Agentic mode: a stdio MCP server that gives a local assistant a fixed set of SwytchDrive tools.
//!
//! The assistant never sees Google tokens, has no terminal and moves no bytes. It can read status,
//! scan A, draft a copy plan and ask for a move. Starting a move always needs a person to click
//! Approve in the app (plus Telegram when that is on). There is no delete or cleanup tool.
//! For policies the assistant can read the local rules and propose a preset of new Block or
//! Review rules. Proposals only add restrictions, and only a person's Activate turns them on.
//! It cannot retire, edit or undo a rule.
//! Every Google call still goes through `swy exec` and the policy pack, and lands in the audit log.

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

const REQUEST: &str = "agent-request.json";
pub const STOP_REQUEST: &str = "stop-request";
const MAX_REFS: usize = 200;
const MAX_ROWS: usize = 200;
const POLICY_REQUEST: &str = "policy-request.json";
const MAX_PRESET: usize = 10;

/// A preset of local rules the assistant proposed. Only a person can activate it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PolicyRequest {
    pub name: String,
    pub rules: Vec<crate::studio::Rule>,
    pub lines: Vec<String>,
    /// The rule library revision the proposal was made against.
    pub revision: String,
    pub at: String,
}

impl PolicyRequest {
    pub fn load(dir: &Path) -> Result<Option<PolicyRequest>> {
        match std::fs::read(dir.join(POLICY_REQUEST)) {
            Ok(b) => {
                let req: PolicyRequest = serde_json::from_slice(&b)?;
                ensure!((1..=MAX_PRESET).contains(&req.rules.len()), "Invalid policy request");
                for r in &req.rules {
                    r.check()?;
                }
                Ok(Some(req))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn clear(dir: &Path) -> Result<()> {
        match std::fs::remove_file(dir.join(POLICY_REQUEST)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// The person's Activate. Caller holds the writer lease. Valid only if the local rules did
    /// not change since the assistant asked. Returns how many rules were turned on.
    pub fn approve(dir: &Path) -> Result<usize> {
        let req = Self::load(dir)?.context("No policy proposal is waiting.")?;
        Self::clear(dir)?;
        let mut library = crate::studio::Library::load(dir)?;
        ensure!(library.revision == req.revision, "Local rules changed after the assistant asked. Ask for a new proposal.");
        for rule in &req.rules {
            library.update(dir, rule.clone(), "activate")?;
        }
        Ok(req.rules.len())
    }
}

/// A move the assistant asked for. Only a person can turn it into a running job.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoveRequest {
    pub job_id: String,
    pub fingerprint: String,
    pub summary: String,
    pub at: String,
}

impl MoveRequest {
    pub fn load(dir: &Path) -> Result<Option<MoveRequest>> {
        match std::fs::read(dir.join(REQUEST)) {
            Ok(b) => Ok(Some(serde_json::from_slice(&b)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn clear(dir: &Path) -> Result<()> {
        match std::fs::remove_file(dir.join(REQUEST)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// The person's Approve. Valid only for the exact saved job the assistant asked about.
    pub fn approve(dir: &Path) -> Result<String> {
        let req = Self::load(dir)?.context("No move request is waiting.")?;
        let job = Job::load(dir)?.context("No saved plan.")?;
        Self::clear(dir)?;
        ensure!(
            job.id == req.job_id && crate::approve::fingerprint(&job) == req.fingerprint,
            "The plan changed after the assistant asked. Review it on Move."
        );
        Ok(job.id)
    }
}

pub fn tools() -> Value {
    let none = json!({"type": "object", "properties": {}, "additionalProperties": false});
    json!([
        {"name": "status", "description": "Accounts, free space on B, the saved plan and its progress, and any move request waiting for the person. Read-only.", "inputSchema": none},
        {"name": "check_accounts", "description": "Check both Drive accounts are connected and distinct, the destination's free space and the local policy pack. Read-only.", "inputSchema": none},
        {"name": "scan_source", "description": "List every file and folder in account A (read-only) and save the scan. Returns a scan_id and the top level with refs. Can take minutes on a large Drive.", "inputSchema": none},
        {"name": "list_folder", "description": "Children of one folder from the saved scan. Omit ref for the top level.", "inputSchema": {"type": "object", "properties": {"scan_id": {"type": "string"}, "ref": {"type": "integer", "minimum": 0}}, "required": ["scan_id"], "additionalProperties": false}},
        {"name": "preview_copy_all", "description": "Count what copying all of A to B would take after local rules, and whether it fits. Saves nothing.", "inputSchema": none},
        {"name": "draft_copy_plan", "description": "Save a copy plan for 1-200 refs from the saved scan (folders include their contents). Originals stay in A. Starts nothing.", "inputSchema": {"type": "object", "properties": {"scan_id": {"type": "string"}, "refs": {"type": "array", "items": {"type": "integer", "minimum": 0}, "minItems": 1, "maxItems": MAX_REFS}}, "required": ["scan_id", "refs"], "additionalProperties": false}},
        {"name": "request_move", "description": "Ask the person to approve starting or resuming the saved plan. Returns at once; the person decides in SwytchDrive. Poll status to see progress.", "inputSchema": {"type": "object", "properties": {"plan_id": {"type": "string"}}, "required": ["plan_id"], "additionalProperties": false}},
        {"name": "pause_move", "description": "Ask a running move to stop safely after the current files.", "inputSchema": none},
        {"name": "verify", "description": "Check the destination against the saved plan and report verified counts. Changes no Drive files.", "inputSchema": none},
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
pub fn serve(input: impl BufRead, mut output: impl Write) -> Result<()> {
    for line in input.lines() {
        let line = line?;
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

type Call = fn(&str, &Value) -> Result<Value>;

fn handle(line: &str, call: Call) -> Option<Value> {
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
            "instructions": "SwytchDrive moves Google Drive files from account A to B. You can inspect, scan, draft copy plans and request a move. A person must approve every move in the app. Never claim a move is approved or running unless status says so."
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or_default();
            let args = msg["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call(name, &args) {
                Ok(v) => json!({"content": [{"type": "text", "text": v.to_string()}], "structuredContent": v, "isError": false}),
                Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            }
        }
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn call(name: &str, args: &Value) -> Result<Value> {
    let ctx = Ctx::open()?;
    match name {
        "status" => status(&ctx),
        "check_accounts" => Ok(serde_json::to_value(ctx.preflight(None)?)?),
        "scan_source" => scan_source(&ctx),
        "list_folder" => {
            let items = ctx.load_scan()?;
            check_scan(&items, args)?;
            Ok(json!({"rows": rows(&items, args["ref"].as_u64())?}))
        }
        "preview_copy_all" => Ok(serde_json::to_value(ctx.preview_all_copies()?)?),
        "draft_copy_plan" => draft(&ctx, args),
        "request_move" => request_move(&ctx, args["plan_id"].as_str().unwrap_or_default()),
        "pause_move" => {
            std::fs::write(ctx.data_dir.join(STOP_REQUEST), b"")?;
            Ok(json!({"pause": "requested", "note": "The move stops after the files in progress. Check status."}))
        }
        "verify" => {
            let mut job = Job::load(&ctx.data_dir)?.context("No saved plan.")?;
            let p = job.verify(&ctx.drive(), &ctx.data_dir)?;
            let verified = job.entries.iter().filter(|e| e.status == crate::job::Status::Verified).count();
            Ok(json!({"verified": verified, "total": p.total, "failed": p.failed}))
        }
        "list_policies" => list_policies(&ctx),
        "draft_policy_preset" => draft_policy_preset(&ctx, args),
        _ => bail!("Unknown tool"),
    }
}

fn list_policies(ctx: &Ctx) -> Result<Value> {
    let library = crate::studio::Library::load(&ctx.data_dir)?;
    let waiting = PolicyRequest::load(&ctx.data_dir)?.map(|r| json!({"name": r.name, "rules": r.lines}));
    Ok(json!({
        "active_local_rules": library.active.iter().map(|r| r.describe()).collect::<Vec<_>>(),
        "proposal_waiting_for_person": waiting,
        "choices": {"type": ["Any", "PDF", "XLSX", "JPG", "DOCX", "MP4"], "action": ["Any", "Copy", "Transfer"], "effect": ["Block", "Review"]},
        "note": "Block stops matching files; Review holds them until the person approves each one. Folder is a source path prefix. Rules apply to future plans."
    }))
}

fn draft_policy_preset(ctx: &Ctx, args: &Value) -> Result<Value> {
    let name = args["name"].as_str().unwrap_or_default().trim().to_owned();
    ensure!(!name.is_empty() && name.chars().count() <= 80 && !name.chars().any(char::is_control), "Give the preset a short name.");
    let rules: Vec<crate::studio::Rule> = serde_json::from_value(args["rules"].clone()).context("Each rule needs name, folder, type, action and effect.")?;
    ensure!((1..=MAX_PRESET).contains(&rules.len()), "Propose 1 to {MAX_PRESET} rules.");
    let library = crate::studio::Library::load(&ctx.data_dir)?;
    let mut names: Vec<String> = library.active.iter().map(|r| r.name.trim().to_lowercase()).collect();
    for r in &rules {
        r.check()?;
        let n = r.name.trim().to_lowercase();
        ensure!(!names.contains(&n), "Rule name already used: {}", r.name.trim());
        names.push(n);
    }
    ensure!(library.active.len() + rules.len() <= 64, "Too many active rules.");
    let req = PolicyRequest {
        name,
        lines: rules.iter().map(|r| r.describe()).collect(),
        rules,
        revision: library.revision,
        at: crate::audit::now(),
    };
    let _lease = Lease::take(&ctx.data_dir)?;
    let tmp = ctx.data_dir.join(format!("{POLICY_REQUEST}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(&req)?)?;
    std::fs::rename(tmp, ctx.data_dir.join(POLICY_REQUEST))?;
    Ok(json!({"state": "waiting_for_person", "rules": req.lines, "note": "Nothing is active yet. The person activates or denies this preset in SwytchDrive."}))
}

fn status(ctx: &Ctx) -> Result<Value> {
    let d = ctx.drive();
    let account = |r| d.account(r).ok();
    let (a, b) = (account(Role::Source), account(Role::Dest));
    let job = Job::load(&ctx.data_dir)?.map(|j| {
        let p = j.progress();
        json!({"plan_id": j.id, "total_items_including_folders": p.total, "done": p.done, "failed": p.failed,
               "waiting": p.waiting, "started": j.needs_resume() || p.done > 0})
    });
    let request = MoveRequest::load(&ctx.data_dir)?.map(|r| json!({"plan_id": r.job_id, "summary": r.summary, "waiting_since": r.at}));
    Ok(json!({
        "source": a.as_ref().map(|x| &x.email),
        "destination": b.as_ref().map(|x| &x.email),
        "destination_free_bytes": b.as_ref().and_then(|x| x.free()),
        "saved_plan": job,
        "move_request_waiting_for_person": request,
        "busy": Lease::take(&ctx.data_dir).is_err(),
    }))
}

fn scan_id(items: &[Item]) -> String {
    let mut h = Sha256::new();
    for i in items {
        h.update(i.id.as_bytes());
        h.update([0]);
    }
    h.finalize()[..6].iter().map(|b| format!("{b:02x}")).collect()
}

fn check_scan(items: &[Item], args: &Value) -> Result<()> {
    ensure!(args["scan_id"].as_str() == Some(scan_id(items).as_str()), "The scan changed. Call scan_source again.");
    Ok(())
}

/// Refs are positions in the saved scan, so Drive IDs never leave the machine.
fn rows(items: &[Item], parent: Option<u64>) -> Result<Vec<Value>> {
    let parent_id = match parent {
        Some(r) => {
            let item = items.get(r as usize).context("Unknown ref.")?;
            ensure!(item.is_folder(), "That ref is a file.");
            Some(item.id.as_str())
        }
        None => None,
    };
    let ids: std::collections::HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    Ok(items
        .iter()
        .enumerate()
        .filter(|(_, i)| match parent_id {
            Some(p) => i.parents.iter().any(|x| x == p),
            None => !i.parents.iter().any(|x| ids.contains(x.as_str())),
        })
        .take(MAX_ROWS)
        .map(|(n, i)| json!({"ref": n, "name": i.name, "folder": i.is_folder(), "bytes": i.bytes, "owned_by_source": i.owned_by_me}))
        .collect())
}

fn scan_source(ctx: &Ctx) -> Result<Value> {
    let items = {
        let _lease = Lease::take(&ctx.data_dir)?;
        ctx.drive().scan(Role::Source, |_| {})?
    };
    ctx.save_scan(&items)?;
    let files = items.iter().filter(|i| !i.is_folder()).count();
    let owned: u64 = items.iter().filter(|i| i.owned_by_me).map(|i| i.bytes).fold(0, u64::saturating_add);
    Ok(json!({"scan_id": scan_id(&items), "items": items.len(), "files": files, "owned_bytes": owned, "top_level": rows(&items, None)?}))
}

fn draft(ctx: &Ctx, args: &Value) -> Result<Value> {
    let items = ctx.load_scan()?;
    check_scan(&items, args)?;
    let refs: Vec<usize> = args["refs"].as_array().context("refs required")?.iter().map(|r| r.as_u64().map(|n| n as usize)).collect::<Option<_>>().context("refs must be numbers")?;
    ensure!((1..=MAX_REFS).contains(&refs.len()), "Choose 1 to {MAX_REFS} refs.");
    let mut select = Vec::new();
    for r in refs {
        let id = items.get(r).context("Unknown ref.")?.id.clone();
        ensure!(!select.contains(&id), "Duplicate ref.");
        select.push(id);
    }
    let mut plan = Plan::build(&items, &select, Mode::Copy);
    let library = crate::studio::Library::load(&ctx.data_dir)?;
    crate::studio::restrict(&mut plan, &items, &library.active, &Default::default())?;
    ensure!(plan.items.iter().any(|x| x.action == Action::Copy), "No eligible files after local rules.");
    let d = ctx.drive();
    let (a, b) = (d.account(Role::Source)?, d.account(Role::Dest)?);
    ensure!(!b.email.trim().is_empty() && !a.email.eq_ignore_ascii_case(&b.email), "Source and destination are the same account.");
    let fit = plan.fit(&b);
    let summary = json!({"files": plan.count(|x| *x == Action::Copy), "folders": plan.count(|x| *x == Action::Folder),
        "skipped": plan.count(|x| matches!(x, Action::Skip(_))), "bytes": fit.needed, "destination_free_bytes": fit.free, "fits": fit.fits});
    ensure!(fit.fits, "Not enough space in B: {summary}");
    let _lease = Lease::take(&ctx.data_dir)?;
    if let Some(old) = Job::load(&ctx.data_dir)? {
        ensure!(!old.needs_resume(), "A move is half done. Ask the person to resume it first.");
    }
    crate::studio::Library::load(&ctx.data_dir)?.check_revision(&library.revision)?;
    let mut job = Job::new(&plan, &a.email, &b.email);
    job.rule_revision = library.revision;
    job.save(&ctx.data_dir)?;
    MoveRequest::clear(&ctx.data_dir)?;
    Ok(json!({"plan_id": job.id, "plan": summary, "next": "Call request_move with this plan_id. Nothing has started."}))
}

fn request_move(ctx: &Ctx, plan_id: &str) -> Result<Value> {
    let job = Job::load(&ctx.data_dir)?.context("No saved plan. Draft one first.")?;
    ensure!(job.id == plan_id, "That plan is no longer the saved plan. Check status.");
    let p = job.progress();
    let req = MoveRequest {
        job_id: job.id.clone(),
        fingerprint: crate::approve::fingerprint(&job),
        summary: format!("Copy {} items ({} left) from {} to {}.", p.total, p.total - p.done, job.source_email, job.dest_email),
        at: crate::audit::now(),
    };
    let tmp = ctx.data_dir.join(format!("{REQUEST}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec(&req)?)?;
    std::fs::rename(tmp, ctx.data_dir.join(REQUEST))?;
    Ok(json!({"state": "waiting_for_person", "note": "The person approves or denies this in SwytchDrive. Nothing runs until then. Check status later."}))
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
        };
        let items = vec![item("root", vec!["drive".into()], true), item("a", vec!["root".into()], false)];
        assert_eq!(rows(&items, None).unwrap().len(), 1);
        assert_eq!(rows(&items, Some(0)).unwrap()[0]["ref"], 1);
        assert!(rows(&items, Some(1)).is_err());
        assert!(rows(&items, Some(9)).is_err());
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
        assert!(MoveRequest::approve(&dir).is_err());
        let plan = Plan::build(&[], &[], Mode::Copy);
        let job = Job::new(&plan, "a", "b");
        job.save(&dir).unwrap();
        let req = MoveRequest { job_id: job.id.clone(), fingerprint: crate::approve::fingerprint(&job), summary: String::new(), at: String::new() };
        std::fs::write(dir.join(REQUEST), serde_json::to_vec(&req).unwrap()).unwrap();
        assert_eq!(MoveRequest::approve(&dir).unwrap(), job.id);
        assert!(MoveRequest::load(&dir).unwrap().is_none());
        std::fs::write(dir.join(REQUEST), serde_json::to_vec(&MoveRequest { fingerprint: "old".into(), ..req }).unwrap()).unwrap();
        assert!(MoveRequest::approve(&dir).is_err());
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
        assert!(PolicyRequest::approve(&dir).is_err());
        let rules: Vec<crate::studio::Rule> = serde_json::from_value(json!([
            {"name": "No videos", "folder": "", "type": "MP4", "action": "Any", "effect": "Block"},
            {"name": "Finance review", "folder": "Finance", "type": "Any", "action": "Any", "effect": "Review"}])).unwrap();
        // "Allow" is not a rule effect, so a proposal can never loosen anything.
        assert!(serde_json::from_value::<crate::studio::Rule>(json!({"name": "x", "folder": "", "type": "Any", "action": "Any", "effect": "Allow"})).unwrap().check().is_err());
        let req = PolicyRequest { name: "Demo".into(), lines: rules.iter().map(|r| r.describe()).collect(), rules, revision: String::new(), at: String::new() };
        assert_eq!(req.lines[0], "No videos: Block MP4 files anywhere (any action)");
        std::fs::write(dir.join(POLICY_REQUEST), serde_json::to_vec(&req).unwrap()).unwrap();
        assert_eq!(PolicyRequest::approve(&dir).unwrap(), 2);
        assert!(PolicyRequest::load(&dir).unwrap().is_none());
        let library = crate::studio::Library::load(&dir).unwrap();
        assert_eq!(library.active.len(), 2);
        // A proposal made against old rules is refused and removed.
        std::fs::write(dir.join(POLICY_REQUEST), serde_json::to_vec(&req).unwrap()).unwrap();
        assert!(PolicyRequest::approve(&dir).is_err());
        assert!(PolicyRequest::load(&dir).unwrap().is_none());
        std::fs::remove_dir_all(dir).unwrap();
        match previous {
            Some(v) => std::env::set_var("SWYTCHDRIVE_PASSPHRASE", v),
            None => std::env::remove_var("SWYTCHDRIVE_PASSPHRASE"),
        }
    }
}
