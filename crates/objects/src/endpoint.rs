//! Endpoints: a named place objects come from or go to.
//!
//! An endpoint file holds no secrets. Keys come from the environment (or, later, the OS keychain)
//! under names derived from the endpoint name, so a source and a destination can never pick up
//! each other's credentials by accident.

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Who runs the S3-compatible API. Each one has its own endpoint and region rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Amazon S3. Region required; endpoint derived from it.
    Aws,
    /// Cloudflare R2. `account_id` required; region is always `auto`.
    R2,
    /// Oracle OCI Object Storage through its S3 compatibility API. `namespace` and region required.
    Oci,
    /// Any other S3-compatible server (MinIO-style, Wasabi, Backblaze B2, test servers). `endpoint` required.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
// Two endpoints per plan; the size difference between variants costs nothing worth boxing for.
#[allow(clippy::large_enum_variant)]
pub enum Location {
    /// A folder on this machine.
    Local { root: PathBuf },
    /// A bucket behind an S3-compatible API.
    S3 {
        provider: Provider,
        bucket: String,
        #[serde(default)]
        region: Option<String>,
        #[serde(default)]
        endpoint: Option<String>,
        #[serde(default)]
        account_id: Option<String>,
        #[serde(default)]
        namespace: Option<String>,
        /// AWS only: use the machine's own identity (IAM role, workload identity, profile)
        /// instead of keys from the environment. Never on by default.
        #[serde(default)]
        ambient_credentials: bool,
        /// AWS only, with `ambient_credentials`: the named profile from the shared AWS config.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        /// AWS only: assume this IAM role on top of the keys or the machine's identity.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role: Option<Role>,
        /// Server-side encryption for objects written here. Unset: the bucket's default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        encryption: Option<Encryption>,
        /// Storage class for objects written here. Unset: the bucket's default (usually STANDARD).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        storage_class: Option<String>,
    },
    /// A Google Cloud Storage bucket, through the JSON API.
    Gcs {
        bucket: String,
        /// Only for an emulator on this machine or a Private Service Connect endpoint.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        endpoint: Option<String>,
        /// Use this machine's Google identity (workload identity, attached service account,
        /// `gcloud` application default credentials) when no key is saved. Never on by default.
        #[serde(default)]
        ambient_credentials: bool,
        /// Storage class for objects written here. Unset: the bucket's default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        storage_class: Option<String>,
    },
    /// An Azure Blob Storage container.
    Azure {
        /// Storage account name.
        account: String,
        container: String,
        /// Unset: `https://<account>.blob.core.windows.net`. Set for sovereign clouds, private
        /// endpoints or an emulator on this machine.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        endpoint: Option<String>,
        /// Use this machine's Microsoft Entra identity (workload identity, managed identity,
        /// `az login`) when no key is saved. Never on by default.
        #[serde(default)]
        ambient_credentials: bool,
        /// The saved secret is a SAS token (scoped, expiring) instead of the account key.
        #[serde(default)]
        sas: bool,
    },
}

/// Server-side encryption asked for on every write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encryption {
    pub mode: EncryptionMode,
    /// `kms` only: key id, key ARN or `alias/name`. Unset: the account's AWS-managed key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kms_key_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncryptionMode {
    /// SSE-S3: keys managed by the service (AES256).
    S3,
    /// SSE-KMS (AWS only), with an S3 Bucket Key to cut KMS calls.
    Kms,
}

/// Storage classes a copy may write. Archive classes are left out on purpose: verify reads every
/// object back, and those need a restore first.
const AWS_CLASSES: &[&str] = &["STANDARD", "STANDARD_IA", "ONEZONE_IA", "INTELLIGENT_TIERING", "GLACIER_IR"];
const R2_CLASSES: &[&str] = &["STANDARD", "STANDARD_IA"];
const ARCHIVE_CLASSES: &[&str] = &["GLACIER", "DEEP_ARCHIVE", "REDUCED_REDUNDANCY", "OUTPOSTS", "SNOW", "EXPRESS_ONEZONE"];
/// Every GCS class reads back at once (colder ones charge per GiB read), so all four are allowed.
pub const GCS_CLASSES: &[&str] = &["STANDARD", "NEARLINE", "COLDLINE", "ARCHIVE"];

/// An IAM role to assume for every request. Short-lived credentials, refreshed as they expire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    /// `arn:aws:iam::<12-digit account>:role/<name>`.
    pub arn: String,
    /// The shared secret a cross-account trust policy asks for, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "serde_json::Map<String, serde_json::Value>")]
