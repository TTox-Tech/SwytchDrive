//! Policies: the list, and a preset the person can activate.
use super::*;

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
        let Some(req) = crate::files::load_sealed::<PolicyRequest>(&dir.join(POLICY_REQUEST), "policy-request")? else { return Ok(None) };
        if expired(&req.at) {
            Self::clear(dir)?;
            return Ok(None);
        }
        ensure!((1..=MAX_PRESET).contains(&req.rules.len()), "Invalid policy request");
        for r in &req.rules {
            r.check()?;
        }
        // The card shows `lines`, Activate uses `rules`: they must say the same.
        ensure!(req.lines.iter().eq(req.rules.iter().map(|r| r.describe()).collect::<Vec<_>>().iter()), "Invalid policy request");
        Ok(Some(req))
    }

    pub fn clear(dir: &Path) -> Result<()> {
        crate::files::remove(&dir.join(POLICY_REQUEST))
    }

    /// The person's Activate. Caller holds the writer lease. Valid only if the local rules did
    /// not change since the assistant asked. `seen` is the proposal on the card. Returns how many
    /// rules were turned on.
    pub fn approve(dir: &Path, seen: &Self) -> Result<usize> {
        let req = Self::load(dir)?.context("No policy proposal is waiting.")?;
        ensure!(req == *seen, "{REPLACED}");
        Self::clear(dir)?;
        let mut library = crate::studio::Library::load(dir)?;
        ensure!(library.revision == req.revision, "Local rules changed after the assistant asked. Ask for a new proposal.");
        for rule in &req.rules {
            library.update(dir, rule.clone(), "activate")?;
        }
        Ok(req.rules.len())
    }
}

pub(super) fn list_policies(ctx: &Ctx) -> Result<Value> {
    let library = crate::studio::Library::load(&ctx.data_dir)?;
    let waiting = PolicyRequest::load(&ctx.data_dir)?.map(|r| json!({"name": r.name, "rules": r.lines}));
    Ok(json!({
        "active_local_rules": library.active.iter().map(|r| r.describe()).collect::<Vec<_>>(),
        "proposal_waiting_for_person": waiting,
        "choices": {"type": ["Any", "PDF", "XLSX", "JPG", "DOCX", "MP4"], "action": ["Any", "Copy", "Transfer"], "effect": ["Block", "Review"]},
        "note": "Block stops matching files; Review holds them until the person approves each one. Folder is a source path prefix. Rules apply to future plans."
    }))
}

pub(super) fn draft_policy_preset(ctx: &Ctx, args: &Value) -> Result<Value> {
    let name = args["name"].as_str().unwrap_or_default().trim().to_owned();
    ensure!(!name.is_empty() && name.chars().count() <= 80 && !name.chars().any(crate::hidden_char), "Give the preset a short name.");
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
    crate::files::save_sealed(&ctx.data_dir.join(POLICY_REQUEST), "policy-request", &req)?;
    Ok(json!({"state": "waiting_for_person", "rules": req.lines, "note": "Nothing is active yet. The person activates or denies this preset in SwytchDrive."}))
}
