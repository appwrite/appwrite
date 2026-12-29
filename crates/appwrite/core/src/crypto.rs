//! The `encrypt` database filter: AES-128-GCM, OpenSSL compatible.
//!
//! Stored values are JSON documents
//! `{"data":<base64>,"method":"aes-128-gcm","iv":<hex>,"tag":<hex>,"version":"1"}`
//! keyed by `_APP_OPENSSL_KEY_V<version>`. PHP's OpenSSL uses the key bytes
//! truncated (or zero-padded) to 16 bytes and no additional data.
//!
//! A value with a `key`, `"<projectInternalId>:<projectKeyVersion>"`, is
//! encrypted with that project key instead (AES-256-GCM, [`open_with_project_key`]),
//! which is stored wrapped under `_APP_OPENSSL_KEY_V<n>` ([`unwrap_project_key`]).
//! Such a value is `{"data":<base64>,"iv":<hex>,"tag":<hex>,"key":<id>}`, with no
//! `method` or `version`.

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Aes256Gcm, Nonce, Tag};
use base64::Engine;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use zeroize::Zeroizing;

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
    #[serde(deserialize_with = "version")]
    version: String,
}

/// `(string) $value['version']`, as PHP turns a scalar into text: `2`, `2.0` and `"2"` name the
/// same key, and so do `true` and `"1"`.
fn version<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::String(version) => Ok(version),
        Value::Bool(true) => Ok("1".to_owned()),
        Value::Number(version) => match version.as_f64() {
            Some(whole) if version.is_f64() && whole.fract() == 0.0 => Ok(format!("{whole:.0}")),
            _ => Ok(version.to_string()),
        },
        _ => Err(D::Error::custom("the version names no key")),
    }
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

/// The fields of a stored JSON document; `None` when it has not the form of an encrypted value:
/// it is not a JSON object, names no `method`, or has a list or an object for one of its fields.
/// PHP throws on such a value, where one of this form that does not decrypt is `false`.
pub fn fields(stored: &str) -> Option<Map<String, Value>> {
    let fields: Map<String, Value> = serde_json::from_str(stored).ok()?;
    // A value naming a project key has a form of its own.
    let scalar = |name: &str| !matches!(fields.get(name), Some(Value::Array(_) | Value::Object(_)));
    let formed = !matches!(fields.get("method"), None | Some(Value::Null | Value::Bool(false)))
        && fields.get("method").and_then(Value::as_str) != Some("")
        && ["data", "method", "iv", "tag"].into_iter().all(scalar);
    (fields.contains_key("key") || formed).then_some(fields)
}

/// Decrypts a stored JSON document into the exact bytes it was made from, which need not be
/// UTF-8. `keys` resolves `version` to key material. A value naming a project key is not
/// decrypted here.
pub fn decrypt(stored: &str, keys: impl Fn(&str) -> Option<String>) -> Option<Vec<u8>> {
    decrypt_fields(fields(stored)?, keys)
}

