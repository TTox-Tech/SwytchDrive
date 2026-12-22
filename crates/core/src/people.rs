//! Give people the same access to B's copies that they have to A's originals (F-212).
//!
//! A copy starts private. The person picks who gets access again; nobody else does, and nobody
//! is mailed unless they ask for it. Public links and whole domains are never made again.
//! Swytchcode enforces the same: B may share only this plan's copies, and only with addresses in
//! `lists/share_people.txt`, which is filled only while [`Job::give_access`] runs.

use crate::drive::{Access, Drive, Reach, Role};
use crate::job::{Job, Status};
use crate::plan::Action;
use crate::swy::{SwyError, JOB_FILES, SHARE_EMAILS, SHARE_PEOPLE};
use crate::Ctx;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Most people one plan can share its copies with.
pub const MAX_PEOPLE: usize = 200;
const FILE: &str = "people.sdv";
const NOT_YET: &str = "not shared yet";

/// Who can open A's items, from one listing of A. Item id to its people.
pub type Listing = HashMap<String, Vec<Access>>;

/// One person (or group) to give access to one copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub email: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    pub level: Level,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    /// Why Google or a policy refused it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    View,
    Comment,
    Edit,
}

impl Level {
    pub fn of(role: &str) -> Option<Level> {
        match role {
            "reader" => Some(Level::View),
            "commenter" => Some(Level::Comment),
            "writer" | "fileOrganizer" | "organizer" => Some(Level::Edit),
            _ => None, // the owner is A
        }
    }
    pub fn role(self) -> &'static str {
        match self {
            Level::View => "reader",
            Level::Comment => "commenter",
            Level::Edit => "writer",
        }
    }
}

/// One line of the "People who can open your files today" table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Person {
    pub reach: Reach,
    /// The address, the domain, or empty for a public link.
    pub who: String,
    pub files: usize,
    /// Lowest and highest access over all their files.
    pub from: Level,
    pub to: Level,
}

/// The listing for the scan in use. Listed again only when there is none newer than that scan:
/// every page is a billed call.
pub fn listing(ctx: &Ctx, mut progress: impl FnMut(usize)) -> Result<Listing> {
    let at = |name: &str| std::fs::metadata(ctx.data_dir.join(name)).and_then(|m| m.modified()).ok();
    let path = ctx.data_dir.join(FILE);
    if at(FILE).zip(at(crate::SCAN)).is_some_and(|(people, scan)| people >= scan) {
        if let Ok(l) = std::fs::read(&path).map_err(anyhow::Error::from).and_then(|b| Ok(serde_json::from_slice(&crate::vault::unlock_for("people", &b)?)?)) {
            return Ok(l);
        }
    }
    let l = ctx.drive().people(&mut progress)?;
    std::fs::write(&path, crate::vault::lock_for("people", &serde_json::to_vec(&l)?)?)?;
    Ok(l)
}

/// Who can open the files this plan copies, most files first. A and B are left out.
pub fn table(job: &Job, listing: &Listing) -> Vec<Person> {
    let (a, b) = (&job.source_email, &job.dest_email);
    let mut by: BTreeMap<(Reach, String), Person> = BTreeMap::new();
    for e in job.entries.iter().filter(|e| e.action == Action::Copy && e.item.owned_by_me) {
        for x in listing.get(&e.item.id).into_iter().flatten() {
            let Some(level) = Level::of(&x.role) else { continue };
            if x.who.eq_ignore_ascii_case(a) || x.who.eq_ignore_ascii_case(b) {
                continue;
            }
            let e = by.entry((x.reach, x.who.clone())).or_insert_with(|| Person { reach: x.reach, who: x.who.clone(), files: 0, from: level, to: level });
            e.files += 1;
            e.from = e.from.min(level);
            e.to = e.to.max(level);
        }
    }
    let mut v: Vec<Person> = by.into_values().collect();
    v.sort_by(|x, y| y.files.cmp(&x.files).then_with(|| x.who.cmp(&y.who)));
    v
}

