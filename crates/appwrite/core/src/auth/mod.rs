//! Authentication: API keys, sessions, JWTs, roles and scopes.

pub mod cookies;
pub mod device;
pub mod identity;
pub mod jobs;
pub mod jwt;
pub mod otp_token;
pub mod passkeys;
pub mod proofs;
pub mod roles;
pub mod session;
pub mod totp;

use serde_json::Value;
use utopia_database::datetime::Timestamp;

use crate::database::documents::{Session, Sessions, User};
use crate::database::project::{Key, Project};

/// The claim every minted ephemeral key carries (`Key::PURPOSE_CLAIM`).
pub const PURPOSE_CLAIM: &str = "purpose";

/// Its value (`Key::PURPOSE`).
pub const PURPOSE: &str = "key";

/// The secret of a new stored project key.
pub fn new_project_key_secret() -> String {
    format!("standard_{}", hex::encode(utopia_auth::random_bytes(128)))
}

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

    /// The prefix the type's secret starts with (`standard`, `ephemeral`, ...), or `unknown`.
    pub fn name(self) -> &'static str {
        match self {
            KeyType::Standard => "standard",
            KeyType::Ephemeral => "ephemeral",
            KeyType::Dynamic => "dynamic",
            KeyType::Organization => "organization",
            KeyType::Account => "account",
            KeyType::OAuth2 => "oauth2",
            KeyType::Unknown => "unknown",
        }
    }
}

/// When the grant behind an OAuth2 token ends. An edition with such tokens leaves it in the request's
/// context: a key made, changed or read through one lasts no longer than the grant.
#[derive(Debug, Clone, Copy)]
pub struct GrantEnd(pub Timestamp);

impl GrantEnd {
    /// A key that never expires outlives every grant that ends.
    pub fn covers(&self, expire: Option<Timestamp>) -> bool {
        expire.is_some_and(|expire| expire <= self.0)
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
    /// When the key stops working, `None` when it never does.
    pub expire: Option<Timestamp>,
    pub disabled_metrics: Vec<String>,
    /// The function or site an ephemeral key was minted for, or empty. It
    /// tells who is calling and grants nothing.
    pub function_id: String,
    pub site_id: String,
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
    /// Whether a request with this key may create a project key with these scopes and expiry, or change
    /// one into it. A key is a fixed grant, so nothing it makes reaches further than itself. Only an
    /// organization's key gives scopes it does not hold: provisioning project keys is its purpose.
    pub fn may_create_project_key(&self, scopes: &[String], expire: Option<Timestamp>) -> bool {
        if let Some(own) = self.expire
            && expire.is_none_or(|expire| expire > own)
        {
            return false;
        }

        self.kind == KeyType::Organization || scopes.iter().all(|scope| self.scopes.contains(scope))
    }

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
            expire: stored.expire,
            disabled_metrics: Vec::new(),
            function_id: String::new(),
            site_id: String::new(),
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
                    expire: claims
                        .get("exp")
                        .and_then(Value::as_i64)
                        .and_then(|at| Timestamp::parse(&format!("@{at}"))),
                    disabled_metrics,
                    function_id: claim_str("functionId"),
                    site_id: claim_str("siteId"),
                    stored: None,
                })
            }
            KeyType::Standard => {
                let stored = project.keys.iter().find(|k| hash_equals(&k.secret, header))?;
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
                    expire: stored.expire,
                    disabled_metrics: Vec::new(),
                    function_id: String::new(),
                    site_id: String::new(),
                    stored: Some(stored.clone()),
                })
            }
            // An account key: role `users`, its own scopes only.
            KeyType::Account => {
                let (user_id, stored) = owners
                    .account
                    .and_then(|(id, keys)| keys.iter().find(|k| hash_equals(&k.secret, header)).map(|k| (id, k)))?;
                Some(Self::owned(kind, roles::USERS, stored, String::new(), user_id.to_owned(), String::new()))
            }
            // An organization key: role `keys`, its own scopes only.
            KeyType::Organization => {
                let (team_id, stored) = owners
                    .organization
                    .and_then(|(id, keys)| keys.iter().find(|k| hash_equals(&k.secret, header)).map(|k| (id, k)))?;
                Some(Self::owned(kind, roles::KEYS, stored, String::new(), String::new(), team_id.to_owned()))
            }
            KeyType::OAuth2 | KeyType::Unknown => None,
        }
    }
}

