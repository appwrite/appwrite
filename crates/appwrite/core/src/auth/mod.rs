//! Authentication: API keys, sessions, JWTs, roles and scopes.

pub mod cookies;
pub mod device;
pub mod jwt;
pub mod otp_token;
pub mod proofs;
pub mod roles;
pub mod totp;

use serde_json::Value;
use utopia_database::datetime::Timestamp;

use crate::database::documents::{Session, User};
use crate::database::project::{Key, Project};

/// The claim every minted ephemeral key carries (`Key::PURPOSE_CLAIM`).
pub const PURPOSE_CLAIM: &str = "purpose";

/// Its value (`Key::PURPOSE`).
pub const PURPOSE: &str = "key";

/// API key types (`API_KEY_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyType {
    Standard,
    Ephemeral,
    Dynamic,
    Organization,
    Account,
    OAuth2,
    Unknown,
}

impl KeyType {
    fn parse(prefix: &str) -> Self {
        match prefix {
            "standard" => KeyType::Standard,
            "ephemeral" => KeyType::Ephemeral,
            "dynamic" => KeyType::Dynamic,
            "organization" => KeyType::Organization,
            "account" => KeyType::Account,
            "oauth2" => KeyType::OAuth2,
            _ => KeyType::Unknown,
        }
    }
}

/// A decoded `X-Appwrite-Key` (`Appwrite\Auth\Key`).
#[derive(Debug, Clone)]
pub struct ApiKey {
    pub kind: KeyType,
    pub role: String,
    pub scopes: Vec<String>,
    pub name: String,
    pub project_id: String,
    pub user_id: String,
    pub team_id: String,
    pub expired: bool,
    pub disabled_metrics: Vec<String>,
    /// The matching stored project key (standard keys).
    pub stored: Option<Key>,
}

/// The keys a request can carry beyond the project's: an account key's
/// user (`$user`) and the project's organization (`$team`), each with the
/// keys it owns.
#[derive(Default, Clone, Copy)]
pub struct Owners<'a> {
    pub account: Option<(&'a str, &'a [Key])>,
    pub organization: Option<(&'a str, &'a [Key])>,
}

impl ApiKey {
    /// A key a user or a team owns, as `Key::decode` builds it.
    fn owned(kind: KeyType, role: &str, stored: &Key, project_id: String, user_id: String, team_id: String) -> Self {
        Self {
            kind,
            role: role.to_owned(),
            scopes: stored.scopes.clone(),
            name: stored.name.clone(),
            project_id,
            user_id,
            team_id,
            expired: stored.expire.is_some_and(|e| e < Timestamp::now()),
            disabled_metrics: Vec::new(),
            stored: Some(stored.clone()),
        }
    }

    /// `Key::decode($project, $team, $user, $key)`. `owners` are the keys of
    /// the account key's user and of the project's organization, when the
    /// header is of those types. `None` where PHP throws `USER_UNAUTHORIZED`:
    /// an unknown secret or prefix, a JWT that fails to decode, or an
    /// ephemeral key of another project.
    pub fn decode(project: &Project, header: &str, jwt_keys: &[String], owners: &Owners<'_>) -> Option<Self> {
        let (kind, secret) = match header.split_once('_') {
            Some((prefix, secret)) => (KeyType::parse(prefix), secret),
            None => (KeyType::Standard, header),
        };
        match kind {
            KeyType::Ephemeral | KeyType::Dynamic => {
                let claims = jwt::decode_accepted(jwt_keys, secret, 86_400, 0).ok()?;
                // Every minted key carries the purpose claim, so another JWT
                // signed with the same secret is not a key.
                if claims.get(PURPOSE_CLAIM).and_then(Value::as_str) != Some(PURPOSE) {
                    return None;
                }
                let claim_str = |k: &str| claims.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
                let project_check_disabled = matches!(claims.get("projectCheckDisabled"), Some(Value::Bool(true)));
                let project_id = claim_str("projectId");
                if !project_check_disabled && project_id != project.id {
                    return None;
                }
                // Keys issued before the sequence claim carry none; they
                // expire within a day.
                let sequence = match claims.get("projectSequence") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) => Some(s.clone()),
                    Some(other) => Some(other.to_string()),
                };
                if !project_check_disabled && sequence.is_some_and(|s| s != project.sequence) {
                    return None;
                }
                // Keys from the ephemeral key routes name the organization that owned the project
                // then; a transfer to another one revokes them. Internal keys carry no such claim.
                let team = match claims.get("teamInternalId") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) => Some(s.clone()),
                    Some(Value::Bool(b)) => Some(if *b { "1".to_owned() } else { String::new() }),
                    Some(other) => Some(other.to_string()),
                };
                if !project_check_disabled && team.is_some_and(|t| t != project.team_internal_id) {
                    return None;
                }
                let mut scopes: Vec<String> = claims
                    .get("scopes")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                for s in roles::key_scopes() {
                    if !scopes.iter().any(|x| x == s) {
                        scopes.push((*s).to_owned());
                    }
                }
                let name = claims.get("name").and_then(Value::as_str).unwrap_or("Ephemeral Key").to_owned();
                let disabled_metrics = claims
                    .get("disabledMetrics")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                Some(Self {
                    kind,
                    role: roles::KEYS.to_owned(),
                    scopes,
                    name,
                    project_id,
                    user_id: String::new(),
                    team_id: String::new(),
                    expired: false,
                    disabled_metrics,
                    stored: None,
                })
            }
            KeyType::Standard => {
                let stored = project.keys.iter().find(|k| k.secret == header)?;
                let now = Timestamp::now();
                let expired = stored.expire.map(|e| e < now).unwrap_or(false);
                let mut scopes = stored.scopes.clone();
                for s in roles::key_scopes() {
                    if !scopes.iter().any(|x| x == s) {
                        scopes.push((*s).to_owned());
                    }
                }
                Some(Self {
                    kind,
                    role: roles::KEYS.to_owned(),
                    scopes,
                    name: stored.name.clone(),
                    project_id: project.id.clone(),
                    user_id: String::new(),
                    team_id: String::new(),
                    expired,
                    disabled_metrics: Vec::new(),
                    stored: Some(stored.clone()),
                })
            }
            // An account key: role `users`, its own scopes only.
            KeyType::Account => {
                let (user_id, stored) =
                    owners.account.and_then(|(id, keys)| keys.iter().find(|k| k.secret == header).map(|k| (id, k)))?;
                Some(Self::owned(kind, roles::USERS, stored, String::new(), user_id.to_owned(), String::new()))
            }
            // An organization key: role `keys`, its own scopes only.
            KeyType::Organization => {
                let (team_id, stored) = owners
                    .organization
                    .and_then(|(id, keys)| keys.iter().find(|k| k.secret == header).map(|k| (id, k)))?;
                Some(Self::owned(kind, roles::KEYS, stored, String::new(), String::new(), team_id.to_owned()))
            }
            KeyType::OAuth2 | KeyType::Unknown => None,
        }
    }
}

