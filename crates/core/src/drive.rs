//! Google Drive operations, each one a single governed Swytchcode call.

use crate::methods::Methods;
use crate::swy::{Call, Swy, SwyError};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const FOLDER: &str = "application/vnd.google-apps.folder";
pub const SHORTCUT: &str = "application/vnd.google-apps.shortcut";

/// Which side of the move. Each is a separate Swytchcode tenant with its own Google login.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Source,
    Dest,
}

impl Role {
    pub fn tenant(self) -> &'static str {
        match self {
            Role::Source => "swytchdrive-source",
            Role::Dest => "swytchdrive-dest",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Role::Source => "Account A (source)",
            Role::Dest => "Account B (destination)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    pub email: String,
    /// The id Google uses for this person in every permission.
    #[serde(default)]
    pub permission_id: Option<String>,
    #[serde(flatten)]
    pub storage: Storage,
}

/// How full an account is. No address or id in it, so it can be printed anywhere.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Storage {
    /// None means unlimited.
    pub limit: Option<u64>,
    pub usage: u64,
    pub usage_in_drive: u64,
    pub usage_in_trash: u64,
}

/// Google's one answer about an account: who it is and how full it is, read separately.
pub struct About(Value);

impl About {
    pub fn account(&self) -> AccountInfo {
        let user = &self.0["user"];
        AccountInfo {
            email: s(user, "emailAddress").to_lowercase(),
            permission_id: Some(s(user, "permissionId")).filter(|p| !p.is_empty()),
            storage: self.storage(),
        }
    }
    pub fn storage(&self) -> Storage {
        let q = &self.0["storageQuota"];
        Storage {
            limit: q.get("limit").map(|_| n(q, "limit")),
            usage: n(q, "usage"),
            usage_in_drive: n(q, "usageInDrive"),
            usage_in_trash: n(q, "usageInDriveTrash"),
        }
    }
}

impl Storage {
    pub fn free(&self) -> Option<u64> {
        self.limit.map(|l| l.saturating_sub(self.usage))
    }
    /// Google doesn't expose the plan name; name it from the limit.
    pub fn plan_label(&self) -> String {
        match self.limit {
            None => "Unlimited".into(),
            Some(l) => format!("{} plan", crate::human_bytes(l)),
        }
    }
}

/// Who a permission is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// Anyone with the link, or anyone at all.
    Link,
    Domain,
    Group,
    Person,
}

/// One permission on one of A's items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub reach: Reach,
    /// Address or domain. Empty for a link.
    pub who: String,
    /// Drive's role word: `reader`, `commenter`, `writer`, `owner`…
    pub role: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub parents: Vec<String>,
    /// Storage this item uses (quotaBytesUsed). Google Docs count here too.
    pub bytes: u64,
    pub md5: Option<String>,
    pub owned_by_me: bool,
    pub can_copy: bool,
    /// Drive's modifiedTime (RFC 3339). Google Docs have no md5, so a delta run compares this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
    /// Permission ids of everyone who could open the item when it was scanned (Drive's
    /// `permissionIds`, the owner included). Google gives a person the same id on every item, so
    /// this says whether B had access before the move. None: Google did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_ids: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starred: bool,
    /// A shortcut's target: the id of the file or folder it points to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The shared drive it lives in. Nobody owns such a file, so B can only get a copy (F-214).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<String>,
}

impl Item {
    pub fn is_folder(&self) -> bool {
        self.mime == FOLDER
    }
}

/// Private app properties SwytchDrive puts on what it creates in B.
pub const SRC_TAG: &str = "swytchdrive_src";
pub const JOB_TAG: &str = "swytchdrive_job";

/// Files per listing page for swy's response limit (`None`: no limit).
fn page_size_for(limit: Option<u64>) -> u32 {
    match limit {
        None => 1000,
        // 500 bytes a file leaves room for long names: 100 KB gives 200, 1 MB gives 1,000.
        Some(l) => ((l / 500).min(1000) as u32 / 25 * 25).max(25),
    }
}

pub(crate) fn slow_down(code: u16, msg: &str) -> bool {
    code == 429 || (code == 403 && (msg.contains("rateLimitExceeded") || msg.contains("userRateLimitExceeded")))
}

