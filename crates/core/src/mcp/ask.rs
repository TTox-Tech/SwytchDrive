//! The agent's form for the person, and the check that it asks for no secrets.
use super::*;

/// A short form the assistant shows above the chat box, to ask for setup it cannot find.
/// The person's answer comes back as their next chat message. Secrets are never asked here:
/// Google accounts connect through the browser, keys go in Settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AskRequest {
    pub question: String,
    pub fields: Vec<AskField>,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AskField {
    pub id: String,
    pub label: String,
    /// choice (pick one), multi (pick any), toggle (yes/no), text, email, or source_account /
    /// dest_account: the app's own account picker (use existing or set up new; type, then that
    /// provider's standard fields; Google connects through Google's sign-in, storage is saved as
    /// an endpoint file without keys).
    /// The app picks the control that fits: buttons for a few options, a list for many.
    pub kind: String,
    /// For an account field: the service the form opens on, if it is known.
    #[serde(default)]
    pub options: Vec<String>,
}

pub(super) const ASK_KINDS: [&str; 8] = ["choice", "multi", "toggle", "text", "email", "source_account", "dest_account", "endpoint_keys"];

pub(super) fn plain(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}

pub(super) const NO_SECRETS: &str = "Never ask for passwords, codes or keys in chat. For storage keys use one endpoint_keys field: the app saves them in the keychain and they never reach you.";

/// Letters from other alphabets that look like Latin ones, as the Latin ones: a Cyrillic "а" in
/// "pаssword" reads the same to a person (F-220).
pub(super) fn plain_letters(text: &str) -> String {
    const ALIKE: &[(&str, char)] = &[
        ("аАɑαΑàáâãäåāăą", 'a'), ("вьЬВΒ", 'b'), ("сϲСϹçćč", 'c'), ("ԁďđ", 'd'), ("еёЕΕèéêëēėęě", 'e'), ("ցğ", 'g'), ("һНΗ", 'h'),
        ("іїІΙìíîïīıιľł|", 'i'), ("јЈ", 'j'), ("кκКΚ", 'k'), ("ӏ", 'l'), ("мМΜ", 'm'), ("пηΝñńň", 'n'), ("оοσОΟòóôõöøō", 'o'),
        ("рρРΡ", 'p'), ("ԛ", 'q'), ("гř", 'r'), ("ѕЅśšş", 's'), ("тτТΤťţ", 't'), ("υսùúûüūů", 'u'), ("ѵν", 'v'), ("ѡωԝ", 'w'),
        ("хχХΧ", 'x'), ("уүУΥγýÿ", 'y'), ("ᴢΖžźż", 'z'),
    ];
    text.chars()
        .map(|c| {
            // Full-width and mathematical letters run in A-Z a-z order.
            let n = c as u32;
            let run = match n {
                0xFF21..=0xFF3A => Some((n - 0xFF21, b'a')),
                0xFF41..=0xFF5A => Some((n - 0xFF41, b'a')),
                0xFF10..=0xFF19 => Some((n - 0xFF10, b'0')),
                0x1D400..=0x1D6A3 => Some(((n - 0x1D400) % 26, b'a')),
                0x24B6..=0x24E9 => Some(((n - 0x24B6) % 26, b'a')),
                _ => None,
            };
            match run {
                Some((i, from)) => (from + i as u8) as char,
                None => ALIKE.iter().find(|(l, _)| l.contains(c)).map_or(c, |(_, latin)| *latin),
            }
        })
        .collect()
}

/// The form sits inside the trusted app, so a hijacked assistant could use it to phish. Catch
/// credential wording however it is spaced or spelled out. Answers go to the hosted model, so a
/// secret typed here would leave the machine.
pub(super) fn asks_for_secret(text: &str, label: bool) -> bool {
    let lower = plain_letters(text).to_lowercase();
    let joined: String = lower.chars().filter(|c| c.is_alphanumeric()).collect();
    const JOINED: [&str; 16] = ["password", "passwd", "passcode", "passphrase", "secret", "apikey", "token", "credential",
        "recoverycode", "backupcode", "onetimecode", "verificationcode", "securitycode", "authcode", "cardnumber", "privatekey"];
    const WORDS: [&str; 7] = ["pin", "otp", "2fa", "mfa", "totp", "cvv", "ssn"];
    JOINED.iter().any(|w| joined.contains(w))
        || lower.split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w) || (label && w == "key"))
}

impl AskRequest {
    pub(super) fn check(&self) -> Result<()> {
        let mut texts = std::iter::once(&self.question).chain(self.fields.iter().flat_map(|f| [&f.id, &f.label].into_iter().chain(&f.options)));
        ensure!(!texts.any(|s| s.chars().any(crate::hidden_char)), "Remove hidden or direction-changing characters.");
        ensure!(
            !asks_for_secret(&self.question, false)
                && !self.fields.iter().any(|f| asks_for_secret(&f.label, true) || f.options.iter().any(|o| asks_for_secret(o, false))),
            "{NO_SECRETS}"
        );
        ensure!(plain(&self.question, 200), "Ask one short question.");
        ensure!((1..=4).contains(&self.fields.len()), "Use 1 to 4 fields.");
        for f in &self.fields {
            ensure!(plain(&f.id, 32) && plain(&f.label, 80), "Each field needs a short id and label.");
            ensure!(ASK_KINDS.contains(&f.kind.as_str()), "Field kind must be one of {ASK_KINDS:?}.");
            if f.kind == "choice" || f.kind == "multi" {
                ensure!((2..=8).contains(&f.options.len()) && f.options.iter().all(|o| plain(o, 60)), "A choice needs 2 to 8 short options.");
            } else if f.kind == "endpoint_keys" {
                // The app draws the key card itself and saves the keys in the keychain; the
                // answer the agent gets says only that they were saved.
                ensure!(f.options.len() == 1 && plain(&f.options[0], 32), "endpoint_keys takes one option: the saved endpoint's name.");
            } else if f.kind == "source_account" || f.kind == "dest_account" {
                ensure!(f.options.len() <= 1 && f.options.iter().all(|o| service_ids().contains(&o.as_str())), "An account field takes at most one option: the service to open the form on, one of {:?}.", service_ids());
            } else {
                ensure!(f.options.is_empty(), "Only choice and multi have options.");
            }
            let l = f.label.to_lowercase();
            ensure!(!["password", "secret", "key", "token"].iter().any(|w| l.contains(w)), "{NO_SECRETS}");
        }
        for side in ["source_account", "dest_account", "endpoint_keys"] {
            ensure!(self.fields.iter().filter(|f| f.kind == side).count() <= 1, "Ask for each account at most once per form.");
        }
        Ok(())
    }

    pub fn load(dir: &Path) -> Result<Option<AskRequest>> {
        let Some(req) = crate::files::load_sealed::<AskRequest>(&dir.join(ASK), "agent-ask")? else { return Ok(None) };
        if expired(&req.at) {
            Self::clear(dir)?;
            return Ok(None);
        }
        req.check()?;
        Ok(Some(req))
    }

    pub fn clear(dir: &Path) -> Result<()> {
        crate::files::remove(&dir.join(ASK))
    }

    pub(super) fn save(&self, dir: &Path) -> Result<()> {
        self.check()?;
        crate::files::save_sealed(&dir.join(ASK), "agent-ask", self)
    }
}
