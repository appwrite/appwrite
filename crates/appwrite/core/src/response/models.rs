use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::{Map, Value};
use utopia_database::datetime::Timestamp;

use super::{Render, dt};
use crate::database::Project;
use crate::database::documents::{
    Attributes, Authenticator, Challenge, Device, Identity, Membership, Session, Target, Team, Token, User,
};

fn s(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("")
}

/// Preferences are an object when empty. PHP preserves a non-empty list.
#[derive(Serialize)]
#[serde(untagged)]
pub enum PreferencesModel<'a> {
    Object(&'a Map<String, Value>),
    List(&'a [Value]),
    Empty {},
}

impl<'a> From<&'a Option<Value>> for PreferencesModel<'a> {
    fn from(prefs: &'a Option<Value>) -> Self {
        match prefs {
            Some(Value::Object(fields)) => Self::Object(fields),
            Some(Value::Array(items)) if !items.is_empty() => Self::List(items),
            _ => Self::Empty {},
        }
    }
}

pub fn prefs_value(prefs: &Option<Value>) -> Value {
    match PreferencesModel::from(prefs) {
        PreferencesModel::Object(fields) => Value::Object(fields.clone()),
        PreferencesModel::List(items) => Value::Array(items.to_vec()),
        PreferencesModel::Empty {} => Value::Object(Map::new()),
    }
}

/// `user` model.
pub struct UserModel<'a> {
    pub user: &'a User,
    pub render: Render,
}

impl Serialize for UserModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let u = self.user;
        let r = self.render;
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("$id", &u.id)?;
        m.serialize_entry("$createdAt", &dt(&u.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&u.updated_at))?;
        m.serialize_entry("name", s(&u.name))?;
        // `Response::output()` gives a rule that is not required and not set (`isset()`, so
        // null too) null before it would blank a credential: a user without a password keeps
        // its nulls either way.
        if r.hide_credentials {
            m.serialize_entry("password", &u.password.as_ref().map(|_| ""))?;
            m.serialize_entry("hash", &u.hash.as_ref().map(|_| ""))?;
            m.serialize_entry("hashOptions", &u.hash_options.as_ref().map(|_| Value::Array(Vec::new())))?;
        } else {
            m.serialize_entry("password", &u.password)?;
            m.serialize_entry("hash", &u.hash)?;
            m.serialize_entry("hashOptions", &u.hash_options)?;
        }
        m.serialize_entry("registration", &dt(&u.registration))?;
        m.serialize_entry("status", &u.status.unwrap_or(true))?;
        m.serialize_entry("labels", &u.labels)?;
        m.serialize_entry("passwordUpdate", &dt(&u.password_update))?;
        m.serialize_entry("email", s(&u.email))?;
        m.serialize_entry("phone", s(&u.phone))?;
        m.serialize_entry("emailVerification", &u.email_verification.unwrap_or(false))?;
        m.serialize_entry("emailCanonical", &u.email_canonical)?;
        m.serialize_entry("emailIsFree", &u.email_is_free)?;
        m.serialize_entry("emailIsDisposable", &u.email_is_disposable)?;
        m.serialize_entry("emailIsCorporate", &u.email_is_corporate)?;
        m.serialize_entry("emailIsCanonical", &u.email_is_canonical)?;
        m.serialize_entry("passwordPwned", &u.password_pwned)?;
        m.serialize_entry("phoneVerification", &u.phone_verification.unwrap_or(false))?;
        if !r.before(1, 5, 0) {
            m.serialize_entry("mfa", &u.mfa.unwrap_or(false))?;
        }
        m.serialize_entry("prefs", &prefs_value(&u.prefs))?;
        if !r.before(1, 5, 0) {
            let targets: Vec<TargetModel<'_>> = u.targets.iter().map(|t| TargetModel { target: t }).collect();
            m.serialize_entry("targets", &targets)?;
        }
        m.serialize_entry("accessedAt", &dt(&u.accessed_at))?;
        if !r.before(1, 9, 0) {
            m.serialize_entry("impersonator", &u.impersonator)?;
            m.serialize_entry("impersonatorUserId", &Value::Null)?;
        }
        m.end()
    }
}

