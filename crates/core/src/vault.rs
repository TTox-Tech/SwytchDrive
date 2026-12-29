//! Local secrets and encryption.
//!
//! * At rest: the move manifest (file names, ids, emails) is sealed with XChaCha20-Poly1305
//!   under a random 256-bit data key kept in the OS keychain (Secret Service / Windows
//!   Credential Manager / macOS Keychain). 256-bit symmetric keys stay strong against quantum
//!   attacks. Each file (format `SDV2`) names its key by id and is bound to its purpose (what
//!   it is and, for job rows, which job and row) as associated data, so a file or a row can't be
//!   swapped for another. `rotate` makes a new data key; retired keys stay readable.
//! * Leaving this machine: `seal`/`open` use a hybrid post-quantum KEM, X25519 + ML-KEM-768
//!   (FIPS 203), combined with HKDF-SHA256. Both would have to break to read the data, so a
//!   recorded file can't be "harvested now, decrypted later".
//! * Headless machines without a keychain: set SWYTCHDRIVE_PASSPHRASE; secrets (tokens, agent
//!   keys and the data key itself) become 0600 files under $SWYTCHDRIVE_HOME/secrets, sealed
//!   with a key derived from the passphrase with Argon2id.

use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{aead::{Aead, Payload}, KeyInit, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use ml_kem::{ml_kem_768, Decapsulate, Encapsulate, Kem, KeyExport, MlKem768};
use rand_core::{OsRng, RngCore};
use sha2::Sha256;
use zeroize::Zeroizing;

const SERVICE: &str = "swytchdrive";
const MAGIC_LOCAL: &[u8; 4] = b"SDV1"; // before purpose binding; still read, and used for secret files
const MAGIC_V2: &[u8; 4] = b"SDV2"; // "SDV2" || key id (8) || nonce (24) || ciphertext; AAD = magic || key id || purpose
const KID_LEN: usize = 8;
const DATA_KEY: &str = "state-key";
const RETIRED_LIST: &str = "state-key-retired"; // retired key ids, oldest first, comma separated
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
/// The VM container gets it as a mounted secret (SWYTCHDRIVE_PASSPHRASE_FILE), so it is in no
/// container setting and no process's environment.
fn passphrase() -> Option<String> {
    let typed = std::env::var("SWYTCHDRIVE_PASSPHRASE").ok().filter(|p| !p.is_empty());
    typed.or_else(|| {
        let text = std::fs::read_to_string(std::env::var_os("SWYTCHDRIVE_PASSPHRASE_FILE")?).ok()?;
        Some(text.trim_end_matches(['\r', '\n']).to_owned()).filter(|p| !p.is_empty())
    })
}

fn secret_file(name: &str) -> Result<std::path::PathBuf> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        bail!("bad secret name");
    }
    let base = match std::env::var_os("SWYTCHDRIVE_HOME") {
        Some(h) => std::path::PathBuf::from(h),
        // Tests never touch the real data folder's secrets.
        #[cfg(test)]
        None => std::env::temp_dir().join(format!("sd-test-secrets-{}", std::process::id())),
        #[cfg(not(test))]
        None => directories::ProjectDirs::from("tech", "TTox", "SwytchDrive").ok_or_else(|| anyhow!("no home folder"))?.data_dir().to_path_buf(),
    };
    Ok(base.join("secrets").join(name))
}

/// The keychain entry of a secret. The names are the ones the `keyring` 3 crate used, so entries
/// saved by older versions still open: on Linux the attributes service, username and
/// target=default, on Windows the target name "<name>.swytchdrive".
fn keychain(name: &str) -> keyring_core::Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;
    #[cfg(target_os = "linux")]
    return dbus_secret_service_keyring_store::Store::new()?.build(SERVICE, name, Some(&[("target", "default")].into()));
    #[cfg(windows)]
    return windows_native_keyring_store::Store::new()?.build(SERVICE, name, None);
    #[cfg(target_os = "macos")]
    return apple_native_keyring_store::keychain::Store::new()?.build(SERVICE, name, None);
}

