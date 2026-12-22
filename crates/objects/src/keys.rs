//! Object keys are untrusted text. Map a source key to a destination key, or refuse it.

use anyhow::{ensure, Result};

/// S3's limit; also the safe floor for GCS (1024) and Azure Blob (1024).
pub const MAX_KEY_BYTES: usize = 1024;

/// A prefix the user typed: empty, or segments ending in `/`.
pub fn check_prefix(p: &str) -> Result<()> {
    if p.is_empty() {
        return Ok(());
    }
    ensure!(p.ends_with('/'), "prefix {p:?} must end with /");
    check_key(p.trim_end_matches('/'))
}

/// A key that is safe to write anywhere, including a local disk: no absolute paths, no `.` or `..`
/// segments, no empty segments, no backslashes, no control characters.
pub fn check_key(k: &str) -> Result<()> {
    ensure!(!k.is_empty() && k.len() <= MAX_KEY_BYTES, "object key is empty or longer than {MAX_KEY_BYTES} bytes");
    ensure!(!k.chars().any(|c| c.is_control() || c == '\\'), "object key {k:?} contains a control character or backslash");
    ensure!(!k.starts_with('/'), "object key {k:?} starts with /");
    ensure!(k.split('/').all(|s| !s.is_empty() && s != "." && s != ".."), "object key {k:?} has an empty, . or .. segment");
    Ok(())
}

/// What a plan takes: keys under one of `include` (none means all) and under none of `exclude`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude: Vec<String>,
}

impl Scope {
    pub fn is_all(&self) -> bool {
        self.include.is_empty() && self.exclude.is_empty()
    }

    pub fn check(&self) -> Result<()> {
        for p in self.include.iter().chain(&self.exclude) {
            ensure!(!p.is_empty(), "a prefix in the scope is empty");
            check_prefix(p)?;
        }
        Ok(())
    }

    pub fn takes(&self, key: &str) -> bool {
        let under = |p: &String| key.starts_with(p.as_str());
        (self.include.is_empty() || self.include.iter().any(under)) && !self.exclude.iter().any(under)
    }
}

/// `src_prefix + rest` becomes `dst_prefix + rest`. The result is checked again.
pub fn map_key(key: &str, src_prefix: &str, dst_prefix: &str) -> Result<String> {
    check_key(key)?;
    let rest = key.strip_prefix(src_prefix).filter(|r| !r.is_empty());
    let Some(rest) = rest else { anyhow::bail!("object key {key:?} is not under prefix {src_prefix:?}") };
    let out = format!("{dst_prefix}{rest}");
    check_key(&out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_rewritten_under_the_new_prefix() {
        assert_eq!(map_key("photos/2024/a.jpg", "photos/", "archive/photos/").unwrap(), "archive/photos/2024/a.jpg");
        assert_eq!(map_key("a.txt", "", "in/").unwrap(), "in/a.txt");
        assert_eq!(map_key("in/a.txt", "in/", "").unwrap(), "a.txt");
    }

    #[test]
    fn a_scope_takes_whole_folders_only() {
        let s = Scope { include: vec!["photos/".into(), "docs/".into()], exclude: vec!["photos/tmp/".into()] };
        s.check().unwrap();
        for (key, want) in [("photos/a", true), ("docs/b/c", true), ("photos/tmp/x", false), ("photos-old/a", false), ("music/a", false)] {
            assert_eq!(s.takes(key), want, "{key}");
        }
        assert!(Scope::default().takes("anything"));
        assert!(Scope { include: vec!["photos".into()], exclude: vec![] }.check().is_err());
        assert!(Scope { include: vec![], exclude: vec!["".into()] }.check().is_err());
    }

    #[test]
    fn hostile_keys_never_escape() {
        for bad in ["../etc/passwd", "a/../../b", "/abs", "a//b", "a/./b", "a\\b", "a\nb", "a\u{0}b", "", "dir/"] {
            assert!(map_key(bad, "", "x/").is_err(), "{bad:?}");
        }
        assert!(map_key(&"k".repeat(1020), "", "longer/").is_err(), "length checked after mapping");
        assert!(map_key("other/a", "photos/", "x/").is_err());
        assert!(map_key("photos/", "photos/", "x/").is_err(), "the prefix itself is not an object");
    }

    #[test]
    fn prefixes_must_be_clean_folders() {
        assert!(check_prefix("").is_ok());
        assert!(check_prefix("a/b/").is_ok());
        assert!(check_prefix("a/b").is_err());
        assert!(check_prefix("../").is_err());
        assert!(check_prefix("/").is_err());
    }
}