/// Up to `max` ms, so parallel workers that were told to wait don't all come back at once.
pub(crate) fn jitter(max: u64) -> u64 {
    use rand_core::RngCore;
    rand_core::OsRng.next_u64() % max.max(1)
}

fn tags(file: &str, job: &str) -> Value {
    json!({ SRC_TAG: file, JOB_TAG: job })
}

/// What Drive lets us carry over onto the item B gets: its date, description and star (F-201).
/// Drive copies a description by itself except for Google files, so it is sent when there is one.
fn carry(item: &Item, body: &mut Value) {
    if let Some(m) = &item.modified {
        body["modifiedTime"] = json!(m);
    }
    if let Some(d) = &item.description {
        body["description"] = json!(d);
    }
    if item.starred {
        body["starred"] = json!(true);
    }
}

/// Drive answers "not found" for anything in a shared drive unless the call says it knows them.
/// Sent only for those items, so an account without shared drives sees the same calls as before.
fn knows_drives(params: &mut Vec<(&'static str, String)>, item: &Item) {
    if item.drive.is_some() {
        params.push(("supportsAllDrives", "true".into()));
    }
}

/// Drive ids and our job ids are [A-Za-z0-9_-]. Anything else is refused rather than quoted,
/// so a value can never change the meaning of a Drive search query.
fn query_safe(v: &str) -> std::result::Result<&str, SwyError> {
    if !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Ok(v)
    } else {
        Err(SwyError::Other(anyhow!("refusing an unexpected id in a Drive query")))
    }
}

pub struct Drive<'a> {
    pub swy: &'a Swy,
    pub m: &'a Methods,
}

/// The id of what Google just made. Without one the work is not done, so a retry looks for it
/// instead of filing things under "" (F-223).
fn made(v: &Value) -> std::result::Result<String, SwyError> {
    Some(s(v, "id")).filter(|id| !id.is_empty()).ok_or_else(|| SwyError::Other(anyhow!("Google answered without an id. Retry finds what it made")))
}

/// The files in one page of a list. A page without a list, or a file without an id, is a broken
/// answer and not an empty folder.
fn page_of(v: &Value) -> std::result::Result<&Vec<Value>, SwyError> {
    v["files"].as_array().filter(|l| l.iter().all(|f| f["id"].as_str().is_some_and(|id| !id.is_empty())))
        .ok_or_else(|| SwyError::Other(anyhow!("Google's file list could not be read. Try again")))
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}
fn n(v: &Value, k: &str) -> u64 {
    // Drive returns int64 fields as strings.
    match v.get(k) {
        Some(Value::String(x)) => x.parse().unwrap_or(0),
        Some(Value::Number(x)) => x.as_u64().unwrap_or(0),
        _ => 0,
    }
}

impl<'a> Drive<'a> {
    /// One call. When Google says "slow down" (429, or 403 with a rate-limit reason) or our own
    /// speed policy does, the request was refused, not run, so it is safe to send again: wait
    /// 1, 2, 4... seconds plus jitter as Google's Drive API docs ask, or as long as the policy
    /// says, up to 6 times. Other errors go straight back.
    fn exec(&self, tool: &str, role: Role, call: Call) -> std::result::Result<Value, SwyError> {
        self.swy.exec_patient(tool, role.tenant(), &call)
    }

    pub fn account(&self, role: Role) -> Result<AccountInfo> {
        Ok(self.about(role)?.account())
    }

    /// One call for both the account and its storage.
    pub fn about(&self, role: Role) -> Result<About> {
        self.exec(&self.m.about_get, role, Call { params: vec![("fields", "user(emailAddress,permissionId),storageQuota".into())], ..Default::default() })
            .map(About)
            .map_err(|e| anyhow!("{e}"))
    }

