//! Local secrets and encryption.
//!
//! * At rest: the move manifest (file names, ids, emails) is sealed with XChaCha20-Poly1305
//!   under a 256-bit key kept in the OS keychain (Secret Service / Windows Credential Manager /
//!   macOS Keychain). 256-bit symmetric keys stay strong against quantum attacks.
//! * Leaving this machine: `seal`/`open` use a hybrid post-quantum KEM, X25519 + ML-KEM-768
//!   (FIPS 203), combined with HKDF-SHA256. Both would have to break to read the data, so a
//!   recorded file can't be "harvested now, decrypted later".
//! * Headless machines without a keychain: set SWYTCHDRIVE_PASSPHRASE; the key is derived with
//!   Argon2id instead, and secrets (tokens, agent keys) become sealed 0600 files under
//!   $SWYTCHDRIVE_HOME/secrets.

use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{aead::Aead, KeyInit, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use ml_kem::{ml_kem_768, Decapsulate, Encapsulate, Kem, KeyExport, MlKem768};
use rand_core::{OsRng, RngCore};
use sha2::Sha256;
use zeroize::Zeroizing;

const SERVICE: &str = "swytchdrive";
const MAGIC_LOCAL: &[u8; 4] = b"SDV1";
const MAGIC_SEAL: &[u8; 4] = b"SDS1";
const EK_LEN: usize = 1184; // ML-KEM-768 encapsulation key
const CT_LEN: usize = 1088; // ML-KEM-768 ciphertext
const SEED_LEN: usize = 64; // ML-KEM decapsulation key as its FIPS 203 seed (d || z)
const EXPANDED_DK_LEN: usize = 2400; // older secrets: the expanded ML-KEM-768 decapsulation key

type Key = Zeroizing<[u8; 32]>;

fn rand_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

// ---------- keychain (or encrypted files on headless machines) ----------

/// Headless mode: no keychain, so secrets are files sealed with the passphrase key (mode 0600).
fn passphrase() -> Option<String> {
    std::env::var("SWYTCHDRIVE_PASSPHRASE").ok().filter(|p| !p.is_empty())
}

fn secret_file(name: &str) -> Result<std::path::PathBuf> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        bail!("bad secret name");
    }
    let base = match std::env::var_os("SWYTCHDRIVE_HOME") {
        Some(h) => std::path::PathBuf::from(h),
        None => directories::ProjectDirs::from("tech", "TTox", "SwytchDrive").ok_or_else(|| anyhow!("no home folder"))?.data_dir().to_path_buf(),
    };
    Ok(base.join("secrets").join(name))
}

pub fn secret_get(name: &str) -> Result<Option<String>> {
    if passphrase().is_some() {
        return match std::fs::read(secret_file(name)?) {
            Ok(b) => Ok(Some(String::from_utf8(unlock(&b)?)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        };
    }
    match keyring::Entry::new(SERVICE, name)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow!("keychain: {e}")),
    }
}

pub fn secret_set(name: &str, value: &str) -> Result<()> {
    if passphrase().is_some() {
        let path = secret_file(name)?;
        let dir = path.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            o.mode(0o600);
        }
        use std::io::Write;
        return o.open(path)?.write_all(&lock(value.as_bytes())?).map_err(Into::into);
    }
    keyring::Entry::new(SERVICE, name)?.set_password(value).map_err(|e| anyhow!("keychain: {e}"))
}

pub fn secret_delete(name: &str) -> Result<()> {
    if passphrase().is_some() {
        return match std::fs::remove_file(secret_file(name)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        };
    }
    match keyring::Entry::new(SERVICE, name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(anyhow!("keychain: {e}")),
    }
}

// ---------- at rest ----------

