//! A one-page move report, signed twice: ML-DSA-65 (FIPS 204, post-quantum) and Ed25519. A
//! reader can check it without SwytchDrive's data or keychain, only with the signer's public
//! keys, and both signatures must hold (F-108).
//!
//! The report holds counts, the plan fingerprint and the audit log's chain head, never file
//! names. The chain head is what makes a log cut short after the report detectable.
//!
//! The signing keys are two 32-byte seeds kept in the OS keychain (or the passphrase vault),
//! made on first use. The same device keeps signing with the same keys.

use anyhow::{bail, ensure, Context, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const FORMAT: &str = "swytchdrive-move-report/1";
/// ML-DSA context string: a signature made for this report can't be replayed as anything else.
const CONTEXT: &[u8] = b"swytchdrive move report v1";
const KEY_NAME: &str = "report-signing-seed";

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}
fn unb64(s: &str) -> Result<Vec<u8>> {
    Ok(base64::engine::general_purpose::STANDARD.decode(s.trim())?)
}

/// The two public keys, as one line people can compare: "<ml-dsa-65 b64>.<ed25519 b64>".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Signer {
    pub ml_dsa_65: String,
    pub ed25519: String,
}

impl Signer {
    pub fn line(&self) -> String {
        format!("{}.{}", self.ml_dsa_65, self.ed25519)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signed {
    /// The report as signed: JSON text. Readers parse it after the signatures check out.
    pub body: String,
    pub signer: Signer,
    pub ml_dsa_65: String,
    pub ed25519: String,
}

fn keys(seed: &[u8; 64]) -> (ml_dsa::SigningKey<ml_dsa::MlDsa65>, ed25519_dalek::SigningKey) {
    let pq = ml_dsa::SigningKey::<ml_dsa::MlDsa65>::from_seed(&ml_dsa::B32::from(<[u8; 32]>::try_from(&seed[..32]).expect("32 bytes")));
    let ed = ed25519_dalek::SigningKey::from_bytes(&<[u8; 32]>::try_from(&seed[32..]).expect("32 bytes"));
    (pq, ed)
}

pub fn signer(seed: &[u8; 64]) -> Signer {
    use ml_dsa::Keypair;
    let (pq, ed) = keys(seed);
    Signer { ml_dsa_65: b64(&pq.verifying_key().encode()), ed25519: b64(ed.verifying_key().as_bytes()) }
}

pub fn sign(body: &str, seed: &[u8; 64]) -> Result<Signed> {
    use ed25519_dalek::Signer as _;
    let (pq, ed) = keys(seed);
    let pq_sig = pq.expanded_key().sign_deterministic(body.as_bytes(), CONTEXT).map_err(|_| anyhow::anyhow!("ML-DSA signing failed"))?;
    let ed_sig = ed.sign(&[CONTEXT, body.as_bytes()].concat());
    Ok(Signed { body: body.into(), signer: signer(seed), ml_dsa_65: b64(&pq_sig.encode()), ed25519: b64(&ed_sig.to_bytes()) })
}

/// Both signatures must hold. With `expected`, the signer must also be that one.
pub fn verify(s: &Signed, expected: Option<&str>) -> Result<Value> {
    if let Some(want) = expected {
        ensure!(s.signer.line() == want.trim(), "signed by a different key than the one given");
    }
    let vk_bytes = unb64(&s.signer.ml_dsa_65)?;
    let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa65>::decode(
        &ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa65>::try_from(vk_bytes.as_slice()).map_err(|_| anyhow::anyhow!("bad ML-DSA public key"))?,
    );
    let sig_bytes = unb64(&s.ml_dsa_65)?;
    let sig = ml_dsa::Signature::<ml_dsa::MlDsa65>::decode(
        &ml_dsa::EncodedSignature::<ml_dsa::MlDsa65>::try_from(sig_bytes.as_slice()).map_err(|_| anyhow::anyhow!("bad ML-DSA signature"))?,
    )
    .context("bad ML-DSA signature")?;
    ensure!(vk.verify_with_context(s.body.as_bytes(), CONTEXT, &sig), "the ML-DSA-65 signature does not match");
    let ed_vk = ed25519_dalek::VerifyingKey::from_bytes(&<[u8; 32]>::try_from(unb64(&s.signer.ed25519)?.as_slice()).context("bad Ed25519 public key")?)
        .context("bad Ed25519 public key")?;
    let ed_sig = ed25519_dalek::Signature::from_bytes(&<[u8; 64]>::try_from(unb64(&s.ed25519)?.as_slice()).context("bad Ed25519 signature")?);
    ed_vk.verify_strict(&[CONTEXT, s.body.as_bytes()].concat(), &ed_sig).context("the Ed25519 signature does not match")?;
    let v: Value = serde_json::from_str(&s.body)?;
    ensure!(v["format"] == FORMAT || v["format"] == crate::daytona::REPORT, "not a SwytchDrive move report");
    Ok(v)
}

/// This device's signing seed, made once and kept in the keychain.
pub fn device_seed() -> Result<zeroize::Zeroizing<[u8; 64]>> {
    use rand_core::RngCore;
    let mut seed = zeroize::Zeroizing::new([0u8; 64]);
    match crate::vault::secret_get(KEY_NAME)? {
        Some(s) => {
            let raw = zeroize::Zeroizing::new(unb64(&s)?);
            if raw.len() != 64 {
                bail!("the saved report signing key is damaged");
            }
            seed.copy_from_slice(&raw);
        }
        None => {
            rand_core::OsRng.fill_bytes(&mut seed[..]);
            crate::vault::secret_set(KEY_NAME, &b64(&seed[..]))?;
        }
    }
    Ok(seed)
}

/// The report body for the saved plan: counts, fingerprint and audit chain head. No names.
pub fn body(data: &Path) -> Result<String> {
    let job = crate::job::Job::view(data)?.context("No saved plan yet.")?;
    let p = job.progress();
    let skipped = job.entries.iter().filter(|e| e.status == crate::job::Status::Skipped).count();
    let verified = job.entries.iter().filter(|e| e.status == crate::job::Status::Verified).count();
    let audit = crate::audit::verify(data)?;
    let body = json!({
        "format": FORMAT,
        "generated_at": crate::audit::now(),
        "app_version": env!("CARGO_PKG_VERSION"),
        "plan": { "id": job.id, "fingerprint": crate::approve::fingerprint(&job), "rules_revision": job.rule_revision },
        "policy_pack_sha256": crate::pack_sha256(crate::POLICIES),
        "accounts": { "source": job.source_email, "destination": job.dest_email },
        "items": { "planned": p.total, "skipped": skipped, "done": p.done, "verified": verified,
                   "verified_without_checksum": p.no_checksum, "failed": p.failed, "held": p.waiting },
        "complete": p.total > 0 && verified == p.total,
        "audit_log": { "lines": audit.lines, "intact": audit.intact(), "breaks": audit.breaks, "cut": audit.cut,
                       "before_chain": audit.before_chain, "unreadable": audit.unreadable, "head_sha256": audit.head },
    });
    Ok(serde_json::to_string_pretty(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signed_report_checks_out_and_any_change_breaks_it() {
        let seed = [7u8; 64];
        let body = json!({"format": FORMAT, "items": {"planned": 3, "verified": 3}}).to_string();
        let s = sign(&body, &seed).unwrap();
        assert_eq!(s.signer, signer(&seed), "the same seed signs as the same device");
        assert_eq!(verify(&s, None).unwrap()["items"]["verified"], 3);
        assert!(verify(&s, Some(&s.signer.line())).is_ok());
        // A different expected signer is refused even though the signatures hold.
        assert!(verify(&s, Some(&signer(&[8u8; 64]).line())).is_err());
        // Any edit to the body breaks both signatures.
        let edited = Signed { body: s.body.replace('3', "4"), ..s.clone() };
        assert!(verify(&edited, None).is_err());
        // One valid signature is not enough: swap in another key's Ed25519 signature.
        let other = sign(&body, &[9u8; 64]).unwrap();
        assert!(verify(&Signed { ed25519: other.ed25519.clone(), ..s.clone() }, None).is_err());
        assert!(verify(&Signed { ml_dsa_65: other.ml_dsa_65.clone(), ..s.clone() }, None).is_err());
        // Something that is not a report, signed by a real key, is still refused.
        assert!(verify(&sign("{}", &seed).unwrap(), None).is_err());
        // Garbage in every field is an error, not a panic.
        assert!(verify(&Signed { signer: Signer { ml_dsa_65: "AA==".into(), ed25519: "!!".into() }, ..s }, None).is_err());
    }
}
