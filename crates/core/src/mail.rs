//! Gmail move: read every message in A, import it into B with the same labels and date.
//! Each step is one governed Swytchcode call. A is only read; nothing is sent, changed or
//! deleted anywhere (see the sd-mail-* rules).
//!
//! Lost replies: before an import we journal "sending" with the message's Message-ID. If the
//! answer is lost, the next run searches B for that Message-ID before importing again.

use crate::drive::Role;
use crate::methods::MailMethods;
use crate::swy::{Call, Swy, SwyError};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// What the mail job and its journal lines are bound to when encrypted (see `vault::lock_for`).
const JOB_PURPOSE: &str = "mail-job";
const JOURNAL_PURPOSE: &str = "mail-journal";
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Gmail system labels that exist in every mailbox and keep their id.
const SYSTEM: [&str; 6] = ["INBOX", "SENT", "STARRED", "IMPORTANT", "UNREAD", "DRAFT"];

pub struct Mail<'a> {
    pub swy: &'a Swy,
    pub m: &'a MailMethods,
}

impl Mail<'_> {
    fn exec(&self, tool: &str, role: Role, call: Call) -> std::result::Result<Value, SwyError> {
        self.swy.exec_patient(tool, role.tenant(), &call)
    }

    fn me() -> Vec<(&'static str, String)> {
        vec![("userId", "me".into())]
    }

    /// The signed-in mailbox's address and message count.
    pub fn profile(&self, role: Role) -> Result<(String, u64)> {
        let v = self.exec(&self.m.profile, role, Call { inputs: Self::me(), params: vec![], body: None })?;
        let email = v.get("emailAddress").and_then(Value::as_str).ok_or_else(|| anyhow!("Gmail returned no address"))?;
        Ok((email.to_string(), v.get("messagesTotal").and_then(Value::as_u64).unwrap_or(0)))
    }

    /// Every message id in A that matches `query` (Gmail search syntax). Spam and trash are
    /// left out, as Gmail does by default.
    pub fn list(&self, query: &str) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut params = vec![("maxResults", "500".to_string())];
            if !query.trim().is_empty() {
                params.push(("q", query.trim().to_string()));
            }
            if let Some(t) = &token {
                params.push(("pageToken", t.clone()));
            }
            let v = self.exec(&self.m.messages_list, Role::Source, Call { inputs: Self::me(), params, body: None })?;
            for m in v.get("messages").and_then(Value::as_array).into_iter().flatten() {
                if let Some(id) = m.get("id").and_then(Value::as_str) {
                    ids.push(id.to_string());
                }
            }
            token = v.get("nextPageToken").and_then(Value::as_str).map(String::from);
            if token.is_none() {
                return Ok(ids);
            }
        }
    }

    /// Label id -> name, for user labels only.
    fn user_labels(&self, role: Role) -> Result<HashMap<String, String>> {
        let v = self.exec(&self.m.labels_list, role, Call { inputs: Self::me(), params: vec![], body: None })?;
        Ok(v.get("labels")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|l| l.get("type").and_then(Value::as_str) == Some("user"))
            .filter_map(|l| Some((l.get("id")?.as_str()?.to_string(), l.get("name")?.as_str()?.to_string())))
            .collect())
    }

    fn create_label(&self, name: &str) -> std::result::Result<String, SwyError> {
        let body = json!({ "name": name, "labelListVisibility": "labelShow", "messageListVisibility": "show" });
        let v = self.exec(&self.m.labels_create, Role::Dest, Call { inputs: Self::me(), params: vec![], body: Some(body) })?;
        v.get("id").and_then(Value::as_str).map(String::from).ok_or_else(|| SwyError::Other(anyhow!("Gmail created a label with no id")))
    }

    /// The whole message from A, as Gmail's base64url "raw", plus its label ids.
    fn get_raw(&self, id: &str) -> std::result::Result<(String, Vec<String>), SwyError> {
        let mut inputs = Self::me();
        inputs.push(("id", id.to_string()));
        let v = self.exec(&self.m.messages_get, Role::Source, Call { inputs, params: vec![("format", "raw".into())], body: None })?;
        let raw = v.get("raw").and_then(Value::as_str).ok_or_else(|| SwyError::Other(anyhow!("Gmail returned no raw message")))?;
        let labels = v.get("labelIds").and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        Ok((raw.to_string(), labels))
    }

    /// Import into B, keeping the message's own date and never sending it to spam.
    fn import(&self, raw: &str, labels: &[String]) -> std::result::Result<String, SwyError> {
        let params = vec![("internalDateSource", "dateHeader".to_string()), ("neverMarkSpam", "true".into())];
        let body = json!({ "raw": raw, "labelIds": labels });
        let v = self.exec(&self.m.messages_import, Role::Dest, Call { inputs: Self::me(), params, body: Some(body) })?;
        v.get("id").and_then(Value::as_str).map(String::from).ok_or_else(|| SwyError::Other(anyhow!("Gmail imported with no id")))
    }

    /// Ids in B of messages with this Message-ID.
    fn find_in_b(&self, message_id: &str) -> std::result::Result<Vec<String>, SwyError> {
        let params = vec![("q", format!("rfc822msgid:{message_id}")), ("maxResults", "5".into())];
        let v = self.exec(&self.m.messages_list, Role::Dest, Call { inputs: Self::me(), params, body: None })?;
        if v.get("nextPageToken").is_some() {
            return Err(SwyError::Other(anyhow!("Multiple Gmail matches. Review B before continuing.")));
        }
        Ok(v.get("messages").and_then(Value::as_array).into_iter().flatten().filter_map(|m| m.get("id")?.as_str().map(String::from)).collect())
    }

    fn exists_in_b(&self, id: &str) -> std::result::Result<bool, SwyError> {
        let mut inputs = Self::me();
        inputs.push(("id", id.to_string()));
        match self.exec(&self.m.messages_get, Role::Dest, Call { inputs, params: vec![("format", "minimal".into())], body: None }) {
            Ok(_) => Ok(true),
            Err(SwyError::Http(404, _)) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// The Message-ID header of a raw message (base64url), if it has one we can search for safely.
pub fn message_id(raw_b64: &str) -> Option<String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(raw_b64.trim_end_matches('=')).ok()?;
    // Headers end at the first empty line; read at most 64 KiB of them.
    let head = &bytes[..bytes.len().min(64 * 1024)];
    let text = String::from_utf8_lossy(head);
    let mut lines = text.split('\n').map(|l| l.trim_end_matches('\r')).peekable();
    while let Some(line) = lines.next() {
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else { continue };
        if !name.eq_ignore_ascii_case("message-id") {
            continue;
        }
        let mut v = value.trim().to_string();
        while let Some(next) = lines.peek() {
            if next.starts_with([' ', '\t']) {
                v.push_str(next.trim());
                lines.next();
            } else {
                break;
            }
        }
        let v = v.trim_start_matches('<').trim_end_matches('>').to_string();
        // It goes into a Gmail search: no spaces, quotes or operators.
        let safe = !v.is_empty() && v.len() < 300 && v.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '(' | ')' | '{' | '}' | '\\'));
        return safe.then_some(v);
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MailStatus {
    Pending,
    /// The import was sent; its answer may have been lost. When B can't be searched for it, the
    /// person says what happened (see `MailJob::answer`).
    Sending,
    /// Left out by the person.
    Skipped,
    Imported,
    Verified,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailEntry {
    pub id: String,
    pub status: MailStatus,
    pub dest_id: Option<String>,
    pub message_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct MailProgress {
    pub total: usize,
    pub done: usize,
    pub verified: usize,
    pub failed: usize,
    /// Sent, answer lost, and not found in B: the person has to look (F-203).
    pub unsure: usize,
    pub skipped: usize,
}

/// What the person found when they looked for an unsure message in B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Found {
    /// It is there: count it as imported.
    There,
    /// It is not there: import it again.
    Missing,
    /// Leave it out.
    Skip,
}

const UNSURE: &str = "sent, but the answer was lost; look for it in the destination mailbox";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailJob {
    pub id: String,
    pub source_email: String,
    pub dest_email: String,
    pub query: String,
    pub entries: Vec<MailEntry>,
    /// Label in A (id) -> label in B (id). System labels map to themselves.
    #[serde(default)]
    pub labels: HashMap<String, String>,
    /// The Swytchcode account that planned it (see `history`). None in plans from before F-227.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

impl MailJob {
    pub fn new(ids: Vec<String>, query: &str, source_email: &str, dest_email: &str) -> MailJob {
        let entries = ids.into_iter().map(|id| MailEntry { id, status: MailStatus::Pending, dest_id: None, message_id: None, note: None }).collect();
        MailJob { id: crate::job::new_id(), source_email: source_email.into(), dest_email: dest_email.into(), query: query.into(), entries, labels: HashMap::new(), account: None }
    }

    pub fn path(dir: &Path) -> PathBuf {
        dir.join("mail.sdv")
    }
    fn journal_path(dir: &Path) -> PathBuf {
        dir.join("mail.log")
    }

    /// Another mail move that already began goes to history first (F-227).
    pub fn save(&self, dir: &Path) -> Result<()> {
        // One that no longer opens has nothing to keep.
        if let Ok(Some(old)) = Self::load(dir) {
            if old.id != self.id && old.begun() {
                crate::history::keep_mail(dir, &old)?;
            }
        }
        crate::files::save_sealed(&Self::path(dir), JOB_PURPOSE, self)?;
        let j = Self::journal_path(dir);
        if j.exists() {
            std::fs::write(j, b"")?;
        }
        Ok(())
    }

    fn journal(&self, dir: &Path, i: usize) -> Result<()> {
        use base64::Engine;
        use std::io::Write;
        let rec = serde_json::to_vec(&json!({ "i": i, "e": &self.entries[i], "labels": &self.labels }))?;
        let line = base64::engine::general_purpose::STANDARD.encode(crate::vault::lock_for(JOURNAL_PURPOSE, &rec)?);
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(Self::journal_path(dir))?;
        f.write_all(line.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_data()?;
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Option<MailJob>> {
        use base64::Engine;
        let p = Self::path(dir);
        if !p.exists() {
            return Ok(None);
        }
        let mut job: MailJob = serde_json::from_slice(&crate::vault::unlock_for(JOB_PURPOSE, &std::fs::read(p)?)?)?;
        if let Ok(text) = std::fs::read_to_string(Self::journal_path(dir)) {
            for line in text.lines() {
                let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(line) else { break };
                let Ok(plain) = crate::vault::unlock_for(JOURNAL_PURPOSE, &raw) else { break };
                let Ok(rec) = serde_json::from_slice::<Value>(&plain) else { break };
                let (Some(i), Ok(e)) = (rec["i"].as_u64(), serde_json::from_value::<MailEntry>(rec["e"].clone())) else { break };
                if let Some(slot) = job.entries.get_mut(i as usize) {
                    *slot = e;
                }
                if let Ok(l) = serde_json::from_value(rec["labels"].clone()) {
                    job.labels = l;
                }
            }
        }
        Ok(Some(job))
    }

    /// Whether anything was sent, so it is history and not only a draft.
    pub fn begun(&self) -> bool {
        self.entries.iter().any(|e| e.status != MailStatus::Pending)
    }

    /// When it last wrote something, in seconds since 1970.
    pub fn last_at(dir: &Path) -> Option<u64> {
        [Self::path(dir), Self::journal_path(dir)].iter()
            .filter_map(|p| std::fs::metadata(p).ok().filter(|m| m.len() > 0)?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs()).max()
    }

    /// Take the saved mail move off this place. The caller has kept what is worth keeping.
    pub(crate) fn remove(dir: &Path) -> Result<()> {
        crate::files::remove(&Self::path(dir))?;
        crate::files::remove(&Self::journal_path(dir))
    }

    /// Started and not finished, so a new plan would lose track of it.
    pub fn half_done(&self) -> bool {
        let p = self.progress();
        p.unsure > 0 || (p.done > 0 && p.done + p.failed + p.skipped < p.total)
    }

    /// Messages whose import may or may not have happened.
    pub fn unsure(&self) -> impl Iterator<Item = &MailEntry> {
        self.entries.iter().filter(|e| e.status == MailStatus::Sending)
    }

    /// The person looked in B: settle the unsure messages `ids`, or all of them when empty.
    /// Nothing is imported here; "missing" ones go with the next run.
    pub fn answer(&mut self, dir: &Path, ids: &[String], found: Found) -> Result<usize> {
        let _lease = crate::lease::Lease::take_for(dir, "settling unsure mail")?;
        let saved = Self::load(dir)?.context("No saved mail plan.")?;
        anyhow::ensure!(saved.id == self.id, "Mail plan changed. Review the current plan first.");
        *self = saved;
        let mut n = 0;
        for e in self.entries.iter_mut().filter(|e| e.status == MailStatus::Sending && (ids.is_empty() || ids.contains(&e.id))) {
            (e.status, e.note) = match found {
                Found::There => (MailStatus::Imported, Some("seen in the destination by you".into())),
                Found::Missing => (MailStatus::Pending, None),
                Found::Skip => (MailStatus::Skipped, Some("skipped by you".into())),
            };
            n += 1;
        }
        anyhow::ensure!(n > 0, "No message is waiting for your answer.");
        self.save(dir)?;
        Ok(n)
    }

    pub fn progress(&self) -> MailProgress {
        let mut p = MailProgress { total: self.entries.len(), ..Default::default() };
        for e in &self.entries {
            match e.status {
                MailStatus::Imported => p.done += 1,
                MailStatus::Verified => {
                    p.done += 1;
                    p.verified += 1
                }
                MailStatus::Failed => p.failed += 1,
                MailStatus::Sending => p.unsure += 1,
                MailStatus::Skipped => p.skipped += 1,
                MailStatus::Pending => {}
            }
        }
        p
    }

    /// Map A's labels on one message to B's ids, creating user labels in B by name once.
    fn map_labels(&mut self, mail: &Mail, a_names: &HashMap<String, String>, b_names: &mut HashMap<String, String>, ids: &[String]) -> std::result::Result<Vec<String>, SwyError> {
        let mut out = Vec::new();
        for id in ids {
            if SYSTEM.contains(&id.as_str()) || id.starts_with("CATEGORY_") {
                out.push(id.clone());
                continue;
            }
            if let Some(b) = self.labels.get(id) {
                out.push(b.clone());
                continue;
            }
            let Some(name) = a_names.get(id) else { continue }; // CHAT, SPAM, TRASH and unknowns stay behind
            let b = match b_names.get(name) {
                Some(b) => b.clone(),
                None => {
                    let b = mail.create_label(name)?;
                    b_names.insert(name.clone(), b.clone());
                    b
                }
            };
            self.labels.insert(id.clone(), b.clone());
            out.push(b);
        }
        Ok(out)
    }

    fn validate_accounts(&self, mail: &Mail) -> Result<()> {
        let (a, _) = mail.profile(Role::Source)?;
        let (b, _) = mail.profile(Role::Dest)?;
        if a.is_empty() || b.is_empty() || a.eq_ignore_ascii_case(&b)
            || !a.eq_ignore_ascii_case(&self.source_email) || !b.eq_ignore_ascii_case(&self.dest_email) {
            bail!("Gmail accounts differ from this plan. Reconnect the original mailboxes or review a new plan.");
        }
        Ok(())
    }

    /// Import everything not yet in B. Stops cleanly when `stop` is set; safe to run again.
    pub fn run(&mut self, mail: &Mail, dir: &Path, stop: &AtomicBool, mut on_progress: impl FnMut(&MailProgress)) -> Result<()> {
        let _lease = crate::lease::Lease::take_for(dir, "importing mail")?;
        if let Some(saved) = Self::load(dir)? {
            if saved.id != self.id {
                bail!("Mail plan changed. Review the current plan before importing.");
            }
            *self = saved;
        } else {
            bail!("No saved mail plan. Review a new plan first.");
        }
        self.validate_accounts(mail)?;
        // Here and not only at sign-in, so a mailbox connected by an older version gets it too.
        mail.swy.raise_response_limit(&mail.m.provider, &mail.m.all(), crate::swy::MAIL_RESPONSE_LIMIT)?;
        let a_names = mail.user_labels(Role::Source)?;
        // B's labels by name, so a label made by an earlier run (or by the user) is reused.
        let mut b_names: HashMap<String, String> = mail.user_labels(Role::Dest)?.into_iter().map(|(id, name)| (name, id)).collect();
        let mut since_save = 0;
        for i in 0..self.entries.len() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            if matches!(self.entries[i].status, MailStatus::Imported | MailStatus::Verified | MailStatus::Skipped) {
                continue;
            }
            // An import whose answer was lost: look for it in B before sending it again.
            if self.entries[i].status == MailStatus::Sending {
                if let Some(mid) = self.entries[i].message_id.clone() {
                    if let [found] = mail.find_in_b(&mid).map_err(|e| anyhow!("{e}"))?.as_slice() {
                        let e = &mut self.entries[i];
                        e.status = MailStatus::Imported;
                        e.dest_id = Some(found.clone());
                        e.note = None;
                        self.journal(dir, i)?;
                        on_progress(&self.progress());
                        continue;
                    }
                }
                // No single match: sending it again could make a duplicate. It waits for the
                // person's answer, and the rest of the mail goes on.
                self.entries[i].note = Some(UNSURE.into());
                self.journal(dir, i)?;
                continue;
            }
            let step = (|| -> std::result::Result<String, SwyError> {
                let (raw, ids) = mail.get_raw(&self.entries[i].id)?;
                let labels = self.map_labels(mail, &a_names, &mut b_names, &ids)?;
                self.entries[i].message_id = message_id(&raw);
                self.entries[i].status = MailStatus::Sending;
                self.journal(dir, i).map_err(SwyError::Other)?;
                mail.import(&raw, &labels)
            })();
            let e = &mut self.entries[i];
            match step {
                Ok(dest) => {
                    e.status = MailStatus::Imported;
                    e.dest_id = Some(dest);
                    e.note = None;
                }
                // Our own speed policy refused it for longer than we wait: it was not sent.
                Err(err @ SwyError::Wait(..)) => {
                    e.status = MailStatus::Pending;
                    self.save(dir)?;
                    bail!("{err}");
                }
                // The rule or Google said no to this message: record it and go on.
                Err(SwyError::Blocked(_)) if e.status == MailStatus::Sending => {
                    self.save(dir)?;
                    bail!("Gmail import blocked or its response withheld. Check the Swytchcode audit and destination before retrying.");
                }
                Err(SwyError::Blocked(m)) => fail(e, &format!("blocked by a Swytchcode rule: {m}")),
                Err(SwyError::NeedsApproval(m)) => fail(e, &format!("needs approval: {m}")),
                Err(SwyError::Http(code, m)) if (400..500).contains(&code) && code != 429 => fail(e, &format!("Gmail said {code}: {m}")),
                Err(SwyError::Truncated) if e.status != MailStatus::Sending => fail(e, "too large for Swytchcode's response limit"),
                // Network, Swytchcode down, repeated 429: stop here, resume later.
                Err(err) => {
                    self.save(dir)?;
                    bail!("{err}");
                }
            }
            self.journal(dir, i)?;
            on_progress(&self.progress());
            since_save += 1;
            if since_save >= 200 {
                self.save(dir)?;
                since_save = 0;
            }
        }
        self.save(dir)
    }

    /// Check each imported message still exists in B.
    pub fn verify(&mut self, mail: &Mail, dir: &Path) -> Result<MailProgress> {
        let _lease = crate::lease::Lease::take_for(dir, "verifying imported mail")?;
        self.validate_accounts(mail)?;
        for e in self.entries.iter_mut().filter(|e| e.status == MailStatus::Imported) {
            let Some(id) = e.dest_id.clone() else { continue };
            if mail.exists_in_b(&id).map_err(|x| anyhow!("{x}"))? {
                e.status = MailStatus::Verified;
            } else {
                fail(e, "not found in the destination");
            }
        }
        self.save(dir)?;
        Ok(self.progress())
    }
}

fn fail(e: &mut MailEntry, why: &str) {
    e.status = MailStatus::Failed;
    e.note = Some(why.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    fn b64(s: &str) -> String {
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s)
    }

    #[test]
    fn finds_message_id_even_folded_and_refuses_unsafe_ones() {
        let raw = b64("From: a@x\r\nMessage-ID:\r\n <abc.123@mail.example>\r\nSubject: hi\r\n\r\nMessage-ID: <body@x>\r\n");
        assert_eq!(message_id(&raw).as_deref(), Some("abc.123@mail.example"));
        assert_eq!(message_id(&b64("Subject: none\r\n\r\nbody")), None);
        assert_eq!(message_id(&b64("Message-Id: <a\" OR x@y>\r\n\r\n")), None, "quotes and spaces can't reach a search");
    }

    #[test]
    fn progress_counts_imported_and_verified_as_done() {
        let mut j = MailJob::new(vec!["1".into(), "2".into(), "3".into()], "", "a@x", "b@x");
        j.entries[0].status = MailStatus::Imported;
        j.entries[1].status = MailStatus::Verified;
        j.entries[2].status = MailStatus::Failed;
        let p = j.progress();
        assert_eq!((p.total, p.done, p.verified, p.failed), (3, 2, 1, 1));
    }
}
