//! Keys pasted into the chat never reach the agent or the saved chat (gap SE-4). The person
//! gets the key card instead. Matching is by shape, so it errs towards removing.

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

fn words(text: &str, changed: &mut bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |w: &mut String, out: &mut String, changed: &mut bool| {
        if key_like(w) {
            out.push_str("[key removed]");
            *changed = true;
        } else {
            out.push_str(w);
        }
        w.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || "/+=_-.".contains(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out, changed);
            out.push(c);
        }
    }
    flush(&mut word, &mut out, changed);
    out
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
    let tokens = rest_ok("sk-", 20)
        || rest_ok("ghp_", 30)
        || rest_ok("gho_", 30)
        || rest_ok("github_pat_", 30)
        || rest_ok("glpat-", 20)
        || rest_ok("xoxb-", 20)
        || rest_ok("xoxp-", 20)
        || (w.len() == 39 && rest_ok("AIza", 35));
    aws_id || aws_secret || tokens
}

#[cfg(test)]
mod tests {
    use super::*;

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
        ] {
            assert_eq!(redact(kept), (kept.to_string(), false), "{kept}");
        }
        for token in ["sk-proj-abcdefghijklmnopqrstuvwx", "ghp_abcdefghijklmnopqrstuvwxyz0123456789", "AIzaSyA1234567890abcdefghijklmnopqrstuvw"] {
            assert_eq!(redact(&format!("token: {token}")).0, "token: [key removed]", "{token}");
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
