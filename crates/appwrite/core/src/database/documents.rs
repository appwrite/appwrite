//! Typed views of the auth-related documents.
//!
//! Each type is read from a [`Document`] as the database returns it:
//! filters already applied (encrypted attributes decrypted, JSON decoded,
//! dates in the API format, sub-queries resolved).

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use lru::LruCache;
use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_database::value::{Array, as_document, list, to_text};
use utopia_database::{Database, Document, Value};

use crate::{Error, Result};

/// Typed reading of a document's attributes.
pub trait Attributes {
    /// A string attribute (`None` when unset or not a string).
    fn string(&self, key: &str) -> Option<String>;
    /// A string attribute, empty when unset.
    fn string_or_empty(&self, key: &str) -> String {
        self.string(key).unwrap_or_default()
    }
    /// A boolean attribute.
    fn boolean(&self, key: &str) -> Option<bool>;
    /// A date attribute.
    fn datetime(&self, key: &str) -> Option<Timestamp>;
    /// A list of strings (array attributes, `$permissions`).
    fn strings(&self, key: &str) -> Vec<String>;
    /// A decoded JSON attribute as JSON.
    fn json(&self, key: &str) -> Option<Json>;
    /// The nested documents of an attribute (sub-queries).
    fn nested(&self, key: &str) -> Vec<&Document>;
    /// `$sequence` as text, empty when there is none. A sequence is an opaque key: an integer
    /// on the SQL adapters, a UUID on MongoDB.
    fn sequence_text(&self) -> String;
}

impl Attributes for Document {
    fn string(&self, key: &str) -> Option<String> {
        match self.get(key) {
            Some(Value::Str(s)) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
            _ => None,
        }
    }

    fn boolean(&self, key: &str) -> Option<bool> {
        match self.get(key) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    fn datetime(&self, key: &str) -> Option<Timestamp> {
        Timestamp::of(self.get(key))
    }

    fn strings(&self, key: &str) -> Vec<String> {
        match self.get(key) {
            Some(Value::Array(items)) => items.values().filter(|v| matches!(v, Value::Str(_))).map(to_text).collect(),
            _ => Vec::new(),
        }
    }

    fn json(&self, key: &str) -> Option<Json> {
        match self.get(key) {
            None | Some(Value::Null) => None,
            Some(v) => v.try_to_json(),
        }
    }

    fn nested(&self, key: &str) -> Vec<&Document> {
        match self.get(key) {
            Some(Value::Array(items)) => items.values().filter_map(as_document).collect(),
            _ => Vec::new(),
        }
    }

    fn sequence_text(&self) -> String {
        sequence_text(self)
    }
}

/// Keep the database values for edits. The string view is only for reading.
pub(crate) fn entries(document: &Document, key: &str) -> Vec<Value> {
    match document.get(key) {
        Some(Value::Array(items)) => items.values().cloned().collect(),
        _ => Vec::new(),
    }
}

/// PHP arrays keep their numeric entries when a named field is added.
pub(crate) fn json_fields(document: &Document, key: &str) -> Option<serde_json::Map<String, Json>> {
    match document.json(key)? {
        Json::Object(fields) => Some(fields),
        Json::Array(items) => Some(items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()),
        _ => None,
    }
}

/// A user (project `users` or platform `users`), with its sub-queries.
#[derive(Debug, Clone, Default)]
pub struct User {
    pub id: String,
    pub sequence: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub permissions: Vec<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub status: Option<bool>,
    pub labels: Vec<String>,
    pub password_history: Vec<Value>,
    pub password: Option<String>,
    pub hash: Option<String>,
    pub hash_options: Option<Json>,
    pub password_update: Option<Timestamp>,
    pub prefs: Option<Json>,
    pub registration: Option<Timestamp>,
    pub email_verification: Option<bool>,
    pub phone_verification: Option<bool>,
    pub reset: Option<bool>,
    pub mfa: Option<bool>,
    pub mfa_recovery_codes: Vec<String>,
    pub accessed_at: Option<Timestamp>,
    pub email_canonical: Option<String>,
    pub email_is_free: Option<bool>,
    pub email_is_disposable: Option<bool>,
    pub email_is_corporate: Option<bool>,
    pub email_is_canonical: Option<bool>,
    pub password_pwned: Option<bool>,
    pub impersonator: Option<bool>,
    /// The photo the user uploaded, or the placeholder a deletion stored.
    pub photo_id: Option<String>,
    pub targets: Nested<Target>,
    pub sessions: Sessions,
    pub memberships: Vec<Membership>,
    pub authenticators: Vec<Authenticator>,
    /// `type`: set on the key actors PHP builds, absent on stored users.
    pub kind: Option<String>,
}

impl From<&Document> for User {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            sequence: d.sequence_text(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            permissions: d.permissions().unwrap_or_default(),
            name: d.string("name"),
            email: d.string("email"),
            phone: d.string("phone"),
            status: d.boolean("status"),
            labels: d.strings("labels"),
            password_history: entries(d, "passwordHistory"),
            password: d.string("password"),
            hash: d.string("hash"),
            hash_options: d.json("hashOptions"),
            password_update: d.datetime("passwordUpdate"),
            prefs: d.json("prefs"),
            registration: d.datetime("registration"),
            email_verification: d.boolean("emailVerification"),
            phone_verification: d.boolean("phoneVerification"),
            reset: d.boolean("reset"),
            mfa: d.boolean("mfa"),
            mfa_recovery_codes: d.strings("mfaRecoveryCodes"),
            accessed_at: d.datetime("accessedAt"),
            email_canonical: d.string("emailCanonical"),
            email_is_free: d.boolean("emailIsFree"),
            email_is_disposable: d.boolean("emailIsDisposable"),
            email_is_corporate: d.boolean("emailIsCorporate"),
            email_is_canonical: d.boolean("emailIsCanonical"),
            password_pwned: d.boolean("passwordPwned"),
            impersonator: d.boolean("impersonator"),
            photo_id: d.string("photoId"),
            targets: Nested::of(d, "targets"),
            sessions: Nested::of(d, "sessions"),
            memberships: d.nested("memberships").into_iter().map(Membership::from).collect(),
            authenticators: d.nested("authenticators").into_iter().map(Authenticator::from).collect(),
            kind: d.string("type"),
        }
    }
}

