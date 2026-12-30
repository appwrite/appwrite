//! Auth/OIDC/Jwks.php and IdTokenVerifier.php. Only the provider selects the issuer and key URL.
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rsa::pkcs8::{EncodePublicKey, LineEnding};
use rsa::{BoxedUint, PublicKey};
use serde_json::{Map, Value as Json};
use sha2::{Digest, Sha256};
use utopia_auth::jwt::{Audience, Rs256, Verifier};

use super::{Exception, Failure, MAX_BODY, Outcome, client, pkce};

const SKEW: i64 = 60;
const MAX_AGE: i64 = 86400;

fn invalid(message: &str) -> Failure {
    Exception::new(message, 401).into()
}

fn public_key(key: &Json) -> Option<String> {
    if key["kty"] != "RSA" || !(key["use"].is_null() || key["use"] == "sig") {
        return None;
    }
    let modulus = pkce::decode(key["n"].as_str()?)?;
    let exponent = pkce::decode(key["e"].as_str()?)?;
    if modulus.is_empty() || exponent.is_empty() {
        return None;
    }
    let key =
        PublicKey::new(BoxedUint::from_be_slice_vartime(&modulus), BoxedUint::from_be_slice_vartime(&exponent)).ok()?;
    key.to_public_key_pem(LineEnding::LF).ok()
}

/// `Jwks::fetch()`: the provider's RSA signing keys as PEM, by key ID.
pub(crate) async fn fetch(url: &'static str) -> Outcome<HashMap<String, String>> {
    let unavailable = || invalid("Failed to fetch the provider signing keys. Please try again.");
    let malformed = || invalid("The provider returned an invalid signing key document. Please try again.");
    let client = client()
        .map_err(Failure::Server)?
        .with_connect_timeout(Duration::from_secs(5))
        .with_timeout(Duration::from_secs(10));
    let response = client.get(url).header("User-Agent", "Appwrite").send().await.map_err(|_| unavailable())?;
    if response.status().as_u16() != 200 {
        return Err(unavailable());
    }
    let body = response.into_body();
    if body.len() > MAX_BODY {
        return Err(malformed());
    }
    let document: Json = serde_json::from_slice(&body).map_err(|_| malformed())?;
    let keys = document["keys"].as_array().ok_or_else(malformed)?;
    Ok(keys
        .iter()
        .filter_map(|key| {
            let id = key["kid"].as_str().filter(|id| !id.is_empty())?;
            Some((id.to_owned(), public_key(key)?))
        })
        .collect())
}

/// PHP creates a memory cache per provider instance. A key miss permits one early refresh.
pub(super) struct Identity {
    issuer: &'static str,
    url: &'static str,
    keys: HashMap<String, String>,
    fetched: Option<Instant>,
    refreshed: Option<Instant>,
}

impl Identity {
    pub(super) fn new(issuer: &'static str, url: &'static str) -> Self {
        Self { issuer, url, keys: HashMap::new(), fetched: None, refreshed: None }
    }

    async fn key(&mut self, id: &str) -> Outcome<Rs256> {
        if self.fetched.is_none_or(|t| t.elapsed() >= Duration::from_secs(21600)) {
            self.keys = fetch(self.url).await?;
            self.fetched = Some(Instant::now());
        }
        if !self.keys.contains_key(id) && self.refreshed.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
            self.refreshed = Some(Instant::now());
            self.keys = fetch(self.url).await?;
            self.fetched = Some(Instant::now());
        }
        let pem = self.keys.get(id).ok_or_else(|| invalid("Unknown signing key"))?;
        Rs256::new(pem.as_bytes()).map_err(|_| invalid("Invalid signing key"))
    }

    pub(super) async fn verify(
        &mut self,
        token: &str,
        audience: &str,
        nonce: Option<&str>,
        require_nonce: bool,
    ) -> Outcome<Map<String, Json>> {
        let malformed = || invalid("Malformed token");
        let mut parts = token.split('.');
        let header = parts
            .next()
            .and_then(pkce::decode)
            .and_then(|bytes| serde_json::from_slice::<Map<String, Json>>(&bytes).ok())
            .ok_or_else(malformed)?;
        if parts.count() != 2 {
            return Err(malformed());
        }
        let id = header
            .get("kid")
            .and_then(Json::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| invalid("Missing key ID"))?;
        if header.get("alg").is_some_and(|alg| !alg.is_string()) {
            return Err(malformed());
        }
        let check = self.key(id).await?;
        let verifier = Verifier::new(
            check,
            Some(self.issuer.as_bytes()),
            Some(&Audience::One(audience.as_bytes().to_vec())),
            None,
            false,
            SKEW,
        )
        .map_err(|_| malformed())?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| malformed())?.as_secs() as i64;
        let verified = verifier.verify(token.as_bytes(), now).map_err(|error| match error {
            utopia_auth::Error::Verification(message) => invalid(match message.as_str() {
                "Unexpected token issuer" => "Invalid issuer",
                "Unexpected token audience" => {
                    "Audience mismatch. Add the token's client ID to the provider configuration."
                }
                "Token was issued in the future" => "Token issued in the future",
                "Token has expired" | "Token is missing the \"exp\" claim" => "Token expired",
                _ => "Invalid ID token",
            }),
            _ => invalid("Invalid ID token"),
        })?;
        let Json::Object(claims) = php_std::Value::Array(verified).to_json() else {
            return Err(malformed());
        };
        if let Some(iat) = claims.get("iat").and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()))
            && iat < (now - MAX_AGE - SKEW) as f64
        {
            return Err(invalid("Token expired"));
        }
        let claimed = claims.get("nonce").and_then(Json::as_str).filter(|s| !s.is_empty());
        if require_nonce && claimed.is_none() {
            return Err(invalid("Nonce required"));
        }
        if let Some(claimed) = claimed {
            let raw = nonce.filter(|s| !s.is_empty()).ok_or_else(|| invalid("Nonce required"))?;
            if !utopia_auth::hash_equals(raw.as_bytes(), claimed.as_bytes())
                && !utopia_auth::hash_equals(hex::encode(Sha256::digest(raw.as_bytes())).as_bytes(), claimed.as_bytes())
            {
                return Err(invalid("Nonce mismatch"));
            }
        }
        if claims.get("sub").and_then(Json::as_str).is_none_or(str::is_empty) {
            return Err(invalid("Missing subject"));
        }
        Ok(claims)
    }
}
