//! A request PHP serves that a Rust route refuses, because the Rust API has no port of what it
//! asks for yet: `general_not_implemented`, with the reason named in the response's
//! `X-Appwrite-Unported-Reason` and in one log line.
//!
//! Each service names its reasons from a closed list of its own ([`Reason`]): the header's value
//! is one of them, never anything of the request. A shadow tee counts its `unported` results by
//! that value, and a live process with a fallback ([`crate::fallback`]) has PHP serve what Rust
//! refuses.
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

/// `shadow` or `live`: the process's mode, as the logs name it.
pub fn mode(state: &State) -> &'static str {
    if state.is_shadow() { "shadow" } else { "live" }
}

/// The refusal of the request for `reason`: names the reason in the response, logs and counts it.
pub fn refuse(context: &mut Context, reason: impl Reason) -> Error {
    context.response_headers.push((HEADER, reason.name().to_owned()));
    tracing::info!(
        reason = reason.name(),
        project = context.project.id.as_str(),
        route = context.route.path,
        mode = mode(&context.state),
        "refused as not implemented"
    );
    context.state.unported.add(
        1,
        &[
            ("reason", Value::from(reason.name())),
            ("http.route", Value::from(context.route.path)),
            ("mode", Value::from(mode(&context.state))),
        ],
    );
    Error::with_message(ErrorType::GeneralNotImplemented, reason.message())
}
