//! Failed attempts (PHP: `app/controllers/general.php`'s error hook, with
//! `Appwrite\Auth\Attempt`): a sign-in, recovery or MFA request that fails
//! with a client error is audited as `<audits.event>.failed`. The audits
//! hook ([`super::audits`]) runs only for a success, so this is prepared
//! from the failed request's context and sent with the work of a failure
//! ([`super::prepare_committed`]).
//!
//! The audit names the account the attempt was for when it is known: the
//! signed-in caller (an MFA challenge's session), or the one the
//! action found before failing ([`Attempted`]). Otherwise it names a keyed
//! hash of the email, phone or user ID sent ([`hash`]), never the value, and
//! never a password, secret, code or token.
//!
//! At most [`LIMIT`] failures are audited per project and IP in a [`WINDOW`].
//! The next one is audited once more, marked `limited`, and the rest of the
//! window's are dropped, so credential stuffing cannot flood the audit store.
//! The window is PHP's, in the same Redis, so both APIs count against it.

use hmac::{Hmac, Mac};
use serde_json::{Map, Value, json};
use utopia_abuse::time_limit::TimeLimit;
use utopia_database::datetime::Timestamp;

use super::{Job, audits};
use crate::platform::context::{Context, Mode};

/// Audit events of the routes whose failures are audited (`Attempt::EVENTS`).
pub(in crate::platform) const EVENTS: [&str; 6] = [
    "session.create",
    "recovery.create",
    "recovery.update",
    "challenge.create",
    "challenges.update",
    "passkey.token.create",
];

/// Failures audited per project and IP in a window (`Attempt::LIMIT`).
pub(in crate::platform) const LIMIT: i64 = 10;

/// The window's length in seconds (`Attempt::WINDOW`).
pub(in crate::platform) const WINDOW: i64 = 60;

/// The sign-in method of the routes whose PHP action declares it in its `audits.data` label or
/// sets it with `setData()` rather than with `auth.type`, by path. Others name their `auth.type`.
const METHODS: [(&str, &str); 6] = [
    ("/v1/account/sessions/token", "token"),
    ("/v1/account/sessions/magic-url", "magic-url"),
    ("/v1/account/sessions/phone", "phone"),
    ("/v1/account/sessions/id-token", "id-token"),
    ("/v1/account/sessions/oauth2/:provider/redirect", "oauth2"),
    ("/v1/account/sessions/anonymous", "anonymous"),
];

/// Request params that name the account, hashed into the `identifier` detail, in order of preference.
const IDENTIFIERS: [&str; 3] = ["email", "phone", "userId"];

/// The account a sign-in, recovery or MFA action found by what the caller
/// sent, before checking any password, secret or code (PHP's `authAttempt`
/// resource). Actions set it with
/// [`crate::platform::ActionContext::attempted`]; it is absent when the
/// account does not exist.
#[derive(Clone, Debug)]
pub(in crate::platform) struct Attempted {
    pub(in crate::platform) id: String,
    pub(in crate::platform) sequence: String,
    pub(in crate::platform) kind: Option<String>,
}

/// A failed attempt's audit, waiting for its window to admit it.
#[derive(Clone, Debug)]
pub(in crate::platform) struct Failure {
    key: String,
    message: Map<String, Value>,
}

/// The event a failure of a route audited as `event` is audited as, `None`
/// when its failures are not audited (`Attempt::event()`).
pub(in crate::platform) fn event(event: &str, status: u16) -> Option<String> {
    ((400..500).contains(&status) && EVENTS.contains(&event)).then(|| format!("{event}.failed"))
}

/// The key of the window that counts a project's failures from one IP (`Attempt::key()`).
pub(in crate::platform) fn key(project_id: &str, ip: &str) -> String {
    format!("audit-failures:{project_id}:{ip}")
}

