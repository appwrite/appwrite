//! The Users service (`src/Appwrite/Platform/Modules/Users`).
//!
//! Every route keeps the PHP contract: path, parameters and validators (in
//! declaration order), scopes, events, audits, status codes and response
//! models. Implementations are rewritten for efficiency: only the user
//! relations an action needs are loaded, related queries are pipelined on
//! one connection, writes are single statements and password hashing runs
//! on the blocking pool.

use appwrite_core::platform::{Audit, Group, Labels, Module, Route};
use utopia_http::Method;

/// The Users module.
pub struct Users;

const GROUPS: &[Group] = &[Group::Api, Group::Users];
const READ: &[&str] = &["users.read"];
const WRITE: &[&str] = &["users.write"];

const fn audit(event: &'static str, resource: &'static str) -> Option<Audit> {
    Some(Audit { event, resource })
}

/// A Users route: `METHOD "path"`, then its labels by name. A route without
/// an `event` or `audit` leaves it out.
macro_rules! route {
    (
        $method:ident $path:literal,
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        $(event: $event:literal,)?
        $(audit: $audit:expr,)?
        action: $action:path
    ) => {
        $crate::Route {
            method: $crate::Method::$method,
            path: $path,
            aliases: &[],
            name: $name,
            namespace: "users",
            sdk_method: $sdk,
            scopes: $scopes,
            event: route!(@event $($event)?),
            audit: route!(@audit $($audit)?),
            groups: $crate::GROUPS,
            labels: $crate::Labels::NONE,
            action: appwrite_core::action!($action),
        }
    };
    (@event) => { None };
    (@event $event:literal) => { Some($event) };
    (@audit) => { None };
    (@audit $audit:expr) => { $audit };
}

mod base;
mod http;

impl Module for Users {
    fn name(&self) -> &'static str {
        "users"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}
