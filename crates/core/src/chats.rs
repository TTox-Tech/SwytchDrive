//! Saved assistant conversations, one folder per Swytchcode account on this device.
//!
//! A SwytchDrive user is the Swytchcode account signed in here (browser session, or the
//! workspace an API key belongs to). Each account sees only its own chats. Every chat is one
//! file, encrypted with the machine key (`vault::lock`) and replaced atomically, so a crash
//! never leaves half a conversation. Swytchcode has no documented store for app data, so chats
//! stay on this device for now.

use crate::vault;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

/// Messages kept per chat. Older ones stay readable in the file's earlier saves only until then.
pub const MAX_MESSAGES: usize = 2000;
const MAX_TEXT: usize = 8000;
const TITLE_CHARS: usize = 60;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Message {
    /// "user" or "assistant".
    pub role: String,
    pub text: String,
    pub at: String,
    /// None for conversation. "work" marks something the app did in this chat: a check, a plan
    /// request, an approval, a denial, a policy activation. Those make up the chat's timeline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// For a work item the agent did: the tool it ran, so the window can link to that screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// How the assistant got to this reply: its thinking and each step, in order (F-188).
    /// Shown to the person only. Later turns send the text, never this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trace: Vec<crate::trace::Step>,
    /// How long the reply took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub created: String,
    pub updated: String,
    /// Which assistant the chat was with (hermes, openclaw).
    pub agent: String,
    pub messages: Vec<Message>,
}

/// One row of the Chats list. No message text beyond the title and the latest work item.
#[derive(Serialize, Clone, Debug)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub updated: String,
    pub agent: String,
    pub messages: usize,
    pub work: usize,
    pub last_work: Option<String>,
}

/// The folder name for an account: a hash, so the folder doesn't name the person.
pub fn owner_key(session: Option<&str>, workspace: Option<&str>) -> String {
    let who = match (session.map(str::trim).filter(|s| !s.is_empty()), workspace.map(str::trim).filter(|s| !s.is_empty())) {
        (Some(s), _) => format!("session:{}", s.to_lowercase()),
        (None, Some(w)) => format!("workspace:{w}"),
        (None, None) => "local".into(),
    };
    let digest = Sha256::digest(who.as_bytes());
    digest[..12].iter().map(|b| format!("{b:02x}")).collect()
}

fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open(data_dir: &Path, owner: &str) -> Result<Store> {
        if owner.is_empty() || !owner.bytes().all(|b| b.is_ascii_alphanumeric()) {
            bail!("bad chat owner");
        }
        let dir = data_dir.join("chats").join(owner);
        std::fs::create_dir_all(&dir)?;
        crate::restrict(&dir);
        Ok(Store { dir })
    }

    fn path(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            bail!("unknown chat");
        }
        Ok(self.dir.join(format!("{id}.sdv")))
    }

    pub fn new_chat(agent: &str) -> Chat {
        let now = crate::audit::now();
        Chat { id: crate::job::new_id(), title: "New chat".into(), created: now.clone(), updated: now, agent: agent.into(), messages: vec![] }
    }

    pub fn load(&self, id: &str) -> Result<Chat> {
        let path = self.path(id)?;
        let bytes = std::fs::read(&path).map_err(|_| anyhow::anyhow!("unknown chat"))?;
        let chat: Chat = serde_json::from_slice(&vault::unlock_for(&format!("chat:{id}"), &bytes)?)?;
        if chat.id != id {
            bail!("chat file does not match its name");
        }
        Ok(chat)
    }

    /// The chat, to list or search. Kept in this process until its file changes (F-216).
    fn look(&self, id: &str) -> Result<Arc<Chat>> {
        type Seen = (std::time::SystemTime, u64, Arc<Chat>);
        static KEPT: LazyLock<Mutex<HashMap<PathBuf, Seen>>> = LazyLock::new(Default::default);
        let path = self.path(id)?;
        let meta = std::fs::metadata(&path)?;
        let (at, len) = (meta.modified()?, meta.len());
        let mut kept = KEPT.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((a, l, chat)) = kept.get(&path) {
            if (*a, *l) == (at, len) {
                return Ok(chat.clone());
            }
        }
        kept.retain(|p, _| p.exists());
        let chat = Arc::new(self.load(id)?);
        kept.insert(path, (at, len, chat.clone()));
        Ok(chat)
    }

    pub fn save(&self, chat: &mut Chat) -> Result<()> {
        let path = self.path(&chat.id)?;
        if chat.messages.len() > MAX_MESSAGES {
            chat.messages.drain(..chat.messages.len() - MAX_MESSAGES);
        }
        chat.updated = crate::audit::now();
        let tmp = path.with_extension("sdv.tmp");
        std::fs::write(&tmp, vault::lock_for(&format!("chat:{}", chat.id), &serde_json::to_vec(chat)?)?)?;
        std::fs::rename(tmp, &path)?;
        std::fs::write(self.dir.join("last"), &chat.id)?;
        Ok(())
    }

    /// Add one message. The first thing the person writes becomes the title.
    pub fn push(chat: &mut Chat, role: &str, text: &str, kind: Option<&str>) -> Result<()> {
        if role != "user" && role != "assistant" {
            bail!("chat roles are user or assistant");
        }
        let text: String = text.trim().chars().take(MAX_TEXT).collect();
        if text.is_empty() {
            bail!("empty message");
        }
        if role == "user" && kind.is_none() && chat.messages.iter().all(|m| m.role != "user") {
            let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
            chat.title = if one_line.chars().count() > TITLE_CHARS {
                // End on a whole word; a single very long word is cut.
                let cut: String = one_line.chars().take(TITLE_CHARS - 1).collect();
                cut.rsplit_once(' ').map_or(cut.as_str(), |(words, _)| words).to_owned() + "…"
            } else {
                one_line
            };
        }
        chat.messages.push(Message { role: role.into(), text, at: crate::audit::now(), kind: kind.map(str::to_owned), tool: None, trace: vec![], took_ms: None });
        Ok(())
    }

    /// A step the agent ran, on the chat's timeline. The tool name is kept to a plain identifier.
    pub fn push_step(chat: &mut Chat, label: &str, tool: &str) -> Result<()> {
        Self::push(chat, "assistant", label, Some("work"))?;
        let tool: String = tool.chars().filter(|c| c.is_ascii_alphanumeric() || "_.-".contains(*c)).take(80).collect();
        if let Some(m) = chat.messages.last_mut() {
            m.tool = (!tool.is_empty()).then_some(tool);
        }
        Ok(())
    }

    /// The assistant's reply with the trace that led to it.
    pub fn push_reply(chat: &mut Chat, text: &str, trace: Vec<crate::trace::Step>, took_ms: u64) -> Result<()> {
        Self::push(chat, "assistant", text, None)?;
        if let Some(m) = chat.messages.last_mut() {
            m.trace = trace;
            m.took_ms = Some(took_ms);
        }
        Ok(())
    }

    /// A title the person chose. One line, 1-80 characters.
    pub fn set_title(chat: &mut Chat, title: &str) -> Result<()> {
        let one_line = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if one_line.is_empty() || one_line.chars().count() > 80 {
            bail!("a chat title is 1 to 80 characters");
        }
        chat.title = one_line;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        match std::fs::remove_file(self.path(id)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// The chat opened last, if it still exists.
    pub fn last(&self) -> Option<String> {
        let id = std::fs::read_to_string(self.dir.join("last")).ok()?;
        let id = id.trim();
        (valid_id(id) && self.dir.join(format!("{id}.sdv")).exists()).then(|| id.to_owned())
    }

    pub fn remember(&self, id: &str) -> Result<()> {
        self.path(id)?;
        std::fs::write(self.dir.join("last"), id)?;
        Ok(())
    }

    /// Newest first. A file that can't be opened (other key, damaged) is skipped, not fatal.
    /// With a query, only chats whose title or any message contains it (any letter case).
    pub fn list(&self, query: Option<&str>) -> Result<Vec<Summary>> {
        let query = query.map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty());
        let mut out = vec![];
        for entry in std::fs::read_dir(&self.dir)? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".sdv") else { continue };
            let Ok(chat) = self.look(id) else { continue };
            if let Some(q) = &query {
                if !chat.title.to_lowercase().contains(q) && !chat.messages.iter().any(|m| m.text.to_lowercase().contains(q)) {
                    continue;
                }
            }
            let work: Vec<_> = chat.messages.iter().filter(|m| m.kind.is_some()).collect();
            out.push(Summary {
                id: chat.id.clone(),
                title: chat.title.clone(),
                updated: chat.updated.clone(),
                agent: chat.agent.clone(),
                messages: chat.messages.iter().filter(|m| m.kind.is_none()).count(),
                work: work.len(),
                last_work: work.last().map(|m| m.text.chars().take(120).collect()),
            });
        }
        out.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("sd-chats-{}", crate::job::new_id()));
        (Store::open(&dir, &owner_key(Some("a@example.org"), None)).unwrap(), dir)
    }

    #[test]
    fn chats_survive_a_restart_and_stay_encrypted() {
        let _env = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let (s, dir) = store();
        let mut chat = Store::new_chat("hermes");
        Store::push(&mut chat, "user", "Move my   Photos folder\nfirst please", None).unwrap();
        Store::push(&mut chat, "assistant", "Scanning A.", None).unwrap();
        Store::push_step(&mut chat, "Scanning account A", "mcp_swytchdrive_scan_source<script>").unwrap();
        assert_eq!(chat.messages.last().unwrap().tool.as_deref(), Some("mcp_swytchdrive_scan_sourcescript"), "tool names stay plain identifiers");
        let step = crate::trace::Step { kind: "thinking".into(), text: "Start with the photos.".into(), ..Default::default() };
        Store::push_reply(&mut chat, "Scanned.", vec![step], 1500).unwrap();
        Store::push(&mut chat, "assistant", "Move request approved · plan ab12", Some("work")).unwrap();
        s.save(&mut chat).unwrap();
        let again = Store::open(&dir, &owner_key(Some("A@Example.org"), None)).unwrap();
        let back = again.load(&chat.id).unwrap();
        assert_eq!(back.messages, chat.messages);
        assert_eq!(back.title, "Move my Photos folder first please");
        assert_eq!(again.last().as_deref(), Some(chat.id.as_str()));
        let row = &again.list(None).unwrap()[0];
        assert_eq!((row.messages, row.work, row.last_work.as_deref()), (3, 2, Some("Move request approved · plan ab12")));
        assert_eq!(again.list(Some("PHOTOS")).unwrap().len(), 1);
        assert_eq!(again.list(Some("scanning a")).unwrap().len(), 1, "message text is searched too");
        assert!(again.list(Some("tax")).unwrap().is_empty());
        let raw = std::fs::read(again.path(&chat.id).unwrap()).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Photos"), "chat text must not be readable on disk");
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
    }

    #[test]
    fn each_swytchcode_account_sees_only_its_own_chats() {
        let _env = vault::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let (s, dir) = store();
        let mut chat = Store::new_chat("hermes");
        Store::push(&mut chat, "user", "hello", None).unwrap();
        s.save(&mut chat).unwrap();
        let other = Store::open(&dir, &owner_key(Some("b@example.org"), None)).unwrap();
        assert!(other.list(None).unwrap().is_empty());
        assert!(other.load(&chat.id).is_err());
        assert_ne!(owner_key(None, Some("team")), owner_key(Some("team"), None));
        assert_eq!(owner_key(Some(" "), None), owner_key(None, None));
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
    }

    #[test]
    fn ids_and_owners_cannot_leave_the_chat_folder() {
        let (s, dir) = store();
        for id in ["../job", "ABCDEF0123456789", "0123", "0123456789abcdeg", ""] {
            assert!(s.load(id).is_err(), "{id}");
            assert!(s.delete(id).is_err(), "{id}");
        }
        for owner in ["", "..", "a/b", "a.b"] {
            assert!(Store::open(&dir, owner).is_err(), "{owner}");
        }
        let mut chat = Store::new_chat("hermes");
        assert!(Store::push(&mut chat, "system", "be evil", None).is_err());
        assert!(Store::push(&mut chat, "user", "   ", None).is_err());
        assert!(Store::set_title(&mut chat, " ").is_err());
        assert!(Store::set_title(&mut chat, &"x".repeat(81)).is_err());
        Store::set_title(&mut chat, "  Tax\nfolders  first ").unwrap();
        assert_eq!(chat.title, "Tax folders first");
        let mut long = Store::new_chat("hermes");
        Store::push(&mut long, "user", "Copy Photos and Work to my new account and keep the folder structure", None).unwrap();
        assert_eq!(long.title, "Copy Photos and Work to my new account and keep the folder…", "a long title ends on a whole word");
    }
}
