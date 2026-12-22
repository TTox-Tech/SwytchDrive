//! Turn a scan + a selection into a plan, and check it fits in B.

use crate::drive::{AccountInfo, Item};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Google lets one account upload or copy 750 GB a day, My Drive and shared drives together,
/// and copy no single file over that. Ownership transfers don't count: nothing is uploaded.
pub const DAILY_COPY_LIMIT: u64 = 750_000_000_000;
pub const DAY_SECS: u64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Hand ownership to B: keeps history, comments, sharing. Default.
    Transfer,
    /// B makes its own copy; A keeps the original.
    Copy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "reason")]
pub enum Action {
    Folder,
    Transfer,
    Copy,
    /// A shortcut whose target is in the plan too: made again in B, pointing at B's item (F-201).
    Shortcut,
    Skip(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanItem {
    pub item: Item,
    pub action: Action,
    /// Path inside the selection, for display ("Photos/2024/a.jpg").
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub mode: Mode,
    pub items: Vec<PlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fit {
    pub needed: u64,
    /// Bytes copied (not transferred) and the days they need at Google's daily copy limit.
    pub copy: u64,
    pub copy_days: u64,
    pub free: Option<u64>,
    pub margin: u64,
    pub fits: bool,
}

/// Counts of what stays behind when files are copied.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LeftBehind {
    /// Copied files: their comments and older versions stay with the originals.
    pub copies: usize,
    /// Of those, files other people can open today: B's copies start private.
    pub shared: usize,
    /// Shortcuts that point outside the plan.
    pub shortcuts: usize,
    /// Copied Google Docs, Sheets and Slides: Drive keeps no checksum to compare them by.
    pub google: usize,
}

impl Plan {
    /// `roots` = ids the user ticked; empty = everything A owns.
    pub fn build(items: &[Item], roots: &[String], mode: Mode) -> Plan {
        Self::build_with(items, roots, mode, &HashMap::new())
    }

    /// Like `build`, with a method per folder: an id in `per_item` sets the method for that
    /// item and everything inside it (the nearest folder wins).
    pub fn build_with(items: &[Item], roots: &[String], mode: Mode, per_item: &HashMap<String, Mode>) -> Plan {
        let by_id: HashMap<&str, &Item> = items.iter().map(|i| (i.id.as_str(), i)).collect();
        let mut kids: HashMap<&str, Vec<&Item>> = HashMap::new();
        for i in items {
            for p in &i.parents {
                kids.entry(p.as_str()).or_default().push(i);
            }
        }
        // Top level = items whose parent isn't in the scan (My Drive root).
        let start: Vec<&Item> = if roots.is_empty() {
            items.iter().filter(|i| !i.parents.iter().any(|p| by_id.contains_key(p.as_str()))).collect()
        } else {
            roots.iter().filter_map(|r| by_id.get(r.as_str()).copied()).collect()
        };

        let mut out = Vec::new();
        let mut seen = HashSet::new();
        // Depth-first so a folder always comes before what's inside it.
        let mut stack: Vec<(&Item, String, Mode)> = start.into_iter().rev().map(|i| (i, i.name.clone(), mode)).collect();
        while let Some((item, path, inherited)) = stack.pop() {
            if !seen.insert(item.id.as_str()) {
                continue; // an item with two parents is moved once
            }
            let here = per_item.get(&item.id).copied().unwrap_or(inherited);
            let action = decide(item, here);
            if item.is_folder() {
                if let Some(children) = kids.get(item.id.as_str()) {
                    for c in children.iter().rev() {
                        stack.push((c, format!("{path}/{}", c.name), here));
                    }
                }
            }
            out.push(PlanItem { item: item.clone(), action, path });
        }
        let mut plan = Plan { mode, items: out };
        plan.settle_shortcuts();
        plan
    }

    /// Keep only shortcuts whose target B gets as well. Run again after anything that leaves
    /// items out of the plan.
    pub fn settle_shortcuts(&mut self) {
        let have: HashSet<String> = self.items.iter()
            .filter(|p| !matches!(&p.action, Action::Skip(r) if r != crate::draft::UNCHANGED) && p.action != Action::Shortcut)
            .map(|p| p.item.id.clone())
            .collect();
        for p in self.items.iter_mut().filter(|p| p.action == Action::Shortcut) {
            if !p.item.target.as_ref().is_some_and(|t| have.contains(t)) {
                p.action = Action::Skip(LOOSE_SHORTCUT.into());
            }
        }
    }

    /// Files in this plan that someone else owns: B gets a copy, A never owned them (F-202).
    /// A shared drive's files have no owner, so they are not someone else's.
    pub fn others(&self) -> usize {
        self.items.iter().filter(|p| p.action == Action::Copy && someone_elses(&p.item)).count()
    }

    /// Leave out the files other people own.
    pub fn leave_out_others(&mut self) {
        for p in self.items.iter_mut().filter(|p| p.action == Action::Copy && someone_elses(&p.item)) {
            p.action = Action::Skip(OTHERS.into());
        }
        self.settle_shortcuts();
    }

    /// What Google does not let a copy bring along, to say before the move starts (F-201).
    /// An ownership transfer keeps all of it.
    pub fn left_behind(&self) -> LeftBehind {
        let copies = self.items.iter().filter(|p| p.action == Action::Copy);
        LeftBehind {
            copies: copies.clone().count(),
            google: copies.clone().filter(|p| p.item.mime.starts_with("application/vnd.google-apps.")).count(),
            shared: copies.clone().filter(|p| p.item.permission_ids.as_ref().is_some_and(|ids| ids.len() > 1)).count(),
            shortcuts: self.items.iter().filter(|p| matches!(&p.action, Action::Skip(r) if r == LOOSE_SHORTCUT)).count(),
        }
    }

    /// Bytes that will land on B's quota.
    fn checked_bytes(&self) -> Option<u64> {
        self.items.iter().filter(|p| matches!(p.action, Action::Transfer | Action::Copy))
            .try_fold(0u64, |total, p| total.checked_add(p.item.bytes))
    }

    pub fn bytes(&self) -> u64 {
        self.checked_bytes().unwrap_or(u64::MAX)
    }

    /// Bytes this plan copies (the part Google's daily copy limit counts).
    pub fn copy_bytes(&self) -> u64 {
        self.items.iter().filter(|p| p.action == Action::Copy).map(|p| p.item.bytes).fold(0, u64::saturating_add)
    }

    /// Days the copies need at Google's daily limit, at the least (1 for any copy, 0 for none).
    pub fn copy_days(&self) -> u64 {
        self.copy_bytes().div_ceil(DAILY_COPY_LIMIT)
    }

    pub fn count(&self, pred: impl Fn(&Action) -> bool) -> usize {
        self.items.iter().filter(|p| pred(&p.action)).count()
    }

    /// Fits if B keeps a 5% (min 1 GiB) safety margin after the move.
    pub fn fit(&self, dest: &AccountInfo) -> Fit {
        let total = self.checked_bytes();
        let needed = total.unwrap_or(u64::MAX);
        let margin = dest.limit.map(|l| (l / 20).max(1 << 30)).unwrap_or(0);
        let free = dest.free();
        let fits = total.and_then(|n| n.checked_add(margin))
            .is_some_and(|required| free.is_none_or(|f| f >= required));
        Fit { needed, free, margin, fits, copy: self.copy_bytes(), copy_days: self.copy_days() }
    }
}

pub const LOOSE_SHORTCUT: &str = "shortcut to something outside this plan";
pub const OTHERS: &str = "owned by someone else, left out";
const TOO_BIG: &str = "over Google's 750 GB limit for one copy; transfer ownership instead";

fn someone_elses(item: &Item) -> bool {
    !item.owned_by_me && item.drive.is_none()
}

fn decide(item: &Item, mode: Mode) -> Action {
    if item.is_folder() {
        return Action::Folder;
    }
    if item.mime == crate::drive::SHORTCUT {
        return Action::Shortcut; // settled once the whole plan is known
    }
    let too_big = item.bytes > DAILY_COPY_LIMIT;
    if !item.owned_by_me {
        return match () {
            _ if !item.can_copy && item.drive.is_some() => Action::Skip("copying is blocked for this file".into()),
            _ if !item.can_copy => Action::Skip("owned by someone else and copying is blocked".into()),
            _ if too_big => Action::Skip(TOO_BIG.into()),
            _ => Action::Copy,
        };
    }
    match mode {
        Mode::Transfer => Action::Transfer,
        Mode::Copy if !item.can_copy => Action::Skip("copying is blocked for this file".into()),
        Mode::Copy if too_big => Action::Skip(TOO_BIG.into()),
        Mode::Copy => Action::Copy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn it(id: &str, parent: &str, folder: bool, bytes: u64, owned: bool) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            mime: if folder { crate::drive::FOLDER.into() } else { "image/jpeg".into() },
            parents: vec![parent.into()],
            bytes,
            md5: None,
            owned_by_me: owned,
            can_copy: true,
            modified: None,
            permission_ids: None,
            ..Default::default()
        }
    }

    #[test]
    fn shortcuts_follow_their_target_and_other_peoples_files_can_stay() {
        let link = |id: &str, to: &str| Item { mime: crate::drive::SHORTCUT.into(), target: Some(to.into()), ..it(id, "r", false, 0, true) };
        let mut shared = it("mine", "r", false, 5, true);
        shared.permission_ids = Some(vec!["me".into(), "friend".into()]);
        let items = [it("r", "", true, 0, true), shared, it("theirs", "r", false, 7, false), link("l1", "mine"), link("l2", "theirs"), link("l3", "outside"), link("l4", "l1")];
        let mut p = Plan::build(&items, &[], Mode::Copy);
        let act = |p: &Plan, id: &str| p.items.iter().find(|i| i.item.id == id).unwrap().action.clone();
        assert_eq!((act(&p, "l1"), act(&p, "l2")), (Action::Shortcut, Action::Shortcut));
        assert_eq!((act(&p, "l3"), act(&p, "l4")), (Action::Skip(LOOSE_SHORTCUT.into()), Action::Skip(LOOSE_SHORTCUT.into())));
        assert_eq!((p.others(), p.bytes()), (1, 12));
        assert_eq!(p.left_behind(), LeftBehind { copies: 2, shared: 1, shortcuts: 2, google: 0 });
        p.leave_out_others();
        assert_eq!((p.others(), p.bytes(), act(&p, "theirs")), (0, 5, Action::Skip(OTHERS.into())));
        assert_eq!(act(&p, "l2"), Action::Skip(LOOSE_SHORTCUT.into()), "its file stays, so it stays too");
    }

    #[test]
    fn a_shared_drives_files_are_always_copied_and_are_nobody_elses() {
        let at = |id: &str, parent: &str, folder: bool| Item { drive: Some("D".into()), ..it(id, parent, folder, 5, false) };
        let mut blocked = at("no", "D", false);
        blocked.can_copy = false;
        let items = [Item { parents: vec![], ..at("D", "", true) }, at("f", "D", true), at("x", "f", false), blocked, it("theirs", "root", false, 7, false)];
        let mut p = Plan::build(&items, &[], Mode::Transfer);
        let act = |p: &Plan, id: &str| p.items.iter().find(|i| i.item.id == id).unwrap().action.clone();
        assert_eq!((act(&p, "x"), act(&p, "D"), p.others()), (Action::Copy, Action::Folder, 1));
        assert_eq!(act(&p, "no"), Action::Skip("copying is blocked for this file".into()));
        assert_eq!(p.items.iter().find(|i| i.item.id == "x").unwrap().path, "D/f/x");
        p.leave_out_others();
        assert_eq!((act(&p, "x"), p.others()), (Action::Copy, 0));
    }

    /// Performance budget (gap OP-2): a 200,000-item Drive must plan in seconds, even in a debug
    /// build on one CPU (CI runs this suite pinned to one core).
    #[test]
    fn a_200k_item_drive_plans_within_budget() {
        let mut items = vec![it("r", "outside", true, 0, true)];
        for f in 0..2_000 {
            items.push(it(&format!("d{f}"), "r", true, 0, true));
            for n in 0..100 {
                items.push(it(&format!("f{f}-{n}"), &format!("d{f}"), false, 1_000, true));
            }
        }
        let t = std::time::Instant::now();
        let plan = Plan::build(&items, &["r".into()], Mode::Copy);
        let took = t.elapsed();
        assert_eq!(plan.count(|a| *a == Action::Copy), 200_000);
        assert!(took < std::time::Duration::from_secs(20), "planning 200k items took {took:?}");
    }

    #[test]
    fn seeded_copy_plans_keep_scope_permissions_and_byte_totals() {
        let mut seed = 1316u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 16
        };
        for case in 0..512 {
            let mut items = vec![it("r", "outside", true, 0, true), it("nested", "r", true, 0, true)];
            let mut expected = HashSet::new();
            let mut bytes = 0u128;
            for n in 0..24 {
                let parent = ["outside", "nested", "r"][next() as usize % 3];
                let size = if next() % 12 == 0 { u64::MAX } else { next() as u64 };
                let mut file = it(&n.to_string(), parent, false, size, next() % 2 == 0);
                file.can_copy = next() % 2 == 0;
                if parent != "outside" && file.can_copy && size <= DAILY_COPY_LIMIT {
                    expected.insert(file.id.clone());
                    bytes += size as u128;
                }
                items.push(file);
            }
            let plan = Plan::build(&items, &["r".into(), "nested".into(), "r".into()], Mode::Copy);
            for entry in &plan.items {
                assert_ne!(entry.action, Action::Transfer);
                if entry.action == Action::Copy {
                    assert!(expected.remove(&entry.item.id), "duplicate or unauthorized copy in case {case}");
                }
            }
            assert!(expected.is_empty());
            assert_eq!(plan.bytes(), bytes.min(u64::MAX as u128) as u64, "case {case}");
        }
    }

