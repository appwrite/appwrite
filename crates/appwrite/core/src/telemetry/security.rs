//! Security counters for every response this process answers: the credentials requests carry,
//! the requests refused and why, sign-in, sign-up and recovery attempts, and abuse limits.
//!
//! PHP records the same instruments with the same attributes (`Appwrite\Security\Metrics`), so
//! one query covers both. Every attribute is a bounded enum or a route template: never a project,
//! user, key, IP or raw path. Breakdowns by those stay in the logs.

use utopia_telemetry::{Counter, Telemetry, Value};

use super::{ErrorKind, Served};

/// The statuses `http.server.denied` counts.
const DENIED: [u16; 3] = [401, 403, 429];

/// The reason `http.server.denied` names for an error type, as PHP's `Metrics::REASONS` groups
/// them. An error type not listed is `other`.
pub fn reason(error: Option<&str>) -> &'static str {
    match error.unwrap_or("") {
        "user_invalid_credentials"
        | "user_invalid_token"
        | "user_invalid_code"
        | "user_passkey_invalid"
        | "user_jwt_invalid"
        | "user_oauth2_state_invalid"
        | "user_oauth2_token_invalid"
        | "user_oauth2_unauthorized"
        | "token_expired"
        | "team_invalid_secret"
        | "transfer_invalid_secret" => "credentials",
        "api_key_expired" | "project_key_expired" | "account_key_expired" => "key",
        "general_unauthorized_scope" => "scope",
        "user_unauthorized"
        | "function_execute_permission_missing"
        | "storage_file_not_public"
        | "user_impersonation_read_only"
        | "user_jwt_creation_denied"
        | "key_creation_denied" => "permission",
        "user_more_factors_required" | "user_challenge_required" | "user_reauthentication_required" => "mfa",
        "user_blocked"
        | "general_resource_blocked"
        | "user_ip_not_whitelisted"
        | "user_email_not_whitelisted"
        | "user_anonymous_console_prohibited" => "blocked",
        "general_api_disabled" | "general_service_disabled" | "general_usage_disabled" => "disabled",
        "general_unknown_origin"
        | "team_invite_mismatch"
        | "transfer_recipient_mismatch"
        | "user_api_key_and_session_set"
        | "user_jwt_and_cookie_set"
        | "project_id_missing" => "mismatch",
        "general_access_forbidden" => "forbidden",
        "general_rate_limit_exceeded" => "rate_limit",
        // An edition's firewall: its deny (and rate limit) and its challenge.
        "access_denied" | "waf_request_challenged" => "waf",
        _ => "other",
    }
}

/// What a request to `route` attempted, as `(auth.operation, auth.method)`, or `None` for a route
/// `auth.attempts` does not count: PHP's `Metrics::ATTEMPTS`. OAuth2 is not here: its routes
/// redirect to the success and the failure URL alike, so the status does not tell the outcome.
pub fn attempt(method: &str, route: Option<&str>) -> Option<(&'static str, &'static str)> {
    let method = method.to_ascii_uppercase();
    Some(match (method.as_str(), route?) {
        ("POST", "/v1/account") => ("signup", "email_password"),
        ("POST", "/v1/account/sessions/email") => ("session", "email_password"),
        ("POST", "/v1/account/sessions/anonymous") => ("session", "anonymous"),
        ("POST", "/v1/account/sessions/token") => ("session", "token"),
        ("PUT", "/v1/account/sessions/magic-url") => ("session", "magic_url"),
        ("PUT", "/v1/account/sessions/phone") => ("session", "phone"),
        ("POST", "/v1/account/sessions/id-token") => ("session", "id_token"),
        ("POST", "/v1/account/tokens/email") => ("token", "email"),
        ("POST", "/v1/account/tokens/magic-url") => ("token", "magic_url"),
        ("POST", "/v1/account/tokens/phone") => ("token", "phone"),
        ("PUT", "/v1/account/tokens/passkey") => ("token", "passkey"),
        ("PUT", "/v1/account/mfa/challenges") => ("mfa", "challenge"),
        ("POST", "/v1/account/recovery") => ("recovery", "email"),
        ("PUT", "/v1/account/recovery") => ("recovery_confirm", "email"),
        ("POST", "/v1/account/recovery/otp") => ("recovery", "otp"),
        ("PUT", "/v1/account/recovery/otp") => ("recovery_confirm", "otp"),
        _ => return None,
    })
}