pub struct Endpoint {
    /// Short name, used for credential variable names and in plans. `[a-z0-9-]`, 1-32 chars.
    pub name: String,
    #[serde(flatten)]
    pub location: Location,
}

// serde can't combine `flatten` with `deny_unknown_fields`, so split `name` off by hand and let
// `Location` refuse anything it doesn't know (a stray secret in an endpoint file, for one).
impl TryFrom<serde_json::Map<String, serde_json::Value>> for Endpoint {
    type Error = String;
    fn try_from(mut m: serde_json::Map<String, serde_json::Value>) -> std::result::Result<Self, String> {
        let name = match m.remove("name") {
            Some(serde_json::Value::String(n)) => n,
            _ => return Err("endpoint needs a name".into()),
        };
        let location = serde_json::from_value(serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
        Ok(Endpoint { name, location })
    }
}

/// Where a request goes and how it is addressed. Derived, never typed by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub endpoint: Option<String>,
    pub region: String,
}

impl Endpoint {
    pub fn load(path: &std::path::Path) -> Result<Endpoint> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let e: Endpoint = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        e.check()?;
        Ok(e)
    }

    /// Validation at the trust boundary: endpoint files may come from anyone.
    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.name.is_empty() && self.name.len() <= 32 && self.name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "endpoint name must be 1-32 characters of a-z, 0-9 or -"
        );
        match &self.location {
            Location::Local { root } => ensure!(root.is_absolute(), "local root must be an absolute path"),
            Location::S3 { bucket, .. } => {
                check_bucket(bucket)?;
                self.resolve()?;
            }
            Location::Gcs { bucket, endpoint, storage_class, .. } => {
                check_gcs_bucket(bucket)?;
                if let Some(e) = endpoint {
                    check_url(e)?;
                }
                if let Some(c) = storage_class {
                    ensure!(GCS_CLASSES.contains(&c.as_str()), "storage_class for Google Cloud Storage must be one of {GCS_CLASSES:?}");
                }
            }
            Location::Azure { account, container, endpoint, .. } => {
                check_azure_names(account, container)?;
                if let Some(e) = endpoint {
                    check_url(e)?;
                }
            }
        }
        Ok(())
    }

    /// The service URL for Azure: the account's own host unless the file names another.
    pub fn azure_endpoint(&self) -> Option<String> {
        match &self.location {
            Location::Azure { account, endpoint, .. } => Some(endpoint.clone().unwrap_or_else(|| format!("https://{account}.blob.core.windows.net"))),
            _ => None,
        }
    }

    /// Apply each provider's rules for endpoint and region.
    pub fn resolve(&self) -> Result<Resolved> {
        let Location::S3 { provider, region, endpoint, account_id, namespace, ambient_credentials, profile, role, encryption, storage_class, .. } = &self.location else {
            bail!("not an S3 endpoint");
        };
        if *ambient_credentials {
            ensure!(*provider == Provider::Aws, "ambient_credentials is only for AWS");
        }
        if let Some(p) = profile {
            ensure!(*ambient_credentials, "profile needs ambient_credentials = true");
            ensure!(!p.is_empty() && p.len() <= 64 && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)), "profile must be letters, digits, -, _ or .");
        }
        if let Some(r) = role {
            ensure!(*provider == Provider::Aws, "role is only for AWS");
            check_role(r)?;
        }
        if let Some(enc) = encryption {
            check_encryption(*provider, enc)?;
        }
        if let Some(c) = storage_class {
            let allowed = match provider {
                Provider::Aws => AWS_CLASSES,
                Provider::R2 => R2_CLASSES,
                _ => &[],
            };
            ensure!(!ARCHIVE_CLASSES.contains(&c.as_str()), "storage_class {c} can't be read back without a restore, so verify would fail; use one of {allowed:?}");
            ensure!(allowed.contains(&c.as_str()), "storage_class for this provider must be one of {allowed:?}");
        }
        let need_region = || -> Result<String> {
            let r = region.clone().context("region is required for this provider")?;
            ensure!(is_token(&r, 40), "region must be letters, digits and -");
            Ok(r)
        };
        let r = match provider {
            Provider::Aws => {
                ensure!(account_id.is_none() && namespace.is_none(), "account_id and namespace are not used for AWS");
                let region = need_region()?;
                if let Some(e) = endpoint {
                    check_url(e)?;
                }
                Resolved { endpoint: endpoint.clone(), region }
            }
            Provider::R2 => {
                ensure!(endpoint.is_none(), "R2 endpoint is derived from account_id; leave endpoint out");
                let id = account_id.as_deref().context("account_id is required for R2")?;
                ensure!(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()), "R2 account_id is 32 hex characters");
                Resolved { endpoint: Some(format!("https://{}.r2.cloudflarestorage.com", id.to_ascii_lowercase())), region: "auto".into() }
            }
            Provider::Oci => {
                ensure!(endpoint.is_none(), "OCI endpoint is derived from namespace and region; leave endpoint out");
                let ns = namespace.as_deref().context("namespace is required for OCI")?;
                ensure!(is_token(ns, 64) && !ns.contains('-'), "OCI namespace is letters and digits");
                let region = need_region()?;
                Resolved {
                    endpoint: Some(format!("https://{}.compat.objectstorage.{}.oci.customer-oci.com", ns.to_ascii_lowercase(), region)),
                    region,
                }
            }
            Provider::Other => {
                let e = endpoint.as_deref().context("endpoint is required for this provider")?;
                check_url(e)?;
                Resolved { endpoint: Some(e.to_string()), region: region.clone().unwrap_or_else(|| "us-east-1".into()) }
            }
        };
        Ok(r)
    }

    /// Environment variable names that hold this endpoint's keys.
    pub fn key_vars(&self) -> [String; 3] {
        let n = self.name.to_ascii_uppercase().replace('-', "_");
        [format!("SWYTCHDRIVE_{n}_ACCESS_KEY_ID"), format!("SWYTCHDRIVE_{n}_SECRET_ACCESS_KEY"), format!("SWYTCHDRIVE_{n}_SESSION_TOKEN")]
    }

    /// Variables (keychain entries first, then the environment) that hold the secrets the key card
    /// saves for this endpoint: the access key pair for S3, the service account key for GCS, the
    /// account key or SAS token for Azure. Empty for local disk.
    pub fn secret_vars(&self) -> Vec<String> {
        let n = self.name.to_ascii_uppercase().replace('-', "_");
        match &self.location {
            Location::Local { .. } => vec![],
            Location::S3 { .. } => self.key_vars()[..2].to_vec(),
            Location::Gcs { .. } => vec![format!("SWYTCHDRIVE_{n}_GCS_CREDENTIALS")],
            Location::Azure { sas: false, .. } => vec![format!("SWYTCHDRIVE_{n}_AZURE_ACCOUNT_KEY")],
            Location::Azure { sas: true, .. } => vec![format!("SWYTCHDRIVE_{n}_AZURE_SAS_TOKEN")],
        }
    }

    /// GCS only: a short-lived OAuth access token (for example from `gcloud auth
    /// print-access-token`), used when no service account key is saved.
    pub fn gcs_token_var(&self) -> String {
        format!("SWYTCHDRIVE_{}_GCS_TOKEN", self.name.to_ascii_uppercase().replace('-', "_"))
    }

    /// True when the endpoint may fall back to this machine's own cloud identity.
    pub fn ambient(&self) -> bool {
        match &self.location {
            Location::Local { .. } => true,
            Location::S3 { ambient_credentials, .. } | Location::Gcs { ambient_credentials, .. } | Location::Azure { ambient_credentials, .. } => *ambient_credentials,
        }
    }

    /// What a person approves as a destination: the name and a hash of every setting behind it.
    /// Another bucket, account or region under the same name is another approval.
    pub fn approval(&self) -> String {
        use sha2::{Digest, Sha256};
        let settings = serde_json::to_vec(self).expect("an endpoint is plain data");
        format!("{}@{}", self.name, &crate::store::hex(&Sha256::digest(settings))[..16])
    }

    /// `local`, `aws`, `r2`, `oci`, `other`, `gcs` or `azure`. Used in policy checks.
    pub fn kind(&self) -> &'static str {
        match &self.location {
            Location::Local { .. } => "local",
            Location::S3 { provider: Provider::Aws, .. } => "aws",
            Location::S3 { provider: Provider::R2, .. } => "r2",
            Location::S3 { provider: Provider::Oci, .. } => "oci",
            Location::S3 { provider: Provider::Other, .. } => "other",
            Location::Gcs { .. } => "gcs",
            Location::Azure { .. } => "azure",
        }
    }

    /// The bucket (the container for Azure), or empty for local disk.
    pub fn bucket(&self) -> &str {
        match &self.location {
            Location::S3 { bucket, .. } | Location::Gcs { bucket, .. } => bucket,
            Location::Azure { container, .. } => container,
            Location::Local { .. } => "",
        }
    }

    /// Identity, encryption and storage settings in words, for preflight output. No secrets.
    pub fn settings(&self) -> Vec<(&'static str, String)> {
        let secret = self.secret_vars().join(" and ");
        let identity = |ambient: bool, machine: &str| if ambient { format!("{secret}, else {machine}") } else { secret.clone() };
        let (ambient_credentials, profile, role, encryption, storage_class) = match &self.location {
            Location::Local { .. } => return vec![("access", "local disk".into())],
            Location::Gcs { ambient_credentials, storage_class, endpoint, .. } => {
                let mut out = vec![("identity", identity(*ambient_credentials, "this machine's Google identity")), ("token", format!("{} if set and no key is saved", self.gcs_token_var()))];
                if let Some(e) = endpoint {
                    out.push(("endpoint", e.clone()));
                }
                out.push(("encryption", "Google-managed (always on)".into()));
                out.push(("storage class", storage_class.clone().unwrap_or_else(|| "bucket default".into())));
                return out;
            }
            Location::Azure { ambient_credentials, sas, .. } => {
                return vec![
                    ("identity", identity(*ambient_credentials, "this machine's Microsoft Entra identity")),
                    ("secret", if *sas { "SAS token".into() } else { "account key".into() }),
                    ("endpoint", self.azure_endpoint().unwrap_or_default()),
                    ("encryption", "Microsoft-managed (always on)".into()),
                ];
            }
            Location::S3 { ambient_credentials, profile, role, encryption, storage_class, .. } => (ambient_credentials, profile, role, encryption, storage_class),
        };
        let [id_var, ..] = self.key_vars();
        let mut out = vec![(
            "identity",
            match (ambient_credentials, profile) {
                (true, Some(p)) => format!("keys from {id_var}, else AWS profile {p}"),
                (true, None) => format!("keys from {id_var}, else this machine's AWS identity"),
                (false, _) => format!("keys from {id_var}"),
            },
        )];
        if let Some(r) = role {
            out.push(("role", format!("{}{}", r.arn, if r.external_id.is_some() { " (with external id)" } else { "" })));
        }
        out.push((
            "encryption",
            match encryption {
                None => "bucket default".into(),
                Some(Encryption { mode: EncryptionMode::S3, .. }) => "SSE-S3".into(),
                Some(Encryption { mode: EncryptionMode::Kms, kms_key_id: Some(k) }) => format!("SSE-KMS {k}, bucket key on"),
                Some(Encryption { mode: EncryptionMode::Kms, kms_key_id: None }) => "SSE-KMS (AWS-managed key), bucket key on".into(),
            },
        ));
        out.push(("storage class", storage_class.clone().unwrap_or_else(|| "bucket default".into())));
        out
    }

    /// How reading from this endpoint is usually billed, in words. List prices change, so no
    /// amounts: the person checks their own provider's price page.
    pub fn egress(&self) -> &'static str {
        match &self.location {
            Location::Local { .. } => "local disk, no transfer charge",
            Location::S3 { provider: Provider::R2, .. } => "R2 charges no egress",
            Location::S3 { provider: Provider::Other, .. } => "check your provider's egress price",
            Location::S3 { .. } | Location::Gcs { .. } | Location::Azure { .. } => "billed as data transfer out unless this machine runs in the same region",
        }
    }

    /// A one-line description for plans and logs. No secrets, and no account name: the saved
    /// name says which one it is, and `settings` has the address.
    pub fn describe(&self) -> String {
        match &self.location {
            Location::Local { root } => format!("{} (local {})", self.name, root.display()),
            Location::S3 { provider, bucket, .. } => format!("{} ({:?} bucket {bucket})", self.name, provider).to_lowercase(),
            Location::Gcs { bucket, .. } => format!("{} (gcs bucket {bucket})", self.name),
            Location::Azure { container, .. } => format!("{} (azure container {container})", self.name),
        }
    }
}

