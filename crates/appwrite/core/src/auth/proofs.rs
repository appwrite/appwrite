//! The proofs a request resource hands the account and user actions
//! (`app/init/resources/request.php`: `proofForPassword`, `proofForToken`,
//! `proofForCode`), the token constants they use (`app/init/constants.php`)
//! and the session store a client keeps.

use utopia_auth::Hash;
use utopia_auth::hashes::{Argon2, Sha};
use utopia_database::Value;
use utopia_database::value::from_plain;

use crate::{Error, Result};

/// `TOKEN_TYPE_VERIFICATION`.
pub const TOKEN_TYPE_VERIFICATION: i64 = 2;
/// `TOKEN_TYPE_RECOVERY`.
pub const TOKEN_TYPE_RECOVERY: i64 = 3;
/// `TOKEN_TYPE_MAGIC_URL`.
pub const TOKEN_TYPE_MAGIC_URL: i64 = 5;
/// `TOKEN_TYPE_PHONE`.
pub const TOKEN_TYPE_PHONE: i64 = 6;
/// `TOKEN_TYPE_OAUTH2`.
pub const TOKEN_TYPE_OAUTH2: i64 = 7;
/// `TOKEN_TYPE_GENERIC`.
pub const TOKEN_TYPE_GENERIC: i64 = 8;
/// `TOKEN_TYPE_EMAIL` (OTP).
pub const TOKEN_TYPE_EMAIL: i64 = 9;
/// `TOKEN_TYPE_VERIFICATION_OTP`.
pub const TOKEN_TYPE_VERIFICATION_OTP: i64 = 10;
/// `TOKEN_TYPE_RECOVERY_OTP`.
pub const TOKEN_TYPE_RECOVERY_OTP: i64 = 11;
/// `TOKEN_TYPE_PASSKEY`.
pub const TOKEN_TYPE_PASSKEY: i64 = 12;
/// `TOKEN_TYPE_QR`.
pub const TOKEN_TYPE_QR: i64 = 13;

/// `TOKEN_EXPIRATION_LOGIN_LONG`: a year.
pub const TOKEN_EXPIRATION_LOGIN_LONG: i64 = 31_536_000;
/// `TOKEN_EXPIRATION_CONFIRM`: an hour.
pub const TOKEN_EXPIRATION_CONFIRM: i64 = 3600;
/// `TOKEN_EXPIRATION_RECOVERY`: an hour.
pub const TOKEN_EXPIRATION_RECOVERY: i64 = 3600;
/// `TOKEN_EXPIRATION_OTP`: 15 minutes.
pub const TOKEN_EXPIRATION_OTP: i64 = 900;
/// `TOKEN_LENGTH_MAGIC_URL`.
pub const TOKEN_LENGTH_MAGIC_URL: i64 = 64;

/// The name a log gives the hash a user's row names: one of the registered ones, else `other`.
pub fn hash_kind(name: &str) -> &'static str {
    ["argon2", "bcrypt", "scrypt", "scryptMod", "sha", "md5", "phpass"]
        .into_iter()
        .find(|known| *known == name)
        .unwrap_or("other")
}

/// `proofForPassword`'s hash: Argon2id with 7168 KiB, 5 passes and 1 lane.
pub fn proof() -> Box<dyn Hash> {
    let mut argon2 = Argon2::new();
    argon2.set_memory_cost(7168).set_time_cost(5).set_threads(1);
    Box::new(argon2)
}

/// `$proofForPassword->hash($password)`, on the blocking pool.
pub async fn hash_password(password: String) -> Result<String> {
    let hashed = utopia_async::spawn_blocking(move || proof().hash(password.as_bytes()))
        .await
        .map_err(|e| Error::internal(e.to_string()))?
        .map_err(|e| Error::internal(e.to_string()))?;
    String::from_utf8(hashed).map_err(|e| Error::internal(e.to_string()))
}

/// `ProofsPassword::createHash($hash, $hashOptions)->verify($password, $stored)`, on the
/// blocking pool: the stored hash checked with the algorithm and options the user's row names.
pub async fn verify_password(
    kind: String,
    options: serde_json::Value,
    password: String,
    stored: String,
) -> Result<bool> {
    Ok(check_password(kind, options, password, stored).await?.unwrap_or(false))
}

/// [`verify_password`], `None` when the check itself failed: the row's options or costs cannot
/// hash a password.
pub async fn check_password(
    kind: String,
    options: serde_json::Value,
    password: String,
    stored: String,
) -> Result<Option<bool>> {
    let options = match php_std::Value::from_json(&options) {
        php_std::Value::Array(options) => options,
        _ => php_std::Array::new(),
    };
    let hash =
        utopia_auth::proofs::Password::create_hash(&kind, &options).map_err(|e| Error::internal(e.to_string()))?;
    utopia_async::spawn_blocking(move || hash.verify(password.as_bytes(), stored.as_bytes()).ok())
        .await
        .map_err(|e| Error::internal(e.to_string()))
}

