//! Unknown routes (PHP: `app/controllers/general.php`, `Http::wildcard()`;
//! hooks.json `wildcard`).
//!
//! A path PHP serves that Rust has no route for reaches this process through a prefix rule, so
//! the 404 is declined ([`NotFound`]) where something reads that: a live process with a fallback
//! has PHP serve it (a `GET` or `HEAD` alone), and a shadow tee counts it as unported. Without
//! either, the answer is as it always was.

use http::Method;
use utopia_http::Response;

use crate::Result;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::{BoxFuture, Group, Labels, Route};
use crate::unported::{self, NotFound};

/// Fallback route for unmatched paths (`general.php` wildcard).
pub(in crate::platform) fn wildcard_route() -> Route {
    fn not_found(context: &mut Context) -> BoxFuture<'_, Result<Response>> {
        Box::pin(async {
            if context.state.config.fallback.is_some() || context.state.is_shadow() {
                unported::decline(context, NotFound);
            }
            context.error_view = Some(Vec::new());
            Err(Error::new(ErrorType::GeneralRouteNotFound))
        })
    }
    Route {
        method: Method::GET,
        path: "/*",
        aliases: &[],
        name: "wildcard",
        namespace: "",
        sdk_method: "",
        scopes: &["global"],
        event: None,
        audit: None,
        groups: &[Group::Api],
        labels: Labels::NONE,
        action: not_found,
    }
}
