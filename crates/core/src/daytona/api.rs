//! The Daytona calls a migration makes, and nothing else: list and import on the new platform
//! (v2), and one read per sandbox on the old one (v0). There is no delete here.
//!
//! The key goes straight from the keychain to Daytona over TLS. Swytchcode never sees it.

use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{de::DeserializeOwned, de::IgnoredAny, Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const V2: &str = "https://api.daytona.com";
const V0: &str = "https://app.daytona.io/api";
/// A local stand-in for both, for the tests. Anything that is not this computer is refused, so
/// the setting cannot send the key somewhere else.
pub const URL_ENV: &str = "SWYTCHDRIVE_DAYTONA_URL";
pub const PAGE: u32 = 200;
const KEY: &str = "daytona-key";
const KEY_ENV: &str = "DAYTONA_API_KEY";
const TRIES: u32 = 6;

/// A sandbox as Daytona's migration list shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct V0Sandbox {
    pub v0_id: String,
    pub name: String,
    pub status: String,
    pub class: String,
    pub importable: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub cpu: u64,
    pub memory_gib: u64,
    pub disk_gib: u64,
    #[serde(default)]
    pub imported_sandbox_id: Option<String>,
    #[serde(default)]
    pub last_backup_at: Option<String>,
}

/// What the plan needs from the v0 sandbox itself. The answer also holds the values of the
/// environment variables and may hold a proxy password; those are dropped while it is read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub env_names: BTreeSet<String>,
    pub user: String,
    pub volume_paths: BTreeSet<String>,
    pub block_all: bool,
    pub cidrs: BTreeSet<String>,
    pub domains: BTreeSet<String>,
    pub proxy: bool,
    pub auto_stop_min: Option<u64>,
    /// Minutes after a stop; 0 deletes at once. None when it is off.
    pub auto_delete_min: Option<u64>,
}

