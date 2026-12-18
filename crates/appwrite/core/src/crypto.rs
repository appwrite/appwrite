//! The `encrypt` database filter: AES-128-GCM, OpenSSL compatible.
//!
//! Stored values are JSON documents
//! `{"data":<base64>,"method":"aes-128-gcm","iv":<hex>,"tag":<hex>,"version":"1"}`
//! keyed by `_APP_OPENSSL_KEY_V<version>`. PHP's OpenSSL uses the key bytes
//! truncated (or zero-padded) to 16 bytes and no additional data.

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use base64::Engine;
use serde::{Deserialize, Serialize};

fn key_bytes(raw: &str) -> [u8; 16] {
    let mut key = [0u8; 16];
    let bytes = raw.as_bytes();
    let n = bytes.len().min(16);
    key[..n].copy_from_slice(&bytes[..n]);
    key
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    data: String,
    method: String,
    iv: String,
    tag: String,
    version: String,
}

/// Encrypts `plain` into the stored JSON document, recording the key's
/// `version` for decryption.
pub fn encrypt(key: &str, version: &str, plain: &[u8]) -> String {
    let cipher = Aes128Gcm::new(&key_bytes(key).into());
    let mut iv = [0u8; 12];
    let fresh = utopia_auth::random_bytes(iv.len());
    iv.copy_from_slice(&fresh);
    let mut buffer = plain.to_vec();
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buffer)
        .expect("AES-GCM encryption cannot fail for in-memory buffers");
    let envelope = Envelope {
        data: base64::engine::general_purpose::STANDARD.encode(&buffer),
        method: "aes-128-gcm".to_owned(),
        iv: hex::encode(iv),
        tag: hex::encode(tag),
        version: version.to_owned(),
    };
    // `json_encode(..., JSON_UNESCAPED_SLASHES)`; every value is ASCII.
    serde_json::to_string(&envelope).expect("the envelope serializes")
}

/// Decrypts a stored JSON document into the exact bytes it was made from, which need not be
/// UTF-8. `keys` resolves `version` to key material.
pub fn decrypt(stored: &str, keys: impl Fn(&str) -> Option<String>) -> Option<Vec<u8>> {
    let envelope: Envelope = serde_json::from_str(stored).ok()?;
    if envelope.method != "aes-128-gcm" {
        return None;
    }
    let key = keys(&envelope.version)?;
    let cipher = cipher(&key);
    let iv = hex::decode(&envelope.iv).ok()?;
    let tag = hex::decode(&envelope.tag).ok()?;
    if iv.len() != 12 || tag.len() != 16 {
        return None;
    }
    let mut buffer = decode(envelope.data.as_bytes())?;
    cipher.decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buffer, Tag::from_slice(&tag)).ok()?;
    Some(buffer)
}

/// `openssl_encrypt($plain, 'aes-128-gcm', $key, OPENSSL_RAW_DATA, $iv, $tag)`
/// with a random IV: the raw ciphertext, the IV and the tag.
pub fn seal(key: &str, plain: &[u8]) -> (Vec<u8>, [u8; 12], [u8; 16]) {
    let mut iv = [0u8; 12];
    let fresh = utopia_auth::random_bytes(iv.len());
    iv.copy_from_slice(&fresh);
    let mut buffer = plain.to_vec();
    let tag = cipher(key)
        .encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buffer)
        .expect("AES-GCM encryption cannot fail for in-memory buffers");
    let mut tag_bytes = [0u8; 16];
    tag_bytes.copy_from_slice(&tag);
    (buffer, iv, tag_bytes)
}

/// `openssl_decrypt()` of [`seal`]'s output; `None` when it does not open.
pub fn open(key: &str, data: &[u8], iv: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    if iv.len() != 12 || tag.len() != 16 {
        return None;
    }
    let mut buffer = data.to_vec();
    cipher(key).decrypt_in_place_detached(Nonce::from_slice(iv), b"", &mut buffer, Tag::from_slice(tag)).ok()?;
    Some(buffer)
}

/// `openssl_encrypt($plain, 'aes-128-gcm', $key, 0, $iv, $tag)` with a
/// random IV: options `0` gives the ciphertext base64-encoded, as Storage
/// writes encrypted files (`Buckets/Files/Create.php`).
pub fn seal_encoded(key: &str, plain: &[u8]) -> (Vec<u8>, [u8; 12], [u8; 16]) {
    let (data, iv, tag) = seal(key, plain);
    (base64::engine::general_purpose::STANDARD.encode(data).into_bytes(), iv, tag)
}

/// `openssl_decrypt($data, 'aes-128-gcm', $key, 0, $iv, $tag)`: [`open`] of
/// base64-encoded ciphertext ([`seal_encoded`]'s output).
pub fn open_encoded(key: &str, data: &[u8], iv: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    open(key, &decode(data)?, iv, tag)
}

/// The base64 `openssl_decrypt()` reads under options `0`: not strict, so missing padding and
/// bytes outside the alphabet are no failure. The tag still refuses any other ciphertext.
fn decode(data: &[u8]) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()
        .or_else(|| php_std::encoding::base64_decode(data, false))
}

/// The cipher of `key`, kept: expanding a key costs more than decrypting
/// the short values stored with it (every listed user's password).
fn cipher(key: &str) -> Aes128Gcm {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CIPHERS: OnceLock<Mutex<HashMap<[u8; 16], Aes128Gcm>>> = OnceLock::new();
    let bytes = key_bytes(key);
    let mut ciphers = CIPHERS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if ciphers.len() > 16 {
        ciphers.clear();
    }
    ciphers.entry(bytes).or_insert_with(|| Aes128Gcm::new(&bytes.into())).clone()
}