fn check_encryption(provider: Provider, e: &Encryption) -> Result<()> {
    match (provider, e.mode) {
        (Provider::Aws, _) | (Provider::Other, EncryptionMode::S3) => {}
        (Provider::R2 | Provider::Oci, _) => bail!("R2 and OCI encrypt every object already and don't take encryption headers; leave encryption out"),
        (Provider::Other, EncryptionMode::Kms) => bail!("kms encryption is AWS only"),
    }
    if let Some(k) = &e.kms_key_id {
        ensure!(e.mode == EncryptionMode::Kms, "kms_key_id needs mode = \"kms\"");
        ensure!(!k.is_empty() && k.len() <= 2048 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b":/_-".contains(&b)), "kms_key_id must be a key id, key ARN or alias/name");
    }
    Ok(())
}

/// IAM role ARN and external ID rules, so a typo fails here and not halfway through a copy.
fn check_role(r: &Role) -> Result<()> {
    let bad = || anyhow::anyhow!("role arn must look like arn:aws:iam::123456789012:role/name");
    let rest = ["arn:aws:iam::", "arn:aws-us-gov:iam::", "arn:aws-cn:iam::"].iter().find_map(|p| r.arn.strip_prefix(p)).ok_or_else(bad)?;
    let (account, name) = rest.split_once(":role/").ok_or_else(bad)?;
    ensure!(account.len() == 12 && account.bytes().all(|b| b.is_ascii_digit()), bad());
    ensure!(!name.is_empty() && name.len() <= 512 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"+=,.@_/-".contains(&b)), bad());
    if let Some(x) = &r.external_id {
        ensure!((2..=1224).contains(&x.len()) && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"+=,.@:/_-".contains(&b)), "external_id must be 2-1224 characters of letters, digits and +=,.@:/_-");
    }
    Ok(())
}

