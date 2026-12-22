//! Read-only evidence. Never save a scan, open an approval list or create a job.
use crate::{
    drive::{Item, Role},
    lease::Lease,
    plan::{Action, Mode, Plan},
    swy::{CLEANUP_FILES, JOB_FILES, LIST_FILES, SHARE_EMAILS, SHARE_PEOPLE},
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
    #[serde(skip_serializing_if = "Option::is_none")]
    copy_preview: Option<CopyPreview>,
}

#[derive(Serialize)]
struct Inventory {
    files: usize,
    subfolders: usize,
    restricted: usize,
    copy_bytes: u64,
}

#[derive(Serialize)]
struct CopyPreview {
    eligible: usize,
    skipped: usize,
    bytes: u64,
    fits: Option<bool>,
}

fn preview(
    items: &[Item],
    rules: &[crate::studio::Rule],
    dest: &crate::drive::AccountInfo,
) -> Result<CopyPreview> {
    let mut plan = Plan::build(items, &[], Mode::Copy);
    let ids: std::collections::HashSet<_> = items.iter().map(|i| &i.id).collect();
    ensure!(
        plan.items.len() == items.len()
            && ids.len() == items.len()
            && items
                .iter()
                .all(|i| !i.id.is_empty() && i.parents.len() <= 1),
        "Incomplete or ambiguous inventory"
    );
    crate::studio::restrict(&mut plan, items, rules, &Default::default())?;
    let fit = plan.fit(dest);
    Ok(CopyPreview {
        eligible: plan.count(|a| *a == Action::Copy),
        skipped: plan.count(|a| matches!(a, Action::Skip(_))),
        bytes: fit.needed,
        fits: fit.free.map(|_| fit.fits),
    })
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
        self.inspect_drive(folder, false)
    }

    pub fn preview_all_copies(&self) -> Result<Report> {
        self.inspect_drive(None, true)
    }

    fn inspect_drive(&self, folder: Option<&str>, all: bool) -> Result<Report> {
        let _lease = Lease::take_for(&self.data_dir, "scanning the source")?;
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
            if [JOB_FILES, CLEANUP_FILES, SHARE_PEOPLE, SHARE_EMAILS].contains(path) {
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
        // One listing at most, and none when a recent saved scan exists: every page is a
        // billed call, and the agent asks for the copy preview often (F-135). A fresh listing
        // is not saved, so the agent's scan refs stay valid.
        let items = if folder.is_some() || all {
            Some(match self.reusable_scan() {
                Some((items, _)) => items,
                None => {
                    let items = drive.scan(Role::Source, |_| {})?;
                    let (a, b) = (drive.account(Role::Source)?, drive.account(Role::Dest)?);
                    ensure!(source.email == a.email && dest.email == b.email, "Accounts changed while scanning");
                    items
                }
            })
        } else {
            None
        };
        let inventory = match (folder, &items) {
            (Some(name), Some(items)) => Some(summarize(items, name)?),
            _ => None,
        };
        let copy_preview = match (all, &items) {
            (true, Some(items)) => Some(preview(items, &crate::studio::Library::load(&self.data_dir)?.active, &dest)?),
            _ => None,
        };
        Ok(Report {
            copy_preview,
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
    fn preview_counts_files_and_rejects_duplicate_ids() {
        let file = Item {
            id: "a".into(),
            name: "a".into(),
            mime: "text/plain".into(),
            parents: vec![],
            bytes: 15,
            md5: None,
            owned_by_me: true,
            can_copy: true,
            modified: None,
            permission_ids: None,
            ..Default::default()
        };
        let dest = crate::drive::AccountInfo {
            email: "b".into(),
            permission_id: None,
            limit: None,
            usage: 0,
            usage_in_drive: 0,
            usage_in_trash: 0,
        };
        let result = preview(std::slice::from_ref(&file), &[], &dest).unwrap();
        assert_eq!((result.eligible, result.bytes, result.fits), (1, 15, None));
        assert!(preview(&[file.clone(), file], &[], &dest).is_err());
    }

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
            modified: None,
            permission_ids: None,
            ..Default::default()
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