impl User {
    /// Fields consumed by the user deletion event.
    pub fn delete_payload(&self) -> Json {
        serde_json::json!({
            "$id": self.id,
            "$sequence": self.sequence.to_string(),
            "$collection": "users",
            "$permissions": self.permissions,
            "email": self.email,
            "phone": self.phone,
            "name": self.name,
        })
    }

    /// Load the targets for one authorized page together, without per-user limits.
    pub fn page_targets(users: &[Self]) -> Vec<utopia_database::Query> {
        let sequences: Vec<_> = users.iter().map(|user| user.sequence.to_string()).collect();
        vec![
            utopia_database::Query::equal("userInternalId", sequences.as_slice()),
            utopia_database::Query::limit(i64::MAX),
        ]
    }

    /// Match each target to its user by internal sequence.
    pub fn attach_targets(users: &mut [Self], targets: Vec<Target>) {
        let mut positions = HashMap::with_capacity(users.len());
        for user in users {
            positions.entry(user.sequence.to_string()).or_insert(user);
        }
        for target in targets {
            if let Some(user) = positions.get_mut(&target.user_internal_id) {
                user.targets.push(target);
            }
        }
    }

    /// Resolve a target only among the targets loaded for this user.
    pub fn target(&self, id: &str) -> Option<&Target> {
        self.targets.iter().find(|target| target.id == id)
    }

    /// Keep a target list scoped to its user even with caller-supplied filters.
    pub fn target_filter(&self) -> utopia_database::Query {
        utopia_database::Query::equal("userId", [self.id.as_str()])
    }

    /// The strings used by the password reuse check.
    pub fn history_strings(&self) -> Vec<String> {
        self.password_history.iter().filter(|v| matches!(v, Value::Str(_))).map(to_text).collect()
    }

    /// Apply the history limit to the stored entries, including any non-strings.
    pub fn update_history(&self, updates: &mut Document, hash: &str, limit: i64) {
        if limit > 0 {
            let start = self.password_history.len().saturating_sub(limit as usize - 1);
            let kept = self.password_history[start..].iter().cloned();
            updates.put("passwordHistory", list(kept.chain([Value::from(hash)])));
        }
    }

    /// The user in queue messages (PHP's `UserContext::toArray()`): its
    /// main fields, the empty ones left out (`[]` when all are).
    pub fn message_payload(&self) -> Json {
        let sequence = if self.sequence.is_empty() { String::new() } else { self.sequence.to_string() };
        let fields = [
            ("$id", self.id.as_str()),
            ("$sequence", sequence.as_str()),
            ("name", self.name.as_deref().unwrap_or("")),
            ("email", self.email.as_deref().unwrap_or("")),
            ("type", self.kind.as_deref().unwrap_or("")),
        ];
        let map: serde_json::Map<String, Json> = fields
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (k.to_owned(), Json::String(v.to_owned())))
            .collect();
        if map.is_empty() { Json::Array(Vec::new()) } else { Json::Object(map) }
    }

    /// `email || phone` verified.
    pub fn verified(&self) -> bool {
        self.email_verification == Some(true) || self.phone_verification == Some(true)
    }

    /// `User::getMinimumFactors()`: 2 when MFA is on and the user has a
    /// second factor (a verified address or a verified first TOTP
    /// authenticator), else 1.
    pub fn minimum_factors(&self) -> usize {
        if self.mfa == Some(true) && (self.verified() || self.has_verified_totp()) { 2 } else { 1 }
    }

    /// The first TOTP authenticator is the newest one.
    fn has_verified_totp(&self) -> bool {
        self.authenticators.iter().find(|a| a.kind.as_deref() == Some("totp")).is_some_and(|a| a.verified == Some(true))
    }

    /// The member's `mfa`, as the membership shows it: on, and with a second
    /// factor to enforce (a verified TOTP authenticator, a verified email or a
    /// verified phone).
    pub fn membership_mfa(&self) -> bool {
        let filled = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty() && v != "0");
        self.mfa == Some(true)
            && (self.has_verified_totp()
                || (filled(&self.email) && self.email_verification == Some(true))
                || (filled(&self.phone) && self.phone_verification == Some(true)))
    }

    /// `User::getRoles()` for a session user.
    pub fn roles(&self) -> Vec<String> {
        let mut roles = Vec::with_capacity(4 + self.memberships.len() * 3 + self.labels.len());
        roles.push(format!("user:{}", self.id));
        roles.push("users".to_owned());
        let dimension = if self.verified() { "verified" } else { "unverified" };
        roles.push(format!("user:{}/{dimension}", self.id));
        roles.push(format!("users/{dimension}"));
        for m in &self.memberships {
            if m.confirm != Some(true) {
                continue;
            }
            roles.push(format!("team:{}", m.team_id));
            roles.push(format!("member:{}", m.id));
            for r in &m.roles {
                roles.push(format!("team:{}/{r}", m.team_id));
            }
        }
        for l in &self.labels {
            roles.push(format!("label:{l}"));
        }
        roles
    }
}

/// A user's sub-query documents (`sessions`, `targets`), typed the first
/// time they are read as `T`s. Authenticating a request reads one session
/// ([`Sessions::matching`]) and most requests read no target, so typing all of
/// them would cost every request O(documents) the user holds.
#[derive(Debug, Clone)]
pub struct Nested<T> {
    /// The attribute's list as stored (shared with the document read, not
    /// copied), its documents read while `typed` is unset.
    stored: Array,
    typed: OnceLock<Vec<T>>,
}

/// A user's sessions (`subQuerySessions`).
pub type Sessions = Nested<Session>;

impl<T> Default for Nested<T> {
    fn default() -> Self {
        Self { stored: Array::new(), typed: OnceLock::new() }
    }
}

