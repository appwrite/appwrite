//! Values encrypted with a project key (`Appwrite\Encryption\Project\Cipher`): `{data, iv, tag, key}`,
//! AES-256-GCM under the project key `key` names (`<projectInternalId>:<version>`), which the
//! `projectKeys` row `<projectInternalId>-<version>` holds wrapped under `_APP_OPENSSL_KEY_V<n>`.
//!
//! Kept identical in `worker-webhooks` and `worker-functions`.

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use base64::Engine as _;
use serde_json::{Map, Value};
use zeroize::Zeroizing;

/// `Cipher::FIELDS`: the only fields a value naming a project key carries.
const FIELDS: [&str; 4] = ["data", "iv", "tag", "key"];

/// The wrapper `Wrapper\Env` names on the rows it seals.
const WRAPPER: &str = "env";

/// `Keys::ALGORITHM`: the only algorithm a key row may be for.
const ALGORITHM: &str = "aes-256-gcm";

/// A `projectKeys` row: the project key as its wrapper sealed it.
#[derive(Debug, Clone)]
pub struct Row {
    pub wrapped_key: String,
    pub wrapper: String,
    pub wrapper_version: String,
    pub algorithm: String,
}

/// The `projectKeys` row id of `version` of the key of `project` (an internal id).
pub fn row_id(project: &str, version: u64) -> String {
    format!("{project}-{version}")
}

/// The fields of `stored` when it is a project-key value: a JSON object with a `key`, as PHP's
/// `encrypt` filter tells them apart (legacy values carry `method` and `version`, never `key`).
/// Such a value is never plaintext: it decrypts or fails, however incomplete.
pub fn fields(stored: &str) -> Option<Map<String, Value>> {
    if !stored.trim_start().starts_with('{') {
        return None;
    }
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(stored) else {
        return None;
    };
    fields.contains_key("key").then_some(fields)
}

/// The project and version a project-key name `<project>:<version>` names.
fn name(key: &str) -> Option<(&str, u64)> {
    let (project, version) = key.rsplit_once(':')?;
    if project.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) || version.starts_with('0') {
        return None;
    }
    Some((project, version.parse().ok()?))
}

/// A project-key value, checked as `Cipher::decrypt()` checks it before reading the key.
#[derive(Debug)]
pub struct Sealed {
    data: String,
    iv: [u8; 12],
    tag: [u8; 16],
    pub version: u64,
}

impl Sealed {
    /// Fails when the value names no key or version, names another project's key than
    /// `project`'s, the project storing it, or carries other fields or malformed ones.
    pub fn parse(fields: &Map<String, Value>, project: &str, name: &str) -> Result<Self, String> {
        let Some(key) = fields.get("key").and_then(Value::as_str) else {
            return Err(format!("Encrypted value of {name} does not name a project key."));
        };
        let Some((key_project, version)) = self::name(key) else {
            return Err(format!("Encrypted value of {name} does not name a project key version."));
        };
        if project.is_empty() || key_project != project {
            return Err(format!(
                "Encrypted value of {name} names project key {key_project}:{version}, but is stored in project {project}."
            ));
        }
        let unexpected: Vec<&str> = fields.keys().map(String::as_str).filter(|f| !FIELDS.contains(f)).collect();
        if !unexpected.is_empty() {
            return Err(format!("Encrypted value of {name} has unexpected fields: {}.", unexpected.join(", ")));
        }
        let data = fields.get("data").and_then(Value::as_str);
        let iv = fields.get("iv").and_then(bytes::<12>);
        let tag = fields.get("tag").and_then(bytes::<16>);
        let (Some(data), Some(iv), Some(tag)) = (data, iv, tag) else {
            return Err(format!("Encrypted value of {name} is malformed."));
        };
        Ok(Self { data: data.to_owned(), iv, tag, version })
    }