pub fn secret_get(name: &str) -> Result<Option<String>> {
    if passphrase().is_some() {
        return match std::fs::read(secret_file(name)?) {
            Ok(b) => Ok(Some(String::from_utf8(unlock_v1(&b)?)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        };
    }
    match keychain(name).and_then(|e| e.get_password()) {
        Ok(s) => Ok(Some(s)),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow!("keychain: {e}")),
    }
}

pub fn secret_set(name: &str, value: &str) -> Result<()> {
    if passphrase().is_some() {
        let path = secret_file(name)?;
        let dir = path.parent().context("no folder")?;
        std::fs::create_dir_all(dir)?;
        #[cfg(unix)]
        std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        return crate::files::write(&path, &lock_v1(value.as_bytes())?);
    }
    keychain(name).and_then(|e| e.set_password(value)).map_err(|e| anyhow!("keychain: {e}"))
}

pub fn secret_delete(name: &str) -> Result<()> {
    if passphrase().is_some() {
        return match std::fs::remove_file(secret_file(name)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        };
    }
    match keychain(name).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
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
    if let Some(k) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&(id, *salt)) {
        return Ok(k.clone());
    }
    let mut k = Zeroizing::new([0u8; 32]);
    argon2::Argon2::default().hash_password_into(pass.as_bytes(), salt, &mut *k).map_err(|e| anyhow!("argon2: {e}"))?;
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert((id, *salt), k.clone());
    Ok(k)
}

/// One salt per process for new local files, so the cached key is reused across saves.
fn process_salt() -> [u8; 16] {
    static SALT: std::sync::OnceLock<[u8; 16]> = std::sync::OnceLock::new();
    *SALT.get_or_init(rand_bytes::<16>)
}

/// The data key's id: 8 bytes of SHA-256 over a label and the key. Says which key a file
/// needs without saying anything about the key.
fn key_id(key: &[u8; 32]) -> [u8; KID_LEN] {
    let mut h = <Sha256 as sha2::Digest>::new();
    sha2::Digest::update(&mut h, b"swytchdrive state key id v1");
    sha2::Digest::update(&mut h, key);
    let d = sha2::Digest::finalize(h);
    d[..KID_LEN].try_into().expect("8 of 32 bytes")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn retired_name(kid: &[u8; KID_LEN]) -> String {
    format!("{DATA_KEY}-{}", hex(kid))
}

fn decode_key(b64: &str) -> Result<Key> {
    let v = Zeroizing::new(B64.decode(b64)?);
    let mut k = Zeroizing::new([0u8; 32]);
    k.copy_from_slice(v.get(..32).ok_or_else(|| anyhow!("bad state key"))?);
    Ok(k)
}

/// Data keys this process has used, by id. The current one is cached so a move that saves
/// thousands of times asks the keychain once.
struct Keys {
    current: Option<[u8; KID_LEN]>,
    known: std::collections::HashMap<[u8; KID_LEN], Key>,
}

fn keys() -> &'static std::sync::Mutex<Keys> {
    static KEYS: std::sync::OnceLock<std::sync::Mutex<Keys>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| std::sync::Mutex::new(Keys { current: None, known: Default::default() }))
}

/// Held while the first data key is made, by one process at a time.
fn first_key_lock() -> Result<std::fs::File> {
    let path = secret_file("first-key")?.with_file_name("first-key.lock");
    std::fs::create_dir_all(path.parent().context("no folder")?)?;
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
    f.lock()?;
    Ok(f)
}

/// The current data key and its id; made on first use. On a headless machine it is a secret
/// file sealed with the passphrase key, like every other secret.
fn current_key() -> Result<(Key, [u8; KID_LEN])> {
    let mut keys = keys().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(kid) = keys.current {
        return Ok((keys.known[&kid].clone(), kid));
    }
    let saved = || secret_get(DATA_KEY).context("no OS keychain; set SWYTCHDRIVE_PASSPHRASE on headless machines");
    let key = match saved()? {
        Some(b) => decode_key(&b)?,
        None => {
            // The app and the CLI can both start for the first time at once. One makes the key and
            // the other waits and reads it, or files sealed with the loser's key never open (F-222).
            let _one = first_key_lock()?;
            match saved()? {
                Some(b) => decode_key(&b)?,
                None => {
                    let k = Zeroizing::new(rand_bytes::<32>());
                    secret_set(DATA_KEY, &B64.encode(*k))?;
                    k
                }
            }
        }
    };
    let kid = key_id(&key);
    keys.known.insert(kid, key.clone());
    keys.current = Some(kid);
    Ok((key, kid))
}