impl<T> Nested<T> {
    /// How many there are, without typing or walking them: a sub-query's
    /// list holds only documents.
    pub fn count(&self) -> usize {
        self.typed.get().map_or(self.stored.len(), Vec::len)
    }

    /// The stored documents, in order.
    fn documents(&self) -> impl Iterator<Item = &Document> {
        self.stored.values().filter_map(as_document)
    }
}

impl<T: for<'a> From<&'a Document>> Nested<T> {
    /// The documents of a sub-query, not typed yet.
    pub fn stored(documents: Vec<Document>) -> Self {
        Self { stored: documents.into_iter().map(Value::from).collect(), typed: OnceLock::new() }
    }

    /// The documents of `document`'s sub-query `key`, not typed yet. The
    /// list is shared with `document`, so this costs the same for any number
    /// of documents.
    pub fn of(document: &Document, key: &str) -> Self {
        let stored = match document.get(key) {
            Some(Value::Array(items)) => items.clone(),
            _ => Array::new(),
        };
        Self { stored, typed: OnceLock::new() }
    }

    fn typed(&self) -> &Vec<T> {
        self.typed.get_or_init(|| self.documents().map(T::from).collect())
    }
}

impl<T> From<Vec<T>> for Nested<T> {
    fn from(typed: Vec<T>) -> Self {
        Self { stored: Array::new(), typed: OnceLock::from(typed) }
    }
}

impl<T: for<'a> From<&'a Document>> std::ops::Deref for Nested<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        self.typed()
    }
}

impl<T: for<'a> From<&'a Document>> std::ops::DerefMut for Nested<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        self.typed();
        self.typed.get_mut().expect("typed above")
    }
}

impl<'n, T: for<'a> From<&'a Document>> IntoIterator for &'n Nested<T> {
    type Item = &'n T;
    type IntoIter = std::slice::Iter<'n, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A session [`Sessions::matching`] looks at: its stored document, or its
/// typed view once the sessions were typed.
pub enum StoredSession<'a> {
    Document(&'a Document),
    Typed(&'a Session),
}

impl StoredSession<'_> {
    /// `$id`.
    pub fn id(&self) -> &str {
        match self {
            Self::Document(d) => d.id(),
            Self::Typed(s) => &s.id,
        }
    }

    /// Whether `provider` is set.
    pub fn has_provider(&self) -> bool {
        match self {
            Self::Document(d) => matches!(d.get("provider"), Some(Value::Str(_))),
            Self::Typed(s) => s.provider.is_some(),
        }
    }

    /// The stored `secret` hash.
    pub fn secret(&self) -> Option<&[u8]> {
        match self {
            Self::Document(d) => match d.get("secret") {
                Some(Value::Str(s)) => Some(s.as_bytes()),
                _ => None,
            },
            Self::Typed(s) => s.secret.as_deref().map(str::as_bytes),
        }
    }

    /// The session typed.
    fn typed(&self) -> Session {
        match self {
            Self::Document(d) => Session::from(*d),
            Self::Typed(s) => (*s).clone(),
        }
    }
}

impl Sessions {
    /// The sessions `keep` accepts, in order, each typed as it is reached;
    /// the others stay as stored.
    pub fn matching<'a>(
        &'a self,
        mut keep: impl FnMut(&StoredSession<'_>) -> bool + 'a,
    ) -> impl Iterator<Item = Session> + 'a {
        let typed = self.typed.get();
        let stored = typed.is_none().then(|| self.documents()).into_iter().flatten();
        typed
            .into_iter()
            .flatten()
            .map(StoredSession::Typed)
            .chain(stored.map(StoredSession::Document))
            .filter(move |s| keep(s))
            .map(|s| s.typed())
    }
}

/// A session.
#[derive(Debug, Clone, Default)]
pub struct Session {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub user_id: String,
    pub expire: Option<Timestamp>,
    pub provider: Option<String>,
    pub provider_uid: Option<String>,
    pub provider_access_token: Option<String>,
    pub provider_access_token_expiry: Option<Timestamp>,
    pub provider_refresh_token: Option<String>,
    pub secret: Option<String>,
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    pub os_code: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub client_type: Option<String>,
    pub client_code: Option<String>,
    pub client_name: Option<String>,
    pub client_version: Option<String>,
    pub client_engine: Option<String>,
    pub client_engine_version: Option<String>,
    pub device_name: Option<String>,
    pub device_brand: Option<String>,
    pub device_model: Option<String>,
    pub country_code: Option<String>,
    pub factors: Vec<String>,
    pub mfa_updated_at: Option<Timestamp>,
    /// The document as stored, for the attributes an edition's model renders
    /// ([`crate::platform::Hooks::session_attributes`]).
    pub document: Document,
}

impl From<&Document> for Session {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            user_id: d.string_or_empty("userId"),
            expire: d.datetime("expire"),
            provider: d.string("provider"),
            provider_uid: d.string("providerUid"),
            provider_access_token: d.string("providerAccessToken"),
            provider_access_token_expiry: d.datetime("providerAccessTokenExpiry"),
            provider_refresh_token: d.string("providerRefreshToken"),
            secret: d.string("secret"),
            user_agent: d.string("userAgent"),
            ip: d.string("ip"),
            os_code: d.string("osCode"),
            os_name: d.string("osName"),
            os_version: d.string("osVersion"),
            client_type: d.string("clientType"),
            client_code: d.string("clientCode"),
            client_name: d.string("clientName"),
            client_version: d.string("clientVersion"),
            client_engine: d.string("clientEngine"),
            client_engine_version: d.string("clientEngineVersion"),
            device_name: d.string("deviceName"),
            device_brand: d.string("deviceBrand"),
            device_model: d.string("deviceModel"),
            country_code: d.string("countryCode"),
            factors: d.strings("factors"),
            mfa_updated_at: d.datetime("mfaUpdatedAt"),
            document: d.clone(),
        }
    }
}

/// `MFA_RECENT_DURATION`: an MFA challenge stays recent this long.
pub const MFA_RECENT: i64 = 1800;