    /// The plaintext, under the key `row` holds (`None`: no such row), authenticated with
    /// [`aad`] of the row `id` it is stored in. `masters` resolves `_APP_OPENSSL_KEY_V<version>`.
    pub fn open(
        &self,
        row: Option<&Row>,
        project: &str,
        collection: &str,
        attribute: &str,
        id: &str,
        masters: impl Fn(&str) -> Option<String>,
    ) -> Result<Vec<u8>, String> {
        // `Cipher::decrypt()` refuses before any crypto: a value is bound to its row.
        if project.is_empty() || collection.is_empty() || attribute.is_empty() || id.is_empty() {
            return Err("An encrypted value needs its project, collection, attribute and row $id.".to_owned());
        }
        let row_id = row_id(project, self.version);
        let row = row.ok_or_else(|| format!("Project key {row_id} not found."))?;
        let key = unwrap(row, &row_id, &format!("appwrite/project-key/1|{project}|{}", self.version), masters)?;
        let mut buffer = decode(self.data.as_bytes())
            .ok_or_else(|| format!("Encrypted value of {collection}.{attribute} is malformed."))?;
        let aad = aad(project, collection, attribute, id);
        Aes256Gcm::new((&*key).into())
            .decrypt_in_place_detached(
                Nonce::from_slice(&self.iv),
                aad.as_bytes(),
                &mut buffer,
                Tag::from_slice(&self.tag),
            )
            .map_err(|_| {
                format!(
                    "Encrypted value of {collection}.{attribute} does not decrypt with project key {project}:{}.",
                    self.version
                )
            })?;
        Ok(buffer)
    }
}

/// `Cipher::aad()`: what a value is bound to, its project, collection, attribute and row `$id`.
pub fn aad(project: &str, collection: &str, attribute: &str, id: &str) -> String {
    format!("appwrite/1|{project}|{collection}|{attribute}|{id}")
}

/// `Keys::get()` with `Wrapper\Env::unwrap()`: the key sealed in `row` (base64 of IV, ciphertext
/// and tag) with AES-256-GCM under `_APP_OPENSSL_KEY_V<wrapperVersion>`, 32 bytes in base64.
fn unwrap(
    row: &Row,
    id: &str,
    context: &str,
    masters: impl Fn(&str) -> Option<String>,
) -> Result<Zeroizing<[u8; 32]>, String> {
    if row.wrapper != WRAPPER {
        return Err(format!("Project key {id} is wrapped by {}, not {WRAPPER}.", row.wrapper));
    }
    if row.algorithm != ALGORITHM {
        return Err(format!("Project key {id} is for {}, which this worker does not support.", row.algorithm));
    }
    let version = &row.wrapper_version;
    let master = masters(version)
        .and_then(|master| base64::engine::general_purpose::STANDARD.decode(master.as_bytes()).ok())
        .map(Zeroizing::new)
        .filter(|master| master.len() == 32)
        .ok_or_else(|| format!("_APP_OPENSSL_KEY_V{version} must be 32 random bytes in base64."))?;
    let sealed = base64::engine::general_purpose::STANDARD
        .decode(row.wrapped_key.as_bytes())
        .ok()
        .filter(|sealed| sealed.len() > 12 + 16)
        .ok_or_else(|| format!("Project key {id} is malformed."))?;
    let (iv, rest) = sealed.split_at(12);
    let (sealed, tag) = rest.split_at(rest.len() - 16);
    let mut key = Zeroizing::new(sealed.to_vec());
    Aes256Gcm::new_from_slice(&master)
        .map_err(|_| "Master key is not 32 bytes.".to_owned())?
        .decrypt_in_place_detached(Nonce::from_slice(iv), context.as_bytes(), &mut key, Tag::from_slice(tag))
        .map_err(|_| format!("Project key {id} does not open with master key version {version}."))?;
    <[u8; 32]>::try_from(key.as_slice()).map(Zeroizing::new).map_err(|_| format!("Project key {id} is not 32 bytes."))
}