/// `account` model: the user without its password fields.
pub struct AccountModel<'a> {
    pub user: &'a User,
    pub render: Render,
    /// `impersonatorUserId`: the impersonator, when the response is the
    /// impersonated user (`Response::dynamic`); `null` otherwise.
    pub impersonator_user_id: Option<&'a str>,
    /// The attributes the edition's model renders after CE's
    /// ([`crate::platform::Hooks::account_model`]).
    pub extension: &'a [(&'static str, Value)],
}

impl Serialize for AccountModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let u = self.user;
        let r = self.render;
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("$id", &u.id)?;
        m.serialize_entry("$createdAt", &dt(&u.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&u.updated_at))?;
        m.serialize_entry("name", s(&u.name))?;
        m.serialize_entry("registration", &dt(&u.registration))?;
        m.serialize_entry("status", &u.status.unwrap_or(true))?;
        m.serialize_entry("labels", &u.labels)?;
        m.serialize_entry("passwordUpdate", &dt(&u.password_update))?;
        m.serialize_entry("email", s(&u.email))?;
        m.serialize_entry("phone", s(&u.phone))?;
        m.serialize_entry("emailVerification", &u.email_verification.unwrap_or(false))?;
        m.serialize_entry("emailCanonical", &u.email_canonical)?;
        m.serialize_entry("emailIsFree", &u.email_is_free)?;
        m.serialize_entry("emailIsDisposable", &u.email_is_disposable)?;
        m.serialize_entry("emailIsCorporate", &u.email_is_corporate)?;
        m.serialize_entry("emailIsCanonical", &u.email_is_canonical)?;
        m.serialize_entry("passwordPwned", &u.password_pwned)?;
        m.serialize_entry("phoneVerification", &u.phone_verification.unwrap_or(false))?;
        // No V17 filter for the account model: `mfa` and `targets` stay.
        m.serialize_entry("mfa", &u.mfa.unwrap_or(false))?;
        m.serialize_entry("prefs", &prefs_value(&u.prefs))?;
        let targets: Vec<TargetModel<'_>> = u.targets.iter().map(|t| TargetModel { target: t }).collect();
        m.serialize_entry("targets", &targets)?;
        m.serialize_entry("accessedAt", &dt(&u.accessed_at))?;
        if !r.before(1, 9, 0) {
            m.serialize_entry("impersonator", &u.impersonator)?;
            m.serialize_entry("impersonatorUserId", &self.impersonator_user_id)?;
        }
        for (key, value) in self.extension {
            m.serialize_entry(key, value)?;
        }
        m.end()
    }
}

/// `{total, users}`.
pub struct UserListModel<'a> {
    pub total: i64,
    pub users: &'a [User],
    pub render: Render,
}

impl Serialize for UserListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        let users: Vec<UserModel<'_>> = self.users.iter().map(|u| UserModel { user: u, render: self.render }).collect();
        m.serialize_entry("users", &users)?;
        m.end()
    }
}

/// `target` model.
pub struct TargetModel<'a> {
    pub target: &'a Target,
}

impl Serialize for TargetModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let t = self.target;
        let mut m = serializer.serialize_map(Some(9))?;
        m.serialize_entry("$id", &t.id)?;
        m.serialize_entry("$createdAt", &dt(&t.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&t.updated_at))?;
        m.serialize_entry("name", s(&t.name))?;
        m.serialize_entry("userId", &t.user_id)?;
        m.serialize_entry("providerId", &t.provider_id)?;
        m.serialize_entry("providerType", &t.provider_type)?;
        m.serialize_entry("identifier", &t.identifier)?;
        m.serialize_entry("expired", &t.expired.unwrap_or(false))?;
        m.end()
    }
}

/// `{total, targets}`.
pub struct TargetListModel<'a> {
    pub total: i64,
    pub targets: &'a [Target],
}

impl Serialize for TargetListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        let items: Vec<TargetModel<'_>> = self.targets.iter().map(|t| TargetModel { target: t }).collect();
        m.serialize_entry("targets", &items)?;
        m.end()
    }
}

/// The session fields a session event's realtime payload leaves out
/// (`sensitive: ['secret', 'providerAccessToken', 'providerRefreshToken']`).
pub const SESSION_SENSITIVE: &[&str] = &["secret", "providerAccessToken", "providerRefreshToken"];