impl Session {
    /// Append newly verified factors without rebuilding the stored list from the response model.
    pub fn with_factors(&self, additions: &[&str]) -> Value {
        let mut factors = Vec::new();
        for value in entries(&self.document, "factors").into_iter().chain(additions.iter().map(|&factor| factor.into()))
        {
            if !factors.contains(&value) {
                factors.push(value);
            }
        }
        list(factors)
    }

    /// `User::sessionChallengeRecent()`: an MFA challenge completed on this
    /// session within `MFA_RECENT_DURATION`.
    pub fn challenge_recent(&self) -> bool {
        self.mfa_updated_at.is_some_and(|at| at.add_seconds(MFA_RECENT) >= Timestamp::now())
    }
}

/// An account switching device, with the sessions it holds
/// (`subQueryDeviceSessions`).
#[derive(Debug, Clone, Default)]
pub struct Device {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub expire: Option<Timestamp>,
    pub active_session_id: Option<String>,
    pub secret: Option<String>,
    pub sessions: Vec<Session>,
    /// The device cookie's value to issue (`AuthDevice::ATTRIBUTE_COOKIE`): what the request
    /// carried, or the one a new session minted. Never stored.
    pub cookie: String,
    /// The document as stored.
    pub document: Document,
}

impl Device {
    pub fn matches_id(&self, id: Option<&str>) -> bool {
        id == Some("current") || id == Some(self.id.as_str())
    }
}

impl From<&Document> for Device {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            expire: d.datetime("expire"),
            active_session_id: d.string("activeSessionId"),
            secret: d.string("secret"),
            sessions: d.nested("sessions").into_iter().map(Session::from).collect(),
            cookie: String::new(),
            document: d.clone(),
        }
    }
}

/// A token.
#[derive(Debug, Clone, Default)]
pub struct Token {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub user_id: String,
    pub secret: Option<String>,
    pub expire: Option<Timestamp>,
    /// `phrase`: set on the token a response returns, never stored.
    pub phrase: Option<String>,
}

impl From<&Document> for Token {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            user_id: d.string_or_empty("userId"),
            secret: d.string("secret"),
            expire: d.datetime("expire"),
            phrase: d.string("phrase"),
        }
    }
}

/// A messaging target.
#[derive(Debug, Clone, Default)]
pub struct Target {
    pub id: String,
    pub sequence: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub user_id: String,
    pub user_internal_id: String,
    pub provider_type: String,
    pub provider_id: Option<String>,
    pub identifier: String,
    pub name: Option<String>,
    pub expired: Option<bool>,
}

impl Target {
    /// Fields consumed by the target deletion event.
    pub fn delete_payload(&self) -> serde_json::Value {
        serde_json::json!({
            "$id": self.id,
            "$sequence": self.sequence.to_string(),
            "$collection": "targets",
            "providerType": self.provider_type,
            "userId": self.user_id,
            "identifier": self.identifier,
        })
    }
}

impl From<&Document> for Target {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            sequence: d.sequence_text(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            user_id: d.string_or_empty("userId"),
            user_internal_id: d.string_or_empty("userInternalId"),
            provider_type: d.string_or_empty("providerType"),
            provider_id: d.string("providerId"),
            identifier: d.string_or_empty("identifier"),
            name: d.string("name"),
            expired: d.boolean("expired"),
        }
    }
}

/// An OAuth identity.
#[derive(Debug, Clone, Default)]
pub struct Identity {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub user_id: Option<String>,
    pub provider: Option<String>,
    pub provider_uid: Option<String>,
    pub provider_email: Option<String>,
    pub provider_access_token: Option<String>,
    pub provider_access_token_expiry: Option<Timestamp>,
    pub provider_refresh_token: Option<String>,
    pub provider_id_token: Option<String>,
}

impl Identity {
    pub fn for_user(user: &User) -> utopia_database::Query {
        utopia_database::Query::equal("userInternalId", [user.sequence.to_string()])
    }
}

impl From<&Document> for Identity {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            user_id: d.string("userId"),
            provider: d.string("provider"),
            provider_uid: d.string("providerUid"),
            provider_email: d.string("providerEmail"),
            provider_access_token: d.string("providerAccessToken"),
            provider_access_token_expiry: d.datetime("providerAccessTokenExpiry"),
            provider_refresh_token: d.string("providerRefreshToken"),
            provider_id_token: d.string("providerIdToken"),
        }
    }
}

/// A team membership.
#[derive(Debug, Clone, Default)]
pub struct Membership {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub user_id: String,
    pub user_internal_id: String,
    pub team_id: String,
    pub team_internal_id: String,
    pub roles: Vec<String>,
    pub invited: Option<Timestamp>,
    pub joined: Option<Timestamp>,
    pub confirm: Option<bool>,
    pub secret: Option<String>,
}

impl Membership {
    pub fn is_confirmed_owner(&self) -> bool {
        self.confirm == Some(true) && self.roles.iter().any(|role| role == "owner")
    }

    /// The caller holds the team lock while checking the remaining owners.
    pub fn confirmed_owners(team: &Team) -> Vec<utopia_database::Query> {
        vec![
            Self::for_team(team),
            utopia_database::Query::equal("confirm", [true]),
            utopia_database::Query::contains_any("roles", ["owner"]),
        ]
    }

    pub fn for_user(user: &User) -> utopia_database::Query {
        utopia_database::Query::equal("userInternalId", [user.sequence.to_string()])
    }

    /// Memberships link to teams by internal sequence.
    pub fn belongs_to(&self, team: &Team) -> bool {
        self.team_internal_id == team.sequence
    }

    pub fn for_team(team: &Team) -> utopia_database::Query {
        utopia_database::Query::equal("teamInternalId", [team.sequence.to_string()])
    }

    /// The member can see their own profile regardless of project privacy settings.
    pub fn is_member(&self, user: &User) -> bool {
        self.user_internal_id == user.sequence
    }

    /// `!empty($membership->getAttribute('userId'))`: a membership left without
    /// its user is neither listed nor found.
    pub fn names_user(&self) -> bool {
        !self.user_id.is_empty() && self.user_id != "0"
    }
}