fn passphrase_key(pass: &str, salt: &[u8; 16]) -> Result<Key> {
    // Argon2 is slow on purpose (tens of ms). A move saves its state thousands of times, so
    // keep each derived key for the life of the process, keyed by passphrase hash and salt.
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Cache = Mutex<HashMap<([u8; 32], [u8; 16]), Key>>; // (sha256(passphrase), salt) -> key
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let id: [u8; 32] = <Sha256 as sha2::Digest>::digest(pass.as_bytes()).into();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(k) = cache.lock().unwrap().get(&(id, *salt)) {
        return Ok(k.clone());
    }
    let mut k = Zeroizing::new([0u8; 32]);
    argon2::Argon2::default().hash_password_into(pass.as_bytes(), salt, &mut *k).map_err(|e| anyhow!("argon2: {e}"))?;
    cache.lock().unwrap().insert((id, *salt), k.clone());
    Ok(k)
}

/// One salt per process for new local files, so the cached key is reused across saves.
fn process_salt() -> [u8; 16] {
    static SALT: std::sync::OnceLock<[u8; 16]> = std::sync::OnceLock::new();
    *SALT.get_or_init(rand_bytes::<16>)
}

fn keychain_key() -> Result<Key> {
    // One keychain round-trip per process, not one per save.
    static KEY: std::sync::OnceLock<Key> = std::sync::OnceLock::new();
    if let Some(k) = KEY.get() {
        return Ok(k.clone());
    }
    let k = keychain_key_uncached()?;
    Ok(KEY.get_or_init(|| k).clone())
}

fn keychain_key_uncached() -> Result<Key> {
    if let Some(b) = secret_get("state-key")? {
        let v = B64.decode(b)?;
        let mut k = Zeroizing::new([0u8; 32]);
        k.copy_from_slice(v.get(..32).ok_or_else(|| anyhow!("bad state key"))?);
        return Ok(k);
    }
    let k = Zeroizing::new(rand_bytes::<32>());
    secret_set("state-key", &B64.encode(*k))?;
    Ok(k)
}

fn aead(key: &[u8; 32], plain: &[u8]) -> Result<(Vec<u8>, [u8; 24])> {
    let nonce = rand_bytes::<24>();
    let ct = XChaCha20Poly1305::new(key.into()).encrypt(&XNonce::from(nonce), plain).map_err(|_| anyhow!("encrypt failed"))?;
    Ok((ct, nonce))
}

fn unaead(key: &[u8; 32], nonce: &[u8], ct: &[u8]) -> Result<Vec<u8>> {
    let nonce = XNonce::try_from(nonce).map_err(|_| anyhow!("bad nonce"))?;
    XChaCha20Poly1305::new(key.into())
        .decrypt(&nonce, ct)
        .map_err(|_| anyhow!("cannot decrypt: wrong key or the file was changed"))
}

/// Encrypt for this machine.
pub fn lock(plain: &[u8]) -> Result<Vec<u8>> {
    let mut out = MAGIC_LOCAL.to_vec();
    let key = match passphrase() {
        Some(p) => {
            let salt = process_salt();
            out.push(2);
            out.extend_from_slice(&salt);
            passphrase_key(&p, &salt)?
        }
        _ => {
            out.push(1);
            keychain_key().context("no OS keychain; set SWYTCHDRIVE_PASSPHRASE on headless machines")?
        }
    };
    let (ct, nonce) = aead(&key, plain)?;
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn unlock(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 5 + 24 || &data[..4] != MAGIC_LOCAL {
        bail!("not a SwytchDrive state file");
    }
    let (key, rest) = match data[4] {
        1 => (keychain_key()?, &data[5..]),
        2 => {
            let p = std::env::var("SWYTCHDRIVE_PASSPHRASE").map_err(|_| anyhow!("this file needs SWYTCHDRIVE_PASSPHRASE"))?;
            let salt: [u8; 16] = data.get(5..21).ok_or_else(|| anyhow!("truncated"))?.try_into()?;
            (passphrase_key(&p, &salt)?, &data[21..])
        }
        _ => bail!("unknown key type"),
    };
    if rest.len() < 24 {
        bail!("truncated");
    }
    unaead(&key, &rest[..24], &rest[24..])
}

// ---------- post-quantum hybrid seal ----------

/// A recipient key pair. The public part is shareable text; the secret stays in the keychain.
pub struct Recipient {
    pub public: String,
    secret: Zeroizing<Vec<u8>>, // x25519 secret (32) || ML-KEM seed (64)
}

pub fn keygen() -> Recipient {
    let x_sk = x25519_dalek::StaticSecret::from(random32());
    let x_pk = x25519_dalek::PublicKey::from(&x_sk);
    let (dk, ek) = MlKem768::generate_keypair();
    let mut public = x_pk.as_bytes().to_vec();
    public.extend_from_slice(&ek.to_bytes());
    let mut secret = Zeroizing::new(x_sk.to_bytes().to_vec());
    secret.extend_from_slice(&Zeroizing::new(dk.to_bytes()));
    Recipient { public: format!("sdpk1:{}", B64.encode(public)), secret }
}

impl Recipient {
    pub fn secret_b64(&self) -> Zeroizing<String> {
        Zeroizing::new(B64.encode(&*self.secret))
    }
}

fn hybrid_key(x_ss: &[u8], kem_ss: &[u8], eph: &[u8], ct: &[u8]) -> Result<Key> {
    let mut ikm = Zeroizing::new(x_ss.to_vec());
    ikm.extend_from_slice(kem_ss);
    let mut salt = eph.to_vec();
    salt.extend_from_slice(ct);
    let mut k = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&salt), &ikm).expand(b"swytchdrive-seal-v1 x25519+mlkem768", &mut *k).map_err(|_| anyhow!("hkdf"))?;
    Ok(k)
}

