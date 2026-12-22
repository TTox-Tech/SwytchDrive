//! Turning a Drive plan into the saved job, in one place for the CLI, the agent's tools and
//! specs (it was written out twice before): local rules, both accounts, space, the writer
//! lease, a half-done move, the rule revision, then save.

use crate::drive::{AccountInfo, Item, Role, Storage};
use crate::job::Job;
use crate::plan::{Action, Fit, Plan};
use crate::spec::{Conflicts, Method, MigrationSpec, Place, Schedule};
use crate::Ctx;
use anyhow::{bail, ensure, Context, Result};
use std::collections::{HashMap, HashSet};

/// A plan after local rules, with both accounts and the space check. Nothing saved yet.
pub struct Prepared {
    pub plan: Plan,
    pub source: AccountInfo,
    pub dest: AccountInfo,
    /// How full A and B are.
    pub storage: (Storage, Storage),
    pub fit: Fit,
    /// The spec's conflict rule "skip" (see `Job::skip_existing`).
    pub skip_existing: bool,
    /// The finished run a delta plan follows: its folders in B are reused.
    pub base: Option<Job>,
    /// Who gets access to the copies again, and who can open the originals now (F-212).
    pub share: Option<(crate::spec::Share, crate::people::Listing)>,
    revision: String,
}

pub fn prepare(ctx: &Ctx, mut plan: Plan, items: &[Item]) -> Result<Prepared> {
    let library = crate::studio::Library::load(&ctx.data_dir)?;
    crate::studio::restrict(&mut plan, items, &library.active, &Default::default())?;
    ensure!(
        plan.items.iter().any(|x| matches!(x.action, Action::Copy | Action::Transfer)),
        "No eligible files in this scope{}.",
        if library.active.is_empty() { "" } else { " after local rules" }
    );
    let d = ctx.drive();
    let (a, b) = (d.about(Role::Source)?, d.about(Role::Dest)?);
    let (source, dest, storage) = (a.account(), b.account(), (a.storage(), b.storage()));
    ensure!(!dest.email.trim().is_empty() && !source.email.eq_ignore_ascii_case(&dest.email), "Source and destination are the same account.");
    let fit = plan.fit(&storage.1);
    Ok(Prepared { plan, source, dest, storage, fit, skip_existing: false, base: None, share: None, revision: library.revision })
}

impl Prepared {
    /// Save as the job. `spec` is the fingerprint of the spec it came from, which Approve binds.
    pub fn save(&self, ctx: &Ctx, spec: Option<String>) -> Result<Job> {
        ensure!(self.fit.fits, "Not enough space in {}. Free up space or upgrade its Google storage plan, then plan again.", self.dest.email);
        let _lease = crate::lease::Lease::take(&ctx.data_dir)?;
        if let Some(old) = Job::load(&ctx.data_dir)? {
            ensure!(!old.needs_resume(), "A move is half done. Review and resume the existing job first.");
        }
        crate::studio::Library::load(&ctx.data_dir)?.check_revision(&self.revision)?;
        let mut job = Job::new(&self.plan, &self.source.email, &self.dest.email);
        job.rule_revision = self.revision.clone();
        job.spec = spec;
        job.account = crate::history::current(&ctx.data_dir);
        job.skip_existing = self.skip_existing;
        if let Some((share, listing)) = &self.share {
            job.plan_access(listing, &share.people, share.email);
        }
        if let Some(base) = &self.base {
            job.follow(base);
        }
        job.save(&ctx.data_dir)?;
        crate::mcp::MoveRequest::clear(&ctx.data_dir)?;
        Ok(job)
    }
}

/// Mark excluded ids and everything inside them as skipped. Skipped items are never touched.
pub fn exclude(plan: &mut Plan, items: &[Item], ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let mut kids: HashMap<&str, Vec<&str>> = HashMap::new();
    for i in items {
        for p in &i.parents {
            kids.entry(p.as_str()).or_default().push(i.id.as_str());
        }
    }
    let mut out: HashSet<&str> = HashSet::new();
    let mut stack: Vec<&str> = ids.iter().map(String::as_str).collect();
    while let Some(id) = stack.pop() {
        if out.insert(id) {
            stack.extend(kids.get(id).into_iter().flatten());
        }
    }
    for p in &mut plan.items {
        if out.contains(p.item.id.as_str()) {
            p.action = Action::Skip("excluded by the spec".into());
        }
    }
    plan.settle_shortcuts();
}

