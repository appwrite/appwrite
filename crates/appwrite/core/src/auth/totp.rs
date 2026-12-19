//! TOTP authenticators as `spomky-labs/otphp` 11.5 makes them with its defaults (SHA-1, 6
//! digits, 30-second period, epoch 0), and the step bookkeeping of
//! `Appwrite\Auth\MFA\Challenge\TOTP` that makes each code single-use.

use hmac::{Hmac, Mac};
use serde_json::Value as Json;
use sha1::Sha1;
use utopia_database::{Database, Document, Value};

use crate::database::documents::{Attributes, User, json_fields};
use crate::{Error, Result};

/// `Type::TOTP`.
pub const TOTP: &str = "totp";
const PERIOD: i64 = 30;
const DIGITS: u32 = 6;
const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// `TOTP::generate()`'s secret: 64 random bytes in unpadded upper-case base32.
pub fn generate_secret() -> String {
    base32_encode(&utopia_auth::random_bytes(64))
}

/// `setLabel()`: an account name, or an `issuer:account` label (`OTP::validateLabel`).
pub fn validate_label(label: &str) -> Result<()> {
    let invalid = |message: &str| Err(Error::internal(message.to_owned()));
    if label.is_empty() {
        return invalid("Label must not be empty.");
    }
    let literal = label.contains(':');
    if !literal && !label.contains("%3A") && !label.contains("%3a") {
        return Ok(());
    }
    let (issuer, account) = if literal {
        label.split_once(':').unwrap_or((label, ""))
    } else {
        let at = label.find("%3A").into_iter().chain(label.find("%3a")).min().unwrap_or(0);
        (&label[..at], &label[at + 3..])
    };
    let mut spaces = account;
    while let Some(rest) = spaces.strip_prefix("%20") {
        spaces = rest;
    }
    if issuer.is_empty() || account.is_empty() || spaces.is_empty() {
        return invalid("Neither issuer nor account name in label may be empty.");
    }
    if has_colon(issuer) || has_colon(account) {
        return invalid("Neither issuer nor account name in label may contain a colon.");
    }
    Ok(())
}

/// `setIssuer()`: a non-empty name without a colon.
pub fn validate_issuer(issuer: &str) -> Result<()> {
    if issuer.is_empty() {
        return Err(Error::internal("Issuer must not be empty.".to_owned()));
    }
    if has_colon(issuer) {
        return Err(Error::internal("Issuer must not contain a colon.".to_owned()));
    }
    Ok(())
}

/// `getProvisioningUri()` with a label and an issuer both set:
/// `otpauth://totp/<issuer:label>?issuer=<issuer>&secret=<secret>`.
pub fn provisioning_uri(secret: &str, label: &str, issuer: &str) -> Result<String> {
    if has_colon(label) {
        return Err(Error::internal("Label must not contain a colon when an issuer is set.".to_owned()));
    }
    let raw = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
    Ok(format!("otpauth://totp/{}?issuer={}&secret={}", raw(&format!("{issuer}:{label}")), raw(issuer), raw(secret)))
}

/// The code of `secret` at `timestamp` (`TOTP::at()`), or `None` when the secret does not
/// decode.
pub fn at(secret: &str, timestamp: i64) -> Option<String> {
    let key = base32_decode(secret).filter(|key| !key.is_empty())?;
    let counter = timestamp.max(0) / PERIOD;
    let mut mac = Hmac::<Sha1>::new_from_slice(&key).ok()?;
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[hash.len() - 1] & 0xF);
    let code = (u32::from(hash[offset]) & 0x7F) << 24
        | u32::from(hash[offset + 1]) << 16
        | u32::from(hash[offset + 2]) << 8
        | u32::from(hash[offset + 3]);
    Some(format!("{:0width$}", code % 10u32.pow(DIGITS), width = DIGITS as usize))
}

/// The user's TOTP authenticator that `Challenge\TOTP` checks: a verified one, or while
/// `enrolling` an unverified one.
fn authenticator(user: &User, enrolling: bool) -> Option<&crate::database::documents::Authenticator> {
    let authenticator = user.authenticators.iter().find(|a| a.kind.as_deref() == Some(TOTP))?;
    (authenticator.verified.unwrap_or(false) != enrolling).then_some(authenticator)
}