/// A keyed hash of an identifier the caller sent, scoped to the project, so
/// attempts on one identifier can be grouped without storing it; empty
/// without a secret (`Attempt::hash()`).
pub(in crate::platform) fn hash(secret: &str, project_id: &str, identifier: &str) -> String {
    if secret.is_empty() || identifier.is_empty() {
        return String::new();
    }
    let mut derive =
        <Hmac<sha2::Sha256> as Mac>::new_from_slice(secret.as_bytes()).expect("HMAC takes keys of any length");
    derive.update(b"audit-identifier");
    let key = derive.finalize().into_bytes();
    let mut mac = <Hmac<sha2::Sha256> as Mac>::new_from_slice(&key).expect("HMAC takes keys of any length");
    mac.update(project_id.as_bytes());
    mac.update(b"\0");
    mac.update(identifier.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// The audit of the request `context` serves, which failed with `error`
/// (the error type) and `status`; `None` when its failures are not audited.
/// Audits are not published on self-hosted, nor by a shadow process.
pub(in crate::platform) fn prepare(context: &Context, error: &str, status: u16) -> Option<Failure> {
    let event = event(context.route.audit()?.event, status)?;
    if context.state.config.edition == "self-hosted" || context.state.is_shadow() {
        return None;
    }
    let project_id = &context.project.id;
    let admin = context.mode == Mode::Admin;
    let (identifier_type, identifier) = IDENTIFIERS
        .iter()
        .find_map(|name| {
            let value = context.param(name)?.as_str()?.trim();
            // Emails are matched case-insensitively at sign-in, so `Ada@` and `ada@` group together.
            let value = if *name == "email" { value.to_lowercase() } else { value.to_owned() };
            (!value.is_empty()).then(|| (*name, hash(&context.state.config.openssl_key_v1, project_id, &value)))
        })
        .filter(|(_, hash)| !hash.is_empty())
        .unwrap_or_default();

    let account = match context.user.as_ref().filter(|user| !user.id.is_empty()) {
        Some(user) => Some(Attempted { id: user.id.clone(), sequence: user.sequence.clone(), kind: user.kind.clone() }),
        None => context.extensions.get::<Attempted>().cloned(),
    };
    let (actor, resource) = match account {
        // Only what names the account: its name and email would put what the caller sent in the store.
        Some(account) => {
            let kind = account
                .kind
                .filter(|kind| !kind.is_empty())
                .unwrap_or_else(|| if admin { "admin" } else { "user" }.to_owned());
            let mut actor = Map::new();
            actor.insert("$id".to_owned(), json!(account.id));
            if !account.sequence.is_empty() {
                actor.insert("$sequence".to_owned(), json!(account.sequence));
            }
            actor.insert("type".to_owned(), json!(kind));
            (Value::Object(actor), format!("user/{}", account.id))
        }
        None => {
            let actor = audits::actor(None, None, admin, project_id, &context.hostname);
            let resource =
                if identifier.is_empty() { format!("ip/{}", context.ip) } else { format!("identifier/{identifier}") };
            (actor, resource)
        }
    };
    // PHP records the impersonator only once the request got past the checks that refuse its writes.
    let refused = error == crate::ErrorType::UserImpersonationReadOnly.name();
    let impersonator = match (&context.target_user, &context.user) {
        (Some(_), Some(user)) if !refused => audits::impersonator(user, admin),
        _ => crate::event::empty_user(),
    };

    let mut data = Map::new();
    data.insert("error".to_owned(), json!(error));
    data.insert("code".to_owned(), json!(status));
    if let Some(method) = METHODS
        .iter()
        .find(|(path, _)| *path == context.route.path())
        .map(|(_, method)| *method)
        .or_else(|| context.route.labels().authentication.map(method))
    {
        data.insert("method".to_owned(), json!(method));
    }
    if !identifier.is_empty() {
        data.insert("identifier".to_owned(), json!(identifier));
        data.insert("identifierType".to_owned(), json!(identifier_type));
    }
    let message = json!({
        "project": context.project.message_payload(),
        "user": actor,
        "impersonatorUser": impersonator,
        "resource": resource,
        "mode": if admin { "admin" } else { "default" },
        "ip": context.ip,
        "userAgent": context.user_agent(""),
        "event": event,
        "hostname": context.hostname,
        "sdk": context.request.header_or_empty("x-sdk-name").to_lowercase(),
        "sdkVersion": context.request.header_or_empty("x-sdk-version"),
        "reason": "",
        "data": data,
    });
    let Value::Object(message) = message else { return None };
    Some(Failure { key: key(project_id, &context.ip), message })
}

/// The `auth.type` label's name (`app/config/auth.php`).
fn method(authentication: crate::platform::Authentication) -> &'static str {
    use crate::platform::Authentication::*;
    match authentication {
        EmailPassword => "email-password",
        MagicUrl => "magic-url",
        Anonymous => "anonymous",
        Phone => "phone",
        Invites => "invites",
        Jwt => "jwt",
        EmailOtp => "email-otp",
        Passkey => "passkey",
        Qr => "qr",
        Ldap => "ldap",
    }
}

/// What a window answers a failure (`Attempt::admit()`).
#[derive(Debug, PartialEq, Eq)]
pub(in crate::platform) enum Admitted {
    /// Audited.
    Yes,
    /// Audited, marked as the one that starts dropping the window's failures.
    Limited,
    /// Dropped.
    No,
}

/// Counts a failure against its window, which is [`LIMIT`] + 1 wide.
pub(in crate::platform) fn admit(verdict: &utopia_abuse::Verdict) -> Admitted {
    match (verdict.limited, verdict.remaining) {
        (true, _) => Admitted::No,
        (false, 0) => Admitted::Limited,
        _ => Admitted::Yes,
    }
}

impl Failure {
    /// The message to queue once the window answered `admitted`.
    pub(in crate::platform) fn message(&self, admitted: &Admitted) -> Option<Value> {
        let mut message = self.message.clone();
        match admitted {
            Admitted::No => return None,
            Admitted::Limited => {
                if let Some(Value::Object(data)) = message.get_mut("data") {
                    data.insert("limited".to_owned(), json!(true));
                    data.insert("limit".to_owned(), json!(LIMIT));
                    data.insert("window".to_owned(), json!(WINDOW));
                }
            }
            Admitted::Yes => {}
        }
        Some(Value::Object(message))
    }
}

impl Job {
    /// Audits the failed attempt, if its window admits it. Without a limiter,
    /// or when it fails, the audit is dropped.
    pub(super) async fn failure(&self) {
        let Some(failure) = &self.failure else { return };
        let Some(store) = self.state.timelimit() else { return };
        let verdict = match TimeLimit::new(failure.key.clone(), LIMIT + 1, WINDOW, store) {
            Ok(limit) => limit.check_at(Timestamp::now().unix()).await,
            Err(error) => Err(error),
        };
        let verdict = match verdict {
            Ok(verdict) => verdict,
            Err(error) => {
                tracing::warn!(%error, "a failed attempt's audit window could not be counted");
                return;
            }
        };
        if let Some(message) = failure.message(&admit(&verdict)) {
            self.publish(&self.state.config.queue_audits, &message).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_client_errors_of_auth_routes_are_audited() {
        assert_eq!(event("session.create", 401).as_deref(), Some("session.create.failed"));
        assert_eq!(event("session.create", 429).as_deref(), Some("session.create.failed"));
        assert_eq!(event("challenges.update", 400).as_deref(), Some("challenges.update.failed"));
        assert_eq!(event("session.create", 500), None);
        assert_eq!(event("session.create", 201), None);
        assert_eq!(event("user.update", 400), None);
    }

    #[test]
    fn the_methods_are_php_s_audit_data() {
        let named = |path: &str| METHODS.iter().find(|(p, _)| *p == path).map(|(_, method)| *method);
        assert_eq!(named("/v1/account/sessions/token"), Some("token"));
        assert_eq!(named("/v1/account/sessions/phone"), Some("phone"));
        assert_eq!(method(crate::platform::Authentication::EmailPassword), "email-password");
    }

    #[test]
    fn the_hash_is_php_s() {
        // `Attempt::hash('server-secret', project1, 'ada@example.com')` (tests/unit/Auth/AttemptTest.php).
        assert_eq!(
            hash("server-secret", "project1", "ada@example.com"),
            "2d84e7ea45cb7c3bf3c75fdcc4518c41c02cdd01e121e29d455d49edb717678c"
        );
        assert_ne!(
            hash("server-secret", "project2", "ada@example.com"),
            hash("server-secret", "project1", "ada@example.com")
        );
        assert_eq!(hash("", "project1", "ada@example.com"), "");
    }

    fn verdict(limited: bool, remaining: i64) -> utopia_abuse::Verdict {
        utopia_abuse::Verdict { limited, limit: LIMIT + 1, remaining, reset: 0 }
    }

    #[test]
    fn the_window_keeps_limit_failures_then_one_limited() {
        assert_eq!(admit(&verdict(false, LIMIT)), Admitted::Yes);
        assert_eq!(admit(&verdict(false, 1)), Admitted::Yes);
        assert_eq!(admit(&verdict(false, 0)), Admitted::Limited);
        assert_eq!(admit(&verdict(true, 0)), Admitted::No);

        let failure = Failure {
            key: key("project1", "203.0.113.10"),
            message: json!({"data": {"code": 401}}).as_object().cloned().unwrap_or_default(),
        };
        assert_eq!(failure.key, "audit-failures:project1:203.0.113.10");
        assert_eq!(failure.message(&Admitted::No), None);
        assert_eq!(failure.message(&Admitted::Yes), Some(json!({"data": {"code": 401}})));
        assert_eq!(
            failure.message(&Admitted::Limited),
            Some(json!({"data": {"code": 401, "limited": true, "limit": LIMIT, "window": WINDOW}}))
        );
    }
}
