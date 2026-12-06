//! A request PHP serves that a Rust route refuses, because the Rust API has no port of what it
//! asks for yet: `general_not_implemented`, with the reason named in the response's
//! `X-Appwrite-Unported-Reason` and in one log line.
//!
//! Each service names its reasons from a closed list of its own ([`Reason`]): the header's value
//! is one of them, never anything of the request. A shadow tee counts its `unported` results by
//! that value, and a live router can send what Rust refuses to PHP.
//!
//! The log line has the reason, the project's ID, the matched route's pattern and whether the
//! process is `shadow` or `live`.

use crate::platform::Context;
use crate::{Error, ErrorType};

/// The response header that names the reason.
pub const HEADER: &str = "x-appwrite-unported-reason";

/// One reason of a service's closed list.
pub trait Reason: Copy {
    /// The header's value.
    fn name(self) -> &'static str;

    /// The refusal's message.
    fn message(self) -> &'static str;
}

/// `shadow` or `live`: the process's mode, as the logs name it.
pub fn mode(context: &Context) -> &'static str {
    if context.state.is_shadow() { "shadow" } else { "live" }
}

/// The refusal of the request for `reason`: names the reason in the response and logs it.
pub fn refuse(context: &mut Context, reason: impl Reason) -> Error {
    context.response_headers.push((HEADER, reason.name().to_owned()));
    tracing::info!(
        reason = reason.name(),
        project = context.project.id.as_str(),
        route = context.route.path,
        mode = mode(context),
        "refused as not implemented"
    );
    Error::with_message(ErrorType::GeneralNotImplemented, reason.message())
}
