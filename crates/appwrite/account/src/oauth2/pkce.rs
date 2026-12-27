//! OAuth2/PKCE.php. The callback can land on either API, including during signing key rotation.

use appwrite_core::crypto;
use serde_json::{Map, Value as Json, json};
use sha2::{Digest, Sha256};

pub(super) fn encode(bytes: &[u8]) -> String {
    php_std::encoding::base64_encode(bytes).replace('+', "-").replace('/', "_").replace('=', "")
}

pub(super) fn decode(value: &str) -> Option<Vec<u8>> {
    let standard = value.replace('-', "+").replace('_', "/");
    php_std::encoding::base64_decode(standard.as_bytes(), true)
}

pub(super) fn fresh_verifier() -> String {
    encode(&utopia_auth::random_bytes(64))
}

/// Return the S256 challenge. Only the encrypted verifier travels in the state.
pub(super) fn challenge(state: &mut Map<String, Json>, key: &str) -> String {
    let verifier = fresh_verifier();
    state.insert("_pkce".into(), seal(&verifier, key));
    encode(&Sha256::digest(verifier.as_bytes()))
}

pub(super) fn seal(value: &str, key: &str) -> Json {
    let (data, iv, tag) = crypto::seal(key, value.as_bytes());
    json!({
        "data": encode(&data),
        "iv": hex::encode(iv),
        "tag": hex::encode(tag),
    })
}

/// Remove the provider field before the application sees the state.
pub(super) fn restore(state: &mut Map<String, Json>, keys: &[String]) -> Option<String> {
    let envelope = state.remove("_pkce")?;
    // A login already in flight from an earlier PHP release can carry the original string.
    if let Some(verifier) = envelope.as_str() {
        return (!verifier.is_empty()).then(|| verifier.to_owned());
    }
    open(&envelope, keys)
}

pub(super) fn open(envelope: &Json, keys: &[String]) -> Option<String> {
    let data = decode(envelope.get("data")?.as_str()?)?;
    let iv = hex::decode(envelope.get("iv")?.as_str()?).ok()?;
    let tag = hex::decode(envelope.get("tag")?.as_str()?).ok()?;
    let plain = keys.iter().find_map(|key| crypto::open(key, &data, &iv, &tag))?;
    String::from_utf8(plain).ok().filter(|value| !value.is_empty())
}

pub(super) fn encode_state(state: Map<String, Json>) -> String {
    let json = php_std::json::to_string(&Json::Object(state), php_std::json::Flags::NONE)
        .expect("OAuth state contains JSON values");
    encode(json.as_bytes())
}

pub(super) fn decode_state(state: &str) -> Option<Map<String, Json>> {
    serde_json::from_slice(&decode(state)?).ok()
}