/// `!(new PasswordHistory($history, createHash($hash, $hashOptions)))->isValid($password)`: one
/// of the non-empty `history` hashes verifies `password` under the user's algorithm, on the
/// blocking pool.
pub async fn in_history(
    kind: String,
    options: serde_json::Value,
    password: String,
    history: Vec<String>,
) -> Result<bool> {
    let options = match php_std::Value::from_json(&options) {
        php_std::Value::Array(options) => options,
        _ => php_std::Array::new(),
    };
    let hash =
        utopia_auth::proofs::Password::create_hash(&kind, &options).map_err(|e| Error::internal(e.to_string()))?;
    utopia_async::spawn_blocking(move || {
        history
            .iter()
            .filter(|h| !h.is_empty())
            .any(|h| hash.verify(password.as_bytes(), h.as_bytes()).unwrap_or(false))
    })
    .await
    .map_err(|e| Error::internal(e.to_string()))
}

/// `password_needs_rehash($hash, PASSWORD_ARGON2ID, $options)` for [`proof`]'s options: true
/// unless `hash` is an Argon2id hash of version 19 with exactly those costs.
pub fn needs_rehash(hash: &str) -> bool {
    let Some(rest) = hash.strip_prefix("$argon2id$") else { return true };
    let mut fields = rest.split('$');
    let (Some(version), Some(costs)) = (fields.next(), fields.next()) else { return true };
    version != "v=19" || costs != "m=7168,t=5,p=1"
}

/// `$proofForToken->hash($secret)` and `$proofForCode->hash($secret)`: SHA-256, in hex.
pub fn token_hash(secret: &str) -> Result<String> {
    let hashed = Sha::new().hash(secret.as_bytes()).map_err(|e| Error::internal(e.to_string()))?;
    String::from_utf8(hashed).map_err(|e| Error::internal(e.to_string()))
}

/// `$proofForToken->generate()`: a session secret (`new Token()`, 256 hex characters).
pub fn session_secret() -> String {
    utopia_auth::proofs::Token::default().token()
}

/// `$proofForCode->generate()`: a 6-digit code (`new Code()`).
pub fn code() -> String {
    utopia_auth::proofs::Code::default().code()
}

/// `(new Token($length))->generate()`: `length` hex characters.
pub fn token(length: i64) -> Result<String> {
    Ok(utopia_auth::proofs::Token::new(length).map_err(|e| Error::internal(e.to_string()))?.token())
}

/// `(new Phrase())->generate()`: a security phrase for a token mail.
pub fn phrase() -> String {
    utopia_auth::proofs::Phrase::new().phrase()
}

/// The session store a client keeps (`Store` with `id` and `secret`), encoded.
pub fn session_store(id: &str, secret: &str) -> Result<String> {
    let mut store = utopia_auth::Store::new();
    store.set_property(b"id", php_std::Value::from(id)).set_property(b"secret", php_std::Value::from(secret));
    store.encode().map_err(|e| Error::internal(e.to_string()))
}

/// `$hash->getOptions()`, the `hashOptions` attribute.
pub fn hash_options(hash: &dyn Hash) -> Value {
    from_plain(php_std::Value::Array(hash.options().as_array().clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_names_only_registered_hashes() {
        assert_eq!(hash_kind("scryptMod"), "scryptMod");
        assert_eq!(hash_kind("plaintext"), "other");
        assert_eq!(hash_kind(""), "other");
    }

    #[test]
    fn only_the_proofs_own_argon2id_costs_keep_a_hash() {
        let current = "$argon2id$v=19$m=7168,t=5,p=1$c2FsdHNhbHQ$aGFzaA";
        assert!(!needs_rehash(current));
        for stale in [
            "$argon2id$v=19$m=65536,t=4,p=1$c2FsdA$aGFzaA",
            "$argon2i$v=19$m=7168,t=5,p=1$c2FsdA$aGFzaA",
            "$argon2id$v=16$m=7168,t=5,p=1$c2FsdA$aGFzaA",
            "$2y$10$abcdefghijklmnopqrstuv",
            "5f4dcc3b5aa765d61d8327deb882cf99",
            "",
        ] {
            assert!(needs_rehash(stale), "{stale}");
        }
    }

    #[test]
    fn a_secret_is_hashed_as_the_stored_sessions_are() {
        assert_eq!(token_hash("secret").unwrap(), "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b");
        assert!(crate::auth::token_verify("secret", &token_hash("secret").unwrap()));
        assert_eq!(session_secret().len(), 256);
        let code = code();
        assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");
        assert_eq!(token(TOKEN_LENGTH_MAGIC_URL).unwrap().len(), 64);
    }
}