fn last_step(data: &Json) -> i64 {
    data.get("step").and_then(Json::as_i64).unwrap_or(-1)
}

/// `Challenge\TOTP::step()`: the time step `otp` is the code of now, unless an earlier or the
/// same step was spent already.
pub async fn step(db: &Database, user: &User, otp: &str, enrolling: bool) -> Result<Option<i64>> {
    let Some(authenticator) = authenticator(user, enrolling) else { return Ok(None) };
    let stored =
        db.authorization().skip(db.get_document("authenticators", &authenticator.id, Vec::new(), false)).await?;
    // Removed or replaced since the user was read.
    if stored.is_empty() {
        return Ok(None);
    }
    let data = stored.json("data").unwrap_or(Json::Null);
    let secret = data.get("secret").and_then(Json::as_str).unwrap_or_default();
    let timestamp =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let Some(code) = at(secret, timestamp) else {
        return Err(Error::internal("Unable to decode the secret. Is it correctly base32 encoded?".to_owned()));
    };
    if !utopia_auth::hash_equals(code.as_bytes(), otp.as_bytes()) {
        return Ok(None);
    }
    let step = timestamp / PERIOD;
    Ok((step > last_step(&data)).then_some(step))
}

/// `Challenge\TOTP::spend()`: records `step` on the locked authenticator, so its code can't
/// be redeemed again. False when the authenticator is gone or the step was spent.
pub async fn spend(db: &Database, user: &User, step: i64, enrolling: bool) -> utopia_database::Result<bool> {
    let Some(authenticator) = authenticator(user, enrolling) else { return Ok(false) };
    let locked = db.get_document("authenticators", &authenticator.id, Vec::new(), true).await?;
    if locked.is_empty() {
        return Ok(false);
    }
    let Some(data) = with_step(&locked, step) else { return Ok(false) };
    let mut updates = Document::default();
    updates.put("data", data);
    db.update_document("authenticators", &authenticator.id, updates).await?;
    Ok(true)
}

fn with_step(locked: &Document, step: i64) -> Option<Value> {
    let mut data = Json::Object(json_fields(locked, "data")?);
    if step <= last_step(&data) {
        return None;
    }
    data["step"] = Json::from(step);
    Some(Value::from_json(&data))
}

fn has_colon(value: &str) -> bool {
    value.contains(':') || value.contains("%3A") || value.contains("%3a")
}

fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let value = ALPHABET.iter().position(|&a| a == c)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_a_step_keeps_existing_entries() {
        let mut row = Document::default();
        row.put("data", Value::from_json(&serde_json::json!(["existing"])));
        let updated = with_step(&row, 2).unwrap();
        assert_eq!(updated.to_json(), serde_json::json!({"0": "existing", "step": 2}));
        row.put("data", updated);
        assert!(with_step(&row, 2).is_none());
        assert_eq!(with_step(&row, 3).unwrap().to_json(), serde_json::json!({"0": "existing", "step": 3}));
    }

    #[test]
    fn codes_match_rfc_6238() {
        // RFC 6238 appendix B, SHA-1, the last 6 digits.
        let secret = base32_encode(b"12345678901234567890");
        for (time, code) in
            [(59, "287082"), (1_111_111_109, "081804"), (1_234_567_890, "005924"), (2_000_000_000, "279037")]
        {
            assert_eq!(at(&secret, time).as_deref(), Some(code), "{time}");
        }
    }

    #[test]
    fn a_secret_is_unpadded_upper_case_base32() {
        let secret = generate_secret();
        assert_eq!(secret.len(), 103);
        assert!(secret.bytes().all(|b| ALPHABET.contains(&b)), "{secret}");
        assert_eq!(base32_decode(&secret).map(|key| key.len()), Some(64));
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
    }

    #[test]
    fn the_uri_names_the_issuer_twice() {
        let uri = provisioning_uri("JBSWY3DP", "ada@example.com", "My Project").unwrap();
        assert_eq!(uri, "otpauth://totp/My%20Project%3Aada%40example.com?issuer=My%20Project&secret=JBSWY3DP");
        assert!(provisioning_uri("JBSWY3DP", "a:b", "x").is_err());
        assert!(validate_label("").is_err());
        assert!(validate_label("a:b").is_ok());
        assert!(validate_label(":b").is_err());
        assert!(validate_issuer("a:b").is_err());
    }
}