impl From<&Document> for Membership {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            user_id: d.string_or_empty("userId"),
            user_internal_id: d.string_or_empty("userInternalId"),
            team_id: d.string_or_empty("teamId"),
            team_internal_id: d.string_or_empty("teamInternalId"),
            roles: d.strings("roles"),
            invited: d.datetime("invited"),
            joined: d.datetime("joined"),
            confirm: d.boolean("confirm"),
            secret: d.string("secret"),
        }
    }
}

/// A team.
#[derive(Debug, Clone, Default)]
pub struct Team {
    pub id: String,
    pub sequence: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub name: Option<String>,
    pub total: i64,
    pub prefs: Option<Json>,
    /// The primary member (`userId`, `userInternalId`), set by editions that
    /// keep one.
    pub user_internal_id: Option<String>,
    /// The document as stored, for the attributes an edition's model renders
    /// ([`crate::platform::Hooks::team_attributes`]).
    pub document: Document,
}

impl From<&Document> for Team {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            sequence: d.sequence_text(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            name: d.string("name"),
            total: d.get("total").map(utopia_database::value::to_long).unwrap_or(0),
            prefs: d.json("prefs"),
            user_internal_id: d.string("userInternalId"),
            document: d.clone(),
        }
    }
}

/// An MFA challenge.
#[derive(Debug, Clone, Default)]
pub struct Challenge {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub user_id: String,
    pub kind: Option<String>,
    pub code: Option<String>,
    pub expire: Option<Timestamp>,
}

impl Challenge {
    /// A custom challenge belongs to its recipient through the expiration instant.
    pub fn is_current_for(&self, user: &User, now: Timestamp) -> bool {
        self.user_id == user.id && self.kind.as_deref() == Some("custom") && self.expire.is_some_and(|end| end >= now)
    }
}

impl From<&Document> for Challenge {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            user_id: d.string_or_empty("userId"),
            kind: d.string("type"),
            code: d.string("code"),
            expire: d.datetime("expire"),
        }
    }
}

/// An authenticator (TOTP or passkey).
#[derive(Debug, Clone, Default)]
pub struct Authenticator {
    pub id: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub user_internal_id: String,
    pub kind: Option<String>,
    pub verified: Option<bool>,
    pub name: Option<String>,
    pub accessed_at: Option<Timestamp>,
}

impl Authenticator {
    const PASSKEY: &'static str = "passkey";

    /// The cursor must be a passkey of this user. Verification filters the page.
    pub fn is_passkey_of(&self, user: &User) -> bool {
        self.kind.as_deref() == Some(Self::PASSKEY) && self.user_internal_id == user.sequence
    }

    pub fn verified_passkeys(user: &User) -> [utopia_database::Query; 3] {
        use utopia_database::Query;
        [
            Query::equal("userInternalId", [user.sequence.to_string()]),
            Query::equal("type", [Self::PASSKEY]),
            Query::equal("verified", [true]),
        ]
    }
}

impl From<&Document> for Authenticator {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: d.datetime("$createdAt"),
            updated_at: d.datetime("$updatedAt"),
            user_internal_id: d.string_or_empty("userInternalId"),
            kind: d.string("type"),
            verified: d.boolean("verified"),
            name: d.string("name"),
            accessed_at: d.datetime("accessedAt"),
        }
    }
}

/// A messaging provider (only identity and type).
#[derive(Debug, Clone, Default)]
pub struct Provider {
    pub id: String,
    pub sequence: String,
    pub kind: String,
}

impl From<&Document> for Provider {
    fn from(d: &Document) -> Self {
        Self { id: d.id().to_owned(), sequence: d.sequence_text(), kind: d.string_or_empty("type") }
    }
}

/// `getDocument($collection, $id)`: the document, `None` when it is empty
/// (missing or not readable).
pub async fn get<T: for<'a> From<&'a Document>>(db: &Database, collection: &str, id: &str) -> Result<Option<T>> {
    let document = db.get_document(collection, id, Vec::new(), false).await.map_err(Error::from)?;
    Ok(if document.is_empty() { None } else { Some(T::from(&document)) })
}

/// Loads a user with its sessions, memberships, targets and authenticators.
///
/// The typed user is kept in process for the cached copy it was read from ([`typed_user`]), so a
/// request reading the same copy again skips `User::from`.
pub async fn load_user(db: &Database, id: &str) -> Result<Option<User>> {
    let document = db.get_document("users", id, Vec::new(), false).await.map_err(Error::from)?;
    Ok(if document.is_empty() { None } else { Some(typed_user(&document)) })
}

/// Typed users kept at most: the database keeps the documents it built for at most 512 cached
/// copies, and a typed user is only found again while its copy is one of them.
const TYPED_USERS: usize = 512;

/// Users with more sessions than this are typed on every read and never kept: their sessions'
/// list stays shared with the cached copy only while the cache keeps that copy, so a kept typed
/// user holds at most this many sessions alive after the copy is gone (until the next one is kept).
const TYPED_USER_SESSIONS: usize = 32;

/// A typed user and the cached copy it was read from, which the entry does not keep alive.
type TypedUser = (php_std::types::WeakArray<utopia_database::value::Ext>, Arc<User>);

/// Typed users by tenant and ID, least recently read first out.
static TYPED: LazyLock<Mutex<LruCache<String, TypedUser>>> =
    LazyLock::new(|| Mutex::new(LruCache::new(NonZeroUsize::new(TYPED_USERS).unwrap_or(NonZeroUsize::MIN))));

