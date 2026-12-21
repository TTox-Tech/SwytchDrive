//! Turning a Drive plan into the saved job, in one place for the CLI, the agent's tools and
//! specs (it was written out twice before): local rules, both accounts, space, the writer
//! lease, a half-done move, the rule revision, then save.

use crate::drive::{AccountInfo, Item, Role};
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
    pub fit: Fit,
    /// The spec's conflict rule "skip" (see `Job::skip_existing`).
    pub skip_existing: bool,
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
    let (source, dest) = (d.account(Role::Source)?, d.account(Role::Dest)?);
    ensure!(!dest.email.trim().is_empty() && !source.email.eq_ignore_ascii_case(&dest.email), "Source and destination are the same account.");
    let fit = plan.fit(&dest);
    Ok(Prepared { plan, source, dest, fit, skip_existing: false, revision: library.revision })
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
        job.skip_existing = self.skip_existing;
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
}

/// The parts of a Drive spec this build can run. Says plainly what is not built yet.
fn drive_parts(spec: &MigrationSpec) -> Result<(&str, &str)> {
    let (Place::GoogleDrive { account: a }, Place::GoogleDrive { account: b }) = (&spec.source, &spec.destination) else {
        bail!("This plans Google Drive to Google Drive. For object storage use `swytchdrive objects plan`.");
    };
    ensure!(spec.schedule == Schedule::Once, "Delta runs for Drive are not built yet; use schedule once.");
    Ok((a, b))
}

/// Build and save the Drive job a spec describes, bound to the spec's fingerprint.
pub fn from_spec(ctx: &Ctx, spec: &MigrationSpec) -> Result<(Job, Prepared)> {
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
    if let Some(max) = spec.scope.max_items {
        let n = plan.count(|x| matches!(x, Action::Copy | Action::Transfer)) as u64;
        ensure!(n <= max, "The scope holds {n} items, over the spec's max_items {max}. Narrow the scope or raise the cap.");
    }
    let mut prepared = prepare(ctx, plan, &items)?;
    prepared.skip_existing = spec.conflicts == Conflicts::Skip;
    ensure!(prepared.source.email.eq_ignore_ascii_case(a), "The connected source is {}, the spec says {a}. Connect the right account.", prepared.source.email);
    ensure!(prepared.dest.email.eq_ignore_ascii_case(b), "The connected destination is {}, the spec says {b}. Connect the right account.", prepared.dest.email);
    let job = prepared.save(ctx, Some(spec.fingerprint()))?;
    Ok((job, prepared))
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
    fn drive_specs_say_what_is_not_built_yet() {
        let base = r#"{"version":1,"name":"t","source":{"kind":"google_drive","account":"a@x.io"},"destination":{"kind":"google_drive","account":"b@x.io"}"#;
        let p = |extra: &str| MigrationSpec::parse(&format!("{base}{extra}}}")).unwrap();
        assert!(drive_parts(&p("")).is_ok());
        assert!(drive_parts(&p(r#","conflicts":"skip""#)).is_ok(), "skip leaves out what an earlier move copied");
        assert!(drive_parts(&p(r#","schedule":{"kind":"delta","every_hours":6}"#)).unwrap_err().to_string().contains("not built yet"));
        let objects = MigrationSpec::parse(include_str!("../../../docs/schema/examples/s3-to-r2-delta.json")).unwrap();
        assert!(drive_parts(&objects).unwrap_err().to_string().contains("objects plan"));
    }
}
