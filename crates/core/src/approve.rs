//! Free human approval for a move: Approve or Deny on your phone, through your own Telegram bot.
//!
//! Swytchcode's built-in approvals need its Business plan. This gives the same guarantee for free,
//! with Swytchcode still doing the enforcing: no file in the plan is writable (the
//! `sd-only-planned-files` list stays empty) until a tap on Approve opens it for that one run.
//!
//! * The bot token and the bound chat are vault secrets, never in config or logs.
//! * The chat is bound once with a one-time code shown on this computer, so a stranger who
//!   finds the bot cannot become the approver.
//! * Each request carries a random nonce and the plan's fingerprint; a tap counts only if it
//!   comes from the bound chat, for that nonce, before the deadline.
//! * Use a bot made only for this. Another program reading the same bot's updates (a Hermes
//!   Telegram gateway, say) would take the taps before we see them.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

const TOKEN: &str = "telegram-bot";
const CHAT: &str = "telegram-chat";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Approved,
    Denied,
    Expired,
}

pub struct Telegram {
    token: String,
    chat: i64,
}

/// Telegram's API, or a local stand-in for tests (`SWYTCHDRIVE_TELEGRAM_API`, loopback only).
fn api_base() -> Result<String> {
    match std::env::var("SWYTCHDRIVE_TELEGRAM_API") {
        Ok(u) if u.starts_with("http://127.0.0.1:") => Ok(u),
        Ok(u) => bail!("SWYTCHDRIVE_TELEGRAM_API may only point at http://127.0.0.1 (tests); got {u}"),
        Err(_) => Ok("https://api.telegram.org".into()),
    }
}

fn call(token: &str, method: &str, body: Value, wait: Duration) -> Result<Value> {
    let url = format!("{}/bot{token}/{method}", api_base()?);
    // An error status is read below: Telegram says why in the body.
    let agent = crate::tls::agent().timeout_global(Some(wait + Duration::from_secs(10))).http_status_as_error(false).build().new_agent();
    // Never let the token reach an error message: ureq errors include the URL.
    let mut resp = agent.post(&url).send_json(body).map_err(|_| anyhow!("Telegram {method}: no connection"))?;
    let code = resp.status().as_u16();
    let answer = resp.body_mut().read_json::<Value>();
    if code >= 400 {
        let v = answer.unwrap_or(Value::Null);
        bail!("Telegram {method}: HTTP {code} {}", v["description"].as_str().unwrap_or(""));
    }
    let v = answer.map_err(|_| anyhow!("Telegram {method}: unreadable answer"))?;
    if v["ok"].as_bool() != Some(true) {
        bail!("Telegram {method}: {}", v["description"].as_str().unwrap_or("refused"));
    }
    Ok(v["result"].clone())
}