/// Whether a session was created at or before `invalidated_at`
/// (`auths.sessionsInvalidatedAt`, in the API's date format): PHP compares
/// `DateTime::formatTz($session->getCreatedAt()) <= $invalidatedAt`.
fn invalidated(session: &Session, invalidated_at: Option<&str>) -> bool {
    let Some(invalidated_at) = invalidated_at else { return false };
    session.created_at.as_ref().map(Timestamp::format_tz).unwrap_or_default().as_str() <= invalidated_at
}

/// `hash_equals($known, $user)`: a constant-time comparison.
pub fn hash_equals(known: &str, user: &str) -> bool {
    utopia_auth::hash_equals(known.as_bytes(), user.as_bytes())
}

/// `$proofForToken->verify($secret, $hash)`: `sha256(secret)`, in hex,
/// equals the stored hash.
pub fn token_verify(secret: &str, hash: &str) -> bool {
    utopia_auth::Hash::hash(&utopia_auth::hashes::Sha::new(), secret.as_bytes())
        .is_ok_and(|hashed| utopia_auth::hash_equals(hash.as_bytes(), &hashed))
}

/// `Type::generateBackupCodes()`: six 10-character hex tokens.
pub fn backup_codes() -> crate::Result<Vec<String>> {
    let token = utopia_auth::proofs::Token::new(10).map_err(|e| crate::Error::internal(e.to_string()))?;
    Ok((0..6).map(|_| token.token()).collect())
}

/// `User::sessionVerify($secret, $proofForToken, $invalidatedAt)`:
/// `sha256(secret)` equals the stored hash, the session has not expired and
/// was created after the project's sessions were last invalidated.
pub fn session_verify<'a>(sessions: &'a [Session], secret: &str, invalidated_at: Option<&str>) -> Option<&'a Session> {
    if secret.is_empty() {
        return None;
    }
    let now = Timestamp::now();
    sessions.iter().find(|s| {
        !invalidated(s, invalidated_at)
            && s.provider.is_some()
            && s.secret.as_deref().is_some_and(|stored| token_verify(secret, stored))
            && s.expire.map(|e| e >= now).unwrap_or(false)
    })
}