    #[test]
    fn impossible_totals_never_fit_even_when_quota_is_unknown() {
        // Transfers: a copy this big is skipped (Google's 750 GB limit), an ownership change isn't.
        let items = [it("a", "root", false, u64::MAX, true), it("b", "root", false, 1, true)];
        let plan = Plan::build(&items, &[], Mode::Transfer);
        for limit in [None, Some(u64::MAX)] {
            let dest = AccountInfo { email: "b@x".into(), permission_id: None, limit, usage: 0, usage_in_drive: 0, usage_in_trash: 0 };
            assert!(!plan.fit(&dest).fits);
            if limit.is_some() {
                let one = Plan::build(&items[..1], &[], Mode::Transfer);
                assert!(!one.fit(&dest).fits, "the safety margin must also fit");
            }
        }
    }

    #[test]
    fn folders_come_before_children_and_selection_is_respected() {
        let items = vec![it("f", "root", true, 0, true), it("a", "f", false, 10, true), it("b", "root", false, 5, true)];
        let all = Plan::build(&items, &[], Mode::Transfer);
        let order: Vec<_> = all.items.iter().map(|p| p.item.id.as_str()).collect();
        assert_eq!(order, ["f", "a", "b"]);
        assert_eq!(all.items[1].path, "f/a");
        assert_eq!(all.bytes(), 15);

        let some = Plan::build(&items, &["f".into()], Mode::Transfer);
        assert_eq!(some.items.len(), 2);
        assert_eq!(some.bytes(), 10);
    }

