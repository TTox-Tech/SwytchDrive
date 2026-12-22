//! Local restrictions on Drive plans. Swytchcode still enforces the installed pack and job list.
use crate::{
    drive::Item,
    plan::{Action, Plan},
    vault,
};
use anyhow::{Context, ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

/// What the rules library is bound to when encrypted (see `vault::lock_for`).
const PURPOSE: &str = "studio";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    folder: String,
    #[serde(rename = "type")]
    extension: String,
    action: String,
    effect: String,
}

impl Rule {
    /// One plain line for an approval card, e.g. "Block Any of MP4 files in Demo/Videos".
    pub fn describe(&self) -> String {
        let place = if self.folder.trim().is_empty() { "anywhere".to_owned() } else { format!("in {}", self.folder.trim()) };
        let kind = if self.extension == "Any" { "all".to_owned() } else { self.extension.clone() };
        let act = if self.action == "Any" { "any action".to_owned() } else { self.action.to_lowercase() };
        format!("{}: {} {} files {} ({})", self.name.trim(), self.effect, kind, place, act)
    }

    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && [&self.name, &self.folder]
                    .iter()
                    .all(|s| s.chars().count() <= 80 && !s.chars().any(crate::hidden_char)),
            "Invalid name or path"
        );
        ensure!(
            matches!(
                self.extension.as_str(),
                "Any" | "PDF" | "XLSX" | "JPG" | "DOCX" | "MP4"
            ) && matches!(self.action.as_str(), "Copy" | "Transfer" | "Any")
                && matches!(self.effect.as_str(), "Block" | "Review"),
            "Unsupported rule choice"
        );
        Ok(())
    }
}

/// One line of the rule history: what was done to which rule, and when (RFC 3339, UTC).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub at: String,
    pub operation: String,
    pub rule: Rule,
}

/// The newest changes kept for the history.
const CHANGES: usize = 100;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Library {
    pub revision: String,
    pub active: Vec<Rule>,
    pub versions: Vec<Rule>,
    #[serde(default)]
    pub undo: Option<(Rule, String)>,
    /// Newest first. Empty in libraries saved before it existed.
    #[serde(default)]
    pub changes: Vec<Change>,
}

impl Library {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join("studio.sdv");
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let data: Self = serde_json::from_slice(&vault::unlock_for(PURPOSE, &fs::read(path)?)?)?;
        ensure!(
            data.active.len() <= 64
                && data.versions.len() <= 20
                && data.changes.len() <= CHANGES
                && (data.active.is_empty() || !data.revision.is_empty()),
            "Invalid rule library"
        );
        for r in data.active.iter().chain(&data.versions).chain(data.changes.iter().map(|c| &c.rule)) {
            r.check()?;
        }
        if let Some((rule, op)) = &data.undo {
            rule.check()?;
            ensure!(matches!(op.as_str(), "activate" | "retire"), "Invalid rollback");
        }
        Ok(data)
    }

    // Caller holds the same writer lease as Job::run.
    pub fn update(&mut self, dir: &Path, rule: Rule, operation: &str) -> Result<()> {
        rule.check()?;
        let rollback = operation == "rollback";
        let operation = if rollback {
            let (previous, inverse) = self.undo.as_ref().context("No change to undo")?;
            ensure!(previous == &rule, "Refresh the rule library");
            inverse.clone()
        } else { operation.to_owned() };
        let operation = operation.as_str();
        match operation {
            "save" => (),
            "activate" => {
                ensure!(
                    self.active.len() < 64
                        && !self
                            .active
                            .iter()
                            .any(|r| r.name.trim().eq_ignore_ascii_case(rule.name.trim())),
                    "Choose a unique rule name (up to 64 active rules)"
                );
                self.active.push(rule.clone());
            }
            "retire" => {
                let pos = self
                    .active
                    .iter()
                    .position(|r| r == &rule)
                    .ok_or_else(|| anyhow::anyhow!("Rule changed. Refresh Rules."))?;
                self.active.remove(pos);
            }
            _ => anyhow::bail!("Unknown rule operation"),
        }
        if operation != "save" {
            self.revision = crate::job::new_id();
            self.undo = if rollback { None } else {
                Some((rule.clone(), if operation == "activate" { "retire" } else { "activate" }.into()))
            };
        }
        self.keep(dir, rule, operation)
    }

    /// Swap a rule that is on for an edited one in a single write, so no plan can be built in
    /// between without either. Caller holds the same writer lease as Job::run.
    pub fn replace(&mut self, dir: &Path, old: &Rule, new: Rule) -> Result<()> {
        new.check()?;
        let pos = self.active.iter().position(|r| r == old).context("Rule changed. Refresh Rules.")?;
        ensure!(
            !self.active.iter().enumerate().any(|(i, r)| i != pos && r.name.trim().eq_ignore_ascii_case(new.name.trim())),
            "Choose a unique rule name (up to 64 active rules)"
        );
        self.active[pos] = new.clone();
        self.revision = crate::job::new_id();
        self.undo = None;
        self.keep(dir, new, "replace")
    }

    /// Drop a rule that is off from the saved versions. Its history lines stay.
    pub fn forget(&mut self, dir: &Path, rule: &Rule) -> Result<()> {
        let name = rule.name.trim();
        ensure!(!self.active.iter().any(|r| r.name.trim().eq_ignore_ascii_case(name)), "Turn the rule off first.");
        self.versions.retain(|r| !r.name.trim().eq_ignore_ascii_case(name));
        self.write(dir)
    }

    fn keep(&mut self, dir: &Path, rule: Rule, operation: &str) -> Result<()> {
        self.changes.insert(0, Change { at: crate::audit::now(), operation: operation.into(), rule: rule.clone() });
        self.changes.truncate(CHANGES);
        self.versions.insert(0, rule);
        self.versions.truncate(20);
        self.write(dir)
    }

    fn write(&self, dir: &Path) -> Result<()> {
        let tmp = dir.join(format!("studio-{}.tmp", crate::job::new_id()));
        let mut f = fs::File::create_new(&tmp)?;
        std::io::Write::write_all(&mut f, &vault::lock_for(PURPOSE, &serde_json::to_vec(self)?)?)?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, dir.join("studio.sdv"))?;
        Ok(())
    }

    pub fn check_revision(&self, expected: &str) -> Result<()> {
        ensure!(
            self.revision == expected,
            "Local rules changed. Rebuild and review the Drive plan."
        );
        Ok(())
    }
}

