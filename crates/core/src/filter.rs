//! Which files of a Drive selection go: by date, type and size (F-208). Part of the spec's scope,
//! so the window, the chat and the command line leave out the same files.

use crate::drive::{Item, SHORTCUT};
use crate::plan::{Action, Plan};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const REASON: &str = "left out by your filters";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Documents,
    Photos,
    Video,
    Audio,
    Archives,
    Other,
}

impl Kind {
    pub fn of(mime: &str) -> Kind {
        let has = |list: &[&str]| list.iter().any(|x| mime.contains(x));
        match mime.split('/').next().unwrap_or_default() {
            "image" => Kind::Photos,
            "video" => Kind::Video,
            "audio" => Kind::Audio,
            "text" => Kind::Documents,
            _ if has(&["google-apps.document", "google-apps.spreadsheet", "google-apps.presentation", "google-apps.form", "google-apps.drawing", "/pdf", "msword",
                "ms-excel", "ms-powerpoint", "officedocument", "opendocument", "/rtf", "/epub", "/json"]) => Kind::Documents,
            _ if has(&["zip", "/x-tar", "/x-7z", "/vnd.rar", "/x-rar", "/x-bzip", "/x-xz", "/zstd"]) => Kind::Archives,
            _ => Kind::Other,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    /// Only files changed on or after this day (YYYY-MM-DD, UTC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Only files changed before this day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Only these types. Empty = every type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<Kind>,
    /// Leave out files over this many bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bytes: Option<u64>,
}

fn day_ok(s: &str) -> bool {
    // A real day only: a date that comes back different ("2026-02-31") is refused.
    crate::audit::parse_rfc3339(&format!("{s}T00:00:00Z")).is_some_and(|t| crate::audit::rfc3339(t).starts_with(s)) && s.len() == 10
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        *self == Filter::default()
    }

    pub fn check(&self) -> Result<()> {
        for day in self.after.iter().chain(&self.before) {
            ensure!(day_ok(day), "Filter dates look like 2026-01-31.");
        }
        if let (Some(a), Some(b)) = (&self.after, &self.before) {
            ensure!(a < b, "The filter's first day must come before its last.");
        }
        ensure!(self.types.iter().collect::<HashSet<_>>().len() == self.types.len(), "A filter names each type once.");
        ensure!(self.max_bytes != Some(0), "The largest size must be over 0.");
        Ok(())
    }

    /// Does this file go? A file Google gave no date for is never dropped by a date.
    pub fn matches(&self, item: &Item) -> bool {
        let day = item.modified.as_deref().and_then(|m| m.get(..10));
        !self.after.as_deref().zip(day).is_some_and(|(a, d)| d < a)
            && !self.before.as_deref().zip(day).is_some_and(|(b, d)| d >= b)
            && (self.types.is_empty() || self.types.contains(&Kind::of(&item.mime)))
            && self.max_bytes.is_none_or(|m| item.bytes <= m)
    }

    /// Leave out what does not match, and the folders that would be empty then. Shortcuts follow
    /// the file they point to.
    pub fn apply(&self, plan: &mut Plan) {
        if self.is_empty() {
            return;
        }
        for p in plan.items.iter_mut().filter(|p| matches!(p.action, Action::Copy | Action::Transfer) && p.item.mime != SHORTCUT) {
            if !self.matches(&p.item) {
                p.action = Action::Skip(REASON.into());
            }
        }
        plan.settle_shortcuts();
        // A folder comes before what is inside it, so walking back settles the inner ones first.
        let mut used: HashSet<String> = HashSet::new();
        for p in plan.items.iter_mut().rev() {
            if p.action == Action::Folder && !used.contains(&p.item.id) {
                p.action = Action::Skip(REASON.into());
            }
            if !matches!(p.action, Action::Skip(_)) {
                used.extend(p.item.parents.iter().cloned());
            }
        }
    }

    pub fn describe(&self) -> String {
        let kinds: Vec<String> = self.types.iter().filter_map(|k| serde_json::to_value(k).ok()?.as_str().map(str::to_string)).collect();
        [
            self.after.as_ref().map(|d| format!("changed from {d}")),
            self.before.as_ref().map(|d| format!("changed before {d}")),
            (!kinds.is_empty()).then(|| format!("only {}", kinds.join(", "))),
            self.max_bytes.map(|b| format!("up to {}", crate::human_bytes(b))),
        ].into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Mode;

    fn file(id: &str, parent: &str, mime: &str, bytes: u64, day: Option<&str>) -> Item {
        Item { id: id.into(), name: id.into(), mime: mime.into(), parents: vec![parent.into()], bytes, owned_by_me: true, can_copy: true,
            modified: day.map(|d| format!("{d}T10:00:00.000Z")), ..Default::default() }
    }

    #[test]
    fn leaves_out_by_date_type_and_size_and_drops_empty_folders() {
        let folder = crate::drive::FOLDER;
        let items = vec![
            file("top", "root", folder, 0, None), file("old", "top", folder, 0, None),
            file("a.jpg", "top", "image/jpeg", 10, Some("2026-01-02")), file("b.jpg", "old", "image/jpeg", 10, Some("2019-12-31")),
            file("c.mp4", "top", "video/mp4", 10, Some("2026-01-02")), file("d.jpg", "top", "image/jpeg", 999, Some("2026-01-02")), file("e.jpg", "top", "image/jpeg", 10, None),
        ];
        let f: Filter = serde_json::from_value(serde_json::json!({"after": "2020-01-01", "types": ["photos"], "max_bytes": 100})).unwrap();
        f.check().unwrap();
        let mut p = Plan::build(&items, &[], Mode::Copy);
        f.apply(&mut p);
        let kept: Vec<&str> = p.items.iter().filter(|x| !matches!(x.action, Action::Skip(_))).map(|x| x.item.id.as_str()).collect();
        assert_eq!(kept, ["top", "a.jpg", "e.jpg"]);
    }

    #[test]
    fn refuses_days_that_do_not_exist() {
        let f = |a: &str, b: Option<&str>| Filter { after: Some(a.into()), before: b.map(Into::into), ..Default::default() }.check();
        assert!(f("2024-02-29", Some("2024-03-01")).is_ok());
        for bad in ["2026-02-31", "2026-2-3", "yesterday", "2026-01-01T"] {
            assert!(f(bad, None).is_err(), "{bad}");
        }
        assert!(f("2026-01-02", Some("2026-01-02")).is_err());
    }

    #[test]
    fn knows_the_common_types() {
        for (mime, kind) in [("application/vnd.google-apps.spreadsheet", Kind::Documents), ("application/pdf", Kind::Documents), ("image/heif", Kind::Photos),
            ("application/x-zip-compressed", Kind::Archives), ("application/vnd.openxmlformats-officedocument.wordprocessingml.document", Kind::Documents), ("application/octet-stream", Kind::Other)] {
            assert_eq!(Kind::of(mime), kind, "{mime}");
        }
    }
}
