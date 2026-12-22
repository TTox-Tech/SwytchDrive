//! Which items B may read during a copy, and how that access is taken back.
use super::*;

impl Job {
    /// A read share this job gave B (a copied file's or a shared folder's) that is still there.
    pub(super) fn read_share(&self, e: &Entry) -> bool {
        matches!(e.action, Action::Copy | Action::Folder) && e.permission_id.is_some() && !e.revoked
    }

    /// Read shares this job gave B that are still in place.
    pub fn open_shares(&self) -> usize {
        self.entries.iter().filter(|e| self.read_share(e)).count()
    }

    /// Take back the read access copies gave B, once nothing left to copy needs it (F-158): B owns
    /// its copies and needs A's originals no more. That is decided per share, so one folder still
    /// waiting does not keep the others open (F-200), and a copy that failed does not hold its
    /// share: a retry shares it again (F-179). With `all`, shares still needed go too. Only the
    /// permission ids this job recorded are open for removal, and only while this runs. Returns
    /// how many are still in place; a catalog without the delete method, or a refused call, leaves
    /// them for the next run.
    pub(super) fn revoke_shares(&mut self, d: &Drive, dir: &Path, all: bool) -> Result<usize> {
        let waiting = |e: &Entry| e.action == Action::Copy && matches!(e.status, Status::Pending | Status::Shared | Status::Waiting);
        let needed = self.with_parents(waiting);
        // Shares a later run has to make again.
        let again = self.with_parents(|e| waiting(e) || (e.action == Action::Copy && e.status == Status::Failed));
        let todo: Vec<usize> = (0..self.entries.len()).filter(|i| self.read_share(&self.entries[*i]) && (all || !needed.contains(i))).collect();
        if todo.is_empty() || !d.swy.missing_methods(&[&d.m.permissions_delete]).is_empty() {
            return Ok(self.open_shares());
        }
        let ids: Vec<&str> = todo.iter().filter_map(|&i| self.entries[i].permission_id.as_deref()).collect::<HashSet<_>>().into_iter().collect();
        d.swy.set_list(REVOKE_PERMISSIONS, &ids)?;
        let mut result = Ok(());
        for i in todo {
            let e = &self.entries[i];
            // Refused, held for approval or unreachable: left for the next run.
            if d.unshare(&e.item, e.permission_id.as_deref().unwrap_or_default()).is_ok() {
                let e = &mut self.entries[i];
                if again.contains(&i) {
                    e.permission_id = None;
                    if e.status == Status::Shared {
                        e.status = Status::Pending;
                    }
                } else {
                    e.revoked = true;
                }
                if let Err(err) = self.journal(dir, i) {
                    result = Err(err);
                    break;
                }
            }
        }
        let closed = d.swy.set_list(REVOKE_PERMISSIONS, &[]);
        result.and(closed)?;
        Ok(self.open_shares())
    }

    /// The entries that match, and every folder above them.
    pub(super) fn with_parents(&self, pick: impl Fn(&Entry) -> bool) -> HashSet<usize> {
        let idx: HashMap<&str, usize> = self.entries.iter().enumerate().map(|(i, e)| (e.item.id.as_str(), i)).collect();
        let mut out = HashSet::new();
        let mut stack: Vec<usize> = (0..self.entries.len()).filter(|&i| pick(&self.entries[i])).collect();
        while let Some(i) = stack.pop() {
            if out.insert(i) {
                stack.extend(self.entries[i].item.parents.iter().filter_map(|p| idx.get(p.as_str())));
            }
        }
        out
    }