/// `session` model.
pub struct SessionModel<'a> {
    pub session: &'a Session,
    /// The name of the user the session belongs to.
    pub user_name: &'a str,
    pub country_name: &'a str,
    pub current: bool,
    /// Overrides the stored secret (the encoded store on creation).
    pub secret: Option<&'a str>,
    pub render: Render,
    /// The attributes the edition's model adds after CE's
    /// ([`crate::platform::Hooks::session_attributes`]), each as the session
    /// document holds it: `null` when it holds none, as PHP's `output()`
    /// renders a rule that is not required.
    pub attributes: &'a [&'static str],
}

impl Serialize for SessionModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let x = self.session;
        let r = self.render;
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("$id", &x.id)?;
        m.serialize_entry("$createdAt", &dt(&x.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&x.updated_at))?;
        m.serialize_entry("userId", &x.user_id)?;
        m.serialize_entry("userName", self.user_name)?;
        m.serialize_entry("expire", &dt(&x.expire))?;
        m.serialize_entry("provider", s(&x.provider))?;
        m.serialize_entry("providerUid", s(&x.provider_uid))?;
        let credential = |v| if r.hide_credentials { "" } else { s(v) };
        m.serialize_entry("providerAccessToken", credential(&x.provider_access_token))?;
        m.serialize_entry("providerAccessTokenExpiry", &dt(&x.provider_access_token_expiry))?;
        m.serialize_entry("providerRefreshToken", credential(&x.provider_refresh_token))?;
        m.serialize_entry("ip", s(&x.ip))?;
        m.serialize_entry("osCode", s(&x.os_code))?;
        m.serialize_entry("osName", s(&x.os_name))?;
        m.serialize_entry("osVersion", s(&x.os_version))?;
        m.serialize_entry("clientType", s(&x.client_type))?;
        m.serialize_entry("clientCode", s(&x.client_code))?;
        m.serialize_entry("clientName", s(&x.client_name))?;
        m.serialize_entry("clientVersion", s(&x.client_version))?;
        m.serialize_entry("clientEngine", s(&x.client_engine))?;
        m.serialize_entry("clientEngineVersion", s(&x.client_engine_version))?;
        m.serialize_entry("deviceName", s(&x.device_name))?;
        m.serialize_entry("deviceBrand", s(&x.device_brand))?;
        m.serialize_entry("deviceModel", s(&x.device_model))?;
        m.serialize_entry("countryCode", s(&x.country_code))?;
        m.serialize_entry("countryName", self.country_name)?;
        m.serialize_entry("current", &self.current)?;
        if !r.before(1, 5, 0) {
            m.serialize_entry("factors", &x.factors)?;
            let secret = if r.sensitive { self.secret.or(x.secret.as_deref()).unwrap_or("") } else { "" };
            m.serialize_entry("secret", secret)?;
        }
        m.serialize_entry("mfaUpdatedAt", &dt(&x.mfa_updated_at))?;
        for key in self.attributes {
            m.serialize_entry(key, &x.document.json(key).unwrap_or(Value::Null))?;
        }
        m.end()
    }
}

/// `{total, sessions}`.
pub struct SessionListModel<'a> {
    pub total: i64,
    pub sessions: Vec<SessionModel<'a>>,
}

impl Serialize for SessionListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        m.serialize_entry("sessions", &self.sessions)?;
        m.end()
    }
}

/// `device` model: an account switching device and the sessions it holds.
pub struct DeviceModel<'a> {
    pub device: &'a Device,
    pub sessions: Vec<SessionModel<'a>>,
    pub render: Render,
}

impl Serialize for DeviceModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let d = self.device;
        let mut m = serializer.serialize_map(Some(7))?;
        m.serialize_entry("$id", &d.id)?;
        m.serialize_entry("$createdAt", &dt(&d.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&d.updated_at))?;
        m.serialize_entry("expire", &dt(&d.expire))?;
        m.serialize_entry("activeSessionId", s(&d.active_session_id))?;
        m.serialize_entry("sessions", &self.sessions)?;
        m.serialize_entry("secret", if self.render.sensitive { s(&d.secret) } else { "" })?;
        m.end()
    }
}

