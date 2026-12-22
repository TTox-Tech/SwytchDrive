//! One step of the move and the check of its result.
use super::*;

pub(super) fn settle(e: &mut Entry, r: std::result::Result<(), SwyError>) {
    match r {
        Ok(()) if e.note.as_deref() == Some(AWAITING_B) && e.status == Status::Shared => {}
        Ok(()) => e.note = None,
        Err(SwyError::NeedsApproval(m)) => {
            e.status = Status::Waiting;
            e.note = Some(m);
        }
        Err(err) => {
            e.status = Status::Failed;
            e.note = Some(err.to_string());
        }
    }
}

/// Advance one entry as far as it can go. Each sub-step is recorded, so a retry resumes there.
/// `covered`: B can already read this file through a folder shared with it (F-157).
/// `had`: B could open it before the move (None: ask Google), so there is nothing to share or
/// to take back (F-179).
#[allow(clippy::too_many_arguments)]
pub(super) fn step_entry(e: &mut Entry, d: &Drive, parent: &str, dest: &str, job_id: &str, accepted: &[String], covered: bool, had: Option<bool>) -> std::result::Result<(), SwyError> {
    if e.status == Status::Failed || e.status == Status::Waiting {
        // retry from the last good point
        e.status = if e.dest_id.is_some() { Status::Moved } else if e.permission_id.is_some() { Status::Shared } else { Status::Pending };
    }
    match e.action.clone() {
        // Shortcuts are made last, by `shortcuts`.
        Action::Skip(_) | Action::Shortcut => {}
        Action::Folder => {
            if e.dest_id.is_none() {
                // A retry may follow a create whose answer was lost: look for it first.
                let earlier = if e.tries > 1 { d.find_copy(&e.item.id, job_id, &[])? } else { None };
                e.dest_id = Some(match earlier {
                    Some(id) => id,
                    None => d.create_folder(&e.item, parent, job_id)?,
                });
            }
            e.status = Status::Placed;
        }
        Action::Transfer => {
            if e.status == Status::Pending {
                e.permission_id = Some(d.share_with(&e.item, dest, "writer", true)?);
                e.status = Status::Shared;
            }
            if e.status == Status::Shared {
                // Only B's review lets the app accept as B, and only for the exact offer reviewed.
                if !accepted.contains(&key(&e.item.id, e.permission_id.as_deref().unwrap_or_default())) {
                    e.note = Some(AWAITING_B.into());
                    return Ok(());
                }
                match d.accept_ownership(&e.item.id, e.permission_id.as_deref().unwrap_or_default()) {
                    // Google refused: the offer is gone (withdrawn in A, expired, or declined).
                    // Make a fresh offer next time instead of retrying a dead one forever.
                    Err(SwyError::Http(code, m)) if (400..500).contains(&code) => {
                        e.permission_id = None;
                        return Err(SwyError::Http(code, m));
                    }
                    r => r?,
                }
                e.dest_id = Some(e.item.id.clone()); // same file, new owner
                e.status = Status::Moved;
            }
            if e.status == Status::Moved {
                d.place(&e.item, parent, job_id)?;
                e.status = Status::Placed;
            }
        }
        Action::Copy => {
            if e.status == Status::Pending {
                let open_to_b = !e.item.owned_by_me || covered || match had {
                    Some(yes) => yes,
                    None => d.has_access(&e.item.id, dest)?,
                };
                if !open_to_b {
                    e.permission_id = Some(d.share_with(&e.item, dest, "reader", false)?);
                }
                e.status = Status::Shared;
            }
            if e.status == Status::Shared {
                // Copying again after verify refused the last copy: A may have edited the file
                // since the plan, and then the new copy must match what A has now.
                if !e.replaced.is_empty() {
                    if let Some(md5) = d.source_state(&e.item)?["md5Checksum"].as_str() {
                        e.item.md5 = Some(md5.into());
                    }
                }
                // A retry may follow a copy whose answer was lost: look for it before copying again.
                let earlier = if e.tries > 1 { d.find_copy(&e.item.id, job_id, &e.replaced)? } else { None };
                e.dest_id = Some(match earlier {
                    Some(id) => id,
                    None => match d.copy_into(&e.item, parent, job_id) {
                        // B is not a member of the shared drive. Share this one file with it.
                        // Google lets only some roles in a shared drive do that (F-214).
                        Err(SwyError::Http(404, _)) if e.item.drive.is_some() && e.permission_id.is_none() => {
                            e.permission_id = Some(d.share_with(&e.item, dest, "reader", false).map_err(|err| match err {
                                SwyError::Http(400..=404, _) => SwyError::Other(anyhow!("{NOT_A_MEMBER}")),
                                other => other,
                            })?);
                            d.copy_into(&e.item, parent, job_id)?
                        }
                        // Google can take a moment to pass a new folder share down to the files
                        // in it, or B lost its own access since the scan. Share this one file and
                        // copy again rather than fail it.
                        Err(SwyError::Http(403 | 404, _)) if (covered || had != Some(false)) && e.permission_id.is_none() && e.item.owned_by_me => {
                            e.permission_id = Some(d.share_with(&e.item, dest, "reader", false)?);
                            d.copy_into(&e.item, parent, job_id)?
                        }
                        r => r?,
                    },
                });
                e.status = Status::Placed;
            }
        }
    }
    Ok(())
}

pub(super) const NOT_A_MEMBER: &str = "the destination account can't open this shared drive. Add it there as Viewer, then retry";

pub(super) const GONE: &str = "no longer at the destination, or in its Trash";

pub(super) const NOT_OWNER: &str = "the destination account is not the owner yet";

/// Does B's view of the file match what this entry should have produced?
pub(super) fn check(e: &Entry, v: &serde_json::Value) -> std::result::Result<(), &'static str> {
    if v["trashed"].as_bool() != Some(false) || v["id"].as_str() != e.dest_id.as_deref() {
        return Err(GONE);
    }
    let owned = v["ownedByMe"].as_bool().unwrap_or(false);
    let md5_ok = e.item.md5.is_none() || v["md5Checksum"].as_str() == e.item.md5.as_deref();
    // Without a checksum (Google Docs and other native files) the type is the one thing left to
    // compare: a copy must not come back as something else.
    let type_ok = v["mimeType"].as_str().is_none_or(|m| m == e.item.mime);
    match e.action {
        Action::Transfer | Action::Copy | Action::Folder | Action::Shortcut if !owned => Err(NOT_OWNER),
        Action::Copy if !md5_ok => Err("checksum differs"),
        Action::Copy | Action::Shortcut if !type_ok => Err("file type differs"),
        _ => Ok(()),
    }
}
