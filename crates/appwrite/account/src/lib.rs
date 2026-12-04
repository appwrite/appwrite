//! The Account service (`src/Appwrite/Platform/Modules/Account`).
//!
//! The routes a signed-in user reads their own account with, and the writes
//! that need no message, no new session and no OAuth provider. Every route
//! keeps the PHP contract: path, parameters and validators (in declaration
//! order), groups, scopes, labels, events, audits, status codes and response
//! models. The user, the session and the impersonated user are the
//! request's own (`appwrite_core::platform::Context`), resolved by the `api`
//! group's hooks; nothing here loads them again.
//!
//! The routes that sign in, send a message or write a cookie stay on PHP.

use appwrite_core::platform::{Audit, Group, Labels, Limit, Module, Part, Route};
use utopia_http::Method;

/// The Account module.
pub struct Account;

const GROUPS: &[Group] = &[Group::Api, Group::Account];
const GROUPS_MFA: &[Group] = &[Group::Api, Group::Account, Group::Mfa];
const GROUPS_MFA_PROTECTED: &[Group] = &[Group::Api, Group::Account, Group::MfaProtected];
const GROUPS_RECENT_SESSION: &[Group] = &[Group::Api, Group::Account, Group::RecentSession];
const GROUPS_AUTH: &[Group] = &[Group::Api, Group::Account, Group::Auth];
const ACCOUNT: &[&str] = &["account"];

/// `APP_LIMIT_WRITE_RATE_DEFAULT * 2` JWTs per user in
/// `APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT` seconds.
const JWT_LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 120, 60)];

const fn audit(event: &'static str, resource: &'static str) -> Option<Audit> {
    Some(Audit { event, resource })
}

/// An Account route: `METHOD "path"`, then its labels by name. A route in
/// the `api` and `account` groups alone, with no alias, event, audit or
/// label, leaves them out.
macro_rules! route {
    (
        $method:ident $path:literal,
        $(aliases: $aliases:expr,)?
        name: $name:literal,
        sdk: $sdk:literal,
        scopes: $scopes:expr,
        $(event: $event:literal,)?
        $(audit: $audit:expr,)?
        $(groups: $groups:expr,)?
        $(labels: $labels:expr,)?
        action: $action:path
    ) => {
        $crate::Route {
            method: $crate::Method::$method,
            path: $path,
            aliases: route!(@aliases $($aliases)?),
            name: $name,
            namespace: "account",
            sdk_method: $sdk,
            scopes: $scopes,
            event: route!(@event $($event)?),
            audit: route!(@audit $($audit)?),
            groups: route!(@groups $($groups)?),
            labels: route!(@labels $($labels)?),
            action: appwrite_core::action!($action),
        }
    };
    (@aliases) => { &[] };
    (@aliases $aliases:expr) => { $aliases };
    (@event) => { None };
    (@event $event:literal) => { Some($event) };
    (@audit) => { None };
    (@audit $audit:expr) => { $audit };
    (@groups) => { $crate::GROUPS };
    (@groups $groups:expr) => { $groups };
    (@labels) => { $crate::Labels::NONE };
    (@labels $labels:expr) => { $labels };
}

mod http;

impl Module for Account {
    fn name(&self) -> &'static str {
        "account"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}