impl Job {
    /// Write down who gets which copy. A folder is shared as a whole only when every item of the
    /// plan inside it was open to that person at least as much; what is inside then needs no call
    /// of its own.
    pub fn plan_access(&mut self, listing: &Listing, people: &[String], email: bool) {
        let picked: HashSet<String> = people.iter().map(|p| p.to_ascii_lowercase()).collect();
        let (a, b) = (self.source_email.to_ascii_lowercase(), self.dest_email.to_ascii_lowercase());
        let idx: HashMap<&str, usize> = self.entries.iter().enumerate().map(|(i, e)| (e.item.id.as_str(), i)).collect();
        let parents: Vec<Vec<usize>> = self.entries.iter().map(|e| e.item.parents.iter().filter_map(|p| idx.get(p.as_str()).copied()).collect()).collect();
        // What each item is open to today, of the people picked.
        let today: Vec<HashMap<String, (Level, bool)>> = self.entries.iter().map(|e| {
            let mut m: HashMap<String, (Level, bool)> = HashMap::new();
            if e.item.owned_by_me {
                for x in listing.get(&e.item.id).into_iter().flatten().filter(|x| matches!(x.reach, Reach::Person | Reach::Group)) {
                    let who = x.who.to_ascii_lowercase();
                    if let Some(level) = Level::of(&x.role).filter(|_| picked.contains(&who) && who != a && who != b) {
                        let had = m.entry(who).or_insert((level, x.reach == Reach::Group));
                        had.0 = had.0.max(level);
                    }
                }
            }
            m
        }).collect();
        // The access a folder can pass on: no more than its least open item. Children come after
        // their folder in plan order, so walking backwards settles them first.
        let mut pass = today.clone();
        for i in (0..self.entries.len()).rev() {
            if matches!(&self.entries[i].action, Action::Skip(r) if r != crate::draft::UNCHANGED) {
                continue; // B never gets it
            }
            let mine = pass[i].clone();
            for &f in &parents[i] {
                pass[f].retain(|who, (level, _)| mine.get(who).map(|m| *level = (*level).min(m.0)).is_some());
            }
        }
        // Forward: what each item already gets from the folder it sits in.
        let mut given: Vec<HashMap<String, Level>> = vec![HashMap::new(); self.entries.len()];
        for i in 0..self.entries.len() {
            let e = &self.entries[i];
            let mut have: HashMap<String, Level> = HashMap::new();
            // B has one folder per item: the first parent in the plan.
            if let Some(&f) = parents[i].first() {
                have.extend(given[f].iter().map(|(w, l)| (w.clone(), *l)));
            }
            let want = if e.action == Action::Folder { &pass[i] } else { &today[i] };
            let mut grants = Vec::new();
            if matches!(e.action, Action::Copy | Action::Folder) {
                for (who, &(level, group)) in want {
                    if have.get(who).is_none_or(|h| *h < level) {
                        have.insert(who.clone(), level);
                        grants.push(Grant { email: who.clone(), group, level, done: false, note: None });
                    }
                }
            }
            grants.sort_by(|x, y| x.email.cmp(&y.email));
            given[i] = have;
            self.entries[i].access = grants;
        }
        self.share_email = email;
    }

    /// Copies people still have to get access to: planned, not given, and B has the copy.
    pub fn access_left(&self) -> usize {
        self.entries.iter().filter(|e| ready(e)).flat_map(|e| &e.access).filter(|g| !g.done).count()
    }

    /// Give the planned access, now. Only B's copies and the people picked are open meanwhile.
    pub(crate) fn give_access(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool) -> Result<()> {
        let todo: Vec<(usize, usize)> = self.entries.iter().enumerate().filter(|(_, e)| ready(e))
            .flat_map(|(i, e)| e.access.iter().enumerate().filter(|(_, g)| !g.done).map(move |(k, _)| (i, k))).collect();
        if todo.is_empty() {
            return Ok(());
        }
        let people: HashSet<&str> = todo.iter().map(|&(i, k)| self.entries[i].access[k].email.as_str()).collect();
        // One address per line: anything else could open the list to more than was picked.
        ensure!(people.iter().all(|p| crate::spec::email_ok(p)), "An address in the plan is not valid. Plan again.");
        let people: Vec<&str> = people.into_iter().collect();
        let copies: Vec<&str> = todo.iter().filter_map(|&(i, _)| self.entries[i].dest_id.as_deref()).collect::<HashSet<_>>().into_iter().collect();
        d.swy.set_list(JOB_FILES, &copies)?;
        let opened = d.swy.set_list(SHARE_PEOPLE, &people).and_then(|()| d.swy.set_list(SHARE_EMAILS, if self.share_email { &people } else { &[] }));
        let given = opened.and_then(|()| self.give_each(&todo, d, dir, stop));
        let closed = [SHARE_PEOPLE, SHARE_EMAILS, JOB_FILES].map(|l| d.swy.set_list(l, &[]));
        given?;
        closed.into_iter().collect::<Result<Vec<()>>>()?;
        Ok(())
    }

    fn give_each(&mut self, todo: &[(usize, usize)], d: &Drive, dir: &Path, stop: &AtomicBool) -> Result<()> {
        let email = self.share_email;
        for &(i, k) in todo {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let e = &self.entries[i];
            let g = &e.access[k];
            let r = d.share_copy(e.dest_id.as_deref().unwrap_or_default(), &g.email, g.group, g.level.role(), email);
            // Google caps how many people an account shares with in a day. More calls only fail.
            let full = matches!(&r, Err(SwyError::Http(_, m)) if m.contains("sharingRateLimitExceeded"));
            let offline = matches!(&r, Err(SwyError::Other(_)));
            let g = &mut self.entries[i].access[k];
            g.done = r.is_ok();
            g.note = r.err().map(|e| e.to_string());
            self.journal(dir, i)?;
            if full || offline {
                break;
            }
        }
        Ok(())
    }