fn random_hex(n: usize) -> String {
    use rand_core::RngCore;
    let mut b = vec![0u8; n];
    rand_core::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Updates after `offset`, waiting up to `wait` for the first. Returns them and the next offset.
fn updates(token: &str, offset: i64, wait: Duration) -> Result<(Vec<Value>, i64)> {
    let r = call(
        token,
        "getUpdates",
        json!({ "offset": offset, "timeout": wait.as_secs(), "allowed_updates": ["message", "callback_query"] }),
        wait,
    )?;
    let list = r.as_array().cloned().unwrap_or_default();
    let next = list.iter().filter_map(|u| u["update_id"].as_i64()).max().map_or(offset, |m| m + 1);
    Ok((list, next))
}

impl Telegram {
    /// The configured approver, if approvals are set up.
    pub fn load() -> Result<Option<Telegram>> {
        let (Some(token), Some(chat)) = (crate::vault::secret_get(TOKEN)?, crate::vault::secret_get(CHAT)?) else {
            return Ok(None);
        };
        Ok(Some(Telegram { token, chat: chat.parse().context("bad saved chat id")? }))
    }

    /// Bind the bot to your chat. `show` gets the line to send to the bot; then this waits up to
    /// five minutes for exactly that message.
    pub fn bind(token: &str, show: impl FnOnce(&str)) -> Result<Telegram> {
        let me = call(token, "getMe", json!({}), Duration::ZERO)?;
        let code = random_hex(4);
        show(&format!("Open @{} in Telegram and send:  /start {code}", me["username"].as_str().unwrap_or("your bot")));
        let deadline = Instant::now() + Duration::from_secs(300);
        let mut offset = 0;
        while Instant::now() < deadline {
            let (list, next) = updates(token, offset, Duration::from_secs(25))?;
            offset = next;
            for u in list {
                let m = &u["message"];
                if m["chat"]["type"] == "private" && m["text"].as_str().map(str::trim) == Some(&format!("/start {code}")) {
                    let chat = m["chat"]["id"].as_i64().ok_or_else(|| anyhow!("no chat id"))?;
                    // Mark the updates read so a later bind or ask starts clean.
                    let _ = updates(token, offset, Duration::ZERO);
                    crate::vault::secret_set(TOKEN, token)?;
                    crate::vault::secret_set(CHAT, &chat.to_string())?;
                    let t = Telegram { token: token.into(), chat };
                    t.send("SwytchDrive will ask here before it moves anything.")?;
                    return Ok(t);
                }
            }
        }
        bail!("no `/start {code}` arrived in five minutes; run it again")
    }

    pub fn forget() -> Result<()> {
        crate::vault::secret_delete(TOKEN)?;
        crate::vault::secret_delete(CHAT)
    }

    fn send(&self, text: &str) -> Result<Value> {
        call(&self.token, "sendMessage", json!({ "chat_id": self.chat, "text": text }), Duration::ZERO)
    }

    /// Ask, and wait up to `ttl` for a tap from the bound chat.
    pub fn ask(&self, summary: &str, fingerprint: &str, ttl: Duration) -> Result<Decision> {
        // Skip anything that piled up before this request.
        let (_, mut offset) = updates(&self.token, -1, Duration::ZERO)?;
        let nonce = random_hex(12);
        let text = format!("{summary}\n\nPlan fingerprint: {fingerprint}\nThis request expires in {} min.", ttl.as_secs() / 60);
        let msg = call(
            &self.token,
            "sendMessage",
            json!({
                "chat_id": self.chat,
                "text": text,
                "reply_markup": { "inline_keyboard": [[
                    { "text": "Approve", "callback_data": format!("ok:{nonce}") },
                    { "text": "Deny", "callback_data": format!("no:{nonce}") }
                ]]}
            }),
            Duration::ZERO,
        )?;
        let msg_id = msg["message_id"].clone();
        let deadline = Instant::now() + ttl;
        let decision = loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break Decision::Expired;
            }
            let (list, next) = updates(&self.token, offset, left.min(Duration::from_secs(25)))?;
            offset = next;
            let tap = list.iter().map(|u| &u["callback_query"]).find_map(|q| answer(q, self.chat, &nonce).map(|d| (q, d)));
            if let Some((q, d)) = tap {
                let _ = call(&self.token, "answerCallbackQuery", json!({ "callback_query_id": q["id"] }), Duration::ZERO);
                break d;
            }
        };
        let _ = updates(&self.token, offset, Duration::ZERO);
        let word = match decision {
            Decision::Approved => "Approved",
            Decision::Denied => "Denied",
            Decision::Expired => "Expired, nothing was moved",
        };
        let _ = call(
            &self.token,
            "editMessageText",
            json!({ "chat_id": self.chat, "message_id": msg_id, "text": format!("{text}\n\n{word}.") }),
            Duration::ZERO,
        );
        Ok(decision)
    }
}

