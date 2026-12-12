//! Which Swytchcode canonical method ids SwytchDrive calls.
//! The defaults follow Swytchcode's `<provider>.<resource>.<action>` pattern. Run
//! `swytchdrive methods` after `swy get google-drive` to check them; override any id in
//! `methods.toml` in the SwytchDrive config folder.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Methods {
    /// Provider slug used with `swy get` and `swy auth connect`.
    pub provider: String,
    pub about_get: String,
    pub files_list: String,
    pub files_get: String,
    pub files_create: String,
    pub files_copy: String,
    pub files_update: String,
    pub permissions_create: String,
    pub permissions_list: String,
    pub permissions_update: String,
}

impl Default for Methods {
    fn default() -> Self {
        let p = "google-drive";
        Methods {
            provider: p.into(),
            about_get: format!("{p}.about.get"),
            files_list: format!("{p}.files.list"),
            files_get: format!("{p}.files.get"),
            files_create: format!("{p}.files.create"),
            files_copy: format!("{p}.files.copy"),
            files_update: format!("{p}.files.update"),
            permissions_create: format!("{p}.permissions.create"),
            permissions_list: format!("{p}.permissions.list"),
            permissions_update: format!("{p}.permissions.update"),
        }
    }
}

impl Methods {
    pub fn load(path: &Path) -> Result<Self> {
        if path.exists() {
            Ok(toml::from_str(&std::fs::read_to_string(path)?)?)
        } else {
            Ok(Self::default())
        }
    }

    pub fn all(&self) -> Vec<&str> {
        vec![
            &self.about_get,
            &self.files_list,
            &self.files_get,
            &self.files_create,
            &self.files_copy,
            &self.files_update,
            &self.permissions_create,
            &self.permissions_list,
            &self.permissions_update,
        ]
    }

    /// Ids we need that `swy list methods` output does not mention.
    pub fn missing_from(&self, listing: &str) -> Vec<String> {
        self.all().into_iter().filter(|m| !listing.contains(*m)).map(String::from).collect()
    }
}