impl Settings {
    pub fn restricted(&self) -> bool {
        self.block_all || !self.cidrs.is_empty() || !self.domains.is_empty()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawV0 {
    env: BTreeMap<String, IgnoredAny>,
    user: String,
    #[serde(default)]
    volumes: Option<Vec<RawVolume>>,
    network_block_all: bool,
    #[serde(default)]
    network_allow_list: Option<String>,
    #[serde(default)]
    domain_allow_list: Option<String>,
    #[serde(default)]
    outbound_proxy_url: Option<IgnoredAny>,
    #[serde(default)]
    auto_stop_interval: Option<f64>,
    #[serde(default)]
    auto_delete_interval: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawVolume {
    mount_path: String,
}

impl From<RawV0> for Settings {
    fn from(r: RawV0) -> Settings {
        let list = |s: Option<String>| s.unwrap_or_default().split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_lowercase).collect();
        let minutes = |m: Option<f64>| m.filter(|m| *m >= 0.0).map(|m| m as u64);
        Settings {
            env_names: r.env.into_keys().collect(),
            user: r.user,
            volume_paths: r.volumes.unwrap_or_default().into_iter().map(|v| v.mount_path).collect(),
            block_all: r.network_block_all,
            cidrs: list(r.network_allow_list),
            domains: list(r.domain_allow_list),
            proxy: r.outbound_proxy_url.is_some(),
            auto_stop_min: minutes(r.auto_stop_interval),
            auto_delete_min: minutes(r.auto_delete_interval),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Imported {
    pub sandbox_id: String,
    pub existing: bool,
    pub v0_labeled: bool,
    pub warnings: Vec<String>,
    pub secret_env_vars: Vec<String>,
}

/// The new sandbox, as far as the check reads it.
#[derive(Debug, Clone, Deserialize)]
pub struct Sandbox {
    pub status: String,
    pub cores_max: f64,
    pub memory_mib: u64,
    #[serde(default)]
    pub memory_max_mib: Option<u64>,
    pub disk_mib: u64,
    #[serde(default)]
    pub disk_max_mib: Option<u64>,
    #[serde(default)]
    pub labels: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub error: Option<Value>,
    #[serde(default)]
    pub imported_from: Option<ImportedFrom>,
    #[serde(default)]
    pub lifecycle_policy: Option<Lifecycle>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportedFrom {
    pub platform: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Lifecycle {
    #[serde(default)]
    pub idle_expiry_seconds: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Rules {
    pub block_all: bool,
    pub allow_cidrs: Vec<String>,
    #[serde(default)]
    pub allow_domains: Option<Vec<String>>,
}

/// Why a call failed, as far as the import has to treat it differently.
#[derive(Debug)]
pub enum Failure {
    /// Only this sandbox is affected; the import goes on with the next one.
    Item(anyhow::Error),
    /// The key, the plan or the service: every other sandbox would fail the same way.
    All(anyhow::Error),
}

impl From<Failure> for anyhow::Error {
    fn from(f: Failure) -> Self {
        match f {
            Failure::Item(e) | Failure::All(e) => e,
        }
    }
}

pub struct Client {
    http: ureq::Agent,
    v2: String,
    v0: String,
    bearer: zeroize::Zeroizing<String>,
    /// Set by Ctrl-C: waits end early.
    pub stop: std::sync::Arc<AtomicBool>,
}

/// The saved key, or DAYTONA_API_KEY.
fn key() -> Result<String> {
    crate::vault::secret_get(KEY)?
        .or_else(|| std::env::var(KEY_ENV).ok())
        .map(|k| k.trim().to_owned())
        .filter(|k| !k.is_empty())
        .context("No Daytona key is saved. Save one with: swytchdrive daytona key")
}

pub fn save_key(key: &str) -> Result<()> {
    ensure!((16..=512).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic()), "This does not look like a Daytona API key.");
    crate::vault::secret_set(KEY, key)
}

pub fn forget_key() -> Result<()> {
    crate::vault::secret_delete(KEY)
}

/// Ids go into addresses and policy lists.
pub fn plain_id(id: &str) -> bool {
    (1..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn local_url(url: &str) -> Result<String> {
    let u = url::Url::parse(url).context(URL_ENV)?;
    ensure!(u.scheme() == "http" && u.host_str() == Some("127.0.0.1"), "{URL_ENV} may only name this computer (http://127.0.0.1:<port>)");
    Ok(url.trim_end_matches('/').to_owned())
}

impl Client {
    pub fn open(stop: std::sync::Arc<AtomicBool>) -> Result<Client> {
        let key = key()?;
        match std::env::var(URL_ENV) {
            Ok(url) => {
                let url = local_url(&url)?;
                Ok(Client::new(&url, &format!("{url}/v0"), &key, stop))
            }
            Err(_) => Ok(Client::new(V2, V0, &key, stop)),
        }
    }

    pub(crate) fn new(v2: &str, v0: &str, key: &str, stop: std::sync::Arc<AtomicBool>) -> Client {
        // No redirects: the key is only for these two addresses.
        let http = crate::tls::agent()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .into();
        Client { http, v2: v2.into(), v0: v0.into(), bearer: zeroize::Zeroizing::new(format!("Bearer {key}")), stop }
    }

    /// Wait, unless the person stops the import.
    fn pause(&self, seconds: u64) -> Result<(), Failure> {
        for _ in 0..seconds * 5 {
            if self.stop.load(Ordering::SeqCst) {
                return Err(Failure::All(anyhow!(super::STOPPED)));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    /// One call, repeated when Daytona says to wait or the connection breaks. Every call here can
    /// be repeated safely: without `force`, a second import answers with the first one's sandbox.
    fn call<T: DeserializeOwned>(&self, url: &str, post: Option<Value>) -> Result<T, Failure> {
        let mut last = anyhow!("no answer");
        for attempt in 0..TRIES {
            let sent = match &post {
                Some(body) => self.http.post(url).header("Authorization", self.bearer.as_str()).send_json(body),
                None => self.http.get(url).header("Authorization", self.bearer.as_str()).call(),
            };
            let backoff = 1u64 << attempt;
            let mut answer = match sent {
                Ok(a) => a,
                Err(e) => {
                    last = anyhow!("Daytona did not answer: {e}");
                    self.pause(backoff)?;
                    continue;
                }
            };
            let status = answer.status().as_u16();
            let header_wait = answer.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
            let text = match answer.body_mut().read_to_string() {
                Ok(t) => t,
                Err(e) => {
                    last = anyhow!("Daytona's answer broke off: {e}");
                    self.pause(backoff)?;
                    continue;
                }
            };
            if (200..300).contains(&status) {
                // serde's message can quote the answer, so only the place is kept.
                return serde_json::from_str(&text)
                    .map_err(|e| Failure::All(anyhow!("Daytona's answer does not have the expected form (line {}, column {})", e.line(), e.column())));
            }
            let body: Value = serde_json::from_str(&text).unwrap_or_default();
            let word = |k: &str| body[k].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(300).collect::<String>();
            let code = word("code");
            last = anyhow!("Daytona HTTP {status}: {code} {}", word("message"));
            match status {
                429 if code == "LIMIT_EXCEEDED" => return Err(Failure::All(last)),
                429 | 500 | 502 | 503 | 504 => {
                    let wait = body["retry_after_seconds"].as_u64().or(header_wait).unwrap_or(backoff);
                    self.pause(wait.clamp(1, 300))?;
                }
                400 | 404 | 409 => return Err(Failure::Item(last)),
                _ => return Err(Failure::All(last)),
            }
        }
        Err(Failure::All(last))
    }

    /// Every v0 sandbox of the organization. Only a missing cursor ends the list.
    pub fn list(&self) -> Result<Vec<V0Sandbox>> {
        #[derive(Deserialize)]
        struct Page {
            sandboxes: Vec<V0Sandbox>,
            #[serde(default)]
            next_cursor: Option<String>,
        }
        let (mut out, mut cursor, mut seen) = (vec![], None::<String>, BTreeSet::new());
        loop {
            let mut url = url::Url::parse(&format!("{}/migration/v0/sandboxes", self.v2))?;
            url.query_pairs_mut().append_pair("limit", &PAGE.to_string());
            if let Some(c) = &cursor {
                url.query_pairs_mut().append_pair("cursor", c);
            }
            let page: Page = self.call(url.as_str(), None)?;
            out.extend(page.sandboxes);
            match page.next_cursor {
                None => break,
                Some(c) if !seen.insert(c.clone()) => bail!("Daytona gave the same page twice, so the list may not be whole. Try again."),
                c => cursor = c,
            }
        }
        // The list can shift between pages.
        let mut ids = BTreeSet::new();
        out.retain(|s| ids.insert(s.v0_id.clone()));
        Ok(out)
    }

    pub fn settings(&self, v0_id: &str) -> Result<Settings, Failure> {
        self.call::<RawV0>(&format!("{}/sandbox/{v0_id}", self.v0), None).map(Settings::from)
    }

    pub fn import(&self, v0_id: &str) -> Result<Imported, Failure> {
        let r: Imported = self.call(&format!("{}/migration/v0/sandboxes/{v0_id}/import", self.v2), Some(json!({ "force": false })))?;
        if !plain_id(&r.sandbox_id) {
            return Err(Failure::All(anyhow!("Daytona answered with a sandbox id of an unknown form")));
        }
        Ok(r)
    }

    /// The new sandbox, once it runs or can no longer start. It may still be starting when
    /// `seconds` are over.
    pub fn sandbox(&self, id: &str, seconds: u64) -> Result<Sandbox, Failure> {
        let until = std::time::Instant::now() + Duration::from_secs(seconds);
        loop {
            let s: Sandbox = self.call(&format!("{}/sandboxes/{id}?wait=running&timeout_ms={}", self.v2, if seconds == 0 { 0 } else { 30_000 }), None)?;
            if s.settled() || std::time::Instant::now() >= until {
                return Ok(s);
            }
            self.pause(2)?;
        }
    }

    /// The rules the sandbox was asked to follow. None when it may reach anything.
    pub fn network(&self, id: &str) -> Result<Option<Rules>, Failure> {
        #[derive(Deserialize)]
        struct Policy {
            #[serde(default)]
            desired: Option<Rules>,
        }
        Ok(self.call::<Policy>(&format!("{}/sandboxes/{id}/network-policy", self.v2), None)?.desired)
    }

    pub fn stop_sandbox(&self, id: &str) -> Result<(), Failure> {
        self.call::<IgnoredAny>(&format!("{}/sandboxes/{id}/stop", self.v2), Some(json!({}))).map(drop)
    }
}

impl Sandbox {
    pub fn is_running(&self) -> bool {
        self.status == "running"
    }
    pub fn is_broken(&self) -> bool {
        ["failed", "lost", "deleting", "deleted"].contains(&self.status.as_str())
    }
    /// A sandbox that is stopped or paused did start once.
    pub fn started(&self) -> bool {
        self.is_running() || ["stopping", "stopped", "pausing", "paused"].contains(&self.status.as_str())
    }
    fn settled(&self) -> bool {
        self.started() || self.is_broken()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_drop_values_and_the_proxy_address() {
        let raw = r#"{"env":{"TOKEN":"s3cret","MODE":"x"},"user":"daytona","volumes":[{"volumeId":"v","mountPath":"/data"}],"networkBlockAll":false,
            "networkAllowList":"10.0.0.0/8, 1.1.1.1/32","domainAllowList":"API.example.com","outboundProxyUrl":"PROXY","autoStopInterval":15,"autoDeleteInterval":-1}"#;
        // Put together here, so that secret scanners do not take it for a real address.
        let raw = raw.replace("PROXY", &format!("http://{}:{}@proxy", "u", "pa55"));
        let s: Settings = serde_json::from_str::<RawV0>(&raw).unwrap().into();
        assert_eq!(s.env_names.len(), 2);
        assert!(s.proxy && s.restricted() && s.domains.contains("api.example.com") && s.cidrs.len() == 2);
        assert_eq!((s.auto_stop_min, s.auto_delete_min), (Some(15), None));
        let kept = serde_json::to_string(&s).unwrap();
        assert!(!kept.contains("s3cret") && !kept.contains("pa55"), "{kept}");
    }

    #[test]
    fn the_address_override_only_names_this_computer() {
        assert_eq!(local_url("http://127.0.0.1:81/").unwrap(), "http://127.0.0.1:81");
        for bad in ["https://evil.example", "http://127.0.0.1.evil.example", "http://127.0.0.1@evil.example", "http://localhost:1", "x"] {
            assert!(local_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ids_that_could_change_an_address_or_a_list_are_refused() {
        assert!(plain_id("sbx_0a-B"));
        for bad in ["", "a/b", "a?b", "a\nb", "a@b", "..", "a b"] {
            assert!(!plain_id(bad), "{bad:?}");
        }
    }
}