    /// Give what is left of the planned access, after the move. Returns how many are still left.
    pub fn share_again(&mut self, d: &Drive, dir: &Path, stop: &AtomicBool) -> Result<usize> {
        let _lease = crate::lease::Lease::take_for(dir, "sharing the copies")?;
        let saved = Self::load(dir)?.context("No saved plan.")?;
        ensure!(saved.id == self.id, "The saved plan changed. Check status and try again.");
        *self = saved;
        d.swy.validate_drive_policy(d.m)?;
        self.validate_accounts(d)?;
        self.give_access(d, dir, stop)?;
        crate::applog::info(format!("shared copies again; {} left", self.access_left()));
        Ok(self.access_left())
    }

    /// People who did not get their access, with the reason: "path, who, why".
    pub fn access_refused(&self) -> Vec<(String, String, String)> {
        self.entries.iter().filter(|e| ready(e))
            .flat_map(|e| e.access.iter().filter(|g| !g.done).map(|g| (e.path.clone(), g.email.clone(), g.note.clone().unwrap_or_else(|| NOT_YET.into()))))
            .collect()
    }
}

fn ready(e: &crate::job::Entry) -> bool {
    e.dest_id.is_some() && matches!(e.status, Status::Placed | Status::Verified)
}

/// A's own role is only read here; the listing itself is one read-only call per page.
impl Drive<'_> {
    pub fn people(&self, progress: impl FnMut(usize)) -> Result<Listing> {
        self.list_access(Role::Source, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::Item;
    use crate::plan::Plan;

    fn item(id: &str, parent: &str, folder: bool) -> Item {
        Item { id: id.into(), name: id.into(), mime: if folder { crate::drive::FOLDER.into() } else { "image/jpeg".into() }, parents: if parent.is_empty() { vec![] } else { vec![parent.into()] }, bytes: 1, md5: Some("m".into()), owned_by_me: true, can_copy: true, ..Default::default() }
    }
    fn who(who: &str, role: &str) -> Access {
        Access { reach: Reach::Person, who: who.into(), role: role.into() }
    }
    fn grants(job: &Job, id: &str) -> Vec<(String, Level)> {
        job.entries.iter().find(|e| e.item.id == id).unwrap().access.iter().map(|g| (g.email.clone(), g.level)).collect()
    }

    #[test]
    fn a_folder_is_shared_only_when_everything_in_it_was() {
        let items = vec![item("F", "", true), item("a", "F", false), item("b", "F", false), item("G", "", true), item("c", "G", false), item("secret", "G", false)];
        let l: Listing = [
            ("F", vec![who("x@e.org", "writer")]), ("a", vec![who("x@e.org", "writer")]), ("b", vec![who("x@e.org", "writer"), who("y@e.org", "reader")]),
            // G is open to x, but one file in it is not: G is not shared, c is.
            ("G", vec![who("x@e.org", "reader")]), ("c", vec![who("x@e.org", "reader")]), ("secret", vec![]),
        ].map(|(k, v)| (k.to_string(), v)).into();
        let mut job = Job::new(&Plan::build(&items, &[], crate::plan::Mode::Copy), "a@x.io", "b@x.io");
        job.plan_access(&l, &["X@e.org".into(), "y@e.org".into()], false);
        assert_eq!(grants(&job, "F"), [("x@e.org".to_string(), Level::Edit)]);
        assert!(grants(&job, "a").is_empty(), "the folder passes it on");
        assert_eq!(grants(&job, "b"), [("y@e.org".to_string(), Level::View)]);
        assert!(grants(&job, "G").is_empty() && grants(&job, "secret").is_empty());
        assert_eq!(grants(&job, "c"), [("x@e.org".to_string(), Level::View)]);
        // A file with more access than its folder passes on keeps the difference.
        let mut l = l;
        l.insert("a".into(), vec![who("x@e.org", "reader")]);
        job.plan_access(&l, &["x@e.org".into()], false);
        assert_eq!((grants(&job, "F"), grants(&job, "b")), (vec![("x@e.org".to_string(), Level::View)], vec![("x@e.org".to_string(), Level::Edit)]));
    }

    #[test]
    fn nobody_unpicked_public_or_from_the_move_gets_access() {
        let items = vec![item("a", "", false)];
        let l: Listing = [("a".to_string(), vec![who("x@e.org", "reader"), who("b@x.io", "writer"), who("a@x.io", "owner"),
            Access { reach: Reach::Link, who: String::new(), role: "reader".into() }, Access { reach: Reach::Domain, who: "e.org".into(), role: "reader".into() },
            Access { reach: Reach::Group, who: "team@e.org".into(), role: "commenter".into() }])].into();
        let plan = Plan::build(&items, &[], crate::plan::Mode::Copy);
        let mut job = Job::new(&plan, "a@x.io", "b@x.io");
        job.plan_access(&l, &["b@x.io".into(), "e.org".into(), "team@e.org".into()], false);
        assert_eq!(grants(&job, "a"), [("team@e.org".to_string(), Level::Comment)]);
        assert!(job.entries[0].access[0].group);
        assert_eq!(job.access_left(), 0, "B has no copy yet");
        let t = table(&job, &l);
        assert_eq!(t.iter().map(|p| p.who.as_str()).collect::<Vec<_>>(), ["", "e.org", "team@e.org", "x@e.org"]);
    }
}