// Resolve source ancestry from the full scan even if the user picks a nested file directly.
pub fn restrict(
    plan: &mut Plan,
    scan: &[Item],
    rules: &[Rule],
    holds: &HashMap<String, String>,
) -> Result<()> {
    if rules.is_empty() && holds.is_empty() {
        return Ok(());
    }
    let index: HashMap<_, _> = scan.iter().map(|x| (x.id.as_str(), x)).collect();
    ensure!(
        index.len() == scan.len(),
        "Duplicate source IDs. Scan again."
    );
    for entry in &mut plan.items {
        let item = &entry.item;
        let mut path = vec![];
        let mut current = item;
        let mut seen = HashSet::new();
        let mut held = None;
        loop {
            ensure!(
                seen.insert(&current.id) && current.parents.len() <= 1,
                "Ambiguous source ancestry. Review the scan."
            );
            if let Some(reason) = holds.get(&current.id) {
                held = Some(reason.clone());
            }
            let Some(parent) = current
                .parents
                .first()
                .and_then(|id| index.get(id.as_str()))
            else {
                break;
            };
            path.push(parent.name.as_str());
            current = parent;
        }
        if let Some(reason) = held {
            entry.action = Action::Skip(reason);
            continue;
        }
        let action = match entry.action {
            Action::Transfer => "Transfer",
            Action::Copy => "Copy",
            _ => continue,
        };
        path.reverse();
        let path = path.join("/").to_lowercase();
        let matched = rules
            .iter()
            .filter(|r| {
                (r.action == "Any" || r.action == action)
                    && (r.extension == "Any"
                        || item
                            .name
                            .rsplit_once('.')
                            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(&r.extension)))
                    && path.contains(&r.folder.trim().to_lowercase())
            })
            .max_by_key(|r| r.effect == "Block");
        if let Some(r) = matched {
            entry.action = Action::Skip(format!("{} · {}", r.effect, r.name));
        }
    }
    plan.settle_shortcuts();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{job::Job, plan::Mode};
    fn rule() -> Rule {
        serde_json::from_value(serde_json::json!({"name":"Tax","folder":"finance","type":"PDF","action":"Copy","effect":"Review"})).unwrap()
    }
    fn scan() -> Vec<Item> {
        let folder = Item {
            id: "p".into(),
            name: "Finance".into(),
            mime: crate::drive::FOLDER.into(),
            parents: vec![],
            bytes: 0,
            md5: None,
            owned_by_me: true,
            can_copy: true,
            modified: None,
            permission_ids: None,
            ..Default::default()
        };
        let file = Item {
            id: "f".into(),
            name: "file.Pdf".into(),
            parents: vec!["p".into()],
            mime: "x".into(),
            owned_by_me: false,
            bytes: 10,
            ..folder.clone()
        };
        vec![folder, file]
    }
    #[test]
    fn direct_pick_respects_parent_and_effective_copy() {
        let items = scan();
        let mut plan = Plan::build(&items, &["f".into()], Mode::Transfer);
        let mut block = rule();
        block.effect = "Block".into();
        restrict(&mut plan, &items, &[block, rule()], &HashMap::new()).unwrap();
        assert_eq!(plan.items[0].action, Action::Skip("Block · Tax".into()));
        assert_eq!(plan.bytes(), 0);
        assert!(Job::new(&plan, "a", "b").allowed_ids().is_empty());
    }
    #[test]
    fn hold_subtree_and_reject_cycles() {
        let mut items = scan();
        let mut plan = Plan::build(&items, &[], Mode::Copy);
        restrict(
            &mut plan,
            &items,
            &[],
            &HashMap::from([("p".into(), "Review".into())]),
        )
        .unwrap();
        assert!(plan
            .items
            .iter()
            .all(|x| matches!(x.action, Action::Skip(_))));
        items[0].parents.push("f".into());
        assert!(restrict(&mut plan, &items, &[rule()], &HashMap::new()).is_err());
    }
    #[test]
    fn invalid_rules_and_stale_plans_fail_closed() {
        let mut bad = rule();
        bad.effect = "Allow".into();
        assert!(bad.check().is_err());
        assert!(Library::default().check_revision("stale").is_err());
        assert!(Library::default().check_revision("").is_ok());
    }

    #[test]
    fn an_edited_rule_replaces_the_old_one_in_one_step() {
        let _guard = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var_os("SWYTCHDRIVE_PASSPHRASE");
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "fixture");
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut lib = Library::default();
        lib.update(dir, rule(), "activate").unwrap();
        let mut other = rule();
        other.name = "Other".into();
        lib.update(dir, other.clone(), "activate").unwrap();
        let before = lib.revision.clone();
        let mut edited = rule();
        edited.folder = "legal".into();
        lib.replace(dir, &rule(), edited.clone()).unwrap();
        assert_eq!(Library::load(dir).unwrap().active, [edited.clone(), other.clone()]);
        assert_ne!(lib.revision, before);
        // The old rule is gone, and a name another rule uses is refused.
        assert!(lib.replace(dir, &rule(), edited.clone()).is_err());
        assert!(lib.replace(dir, &edited, other.clone()).is_err());
        // Only a rule that is off can be forgotten.
        assert!(lib.forget(dir, &edited).is_err());
        lib.update(dir, edited.clone(), "retire").unwrap();
        lib.forget(dir, &edited).unwrap();
        let saved = Library::load(dir).unwrap();
        assert!(saved.versions.iter().all(|r| r.name != "Tax") && saved.changes.iter().any(|c| c.rule.name == "Tax"));
        match previous {
            Some(v) => std::env::set_var("SWYTCHDRIVE_PASSPHRASE", v),
            None => std::env::remove_var("SWYTCHDRIVE_PASSPHRASE"),
        }
    }

    #[test]
    fn encrypted_history_reopens_and_changes_invalidate_jobs() {
        let _guard = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::env::var_os("SWYTCHDRIVE_PASSPHRASE");
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "fixture");
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let mut lib = Library::load(dir).unwrap();
        lib.update(dir, rule(), "save").unwrap();
        assert!(Library::load(dir).unwrap().active.is_empty());
        assert!(lib.revision.is_empty());
        lib.update(dir, rule(), "activate").unwrap();
        assert!(lib.update(dir, rule(), "activate").is_err());
        assert_eq!(Library::load(dir).unwrap().changes.iter().map(|c| c.operation.as_str()).collect::<Vec<_>>(), ["activate", "save"]);
        let mut reopened = Library::load(dir).unwrap();
        assert_eq!(reopened.active, vec![rule()]);
        assert!(reopened.check_revision("").is_err());
        let old = reopened.revision.clone();
        reopened.update(dir, rule(), "retire").unwrap();
        assert!(reopened.check_revision(&old).is_err());
        assert!(Library::load(dir).unwrap().active.is_empty());
        let mut loaded = Library::load(dir).unwrap();
        loaded.update(dir, rule(), "rollback").unwrap();
        assert_eq!(loaded.active, vec![rule()]);
        assert!(loaded.update(dir, rule(), "rollback").is_err());
        let path = dir.join("studio.sdv");
        assert!(!fs::read(&path).unwrap().windows(7).any(|x| x == b"finance"));
        fs::write(path, b"damaged").unwrap();
        assert!(Library::load(dir).is_err());
        if let Some(value) = previous {
            std::env::set_var("SWYTCHDRIVE_PASSPHRASE", value)
        } else {
            std::env::remove_var("SWYTCHDRIVE_PASSPHRASE")
        }
    }
}