    #[test]
    fn not_owned_is_copied_and_fit_keeps_margin() {
        let items = vec![it("x", "root", false, 100, false)];
        let p = Plan::build(&items, &[], Mode::Transfer);
        assert_eq!(p.items[0].action, Action::Copy);
        let gib = 1u64 << 30;
        let dest = AccountInfo { email: "b@x".into(), permission_id: None, limit: Some(20 * gib), usage: 20 * gib - (gib + 50), usage_in_drive: 0, usage_in_trash: 0 };
        assert!(!p.fit(&dest).fits, "1 GiB margin must hold");
        let roomy = AccountInfo { usage: 0, ..dest };
        assert!(p.fit(&roomy).fits);
    }

    #[test]
    fn a_folder_can_use_its_own_method_and_its_children_follow() {
        let items = vec![
            it("f", "root", true, 0, true),
            it("g", "f", true, 0, true),
            it("a", "g", false, 10, true),
            it("b", "root", false, 5, true),
        ];
        let per: HashMap<String, Mode> = [("f".to_string(), Mode::Copy)].into();
        let p = Plan::build_with(&items, &[], Mode::Transfer, &per);
        let act: HashMap<_, _> = p.items.iter().map(|i| (i.item.id.as_str(), i.action.clone())).collect();
        assert_eq!(act["a"], Action::Copy, "inherits Copy from f through g");
        assert_eq!(act["b"], Action::Transfer, "outside f keeps the plan's method");
    }

    #[test]
    fn copies_count_against_googles_daily_limit_and_a_too_big_file_is_skipped() {
        let gb = 1_000_000_000;
        let items = vec![it("a", "root", false, 700 * gb, true), it("b", "root", false, 100 * gb, false), it("huge", "root", false, 800 * gb, true)];
        let copy = Plan::build(&items, &[], Mode::Copy);
        let act: HashMap<_, _> = copy.items.iter().map(|i| (i.item.id.as_str(), i.action.clone())).collect();
        assert!(matches!(&act["huge"], Action::Skip(r) if r.contains("750 GB")));
        assert_eq!((copy.copy_bytes(), copy.copy_days()), (800 * gb, 2));
        // Transfers upload nothing, so only the file owned by someone else (a copy) counts.
        let transfer = Plan::build(&items, &[], Mode::Transfer);
        assert_eq!((transfer.copy_bytes(), transfer.copy_days()), (100 * gb, 1));
        assert_eq!(Plan::build(&items[..1], &[], Mode::Transfer).copy_days(), 0);
    }
}
