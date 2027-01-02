//! Error responses (PHP: `app/controllers/general.php`, `Http::error()`;
//! hooks.json `error`): the HTML error page of routes labelled `error`
//! ([`page`]), else the error JSON. The CORS and no-cache headers are added
//! when the response is sent ([`crate::platform::lifecycle`]'s `finalize`).

mod page;

pub(in crate::platform) use page::Cta;

use http::StatusCode;
use php_std::json::Flags;
use serde_json::Value;
use utopia_http::Response;

use crate::VERSION;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::{Hooks, State};
use crate::response::ErrorModel;

/// The response of an error the request failed with.
pub(in crate::platform) fn error(context: &Context, error: Error) -> Response {
    let state = &context.state;
    let error = edition(&*state.hooks, error, utopia_database::adapter::pool::may_have_applied());
    if context.route.has_group(crate::platform::Group::S3) {
        failed(state, Some(context), &error);
        return s3_xml(&error, context.request.uri());
    }
    // Routes labelled `error` show browsers the error page; SDKs send
    // `accept: text/html` too, so only requests without `x-sdk-name`. An error thrown with its
    // own view (the router's refusals) shows the page to every client.
    let view = context.error_view.as_deref();
    if view.is_some() || (context.route.labels().error_page && context.request.header_or_empty("x-sdk-name").is_empty())
    {
        failed(state, Some(context), &error);
        let url = if state.config.development {
            format!("{}://localhost", state.config.link_scheme)
        } else {
            let host = state.config.platform.get("consoleHostname").and_then(Value::as_str).unwrap_or("");
            format!("{}://{host}", state.config.link_scheme)
        };
        let html = page::render(
            &context.project.name,
            error.public_message(),
            error.kind.name(),
            error.status(),
            state.config.development,
            &url,
            view.unwrap_or_default(),
        );
        let mut response = Response::with_body(
            StatusCode::from_u16(error.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            "text/html; charset=UTF-8",
            html,
        );
        response.extensions_mut().insert(crate::telemetry::ErrorKind(error.kind.name()));
        response
    } else {
        failed(state, Some(context), &error);
        json(state, &error)
    }
}

/// `error` as the edition answers it: a database failure with
/// [`crate::platform::Hooks::database_failure`]'s type and its description, where the edition has
/// one, told whether the request `may_have_applied` a write before.
fn edition(hooks: &dyn Hooks, error: Error, may_have_applied: bool) -> Error {
    let Some(failure) = error.database_failure() else {
        return error;
    };
    let may_have_applied = may_have_applied && !error.nothing_stored();
    match hooks.database_failure(failure, error.pool.as_deref(), may_have_applied) {
        Some(kind) => Error { kind, message: kind.description().into(), code: kind.code(), ..error },
        None => error,
    }
}

/// Error JSON (`general.php` error hook).
pub(in crate::platform) fn error_response(state: &State, error: &Error) -> Response {
    failed(state, None, error);
    json(state, error)
}

/// Error JSON of `kind` with its description, also where [`Error::public_message`] masks its code.
pub(in crate::platform) fn described(state: &State, kind: ErrorType) -> Response {
    let error = Error::new(kind);
    failed(state, None, &error);
    render(state, &error, kind.description())
}

/// Logs and reports a server error ([`crate::span`]); a client error is neither.
fn failed(state: &State, context: Option<&Context>, error: &Error) {
    // A shadow request whose long read was shed is answered as shed, and the read was counted
    // and logged ([`crate::shadow::Shadow::shed`]): the failure it led to is not reported.
    if reported(error) && !crate::shadow::was_shed() {
        if crate::span::carries_stored_rows(context) {
            tracing::error!(error = error.kind.name(), location = %error.location, "request failed");
        } else {
            tracing::error!(error = %error, location = %error.location, "request failed");
        }
        crate::span::report(state, context, error);
    }
}

/// Whether a failure is logged and reported: a server error whose type publishes
/// (`ErrorType::publish`), as PHP's span exporters keep only what `isPublishable()`.
fn reported(error: &Error) -> bool {
    error.status() >= 500 && error.kind.publish()
}

fn json(state: &State, error: &Error) -> Response {
    render(state, error, error.public_message())
}

fn render(state: &State, error: &Error, message: &str) -> Response {
    let status = error.status();
    let model = ErrorModel {
        message,
        code: status,
        kind: error.kind.name(),
        version: VERSION,
        dev: if state.config.development { Some((error.location.file(), error.location.line())) } else { None },
    };
    let mut response = Response::json_bytes(
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        php_std::json::to_vec(&model, Flags::UNESCAPED_UNICODE).unwrap_or_else(|_| b"{}".to_vec()),
    );
    response.extensions_mut().insert(crate::telemetry::ErrorKind(error.kind.name()));
    response
}

/// S3 XML error response for init-hook and unhandled errors on `Group::S3` routes
/// (Cloud `general.php`'s `s3` error hook).
fn s3_xml(error: &Error, resource: &str) -> Response {
    let refused = error.status() < 500;
    let status = if refused { StatusCode::FORBIDDEN } else { StatusCode::INTERNAL_SERVER_ERROR };
    let code = if refused { "AccessDenied" } else { "InternalError" };
    let message = if refused { error.public_message() } else { "We encountered an internal error. Please try again." };
    let mut id = [0u8; 8];
    let _ = getrandom::fill(&mut id);
    let request_id = hex::encode(id);
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>{code}</Code><Message>{}</Message><Resource>{}</Resource><RequestId>{request_id}</RequestId></Error>",
        xml_escape(message),
        xml_escape(resource),
    );
    let mut response = Response::with_body(status, "application/xml", xml);
    response.extensions_mut().insert(crate::telemetry::ErrorKind(error.kind.name()));
    response
}