/// A tap counts only from the bound chat and for this request's nonce.
fn answer(q: &Value, chat: i64, nonce: &str) -> Option<Decision> {
    if q["from"]["id"].as_i64() != Some(chat) {
        return None;
    }
    match q["data"].as_str()?.split_once(':')? {
        ("ok", n) if n == nonce => Some(Decision::Approved),
        ("no", n) if n == nonce => Some(Decision::Denied),
        _ => None,
    }
}

/// What the approver reads, on the card and on Telegram: the method, how much, and both accounts.
pub fn describe(job: &crate::job::Job) -> String {
    let p = job.progress();
    let owned = job.entries.iter().filter(|e| e.action == crate::plan::Action::Transfer).count() as u64;
    let rest = (p.total as u64).saturating_sub(owned);
    let what = match (owned, rest) {
        (0, n) => format!("Copy {n} items"),
        (t, 0) => format!("Transfer ownership of {t} items"),
        (t, n) => format!("Transfer ownership of {t} items and copy {n} items"),
    };
    let (_, bytes) = crate::agent_guard::left(job);
    format!("{what} ({} left, {}) from {} to {}.", p.total - p.done, crate::human_bytes(bytes), job.source_email, job.dest_email)
}

/// What the approver signs off on: this job, this destination, exactly these files.
pub fn fingerprint(job: &crate::job::Job) -> String {
    // Bind immutable scope, excluding retry counters and progress.
    let mut h = Sha256::new();
    h.update(serde_json::to_vec(&(&job.id, &job.source_email, &job.dest_email, &job.rule_revision)).unwrap());
    // Plans from a spec also bind the spec, so an edited spec needs a new Approve. Plans
    // without one keep the fingerprint they always had.
    if let Some(spec) = &job.spec {
        h.update(spec.as_bytes());
    }
    for entry in &job.entries {
        h.update(serde_json::to_vec(&(&entry.item, &entry.path, &entry.action)).unwrap());
    }
    h.finalize()[..8].iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_changes_with_source_and_rule_revision() {
        let plan = crate::plan::Plan::build(&[], &[], crate::plan::Mode::Copy);
        let mut job = crate::job::Job::new(&plan, "a", "b");
        let old = fingerprint(&job);
        job.source_email = "other".into();
        assert_ne!(old, fingerprint(&job));
        job.source_email = "a".into();
        job.rule_revision = "next".into();
        assert_ne!(old, fingerprint(&job));
    }

    #[test]
    fn approval_binds_the_spec_and_leaves_plans_without_one_as_they_were() {
        let plan = crate::plan::Plan::build(&[], &[], crate::plan::Mode::Copy);
        let mut job = crate::job::Job::new(&plan, "a", "b");
        let without = fingerprint(&job);
        let mut h = Sha256::new();
        h.update(serde_json::to_vec(&(&job.id, &job.source_email, &job.dest_email, &job.rule_revision)).unwrap());
        assert_eq!(without, h.finalize()[..8].iter().map(|b| format!("{b:02x}")).collect::<String>(), "old approvals still match");
        job.spec = Some("1".repeat(64));
        let one = fingerprint(&job);
        job.spec = Some("2".repeat(64));
        assert!(one != without && one != fingerprint(&job));
    }

    #[test]
    fn only_the_bound_chat_answering_this_request_counts() {
        let q = |from: i64, data: &str| json!({ "from": { "id": from }, "data": data });
        assert_eq!(answer(&q(42, "ok:abc"), 42, "abc"), Some(Decision::Approved));
        assert_eq!(answer(&q(42, "no:abc"), 42, "abc"), Some(Decision::Denied));
        assert_eq!(answer(&q(666, "ok:abc"), 42, "abc"), None, "stranger");
        assert_eq!(answer(&q(42, "ok:old"), 42, "abc"), None, "earlier request");
        assert_eq!(answer(&q(42, "okabc"), 42, "abc"), None);
        assert_eq!(answer(&json!({}), 42, "abc"), None);
    }
}