/// `User::from(document)`, kept for `document`'s cached copy: a document the cache keeps is
/// shared by every read of it (the decoded payload, then the database's built document), so the
/// same elements mean the same stored user, and a purge or a new write means new elements. A
/// document no other value shares (read from the database, or in a transaction) is typed and not
/// kept, nor is a user with more than [`TYPED_USER_SESSIONS`] sessions.
pub fn typed_user(document: &Document) -> User {
    let attributes = document.as_array();
    if !attributes.is_shared() {
        return User::from(document);
    }
    let key = format!("{}\0{}", document.tenant().map(|t| format!("{t:?}")).unwrap_or_default(), document.id());
    let kept = {
        let mut typed = TYPED.lock().unwrap_or_else(|e| e.into_inner());
        typed.get(&key).filter(|(source, _)| source.is(attributes)).map(|(_, user)| Arc::clone(user))
    };
    // Cloned outside the lock, so requests reading other users never wait on this copy.
    if let Some(user) = kept {
        return User::clone(&user);
    }
    let user = User::from(document);
    if user.sessions.count() <= TYPED_USER_SESSIONS {
        let mut typed = TYPED.lock().unwrap_or_else(|e| e.into_inner());
        // A user whose copy the cache no longer keeps is never found again: it goes, so what is
        // kept stays within what the cache keeps.
        let gone: Vec<String> =
            typed.iter().filter(|(_, (source, _))| !source.is_alive()).map(|(key, _)| key.clone()).collect();
        for key in gone {
            typed.pop(&key);
        }
        typed.put(key, (attributes.downgrade(), Arc::new(user.clone())));
    }
    user
}

/// Whether a typed user is kept for `document`'s cached copy.
#[cfg(test)]
pub(crate) fn typed_user_kept(document: &Document) -> bool {
    let key = format!("{}\0{}", document.tenant().map(|t| format!("{t:?}")).unwrap_or_default(), document.id());
    let mut typed = TYPED.lock().unwrap_or_else(|e| e.into_inner());
    typed.get(&key).is_some_and(|(source, _)| source.is(document.as_array()))
}

/// Read a collection as typed documents under the caller's permissions.
pub async fn find<T: for<'a> From<&'a Document>>(
    db: &Database,
    collection: &str,
    queries: Vec<utopia_database::Query>,
) -> Result<Vec<T>> {
    Ok(all(&db.find(collection, queries, utopia_database::PermissionType::Read).await?))
}

/// The values of a list as documents' typed views.
pub fn all<T: for<'a> From<&'a Document>>(documents: &[Document]) -> Vec<T> {
    documents.iter().map(T::from).collect()
}

/// A string attribute value (`null` for `None`).
pub fn text(value: Option<&str>) -> Value {
    value.map(Value::from).unwrap_or(Value::Null)
}

/// A list of strings as an attribute value.
pub fn strings(values: &[String]) -> Value {
    utopia_database::value::list(values.iter().map(|v| Value::from(v.as_str())))
}

/// `$value` for a sequence-valued attribute (`userInternalId`, ...): PHP
/// stores internal ids as strings.
pub fn internal_id(sequence: &str) -> Value {
    Value::from(sequence)
}

/// A document value as a query value (`null` when absent), for the
/// queries built from a document's attributes.
pub fn query_value(value: Option<&Value>) -> utopia_query::Value {
    value.map(utopia_database::value::to_query).unwrap_or(utopia_query::Value::Null)
}

/// The `$sequence` of a document as text.
pub fn sequence_text(document: &Document) -> String {
    document.sequence().map(to_text).unwrap_or_default()
}

/// `$document->getAttribute($key) === $text`: a string equal to `text`.
pub fn is_text(document: &Document, key: &str, text: &str) -> bool {
    matches!(document.get(key), Some(Value::Str(value)) if value.as_bytes() == text.as_bytes())
}

/// `Query::equal('resourceInternalId', [$resource->getSequence()])`, as PHP casts it.
pub fn resource_internal_id(resource: &Document) -> utopia_database::Query {
    utopia_database::Query::equal("resourceInternalId", [sequence_text(resource)])
}

/// A query value as text (`(string)`).
pub fn query_text(value: &utopia_query::Value) -> String {
    to_text(&utopia_database::value::from_query(value))
}

impl User {
    /// `User::endSessions`: deletes the user's `sessions` and clears the cached user, which
    /// lists them, in one transaction.
    pub async fn end_sessions(db: &Database, id: &str, sessions: &[&str]) -> utopia_database::Result<()> {
        Box::pin(db.with_transaction(|| {
            let db = db.clone();
            async move {
                for session in sessions {
                    db.delete_document("sessions", session).await?;
                }
                if id.is_empty() {
                    return Ok(());
                }
                db.silent(db.purge_cached_document("users", id)).await
            }
        }))
        .await
    }

