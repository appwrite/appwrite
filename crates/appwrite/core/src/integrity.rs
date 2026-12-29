//! App integrity (PHP: `src/Appwrite/Integrity`): the project's mode, and the token a client that
//! passed its platform's check sends in `X-Appwrite-Integrity`. PHP signs the tokens.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use sha2::{Digest, Sha256};
use utopia_auth::jwt::{Audience, Rs256, Verifier};
use utopia_database::Database;

use crate::Result;
use crate::database::Project;
use crate::database::documents::Attributes;

/// `Token::TYPE`.
const TYPE: &str = "integrity+jwt";

/// `Token::DURATION`: the lifetime in seconds when the project sets none.
pub const DURATION: i64 = 3600;

/// `Mode`: how a project treats client requests without a valid integrity token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Not checked.
    Disabled,
    /// Counted, but let through, to see what enforcing would block.
    Monitor,
    /// Rejected.
    Enforced,
}

impl Mode {
    /// `Mode::tryFrom($project->getAttribute('auths', [])['integrity'] ?? '') ?? Mode::Disabled`.
    pub fn of(project: &Project) -> Self {
        match project.auth("integrity").and_then(Value::as_str) {
            Some("monitor") => Mode::Monitor,
            Some("enforced") => Mode::Enforced,
            _ => Mode::Disabled,
        }
    }
}

/// `Provider`: who vouches for a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    PlayIntegrity,
    /// A debug token the project created, for a device that cannot pass its platform's check.
    Debug,
}

impl Provider {
    /// `Provider::tryFrom($name)`.
    fn named(name: &str) -> Option<Self> {
        match name {
            "play-integrity" => Some(Provider::PlayIntegrity),
            "debug" => Some(Provider::Debug),
            _ => None,
        }
    }
}

/// `Token::verify($token, $project, $dbForPlatform)`: the provider that vouched for the client, when
/// the signature and expiry are valid, the token was issued for this project, and the platform it
/// names still uses that provider or its debug token still exists.
pub async fn verify(token: &str, project: &Project, platform_db: &Database) -> Result<Option<Provider>> {
    let public_key = project.document.string_or_empty("publicKey");
    if token.is_empty() || public_key.is_empty() {
        return Ok(None);
    }
    let Some(claims) = claims(token, &project.id, public_key.as_bytes()) else {
        return Ok(None);
    };
    let claim = |key: &str| claims.get(key).and_then(Value::as_str).unwrap_or("");
    let subject = claim("sub");
    let Some(provider) = Provider::named(claim("provider")) else {
        return Ok(None);
    };
    if provider == Provider::Debug {
        let authorization = platform_db.authorization();
        let read = platform_db.get_document("integrityDebugTokens", subject, Vec::new(), false);
        let stored = authorization.skip(read).await?;
        // The hash ties the row to this token, not to an earlier one that had the same ID.
        let hash = hex::encode(Sha256::digest(token.as_bytes()));
        let valid = stored.string("projectInternalId").as_deref() == Some(project.sequence.as_str())
            && utopia_auth::hash_equals(stored.string_or_empty("hash").as_bytes(), hash.as_bytes());
        return Ok(valid.then_some(provider));
    }
    let platform = project.platforms.iter().find(|platform| platform.id == subject);
    Ok(platform.filter(|platform| platform.integrity.as_deref() == Some(claim("provider"))).map(|_| provider))
}

/// The claims of a valid token of this project.
fn claims(token: &str, project: &str, public_key: &[u8]) -> Option<Value> {
    let audience = Audience::One(project.as_bytes().to_vec());
    let check = Rs256::new(public_key).ok()?;
    let verifier = Verifier::new(check, None, Some(&audience), Some(TYPE.as_bytes()), false, 0).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64);
    verifier.verify(token.as_bytes(), now).ok()?;
    // Verified, so the payload is read as it is.
    let payload = URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    serde_json::from_slice(&payload).ok()
}
