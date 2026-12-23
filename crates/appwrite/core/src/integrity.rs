//! App integrity (PHP: `src/Appwrite/Integrity`): the project's mode, and the token a client that
//! passed its platform's check sends in `X-Appwrite-Integrity`. PHP signs the tokens.

use serde_json::Value;

use crate::auth::jwt;
use crate::database::Project;

/// `Token::TYPE`.
const TYPE: &str = "integrity";

/// `Token::MAX_DURATION`: the longest lifetime a project can set, in seconds.
const MAX_DURATION: i64 = 604_800;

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
    ProofOfWork,
    Turnstile,
    ReCaptcha,
    PlayIntegrity,
    /// A debug token the project created, for a device that cannot pass its platform's check.
    Debug,
}

impl Provider {
    /// `Provider::tryFrom($name)`.
    fn named(name: &str) -> Option<Self> {
        match name {
            "proof-of-work" => Some(Provider::ProofOfWork),
            "turnstile" => Some(Provider::Turnstile),
            "recaptcha" => Some(Provider::ReCaptcha),
            "play-integrity" => Some(Provider::PlayIntegrity),
            "debug" => Some(Provider::Debug),
            _ => None,
        }
    }
}

/// `Token::verify($token, $project)`, with the keys of [`crate::config::Config::signing_keys`]:
/// the provider that vouched for the client, when the signature and expiry are valid, the token
/// was issued for this project, and the platform it names still uses that provider. Debug tokens
/// come from a secret the project created, not from a platform, so they skip the platform check.
pub fn verify(token: &str, project: &Project, keys: &[String]) -> Option<Provider> {
    if token.is_empty() {
        return None;
    }
    // Tokens carry no iat, so expiry comes from exp alone.
    let claims = jwt::decode_accepted(keys, token, MAX_DURATION, 0).ok()?;
    let claim = |key: &str| claims.get(key).and_then(Value::as_str).unwrap_or("");
    if claim("type") != TYPE || claim("projectId") != project.id {
        return None;
    }
    let provider = Provider::named(claim("provider"))?;
    if provider == Provider::Debug {
        return Some(provider);
    }
    let platform = project.platforms.iter().find(|platform| platform.id == claim("platformId"))?;
    (platform.integrity.as_deref() == Some(claim("provider"))).then_some(provider)
}