fn is_token(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// S3 bucket naming rules (also accepted by R2 and OCI): 3-63 chars, lowercase, digits, `.` and `-`,
/// starting and ending with a letter or digit, no `..`, not an IP address.
pub fn check_bucket(b: &str) -> Result<()> {
    let ok_chars = b.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-');
    let edges = b.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric()) && b.bytes().last().is_some_and(|c| c.is_ascii_alphanumeric());
    ensure!((3..=63).contains(&b.len()) && ok_chars && edges && !b.contains(".."), "bucket name {b:?} is not a valid S3 bucket name");
    ensure!(b.parse::<std::net::Ipv4Addr>().is_err(), "bucket name must not be an IP address");
    Ok(())
}

/// Google Cloud Storage bucket naming rules: 3-63 characters (up to 222 with dots, 63 per
/// part), lowercase, digits, `-`, `_` and `.`, starting and ending with a letter or digit; not an
/// IP address; no `goog` prefix and no `google` inside.
pub fn check_gcs_bucket(b: &str) -> Result<()> {
    let ok_chars = b.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c));
    let edges = b.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric()) && b.bytes().last().is_some_and(|c| c.is_ascii_alphanumeric());
    let max = if b.contains('.') { 222 } else { 63 };
    ensure!((3..=max).contains(&b.len()) && ok_chars && edges && b.split('.').all(|p| !p.is_empty() && p.len() <= 63), "bucket name {b:?} is not a valid Google Cloud Storage bucket name");
    ensure!(b.parse::<std::net::Ipv4Addr>().is_err(), "bucket name must not be an IP address");
    ensure!(!b.starts_with("goog") && !b.contains("google") && !b.contains("g00gle"), "bucket names can't start with goog or contain google");
    Ok(())
}