/// Leave out what the finished run `base` already did: a file copied with the same content
/// (md5, or modified time and size for Google files), or handed over by transfer. Returns how
/// many items are still to do and how many of those changed since. No Google call.
pub fn only_changes(plan: &mut Plan, base: &Job) -> (usize, usize) {
    // Done in the last run, or left out by it as unchanged (a delta after a delta).
    let done: HashMap<&str, &crate::job::Entry> = base.entries.iter()
        .filter(|e| matches!(e.status, crate::job::Status::Placed | crate::job::Status::Verified) || matches!(&e.action, Action::Skip(r) if r == UNCHANGED))
        .map(|e| (e.item.id.as_str(), e))
        .collect();
    let (mut todo, mut changed) = (0, 0);
    for p in &mut plan.items {
        if p.action == Action::Shortcut && done.contains_key(p.item.id.as_str()) {
            p.action = Action::Skip(UNCHANGED.into());
        }
        if !matches!(p.action, Action::Copy | Action::Transfer) {
            continue;
        }
        match done.get(p.item.id.as_str()) {
            // B owns the very file now: its changes are already B's.
            Some(e) if e.action == Action::Transfer => p.action = Action::Skip(UNCHANGED.into()),
            Some(e) if !differs(&e.item, &p.item) => p.action = Action::Skip(UNCHANGED.into()),
            Some(_) => {
                todo += 1;
                changed += 1;
            }
            None => todo += 1,
        }
    }
    (todo, changed)
}

pub const UNCHANGED: &str = "unchanged since the last run";

fn differs(old: &Item, new: &Item) -> bool {
    match (&old.md5, &new.md5) {
        (Some(a), Some(b)) => a != b,
        _ => old.bytes != new.bytes || (old.modified.is_some() && new.modified.is_some() && old.modified != new.modified),
    }
}

/// The two Drive accounts of a Drive to Drive spec; object storage plans elsewhere.
fn drive_parts(spec: &MigrationSpec) -> Result<(&str, &str)> {
    let (Place::GoogleDrive { account: a }, Place::GoogleDrive { account: b }) = (&spec.source, &spec.destination) else {
        bail!("This plans Google Drive to Google Drive. For object storage use `swytchdrive objects plan`.");
    };
    Ok((a, b))
}

/// Build and save the Drive job a spec describes, bound to the spec's fingerprint.
pub fn from_spec(ctx: &Ctx, spec: &MigrationSpec) -> Result<(Job, Prepared)> {
    let prepared = prepare_spec(ctx, spec)?;
    let job = prepared.save(ctx, Some(spec.fingerprint()))?;
    Ok((job, prepared))
}

/// The plan a spec describes, not saved yet: a screen can show one that does not fit.
pub fn prepare_spec(ctx: &Ctx, spec: &MigrationSpec) -> Result<Prepared> {
    prepare_run(ctx, spec, false)
}

