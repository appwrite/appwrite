//! The check of an ID token an app got from the provider itself (`Auth/OIDC/{IdTokenVerifier,Jwks}.php`).

use std::collections::HashMap;

use php_std::{Value as PhpValue, value};
use serde_json::{Map, Value as Json, json};
use sha2::{Digest, Sha256};
use utopia_auth::jwt::{Rs256, SignatureCheck};
use utopia_cache::Cache;
use utopia_database::datetime::Timestamp;

use appwrite_core::database::list_cache::md5;
use appwrite_core::{Error, ErrorType, Result};

use crate::identities::php_empty;
use crate::oauth2::{Failure, oidc};

/// `Jwks::TTL`.
const KEYS_TTL: i64 = 21_600;
/// `Jwks::REFRESH_COOLDOWN`.
const REFRESH_COOLDOWN: i64 = 60;
/// `IdTokenVerifier::CLOCK_SKEW`.
const CLOCK_SKEW: f64 = 60.0;
/// `IdTokenVerifier::MAX_AGE`.
const MAX_AGE: f64 = 86_400.0;
const ALGORITHMS: [&str; 6] = ["HS256", "HS384", "HS512", "RS256", "RS384", "RS512"];

const MOCK_ISSUERS: &[&str] = &["https://localhost/v1/mock"];
const MOCK_KEYS: &str = "http://localhost/v1/mock/tests/general/oauth2/jwks";

/// A provider's `idToken` settings (`app/config/oAuthProviders.json`).
pub struct Profile<'a> {
    pub issuers: &'a [&'a str],
    /// Where the provider publishes its signing keys.
    pub keys: &'a str,
    pub nonce_required: bool,
}

/// The `idToken` settings of `provider`, `None` when it issues none an app may sign in with.
pub(crate) fn profile(provider: &str) -> Option<Profile<'static>> {
    Some(match provider {
        "apple" => Profile {
            issuers: &["https://appleid.apple.com"],
            keys: "https://appleid.apple.com/auth/keys",
            nonce_required: true,
        },
        "google" => Profile {
            issuers: &["https://accounts.google.com", "accounts.google.com"],
            keys: "https://www.googleapis.com/oauth2/v3/certs",
            nonce_required: false,
        },
        "mock" => Profile { issuers: MOCK_ISSUERS, keys: MOCK_KEYS, nonce_required: false },
        "mock-unverified" => Profile { issuers: MOCK_ISSUERS, keys: MOCK_KEYS, nonce_required: true },
        _ => return None,
    })
}

fn invalid(message: &str) -> Error {
    Error::with_message(ErrorType::UserOauth2TokenInvalid, message.to_owned())
}

/// `base64_decode(strtr($part, '-_', '+/'))`, which skips anything that is not base64.
fn decode(part: &str) -> Vec<u8> {
    let standard = part.replace('-', "+").replace('_', "/");
    php_std::encoding::base64_decode(standard.as_bytes(), false).unwrap_or_default()
}

/// A timestamp claim, a numeric string included.
fn number(claims: &Map<String, Json>, name: &str) -> Option<f64> {
    claims.get(name).and_then(value::numeric).map(|number| number.as_f64())
}

/// `Jwks::getKey()`: the signing key `id` of `url` as PEM, from `cache`. An unknown ID fetches the
/// keys again, once a minute.
async fn key(cache: &Cache, url: &str, id: &str) -> Result<Option<String>> {
    let hash = md5(url);
    let name = format!("oidc-jwks-pem:{hash}");
    let mut keys = match cache.load(&name, KEYS_TTL, "").await.map_err(uncached)? {
        Some(PhpValue::Array(keys)) => serde_json::from_value(PhpValue::Array(keys).to_json()).unwrap_or_default(),
        _ => fetch(cache, url, &name).await?,
    };
    if let Some(key) = keys.remove(id) {
        return Ok(Some(key));
    }
    let cooldown = format!("oidc-jwks-refresh:{hash}");
    if cache.load(&cooldown, REFRESH_COOLDOWN, "").await.map_err(uncached)?.is_some() {
        return Ok(None);
    }
    let started = PhpValue::from_json(&json!([Timestamp::now().unix()]));
    cache.save(&cooldown, &started, "", 0).await.map_err(uncached)?;
    Ok(fetch(cache, url, &name).await?.remove(id))
}

/// The provider's keys, stored in the cache as `name`.
async fn fetch(cache: &Cache, url: &str, name: &str) -> Result<HashMap<String, String>> {
    let keys = oidc::fetch(url).await.map_err(|failure| match failure {
        Failure::Provider(exception) => Error::with_message(ErrorType::UserOauth2ProviderError, exception.message),
        Failure::Server(error) => error,
    })?;
    // No usable key is PHP's empty array, never an object, which the cache refuses.
    let stored = if keys.is_empty() { json!([]) } else { json!(keys) };
    cache.save(name, &PhpValue::from_json(&stored), "", 0).await.map_err(uncached)?;
    Ok(keys)
}