/// Whether a session was created at or before `invalidated_at`
/// (`auths.sessionsInvalidatedAt`, in the API's date format): PHP compares
/// `DateTime::formatTz($session->getCreatedAt()) <= $invalidatedAt`.
pub fn invalidated(created_at: Option<Timestamp>, invalidated_at: Option<&str>) -> bool {
    let Some(invalidated_at) = invalidated_at else { return false };
    created_at.as_ref().map(Timestamp::format_tz).unwrap_or_default().as_str() <= invalidated_at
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

/// Execution creation already authenticated the caller. As in Executions/Create.php,
/// the last session matching the stored proof supplies the JWT session ID.
pub fn execution_session(sessions: &Sessions, secret: &str) -> Option<Session> {
    if secret.is_empty() {
        return None;
    }
    let hashed = proofs::token_hash(secret).ok()?;
    sessions.matching(|s| s.secret().is_some_and(|stored| utopia_auth::hash_equals(stored, hashed.as_bytes()))).last()
}

/// `User::sessionVerify($secret, $proofForToken, $invalidatedAt)`:
/// `sha256(secret)` equals the stored hash, the session has not expired and
/// was created after the project's sessions were last invalidated. The first
/// such session, as PHP returns it.
///
/// PHP hashes the secret again for every stored session; it is hashed once
/// here, and only the session found is typed, so a user holding many
/// sessions costs one hash and a comparison per session.
pub fn session_verify(sessions: &Sessions, secret: &str, invalidated_at: Option<&str>) -> Option<Session> {
    if secret.is_empty() {
        return None;
    }
    let hashed = utopia_auth::Hash::hash(&utopia_auth::hashes::Sha::new(), secret.as_bytes()).ok()?;
    let now = Timestamp::now();
    sessions
        .matching(|s| s.has_provider() && s.secret().is_some_and(|stored| utopia_auth::hash_equals(stored, &hashed)))
        .find(|s| s.expire.is_some_and(|e| e >= now) && !invalidated(s.created_at, invalidated_at))
}

/// `User::sessionActive($sessionId, $invalidatedAt)`.
pub fn session_active(user: &User, session_id: &str, invalidated_at: Option<&str>) -> bool {
    let now: Timestamp = Timestamp::now();
    user.sessions
        .matching(|s| s.id() == session_id)
        .next()
        .is_some_and(|s| !invalidated(s.created_at, invalidated_at) && s.expire.is_some_and(|e| e >= now))
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};
    use utopia_database::Document;
    use utopia_database::datetime::Timestamp;

    use super::{ApiKey, KeyType, Owners, PURPOSE, PURPOSE_CLAIM, jwt, session_active, session_verify};
    use crate::database::Project;
    use crate::database::documents::{Session, Sessions, User};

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

    #[test]
    fn names_the_function_or_site_an_ephemeral_key_was_minted_for() {
        let function = decode(&ephemeral(json!({"projectId": "p1", "functionId": "fn1"}))).expect("function key");
        assert_eq!((function.function_id.as_str(), function.site_id.as_str()), ("fn1", ""));

        let site = decode(&ephemeral(json!({"projectId": "p1", "siteId": "site1"}))).expect("site key");
        assert_eq!((site.function_id.as_str(), site.site_id.as_str()), ("", "site1"));

        // Keys minted for neither, or before the claim, name none and have the same scopes.
        let neither = decode(&ephemeral(json!({"projectId": "p1"}))).expect("plain key");
        assert_eq!((neither.function_id.as_str(), neither.site_id.as_str()), ("", ""));
        assert_eq!(function.scopes, neither.scopes);
        assert_eq!(site.scopes, neither.scopes);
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
        let sessions = Sessions::from(vec![session("s1", "2026-01-01T00:00:00.000+00:00")]);
        assert_eq!(session_verify(&sessions, "secret", None).map(|s| s.id), Some("s1".to_owned()));
        assert!(session_verify(&sessions, "other", None).is_none());
        assert!(session_verify(&sessions, "secret", Some("2026-01-01T00:00:00.000+00:00")).is_none());
        assert!(session_verify(&sessions, "secret", Some("2026-06-01T00:00:00.000+00:00")).is_none());
        assert!(session_verify(&sessions, "secret", Some("2025-12-31T23:59:59.999+00:00")).is_some());

        let user = User { sessions, ..User::default() };
        assert!(session_active(&user, "s1", None));
        assert!(!session_active(&user, "s2", None));
        assert!(!session_active(&user, "s1", Some("2026-06-01T00:00:00.000+00:00")));
        assert!(session_active(&user, "s1", Some("2025-12-31T23:59:59.999+00:00")));
    }

    /// A stored session document; `secret` is the plain secret it was issued for.
    fn stored(id: &str, provider: bool, secret: &str, created: &str, expire: &str) -> Document {
        let mut document = Document::default();
        document.put("$id", utopia_database::Value::from(id));
        document.put("$createdAt", utopia_database::Value::from(created));
        if provider {
            document.put("provider", utopia_database::Value::from("email"));
        }
        let hash = php_std::string::hash(b"sha256", secret.as_bytes()).expect("sha256");
        document.put("secret", utopia_database::Value::from(hash.as_str()));
        document.put("expire", utopia_database::Value::from(expire));
        document
    }

    /// `session_verify` as it was: the secret hashed again for every typed
    /// session, the conditions in PHP's order.
    fn verify_per_session<'a>(
        sessions: &'a [Session],
        secret: &str,
        invalidated_at: Option<&str>,
    ) -> Option<&'a Session> {
        if secret.is_empty() {
            return None;
        }
        let now = Timestamp::now();
        sessions.iter().find(|s| {
            !super::invalidated(s.created_at, invalidated_at)
                && s.provider.is_some()
                && s.secret.as_deref().is_some_and(|stored| super::token_verify(secret, stored))
                && s.expire.map(|e| e >= now).unwrap_or(false)
        })
    }

    #[test]
    fn hashing_the_secret_once_verifies_the_same_session() {
        let valid = "2099-01-01T00:00:00.000+00:00";
        let documents = [
            stored("no-provider", false, "secret", "2026-06-01T00:00:00.000+00:00", valid),
            stored("expired", true, "secret", "2026-06-01T00:00:00.000+00:00", "2020-01-01T00:00:00.000+00:00"),
            stored("old", true, "secret", "2026-01-01T00:00:00.000+00:00", valid),
            stored("other", true, "other", "2026-01-01T00:00:00.000+00:00", valid),
            stored("new", true, "secret", "2026-06-01T00:00:00.000+00:00", valid),
            stored("new-again", true, "secret", "2026-06-01T00:00:00.000+00:00", valid),
        ];
        let mut user = Document::default();
        user.put("$id", utopia_database::Value::from("u1"));
        user.put("sessions", utopia_database::value::list(documents.iter().cloned().map(utopia_database::Value::from)));
        let user = User::from(&user);
        let typed: Vec<Session> = documents.iter().map(Session::from).collect();
        let typed_sessions = Sessions::from(typed.clone());

        let expected = [
            ("secret", None, Some("old")),
            ("secret", Some("2026-03-01T00:00:00.000+00:00"), Some("new")),
            ("secret", Some("2027-01-01T00:00:00.000+00:00"), None),
            ("other", None, Some("other")),
            ("other", Some("2026-03-01T00:00:00.000+00:00"), None),
            ("unknown", None, None),
            ("", None, None),
        ];
        for (secret, invalidated_at, id) in expected {
            let before = verify_per_session(&typed, secret, invalidated_at).map(|s| s.id.as_str());
            assert_eq!(before, id, "{secret} {invalidated_at:?}");
            // The user as loaded: its sessions not typed yet.
            assert_eq!(session_verify(&user.sessions, secret, invalidated_at).map(|s| s.id).as_deref(), id);
            // Sessions already typed.
            assert_eq!(session_verify(&typed_sessions, secret, invalidated_at).map(|s| s.id).as_deref(), id);
        }

        // The session found is the stored one, typed whole.
        let found = session_verify(&user.sessions, "secret", None).expect("old");
        assert_eq!(found.document, documents[2]);
        assert_eq!(found.provider.as_deref(), Some("email"));

        for (id, invalidated_at, active) in [
            ("old", None, true),
            ("old", Some("2026-03-01T00:00:00.000+00:00"), false),
            ("expired", None, false),
            ("no-provider", None, true),
            ("missing", None, false),
        ] {
            assert_eq!(session_active(&user, id, invalidated_at), active, "{id}");
        }
        // Reading the sessions types them all, in order.
        let ids: Vec<&str> = user.sessions.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["no-provider", "expired", "old", "other", "new", "new-again"]);
        assert_eq!(session_verify(&user.sessions, "secret", None).map(|s| s.id).as_deref(), Some("old"));
    }
}