/// The key a file names: the current one, or a retired one kept after `rotate`.
fn key_by_id(kid: &[u8; KID_LEN]) -> Result<Key> {
    let (cur, cur_id) = current_key()?;
    if &cur_id == kid {
        return Ok(cur);
    }
    let mut keys = keys().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = keys.known.get(kid) {
        return Ok(k.clone());
    }
    let b = secret_get(&retired_name(kid))?.ok_or_else(|| anyhow!("this file needs a data key this device no longer has (key {})", hex(kid)))?;
    let k = decode_key(&b)?;
    ensure!(&key_id(&k) == kid, "the saved key {} does not match its id", hex(kid));
    keys.known.insert(*kid, k.clone());
    Ok(k)
}

/// Tests that switch homes or passphrases start from a clean key cache.
#[cfg(test)]
pub(crate) fn forget_keys() {
    let mut keys = keys().lock().unwrap_or_else(|e| e.into_inner());
    keys.current = None;
    keys.known.clear();
}

/// The current data key's id, for status lines and diagnostics.
pub fn key_id_hex() -> Result<String> {
    Ok(hex(&current_key()?.1))
}

/// Make a new data key for everything written from now on. The old key is kept first, under
/// its id, so files and audit lines written with it still open. Returns (old id, new id).
/// Rewriting files with the new key is `crate::keys::rekey`.
pub fn rotate() -> Result<(String, String)> {
    let (old, old_id) = current_key()?;
    secret_set(&retired_name(&old_id), &B64.encode(*old))?;
    let mut list = list_retired()?;
    if !list.contains(&old_id) {
        list.push(old_id);
        secret_set(RETIRED_LIST, &list.iter().map(|k| hex(k)).collect::<Vec<_>>().join(","))?;
    }
    let new = Zeroizing::new(rand_bytes::<32>());
    secret_set(DATA_KEY, &B64.encode(*new))?;
    let new_id = key_id(&new);
    let mut keys = keys().lock().unwrap_or_else(|e| e.into_inner());
    keys.known.insert(new_id, new);
    keys.current = Some(new_id);
    Ok((hex(&old_id), hex(&new_id)))
}

fn aead(key: &[u8; 32], plain: &[u8], aad: &[u8]) -> Result<(Vec<u8>, [u8; 24])> {
    let nonce = rand_bytes::<24>();
    let ct = XChaCha20Poly1305::new(key.into())
        .encrypt(&XNonce::from(nonce), Payload { msg: plain, aad })
        .map_err(|_| anyhow!("encrypt failed"))?;
    Ok((ct, nonce))
}

fn unaead(key: &[u8; 32], nonce: &[u8], ct: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    let nonce = XNonce::try_from(nonce).map_err(|_| anyhow!("bad nonce"))?;
    XChaCha20Poly1305::new(key.into())
        .decrypt(&nonce, Payload { msg: ct, aad })
        .map_err(|_| anyhow!("cannot decrypt: wrong key, a file from another place, or the file was changed"))
}

fn aad(kid: &[u8; KID_LEN], purpose: &str) -> Vec<u8> {
    [MAGIC_V2.as_slice(), kid, purpose.as_bytes()].concat()
}

/// Encrypt for this machine, bound to `purpose`: what the data is and where it belongs (for
/// example `scan` or `job:<id>:row:<n>`). It opens only with the same purpose.
pub fn lock_for(purpose: &str, plain: &[u8]) -> Result<Vec<u8>> {
    let (key, kid) = current_key()?;
    let (ct, nonce) = aead(&key, plain, &aad(&kid, purpose))?;
    Ok([MAGIC_V2.as_slice(), &kid, &nonce, &ct].concat())
}