/// `token` model (`tokenSecret` with `reveal`).
pub struct TokenModel<'a> {
    pub token: &'a Token,
    pub secret: Option<&'a str>,
    /// The security phrase (`''` when none).
    pub phrase: &'a str,
    /// `tokenSecret`: the secret is not sensitive.
    pub reveal: bool,
    pub render: Render,
}

impl Serialize for TokenModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let t = self.token;
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("$id", &t.id)?;
        m.serialize_entry("$createdAt", &dt(&t.created_at))?;
        m.serialize_entry("userId", &t.user_id)?;
        let secret =
            if self.reveal || self.render.sensitive { self.secret.or(t.secret.as_deref()).unwrap_or("") } else { "" };
        m.serialize_entry("secret", secret)?;
        m.serialize_entry("expire", &dt(&t.expire))?;
        // `V17` removes the phrase of a `token`, not of a `tokenSecret`.
        if self.reveal || !self.render.before(1, 5, 0) {
            let phrase = if self.phrase.is_empty() { t.phrase.as_deref().unwrap_or("") } else { self.phrase };
            m.serialize_entry("phrase", phrase)?;
        }
        m.end()
    }
}

/// `mfaType`: a new authenticator's secret and provisioning URI.
#[derive(Serialize)]
pub struct MfaTypeModel<'a> {
    pub secret: &'a str,
    pub uri: &'a str,
}

/// `mfaChallenge`.
pub struct MfaChallengeModel<'a> {
    pub challenge: &'a Challenge,
}

impl Serialize for MfaChallengeModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let c = self.challenge;
        let mut m = serializer.serialize_map(Some(4))?;
        m.serialize_entry("$id", &c.id)?;
        m.serialize_entry("$createdAt", &dt(&c.created_at))?;
        m.serialize_entry("userId", &c.user_id)?;
        m.serialize_entry("expire", &dt(&c.expire))?;
        m.end()
    }
}

/// `passkeyChallenge`: a registration or sign-in ceremony's options.
pub struct PasskeyChallengeModel<'a> {
    pub id: &'a str,
    pub created_at: &'a Option<Timestamp>,
    pub passkey_id: &'a str,
    pub expire: &'a Option<Timestamp>,
    pub public_key: &'a Value,
}

impl Serialize for PasskeyChallengeModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(5))?;
        m.serialize_entry("$id", self.id)?;
        m.serialize_entry("$createdAt", &dt(self.created_at))?;
        m.serialize_entry("passkeyId", self.passkey_id)?;
        m.serialize_entry("expire", &dt(self.expire))?;
        m.serialize_entry("publicKey", self.public_key)?;
        m.end()
    }
}

/// `identity` model.
pub struct IdentityModel<'a> {
    pub identity: &'a Identity,
    pub render: Render,
}

impl Serialize for IdentityModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let i = self.identity;
        let mut m = serializer.serialize_map(Some(11))?;
        m.serialize_entry("$id", &i.id)?;
        m.serialize_entry("$createdAt", &dt(&i.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&i.updated_at))?;
        m.serialize_entry("userId", s(&i.user_id))?;
        m.serialize_entry("provider", s(&i.provider))?;
        m.serialize_entry("providerUid", s(&i.provider_uid))?;
        m.serialize_entry("providerEmail", s(&i.provider_email))?;
        let credential = |v| if self.render.hide_credentials { "" } else { s(v) };
        m.serialize_entry("providerAccessToken", credential(&i.provider_access_token))?;
        m.serialize_entry("providerAccessTokenExpiry", &dt(&i.provider_access_token_expiry))?;
        m.serialize_entry("providerRefreshToken", credential(&i.provider_refresh_token))?;
        m.serialize_entry("providerIdToken", credential(&i.provider_id_token))?;
        m.end()
    }
}

/// `{total, identities}`.
pub struct IdentityListModel<'a> {
    pub total: i64,
    pub identities: &'a [Identity],
    pub render: Render,
}

impl Serialize for IdentityListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        let items: Vec<IdentityModel<'_>> =
            self.identities.iter().map(|i| IdentityModel { identity: i, render: self.render }).collect();
        m.serialize_entry("identities", &items)?;
        m.end()
    }
}