    /// Folders shared with B once instead of sharing every file inside them (F-157). A folder
    /// qualifies when A owns it and every item under it is copied and owned by A (no skip, no
    /// transfer, nothing someone else owns), and it holds at least two files, so B never gains
    /// read access to anything outside the plan and one call replaces two or more. Only the
    /// topmost such folders. A folder is also left out when B could already open anything in it, or
    /// when the scan can't tell: sharing it could change that access, and taking the share back
    /// could remove it (F-179). `SWYTCHDRIVE_SHARE_EACH_FILE=1` turns this off.
    pub(crate) fn folder_shares(&self) -> Vec<usize> {
        if std::env::var("SWYTCHDRIVE_SHARE_EACH_FILE").is_ok_and(|v| v == "1") {
            return Vec::new();
        }
        let idx: HashMap<&str, usize> = self.entries.iter().enumerate().map(|(i, e)| (e.item.id.as_str(), i)).collect();
        let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, e) in self.entries.iter().enumerate() {
            for p in &e.item.parents {
                if let Some(&f) = idx.get(p.as_str()) {
                    kids.entry(f).or_default().push(i);
                }
            }
        }
        // Plan order puts a folder before what is inside it, so walking it backwards settles
        // children first. A child not settled yet (a second parent) counts against the folder.
        let mut files_under: HashMap<usize, usize> = HashMap::new();
        for i in (0..self.entries.len()).rev() {
            let e = &self.entries[i];
            if e.action != Action::Folder || !e.item.owned_by_me || self.b_had(e) != Some(false) {
                continue;
            }
            let mut n = 0;
            let ok = kids.get(&i).into_iter().flatten().all(|&k| {
                let c = &self.entries[k];
                match c.action {
                    Action::Copy if c.item.owned_by_me && !c.item.is_folder() && self.b_had(c) == Some(false) => {
                        n += 1;
                        true
                    }
                    // Made again in B; its target is a file of its own in the plan.
                    Action::Shortcut => c.item.owned_by_me && self.b_had(c) == Some(false),
                    Action::Folder => files_under.get(&k).map(|m| n += m).is_some(),
                    _ => false,
                }
            });
            if ok {
                files_under.insert(i, n);
            }
        }
        let worth = |i: &usize| files_under.get(i).is_some_and(|&n| n >= 2);
        (0..self.entries.len())
            .filter(worth)
            .filter(|&i| !self.entries[i].item.parents.iter().any(|p| idx.get(p.as_str()).is_some_and(worth)))
            .collect()
    }

    /// Entries B can already read through a shared folder: the folder's share succeeded and
    /// the entry sits somewhere under it.
    pub(super) fn covered(&self, shares: &[usize]) -> HashSet<usize> {
        let idx: HashMap<&str, usize> = self.entries.iter().enumerate().map(|(i, e)| (e.item.id.as_str(), i)).collect();
        let mut out: HashSet<usize> = shares.iter().copied().filter(|&i| self.read_share(&self.entries[i])).collect();
        // Parents come first in plan order, so one forward pass reaches every depth.
        for (i, e) in self.entries.iter().enumerate() {
            if e.item.parents.iter().any(|p| idx.get(p.as_str()).is_some_and(|f| out.contains(f))) {
                out.insert(i);
            }
        }
        out
    }

    /// Returns B's permission id, when Google gives one.
    pub(crate) fn validate_accounts(&self, d: &Drive) -> Result<Option<String>> {
        let a = d.account(Role::Source)?.email;
        let dest = d.account(Role::Dest)?;
        let b = dest.email;
        if a.is_empty() || b.is_empty() || a.eq_ignore_ascii_case(&b)
            || !a.eq_ignore_ascii_case(&self.source_email) || !b.eq_ignore_ascii_case(&self.dest_email) {
            return Err(anyhow!("Drive accounts differ from this plan. Reconnect the original accounts or review a new plan."));
        }
        Ok(dest.permission_id)
    }

    /// Could B open this item before the move? None: the scan can't tell. Access B already had
    /// is not this job's to give or to take back (F-179).
    pub(super) fn b_had(&self, e: &Entry) -> Option<bool> {
        let ids = e.item.permission_ids.as_ref()?;
        // Only the owner is on the list.
        if ids.len() <= 1 {
            return Some(false);
        }
        self.dest_permission.as_ref().map(|b| ids.contains(b))
    }

    /// Take back every read access this job gave B, now, finished or not (F-200). Copies still to
    /// do share their file again when the move goes on. Returns how many are still in place.
    pub fn remove_access(&mut self, d: &Drive, dir: &Path) -> Result<usize> {
        let _lease = crate::lease::Lease::take_for(dir, "removing B's access")?;
        let saved = Self::load(dir)?.context("No saved plan.")?;
        ensure!(saved.id == self.id, "The saved plan changed. Check status and try again.");
        *self = saved;
        ensure!(d.swy.missing_methods(&[&d.m.permissions_delete]).is_empty(),
            "Swytchcode does not offer the call that removes access. Run setup again, or remove it in Google Drive under Share.");
        self.validate_accounts(d)?;
        d.swy.set_list(JOB_FILES, &self.allowed_ids())?;
        let left = self.revoke_shares(d, dir, true);
        let closed = d.swy.set_list(JOB_FILES, &[]);
        let left = left?;
        closed?;
        self.save(dir)?;
        crate::applog::info(format!("removed B's read access; {left} left"));
        Ok(left)
    }
}