/// `Cipher::bytes()`: hex of exactly `N` bytes, so a short GCM tag is never accepted.
fn bytes<const N: usize>(hex: &Value) -> Option<[u8; N]> {
    let hex = hex.as_str().filter(|hex| hex.len() == N * 2)?;
    hex::decode(hex).ok()?.try_into().ok()
}

/// The base64 `openssl_decrypt()` reads under options `0`: missing padding and bytes outside
/// the alphabet are no failure. The tag still refuses any other ciphertext.
fn decode(data: &[u8]) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()
        .or_else(|| php_std::encoding::base64_decode(data, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER: [u8; 32] = [3; 32];
    const KEY: [u8; 32] = [7; 32];

    fn seal(key: &[u8; 32], iv: [u8; 12], aad: &str, plain: &[u8]) -> (Vec<u8>, [u8; 16]) {
        let mut buffer = plain.to_vec();
        let tag = Aes256Gcm::new(key.into())
            .encrypt_in_place_detached(Nonce::from_slice(&iv), aad.as_bytes(), &mut buffer)
            .unwrap();
        (buffer, tag.into())
    }

    /// The `projectKeys` row `Wrapper\Env` writes for `KEY` of project `42`, version `version`.
    fn row(version: u64) -> Row {
        let iv = [9; 12];
        let (sealed, tag) = seal(&MASTER, iv, &format!("appwrite/project-key/1|42|{version}"), &KEY);
        let wrapped = [&iv[..], &sealed, &tag].concat();
        Row {
            wrapped_key: base64::engine::general_purpose::STANDARD.encode(wrapped),
            wrapper: "env".into(),
            wrapper_version: "1".into(),
            algorithm: "aes-256-gcm".into(),
        }
    }

    /// What `Cipher::encrypt()` stores for `plain` in `httpPass` of the `webhooks` row `w1` of
    /// project `42`.
    fn stored(plain: &[u8]) -> String {
        let iv = [1; 12];
        let (data, tag) = seal(&KEY, iv, "appwrite/1|42|webhooks|httpPass|w1", plain);
        serde_json::json!({
            "data": base64::engine::general_purpose::STANDARD.encode(data),
            "iv": hex::encode(iv),
            "tag": hex::encode(tag),
            "key": "42:1",
        })
        .to_string()
    }

    fn masters(version: &str) -> Option<String> {
        (version == "1").then(|| base64::engine::general_purpose::STANDARD.encode(MASTER))
    }

    fn open(stored: &str, row: Option<&Row>, project: &str, attribute: &str) -> Result<Vec<u8>, String> {
        open_in(stored, row, project, attribute, "w1")
    }

    fn open_in(stored: &str, row: Option<&Row>, project: &str, attribute: &str, id: &str) -> Result<Vec<u8>, String> {
        let fields = fields(stored).expect("a project-key value");
        Sealed::parse(&fields, project, &format!("webhooks.{attribute}"))?
            .open(row, project, "webhooks", attribute, id, masters)
    }

    #[test]
    fn decrypts_a_project_key_value() {
        let stored = stored(b"hunter2");
        assert_eq!(open(&stored, Some(&row(1)), "42", "httpPass").unwrap(), b"hunter2");
    }

    #[test]
    fn a_project_key_value_without_its_key_row_is_an_error() {
        let stored = stored(b"hunter2");
        let missing = open(&stored, None, "42", "httpPass").unwrap_err();
        assert_eq!(missing, "Project key 42-1 not found.");
        // A row for another version does not open this one.
        assert!(open(&stored, Some(&row(2)), "42", "httpPass").is_err());
        // Nor does a row sealing another key.
        let mut wrong = row(1);
        wrong.wrapped_key = {
            let iv = [9; 12];
            let (sealed, tag) = seal(&MASTER, iv, "appwrite/project-key/1|42|1", &[8; 32]);
            base64::engine::general_purpose::STANDARD.encode([&iv[..], &sealed, &tag].concat())
        };
        assert!(open(&stored, Some(&wrong), "42", "httpPass").unwrap_err().contains("does not decrypt"));
        // A row for another algorithm or wrapper is refused.
        let mut other = row(1);
        other.algorithm = "aes-128-gcm".into();
        assert!(open(&stored, Some(&other), "42", "httpPass").is_err());
    }

    #[test]
    fn a_project_key_value_stored_elsewhere_is_an_error() {
        let stored = stored(b"hunter2");
        assert!(open(&stored, Some(&row(1)), "43", "httpPass").unwrap_err().contains("stored in project 43"));
        assert!(open(&stored, Some(&row(1)), "42", "httpUser").unwrap_err().contains("does not decrypt"));
    }

    #[test]
    fn a_project_key_value_copied_to_another_row_is_an_error() {
        let stored = stored(b"hunter2");
        let copied = open_in(&stored, Some(&row(1)), "42", "httpPass", "w2").unwrap_err();
        assert_eq!(copied, "Encrypted value of webhooks.httpPass does not decrypt with project key 42:1.");
    }

    #[test]
    fn a_project_key_value_read_without_its_row_id_fails_closed() {
        let stored = stored(b"hunter2");
        let unbound = open_in(&stored, Some(&row(1)), "42", "httpPass", "").unwrap_err();
        assert_eq!(unbound, "An encrypted value needs its project, collection, attribute and row $id.");
    }

    #[test]
    fn the_aad_binds_the_row() {
        assert_eq!(aad("42", "webhooks", "httpPass", "w1"), "appwrite/1|42|webhooks|httpPass|w1");
    }

    #[test]
    fn only_a_key_marks_a_project_key_value() {
        assert!(fields("plain-password").is_none());
        assert!(fields("").is_none());
        assert!(fields(r#"{"data":"x","iv":"00","tag":"00"}"#).is_none());
        assert!(fields(r#"{"data":"x","method":"aes-128-gcm","iv":"00","tag":"00","version":"1"}"#).is_none());
        let extra = r#"{"data":"x","iv":"00","tag":"00","key":"42:1","version":"1"}"#;
        let fields = fields(extra).expect("carries the project-key fields");
        assert!(Sealed::parse(&fields, "42", "webhooks.httpPass").unwrap_err().contains("unexpected fields"));
    }

    #[test]
    fn any_value_with_a_key_is_a_project_key_value() {
        // As PHP's `encrypt` filter tells them apart: only project-key values carry `key`.
        for (stored, reason) in [
            (r#"{"data":"x","iv":"00","key":"42:1"}"#, "is malformed"),
            (r#"{"key":"x","data":"y","iv":"00"}"#, "does not name a project key"),
            (r#"{"key":"x"}"#, "does not name a project key"),
            (r#"{"key":1,"data":"y"}"#, "does not name a project key"),
            (r#"{"key":"42:01","data":"y"}"#, "does not name a project key version"),
        ] {
            let fields = fields(stored).unwrap_or_else(|| panic!("{stored} names a project key"));
            let error = Sealed::parse(&fields, "42", "webhooks.httpPass").unwrap_err();
            assert!(error.contains(reason), "{stored}: {error}");
        }
    }

    #[test]
    fn a_truncated_project_key_value_is_an_error_not_plaintext() {
        for truncated in [
            r#"{"data":"x","key":"42:1"}"#,
            r#"{"iv":"00","key":"42:1"}"#,
            r#"{"tag":"00","key":"42:1"}"#,
            r#"{"data":"x","iv":"00","key":"42:1"}"#,
        ] {
            let fields = fields(truncated).expect("names a project key");
            assert!(Sealed::parse(&fields, "42", "webhooks.httpPass").unwrap_err().contains("malformed"));
        }
    }
}
