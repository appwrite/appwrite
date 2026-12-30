//! A request Rust declines for PHP to serve, with the reason named in the response's
//! `X-Appwrite-Unported-Reason` and in one log line.
//!
//! Each service names its reasons from a closed list of its own ([`Reason`]): the header's value
//! is one of them, never anything of the request. A shadow tee counts its `unported` results by
//! that value, and a live process with a fallback ([`crate::fallback`]) has PHP serve what Rust
//! refuses. A path no route matches is declined too ([`NotFound`]), its answer still the 404.
//!
//! The log line has the reason, the project's ID, the matched route's pattern and whether the
//! process is `shadow` or `live`; the counter `unported.requests` has the same but the project.

use crate::platform::{Context, State};
use crate::{Error, ErrorType};
use utopia_telemetry::Value;

/// The response header that names the reason.
pub const HEADER: &str = "x-appwrite-unported-reason";

/// One reason of a service's closed list.
pub trait Reason: Copy {
    /// The header's value.
    fn name(self) -> &'static str;

    /// The refusal's message.
    fn message(self) -> &'static str;
}

/// A route switched off with `_APP_RUST_ROUTES_DISABLED`, refused before anything of it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Disabled;

impl Reason for Disabled {
    fn name(self) -> &'static str {
        "disabled"
    }

    fn message(self) -> &'static str {
        "This route is switched off here."
    }
}

/// PHP can process form strings as bytes. Rust parameters require UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidFormEncoding;

impl Reason for InvalidFormEncoding {
    fn name(self) -> &'static str {
        "invalidFormEncoding"
    }

    fn message(self) -> &'static str {
        "Form field names and text values must be valid UTF-8."
    }
}

/// PHP decodes a JSON number beyond the range of a float to `INF`. Rust parameters are finite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfiniteNumber;

impl Reason for InfiniteNumber {
    fn name(self) -> &'static str {
        "infiniteNumber"
    }

    fn message(self) -> &'static str {
        "Numbers in a JSON body must be within the range of a float."
    }
}

/// A request no route matches (the wildcard route), declined only where something reads the
/// header: a live process with a fallback, which has PHP serve it, or a shadow process. The
/// answer stays `general_route_not_found`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotFound;

impl Reason for NotFound {
    fn name(self) -> &'static str {
        "notFound"
    }

    fn message(self) -> &'static str {
        "No route matches this request here."
    }
}

/// `shadow` or `live`: the process's mode, as the logs name it.
pub fn mode(state: &State) -> &'static str {
    if state.is_shadow() { "shadow" } else { "live" }
}

/// The refusal of the request for `reason`: names the reason in the response, logs and counts it.
/// Only before the action has written anything: a live process with a fallback has PHP serve the
/// request whatever its method ([`crate::fallback`]). After [`Context::commit`] it is a server
/// error instead, which PHP is not sent.
pub fn refuse(context: &mut Context, reason: impl Reason) -> Error {
    refuse_with_pool_state(context, reason, None)
}

/// Include the pool's admission decision in the refusal log when a project reaches its list share.
pub fn refuse_with_pool_state(context: &mut Context, reason: impl Reason, calm: Option<bool>) -> Error {
    if context.committed() {
        decline(context, reason);
        return Error::internal("The request was declined after it was committed.");
    }
    tracing::info!(
        reason = reason.name(),
        project = context.project.id.as_str(),
        route = context.route.path(),
        mode = mode(&context.state),
        calm,
        "refused as not implemented"
    );
    decline(context, reason);
    Error::with_message(ErrorType::GeneralNotImplemented, reason.message())
}

/// Declines the request for `reason`, whatever error answers it: names the reason in the
/// response and counts it. After [`Context::commit`] it only logs the mistake: named in the
/// response, the reason would have PHP serve the request too.
pub fn decline(context: &mut Context, reason: impl Reason) {
    if context.committed() {
        tracing::error!(
            reason = reason.name(),
            project = context.project.id.as_str(),
            route = context.route.path(),
            "declined after it was committed"
        );
        return;
    }
    context.response_headers.push((HEADER, reason.name().to_owned()));
    count(&context.state, reason, context.route.path());
}

/// Counts a request on `route` declined for `reason` (`unported.requests`).
pub fn count(state: &State, reason: impl Reason, route: &str) {
    state.unported.add(
        1,
        &[
            ("reason", Value::from(reason.name())),
            ("http.route", Value::from(route)),
            ("mode", Value::from(mode(state))),
        ],
    );
}