/// An attempt's outcome by the status it was answered with.
pub fn outcome(status: u16) -> &'static str {
    match status {
        429 => "limited",
        500.. => "error",
        400.. => "failure",
        _ => "success",
    }
}

/// The security instruments.
#[derive(Clone)]
pub struct SecurityInstruments {
    /// `http.server.request.credentials`: API requests by the kinds of credential they carried.
    credentials: Counter,
    /// `http.server.denied`: requests refused with 401, 403 or 429, by reason.
    denied: Counter,
    /// `abuse.limited`: requests an abuse limit refused, by route.
    limited: Counter,
    /// `auth.attempts`: sign-in, sign-up and recovery attempts, by method and outcome.
    attempts: Counter,
}

impl SecurityInstruments {
    pub fn new(telemetry: &dyn Telemetry) -> Self {
        Self {
            credentials: telemetry.counter(
                "http.server.request.credentials",
                Some("{request}"),
                Some("API requests by the kinds of credential they carried"),
            ),
            denied: telemetry.counter(
                "http.server.denied",
                Some("{request}"),
                Some("Requests refused with 401, 403 or 429, by reason"),
            ),
            limited: telemetry.counter(
                "abuse.limited",
                Some("{request}"),
                Some("Requests refused by an abuse limit, by route"),
            ),
            attempts: telemetry.counter(
                "auth.attempts",
                Some("{attempt}"),
                Some("Sign-in, sign-up and recovery attempts, by method and outcome"),
            ),
        }
    }

