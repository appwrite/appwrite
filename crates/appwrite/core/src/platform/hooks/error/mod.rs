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
use crate::error::Error;
use crate::platform::State;
use crate::platform::context::Context;
use crate::response::ErrorModel;

/// The response of an error the request failed with.
pub(in crate::platform) fn error(context: &Context, error: Error) -> Response {
    let state = &context.state;
    // Routes labelled `error` show browsers the error page; SDKs send
    // `accept: text/html` too, so only requests without `x-sdk-name`. An error thrown with its
    // own view (the router's refusals) shows the page to every client.
    let view = context.error_view.as_deref();
    if view.is_some() || (context.route.labels.error_page && context.request.header_or_empty("x-sdk-name").is_empty()) {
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
        Response::with_body(
            StatusCode::from_u16(error.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            "text/html; charset=UTF-8",
            html,
        )
    } else {
        failed(state, Some(context), &error);
        json(state, &error)
    }
}

/// Error JSON (`general.php` error hook).
pub(in crate::platform) fn error_response(state: &State, error: &Error) -> Response {
    failed(state, None, error);
    json(state, error)
}

/// Logs and reports a server error ([`crate::span`]); a client error is neither.
fn failed(state: &State, context: Option<&Context>, error: &Error) {
    // A shadow request whose long read was shed is answered as shed, and the read was counted
    // and logged ([`crate::shadow::Shadow::shed`]): the failure it led to is not reported.
    if error.status() >= 500 && !crate::shadow::was_shed() {
        if crate::span::carries_stored_rows(context) {
            tracing::error!(error = error.kind.name(), location = %error.location, "request failed");
        } else {
            tracing::error!(error = %error, location = %error.location, "request failed");
        }
        crate::span::report(state, context, error);
    }
}

fn json(state: &State, error: &Error) -> Response {
    let status = error.status();
    let model = ErrorModel {
        message: error.public_message(),
        code: status,
        kind: error.kind.name(),
        version: VERSION,
        dev: if state.config.development { Some((error.location.file(), error.location.line())) } else { None },
    };
    Response::json_bytes(
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        php_std::json::to_vec(&model, Flags::UNESCAPED_UNICODE).unwrap_or_else(|_| b"{}".to_vec()),
    )
}