/// [`decrypt`] of the [`fields`] of a stored document.
pub fn decrypt_fields(fields: Map<String, Value>, keys: impl Fn(&str) -> Option<String>) -> Option<Vec<u8>> {
    if fields.contains_key("key") {
        return None;
    }
    let envelope: Envelope = serde_json::from_value(Value::Object(fields)).ok()?;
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

/// `openssl_decrypt($data, 'aes-256-gcm', $key, 0, $iv, $tag)`: the value encrypted with a
/// project `key` and no additional authenticated data, `data` being the base64 ciphertext
/// ([`decode`]d as PHP reads it): the exact bytes, which need not be UTF-8. `None` when it does
/// not open.
pub fn open_with_project_key(key: &[u8; 32], data: &str, iv: &[u8; 12], tag: &[u8; 16]) -> Option<Vec<u8>> {
    open_bytes_with_project_key(key, decode(data.as_bytes())?, iv, tag)
}

/// [`open_with_project_key`] of raw `sealed` bytes.
pub fn open_bytes_with_project_key(
    key: &[u8; 32],
    mut sealed: Vec<u8>,
    iv: &[u8; 12],
    tag: &[u8; 16],
) -> Option<Vec<u8>> {
    Aes256Gcm::new(key.into())
        .decrypt_in_place_detached(Nonce::from_slice(iv), b"", &mut sealed, Tag::from_slice(tag))
        .ok()?;
    Some(sealed)
}

/// `openssl_encrypt($plain, 'aes-256-gcm', $key, 0, $iv, $tag)`: the base64 ciphertext,
/// the IV and the tag of the bytes `plain` encrypted with a project `key`, with no additional
/// authenticated data.
pub(crate) fn seal_with_project_key_iv(key: &[u8; 32], iv: &[u8; 12], plain: &[u8]) -> (String, [u8; 12], [u8; 16]) {
    let mut buffer = plain.to_vec();
    let tag = Aes256Gcm::new(key.into())
        .encrypt_in_place_detached(Nonce::from_slice(iv), b"", &mut buffer)
        .expect("AES-GCM encryption cannot fail for in-memory buffers");
    let mut tag_bytes = [0u8; 16];
    tag_bytes.copy_from_slice(&tag);
    (base64::engine::general_purpose::STANDARD.encode(&buffer), *iv, tag_bytes)
}

/// `Wrapper\Env::wrap()`: `key` sealed with AES-256-GCM under `_APP_OPENSSL_KEY_V<version>`
/// and authenticated with `context`, as base64 of IV, ciphertext and tag.
pub fn wrap_project_key(key: &[u8; 32], version: &str, context: &str) -> Result<String, String> {
    let master = master_key(version)?;
    let mut iv = [0u8; 12];
    iv.copy_from_slice(&utopia_auth::random_bytes(12));
    wrap_key_iv(&master, &iv, key, context)
}

/// `key` sealed with AES-256-GCM under the 32-byte `wrapping` key and authenticated with `context`,
/// as base64 of IV, ciphertext and tag.
pub(crate) fn wrap_key_iv(wrapping: &[u8], iv: &[u8; 12], key: &[u8; 32], context: &str) -> Result<String, String> {
    let mut sealed = Zeroizing::new(key.to_vec());
    let tag = Aes256Gcm::new_from_slice(wrapping)
        .map_err(|_| "Wrapping key is not 32 bytes.".to_owned())?
        .encrypt_in_place_detached(Nonce::from_slice(iv), context.as_bytes(), &mut sealed)
        .map_err(|_| "Failed to wrap key.".to_owned())?;
    let mut bytes = iv.to_vec();
    bytes.extend_from_slice(&sealed);
    bytes.extend_from_slice(&tag);
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// `Wrapper\Env::master()`: `_APP_OPENSSL_KEY_V<version>`, 32 random bytes in base64.
fn master_key(version: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    env_key(version)
        .and_then(|master| base64::engine::general_purpose::STANDARD.decode(master.as_bytes()).ok())
        .map(Zeroizing::new)
        .filter(|master| master.len() == 32)
        .ok_or_else(|| format!("_APP_OPENSSL_KEY_V{version} must be 32 random bytes in base64."))
}

/// `Wrapper\Env::unwrap()`: the project key sealed in `wrapped` (base64 of IV, ciphertext and
/// tag) with AES-256-GCM under `_APP_OPENSSL_KEY_V<version>`, set to 32 random bytes in
/// base64, and authenticated with `context`. Fails with `Wrapper\Env`'s messages.
pub fn unwrap_project_key(wrapped: &str, version: &str, context: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    let master = master_key(version)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(wrapped.as_bytes())
        .ok()
        .filter(|bytes| bytes.len() > 12 + 16)
        .ok_or_else(|| "Wrapped key is malformed.".to_owned())?;
    let (iv, rest) = bytes.split_at(12);
    let (sealed, tag) = rest.split_at(rest.len() - 16);
    let mut key = Zeroizing::new(sealed.to_vec());
    Aes256Gcm::new_from_slice(&master)
        .map_err(|_| "Master key is not 32 bytes.".to_owned())?
        .decrypt_in_place_detached(Nonce::from_slice(iv), context.as_bytes(), &mut key, Tag::from_slice(tag))
        .map_err(|_| format!("Wrapped key does not open with master key version {version}."))?;
    Ok(key)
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

/// `Wrapper\Env::VERSION`: the master key version every project key is wrapped with. Versions
/// 1 and 2 encrypt data and never wrap.
pub const WRAP_VERSION: &str = "3";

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

    const VECTORS: &str = include_str!("../../../../tests/resources/encryption/project-key-vectors.json");

    /// PHP's `Project\Cipher::encrypt()` and this seal give the same bytes for the same key,
    /// IV and plain text: every vector PHP encrypted is reproduced exactly.
    #[test]
    fn seals_every_php_vector_byte_for_byte() {
        let fixture: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let rows = fixture["projectKeys"].as_array().unwrap();
        for vector in fixture["vectors"].as_array().unwrap() {
            let stored: serde_json::Value = serde_json::from_str(vector["value"].as_str().unwrap()).unwrap();
            let version: u64 = stored["key"].as_str().unwrap().rsplit_once(':').unwrap().1.parse().unwrap();
            let row = rows
                .iter()
                .find(|row| row["projectInternalId"] == vector["projectInternalId"] && row["version"] == version)
                .unwrap();
            let key: [u8; 32] = hex::decode(row["key"].as_str().unwrap()).unwrap().try_into().unwrap();
            let iv: [u8; 12] = hex::decode(vector["iv"].as_str().unwrap()).unwrap().try_into().unwrap();
            let (data, _, tag) = seal_with_project_key_iv(&key, &iv, vector["plaintext"].as_str().unwrap().as_bytes());
            assert_eq!(data, stored["data"].as_str().unwrap(), "{}", vector["name"]);
            assert_eq!(hex::encode(tag), stored["tag"].as_str().unwrap(), "{}", vector["name"]);
        }
    }

    /// A key wrapped here unwraps with the same master key and context, and with no other.
    #[test]
    fn wraps_project_keys_as_env_wrapper_does() {
        let fixture: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let master = &fixture["masterKey"];
        // SAFETY: the variable is only read by this test, with the fixture's value.
        unsafe { std::env::set_var(master["variable"].as_str().unwrap(), master["value"].as_str().unwrap()) };
        let row = &fixture["projectKeys"][0];
        let key: [u8; 32] = hex::decode(row["key"].as_str().unwrap()).unwrap().try_into().unwrap();
        let context = row["wrapContext"].as_str().unwrap();
        let version = master["version"].as_str().unwrap();

        // PHP's wrapped key opens here, and a key wrapped here opens to the same key.
        assert_eq!(unwrap_project_key(row["wrappedKey"].as_str().unwrap(), version, context).unwrap().as_slice(), key);
        let wrapped = wrap_project_key(&key, version, context).unwrap();
        assert_ne!(wrapped, row["wrappedKey"].as_str().unwrap(), "a fresh IV each time");
        assert_eq!(unwrap_project_key(&wrapped, version, context).unwrap().as_slice(), key);
        assert!(unwrap_project_key(&wrapped, version, "appwrite/project-key/1|43|1").is_err());
    }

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
    fn a_key_version_may_be_a_number() {
        let stored = encrypt("next-key", "2", b"hello");
        let keys = |version: &str| (version == "2").then(|| "next-key".to_owned());
        let hello = Some(&b"hello"[..]);
        for (version, plain) in [
            ("2", hello),
            ("2.0", hello),
            ("2.5", None),
            ("-2", None),
            ("3", None),
            ("true", None),
            ("false", None),
            ("null", None),
            ("[2]", None),
            (r#""2.0""#, None),
        ] {
            let stored = stored.replace(r#""version":"2""#, &format!(r#""version":{version}"#));
            assert_eq!(decrypt(&stored, keys).as_deref(), plain, "{version}");
        }
        assert!(decrypt(&stored.replace(r#","version":"2""#, ""), keys).is_none());
        // `(string) true` is `1`.
        let first = encrypt("your-secret-key", "1", b"hello").replace(r#""version":"1""#, r#""version":true"#);
        let keys = |version: &str| (version == "1").then(|| "your-secret-key".to_owned());
        assert_eq!(decrypt(&first, keys).as_deref(), hello);
    }

    #[test]
    fn a_value_that_does_not_decrypt_is_told_from_one_that_is_not_encrypted() {
        // What PHP's `encrypt` filter throws on.
        for stored in [
            "private",
            "",
            "null",
            "5",
            "true",
            r#""abc""#,
            "[]",
            "[1]",
            "{}",
            r#"{"data":"AAAA""#,
            r#"{"data":"AAAA","iv":"","tag":"","version":"1"}"#,
            r#"{"data":"AAAA","method":null,"iv":"","tag":"","version":"1"}"#,
            r#"{"data":"AAAA","method":"","iv":"","tag":"","version":"1"}"#,
            r#"{"data":[],"method":"aes-128-gcm","iv":"","tag":"","version":"1"}"#,
            r#"{"data":"AAAA","method":"aes-128-gcm","iv":[],"tag":"","version":"1"}"#,
        ] {
            assert!(fields(stored).is_none(), "{stored}");
        }
        // What it reads as `false`, and a project key's value.
        for stored in [
            r#"{"data":"AAAA","method":"aes-128-gcm","iv":"zz","tag":"00","version":"1"}"#,
            r#"{"method":"aes-128-gcm"}"#,
            r#"{"data":1,"method":1,"iv":null,"tag":true,"version":[]}"#,
            r#"{"data":"AAAA","iv":"","tag":"","key":"1:1"}"#,
        ] {
            assert!(fields(stored).is_some(), "{stored}");
        }
    }

    #[test]
    fn round_trips_bytes_that_are_not_utf8() {
        let plain = b"\xff\xfe\x00 not utf-8 \xc3\x28";
        let stored = encrypt("your-secret-key", "1", plain);
        assert_eq!(decrypt(&stored, |_| Some("your-secret-key".to_owned())).as_deref(), Some(&plain[..]));
    }

    #[test]
    fn opens_project_key_values_byte_exact_and_lenient_base64() {
        let key = [7u8; 32];
        let (iv, plain) = ([1u8; 12], b"\xff\x00\xc3\x28");
        let seal = |aad: &[u8]| {
            let mut sealed = plain.to_vec();
            let tag = Aes256Gcm::new(&key.into())
                .encrypt_in_place_detached(Nonce::from_slice(&iv), aad, &mut sealed)
                .unwrap();
            (base64::engine::general_purpose::STANDARD.encode(&sealed), <[u8; 16]>::from(tag))
        };
        let (data, tag) = seal(b"");
        assert_eq!(open_with_project_key(&key, &data, &iv, &tag).as_deref(), Some(&plain[..]));
        // `openssl_decrypt()` under options `0` reads base64 without its padding.
        let unpadded = data.trim_end_matches('=');
        assert_ne!(unpadded, data);
        assert_eq!(open_with_project_key(&key, unpadded, &iv, &tag).as_deref(), Some(&plain[..]));
        // A value sealed with additional authenticated data is not this format.
        let (bound, tag) = seal(b"appwrite/1|42|users|secret");
        assert!(open_with_project_key(&key, &bound, &iv, &tag).is_none());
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