/// Open what `lock_for` wrote with the same purpose. Files from before purpose binding (`SDV1`)
/// still open; they are rewritten in the new form on their next save.
pub fn unlock_for(purpose: &str, data: &[u8]) -> Result<Vec<u8>> {
    match data.get(..4) {
        Some(m) if m == MAGIC_LOCAL => unlock_v1(data),
        Some(m) if m == MAGIC_V2 => {
            ensure!(data.len() >= 4 + KID_LEN + 24 + 16, "truncated");
            let kid: [u8; KID_LEN] = data[4..4 + KID_LEN].try_into()?;
            let key = key_by_id(&kid)?;
            unaead(&key, &data[4 + KID_LEN..4 + KID_LEN + 24], &data[4 + KID_LEN + 24..], &aad(&kid, purpose))
        }
        _ => bail!("not a SwytchDrive state file"),
    }
}

/// Re-encrypt with the current key, same purpose. Used after `rotate`.
pub fn rewrap(purpose: &str, data: &[u8]) -> Result<Vec<u8>> {
    lock_for(purpose, &Zeroizing::new(unlock_for(purpose, data)?))
}

/// The older format, still used for secret files on headless machines (they hold the data key,
/// so they can't use it). Kind 1 = the keychain data key, kind 2 = a passphrase-derived key.
fn lock_v1(plain: &[u8]) -> Result<Vec<u8>> {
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
            current_key()?.0
        }
    };
    let (ct, nonce) = aead(&key, plain, b"")?;
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Tests that need a file in the older format, as an earlier version wrote it.
#[cfg(test)]
pub(crate) fn lock_v1_for_tests(plain: &[u8]) -> Result<Vec<u8>> {
    lock_v1(plain)
}

fn unlock_v1(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 5 + 24 || &data[..4] != MAGIC_LOCAL {
        bail!("not a SwytchDrive state file");
    }
    let (key, rest) = match data[4] {
        // Before rotation existed there was one keychain key; it is the first data key.
        1 => (first_key()?, &data[5..]),
        2 => {
            let p = passphrase().ok_or_else(|| anyhow!("this file needs SWYTCHDRIVE_PASSPHRASE"))?;
            let salt: [u8; 16] = data.get(5..21).ok_or_else(|| anyhow!("truncated"))?.try_into()?;
            (passphrase_key(&p, &salt)?, &data[21..])
        }
        _ => bail!("unknown key type"),
    };
    if rest.len() < 24 {
        bail!("truncated");
    }
    unaead(&key, &rest[..24], &rest[24..], b"")
}

/// The data key that `SDV1` kind 1 files were written with: the device's first one. After a
/// rotation that is the oldest retired key.
fn first_key() -> Result<Key> {
    match list_retired()?.first() {
        Some(kid) => key_by_id(kid),
        None => Ok(current_key()?.0),
    }
}