fn xml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{COMMIT_UNCONFIRMED, CONTENTION, CustomType, ErrorType, POOL_EXHAUSTED};
    use crate::platform::{DatabaseFailure, DefaultHooks};

    static UNAVAILABLE: CustomType =
        CustomType { name: "database_unavailable", code: 503, description: "Retry.", publish: false };
    static UNKNOWN: CustomType =
        CustomType { name: "database_outcome_unknown", code: 503, description: "Read back.", publish: true };

    struct Refusing;
    impl Hooks for Refusing {
        fn database_failure(
            &self,
            failure: DatabaseFailure,
            _pool: Option<&str>,
            may_have_applied: bool,
        ) -> Option<ErrorType> {
            let unknown = may_have_applied || failure == DatabaseFailure::CommitUnconfirmed;
            Some(ErrorType::Custom(if unknown { &UNKNOWN } else { &UNAVAILABLE }))
        }
    }

    /// A server error is logged and reported unless its type says `'publish' => false`; a client
    /// error never is.
    #[test]
    fn only_a_published_server_error_is_reported() {
        assert!(reported(&Error::internal("boom")));
        assert!(reported(&Error::new(ErrorType::Custom(&UNKNOWN))));
        assert!(!reported(&Error::new(ErrorType::Custom(&UNAVAILABLE))));
        assert!(!reported(&Error::new(ErrorType::UserAuthMethodUnsupported)));
        assert!(!reported(&Error::new(ErrorType::DocumentNotFound)));
    }

    /// CE answers a pool exhaustion as `general_unknown`; an edition with its own types answers
    /// it with the one for whether the request may have applied a write, with that type's code
    /// and description, and leaves every other error as it is.
    #[test]
    fn an_edition_answers_a_pool_exhaustion_with_its_own_type() {
        let exhausted = || Error::with_code(ErrorType::Custom(&POOL_EXHAUSTED), "Pool 'p' could not provide", 500);
        let ce = edition(&DefaultHooks, exhausted(), true);
        assert_eq!((ce.kind.name(), ce.status(), ce.public_message()), ("general_unknown", 500, "Server Error"));
        let read = edition(&Refusing, exhausted(), false);
        assert_eq!((read.kind.name(), read.status(), read.public_message()), ("database_unavailable", 503, "Retry."));
        let write = edition(&Refusing, exhausted(), true);
        assert_eq!(
            (write.kind.name(), write.status(), write.public_message()),
            ("database_outcome_unknown", 503, "Read back.")
        );
        let other = edition(&Refusing, Error::internal("Pool 'p' could not provide"), false);
        assert_eq!((other.kind, other.status()), (ErrorType::GeneralUnknown, 500));
    }

    /// CE answers a commit that could not be confirmed as `general_unknown`; an edition with its
    /// own types answers it with that type's code and description. Neither asks for a retry.
    #[test]
    fn an_edition_answers_an_unconfirmed_commit_with_its_own_type() {
        let unconfirmed = || Error::with_code(ErrorType::Custom(&COMMIT_UNCONFIRMED), "Failed to commit", 500);
        let ce = edition(&DefaultHooks, unconfirmed(), true);
        assert_eq!((ce.kind.name(), ce.status(), ce.public_message()), ("general_unknown", 500, "Server Error"));
        let own = edition(&Refusing, unconfirmed(), true);
        assert_eq!(
            (own.kind.name(), own.status(), own.public_message()),
            ("database_outcome_unknown", 503, "Read back.")
        );
    }

    /// A write rolled back over a lock leaves the request's flag as it was: an edition answers it
    /// as not applied, and as unknown once something of the request was committed before.
    #[test]
    fn an_edition_answers_a_write_rolled_back_over_a_lock_by_what_was_applied_before() {
        let lost = || Error::with_code(ErrorType::Custom(&CONTENTION), "Deadlock detected", 500);
        let ce = edition(&DefaultHooks, lost(), true);
        assert_eq!((ce.kind.name(), ce.status(), ce.public_message()), ("general_unknown", 500, "Server Error"));
        let rolled_back = edition(&Refusing, lost(), false);
        assert_eq!(
            (rolled_back.kind.name(), rolled_back.status(), rolled_back.public_message()),
            ("database_unavailable", 503, "Retry.")
        );
        let after_a_commit = edition(&Refusing, lost(), true);
        assert_eq!(
            (after_a_commit.kind.name(), after_a_commit.status(), after_a_commit.public_message()),
            ("database_outcome_unknown", 503, "Read back.")
        );
    }
}