/// Azure rules: account 3-24 lowercase letters and digits; container 3-63 lowercase letters,
/// digits and single `-`, starting and ending with a letter or digit.
pub fn check_azure_names(account: &str, container: &str) -> Result<()> {
    ensure!((3..=24).contains(&account.len()) && account.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()), "storage account {account:?} must be 3-24 lowercase letters and digits");
    let ok = (3..=63).contains(&container.len())
        && container.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && container.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && container.bytes().last().is_some_and(|c| c.is_ascii_alphanumeric())
        && !container.contains("--");
    ensure!(ok, "container {container:?} must be 3-63 lowercase letters, digits and single hyphens");
    Ok(())
}

/// Keys travel with every request, so plain http is allowed only to this machine.
fn check_url(e: &str) -> Result<()> {
    let u = url::Url::parse(e).with_context(|| format!("endpoint {e:?} is not a URL"))?;
    ensure!(u.username().is_empty() && u.password().is_none(), "endpoint must not contain credentials");
    ensure!(u.query().is_none() && u.fragment().is_none(), "endpoint must not have a query or fragment");
    match u.scheme() {
        "https" => Ok(()),
        "http" => {
            let local = match u.host() {
                Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                Some(url::Host::Domain(d)) => d == "localhost",
                None => false,
            };
            ensure!(local, "plain http is only allowed to localhost; use https");
            Ok(())
        }
        s => bail!("endpoint scheme {s:?} is not supported"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s3(provider: Provider) -> Location {
        Location::S3 { provider, bucket: "media-archive".into(), region: None, endpoint: None, account_id: None, namespace: None, ambient_credentials: false, profile: None, role: None, encryption: None, storage_class: None }
    }

    fn with(mut l: Location, f: impl FnOnce(&mut Option<String>, &mut Option<String>, &mut Option<String>, &mut Option<String>)) -> Endpoint {
        if let Location::S3 { region, endpoint, account_id, namespace, .. } = &mut l {
            f(region, endpoint, account_id, namespace);
        }
        Endpoint { name: "src".into(), location: l }
    }

    #[test]
    fn providers_resolve_to_their_documented_endpoints() {
        let r2 = with(s3(Provider::R2), |_, _, a, _| *a = Some("0123456789abcdef0123456789ABCDEF".into()));
        assert_eq!(r2.resolve().unwrap(), Resolved { endpoint: Some("https://0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com".into()), region: "auto".into() });
        let oci = with(s3(Provider::Oci), |r, _, _, n| {
            *r = Some("ap-mumbai-1".into());
            *n = Some("axaxnpcrorw5".into());
        });
        assert_eq!(oci.resolve().unwrap().endpoint.unwrap(), "https://axaxnpcrorw5.compat.objectstorage.ap-mumbai-1.oci.customer-oci.com");
        let aws = with(s3(Provider::Aws), |r, _, _, _| *r = Some("eu-west-1".into()));
        assert_eq!(aws.resolve().unwrap(), Resolved { endpoint: None, region: "eu-west-1".into() });
    }

    #[test]
    fn missing_or_conflicting_provider_fields_are_refused() {
        assert!(with(s3(Provider::Aws), |_, _, _, _| ()).check().is_err(), "AWS needs a region");
        assert!(with(s3(Provider::R2), |_, _, a, _| *a = Some("nothex".into())).check().is_err());
        assert!(with(s3(Provider::R2), |_, e, a, _| {
            *a = Some("0123456789abcdef0123456789abcdef".into());
            *e = Some("https://evil.example".into());
        })
        .check()
        .is_err(), "R2 endpoint must not be overridden");
        assert!(with(s3(Provider::Oci), |r, _, _, n| {
            *r = Some("us-ashburn-1".into());
            *n = Some("ns.evil.example/".into());
        })
        .check()
        .is_err());
        assert!(with(s3(Provider::Other), |_, _, _, _| ()).check().is_err(), "other needs an endpoint");
        let mut amb = with(s3(Provider::Other), |_, e, _, _| *e = Some("https://s3.example.com".into()));
        if let Location::S3 { ambient_credentials, .. } = &mut amb.location {
            *ambient_credentials = true;
        }
        assert!(amb.check().is_err(), "ambient credentials are AWS only");
    }

    fn aws(f: impl FnOnce(&mut bool, &mut Option<String>, &mut Option<Role>)) -> Endpoint {
        let mut e = with(s3(Provider::Aws), |r, _, _, _| *r = Some("ap-south-1".into()));
        if let Location::S3 { ambient_credentials, profile, role, .. } = &mut e.location {
            f(ambient_credentials, profile, role);
        }
        e
    }

    #[test]
    fn encryption_and_storage_class_are_checked() {
        let set = |mut e: Endpoint, enc: Option<Encryption>, class: Option<&str>| {
            if let Location::S3 { encryption, storage_class, .. } = &mut e.location {
                *encryption = enc;
                *storage_class = class.map(Into::into);
            }
            e
        };
        let kms = |k: Option<&str>| Some(Encryption { mode: EncryptionMode::Kms, kms_key_id: k.map(Into::into) });
        let sse = Some(Encryption { mode: EncryptionMode::S3, kms_key_id: None });
        let r2 = || with(s3(Provider::R2), |_, _, a, _| *a = Some("0123456789abcdef0123456789abcdef".into()));
        let other = || with(s3(Provider::Other), |_, e, _, _| *e = Some("https://s3.example.com".into()));
        assert!(set(aws(|_, _, _| ()), kms(Some("arn:aws:kms:ap-south-1:123456789012:key/1234abcd-12ab-34cd-56ef-1234567890ab")), Some("INTELLIGENT_TIERING")).check().is_ok());
        assert!(set(aws(|_, _, _| ()), kms(Some("alias/swytchdrive")), None).check().is_ok());
        assert!(set(aws(|_, _, _| ()), kms(None), Some("GLACIER_IR")).check().is_ok());
        assert!(set(other(), sse.clone(), None).check().is_ok());
        assert!(set(r2(), None, Some("STANDARD_IA")).check().is_ok());
        assert!(set(other(), kms(None), None).check().is_err(), "kms is AWS only");
        assert!(set(r2(), sse.clone(), None).check().is_err(), "R2 takes no encryption headers");
        assert!(set(aws(|_, _, _| ()), Some(Encryption { mode: EncryptionMode::S3, kms_key_id: Some("alias/x".into()) }), None).check().is_err());
        assert!(set(aws(|_, _, _| ()), kms(Some("alias/x y")), None).check().is_err());
        for class in ["GLACIER", "DEEP_ARCHIVE", "standard", "COLD"] {
            assert!(set(aws(|_, _, _| ()), None, Some(class)).check().is_err(), "{class}");
        }
        assert!(set(other(), None, Some("STANDARD")).check().is_err(), "storage class needs a known provider");
    }

    #[test]
    fn roles_and_profiles_are_checked() {
        let role = |arn: &str, x: Option<&str>| Some(Role { arn: arn.into(), external_id: x.map(Into::into) });
        assert!(aws(|_, _, r| *r = role("arn:aws:iam::123456789012:role/swytchdrive-dest", Some("acme-2026"))).check().is_ok());
        assert!(aws(|_, _, r| *r = role("arn:aws:iam::123456789012:role/path/to/mover", None)).check().is_ok());
        for bad in ["arn:aws:iam::12345:role/x", "arn:aws:iam::123456789012:user/x", "arn:aws:s3:::bucket", "arn:aws:iam::123456789012:role/", "arn:aws:iam::123456789012:role/a b"] {
            assert!(aws(|_, _, r| *r = role(bad, None)).check().is_err(), "{bad}");
        }
        assert!(aws(|_, _, r| *r = role("arn:aws:iam::123456789012:role/x", Some("a"))).check().is_err(), "external id too short");
        assert!(aws(|a, p, _| {
            *a = true;
            *p = Some("migration".into());
        })
        .check()
        .is_ok());
        assert!(aws(|_, p, _| *p = Some("migration".into())).check().is_err(), "profile without ambient credentials");
        assert!(aws(|a, p, _| {
            *a = true;
            *p = Some("bad profile".into());
        })
        .check()
        .is_err());
        let mut r2 = with(s3(Provider::R2), |_, _, a, _| *a = Some("0123456789abcdef0123456789abcdef".into()));
        if let Location::S3 { role: r, .. } = &mut r2.location {
            *r = role("arn:aws:iam::123456789012:role/x", None);
        }
        assert!(r2.check().is_err(), "roles are AWS only");
    }

    #[test]
    fn plain_http_only_to_this_machine() {
        let ep = |u: &str| with(s3(Provider::Other), |_, e, _, _| *e = Some(u.into()));
        assert!(ep("http://127.0.0.1:9000").check().is_ok());
        assert!(ep("http://localhost:9000").check().is_ok());
        assert!(ep("http://[::1]:9000").check().is_ok());
        assert!(ep("http://10.0.0.5:9000").check().is_err());
        assert!(ep("http://localhost.evil.example").check().is_err());
        assert!(ep("https://user:pw@s3.example.com").check().is_err());
        assert!(ep("ftp://s3.example.com").check().is_err());
    }

    #[test]
    fn bucket_and_name_rules() {
        for ok in ["abc", "my.bucket-01", "a1b"] {
            assert!(check_bucket(ok).is_ok(), "{ok}");
        }
        for bad in ["ab", "My-Bucket", "-abc", "abc-", "a..b", "192.168.1.1", "a_b", &"a".repeat(64)] {
            assert!(check_bucket(bad).is_err(), "{bad}");
        }
        let mut e = Endpoint { name: "Bad Name".into(), location: Location::Local { root: "/tmp".into() } };
        assert!(e.check().is_err());
        e.name = "backup-2".into();
        assert!(e.check().is_ok());
        assert_eq!(e.key_vars()[0], "SWYTCHDRIVE_BACKUP_2_ACCESS_KEY_ID");
        e.location = Location::Local { root: "relative/path".into() };
        assert!(e.check().is_err());
    }

    #[test]
    fn gcs_and_azure_follow_their_naming_rules() {
        let gcs = |b: &str, class: Option<&str>| Endpoint { name: "g".into(), location: Location::Gcs { bucket: b.into(), endpoint: None, ambient_credentials: false, storage_class: class.map(Into::into) } };
        for ok in ["media_archive", "my.bucket.example.com", "a-1"] {
            assert!(gcs(ok, None).check().is_ok(), "{ok}");
        }
        for bad in ["ab", "Media", "goog-media", "my-google-files", "-abc", "10.0.0.1", "a..b", &"a".repeat(64)] {
            assert!(gcs(bad, None).check().is_err(), "{bad}");
        }
        assert!(gcs("media", Some("COLDLINE")).check().is_ok());
        assert!(gcs("media", Some("GLACIER")).check().is_err());
        let az = |a: &str, c: &str, ep: Option<&str>| Endpoint { name: "a".into(), location: Location::Azure { account: a.into(), container: c.into(), endpoint: ep.map(Into::into), ambient_credentials: false, sas: false } };
        assert!(az("acmemedia", "archive-2026", None).check().is_ok());
        assert_eq!(az("acmemedia", "archive", None).azure_endpoint().unwrap(), "https://acmemedia.blob.core.windows.net");
        assert!(az("acmemedia", "archive", Some("http://127.0.0.1:10000/devstoreaccount1")).check().is_ok());
        assert!(az("acmemedia", "archive", Some("http://10.1.2.3:10000/acme")).check().is_err(), "plain http only to this machine");
        for (a, c) in [("Acme", "archive"), ("ab", "archive"), ("acme_media", "archive"), ("acme", "Arch"), ("acme", "a--b"), ("acme", "-ab"), ("acme", "ab")] {
            assert!(az(a, c, None).check().is_err(), "{a}/{c}");
        }
        assert_eq!(gcs("media", None).secret_vars(), ["SWYTCHDRIVE_G_GCS_CREDENTIALS"]);
        let mut sas = az("acme", "archive", None);
        if let Location::Azure { sas: s, .. } = &mut sas.location {
            *s = true;
        }
        assert_eq!(sas.secret_vars(), ["SWYTCHDRIVE_A_AZURE_SAS_TOKEN"]);
        assert_eq!((gcs("media", None).kind(), sas.kind(), sas.bucket()), ("gcs", "azure", "archive"));
        let parsed: Endpoint = toml::from_str("name = \"az\"\nkind = \"azure\"\naccount = \"acme\"\ncontainer = \"archive\"\nambient_credentials = true\n").unwrap();
        parsed.check().unwrap();
        assert!(parsed.ambient());
        assert!(toml::from_str::<Endpoint>("name = \"az\"\nkind = \"azure\"\naccount = \"acme\"\ncontainer = \"archive\"\naccount_key = \"oops\"\n").is_err(), "no secrets in endpoint files");
    }

    #[test]
    fn endpoint_files_parse_and_reject_unknown_fields() {
        let ok: Endpoint = toml::from_str("name = \"r2-main\"\nkind = \"s3\"\nprovider = \"r2\"\nbucket = \"media\"\naccount_id = \"0123456789abcdef0123456789abcdef\"\n").unwrap();
        ok.check().unwrap();
        assert!(toml::from_str::<Endpoint>("name = \"x\"\nkind = \"s3\"\nprovider = \"r2\"\nbucket = \"media\"\nsecret_access_key = \"oops\"\n").is_err());
        let role: Endpoint = toml::from_str("name = \"dest\"\nkind = \"s3\"\nprovider = \"aws\"\nbucket = \"media\"\nregion = \"ap-south-1\"\n[role]\narn = \"arn:aws:iam::123456789012:role/mover\"\nexternal_id = \"acme-2026\"\n").unwrap();
        role.check().unwrap();
        assert!(toml::from_str::<Endpoint>("name = \"x\"\nkind = \"s3\"\nprovider = \"aws\"\nbucket = \"media\"\nregion = \"ap-south-1\"\n[role]\narn = \"arn:aws:iam::123456789012:role/mover\"\nsecret = \"oops\"\n").is_err());
    }
}
