//! Keys pasted into the chat never reach the agent or the saved chat (gap SE-4). The person
//! gets the key card instead. A word goes when it has the shape of a key, or when it follows a
//! name like `client_secret=` or `password:`. When in doubt it is removed.

/// Replace key-shaped words with `[key removed]`. Returns the text and whether it changed.
pub fn redact(text: &str) -> (String, bool) {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut rest = text;
    // A PEM private key block, whole, wherever it sits.
    while let Some(start) = rest.find("-----BEGIN") {
        let (before, block) = rest.split_at(start);
        out.push_str(&words(before, &mut changed));
        let header_end = block[10..].find("-----").map(|i| 10 + i + 5).unwrap_or(block.len());
        if !block[..header_end].contains("PRIVATE KEY") {
            out.push_str(&block[..header_end]);
            rest = &block[header_end..];
            continue;
        }
        let end = block[header_end..]
            .find("-----END")
            .and_then(|i| block[header_end + i + 8..].find("-----").map(|j| header_end + i + 8 + j + 5))
            .unwrap_or(block.len());
        out.push_str("[key removed]");
        changed = true;
        rest = &block[end..];
    }
    out.push_str(&words(rest, &mut changed));
    (out, changed)
}

/// Shorten every email address in a text (`dana.example@site.com` becomes `da…e@site.com`).
/// Terminal output ends up in screenshots, scrollback and CI logs, so the CLI prints addresses
/// like this. It shows them in full only where the person decides or asked for a list of them.
pub fn short_addresses(text: &str) -> String {
    let part = |c: char| c.is_alphanumeric() || "@._%+-".contains(c);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(part) {
        out.push_str(&rest[..start]);
        let end = rest[start..].find(|c| !part(c)).map_or(rest.len(), |i| start + i);
        out.push_str(&short_address(&rest[start..end]));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn short_address(word: &str) -> String {
    let Some((name, domain)) = word.split_once('@').filter(|(n, d)| !n.is_empty() && d.trim_end_matches('.').contains('.')) else {
        return word.to_string();
    };
    let letters: Vec<char> = name.chars().collect();
    let shown = if letters.len() > 4 { format!("{}{}…{}", letters[0], letters[1], letters[letters.len() - 1]) } else { format!("{}…", letters[0]) };
    format!("{shown}@{domain}")
}

/// How the text joined a secret's name to the word after it.
#[derive(Clone, Copy, Default, PartialEq)]
enum Join {
    #[default]
    None,
    /// "the password is ..."
    Is,
    /// "password: ..." or "--password ..."
    Colon,
    /// "password = ..."
    Equals,
}

/// Reads a text word by word and remembers whether the last one named a secret.
#[derive(Default)]
struct Words {
    out: String,
    before: String,
    /// Some(is a password) when the last word named a secret.
    named: Option<bool>,
    join: Join,
    changed: bool,
}

impl Words {
    fn remove(&mut self) {
        self.out.push_str("[key removed]");
        self.changed = true;
        self.named = None;
        self.before.clear();
    }

    fn word(&mut self, w: &str) {
        if w.is_empty() {
            return;
        }
        let join = self.join;
        if self.named.is_some() && w.bytes().all(|b| b == b'=') {
            self.join = Join::Equals;
            return self.out.push_str(w);
        }
        if self.named.is_some() && join == Join::None && w.eq_ignore_ascii_case("is") {
            self.join = Join::Is;
            return self.out.push_str(w);
        }
        let after_name = self.named.is_some_and(|password| match join {
            Join::None => false,
            Join::Is => w.len() >= 6 && random(w),
            Join::Colon => (password && w.len() >= 4) || (w.len() >= 8 && random(w)),
            Join::Equals => w.len() >= 4,
        });
        if after_name || key_like(w) {
            return self.remove();
        }
        // The person's id stays, the secret half of a Telegram bot token goes.
        if join == Join::Colon && w.len() == 35 && self.before.len() >= 8 && self.before.bytes().all(|b| b.is_ascii_digit()) {
            return self.remove();
        }
        self.join = Join::None;
        if let Some((name, value)) = w.split_once('=') {
            self.named = names_secret(&self.before, name);
            if value.is_empty() {
                self.join = Join::Equals;
            } else if key_like(value) || (self.named.is_some() && value.len() >= 4) {
                self.out.push_str(name);
                self.out.push('=');
                return self.remove();
            } else {
                self.named = None;
            }
        } else {
            self.named = names_secret(&self.before, w);
            if self.named.is_some() && w.starts_with("--") {
                self.join = Join::Colon;
            }
        }
        self.out.push_str(w);
        self.before = w.to_owned();
    }

    fn gap(&mut self, c: char) {
        self.out.push(c);
        if c == ':' {
            if self.join != Join::Equals {
                self.join = Join::Colon;
            }
        } else if !c.is_whitespace() && !"\"'`*".contains(c) {
            self.named = None;
            self.join = Join::None;
            self.before.clear();
        }
    }
}

fn words(text: &str, changed: &mut bool) -> String {
    let mut words = Words::default();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || "/+=_-.%".contains(c) {
            word.push(c);
        } else {
            words.word(&std::mem::take(&mut word));
            words.gap(c);
        }
    }
    words.word(&word);
    *changed |= words.changed;
    words.out
}

/// Whether `name` ("AWS_SECRET_ACCESS_KEY", "client_secret", "sig", or "key" after "api") names a
/// secret, and if so whether it is a password.
fn names_secret(before: &str, name: &str) -> Option<bool> {
    let flat = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let n = flat(name);
    if ["password", "passwd", "passphrase", "passcode"].iter().any(|p| n.ends_with(p)) || n == "pwd" {
        return Some(true);
    }
    let named = ["secret", "token", "apikey", "accesskey", "accesskeyid", "accountkey", "privatekey", "secretkey", "credential"].iter().any(|p| n.ends_with(p))
        || n == "sig"
        || (n == "key" && ["api", "access", "secret", "account", "private", "storage"].contains(&flat(before).as_str()));
    named.then_some(false)
}

/// Not a plain word: a digit, or capitals after the first letter mixed with small letters.
fn random(w: &str) -> bool {
    w.bytes().any(|b| b.is_ascii_digit()) || (w.bytes().skip(1).any(|b| b.is_ascii_uppercase()) && w.bytes().any(|b| b.is_ascii_lowercase()))
}

fn key_like(w: &str) -> bool {
    let w = w.trim_end_matches('.');
    let rest_ok = |p: &str, min: usize| w.strip_prefix(p).is_some_and(|r| r.len() >= min && r.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)));
    // AWS access key ids (user, temporary, role, group...).
    let aws_id = w.len() == 20
        && ["AKIA", "ASIA", "AGPA", "AIDA", "AROA", "ANPA", "ANVA", "AIPA"].iter().any(|p| w.starts_with(p))
        && w.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    // AWS secret access keys: 40 base64 characters mixing cases and digits.
    let aws_secret = w.len() == 40
        && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'/' || b == b'+')
        && w.bytes().any(|b| b.is_ascii_lowercase())
        && w.bytes().any(|b| b.is_ascii_uppercase())
        && w.bytes().any(|b| b.is_ascii_digit() || b == b'/' || b == b'+');
    // Azure storage account keys: 64 bytes in base64.
    let azure = w.len() == 88 && w.ends_with("==") && w[..86].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'/' || b == b'+');
    let jwt = w.starts_with("eyJ") && w.split('.').count() == 3 && w.split('.').all(|p| p.len() >= 10);
    // Google access and refresh tokens.
    let google = (w.starts_with("ya29.") && w.len() >= 30) || (w.starts_with("1//0") && w.len() >= 40) || rest_ok("GOCSPX-", 20);
    let tokens = rest_ok("sk-", 20)
        || rest_ok("dtn_", 20)
        || rest_ok("sk_live_", 20)
        || rest_ok("rk_live_", 20)
        || rest_ok("ghs_", 30)
        || rest_ok("ghu_", 30)
        || rest_ok("npm_", 30)
        || rest_ok("ghp_", 30)
        || rest_ok("gho_", 30)
        || rest_ok("github_pat_", 30)
        || rest_ok("glpat-", 20)
        || rest_ok("xoxb-", 20)
        || rest_ok("xoxp-", 20)
        || (w.len() == 39 && rest_ok("AIza", 35));
    aws_id || aws_secret || azure || jwt || google || tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_shortened_wherever_they_stand_in_a_text() {
        assert_eq!(short_addresses("you typed dana.example@site.com but signed in as omar@old.example."), "you typed da…e@site.com but signed in as o…@old.example.");
        assert_eq!(short_addresses("A  a@example.com  ->  B  (jörgen@example.com)"), "A  a…@example.com  ->  B  (jö…n@example.com)");
        for same in ["", "no address here", "50% @ night", "@handle", "user@host", "E-109: 3 of 4 files, 1.5 GB"] {
            assert_eq!(short_addresses(same), same);
        }
    }

    #[test]
    fn key_shapes_are_removed_and_normal_text_stays() {
        let (t, c) = redact("Use AKIAIOSFODNN7EXAMPLE with wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY, region eu-west-1.");
        assert!(c);
        assert_eq!(t, "Use [key removed] with [key removed], region eu-west-1.");
        for kept in [
            "Move Photos/2024 to backup-r2, please. Plan 3f9a1c0d2b4e6f80.",
            "spec 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            "my email is a@example.com and the bucket is my-archive-2024",
            "-----BEGIN CERTIFICATE----- is fine to mention",
            "The secret is out: copy the Secret folder, not the tokens list. Token: please make one.",
            "Set max_tokens=4000 and page=2, the password is wrong, 100% done at 12:30",
            "Copy Secrets: Finance2024 and keep dates=yes",
        ] {
            assert_eq!(redact(kept), (kept.to_string(), false), "{kept}");
        }
        for token in ["sk-proj-abcdefghijklmnopqrstuvwx", "ghp_abcdefghijklmnopqrstuvwxyz0123456789", "dtn_0123456789abcdef0123456789abcdef", "AIzaSyA1234567890abcdefghijklmnopqrstuvw"] {
            assert_eq!(redact(&format!("token: {token}")).0, "token: [key removed]", "{token}");
        }
    }

    #[test]
    fn secrets_go_by_name_and_by_shape() {
        let azure = format!("{}==", "aB3/".repeat(22).get(..86).unwrap());
        let (jwt, bot) = ("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.dozjgNryP4J3jVmN", "AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw1");
        for (text, want) in [
            ("use ya29.a0AfH6SMBx7yQz_abcDEF123456789 now".to_string(), "use [key removed] now"),
            (format!("jwt {jwt}"), "jwt [key removed]"),
            (format!("bot 123456789:{bot}"), "bot 123456789:[key removed]"),
            (azure.clone(), "[key removed]"),
            (format!("AccountName=store;AccountKey={azure};x"), "AccountName=store;AccountKey=[key removed];x"),
            ("https://x.blob.core.windows.net/c?sv=2024-01-01&sig=ab%2Fcd%3D&se=1".into(), "https://x.blob.core.windows.net/c?sv=2024-01-01&sig=[key removed]&se=1"),
            ("AWS_SECRET_ACCESS_KEY=shortened".into(), "AWS_SECRET_ACCESS_KEY=[key removed]"),
            ("R2_KEY=AKIAIOSFODNN7EXAMPLE".into(), "R2_KEY=[key removed]"),
            (r#"{"client_secret": "abcd1234efgh"}"#.into(), r#"{"client_secret": "[key removed]"}"#),
            ("password: hunter".into(), "password: [key removed]"),
            ("my password is hunter2".into(), "my password is [key removed]"),
            ("api key = abcdefgh".into(), "api key = [key removed]"),
            ("run it with --token abcd1234".into(), "run it with --token [key removed]"),
        ] {
            assert_eq!(redact(&text), (want.to_string(), true), "{text}");
        }
    }

    #[test]
    fn a_pasted_private_key_goes_whole() {
        let pem = "here:\n-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END OPENSSH PRIVATE KEY-----\nthanks";
        assert_eq!(redact(pem), ("here:\n[key removed]\nthanks".to_string(), true));
        let cut = "-----BEGIN RSA PRIVATE KEY-----\nMIIEpAIBAAKCAQEA";
        assert_eq!(redact(cut).0, "[key removed]");
    }
}