    /// Every file matching `q`, page by page. Read-only.
    ///
    /// Every page is a billed Swytchcode call. Pages are 1,000 files (Drive's maximum) when
    /// setup raised swy's response limit to 1 MB, else 200 (about 60 KB of JSON with our field
    /// masks, under the default 100 KB). If a page is still cut, the same page is asked for again
    /// at half the size, down to 25, and later pages keep that size: a cut page is never used.
    fn list_all(&self, role: Role, q: &str, fields: &str, drives: bool, mut progress: impl FnMut(usize)) -> Result<Vec<Value>> {
        let mut fields = fields.to_string();
        let mut files = Vec::new();
        let mut token: Option<String> = None;
        let mut page_size = page_size_for(self.swy.response_limit(&self.m.provider, &[&self.m.files_list]));
        loop {
            let mut params = vec![
                ("q", q.to_string()),
                ("pageSize", page_size.to_string()),
                ("spaces", "drive".into()),
                ("fields", format!("nextPageToken{},files({fields})", if drives { ",incompleteSearch" } else { "" })),
            ];
            if drives {
                params.extend([("corpora", "allDrives".into()), ("includeItemsFromAllDrives", "true".into()), ("supportsAllDrives", "true".into())]);
            }
            if let Some(t) = &token {
                params.push(("pageToken", t.clone()));
            }
            let v = match self.exec(&self.m.files_list, role, Call { params, ..Default::default() }) {
                Ok(v) => v,
                Err(SwyError::Truncated) if page_size > 25 => {
                    page_size /= 2;
                    continue;
                }
                // Very long descriptions: the scan matters more, so go on without them.
                Err(SwyError::Truncated) if fields.contains("description,") => {
                    fields = fields.replace("description,", "");
                    continue;
                }
                Err(e) => return Err(anyhow!("{e}")),
            };
            // Google may give up on some drives without an error. Half a list must not become a plan.
            if v["incompleteSearch"].as_bool() == Some(true) {
                return Err(anyhow!("Google did not search every shared drive. Scan again in a few minutes, or turn shared drives off."));
            }
            files.extend(page_of(&v).map_err(|e| anyhow!("{e}"))?.iter().cloned());
            progress(files.len());
            token = v.get("nextPageToken").and_then(Value::as_str).map(String::from);
            if token.is_none() {
                return Ok(files);
            }
        }
    }