/// The same. With `changes`, only what is new or changed since this spec's last run finished,
/// also for a spec that runs once: the person asked for it (F-211).
pub fn prepare_run(ctx: &Ctx, spec: &MigrationSpec, changes: bool) -> Result<Prepared> {
    spec.check()?;
    let (a, b) = drive_parts(spec)?;
    let items = ctx.load_scan().context("Scan the source first.")?;
    let known: HashSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
    for id in spec.scope.include.iter().chain(&spec.scope.exclude) {
        ensure!(known.contains(id.as_str()), "Scope id {id} is not in the saved scan. Scan again or fix the spec.");
    }
    let mode = match spec.method {
        Method::Copy => crate::plan::Mode::Copy,
        Method::Transfer => crate::plan::Mode::Transfer,
    };
    for id in spec.methods.keys() {
        ensure!(known.contains(id.as_str()), "Method folder {id} is not in the saved scan. Scan again or fix the spec.");
    }
    let per: HashMap<String, crate::plan::Mode> = spec.methods.iter().map(|(id, m)| (id.clone(), match m {
        Method::Copy => crate::plan::Mode::Copy,
        Method::Transfer => crate::plan::Mode::Transfer,
    })).collect();
    let mut plan = Plan::build_with(&items, &spec.scope.include, mode, &per);
    exclude(&mut plan, &items, &spec.scope.exclude);
    if spec.scope.owned_only {
        plan.leave_out_others();
    }
    spec.scope.filter.apply(&mut plan);
    if let Some(max) = spec.scope.max_items {
        let n = plan.count(|x| matches!(x, Action::Copy | Action::Transfer)) as u64;
        ensure!(n <= max, "The scope holds {n} items, over the spec's max_items {max}. Narrow the scope or raise the cap.");
    }
    // A delta spec whose last run finished: plan only what is new or changed since then.
    let base = match spec.schedule {
        Schedule::Once if !changes => None,
        _ => Job::load(&ctx.data_dir)?
            .filter(|j| j.spec.as_deref() == Some(spec.fingerprint().as_str()) && j.dest_root.is_some() && !j.needs_resume()),
    };
    ensure!(!changes || base.is_some(), "The last run of this move has not finished, or its options changed since. Build the plan again on Plan.");
    if let Some(base) = &base {
        let (n, _) = only_changes(&mut plan, base);
        ensure!(n > 0, "Nothing new or changed since the last run ({} items checked). Scan again later.", plan.items.len());
    }
    let mut prepared = prepare(ctx, plan, &items)?;
    prepared.skip_existing = spec.conflicts == Conflicts::Skip;
    prepared.base = base;
    if !spec.share.is_empty() {
        prepared.share = Some((spec.share.clone(), crate::people::listing(ctx, |_| {})?));
    }
    ensure!(prepared.source.email.eq_ignore_ascii_case(a), "The connected source is {}, the spec says {a}. Connect the right account.", prepared.source.email);
    ensure!(prepared.dest.email.eq_ignore_ascii_case(b), "The connected destination is {}, the spec says {b}. Connect the right account.", prepared.dest.email);
    Ok(prepared)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, parent: &str, folder: bool) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            mime: if folder { crate::drive::FOLDER.into() } else { "image/jpeg".into() },
            parents: vec![parent.into()],
            bytes: 1,
            md5: Some("m".into()),
            owned_by_me: true,
            can_copy: true,
            modified: None,
            permission_ids: None,
            ..Default::default()
        }
    }

    #[test]
    fn excluding_a_folder_skips_everything_inside_it() {
        let items = vec![item("F", "root", true), item("a", "F", false), item("G", "F", true), item("b", "G", false), item("c", "G", false)];
        let mut plan = Plan::build(&items, &["F".into()], crate::plan::Mode::Copy);
        exclude(&mut plan, &items, &["G".into()]);
        let skipped: Vec<&str> = plan.items.iter().filter(|p| matches!(p.action, Action::Skip(_))).map(|p| p.item.id.as_str()).collect();
        assert_eq!(skipped, ["G", "b", "c"]);
        assert_eq!(plan.count(|x| *x == Action::Copy), 1);
    }

    #[test]
    fn drive_specs_run_skip_and_delta_and_point_objects_elsewhere() {
        let base = r#"{"version":1,"name":"t","source":{"kind":"google_drive","account":"a@x.io"},"destination":{"kind":"google_drive","account":"b@x.io"}"#;
        let p = |extra: &str| MigrationSpec::parse(&format!("{base}{extra}}}")).unwrap();
        assert!(drive_parts(&p("")).is_ok());
        assert!(drive_parts(&p(r#","conflicts":"skip""#)).is_ok(), "skip leaves out what an earlier move copied");
        assert!(drive_parts(&p(r#","schedule":{"kind":"delta","every_hours":6}"#)).is_ok(), "later runs plan only what changed");
        let objects = MigrationSpec::parse(include_str!("../../../docs/schema/examples/s3-to-r2-delta.json")).unwrap();
        assert!(drive_parts(&objects).unwrap_err().to_string().contains("objects plan"));
    }

    #[test]
    fn a_delta_plans_only_new_and_changed_files_and_reuses_bs_folders() {
        use crate::job::Status;
        use crate::plan::Mode;
        let mut f = item("F", "root", true);
        f.name = "Photos".into();
        let file = |id: &str, md5: Option<&str>, modified: &str| Item { md5: md5.map(Into::into), modified: Some(modified.into()), ..item(id, "F", false) };
        let first = vec![f.clone(), file("same", Some("m1"), "t1"), file("edited", Some("m2"), "t1"), file("doc", None, "t1"), file("given", Some("m4"), "t1")];
        let mut base = Job::new(&Plan::build_with(&first, &[], Mode::Copy, &[("given".to_string(), Mode::Transfer)].into()), "a@x", "b@x");
        base.dest_root = Some("rootB".into());
        for e in &mut base.entries {
            e.status = Status::Verified;
            e.dest_id = Some(format!("b-{}", e.item.id));
        }
        // Later: one file edited (new md5), one Google file edited (new time), one new file,
        // and the transferred file now shows up in A as not owned (A kept editor access).
        let mut given = file("given", Some("m4"), "t2");
        given.owned_by_me = false;
        let now = vec![f, file("same", Some("m1"), "t1"), file("edited", Some("m2b"), "t2"), file("doc", None, "t2"), given, file("new", Some("m5"), "t2")];
        let mut plan = Plan::build(&now, &[], Mode::Copy);
        assert_eq!(only_changes(&mut plan, &base), (3, 2));
        let act: HashMap<&str, &Action> = plan.items.iter().map(|p| (p.item.id.as_str(), &p.action)).collect();
        assert_eq!(act["same"], &Action::Skip(UNCHANGED.into()));
        assert_eq!(act["given"], &Action::Skip(UNCHANGED.into()), "B owns it: never copied back");
        assert!([act["edited"], act["doc"], act["new"]].iter().all(|a| **a == Action::Copy));

        let mut job = Job::new(&plan, "a@x", "b@x");
        job.follow(&base);
        assert_eq!((job.dest_root.as_deref(), job.delta_of.as_deref()), (Some("rootB"), Some(base.id.as_str())));
        let e: HashMap<&str, &crate::job::Entry> = job.entries.iter().map(|e| (e.item.id.as_str(), e)).collect();
        assert_eq!((e["F"].status, e["F"].dest_id.as_deref()), (Status::Placed, Some("b-F")), "the folder in B is reused");
        assert!(e["edited"].note.as_deref().unwrap().starts_with("changed since the last run") && e["new"].note.is_none());
        assert_eq!(job.progress().total, 4, "the folder and three files; unchanged items are left out");

        // A delta after a delta: what this run left out as unchanged stays out.
        for e in &mut job.entries {
            if e.action == Action::Copy {
                e.status = Status::Verified;
            }
        }
        let mut again = Plan::build(&now, &[], Mode::Copy);
        assert_eq!(only_changes(&mut again, &job), (0, 0));
    }
}
