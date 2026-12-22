//! Which Swytchcode workspace SwytchDrive's projects use (F-234).
//!
//! A workspace belongs to one Swytchcode account, but swy keeps its name and id in the project
//! folder. After a change of account the project still points at the old account's workspace, and
//! every connection fails. So the choice is kept per account here, and checked against the
//! account's own list at setup, after a sign-in and before each Google sign-in.
use crate::{files, swy::Swy, Ctx};
use anyhow::{anyhow, Result};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const FILE: &str = "workspaces.sdv";
const PURPOSE: &str = "workspaces";
/// The workspace made for an account that has none.
pub const DEFAULT: &str = "swytchdrive";

/// A workspace of the account in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    pub name: String,
    pub id: String,
}

/// What the check of the workspace came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Linked {
    Ready(String),
    /// The account has workspaces and none was chosen for SwytchDrive yet: the person picks.
    Choose(Vec<String>),
    /// Nobody is signed in, or swy's list could not be read. Nothing was changed.
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
enum Target<'a> {
    Use(&'a str),
    Create,
    Ask,
}

/// The account's earlier choice first, then the name the project has, then our own.
fn target<'a>(chosen: Option<&'a str>, project: Option<&'a str>, all: &[Workspace]) -> Target<'a> {
    if all.is_empty() {
        return Target::Create;
    }
    [chosen, project, Some(DEFAULT)].into_iter().flatten().find(|n| all.iter().any(|w| w.name == *n)).map_or(Target::Ask, Target::Use)
}

/// `swy workspace` has no JSON output. None when the text is not what swy 2.28.5 prints.
fn parse(text: &str) -> Option<Vec<Workspace>> {
    if text.contains("No workspaces found for your account") {
        return Some(vec![]);
    }
    text.lines()
        .skip_while(|l| l.trim() != "Your workspaces:")
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .map(|l| {
            let l = l.strip_prefix(['*', ' '])?.trim();
            let (name, id) = l.strip_suffix("(this project)").unwrap_or(l).trim().rsplit_once(' ')?;
            let uuid = id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
            uuid.then(|| Workspace { name: name.trim().to_owned(), id: id.to_owned() })
        })
        .collect::<Option<Vec<_>>>()
        .filter(|all| !all.is_empty())
}

/// The id swy saved for the project's workspace. It is used without asking whose it is.
fn saved_id(swy: &Swy) -> Option<String> {
    let bytes = std::fs::read(swy.project.join(".swytchcode/workspace.json")).ok()?;
    serde_json::from_slice::<serde_json::Value>(&bytes).ok()?["workspace_uuid"].as_str().map(str::to_owned)
}

/// Point one project at `name`, unless it already is.
fn point(swy: &Swy, name: &str, all: &[Workspace]) -> Result<()> {
    let id = all.iter().find(|w| w.name == name).map(|w| w.id.as_str());
    if swy.workspace().as_deref() == Some(name) && id.is_some() && saved_id(swy).as_deref() == id {
        return Ok(());
    }
    swy.run(&["workspace", "use", name])?;
    if swy.workspace().as_deref() != Some(name) {
        return Err(anyhow!("Swytchcode did not switch the project to workspace \"{name}\"."));
    }
    Ok(())
}