/// Retired data key ids, oldest first. Kept as a small list next to the keys.
fn list_retired() -> Result<Vec<[u8; KID_LEN]>> {
    Ok(secret_get(RETIRED_LIST)?.unwrap_or_default().split(',').filter_map(|h| {
        let b: Vec<u8> = (0..h.len()).step_by(2).filter_map(|i| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect();
        b.try_into().ok()
    }).collect())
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
    let (body, nonce) = aead(&key, plain, b"")?;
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
    unaead(&key, nonce, body, b"")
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

/// A test that seals or opens files: a passphrase is set for as long as the guard lives.
#[cfg(test)]
pub(crate) fn test_key() -> std::sync::MutexGuard<'static, ()> {
    let guard = TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "correct horse");
    guard
}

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
        let opened = unlock_for("any", &locked);
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "wrong passphrase");
        let wrong = unlock_for("any", &locked);
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        assert_eq!(opened.unwrap(), b"locked before the crypto crate upgrade");
        assert!(wrong.is_err());
    }

    /// Run by tests/keychain.sh, which starts a private GNOME Keyring and saves `kept` in it the
    /// way the `keyring` 3 crate did.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a Secret Service; run tests/keychain.sh"]
    fn the_keychain_opens_entries_from_older_versions() {
        assert_eq!(secret_get("kept").unwrap().as_deref(), Some("from keyring 3"));
        secret_set("kept", "changed").unwrap(); // the same entry, not a second one
        assert_eq!(secret_get("kept").unwrap().as_deref(), Some("changed"));
        secret_delete("kept").unwrap();
        assert_eq!(secret_get("kept").unwrap(), None);
        secret_delete("kept").unwrap(); // already gone is fine
        secret_set("new", "saved now").unwrap(); // the script looks for it from outside
    }

    #[test]
    fn the_passphrase_can_come_from_a_file() {
        let _env = TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), "from a file\n").unwrap();
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE_FILE", f.path());
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        let from_file = passphrase();
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "typed");
        let typed = passphrase();
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        std::env::remove_var("SWYTCHDRIVE_PASSPHRASE_FILE");
        assert_eq!((from_file.as_deref(), typed.as_deref()), (Some("from a file"), Some("typed")));
    }

    /// A fresh home and passphrase, with a clean key cache; restored on drop.
    struct Home {
        _env: std::sync::MutexGuard<'static, ()>,
        dir: tempfile::TempDir,
    }
    impl Home {
        fn new(pass: &str) -> Self {
            let env = TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
            let dir = tempfile::tempdir().unwrap();
            std::env::set_var("SWYTCHDRIVE_HOME", dir.path());
            std::env::set_var("SWYTCHDRIVE_PASSPHRASE", pass);
            forget_keys();
            Home { _env: env, dir }
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            forget_keys();
            std::env::remove_var("SWYTCHDRIVE_HOME");
            std::env::remove_var("SWYTCHDRIVE_PASSPHRASE");
        }
    }

    /// F-187: keeping one Swytchcode sign-in removes the other, and only once the kept one is there.
    #[cfg(unix)]
    #[test]
    fn one_swytchcode_sign_in_is_kept() {
        use crate::{methods::Methods, swy::Swy, Ctx, SignIn};
        use std::os::unix::fs::PermissionsExt;
        let home = Home::new("correct horse");
        let dir = home.dir.path();
        // Signed in while the file `in` exists. A key in the environment would be a mistake here.
        let (bin, signed_in) = (dir.join("swy"), dir.join("in"));
        std::fs::write(&bin, format!("#!/bin/sh\n[ -z \"$SWYTCHCODE_TOKEN\" ] || exit 9\ncase $1 in\nwhoami) [ -f '{0}' ] && printf 'auth: user session\\nemail: a@example.org\\nsession: valid\\n' ;;\nlogout) rm -f '{0}' ;;\nesac\nexit 0\n", signed_in.display())).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let open = || Ctx {
            data_dir: dir.into(),
            config_dir: dir.into(),
            swy: Swy { bin: bin.clone(), project: dir.into(), token: secret_get("swytchcode-token").unwrap(), audit_dir: None, env: vec![] },
            methods: Methods::load(&dir.join("methods.toml")).unwrap(),
        };
        let both = || {
            std::fs::write(&signed_in, "").unwrap();
            secret_set("swytchcode-token", "key").unwrap();
        };

        both();
        assert_eq!(open().active_session(), None, "a key is used first");
        open().keep_sign_in(SignIn::Browser).unwrap();
        assert_eq!(secret_get("swytchcode-token").unwrap(), None);
        assert_eq!(open().active_session().as_deref(), Some("a@example.org"));
        assert!(open().keep_sign_in(SignIn::Key).is_err(), "no key to keep");
        assert!(signed_in.exists());

        both();
        open().keep_sign_in(SignIn::Key).unwrap();
        assert!(!signed_in.exists());
        assert!(open().keep_sign_in(SignIn::Browser).is_err(), "no browser sign-in to keep");
        assert_eq!(secret_get("swytchcode-token").unwrap().as_deref(), Some("key"));
    }

    #[test]
    fn passphrase_lock_round_trip() {
        let home = Home::new("correct horse");
        let locked = lock_for("scan", b"state").unwrap();
        assert_eq!(&locked[..4], MAGIC_V2);
        assert_eq!(unlock_for("scan", &locked).unwrap(), b"state");

        // The headless secret store holds secrets, and the data key, sealed with the passphrase.
        assert_eq!(secret_get("swytchcode-token").unwrap(), None);
        secret_set("swytchcode-token", "tok").unwrap();
        let raw = std::fs::read(home.dir.path().join("secrets/swytchcode-token")).unwrap();
        assert!(!raw.windows(3).any(|w| w == b"tok"), "secret must not be stored in clear");
        assert_eq!(secret_get("swytchcode-token").unwrap().as_deref(), Some("tok"));
        assert!(secret_set("../x", "v").is_err());
        secret_delete("swytchcode-token").unwrap();
        assert_eq!(secret_get("swytchcode-token").unwrap(), None);
        assert!(home.dir.path().join("secrets/state-key").exists());

        // Another passphrase can't open the data key, so it can't open the file either.
        std::env::set_var("SWYTCHDRIVE_PASSPHRASE", "wrong");
        forget_keys();
        assert!(unlock_for("scan", &locked).is_err());
    }

    #[test]
    fn a_file_opens_only_for_its_own_purpose_and_unchanged() {
        let _home = Home::new("correct horse");
        let row = lock_for("job:j1:row:3", b"entry").unwrap();
        assert_eq!(unlock_for("job:j1:row:3", &row).unwrap(), b"entry");
        // Moved to another row, another job or another kind of file: refused.
        for other in ["job:j1:row:4", "job:j2:row:3", "scan", ""] {
            assert!(unlock_for(other, &row).is_err(), "{other}");
        }
        // Any changed byte (key id, nonce or body) is refused.
        for at in [5, 4 + KID_LEN + 1, row.len() - 1] {
            let mut bad = row.clone();
            bad[at] ^= 1;
            assert!(unlock_for("job:j1:row:3", &bad).is_err(), "byte {at}");
        }
        // Invert only the version byte. Reject the header before parsing the nonce.
        let mut alien = row.clone();
        alien[3] = !alien[3];
        let err = unlock_for("job:j1:row:3", &alien).unwrap_err();
        assert_eq!(err.to_string(), "not a SwytchDrive state file");
    }

    #[test]
    fn rotation_makes_a_new_key_and_older_files_still_open() {
        let _home = Home::new("correct horse");
        let v1 = lock_v1(b"before purposes").unwrap();
        let old = lock_for("scan", b"before rotation").unwrap();
        // An SDV1 file from a keychain machine (kind 1) was sealed with the first data key.
        let first = current_key().unwrap().0;
        let (ct, nonce) = aead(&first, b"kind one", b"").unwrap();
        let kind1 = [MAGIC_LOCAL.as_slice(), &[1], &nonce, &ct].concat();

        let before = key_id_hex().unwrap();
        let (retired, now) = rotate().unwrap();
        assert_eq!(retired, before);
        assert_ne!(now, before);
        let new = lock_for("scan", b"after rotation").unwrap();
        assert_eq!(hex(&new[4..4 + KID_LEN]), now);

        // A fresh process (no cache) still opens all of them, and rewrap moves one to the new key.
        forget_keys();
        assert_eq!(unlock_for("scan", &old).unwrap(), b"before rotation");
        assert_eq!(unlock_for("scan", &new).unwrap(), b"after rotation");
        assert_eq!(unlock_for("anything", &v1).unwrap(), b"before purposes");
        assert_eq!(unlock_for("anything", &kind1).unwrap(), b"kind one");
        let moved = rewrap("scan", &old).unwrap();
        assert_eq!(hex(&moved[4..4 + KID_LEN]), now);
        assert_eq!(unlock_for("scan", &moved).unwrap(), b"before rotation");

        // A second rotation keeps both earlier keys.
        rotate().unwrap();
        forget_keys();
        assert_eq!(unlock_for("scan", &old).unwrap(), b"before rotation");
        assert_eq!(unlock_for("anything", &kind1).unwrap(), b"kind one");
        assert_eq!(list_retired().unwrap().len(), 2);
    }
}
