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
    /// None means unlimited.
    pub limit: Option<u64>,
    pub usage: u64,
    pub usage_in_drive: u64,
    pub usage_in_trash: u64,
}

impl AccountInfo {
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
}

impl Item {
    pub fn is_folder(&self) -> bool {
        self.mime == FOLDER
    }
}

pub struct Drive<'a> {
    pub swy: &'a Swy,
    pub m: &'a Methods,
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
    fn exec(&self, tool: &str, role: Role, call: Call) -> std::result::Result<Value, SwyError> {
        self.swy.exec(tool, role.tenant(), &call)
    }

    pub fn account(&self, role: Role) -> Result<AccountInfo> {
        let v = self
            .exec(&self.m.about_get, role, Call { params: vec![("fields", "user(emailAddress),storageQuota".into())], ..Default::default() })
            .map_err(|e| anyhow!("{e}"))?;
        let q = &v["storageQuota"];
        Ok(AccountInfo {
            email: s(&v["user"], "emailAddress").to_lowercase(),
            limit: q.get("limit").map(|_| n(q, "limit")),
            usage: n(q, "usage"),
            usage_in_drive: n(q, "usageInDrive"),
            usage_in_trash: n(q, "usageInDriveTrash"),
        })
    }

    /// Everything in My Drive (not trash). Read-only.
    ///
    /// Pages start at 200 files (about 60 KB of JSON with these fields), under Swytchcode's
    /// 100 KB response limit. If a page is still cut, the same page is asked for again at half
    /// the size, down to 25: a cut page is never used.
    pub fn scan(&self, role: Role, mut progress: impl FnMut(usize)) -> Result<Vec<Item>> {
        let mut items = Vec::new();
        let mut token: Option<String> = None;
        let mut page_size: u32 = 200;
        loop {
            let mut params = vec![
                ("q", "trashed = false".to_string()),
                ("pageSize", page_size.to_string()),
                ("spaces", "drive".into()),
                (
                    "fields",
                    "nextPageToken,files(id,name,mimeType,parents,quotaBytesUsed,md5Checksum,ownedByMe,capabilities/canCopy)".into(),
                ),
            ];
            if let Some(t) = &token {
                params.push(("pageToken", t.clone()));
            }
            let v = match self.exec(&self.m.files_list, role, Call { params, ..Default::default() }) {
                Ok(v) => v,
                Err(SwyError::Truncated) if page_size > 25 => {
                    page_size /= 2;
                    continue;
                }
                Err(e) => return Err(anyhow!("{e}")),
            };
            for f in v["files"].as_array().into_iter().flatten() {
                items.push(Item {
                    id: s(f, "id"),
                    name: s(f, "name"),
                    mime: s(f, "mimeType"),
                    parents: f["parents"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect(),
                    bytes: n(f, "quotaBytesUsed"),
                    md5: f.get("md5Checksum").and_then(Value::as_str).map(String::from),
                    owned_by_me: f["ownedByMe"].as_bool().unwrap_or(false),
                    can_copy: f["capabilities"]["canCopy"].as_bool().unwrap_or(true),
                });
            }
            progress(items.len());
            token = v.get("nextPageToken").and_then(Value::as_str).map(String::from);
            if token.is_none() {
                return Ok(items);
            }
        }
    }

    pub fn create_folder(&self, role: Role, name: &str, parent: Option<&str>) -> std::result::Result<String, SwyError> {
        let mut body = json!({ "name": name, "mimeType": FOLDER });
        if let Some(p) = parent {
            body["parents"] = json!([p]);
        }
        let v = self.exec(&self.m.files_create, role, Call { params: vec![("fields", "id".into())], body: Some(body), ..Default::default() })?;
        Ok(s(&v, "id"))
    }

    /// Share a file from A with B. `pending_owner` starts an ownership transfer (personal accounts).
    pub fn share_with(&self, file: &str, email: &str, role: &str, pending_owner: bool) -> std::result::Result<String, SwyError> {
        let mut body = json!({ "type": "user", "role": role, "emailAddress": email });
        if pending_owner {
            body["pendingOwner"] = json!(true);
        }
        let v = self.exec(
            &self.m.permissions_create,
            Role::Source,
            Call {
                inputs: vec![("fileId", file.into())],
                params: vec![("sendNotificationEmail", "false".into()), ("fields", "id".into())],
                body: Some(body),
            },
        )?;
        Ok(s(&v, "id"))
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

    /// B files the item under its new folder.
    pub fn place(&self, file: &str, new_parent: &str) -> std::result::Result<(), SwyError> {
        self.exec(
            &self.m.files_update,
            Role::Dest,
            Call { inputs: vec![("fileId", file.into())], params: vec![("addParents", new_parent.into()), ("fields", "id".into())], body: Some(json!({})) },
        )?;
        Ok(())
    }

    /// B makes its own copy (server-side, no bytes through this computer).
    pub fn copy_into(&self, file: &str, name: &str, new_parent: &str) -> std::result::Result<String, SwyError> {
        let v = self.exec(
            &self.m.files_copy,
            Role::Dest,
            Call {
                inputs: vec![("fileId", file.into())],
                params: vec![("fields", "id".into())],
                body: Some(json!({ "name": name, "parents": [new_parent] })),
            },
        )?;
        Ok(s(&v, "id"))
    }

    pub fn get(&self, role: Role, file: &str) -> std::result::Result<Value, SwyError> {
        self.exec(
            &self.m.files_get,
            role,
            Call { inputs: vec![("fileId", file.into())], params: vec![("fields", "id,name,md5Checksum,ownedByMe,parents".into())], ..Default::default() },
        )
    }
}