fn uncached(error: utopia_cache::Error) -> Error {
    utopia_database::Error::from(error).into()
}

/// `IdTokenVerifier::verify()`: the claims of `token`, signed by the provider for one of
/// `audiences`. A nonce the token carries must be `nonce`, or its SHA-256. `cache` keeps the
/// provider's signing keys.
pub async fn verify(
    cache: &Cache,
    profile: &Profile<'_>,
    token: &str,
    audiences: &[String],
    nonce: &str,
) -> Result<Map<String, Json>> {
    let parts: Vec<&str> = token.split('.').collect();
    let [header, payload, signature] = parts[..] else {
        return Err(invalid("Malformed token"));
    };
    let fields = match serde_json::from_slice(&decode(header)) {
        Ok(Json::Object(fields)) => fields,
        Ok(Json::Array(_)) => Map::new(),
        _ => return Err(invalid("Malformed token")),
    };
    let id = fields.get("kid").and_then(Json::as_str).filter(|id| !id.is_empty());
    let id = id.ok_or_else(|| invalid("Missing key ID"))?;
    let algorithm = match fields.get("alg") {
        None | Some(Json::Null) => "",
        Some(Json::String(algorithm)) => algorithm,
        Some(_) => return Err(invalid("Malformed token")),
    };
    let pem = key(cache, profile.keys, id).await?.ok_or_else(|| invalid("Unknown signing key"))?;
    let check = Rs256::new(pem.as_bytes()).map_err(|_| invalid("Invalid signing key"))?;
    check.key_id().map_err(|_| invalid("Invalid signing key"))?;

    if php_empty(algorithm) {
        return Err(invalid("Invalid token: Missing header algo"));
    }
    if !ALGORITHMS.contains(&algorithm) {
        return Err(invalid("Invalid token: Unsupported header algo"));
    }
    // Always checked as RS256, whichever algorithm the header names.
    let input = format!("{header}.{payload}");
    if !check.verify_signature(input.as_bytes(), &decode(signature)).unwrap_or(false) {
        return Err(invalid("Invalid token: Signature failed"));
    }
    let Ok(Json::Object(claims)) = serde_json::from_slice(&decode(payload)) else {
        return Err(invalid("JSON failed: Syntax error"));
    };

    let now = Timestamp::now().unix() as f64;
    let expiry = number(&claims, "exp");
    let issued = number(&claims, "iat");
    if expiry.is_some_and(|expiry| now >= expiry + CLOCK_SKEW)
        || issued.is_some_and(|issued| now >= issued + MAX_AGE - CLOCK_SKEW)
    {
        return Err(invalid("Invalid token: Expired"));
    }
    if number(&claims, "nbf").is_some_and(|start| now <= start - CLOCK_SKEW) {
        return Err(invalid("Invalid token: Not now"));
    }
    if expiry.is_none() {
        return Err(invalid("Token expired"));
    }
    if issued.is_some_and(|issued| issued > now + CLOCK_SKEW) {
        return Err(invalid("Token issued in the future"));
    }
    let issuer = claims.get("iss").and_then(Json::as_str);
    if !issuer.is_some_and(|issuer| profile.issuers.contains(&issuer)) {
        return Err(invalid("Invalid issuer"));
    }
    let accepted = |audience: &Json| audience.as_str().is_some_and(|audience| audiences.iter().any(|a| a == audience));
    let meant = match claims.get("aud") {
        Some(Json::Array(claimed)) => claimed.iter().any(accepted),
        Some(claimed) => accepted(claimed),
        None => false,
    };
    if !meant {
        return Err(invalid("Audience mismatch. Add the token's client ID to the provider configuration."));
    }
    match claims.get("nonce").and_then(Json::as_str).filter(|claimed| !claimed.is_empty()) {
        Some(_) if nonce.is_empty() => return Err(invalid("Nonce required")),
        Some(claimed) => {
            let hashed = hex::encode(Sha256::digest(nonce.as_bytes()));
            let matches = |given: &str| utopia_auth::hash_equals(claimed.as_bytes(), given.as_bytes());
            if !matches(nonce) && !matches(&hashed) {
                return Err(invalid("Nonce mismatch"));
            }
        }
        None if profile.nonce_required => return Err(invalid("Nonce required")),
        None => {}
    }
    if claims.get("sub").and_then(Json::as_str).is_none_or(str::is_empty) {
        return Err(invalid("Missing subject"));
    }
    Ok(claims)
}