/// `membership` model.
pub struct MembershipModel<'a> {
    pub membership: &'a Membership,
    /// `userId`, `None` when the privacy policy removed it.
    pub user_id: Option<&'a str>,
    pub user_name: &'a str,
    pub user_email: &'a str,
    pub user_phone: &'a str,
    pub team_name: &'a str,
    pub mfa: bool,
    pub user_accessed_at: Option<Timestamp>,
    pub render: Render,
}

impl<'a> MembershipModel<'a> {
    /// The membership with the member's name and email (the rest left to
    /// the model's defaults).
    pub fn new(
        membership: &'a Membership,
        user_name: &'a str,
        user_email: &'a str,
        team_name: &'a str,
        render: Render,
    ) -> Self {
        Self {
            membership,
            user_id: Some(&membership.user_id),
            user_name,
            user_email,
            user_phone: "",
            team_name,
            mfa: false,
            user_accessed_at: None,
            render,
        }
    }
}

impl Serialize for MembershipModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let x = self.membership;
        let r = self.render;
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("$id", &x.id)?;
        m.serialize_entry("$createdAt", &dt(&x.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&x.updated_at))?;
        m.serialize_entry("userId", self.user_id.unwrap_or(""))?;
        m.serialize_entry("userName", self.user_name)?;
        m.serialize_entry("userEmail", self.user_email)?;
        if !r.before(1, 9, 2) {
            m.serialize_entry("userPhone", self.user_phone)?;
        }
        m.serialize_entry("teamId", &x.team_id)?;
        m.serialize_entry("teamName", self.team_name)?;
        m.serialize_entry("invited", &dt(&x.invited))?;
        m.serialize_entry("joined", &dt(&x.joined))?;
        m.serialize_entry("confirm", &x.confirm.unwrap_or(false))?;
        if !r.before(1, 5, 0) {
            m.serialize_entry("mfa", &self.mfa)?;
        }
        m.serialize_entry("userAccessedAt", &dt(&self.user_accessed_at))?;
        m.serialize_entry("roles", &x.roles)?;
        m.end()
    }
}

/// The attributes an edition's model renders after CE's for one document, in order, each with
/// its rendered value ([`crate::platform::Hooks::team_model`],
/// [`crate::platform::Hooks::account_model`]).
pub type Extension = Vec<(&'static str, Value)>;

/// An attribute an edition's model adds after CE's, rendered as the document holds it or as
/// `default` when it holds none or `null`: PHP's `output()` for a required rule with a default.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelAttribute {
    pub key: &'static str,
    pub default: Value,
}

/// `team` model.
pub struct TeamModel<'a> {
    pub team: &'a Team,
    /// The attributes the edition's model adds after CE's
    /// ([`crate::platform::Hooks::team_attributes`]).
    pub attributes: &'a [ModelAttribute],
    /// What the edition's model renders after CE's for this team, in place of `attributes`
    /// ([`crate::platform::Hooks::team_model`]).
    pub extension: Option<&'a [(&'static str, Value)]>,
}

impl Serialize for TeamModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let t = self.team;
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("$id", &t.id)?;
        m.serialize_entry("$createdAt", &dt(&t.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&t.updated_at))?;
        m.serialize_entry("name", s(&t.name))?;
        m.serialize_entry("total", &t.total)?;
        m.serialize_entry("prefs", &PreferencesModel::from(&t.prefs))?;
        if let Some(extension) = self.extension {
            for (key, value) in extension {
                m.serialize_entry(key, value)?;
            }
            return m.end();
        }
        for attribute in self.attributes {
            let value = t.document.json(attribute.key).unwrap_or_else(|| attribute.default.clone());
            m.serialize_entry(attribute.key, &value)?;
        }
        m.end()
    }
}

/// `{total, teams}`.
pub struct TeamListModel<'a> {
    pub total: i64,
    pub teams: &'a [Team],
    pub attributes: &'a [ModelAttribute],
    /// Each team's [`TeamModel::extension`], in the teams' order; none when empty.
    pub extensions: &'a [Option<Extension>],
}