    /// Records a request this process answered, with the error type it was answered with. One
    /// PHP answered is left to PHP, which records it too.
    pub fn answered(&self, served: &Served<'_>, error: Option<ErrorKind>) {
        if served.forwarded.is_some() {
            return;
        }
        let error = error.map(|kind| kind.0);
        if served.route.is_some_and(|route| route.starts_with("/v1/")) {
            self.credentials.add(1, &[("auth.scheme", Value::from(served.auth))]);
        }
        if DENIED.contains(&served.status) {
            self.denied.add(
                1,
                &[
                    ("reason", Value::from(reason(error))),
                    ("error.type", Value::from(error.unwrap_or("unknown"))),
                    ("auth.scheme", Value::from(served.auth)),
                ],
            );
        }
        let method = served.method.to_ascii_uppercase();
        if error == Some("general_rate_limit_exceeded") {
            let mut attributes = vec![("http.request.method", Value::from(method.as_str()))];
            if let Some(route) = served.route {
                attributes.push(("http.route", Value::from(route)));
            }
            self.limited.add(1, &attributes);
        }
        if let Some((operation, method)) = attempt(&method, served.route) {
            self.attempts.add(
                1,
                &[
                    ("auth.operation", Value::from(operation)),
                    ("auth.method", Value::from(method)),
                    ("outcome", Value::from(outcome(served.status))),
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use utopia_telemetry::{Kind, MemoryTelemetry};

    use super::*;

    fn served(method: &'static str, route: Option<&'static str>, status: u16) -> Served<'static> {
        Served {
            method,
            scheme: "http",
            route,
            status,
            request_size: 0,
            response_size: 0,
            duration: Duration::ZERO,
            pool_wait: Duration::ZERO,
            forwarded: None,
            undelivered: None,
            auth: "none",
        }
    }

    /// Each point's attributes as `key=value` strings.
    fn added(telemetry: &MemoryTelemetry, name: &str) -> Vec<Vec<String>> {
        telemetry
            .points(Kind::Counter, name)
            .unwrap_or_default()
            .into_iter()
            .map(|point| {
                point
                    .attributes
                    .iter()
                    .map(|(key, value)| format!("{key}={}", value.as_str().unwrap_or_default()))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn error_types_are_grouped_into_reasons_as_php_groups_them() {
        for (error, expected) in [
            (Some("user_invalid_credentials"), "credentials"),
            (Some("project_key_expired"), "key"),
            (Some("general_unauthorized_scope"), "scope"),
            (Some("user_unauthorized"), "permission"),
            (Some("user_more_factors_required"), "mfa"),
            (Some("user_blocked"), "blocked"),
            (Some("general_service_disabled"), "disabled"),
            (Some("general_unknown_origin"), "mismatch"),
            (Some("general_access_forbidden"), "forbidden"),
            (Some("general_rate_limit_exceeded"), "rate_limit"),
            (Some("access_denied"), "waf"),
            (Some("waf_request_challenged"), "waf"),
            (Some("document_delete_restricted"), "other"),
            (None, "other"),
        ] {
            assert_eq!(reason(error), expected, "{error:?}");
        }
    }

    #[test]
    fn only_the_listed_routes_are_attempts() {
        assert_eq!(attempt("post", Some("/v1/account/sessions/email")), Some(("session", "email_password")));
        assert_eq!(attempt("POST", Some("/v1/account")), Some(("signup", "email_password")));
        assert_eq!(attempt("PUT", Some("/v1/account/recovery/otp")), Some(("recovery_confirm", "otp")));
        assert_eq!(attempt("GET", Some("/v1/account")), None);
        assert_eq!(attempt("GET", Some("/v1/account/sessions/oauth2/:provider/redirect")), None);
        assert_eq!(attempt("POST", None), None);
    }

    #[test]
    fn an_attempt_s_outcome_follows_its_status() {
        let outcomes: Vec<&str> = [201, 301, 400, 401, 429, 503].into_iter().map(outcome).collect();
        assert_eq!(outcomes, ["success", "success", "failure", "failure", "limited", "error"]);
    }

    #[test]
    fn a_failed_sign_in_is_an_attempt_and_a_denial() {
        let telemetry = MemoryTelemetry::new();
        let instruments = SecurityInstruments::new(&telemetry);

        instruments.answered(
            &served("POST", Some("/v1/account/sessions/email"), 401),
            Some(ErrorKind("user_invalid_credentials")),
        );

        assert_eq!(added(&telemetry, "http.server.request.credentials"), [["auth.scheme=none"]]);
        assert_eq!(
            added(&telemetry, "http.server.denied"),
            [["reason=credentials", "error.type=user_invalid_credentials", "auth.scheme=none"]]
        );
        assert_eq!(
            added(&telemetry, "auth.attempts"),
            [["auth.operation=session", "auth.method=email_password", "outcome=failure"]]
        );
        assert!(added(&telemetry, "abuse.limited").is_empty());
    }

    #[test]
    fn an_abuse_limit_is_counted_by_route() {
        let telemetry = MemoryTelemetry::new();
        let instruments = SecurityInstruments::new(&telemetry);

        instruments.answered(
            &served("post", Some("/v1/account/recovery"), 429),
            Some(ErrorKind("general_rate_limit_exceeded")),
        );

        assert_eq!(
            added(&telemetry, "abuse.limited"),
            [["http.request.method=POST", "http.route=/v1/account/recovery"]]
        );
        assert_eq!(added(&telemetry, "http.server.denied")[0][0], "reason=rate_limit");
        assert_eq!(added(&telemetry, "auth.attempts")[0][2], "outcome=limited");
    }

    #[test]
    fn a_successful_read_is_only_counted_by_its_credentials() {
        let telemetry = MemoryTelemetry::new();
        let instruments = SecurityInstruments::new(&telemetry);

        instruments.answered(&Served { auth: "key", ..served("GET", Some("/v1/users"), 200) }, None);

        assert_eq!(added(&telemetry, "http.server.request.credentials"), [["auth.scheme=key"]]);
        assert!(added(&telemetry, "http.server.denied").is_empty());
        assert!(added(&telemetry, "auth.attempts").is_empty());
    }

    #[test]
    fn a_request_php_answered_is_left_to_php() {
        let telemetry = MemoryTelemetry::new();
        let instruments = SecurityInstruments::new(&telemetry);

        instruments.answered(
            &Served { forwarded: Some("unported"), ..served("POST", Some("/v1/account/sessions/email"), 401) },
            Some(ErrorKind("user_invalid_credentials")),
        );

        for name in ["http.server.request.credentials", "http.server.denied", "auth.attempts"] {
            assert!(added(&telemetry, name).is_empty(), "{name}");
        }
    }

    #[test]
    fn a_refusal_without_a_route_is_a_denial_only() {
        let telemetry = MemoryTelemetry::new();
        let instruments = SecurityInstruments::new(&telemetry);

        instruments.answered(&served("GET", None, 403), Some(ErrorKind("access_denied")));

        assert!(added(&telemetry, "http.server.request.credentials").is_empty());
        assert_eq!(
            added(&telemetry, "http.server.denied"),
            [["reason=waf", "error.type=access_denied", "auth.scheme=none"]]
        );
    }
}
