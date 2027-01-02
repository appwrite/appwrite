//! The fields of a mail queued encrypted: its `sealed` holds them as one JSON object, encrypted with
//! `_APP_OPENSSL_KEY_V<version>` in the form the server's `encrypt` filter stores
//! (`Appwrite\Encryption\Envelope`). They stand in for the message's own.

use std::collections::HashMap;

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value};

/// The `_APP_OPENSSL_KEY_V<version>` keys, by version.
#[derive(Default)]
pub struct Keys(pub HashMap<String, String>);

impl Keys {
    pub fn from_env() -> Self {
        let version = |name: String| name.strip_prefix("_APP_OPENSSL_KEY_V").map(str::to_owned);
        Self(
            std::env::vars()
                .filter_map(|(name, key)| Some((version(name)?, key)))
                .filter(|(_, k)| !k.is_empty())
                .collect(),
        )
    }
}

/// `message` with the fields it carries encrypted, `None` when it carries none.
pub fn open(message: &Map<String, Value>, keys: &Keys) -> Result<Option<Map<String, Value>>, String> {
    let Some(stored) = message.get("sealed").and_then(Value::as_str).filter(|stored| !stored.is_empty()) else {
        return Ok(None);
    };
    let fields: Value = serde_json::from_str(stored).map_err(|_| "Sealed fields are malformed")?;
    let field = |name: &str| fields.get(name).and_then(Value::as_str).ok_or("Sealed fields are malformed");
    if field("method")? != "aes-128-gcm" {
        return Err("Sealed fields use an unsupported method".to_owned());
    }
    let version = field("version")?;
    let key = keys.0.get(version).ok_or_else(|| format!("missing _APP_OPENSSL_KEY_V{version}"))?;

    let iv = hex::decode(field("iv")?).unwrap_or_default();
    let tag = hex::decode(field("tag")?).unwrap_or_default();
    let mut data = BASE64.decode(field("data")?).map_err(|_| "Sealed fields are malformed")?;
    if iv.len() != 12 || tag.len() != 16 {
        return Err("Sealed fields are malformed".to_owned());
    }
    // PHP's OpenSSL truncates or zero-pads the key to the cipher's 16 bytes.
    let mut bytes = [0u8; 16];
    let length = key.len().min(16);
    bytes[..length].copy_from_slice(&key.as_bytes()[..length]);
    Aes128Gcm::new(&bytes.into())
        .decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut data, Tag::from_slice(&tag))
        .map_err(|_| "Sealed fields do not decrypt")?;

    let Ok(Value::Object(opened)) = serde_json::from_slice(&data) else {
        return Err("Sealed fields are malformed".to_owned());
    };
    let mut message = message.clone();
    message.remove("sealed");
    message.extend(opened);
    Ok(Some(message))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Encrypted by PHP's `Envelope::seal()` with the key `mail-sealed-test-key`:
    /// `{"smtp":{"password":"p/ass"},"variables":{"otp":"123456"}}`.
    const SEALED: &str = r#"{"data":"ArlbKS1yl9V07YiS85yFl45TT7r1SIg4Db2FAdLWnwBut5nmJzmgQxVgVjDBzSn7U6AUDbC5Pvdlfw==","method":"aes-128-gcm","iv":"37fb3b7a66b675e6eda807f0","tag":"391007e83d9c9fb28a968a14485cdef9","version":"1"}"#;

    fn keys(key: &str) -> Keys {
        Keys(HashMap::from([("1".to_owned(), key.to_owned())]))
    }

    #[test]
    fn fields_encrypted_by_php_stand_in_for_the_messages_own() {
        let message = json!({"recipient": "owner@example.test", "smtp": [], "variables": [], "sealed": SEALED});
        let opened = open(message.as_object().unwrap(), &keys("mail-sealed-test-key")).unwrap().unwrap();
        let expected = json!({
            "recipient": "owner@example.test",
            "smtp": {"password": "p/ass"},
            "variables": {"otp": "123456"},
        });
        assert_eq!(Value::Object(opened), expected);
    }

    #[test]
    fn a_message_that_is_not_sealed_is_left_as_it_is() {
        for message in [json!({"smtp": []}), json!({"sealed": null}), json!({"sealed": ""})] {
            assert_eq!(open(message.as_object().unwrap(), &Keys::default()), Ok(None));
        }
    }

    #[test]
    fn fields_that_do_not_decrypt_are_an_error_without_their_value() {
        let message = json!({"sealed": SEALED});
        let message = message.as_object().unwrap();
        assert_eq!(open(message, &keys("another-key")), Err("Sealed fields do not decrypt".to_owned()));
        assert_eq!(open(message, &Keys::default()), Err("missing _APP_OPENSSL_KEY_V1".to_owned()));
        let malformed = json!({"sealed": "text"});
        assert!(open(malformed.as_object().unwrap(), &keys("mail-sealed-test-key")).is_err());
    }
}