impl Serialize for TeamListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        let items: Vec<TeamModel<'_>> = self
            .teams
            .iter()
            .enumerate()
            .map(|(i, t)| TeamModel {
                team: t,
                attributes: self.attributes,
                extension: self.extensions.get(i).and_then(Option::as_deref),
            })
            .collect();
        m.serialize_entry("teams", &items)?;
        m.end()
    }
}

/// `{total, memberships}`.
pub struct MembershipListModel<'a> {
    pub total: i64,
    pub memberships: Vec<MembershipModel<'a>>,
}

impl Serialize for MembershipListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        m.serialize_entry("memberships", &self.memberships)?;
        m.end()
    }
}

/// `mfaFactors`.
#[derive(Serialize)]
pub struct MfaFactorsModel {
    pub totp: bool,
    pub phone: bool,
    pub email: bool,
    #[serde(rename = "recoveryCode")]
    pub recovery_code: bool,
    pub custom: Value,
}

impl MfaFactorsModel {
    /// The factors `user` can use in `project` (`MFA/Factors/XList.php`, of
    /// the account and of a user): a factor the project's `auths.mfaFactors`
    /// leaves on, and the user has set up.
    pub fn of(project: &Project, user: &User) -> Self {
        let factors = project.auth("mfaFactors").cloned().unwrap_or(Value::Null);
        let flag = |k: &str, d: bool| factors.get(k).map(php_std::value::truthy).unwrap_or(d);
        let totp = user.authenticators.iter().find(|a| a.kind.as_deref() == Some("totp"));
        let truthy_str = |s: &Option<String>| s.as_deref().map(|v| !v.is_empty() && v != "0").unwrap_or(false);
        Self {
            totp: flag("totp", true) && totp.map(|t| t.verified == Some(true)).unwrap_or(false),
            phone: flag("phone", true) && truthy_str(&user.phone) && user.phone_verification == Some(true),
            email: flag("email", true) && truthy_str(&user.email) && user.email_verification == Some(true),
            recovery_code: !user.mfa_recovery_codes.is_empty(),
            custom: factors.get("custom").cloned().unwrap_or(Value::Bool(false)),
        }
    }
}

/// `mfaRecoveryCodes`.
#[derive(Serialize)]
pub struct MfaRecoveryCodesModel<'a> {
    #[serde(rename = "recoveryCodes")]
    pub recovery_codes: &'a [String],
}

/// `mfaChallengeSecret`.
pub struct MfaChallengeSecretModel<'a> {
    pub challenge: &'a Challenge,
}

impl Serialize for MfaChallengeSecretModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let c = self.challenge;
        let mut m = serializer.serialize_map(Some(5))?;
        m.serialize_entry("$id", &c.id)?;
        m.serialize_entry("$createdAt", &dt(&c.created_at))?;
        m.serialize_entry("userId", &c.user_id)?;
        m.serialize_entry("expire", &dt(&c.expire))?;
        m.serialize_entry("code", s(&c.code))?;
        m.end()
    }
}

/// `passkey`.
pub struct PasskeyModel<'a> {
    pub passkey: &'a Authenticator,
}

impl Serialize for PasskeyModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let p = self.passkey;
        let mut m = serializer.serialize_map(Some(5))?;
        m.serialize_entry("$id", &p.id)?;
        m.serialize_entry("$createdAt", &dt(&p.created_at))?;
        m.serialize_entry("$updatedAt", &dt(&p.updated_at))?;
        m.serialize_entry("name", s(&p.name))?;
        m.serialize_entry("accessedAt", &dt(&p.accessed_at))?;
        m.end()
    }
}

/// `{total, passkeys}`.
pub struct PasskeyListModel<'a> {
    pub total: i64,
    pub passkeys: &'a [Authenticator],
}

impl Serialize for PasskeyListModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(Some(2))?;
        m.serialize_entry("total", &self.total)?;
        let items: Vec<PasskeyModel<'_>> = self.passkeys.iter().map(|p| PasskeyModel { passkey: p }).collect();
        m.serialize_entry("passkeys", &items)?;
        m.end()
    }
}

/// `jwt`.
#[derive(Serialize)]
pub struct JwtModel<'a> {
    pub jwt: &'a str,
}