/// `User::sessionActive($sessionId, $invalidatedAt)`.
pub fn session_active(user: &User, session_id: &str, invalidated_at: Option<&str>) -> bool {
    let now: Timestamp = Timestamp::now();
    user.sessions
        .iter()
        .find(|s| s.id == session_id)
        .is_some_and(|s| !invalidated(s, invalidated_at) && s.expire.map(|e| e >= now).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};
    use utopia_database::Document;

    use super::{ApiKey, KeyType, Owners, PURPOSE, PURPOSE_CLAIM, jwt, session_active, session_verify};
    use crate::database::Project;
    use crate::database::documents::{Session, User};

    const SECRET: &str = "test-openssl-key";

    fn project() -> Project {
        let mut document = Document::default();
        document.put("$id", utopia_database::Value::from("p1"));
        document.put("$sequence", utopia_database::Value::from("7"));
        document.put("teamInternalId", utopia_database::Value::from("3"));
        Project::from(&document)
    }

    fn ephemeral(claims: Value) -> String {
        let Value::Object(mut claims) = claims else { unreachable!() };
        claims.entry(PURPOSE_CLAIM).or_insert_with(|| PURPOSE.into());
        format!("ephemeral_{}", jwt::encode(SECRET, claims, 3600))
    }

    fn decode(header: &str) -> Option<ApiKey> {
        ApiKey::decode(&project(), header, &[SECRET.to_owned()], &Owners::default())
    }

    #[test]
    fn refuses_unknown_secrets_and_prefixes() {
        assert!(decode("standard_unknown").is_none());
        assert!(decode("unknown").is_none());
        assert!(decode("oauth2_whatever").is_none());
        assert!(decode("account_whatever").is_none());
        assert!(decode("organization_whatever").is_none());
    }

    #[test]
    fn refuses_an_ephemeral_key_that_fails_to_decode() {
        assert!(decode("ephemeral_not.a.jwt").is_none());
        let other = format!("ephemeral_{}", jwt::encode("other-key", Map::new(), 3600));
        assert!(decode(&other).is_none());
    }

    #[test]
    fn refuses_an_ephemeral_key_without_the_purpose_claim() {
        let mut claims = Map::new();
        claims.insert("projectId".into(), "p1".into());
        assert!(decode(&format!("ephemeral_{}", jwt::encode(SECRET, claims.clone(), 3600))).is_none());
        assert!(decode(&format!("dynamic_{}", jwt::encode(SECRET, claims, 3600))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "purpose": "session"}))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "purpose": true}))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1"}))).is_some());
    }

    #[test]
    fn binds_ephemeral_keys_to_the_project_and_its_sequence() {
        assert!(decode(&ephemeral(json!({"projectId": "p2"}))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "projectSequence": 8}))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "projectSequence": "8"}))).is_none());

        let key = decode(&ephemeral(json!({"projectId": "p1", "projectSequence": 7}))).expect("same sequence");
        assert_eq!(key.kind, KeyType::Ephemeral);
        assert!(!key.expired);
        // Keys issued before the sequence claim carry none.
        assert!(decode(&ephemeral(json!({"projectId": "p1"}))).is_some());
        // With the project check off, neither is checked.
        let unchecked = json!({"projectId": "p2", "projectSequence": 8, "projectCheckDisabled": true});
        assert!(decode(&ephemeral(unchecked)).is_some());
    }

    #[test]
    fn revokes_ephemeral_keys_of_the_projects_former_organization() {
        // PHP compares `(string) $teamInternalId` with the project's.
        assert!(decode(&ephemeral(json!({"projectId": "p1", "teamInternalId": 3}))).is_some());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "teamInternalId": "3"}))).is_some());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "teamInternalId": 4}))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "teamInternalId": "4"}))).is_none());
        assert!(decode(&ephemeral(json!({"projectId": "p1", "teamInternalId": ""}))).is_none());
        // No claim, or null: an internal key, not checked.
        assert!(decode(&ephemeral(json!({"projectId": "p1", "teamInternalId": null}))).is_some());
        assert!(decode(&ephemeral(json!({"projectId": "p1"}))).is_some());
        // With the project check off, it is not checked either.
        let unchecked = json!({"projectId": "p1", "teamInternalId": 4, "projectCheckDisabled": true});
        assert!(decode(&ephemeral(unchecked)).is_some());
    }

    /// A session with secret `secret`, created at `created`, expiring in 2099.
    fn session(id: &str, created: &str) -> Session {
        let mut document = Document::default();
        document.put("$id", utopia_database::Value::from(id));
        document.put("$createdAt", utopia_database::Value::from(created));
        document.put("provider", utopia_database::Value::from("email"));
        // sha256("secret")
        document.put(
            "secret",
            utopia_database::Value::from("2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b"),
        );
        document.put("expire", utopia_database::Value::from("2099-01-01T00:00:00.000+00:00"));
        Session::from(&document)
    }

    #[test]
    fn sessions_created_before_the_project_invalidated_them_do_not_verify() {
        let sessions = [session("s1", "2026-01-01T00:00:00.000+00:00")];
        assert_eq!(session_verify(&sessions, "secret", None).map(|s| s.id.as_str()), Some("s1"));
        assert!(session_verify(&sessions, "other", None).is_none());
        assert!(session_verify(&sessions, "secret", Some("2026-01-01T00:00:00.000+00:00")).is_none());
        assert!(session_verify(&sessions, "secret", Some("2026-06-01T00:00:00.000+00:00")).is_none());
        assert!(session_verify(&sessions, "secret", Some("2025-12-31T23:59:59.999+00:00")).is_some());

        let user = User { sessions: sessions.to_vec(), ..User::default() };
        assert!(session_active(&user, "s1", None));
        assert!(!session_active(&user, "s2", None));
        assert!(!session_active(&user, "s1", Some("2026-06-01T00:00:00.000+00:00")));
        assert!(session_active(&user, "s1", Some("2025-12-31T23:59:59.999+00:00")));
    }
}
