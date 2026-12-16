//! Read-only evidence. Never save a scan, open an approval list or create a job.
use crate::{
    drive::{Item, Role},
    lease::Lease,
    plan::{Action, Mode, Plan},
    swy::{CLEANUP_FILES, JOB_FILES, LIST_FILES},
    Ctx,
};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::fs;

#[derive(Serialize)]
pub struct Report {
    workspace: String,
    production: bool,
    destination_free: Option<u64>,
    inventory: Option<Inventory>,
}

#[derive(Serialize)]
struct Inventory {
    files: usize,
    subfolders: usize,
    restricted: usize,
    copy_bytes: u64,
}

fn summarize(items: &[Item], folder: &str) -> Result<Inventory> {
    ensure!(!folder.trim().is_empty(), "Choose a folder");
    let mut roots = items.iter().filter(|i| i.is_folder() && i.name == folder);
    let root = roots.next().context("Folder not found")?;
    ensure!(roots.next().is_none(), "Ambiguous folder name");
    ensure!(!root.id.is_empty(), "Missing folder identity");
    let plan = Plan::build(items, std::slice::from_ref(&root.id), Mode::Copy);
    let folders = plan.count(|a| *a == Action::Folder);
    Ok(Inventory {
        files: plan.items.len() - folders,
        subfolders: folders.checked_sub(1).context("Invalid root")?,
        restricted: plan.count(|a| matches!(a, Action::Skip(_))),
        copy_bytes: plan.bytes(),
    })
}

impl Ctx {
    pub fn preflight(&self, folder: Option<&str>) -> Result<Report> {
        let _lease = Lease::take(&self.data_dir)?;
        let config: serde_json::Value = serde_json::from_slice(&fs::read(
            self.swy.project.join(".swytchcode/tooling.json"),
        )?)?;
        let workspace = config["workspace"]
            .as_str()
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .context("Missing workspace")?;
        ensure!(
            self.swy.missing_methods(&self.methods.all()).is_empty(),
            "Missing Drive methods"
        );
        self.swy.validate_drive_policy(&self.methods)?;
        for path in LIST_FILES {
            let list = fs::read(self.swy.policy_file(path))?;
            if [JOB_FILES, CLEANUP_FILES].contains(path) {
                ensure!(
                    list.is_empty(),
                    "A write list is open. Review the current job."
                );
            }
        }
        let drive = self.drive();
        let source = drive.account(Role::Source)?;
        let dest = drive.account(Role::Dest)?;
        ensure!(
            !source.email.trim().is_empty()
                && !dest.email.trim().is_empty()
                && !source.email.trim().eq_ignore_ascii_case(dest.email.trim()),
            "Check both Drive identities"
        );
        let inventory = match folder {
            Some(name) => Some(summarize(&drive.scan(Role::Source, |_| {})?, name)?),
            None => None,
        };
        Ok(Report {
            workspace: workspace.to_owned(),
            production: config["mode"] == "production",
            destination_free: dest.free(),
            inventory,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_summary_excludes_siblings_and_rejects_ambiguous_names() {
        let root = Item {
            id: "r".into(),
            name: "Pilot".into(),
            mime: crate::drive::FOLDER.into(),
            parents: vec![],
            bytes: 0,
            md5: None,
            owned_by_me: true,
            can_copy: true,
        };
        let file = Item {
            id: "f".into(),
            name: "one".into(),
            mime: "text/plain".into(),
            parents: vec!["r".into()],
            bytes: 12,
            ..root.clone()
        };
        let outside = Item {
            id: "out".into(),
            parents: vec![],
            ..file.clone()
        };
        let mut items = vec![root.clone(), file, outside];
        let summary = summarize(&items, "Pilot").unwrap();
        assert_eq!(
            (summary.files, summary.subfolders, summary.copy_bytes),
            (1, 0, 12)
        );
        assert!(summarize(&items, "missing").is_err());
        items.push(Item {
            id: "second".into(),
            ..root
        });
        assert!(summarize(&items, "Pilot").is_err());
    }
}