/// Encrypt `plain` so only the holder of `public` (an `sdpk1:` key) can read it.
pub fn seal(public: &str, plain: &[u8]) -> Result<Vec<u8>> {
    let raw = B64.decode(public.strip_prefix("sdpk1:").ok_or_else(|| anyhow!("not a SwytchDrive public key"))?)?;
    if raw.len() != 32 + EK_LEN {
        bail!("public key has the wrong length");
    }
    let x_pk: [u8; 32] = raw[..32].try_into()?;
    let ek_bytes = ml_kem::Key::<ml_kem_768::EncapsulationKey>::try_from(&raw[32..]).map_err(|_| anyhow!("bad ML-KEM key"))?;
    let ek = ml_kem_768::EncapsulationKey::new(&ek_bytes).map_err(|_| anyhow!("bad ML-KEM key"))?;

    let eph = x25519_dalek::StaticSecret::from(random32()); // used once, then dropped (zeroized)
    let eph_pk = x25519_dalek::PublicKey::from(&eph);
    let x_ss = eph.diffie_hellman(&x25519_dalek::PublicKey::from(x_pk));
    let (ct, kem_ss) = ek.encapsulate();
    let kem_ss = Zeroizing::new(kem_ss);

    let key = hybrid_key(x_ss.as_bytes(), &kem_ss, eph_pk.as_bytes(), &ct)?;
    let (body, nonce) = aead(&key, plain)?;
    let mut out = MAGIC_SEAL.to_vec();
    out.extend_from_slice(eph_pk.as_bytes());
    out.extend_from_slice(&ct);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn open(secret_b64: &str, data: &[u8]) -> Result<Vec<u8>> {
    let secret = Zeroizing::new(B64.decode(secret_b64.trim())?);
    if secret.len() < 32 || data.len() < 4 + 32 + CT_LEN + 24 || &data[..4] != MAGIC_SEAL {
        bail!("not a sealed SwytchDrive file, or wrong key");
    }
    let x_sk = x25519_dalek::StaticSecret::from(<[u8; 32]>::try_from(&secret[..32])?);
    let dk = ml_kem_secret(&secret[32..])?;

    let eph: [u8; 32] = data[4..36].try_into()?;
    let ct_bytes = &data[36..36 + CT_LEN];
    let nonce = &data[36 + CT_LEN..36 + CT_LEN + 24];
    let body = &data[36 + CT_LEN + 24..];

    let x_ss = x_sk.diffie_hellman(&x25519_dalek::PublicKey::from(eph));
    let ct = ml_kem_768::Ciphertext::try_from(ct_bytes).map_err(|_| anyhow!("bad ciphertext"))?;
    let kem_ss = Zeroizing::new(dk.decapsulate(&ct));
    let key = hybrid_key(x_ss.as_bytes(), &kem_ss, &eph, ct_bytes)?;
    unaead(&key, nonce, body)
}

/// New secrets keep the 64-byte FIPS 203 seed. Secrets made before ml-kem 0.3 hold the expanded
/// 2400-byte key; those still open, after the key's built-in hash check.
fn ml_kem_secret(raw: &[u8]) -> Result<ml_kem_768::DecapsulationKey> {
    match raw.len() {
        SEED_LEN => Ok(ml_kem_768::DecapsulationKey::from_seed(ml_kem::Seed::try_from(raw).map_err(|_| anyhow!("bad ML-KEM secret"))?)),
        EXPANDED_DK_LEN => {
            let enc = ml_kem::ExpandedDecapsulationKey::<MlKem768>::try_from(raw).map_err(|_| anyhow!("bad ML-KEM secret"))?;
            #[allow(deprecated)] // the only way to read keys saved in the older expanded form
            ml_kem_768::DecapsulationKey::from_expanded(&enc).map_err(|_| anyhow!("bad ML-KEM secret"))
        }
        _ => bail!("bad ML-KEM secret"),
    }
}

/// Tests that set SWYTCHDRIVE_* variables hold this, so they don't race each other.
#[cfg(test)]
pub(crate) static TEST_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn random32() -> [u8; 32] {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_seal_round_trip_and_tamper_detection() {
        let r = keygen();
        let sealed = seal(&r.public, b"manifest").unwrap();
        assert_eq!(open(&r.secret_b64(), &sealed).unwrap(), b"manifest");

        let mut bad = sealed.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(open(&r.secret_b64(), &bad).is_err());

        let other = keygen();
        assert!(open(&other.secret_b64(), &sealed).is_err());

        // New secrets hold the 64-byte FIPS 203 seed; a truncated secret is refused.
        let raw = B64.decode(r.secret_b64().as_str()).unwrap();
        assert_eq!(raw.len(), 32 + SEED_LEN);
        assert!(open(&B64.encode(&raw[..raw.len() - 1]), &sealed).is_err());
    }

    /// Files written before a crypto crate upgrade must still open after it. These were made
    /// with ml-kem 0.2, chacha20poly1305 0.10, sha2 0.10, hkdf 0.12 and argon2 0.5.
    #[test]
    fn files_from_earlier_crate_versions_still_open() {
        let _env = TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let secret = include_str!("testdata/vault-v1-secret.b64");
        let sealed = B64.decode(include_str!("testdata/vault-v1-sealed.b64").trim()).unwrap();
        assert_eq!(open(secret, &sealed).unwrap(), b"sealed before the crypto crate upgrade");

        let locked = B64.decode(include_str!("testdata/vault-v1-locked.b64").trim()).unwrap();
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "fixture passphrase");
        let opened = unlock(&locked);
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "wrong passphrase");
        let wrong = unlock(&locked);
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        assert_eq!(opened.unwrap(), b"locked before the crypto crate upgrade");
        assert!(wrong.is_err());
    }

    #[test]
    fn passphrase_lock_round_trip() {
        let _env = TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
        let locked = lock(b"state").unwrap();
        assert_eq!(unlock(&locked).unwrap(), b"state");

        // Same env, so the headless secret store is checked in this test (env is process-wide).
        let home = std::env::temp_dir().join(format!("sd-secrets-{}", std::process::id()));
        std::env::set_var("SWYTCHDRIVE_HOME", &home);
        assert_eq!(secret_get("swytchcode-token").unwrap(), None);
        secret_set("swytchcode-token", "tok").unwrap();
        let raw = std::fs::read(home.join("secrets/swytchcode-token")).unwrap();
        assert!(!raw.windows(3).any(|w| w == b"tok"), "secret must not be stored in clear");
        assert_eq!(secret_get("swytchcode-token").unwrap().as_deref(), Some("tok"));
        assert!(secret_set("../x", "v").is_err());
        secret_delete("swytchcode-token").unwrap();
        assert_eq!(secret_get("swytchcode-token").unwrap(), None);
        std::fs::remove_dir_all(&home).ok();
        std::env::remove_var("SWYTCHDRIVE_HOME");

        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "wrong");
        assert!(unlock(&locked).is_err());
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
    }
}