/// Error body (`error` / `errorDev`).
pub struct ErrorModel<'a> {
    pub message: &'a str,
    pub code: u16,
    pub kind: &'a str,
    pub version: &'a str,
    pub dev: Option<(&'a str, u32)>,
}

impl Serialize for ErrorModel<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut m = serializer.serialize_map(None)?;
        m.serialize_entry("message", self.message)?;
        m.serialize_entry("code", &self.code)?;
        m.serialize_entry("type", self.kind)?;
        m.serialize_entry("version", self.version)?;
        if let Some((file, line)) = self.dev {
            m.serialize_entry("file", file)?;
            m.serialize_entry("line", &line)?;
            m.serialize_entry("trace", &Vec::<Value>::new())?;
        }
        m.end()
    }
}

#[cfg(test)]
mod tests {
    use utopia_database::{Document, Value as DbValue};

    use super::*;

    fn rendered(session: &Session, attributes: &[&'static str]) -> Map<String, Value> {
        let model = SessionModel {
            session,
            user_name: "",
            country_name: "",
            current: false,
            secret: None,
            render: Render::default(),
            attributes,
        };
        match serde_json::to_value(&model).unwrap() {
            Value::Object(map) => map,
            other => panic!("not an object: {other}"),
        }
    }

    #[test]
    fn a_session_renders_an_edition_s_attributes_after_ce_s_as_stored() {
        let mut document = Document::default();
        document.put("$id", DbValue::from("s1"));
        document.put("isp", DbValue::from("Example ISP"));
        document.put("latitude", DbValue::Float(27.7172));
        document.put("timeZone", DbValue::Null);
        let session = Session::from(&document);

        let ce = rendered(&session, &[]);
        assert_eq!(ce.keys().next_back().map(String::as_str), Some("mfaUpdatedAt"));
        assert!(!ce.contains_key("isp"));

        let edition = rendered(&session, &["city", "timeZone", "latitude", "isp"]);
        let keys: Vec<&str> = edition.keys().map(String::as_str).collect();
        assert_eq!(&keys[..ce.len()], ce.keys().map(String::as_str).collect::<Vec<_>>().as_slice());
        assert_eq!(&keys[ce.len()..], ["city", "timeZone", "latitude", "isp"]);
        assert_eq!(edition["city"], Value::Null);
        assert_eq!(edition["timeZone"], Value::Null);
        assert_eq!(edition["latitude"], serde_json::json!(27.7172));
        assert_eq!(edition["isp"], serde_json::json!("Example ISP"));
    }

    fn user_rendered(user: &User, hide_credentials: bool) -> Map<String, Value> {
        let render = Render { hide_credentials, ..Render::default() };
        match serde_json::to_value(UserModel { user, render }).unwrap() {
            Value::Object(map) => map,
            other => panic!("not an object: {other}"),
        }
    }

    /// `Response::output()` gives an unset (`isset()`: null too) optional rule null before it
    /// would blank a credential, so hiding blanks only the credentials a user holds.
    #[test]
    fn hidden_credentials_blank_only_what_the_user_holds() {
        let credentials =
            |map: &Map<String, Value>| (map["password"].clone(), map["hash"].clone(), map["hashOptions"].clone());
        let mut document = Document::default();
        document.put("$id", DbValue::from("oauth"));
        document.put("password", DbValue::Null);
        let without = User::from(&document);
        assert_eq!(credentials(&user_rendered(&without, true)), (Value::Null, Value::Null, Value::Null));
        assert_eq!(credentials(&user_rendered(&without, false)), (Value::Null, Value::Null, Value::Null));

        let mut document = Document::default();
        document.put("$id", DbValue::from("hashed"));
        document.put("password", DbValue::from("$argon2id$synthetic"));
        document.put("hash", DbValue::from("argon2"));
        let mut options = Document::default();
        options.put("type", DbValue::from("argon2"));
        document.put("hashOptions", DbValue::from(options));
        let with = User::from(&document);
        assert_eq!(
            credentials(&user_rendered(&with, true)),
            (serde_json::json!(""), serde_json::json!(""), serde_json::json!([]))
        );
        assert_eq!(user_rendered(&with, false)["password"], serde_json::json!("$argon2id$synthetic"));
    }
}