/// Key lookup for `_APP_OPENSSL_KEY_V<version>` (cached at first use).
pub fn env_key(version: &str) -> Option<String> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static KEYS: OnceLock<HashMap<String, String>> = OnceLock::new();
    let keys = KEYS.get_or_init(|| {
        std::env::vars()
            .filter_map(|(k, v)| k.strip_prefix("_APP_OPENSSL_KEY_V").map(|ver| (ver.to_owned(), v)))
            .collect()
    });
    keys.get(version).cloned()
}

/// Decrypts with keys from the environment.
pub fn decrypt_env(stored: &str) -> Option<Vec<u8>> {
    decrypt(stored, env_key)
}

/// `EncryptionKey::version()`: the key version new data is encrypted with
/// (`_APP_OPENSSL_KEY_CURRENT`, 1 when unset, empty or `0`, as
/// `System::getEnv()` reads it and as the config resolves it).
pub fn key_version() -> String {
    utopia_system::env_or("_APP_OPENSSL_KEY_CURRENT", "1").into_owned()
}

/// Encrypts with the current key, `_APP_OPENSSL_KEY_V<current>`. A key that
/// is not configured refuses to encrypt, with PHP's message.
pub fn encrypt_env(plain: &[u8]) -> Result<String, String> {
    let version = key_version();
    match env_key(&version).filter(|key| !key.is_empty()) {
        Some(key) => Ok(encrypt(&key, &version, plain)),
        None => Err(format!("_APP_OPENSSL_KEY_V{version} is not configured, refusing to encrypt.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let stored = encrypt("your-secret-key", "1", b"hello/world");
        assert!(stored.contains("\"method\":\"aes-128-gcm\""));
        assert_eq!(decrypt(&stored, |_| Some("your-secret-key".to_owned())).as_deref(), Some(&b"hello/world"[..]));
        assert!(decrypt(&stored, |_| Some("other-key".to_owned())).is_none());
        let rotated = encrypt("next-key", "2", b"hello");
        assert!(rotated.contains("\"version\":\"2\""));
        let keys = |v: &str| (v == "2").then(|| "next-key".to_owned());
        assert_eq!(decrypt(&rotated, keys).as_deref(), Some(&b"hello"[..]));
    }

    #[test]
    fn envelope_keeps_slashes_unescaped() {
        // PHP writes it with `JSON_UNESCAPED_SLASHES`; base64 data has `/` in
        // about one envelope in four for a short value, so try many.
        for _ in 0..200 {
            let stored = encrypt("your-secret-key", "1", b"a value long enough for several base64 groups");
            assert!(!stored.contains("\\/"), "{stored}");
            assert!(stored.starts_with("{\"data\":\""), "{stored}");
        }
    }

    /// `openssl_encrypt('hello appwrite storage', 'aes-128-gcm', 'your-secret-key', 0, '0123456789ab', $tag)`
    /// in PHP: the format of an encrypted Storage file.
    const PHP_FILE: &[u8] = b"yQlXnzXsDqUCvH1HemkVjNzVMip7lw==";
    const PHP_TAG: &str = "5685dd95b028fa4ebec062ae8073219e";

    #[test]
    fn opens_php_encoded_files() {
        let tag = hex::decode(PHP_TAG).unwrap();
        let plain = open_encoded("your-secret-key", PHP_FILE, b"0123456789ab", &tag);
        assert_eq!(plain.as_deref(), Some(&b"hello appwrite storage"[..]));
        // What PHP 8.5 opens and refuses of the same file, damaged.
        let opens = |data: &[u8]| open_encoded("your-secret-key", data, b"0123456789ab", &tag) == plain;
        for data in [
            &b"yQlXnzXsDqUCvH1HemkVjNzVMip7lw"[..],
            b"yQlXnzXsDqUCvH1HemkVjNzVMip7lw=",
            b"yQlXnzXsDqUCvH1HemkVjNzVMip7lw=====",
            b"yQlXnzXsDqUCvH1H emkVjNzVMip7lw==",
            b"yQlXnzXsDqUCvH1H=emkVjNzVMip7lw==",
            b"yQlXnzXsDqUCvH1H!emkVjNzVMip7lw==\t",
            b"yQlXnzXs\r\nDqUCvH1H\r\nemkVjNzV\r\nMip7lw==\r\n",
            b"yQlXnzXsDqUCvH1HemkVjNzVMip7lw==\0\xff",
        ] {
            assert!(opens(data), "{}", data.escape_ascii());
        }
        for data in [&b""[..], b"yQlXnzXsDqUCvH1HemkVjNzVMip7", b"yQlXnzXsDqUCvH1HemkVjNzVMip7lw==AAAA"] {
            assert!(!opens(data), "{}", data.escape_ascii());
        }
        // Raw ciphertext is not what PHP's options `0` reads.
        assert!(open("your-secret-key", PHP_FILE, b"0123456789ab", &tag).is_none());
    }

    #[test]
    fn seals_files_as_php_does() {
        let (data, iv, tag) = seal_encoded("your-secret-key", b"hello appwrite storage");
        assert!(data.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')));
        assert_eq!(open_encoded("your-secret-key", &data, &iv, &tag).as_deref(), Some(&b"hello appwrite storage"[..]));
        // Same IV, same output as PHP.
        let mut buffer = b"hello appwrite storage".to_vec();
        let sealed = cipher("your-secret-key")
            .encrypt_in_place_detached(Nonce::from_slice(b"0123456789ab"), b"", &mut buffer)
            .unwrap();
        assert_eq!(base64::engine::general_purpose::STANDARD.encode(&buffer).as_bytes(), PHP_FILE);
        assert_eq!(hex::encode(sealed), PHP_TAG);
    }
}