    /// Everything in My Drive and shared with the account (not trash), and with `drives` also in
    /// the shared drives it is a member of. Read-only.
    pub fn scan(&self, role: Role, drives: bool, progress: impl FnMut(usize)) -> Result<Vec<Item>> {
        let fields = "id,name,mimeType,parents,quotaBytesUsed,md5Checksum,modifiedTime,ownedByMe,permissionIds,capabilities/canCopy,description,starred,shortcutDetails(targetId)";
        let mut items: Vec<Item> = self
            .list_all(role, "trashed = false", &if drives { format!("{fields},driveId,size") } else { fields.into() }, drives, progress)?
            .iter()
            .map(|f| Item {
                id: s(f, "id"),
                name: s(f, "name"),
                mime: s(f, "mimeType"),
                parents: f["parents"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect(),
                // A shared drive's file uses nobody's quota until B has a copy.
                bytes: n(f, "quotaBytesUsed").max(n(f, "size")),
                md5: f.get("md5Checksum").and_then(Value::as_str).map(String::from),
                owned_by_me: f["ownedByMe"].as_bool().unwrap_or(false),
                can_copy: f["capabilities"]["canCopy"].as_bool().unwrap_or(true),
                modified: f.get("modifiedTime").and_then(Value::as_str).map(String::from),
                permission_ids: f["permissionIds"].as_array().map(|ids| ids.iter().filter_map(|p| p.as_str().map(String::from)).collect()),
                description: Some(s(f, "description")).filter(|d| !d.is_empty()),
                starred: f["starred"].as_bool().unwrap_or(false),
                target: Some(s(&f["shortcutDetails"], "targetId")).filter(|t| !t.is_empty()),
                drive: Some(s(f, "driveId")).filter(|d| !d.is_empty()),
            })
            .collect();
        let found: std::collections::BTreeSet<String> = items.iter().filter_map(|i| i.drive.clone()).collect();
        if !found.is_empty() {
            let names = self.drive_names(role);
            // Each shared drive stands as one folder at the top, with its id as Google uses it for
            // the parent of what is inside.
            items.extend(found.into_iter().enumerate().map(|(n, id)| Item {
                name: names.get(&id).cloned().unwrap_or_else(|| format!("Shared drive {}", n + 1)),
                mime: FOLDER.into(),
                drive: Some(id.clone()),
                id,
                ..Default::default()
            }));
        }
        Ok(items)
    }

    /// Names of the shared drives. Only for showing them, so a catalog without the call, or a
    /// refusal, leaves them numbered.
    fn drive_names(&self, role: Role) -> std::collections::HashMap<String, String> {
        if !self.swy.missing_methods(&[&self.m.drives_list]).is_empty() {
            return Default::default();
        }
        let v = self.exec(&self.m.drives_list, role, Call { params: vec![("pageSize", "100".into()), ("fields", "drives(id,name)".into())], ..Default::default() }).unwrap_or_default();
        v["drives"].as_array().into_iter().flatten().map(|d| (s(d, "id"), s(d, "name"))).filter(|(_, name)| !name.is_empty()).collect()
    }

    /// Who can open each item of A, in one listing instead of one call per file (F-212).
    pub(crate) fn list_access(&self, role: Role, progress: impl FnMut(usize)) -> Result<std::collections::HashMap<String, Vec<Access>>> {
        let found = self.list_all(role, "trashed = false and 'me' in owners", "id,permissions(type,role,emailAddress,domain,deleted)", false, progress)?;
        Ok(found.iter().map(|f| {
            let people = f["permissions"].as_array().into_iter().flatten().filter(|p| p["deleted"].as_bool() != Some(true)).filter_map(|p| {
                let (reach, who) = match p["type"].as_str()? {
                    "user" => (Reach::Person, s(p, "emailAddress")),
                    "group" => (Reach::Group, s(p, "emailAddress")),
                    "domain" => (Reach::Domain, s(p, "domain")),
                    "anyone" => (Reach::Link, String::new()),
                    _ => return None,
                };
                (reach == Reach::Link || !who.is_empty()).then(|| Access { reach, who: who.to_lowercase(), role: s(p, "role") })
            }).collect();
            (s(f, "id"), people)
        }).collect())
    }

    /// Everything this job put in B, keyed by id: one listing instead of one call per file.
    pub fn job_files(&self, job: &str) -> Result<std::collections::HashMap<String, Value>> {
        let q = format!("appProperties has {{ key='{JOB_TAG}' and value='{}' }} and trashed = false", query_safe(job).map_err(|e| anyhow!("{e}"))?);
        let found = self.list_all(Role::Dest, &q, "id,mimeType,md5Checksum,ownedByMe,trashed", false, |_| {})?;
        Ok(found.into_iter().map(|f| (s(&f, "id"), f)).collect())
    }

    /// Source ids B already holds a copy of from another SwytchDrive job (the spec's conflict
    /// rule "skip"): one listing of B's own files, reading only our private tags.
    pub fn copied_by_other_jobs(&self, job: &str) -> Result<std::collections::HashSet<String>> {
        let found = self.list_all(Role::Dest, "'me' in owners and trashed = false", "id,appProperties", false, |_| {})?;
        Ok(found.iter()
            .filter(|f| f["appProperties"][JOB_TAG].as_str().is_some_and(|j| j != job))
            .filter_map(|f| f["appProperties"][SRC_TAG].as_str().map(String::from))
            .collect())
    }

    /// The job's own top folder in B. `src` stands in for a source id, so a retry can find it.
    pub fn create_root(&self, name: &str, src: &str, job: &str) -> std::result::Result<String, SwyError> {
        self.create(json!({ "name": name, "mimeType": FOLDER, "appProperties": tags(src, job) }))
    }

    /// The folder in B that stands for A's `item`.
    pub fn create_folder(&self, item: &Item, parent: &str, job: &str) -> std::result::Result<String, SwyError> {
        let mut body = json!({ "name": item.name, "mimeType": FOLDER, "parents": [parent], "appProperties": tags(&item.id, job) });
        carry(item, &mut body);
        self.create(body)
    }

    /// A's shortcut `item` made again in B, pointing at `target`: B's own copy of the file (F-201).
    pub fn create_shortcut(&self, item: &Item, target: &str, parent: &str, job: &str) -> std::result::Result<String, SwyError> {
        let mut body = json!({ "name": item.name, "mimeType": SHORTCUT, "shortcutDetails": { "targetId": target }, "parents": [parent], "appProperties": tags(&item.id, job) });
        if item.starred {
            body["starred"] = json!(true);
        }
        self.create(body)
    }

    fn create(&self, body: Value) -> std::result::Result<String, SwyError> {
        let v = self.exec(&self.m.files_create, Role::Dest, Call { params: vec![("fields", "id".into())], body: Some(body), ..Default::default() })?;
        made(&v)
    }

    /// Share a file from A with B. `pending_owner` starts an ownership transfer (personal accounts).
    pub fn share_with(&self, item: &Item, email: &str, role: &str, pending_owner: bool) -> std::result::Result<String, SwyError> {
        let mut body = json!({ "type": "user", "role": role, "emailAddress": email });
        if pending_owner {
            body["pendingOwner"] = json!(true);
        }
        let mut params = vec![("sendNotificationEmail", "false".into()), ("fields", "id".into())];
        knows_drives(&mut params, item);
        let v = self.exec(&self.m.permissions_create, Role::Source, Call { inputs: vec![("fileId", item.id.clone())], params, body: Some(body) })?;
        made(&v)
    }

    /// B shares one of its copies with a person or group. Swytchcode allows it only for the copies
    /// and addresses that are open right now (F-212).
    pub fn share_copy(&self, copy: &str, who: &str, group: bool, role: &str, email: bool) -> std::result::Result<(), SwyError> {
        self.exec(
            &self.m.permissions_create,
            Role::Dest,
            Call {
                inputs: vec![("fileId", copy.into())],
                params: vec![("sendNotificationEmail", email.to_string()), ("fields", "id".into())],
                body: Some(json!({ "type": if group { "group" } else { "user" }, "role": role, "emailAddress": who })),
            },
        )
        .map(|_| ())
    }

    /// Whether `email` can already open this item of A. One call, for items whose scan did not say.
    pub fn has_access(&self, file: &str, email: &str) -> std::result::Result<bool, SwyError> {
        let v = self.exec(
            &self.m.permissions_list,
            Role::Source,
            Call {
                inputs: vec![("fileId", file.into())],
                params: vec![("pageSize", "100".into()), ("fields", "nextPageToken,permissions(emailAddress)".into())],
                ..Default::default()
            },
        )?;
        let Some(list) = v["permissions"].as_array() else {
            return Err(SwyError::Other(anyhow!("Google did not say who can open this file")));
        };
        // More than 100 people: treat it as "yes", so nothing B may have had is taken away.
        Ok(!s(&v, "nextPageToken").is_empty() || list.iter().any(|p| s(p, "emailAddress").eq_ignore_ascii_case(email)))
    }

    /// Take back read access A gave B for a copy (F-158). Google answers 204 with no body.
    pub fn unshare(&self, item: &Item, permission_id: &str) -> std::result::Result<(), SwyError> {
        let mut params = vec![];
        knows_drives(&mut params, item);
        self.exec(
            &self.m.permissions_delete,
            Role::Source,
            Call { inputs: vec![("fileId", item.id.clone()), ("permissionId", permission_id.into())], params, ..Default::default() },
        )
        .map(|_| ())
        .or_else(|e| match e {
            // 204 No Content: only a delete may answer with nothing.
            SwyError::Other(err) if err.to_string() == crate::swy::EMPTY_ANSWER => Ok(()),
            // Already gone (removed by hand in Drive): the goal is met.
            SwyError::Http(404, _) => Ok(()),
            e => Err(e),
        })
    }

    /// B accepts ownership of a file A offered.
    pub fn accept_ownership(&self, file: &str, permission_id: &str) -> std::result::Result<(), SwyError> {
        self.exec(
            &self.m.permissions_update,
            Role::Dest,
            Call {
                inputs: vec![("fileId", file.into()), ("permissionId", permission_id.into())],
                params: vec![("transferOwnership", "true".into())],
                body: Some(json!({ "role": "owner" })),
            },
        )?;
        Ok(())
    }

    /// B files the item under its new folder and tags it as part of this job.
    /// The file keeps its own date and description; a star belongs to a person, so B gets its own.
    pub fn place(&self, item: &Item, new_parent: &str, job: &str) -> std::result::Result<(), SwyError> {
        let mut body = json!({ "appProperties": tags(&item.id, job) });
        if item.starred {
            body["starred"] = json!(true);
        }
        self.exec(
            &self.m.files_update,
            Role::Dest,
            Call {
                inputs: vec![("fileId", item.id.clone())],
                params: vec![("addParents", new_parent.into()), ("fields", "id".into())],
                body: Some(body),
            },
        )?;
        Ok(())
    }

    /// B makes its own copy (server-side, no bytes through this computer). The copy carries
    /// private tags (source id, job id) so a retry can find it instead of copying again.
    pub fn copy_into(&self, item: &Item, new_parent: &str, job: &str) -> std::result::Result<String, SwyError> {
        let mut body = json!({ "name": item.name, "parents": [new_parent], "appProperties": tags(&item.id, job) });
        carry(item, &mut body);
        let mut params = vec![("fields", "id".into())];
        knows_drives(&mut params, item);
        let v = self.exec(&self.m.files_copy, Role::Dest, Call { inputs: vec![("fileId", item.id.clone())], params, body: Some(body) })?;
        made(&v)
    }

    /// The copy (or stand-in folder) of `file` this job already made in B, if any, leaving out
    /// `bad` ones that are to be copied again. One read call; used only on retries.
    pub fn find_copy(&self, file: &str, job: &str, bad: &[String]) -> std::result::Result<Option<String>, SwyError> {
        let q = format!(
            "appProperties has {{ key='{SRC_TAG}' and value='{}' }} and appProperties has {{ key='{JOB_TAG}' and value='{}' }} and trashed = false",
            query_safe(file)?,
            query_safe(job)?
        );
        let v = self.exec(
            &self.m.files_list,
            Role::Dest,
            Call { params: vec![("q", q), ("pageSize", "25".into()), ("fields", "files(id)".into())], ..Default::default() },
        )?;
        Ok(page_of(&v)?.iter().map(|f| s(f, "id")).find(|id| !bad.contains(id)))
    }

    /// A source file as A sees it now: md5, owner and whether it is already in Trash.
    pub fn source_state(&self, item: &Item) -> std::result::Result<Value, SwyError> {
        let mut params = vec![("fields", "id,md5Checksum,ownedByMe,trashed".into())];
        knows_drives(&mut params, item);
        self.exec(
            &self.m.files_get,
            Role::Source,
            Call { inputs: vec![("fileId", item.id.clone())], params, ..Default::default() },
        )
    }

    /// Move one of A's files to Trash (recoverable in Drive for 30 days). Swytchcode allows it
    /// only while the id is the one entry in `lists/cleanup_files.txt`.
    pub fn trash(&self, file: &str) -> std::result::Result<(), SwyError> {
        self.exec(
            &self.m.files_update,
            Role::Source,
            Call { inputs: vec![("fileId", file.into())], params: vec![("fields", "id,trashed".into())], body: Some(json!({ "trashed": true })) },
        )?;
        Ok(())
    }

    pub fn get(&self, role: Role, file: &str) -> std::result::Result<Value, SwyError> {
        self.exec(
            &self.m.files_get,
            role,
            Call { inputs: vec![("fileId", file.into())], params: vec![("fields", "id,name,mimeType,md5Checksum,ownedByMe,parents,trashed".into())], ..Default::default() },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_broken_answer_is_not_an_empty_folder_or_a_made_file() {
        assert_eq!(made(&json!({"id": "x"})).unwrap(), "x");
        assert!(made(&json!({})).is_err() && made(&json!({"id": ""})).is_err());
        assert!(page_of(&json!({"files": []})).unwrap().is_empty());
        for broken in [json!({}), json!({"files": null}), json!({"files": [{"name": "no id"}]}), json!({"files": [{"id": ""}]})] {
            assert!(page_of(&broken).is_err(), "{broken}");
        }
    }

    #[test]
    fn query_values_are_plain_ids() {
        assert!(query_safe("1aB-_x9").is_ok());
        assert!(query_safe("x' or name contains 'a").is_err());
        assert!(query_safe("").is_err());
    }

    #[test]
    fn pages_follow_the_response_limit() {
        assert_eq!(page_size_for(Some(crate::swy::DEFAULT_RESPONSE_LIMIT)), 200);
        assert_eq!(page_size_for(Some(crate::swy::RESPONSE_LIMIT as u64)), 1000);
        assert_eq!(page_size_for(None), 1000);
        assert_eq!(page_size_for(Some(1000)), 25);
    }

    #[test]
    fn only_rate_limits_are_retried() {
        assert!(slow_down(429, ""));
        assert!(slow_down(403, r#"{"reason":"userRateLimitExceeded"}"#));
        assert!(!slow_down(403, r#"{"reason":"insufficientFilePermissions"}"#));
        assert!(!slow_down(500, ""));
    }
}
