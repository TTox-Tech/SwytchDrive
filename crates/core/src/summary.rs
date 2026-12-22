//! Per-top-folder counts for the plan, move and verify views (desktop and CLI share these).

use crate::drive::Item;
use crate::job::{Job, Status};
use crate::plan::{Action, Plan};
use serde::Serialize;

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct Group {
    /// First path segment: the folder or file the user ticked.
    pub name: String,
    /// Id of the ticked item this group starts at (to set a method per folder).
    pub id: String,
    /// Files only. Folders are rebuilt, not counted as moved items.
    pub items: usize,
    pub bytes: u64,
    pub transfer: usize,
    pub copy: usize,
    pub skipped: usize,
    pub verified: usize,
    pub failed: usize,
    pub waiting: usize,
    /// Copies in B that verify refused.
    pub mismatch: usize,
    /// Copies with no source checksum: verify can only confirm B owns them.
    pub unhashed: usize,
}

impl Group {
    /// How this group moves, in the words the UI and CLI print.
    pub fn method(&self) -> &'static str {
        match (self.transfer > 0, self.copy > 0) {
            (true, true) => "Transfer and copy",
            (true, false) => "Transfer ownership",
            (false, true) => "Copy",
            (false, false) if self.items > self.skipped => "Shortcut",
            (false, false) => "Not moved",
        }
    }
}

fn add(groups: &mut Vec<Group>, path: &str, item: &Item, action: &Action, status: Option<Status>) {
    // Plan and journal preserve depth-first order. A root's path is its
    // complete name, even if it contains a slash or duplicates another root.
    if path == item.name || groups.is_empty() {
        groups.push(Group { name: item.name.clone(), id: item.id.clone(), ..Group::default() });
    }
    let g = groups.last_mut().unwrap();
    match action {
        Action::Transfer => g.transfer += 1,
        Action::Copy => {
            g.copy += 1;
            if item.md5.is_none() {
                g.unhashed += 1;
            }
        }
        Action::Shortcut => {}
        Action::Skip(_) => {
            g.items += 1;
            g.skipped += 1;
            return;
        }
        Action::Folder => return,
    }
    g.items += 1;
    g.bytes = g.bytes.saturating_add(item.bytes);
    match status {
        Some(Status::Verified) => g.verified += 1,
        Some(Status::Failed) => g.failed += 1,
        Some(Status::Waiting) => g.waiting += 1,
        Some(Status::Mismatch) => g.mismatch += 1,
        _ => {}
    }
}

pub fn of_plan(p: &Plan) -> Vec<Group> {
    let mut out = Vec::new();
    for i in &p.items {
        add(&mut out, &i.path, &i.item, &i.action, None);
    }
    out
}

pub fn of_job(j: &Job) -> Vec<Group> {
    let mut out = Vec::new();
    for e in &j.entries {
        add(&mut out, &e.path, &e.item, &e.action, Some(e.status));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanItem;

    fn item(id: &str, bytes: u64, md5: Option<&str>) -> Item {
        Item { id: id.into(), name: id.into(), mime: "x".into(), parents: vec![], bytes, md5: md5.map(Into::into), owned_by_me: true, can_copy: true, modified: None, permission_ids: None, ..Default::default() }
    }

    #[test]
    fn duplicate_root_labels_keep_separate_actions() {
        let files: Vec<_> = (0..10000).map(|n| Item { name: "same/name".into(), ..item(&n.to_string(), 1, None) }).collect();
        let plan = Plan::build(&files, &[], crate::plan::Mode::Copy);
        let groups = of_plan(&plan);
        assert_eq!(groups.len(), files.len());
        assert_eq!(groups[9999].id, "9999");
        assert_eq!(groups, of_job(&Job::new(&plan, "a", "b")));
    }

    #[test]
    fn groups_by_top_folder_and_counts_files_only() {
        let folder = Item { mime: crate::drive::FOLDER.into(), ..item("Photos", 0, None) };
        let p = Plan {
            mode: crate::plan::Mode::Copy,
            items: vec![
                PlanItem { item: folder, action: Action::Folder, path: "Photos".into() },
                PlanItem { item: item("a", 10, Some("h")), action: Action::Copy, path: "Photos/a".into() },
                PlanItem { item: item("b", 5, None), action: Action::Copy, path: "Photos/b".into() },
                PlanItem { item: item("Shared", 0, None), action: Action::Folder, path: "Shared".into() },
                PlanItem { item: item("c", 7, None), action: Action::Skip("not yours".into()), path: "Shared/c".into() },
            ],
        };
        let g = of_plan(&p);
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].name.as_str(), g[0].items, g[0].bytes, g[0].copy, g[0].unhashed), ("Photos", 2, 15, 2, 1));
        assert_eq!(g[0].method(), "Copy");
        // Skipped items are counted but their bytes never reach B.
        assert_eq!((g[1].items, g[1].skipped, g[1].bytes), (1, 1, 0));
        assert_eq!(g[1].method(), "Not moved");

        let mut large = p;
        large.items[1].item.bytes = u64::MAX;
        assert_eq!(of_plan(&large)[0].bytes, u64::MAX);
    }
}