impl Ctx {
    /// The Swytchcode account in use, as a hash. swy uses a key before the browser sign-in.
    fn sign_in_id(&self) -> Option<String> {
        let key = self.swy.token.clone().or_else(|| std::env::var("SWYTCHCODE_TOKEN").ok()).filter(|v| !v.trim().is_empty());
        let who = match key {
            Some(k) => format!("key:{}", k.trim()),
            None => format!("session:{}", self.swy.session()?.to_lowercase()),
        };
        Some(Sha256::digest(who.as_bytes())[..12].iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Every workspace of the account in use. Asks Swytchcode; not a billed call.
    pub fn workspaces(&self) -> Result<Vec<Workspace>> {
        self.swy.init_project()?; // swy runs in the project's folder
        let text = self.swy.run(&["workspace"]).map_err(|e| anyhow!("{}", crate::swy::connection_failure(&e.to_string(), self.swy.token.is_some())))?;
        parse(&text).ok_or_else(|| anyhow!("Swytchcode's list of workspaces could not be read."))
    }

    /// Make sure the project uses a workspace of the account that is signed in. The person's
    /// `pick` wins (`create` makes it when it is not there). An account without any gets one.
    /// The caller holds the lease.
    pub fn link_workspace(&self, pick: Option<&str>, create: bool) -> Result<Linked> {
        let Some(who) = self.sign_in_id() else { return Ok(Linked::Unknown) };
        let mut all = match self.workspaces() {
            Ok(all) => all,
            // Nothing is known, so nothing is changed: swy itself may still get through.
            Err(e) if pick.is_none() && !crate::swy::is_known_failure(&e.to_string()) => {
                crate::applog::warn(format!("the workspace was not checked: {e}"));
                return Ok(Linked::Unknown);
            }
            Err(e) => return Err(e),
        };
        let mut saved: BTreeMap<String, String> = files::load_sealed(&self.data_dir.join(FILE), PURPOSE)?.unwrap_or_default();
        let project = self.workspace();
        let name = match pick {
            Some(name) => name.to_owned(),
            None => match target(saved.get(&who).map(String::as_str), project.as_deref(), &all) {
                Target::Use(name) => name.to_owned(),
                Target::Create => DEFAULT.to_owned(),
                Target::Ask => return Ok(Linked::Choose(all.into_iter().map(|w| w.name).collect())),
            },
        };
        if !all.iter().any(|w| w.name == name) {
            if pick.is_some() && !create {
                return Err(anyhow!("Your Swytchcode account has no workspace named \"{name}\"."));
            }
            self.swy.run(&["workspace", "use", &name, "--create"])?;
            crate::applog::info("made a Swytchcode workspace for this account");
            all = self.workspaces()?;
        }
        point(&self.swy, &name, &all)?;
        let objects = self.objects_swy();
        // Its own project, with the same problem. It works without Swytchcode's server otherwise.
        if objects.workspace().is_some_and(|w| !all.iter().any(|a| a.name == w && saved_id(&objects).as_ref() == Some(&a.id))) {
            if let Err(e) = point(&objects, &name, &all) {
                crate::applog::warn(format!("the object storage project kept its workspace: {e}"));
            }
        }
        if saved.get(&who) != Some(&name) {
            saved.insert(who, name.clone());
            files::save_sealed(&self.data_dir.join(FILE), PURPOSE, &saved)?;
        }
        Ok(Linked::Ready(name))
    }

    /// Before a Google sign-in: the account changed outside the app, or its workspace is gone.
    pub(crate) fn need_workspace(&self) -> Result<()> {
        match self.link_workspace(None, false)? {
            Linked::Choose(_) => Err(anyhow!("No Swytchcode workspace is chosen for this account.")),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "33333333-3333-4333-8333-333333333333";
    const B: &str = "44444444-4444-4444-8444-444444444444";

    fn ws(name: &str, id: &str) -> Workspace {
        Workspace { name: name.into(), id: id.into() }
    }

    // The words of swy 2.28.5.
    #[test]
    fn the_list_of_workspaces_is_read_or_refused() {
        assert_eq!(parse("No workspaces found for your account yet - run `swytchcode get <provider>` to create one automatically.\n"), Some(vec![]));
        let text = format!("This project uses workspace \"x\", which doesn't exist - run it.\nYour workspaces:\n  team                           {A}\n  a longer name than the column is {B}\n\nRun `swytchcode workspace use <name>`.\n");
        assert_eq!(parse(&text), Some(vec![ws("team", A), ws("a longer name than the column is", B)]));
        let text = format!("Workspace: team - ~/q (this project)\nYour workspaces:\n* team                           {A}   (this project)\n");
        assert_eq!(parse(&text), Some(vec![ws("team", A)]));
        // A changed layout must never read as "no workspaces": that would create one.
        for odd in ["", "Your workspaces:\n", "Your workspaces:\n  team  3 members\n", "[{\"name\":\"team\"}]"] {
            assert_eq!(parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn an_account_keeps_its_own_workspace() {
        let all = [ws("team", A), ws("photos", B)];
        assert_eq!(target(None, Some("old"), &[]), Target::Create);
        assert_eq!(target(Some("photos"), Some("team"), &all), Target::Use("photos"));
        assert_eq!(target(Some("deleted"), Some("team"), &all), Target::Use("team"));
        assert_eq!(target(None, Some("someone else's"), &all), Target::Ask);
        assert_eq!(target(None, None, &[ws("team", A), ws(DEFAULT, B)]), Target::Use(DEFAULT));
    }
}