    /// `User::revokeCredentials($dbForProject, $user, $project, $proven)`: every
    /// way into the account but the address just proven revoked (password,
    /// sessions, tokens, MFA factors, passkeys, identities, the console's
    /// account keys, the other address and every target not on the proven
    /// channel) in one transaction, and mirrored on `user`. For the verified
    /// owner of an address claiming an account that was registered with it and
    /// never verified, so nobody else keeps access. `proven` is the channel of
    /// the proven address: `email` (`MESSAGE_TYPE_EMAIL`) or `sms`.
    ///
    /// Fails with the database's own error, by which an enclosing transaction tells a deadlock
    /// and runs again.
    pub async fn revoke_credentials(
        &mut self,
        db: &Database,
        console: bool,
        proven: &str,
    ) -> utopia_database::Result<()> {
        let user = self;
        if user.sequence.is_empty() || user.status == Some(false) {
            return Ok(());
        }
        let sms = proven == "sms";
        let hash = utopia_auth::hashes::Argon2::new();
        let mut attributes = Document::default();
        attributes.put("password", Value::Null);
        attributes.put("hash", utopia_auth::Hash::name(&hash).into());
        attributes.put(
            "hashOptions",
            utopia_database::value::from_plain(php_std::Value::Array(
                utopia_auth::Hash::options(&hash).as_array().clone(),
            )),
        );
        attributes.put("passwordHistory", Value::Array(Default::default()));
        attributes.put("passwordUpdate", Value::Null);
        attributes.put("passwordPwned", Value::Null);
        attributes.put("mfa", Value::Bool(false));
        attributes.put("mfaRecoveryCodes", Value::Array(Default::default()));
        // The address that was not proven belongs to whoever registered the account.
        if sms {
            attributes.put("email", Value::Null);
            attributes.put("emailVerification", Value::Bool(false));
            attributes.put("emailCanonical", Value::Null);
            attributes.put("emailIsCanonical", Value::Null);
            attributes.put("emailIsCorporate", Value::Null);
            attributes.put("emailIsDisposable", Value::Null);
            attributes.put("emailIsFree", Value::Null);
        } else {
            attributes.put("phone", Value::Null);
            attributes.put("phoneVerification", Value::Bool(false));
        }

        let sequence = user.sequence.to_string();
        let proven = proven.to_owned();
        Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let id = user.id.clone();
            let sequence = sequence.clone();
            let attributes = attributes.clone();
            let proven = proven.clone();
            async move {
                for collection in ["sessions", "tokens", "challenges", "authenticators", "identities"] {
                    db.delete_documents(
                        collection,
                        vec![utopia_database::Query::equal("userInternalId", [sequence.as_str()])],
                        utopia_database::database::BATCH_SIZE,
                        None,
                    )
                    .await?;
                }
                if console {
                    db.delete_documents(
                        "keys",
                        vec![
                            utopia_database::Query::equal("resourceType", ["users"]),
                            utopia_database::Query::equal("resourceInternalId", [sequence.as_str()]),
                        ],
                        utopia_database::database::BATCH_SIZE,
                        None,
                    )
                    .await?;
                }
                Box::pin(crate::database::targets::delete(
                    &db,
                    vec![
                        utopia_database::Query::equal("userInternalId", [sequence.as_str()]),
                        utopia_database::Query::not_equal("providerType", proven.as_str()),
                    ],
                ))
                .await?;
                db.update_document("users", &id, attributes).await?;
                Ok(())
            }
        }))
        .await?;

        user.password = None;
        user.hash = attributes.string("hash");
        user.hash_options = attributes.json("hashOptions");
        user.password_history.clear();
        user.password_update = None;
        user.password_pwned = None;
        if sms {
            user.email = None;
            user.email_verification = Some(false);
            user.email_canonical = None;
            user.email_is_canonical = None;
            user.email_is_corporate = None;
            user.email_is_disposable = None;
            user.email_is_free = None;
        } else {
            user.phone = None;
            user.phone_verification = Some(false);
        }
        user.mfa = Some(false);
        user.mfa_recovery_codes.clear();
        user.sessions.clear();
        user.authenticators.clear();
        user.targets.clear();
        Ok(())
    }

    /// The proofs bound to the address a user just moved off (`channel`:
    /// `email` or `phone`): its tokens and MFA challenges are deleted, and
    /// pending invites, sent to the old address, can no longer prove the new
    /// one (their secret is voided). Run under the user's row lock, when the
    /// locked address differs from the new one.
    pub async fn void_address_proofs(db: &Database, sequence: &str, channel: &str) -> utopia_database::Result<()> {
        if sequence.is_empty() {
            return Ok(());
        }
        let sequence = sequence.to_owned();
        // `TOKEN_TYPE_*`: recovery, recovery OTP, verification, verification
        // OTP, magic URL and email OTP; or phone.
        let tokens: &[i64] = if channel == "phone" { &[6] } else { &[3, 11, 2, 10, 5, 9] };
        db.delete_documents(
            "tokens",
            vec![
                utopia_database::Query::equal("userInternalId", [sequence.as_str()]),
                utopia_database::Query::equal("type", tokens),
            ],
            utopia_database::database::BATCH_SIZE,
            None,
        )
        .await?;
        db.delete_documents(
            "challenges",
            vec![
                utopia_database::Query::equal("userInternalId", [sequence.as_str()]),
                utopia_database::Query::equal("type", [channel]),
            ],
            utopia_database::database::BATCH_SIZE,
            None,
        )
        .await?;
        let mut voided = Document::default();
        // The console's encrypt filter tells the owner of the secret by the collection.
        voided.put("$collection", "memberships".into());
        voided.put("secret", "".into());
        db.update_documents(
            "memberships",
            voided,
            vec![
                utopia_database::Query::equal("userInternalId", [sequence.as_str()]),
                utopia_database::Query::equal("confirm", [false]),
            ],
            utopia_database::database::BATCH_SIZE,
            None,
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_edits_preserve_the_original_entries() {
        let binary = Value::Str(utopia_database::value::Str::copy_from(b"x\xff"));
        let mut row = Document::default();
        row.put("passwordHistory", list(["old".into(), Value::Int(7), binary.clone()]));
        let user = User::from(&row);
        let mut updates = Document::default();
        user.update_history(&mut updates, "new", 0);
        assert!(!updates.has("passwordHistory"));
        user.update_history(&mut updates, "new", 3);
        assert_eq!(updates.get("passwordHistory"), Some(&list([Value::Int(7), binary, "new".into()])));
        user.update_history(&mut updates, "new", 1);
        assert_eq!(updates.get("passwordHistory"), Some(&list(["new".into()])));

        row.put("factors", list([Value::Int(7), "email".into(), "email".into()]));
        let session = Session::from(&row);
        assert_eq!(session.with_factors(&["email", "phone"]), list([Value::Int(7), "email".into(), "phone".into()]));
    }

    /// PHP's updateDocument skips unchanged lists but validates every entry after an edit.
    #[utopia_async::test]
    async fn edited_string_lists_reject_integers_without_losing_the_stored_entries() {
        use crate::database::{Databases, project::Key};
        use utopia_database::{Attribute, Collection, Kind};

        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
        let db = Database::new(Arc::new(utopia_database::adapter::memory::Memory::new()), cache);
        db.set_authorization(Databases::unchecked());
        db.set_database("appwrite").set_namespace("lists");
        db.create(None).await.unwrap();
        for (collection, field, size) in
            [("users", "passwordHistory", 16384), ("sessions", "factors", 256), ("keys", "sdks", 255)]
        {
            let attribute = Attribute::string(field, size).array(true).required(field == "sdks");
            db.create_collection(
                Collection::create(collection, collection, vec![attribute], vec![], None, false, Default::default())
                    .unwrap(),
            )
            .await
            .unwrap();
            for (id, first) in [("mixed", Value::Int(7)), ("strings", Value::from("7"))] {
                let original = list([first.clone(), "old".into()]);
                let mut row = Document::default();
                row.put("$id", id.into()).put(field, original.clone());
                // Only the seed bypasses validation, to simulate a legacy row.
                db.skip_validation(db.create_document(collection, row)).await.unwrap();
                let mut updates = Document::default();
                updates.put(field, original.clone());
                let stored = db.update_document(collection, id, updates).await.unwrap();
                assert_eq!(stored.get(field), Some(&original));

                let mut edit = Document::default();
                match field {
                    "passwordHistory" => User::from(&stored).update_history(&mut edit, "new", 3),
                    "factors" => {
                        edit.put(field, Session::from(&stored).with_factors(&["new"]));
                    }
                    "sdks" => {
                        edit.put(field, Key::from(&stored).with_new_sdk("new").unwrap());
                    }
                    _ => unreachable!(),
                }
                let result = db.update_document(collection, id, edit).await;
                let expected = if id == "mixed" {
                    let error = result.unwrap_err();
                    assert_eq!(error.kind(), Kind::Structure);
                    assert!(error.message().contains(&format!("{field}['0']")), "{error}");
                    original
                } else {
                    result.unwrap();
                    list([first, "old".into(), "new".into()])
                };
                let saved = db.get_document(collection, id, vec![], false).await.unwrap();
                assert_eq!(saved.get(field), Some(&expected), "{field} {id}");
            }
        }
    }

    fn totp(verified: bool) -> Authenticator {
        Authenticator { kind: Some("totp".to_owned()), verified: Some(verified), ..Authenticator::default() }
    }

    #[test]
    fn nested_documents_share_the_users_list_and_read_the_same() {
        let session = |id: &str| {
            let mut d = Document::default();
            d.put("$id", Value::from(id));
            d.put("provider", Value::from("email"));
            d
        };
        let sessions: Vec<Document> = ["s1", "s2", "s3"].into_iter().map(session).collect();
        let mut user = Document::default();
        user.put("$id", Value::from("u1"));
        user.put("sessions", utopia_database::value::list(sessions.iter().cloned().map(Value::from)));
        let Some(Value::Array(list)) = user.get("sessions") else { panic!("a list") };

        let typed = User::from(&user);
        assert!(typed.sessions.stored.shares(list), "the list is shared, not copied");
        let ids = |s: &Sessions| s.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        let copied = Sessions::stored(sessions);
        assert_eq!(typed.sessions.count(), 3);
        assert_eq!(ids(&typed.sessions), ids(&copied));
        assert_eq!(typed.sessions.matching(|s| s.id() != "s2").map(|s| s.id).collect::<Vec<_>>(), ["s1", "s3"]);
        assert_eq!(typed.targets.count(), 0);
        assert!(typed.targets.is_empty());

        let mut changed = typed.clone();
        changed.sessions.push(Session { id: "s4".to_owned(), ..Session::default() });
        assert_eq!(changed.sessions.count(), 4);
        assert_eq!(typed.sessions.count(), 3);
        assert_eq!(user.nested("sessions").len(), 3, "the user read is unchanged");
    }

    /// A user read from a copy only it holds is typed and not kept; one the cache keeps is kept,
    /// unless it has more than `TYPED_USER_SESSIONS` sessions.
    #[test]
    fn a_typed_user_is_kept_only_for_a_shared_copy_with_few_sessions() {
        let user = |id: &str, sessions: usize| {
            let session = |n: usize| {
                let mut d = Document::default();
                d.put("$id", Value::from(format!("s{n}").as_str()));
                Value::from(d)
            };
            let mut d = Document::default();
            d.put("$id", Value::from(id));
            d.put("name", Value::from("Ada"));
            d.put("sessions", utopia_database::value::list((0..sessions).map(session)));
            d
        };
        let alone = user("typed-alone", 1);
        assert_eq!(typed_user(&alone).name.as_deref(), Some("Ada"));
        assert!(!typed_user_kept(&alone), "a copy nothing shares is not kept");

        let kept = user("typed-kept", TYPED_USER_SESSIONS);
        let cached = kept.clone();
        let typed = typed_user(&kept);
        assert!(typed_user_kept(&cached), "the cache's copy");
        let again = typed_user(&cached);
        assert_eq!((again.id.as_str(), again.sessions.count()), ("typed-kept", TYPED_USER_SESSIONS));
        assert_eq!(again.name, typed.name);

        let many = user("typed-many", TYPED_USER_SESSIONS + 1);
        let many_cached = many.clone();
        assert_eq!(typed_user(&many).sessions.count(), TYPED_USER_SESSIONS + 1);
        assert!(!typed_user_kept(&many_cached), "more sessions than the cap are typed every time");

        drop((kept, cached, again, many, many_cached));
        let next = user("typed-next", 1);
        let _shared = next.clone();
        typed_user(&next);
        let typed = TYPED.lock().unwrap();
        assert!(!typed.contains("\0typed-kept"), "a copy the cache let go is not kept");
    }

    #[test]
    fn minimum_factors() {
        let mut user = User::default();
        assert_eq!(user.minimum_factors(), 1);
        user.mfa = Some(true);
        assert_eq!(user.minimum_factors(), 1, "MFA without a second factor");
        user.email_verification = Some(true);
        assert_eq!(user.minimum_factors(), 2, "a verified address");
        user.email_verification = Some(false);
        user.authenticators = vec![totp(true)];
        assert_eq!(user.minimum_factors(), 2, "a verified TOTP authenticator");
        user.authenticators = vec![totp(false), totp(true)];
        assert_eq!(user.minimum_factors(), 1, "only the first TOTP authenticator counts");
        user.mfa = Some(false);
        user.authenticators = vec![totp(true)];
        assert_eq!(user.minimum_factors(), 1, "MFA off");
    }
}
