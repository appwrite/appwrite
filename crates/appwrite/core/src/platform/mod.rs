//! The Appwrite platform: modules, routes, shared state and the request
//! lifecycle (`Appwrite\Platform` + `app/controllers/general.php` +
//! `app/controllers/shared/api.php`).
//!
//! ## Extending CE (Appwrite Cloud)
//!
//! * register additional [`Module`]s (new services or replacements);
//! * implement [`Hooks`] to inject plan limits, extra password policies or
//!   per-request checks;
//! * build a binary that composes CE modules with Cloud modules.
//!
//! None of this requires changes to CE crates.

mod context;
mod hooks;
pub(crate) use hooks::init::router::Declined as HostDeclined;
mod layers;
mod lifecycle;
mod read_ahead;
mod state;
mod timelimit;

/// Which origins a project accepts. The realtime server checks the origin of an opening
/// connection with these, by the rules of a request, and has no request context to ask.
pub mod origin {
    pub use super::hooks::resources::hostnames::{
        Rule, allowed_hostnames, allowed_schemes, origin_domain, rule_document, rule_for,
    };
}
pub mod params;
pub mod pwned;

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;

use serde_json::{Map, Value};
use tower::{Service, ServiceBuilder};
use utopia_database::{Authorization, Database};
use utopia_http::{Compression, CompressionLayer, Method, Request, Response, Router};

pub use context::{AuditData, AuditEvent, CommitDeadline, Context, Emission, EventState, Mode, Store};
pub use hooks::resources::resource_token::ResourceToken;
pub const RESOURCE_TOKEN_MAX_AGE: i64 = hooks::resources::resource_token::RESOURCE_TOKEN_MAX_AGE;
pub use params::ActionContext;
pub use read_ahead::remember;
pub use state::{Backends, BootError, State};
pub use timelimit::Timelimit;

use crate::Result;
use crate::config::Config;
use crate::database::Project;
use crate::database::documents::{Team, User};
use crate::fallback::{Fallback, Lost};
use crate::queue::Broker;

/// Boxed future returned by actions.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// An HTTP action.
pub type Action = for<'a> fn(&'a mut Context) -> BoxFuture<'a, Result<Response>>;

/// A route's authenticated check before rate limiting.
pub type BeforeAbuse = for<'a> fn(&'a mut Context) -> BoxFuture<'a, Result<()>>;

/// A route's [`Labels::read_ahead`]: starts the cache loads its action will make, as far as
/// they can be told before the request is authenticated, with
/// [`Database::read_ahead_document`]. A guess that turns out wrong costs a load run alongside,
/// and the action reads as it would without it.
pub type ReadAheadFn = for<'a> fn(&'a ReadAhead<'a>) -> BoxFuture<'a, ()>;

/// What a [`ReadAheadFn`] reads ahead from: the project the request most likely acts in (the
/// copy kept in process, before its lookup confirms it), its database, and the route's
/// parameters.
pub struct ReadAhead<'a> {
    pub state: &'a State,
    pub project: &'a Project,
    pub db: &'a Database,
    pub authorization: &'a Arc<Authorization>,
    /// The route's path parameters.
    pub params: &'a [(String, Value)],
    /// The request's `scope` ([`crate::database::Databases::scope`]), for a database the route opens.
    pub scope: &'a str,
}

impl ReadAhead<'_> {
    /// Path parameter `key`, when it is a string.
    pub fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.as_str())
    }
}

/// A database failure an edition may answer with a type of its own ([`Hooks::database_failure`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseFailure {
    /// A database pool lent the request no connection in time.
    PoolExhausted,
    /// A commit was sent but its result could not be confirmed.
    CommitUnconfirmed,
    /// The connection to the database was refused or closed.
    Unreachable,
    /// The proxy in front of the database had no connection to it in time.
    ConnectionTimeout,
    /// The database gave up a write over a lock another writer held and rolled its transaction
    /// back.
    Contention,
}

/// Audit labels (`audits.event`, `audits.resource`).
#[derive(Debug, Clone, Copy)]
pub struct Audit {
    pub event: &'static str,
    pub resource: &'static str,
}

/// Only Rust handlers can enter the HTTP router. Every variant describes SDK operations.
#[derive(Clone, Copy)]
pub enum Serve {
    Php,
    /// PHP serves the route, and the Rust handler is complete: only a development process with
    /// [`crate::config::Config::ready_routes`] serves it.
    Ready(Action),
    Rust(Action),
}

impl Serve {
    /// The handler of [`crate::action!`] as one PHP still serves.
    #[doc(hidden)]
    pub const fn ready(self) -> Self {
        match self {
            Serve::Rust(action) => Serve::Ready(action),
            serve => serve,
        }
    }
}

/// A route and its labels (`Utopia\Platform\Action`). Declare it with [`crate::route!`].
///
/// ```compile_fail
/// use appwrite_core::platform::Route;
/// fn change_path(route: &mut Route) {
///     route.path = "/v1/other";
/// }
/// ```
#[derive(Clone)]
#[non_exhaustive]
pub struct Route {
    source: &'static str,
    method: Method,
    path: &'static str,
    /// `httpAlias()`: other paths that reach the route. The route keeps its
    /// own path (`$route->getPath()`) whichever one matched.
    aliases: &'static [&'static str],
    /// `getName()`.
    name: &'static str,
    /// SDK namespace (`users`), used for service toggles and onboarding.
    namespace: &'static str,
    /// SDK method name (`create`), used for onboarding and format filters.
    sdk_method: &'static str,
    /// Any-of scopes.
    scopes: &'static [&'static str],
    /// Event pattern (`users.[userId].update.name`).
    event: Option<&'static str>,
    audit: Option<Audit>,
    groups: &'static [Group],
    labels: Labels,
    action: Serve,
}

/// A route group (`groups()`): which init and shutdown hooks wrap the route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// `api`: authentication, scopes, abuse and events.
    Api,
    General,
    /// `auth`: the project's authentication methods apply.
    Auth,
    /// `session`: the route creates a session.
    Session,
    /// `mfa`: the route may run before the session has its factors.
    Mfa,
    /// `mfaProtected`: the route needs a recent MFA challenge.
    MfaProtected,
    /// `recentSession`: the route needs a recently created session.
    RecentSession,
    /// `organization`: the route acts on the organization of the request.
    Organization,
    /// `database`, a project service the console has none of.
    Database,
    /// Database schema operations.
    Schema,
    /// `functions`, a project service the console has none of.
    Functions,
    /// `sites`, a project service the console has none of.
    Sites,
    /// `messaging`, a project service the console has none of.
    Messaging,
    Account,
    Advisor,
    Alerts,
    Avatars,
    Escalations,
    GraphQL,
    Health,
    Locale,
    Migrations,
    Notifications,
    /// `mock`: the routes the e2e suites stand in for third parties with, served in development
    /// only.
    Mock,
    Presences,
    Project,
    Projects,
    Proxy,
    Reviews,
    /// `s3`: the S3 compatibility gateway (SigV4 auth, XML errors, no `api` hooks).
    S3,
    Storage,
    Teams,
    Token,
    Tokens,
    Usage,
    Vcs,
    Videos,
    Webhooks,
    /// `transactions`: the databases' transactions.
    Transactions,
    Users,
}

/// `auth.type`: the authentication method a route uses
/// (`app/config/auth.php`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authentication {
    /// `email-password`
    EmailPassword,
    /// `magic-url`
    MagicUrl,
    Anonymous,
    Phone,
    Invites,
    Jwt,
    /// `email-otp`
    EmailOtp,
    Passkey,
    Qr,
    /// A directory of the project's, in an edition that reads one.
    Ldap,
}

/// `impersonation`: what an impersonator may do through the route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Impersonation {
    /// `allow`: write through an account route.
    Allow,
    /// `deny`: nothing, on any method.
    Deny,
}

/// The labels the generic hooks read.
#[derive(Debug, Clone, Copy)]
pub struct Labels {
    /// Typed action inputs and SDK response declarations.
    pub contract: Option<&'static params::Contract>,
    /// `abuse`: the route's rate limits, each counted on its own.
    pub abuse: &'static [Limit],
    /// `auth.type`: the authentication method the route uses.
    pub authentication: Option<Authentication>,
    /// `session.allowActive`: the route may create a session for a caller
    /// who has one.
    pub session_allow_active: bool,
    /// `impersonation`: `None` refuses an impersonator's account writes
    /// only.
    pub impersonation: Option<Impersonation>,
    /// `adminMode` = `allow`: a console user in admin mode on a project may call this account
    /// write; without it, the write is refused.
    pub admin_mode: bool,
    /// `error`: errors render the HTML error page for non-SDK requests
    /// (`app/views/general/error.phtml`).
    pub error_page: bool,
    /// `origin` = `*`: any origin may call the route.
    pub any_origin: bool,
    /// `cache`: a successful payload is written to the project's file cache.
    pub cache: bool,
    /// `cache.resource`: the `cache` entry's resource template
    /// (`file/{request.fileId}`), empty for none.
    pub cache_resource: &'static str,
    /// `cache.resourceType`: the `cache` entry's resource type template
    /// (`bucket/{request.bucketId}`), empty for none.
    pub cache_resource_type: &'static str,
    /// `cache.params`: the params that key the entry, `None` for all.
    pub cache_params: Option<&'static [&'static str]>,
    /// `cache.negotiate`: params that, set to `auto`, are picked from the
    /// `Accept` header: `(param, [(value, MIME type)])` in preference order.
    pub cache_negotiate: &'static [(&'static str, &'static [(&'static str, &'static str)])],
    /// Rust only: a shadow process may run the route's writes as a dry run
    /// ([`crate::shadow::DryRun`]). Every write the action and its shutdown work make must go
    /// through the request's project database, the cache or the publishers.
    pub dry_run: bool,
    /// Rust only: the refusals a live process answers on the route are logged
    /// ([`crate::telemetry::log_refused`]).
    pub log_refusals: bool,
    /// `audits.data`: the `method` every audit of the route carries, empty for none. An action
    /// that sets one of its own wins.
    pub audit_method: &'static str,
    /// `resourceType`: the kind of project resource the route acts on (`databases`), whose
    /// `:<kind>Id` path param names it; `None` for the project itself. An edition's resource
    /// blocks read it.
    pub resource_type: Option<&'static str>,
    /// `services`: the other services whose switches the route respects besides its namespace's,
    /// as team photos (`avatars`) do Teams'.
    pub services: &'static [&'static str],
    /// `usage.resource`: the resource the route's usage counts against, as a path template
    /// (`bucket/{request.bucketId}/file/{request.fileId}`), empty for none. Read only when the
    /// edition's [`Hooks::usage_resource_path`] says so.
    pub usage_resource: &'static str,
    /// Rust only: the cache loads the route's action makes that can be started while the
    /// request is authenticated ([`ReadAhead`]); `None` for none.
    pub read_ahead: Option<ReadAheadFn>,
    /// Decline a path PHP owns before applying this route's authentication and scopes.
    pub before_auth: Option<fn(&mut Context) -> Result<()>>,
    /// Decline requests that need the resolved project and caller before taking a rate-limit hit.
    pub before_abuse: Option<BeforeAbuse>,
}

impl Labels {
    /// PHP's defaults for a route that sets none of them.
    pub const NONE: Labels = Labels {
        contract: None,
        abuse: &[],
        authentication: None,
        session_allow_active: false,
        impersonation: None,
        admin_mode: false,
        error_page: false,
        any_origin: false,
        cache: false,
        cache_resource: "",
        cache_resource_type: "",
        cache_params: None,
        cache_negotiate: &[],
        dry_run: false,
        log_refusals: false,
        audit_method: "",
        resource_type: None,
        services: &[],
        usage_resource: "",
        read_ahead: None,
        before_auth: None,
        before_abuse: None,
    };
}

/// One rate limit a route declares in its `abuse` label (PHP:
/// `Appwrite\Abuse\Limit`): what the count is kept per, how many hits it
/// may take in a window, what counts as a hit, and who it counts for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// The parts the count is kept per.
    pub by: &'static [Part],
    /// Hits per window.
    pub limit: i64,
    /// The window, in seconds.
    pub seconds: i64,
    /// Only failed requests count: each reserves its hit on arrival and a
    /// request that does not fail gives it back.
    pub failures: bool,
    /// Counts for trusted callers (keys, privileged users) too.
    pub everyone: bool,
    /// Only successful requests count: the limit is read on arrival and a
    /// request that succeeds takes its hit after the action.
    pub successes: bool,
}

impl Limit {
    /// `Limit::attempts($by, $limit, $seconds)`: every request counts.
    pub const fn attempts(by: &'static [Part], limit: i64, seconds: i64) -> Limit {
        Limit { by, limit, seconds, failures: false, everyone: false, successes: false }
    }

    /// `Limit::successes($by, $limit, $seconds)`: only successful requests count.
    pub const fn successes(by: &'static [Part], limit: i64, seconds: i64) -> Limit {
        Limit { by, limit, seconds, failures: false, everyone: false, successes: true }
    }

    /// `Limit::failures($by, $limit, $seconds)`: only failed requests count.
    pub const fn failures(by: &'static [Part], limit: i64, seconds: i64) -> Limit {
        Limit { by, limit, seconds, failures: true, everyone: false, successes: false }
    }

    /// `everyone: true`: the limit counts for trusted callers too.
    pub const fn everyone(self) -> Limit {
        Limit { everyone: true, ..self }
    }

    /// `Limit::counts($trusted)`.
    pub fn counts(&self, trusted: bool) -> bool {
        !trusted || self.everyone
    }

    /// `Limit::key($values)`: `part:value` for each part, comma-separated; a
    /// part the request does not carry is empty. A part naming several
    /// params (`param.tokenId|userId`) is kept per the first of them the
    /// request carries, so a value counts once under either name
    /// (`Limit::value()`).
    pub fn key(&self, values: &[(String, String)]) -> String {
        let find = |key: &str| values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        self.by
            .iter()
            .map(|part| {
                let value = match part {
                    Part::Param(names) => names
                        .split('|')
                        .find_map(|name| find(&format!("param.{name}")).filter(|v| !v.is_empty()))
                        .unwrap_or(""),
                    _ => find(&part.to_string()).unwrap_or(""),
                };
                format!("{part}:{value}")
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// What an abuse count is kept per (PHP: `Limit::PARTS`, or `param.<name>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    ProjectId,
    UserId,
    UserAgent,
    Ip,
    Url,
    Method,
    ChunkId,
    /// `param.<name>`: a request or path parameter.
    Param(&'static str),
}

impl std::fmt::Display for Part {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Part::ProjectId => formatter.write_str("projectId"),
            Part::UserId => formatter.write_str("userId"),
            Part::UserAgent => formatter.write_str("userAgent"),
            Part::Ip => formatter.write_str("ip"),
            Part::Url => formatter.write_str("url"),
            Part::Method => formatter.write_str("method"),
            Part::ChunkId => formatter.write_str("chunkId"),
            Part::Param(name) => write!(formatter, "param.{name}"),
        }
    }
}

impl Route {
    // An exported macro expands in the caller's crate, so its const constructor must be public.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub const fn __from_macro(
        source: &'static str,
        method: Method,
        path: &'static str,
        aliases: &'static [&'static str],
        name: &'static str,
        namespace: &'static str,
        sdk_method: &'static str,
        scopes: &'static [&'static str],
        event: Option<&'static str>,
        audit: Option<Audit>,
        groups: &'static [Group],
        labels: Labels,
        action: Serve,
    ) -> Self {
        Self {
            source,
            method,
            path,
            aliases,
            name,
            namespace,
            sdk_method,
            scopes,
            event,
            audit,
            groups,
            labels,
            action,
        }
    }

    pub const fn source(&self) -> &'static str {
        self.source
    }

    pub const fn method(&self) -> &Method {
        &self.method
    }

    pub const fn path(&self) -> &'static str {
        self.path
    }

    pub const fn aliases(&self) -> &'static [&'static str] {
        self.aliases
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub const fn namespace(&self) -> &'static str {
        self.namespace
    }

    pub const fn sdk_method(&self) -> &'static str {
        self.sdk_method
    }

    pub const fn scopes(&self) -> &'static [&'static str] {
        self.scopes
    }

    pub const fn event(&self) -> Option<&'static str> {
        self.event
    }

    pub const fn audit(&self) -> Option<Audit> {
        self.audit
    }

    pub const fn groups(&self) -> &'static [Group] {
        self.groups
    }

    pub const fn labels(&self) -> &Labels {
        &self.labels
    }

    pub const fn action(&self) -> Serve {
        self.action
    }

    pub fn is_rust(&self) -> bool {
        matches!(self.action, Serve::Rust(_))
    }

    /// Whether the route has a Rust handler while PHP serves it ([`Serve::Ready`]).
    pub fn is_ready(&self) -> bool {
        matches!(self.action, Serve::Ready(_))
    }

    /// Reuse a route in an edition that still serves it through PHP outside development.
    pub fn into_ready(mut self) -> Self {
        self.action = self.action.ready();
        self
    }

    /// Let an edition serve a route whose Rust action is already ready.
    pub fn into_rust(mut self) -> Self {
        if let Serve::Ready(action) = self.action {
            self.action = Serve::Rust(action);
        }
        self
    }

    pub fn has_group(&self, group: Group) -> bool {
        self.groups.contains(&group)
    }
}

/// Wraps an `async fn(&mut Context) -> Result<Response>` into an [`Action`].
#[macro_export]
macro_rules! action {
    ($f:path, $params:ident) => {{
        fn __action(
            context: &mut $crate::platform::Context,
        ) -> $crate::platform::BoxFuture<'_, $crate::Result<$crate::platform::Reply>> {
            Box::pin(async move {
                let params = $params::read(context)?;
                $f(&mut $crate::platform::ActionContext::new(context), params).await
            })
        }
        $crate::platform::Serve::Rust(__action)
    }};
    ($f:path) => {{
        fn __action(
            context: &mut $crate::platform::Context,
        ) -> $crate::platform::BoxFuture<'_, $crate::Result<$crate::platform::Reply>> {
            Box::pin($f(context))
        }
        $crate::platform::Serve::Rust(__action)
    }};
}

/// A [`Route`] of a service's route table. `aliases`, `event` and `audit` are optional: a
/// route without them has no alias, no event and no audit, as PHP's `Action` defaults. Each
/// service wraps this in its own `route!`, which fixes its namespace, groups and labels.
#[macro_export]
macro_rules! route {
    (
        $method:expr, $path:expr,
        namespace: $namespace:expr,
        $(aliases: $aliases:expr,)?
        name: $name:expr,
        sdk: $sdk:expr,
        scopes: $scopes:expr,
        $(event: $event:expr,)?
        $(audit: $audit:expr,)?
        groups: $groups:expr,
        labels: $labels:expr,
        $(summary: $summary:expr,
          description: $description:expr,
          $(group: $group:expr,)?
          auth: $auth:expr,
          $(preview_only: $preview_only:expr,)?
          $(preview_only_platforms: $preview_only_platforms:expr,)?
          $(method_type: $method_type:expr,)?
          $(content_type: $content_type:expr,)?
          params: $params:ident,
          responses: $responses:expr,
          $(request_examples: $examples:expr,)?
          $(sdk_options: $options:expr,)?
          $(public: $public:literal,)?
          $(sdk_current: $sdk_current:expr,)?
          $(sdk_aliases: $sdk_aliases:expr,)?)?
        $(serve: $serve:ident $(($handler:path))? $(,)?)?
        $(action: $action:path $(,)?)?
    ) => {
        $crate::platform::Route::__from_macro(
            ::core::file!(),
            $method,
            $path,
            $crate::route!(@or [&[]] $($aliases)?),
            $name,
            $namespace,
            $sdk,
            $scopes,
            $crate::route!(@or [None] $($event)?),
            $crate::route!(@or [None] $($audit)?),
            $groups,
            $crate::platform::Labels {
                $(contract: Some(&$crate::platform::params::Contract {
                    summary: $summary, description: $description, group: $crate::route!(@or [None] $(Some($group))?), auth: $auth,
                    preview_only: $crate::route!(@or [false] $($preview_only)?),
                    preview_only_platforms: $crate::route!(@or [&[]] $($preview_only_platforms)?),
                    method_type: $crate::route!(@or [None] $(Some($method_type))?),
                    content_type: $crate::route!(@or [None] $(Some($content_type))?),
                    params: $params::FIELDS, responses: $responses,
                    request_examples: $crate::route!(@or [None] $(Some(|| $examples))?),
                    options: $crate::route!(@or [$crate::platform::params::SdkOptions::Default] $($options)?),
                    public: $crate::route!(@or [true] $($public)?),
                    sdk_current: $crate::route!(@or [None] $(Some($sdk_current))?),
                    sdk_aliases: $crate::route!(@or [None] $(Some($sdk_aliases))?),
                }),)?
                ..$labels
            },
            $crate::route!(@handler [$($params)?] $(serve: $serve $(($handler))?)? $(action: $action)?),
        )
    };
    (@handler [$params:ident] serve: Php $(,)?) => { $crate::platform::Serve::Php };
    (@handler [$($params:ident)?] serve: Ready($action:path) $(,)?) => {
        $crate::action!($action $(, $params)?).ready()
    };
    (@handler [$($params:ident)?] serve: Rust($action:path) $(,)?) => { $crate::action!($action $(, $params)?) };
    (@handler [$($params:ident)?] action: $action:path $(,)?) => { $crate::action!($action $(, $params)?) };
    // The declared params document the route; its action reads them from the raw context.
    (@handler [$params:ident] serve: Raw($action:path) $(,)?) => { $crate::action!($action) };
    (@or [$default:expr]) => { $default };
    (@or [$default:expr] $value:expr) => { $value };
}

/// Response type returned by actions.
pub type Reply = Response;

/// A service module (`Utopia\Platform\Module`).
pub trait Module: Send + Sync {
    fn name(&self) -> &'static str;
    fn routes(&self) -> Vec<Route>;

    fn rust_routes(&self) -> std::vec::IntoIter<Route> {
        let mut routes = self.routes();
        routes.retain(Route::is_rust);
        routes.into_iter()
    }
}

/// Inputs available to an edition after project resolution and before authentication.
/// A refusal here takes precedence over subsequent authentication and route checks.
pub struct ProjectPhase<'a> {
    pub request: &'a Request,
    pub route: &'a Route,
    pub region: &'a str,
    /// Credentials for an edition's alternate geo resolver.
    pub geo_secret: Option<&'a str>,
    /// The geo resolver to use for this request once the project selects it.
    pub geo: &'a mut Option<Arc<crate::geo::Geo>>,
    pub platform_db: &'a Database,
    pub extensions: &'a mut http::Extensions,
    projects: &'a crate::database::project::ProjectStore,
    project: &'a mut Arc<Project>,
    found: &'a mut bool,
}

impl ProjectPhase<'_> {
    /// The project to serve. Its edition-specific attributes are in [`Project::document`],
    /// which is empty for both the console and an unknown project.
    pub fn project(&self) -> &Project {
        self.project
    }

    /// Whether the project to serve exists, including the console.
    pub fn project_found(&self) -> bool {
        *self.found
    }

    /// Resolve another project through the same platform store as the named project.
    pub async fn lookup_project(&self, id: &str) -> Result<Option<Arc<Project>>> {
        self.projects.get(self.platform_db, id).await
    }

    /// Serve this project for the rest of the request. Mode and key checks retain the named ID.
    pub fn serve_project(&mut self, project: Arc<Project>) {
        *self.project = project;
        *self.found = true;
    }

    /// Serve no project for the rest of the request, as for an ID no project has (PHP's empty
    /// `project`): the named project's users and keys open nothing.
    pub fn serve_unknown(&mut self) {
        *self.project = Arc::new(Project::empty());
        *self.found = false;
    }
}

/// The most subscriptions, channels and queries one Realtime connection may hold.
#[derive(Clone, Copy)]
pub struct RealtimeLimits {
    pub subscriptions: usize,
    pub channels: usize,
    pub queries: usize,
}

/// The names a project's clients address it by (PHP: the `Project` document's `getSessionKey()`,
/// `getDeviceKey()` and `getCallbackScheme()`), as [`Hooks::project_names`] gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectNames {
    /// The session cookie, which is also the session's key in `X-Fallback-Cookies`; the legacy
    /// cookie is this name with `_legacy` appended.
    pub session: String,
    /// The account switching device cookie, read as the session cookie is.
    pub device: String,
    /// The URL scheme a native app's OAuth2 callback and origin use.
    pub callback_scheme: String,
}

impl ProjectNames {
    /// CE's names for the project `id`: `a_session_<id>`, `a_device_<id>` and
    /// `appwrite-callback-<id>`.
    pub fn of(id: &str) -> Self {
        Self {
            session: format!("a_session_{id}"),
            device: format!("a_device_{id}"),
            callback_scheme: format!("appwrite-callback-{id}"),
        }
    }
}

/// Extends a rendered response using its stored row. Prepared once per request.
pub type ModelExtension = Box<dyn Fn(&utopia_database::Document, &mut Map<String, Value>) + Send + Sync>;

/// What an edition's monitors can watch besides `app/config/alerts.json`, listed after it.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlertRegistry {
    /// Each resource type and the project collection its resources are stored in, `None` when it
    /// has none.
    pub resources: &'static [(&'static str, Option<&'static str>)],
    /// Each metric and the resource types it is recorded for.
    pub metrics: &'static [(&'static str, &'static [&'static str])],
    /// Organization roles monitors and escalation steps may notify.
    pub roles: &'static [&'static str],
}

/// An additional project policy. The platform supplies the ID separately from its settings.
pub struct ProjectPolicy {
    pub id: &'static str,
    pub settings: fn(&Project) -> Map<String, Value>,
}

/// Extension points for editions built on top of CE (e.g. Appwrite Cloud).
///
/// All methods have CE defaults. Hooks are called a handful of times per
/// request at most, so dynamic dispatch is negligible.
pub trait Hooks: Send + Sync + 'static {
    /// Built once for the ordinary rate limits when Redis is configured.
    /// CE uses Redis directly.
    fn timelimit_breaker(&self) -> Option<utopia_circuit_breaker::CircuitBreaker> {
        None
    }

    /// Plan flags for the request's project (`$plan`); `None` means no plan restrictions. A
    /// hook that resolves the plan keeps it in [`Context::extensions`] from [`Hooks::project`]:
    /// CE's own hooks read it before [`Hooks::init`] runs.
    fn plan(&self, _context: &Context) -> Option<Map<String, Value>> {
        None
    }

    /// Apply the project's plan when a WebSocket opens outside the HTTP request lifecycle.
    fn realtime_limits<'a>(
        &'a self,
        _project: &'a Project,
        defaults: RealtimeLimits,
    ) -> BoxFuture<'a, Result<RealtimeLimits>> {
        Box::pin(async move { Ok(defaults) })
    }

    /// Fields the edition adds to a Realtime greeting or authentication reply.
    /// These connections have no HTTP request context.
    fn realtime_account<'a>(
        &'a self,
        _state: &'a State,
        _project: &'a Project,
        _user: &'a User,
    ) -> BoxFuture<'a, Result<crate::response::Extension>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// `passwordValidator` hook, called before storing a plaintext password.
    fn password_validator<'a>(
        &'a self,
        _context: &'a Context,
        _password: &'a str,
        _user: Option<&'a User>,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// The attributes an edition's `session` model adds after CE's for this request, each
    /// rendered as the session document holds it (`null` when unset). Cloud renders
    /// `MODEL_CLOUD_SESSION`, a session's geo detail, on the console and on projects with the
    /// premium geo add-on; it resolves which in [`Hooks::project`]. None by default.
    fn session_attributes(&self, _context: &Context) -> &'static [&'static str] {
        &[]
    }

    /// The attributes an edition's `team` model adds after CE's, each rendered as the team
    /// document holds it or as its default. Cloud's `Team` model adds `ssoRequired`
    /// (default `false`). None by default.
    fn team_attributes(&self, _context: &Context) -> &'static [crate::response::ModelAttribute] {
        &[]
    }

    /// The attributes an edition's `team` model renders after CE's for `team`, in order, in
    /// place of [`Hooks::team_attributes`]: a model whose values are computed from the team, as
    /// Cloud renders the console's teams as organizations (`Organization`). `None`, the
    /// default, renders [`Hooks::team_attributes`].
    fn team_model(&self, _context: &Context, _team: &Team) -> Option<crate::response::Extension> {
        None
    }

    /// Changes the `project` model's answer for `row` to the edition's. Cloud adds its LDAP, OAuth2 server
    /// and billing fields, and names an environment by the project it belongs to.
    fn project_model(&self, _context: &Context, _row: &utopia_database::Document, _answer: &mut Map<String, Value>) {}

    /// The resources, metrics and roles monitor and escalation writes accept besides CE's. PHP: what an edition's
    /// `app/config/alerts.php` adds.
    fn alert_registry(&self) -> AlertRegistry {
        AlertRegistry::default()
    }

    /// Prepared for monitor list, get and usage create/update before any write. The returned
    /// function runs after response format conversion, on answers only, not event payloads.
    fn monitor_model(&self, _context: &Context) -> Result<Option<ModelExtension>> {
        Ok(None)
    }

    /// Extends alert list and get answers after response format conversion.
    fn alert_model(&self, _context: &Context) -> Result<Option<ModelExtension>> {
        Ok(None)
    }

    /// Additional schedule resource type, backing collection and missing resource error.
    fn schedule_resource(&self) -> Option<(&'static str, &'static str, crate::ErrorType)> {
        None
    }

    /// Extra policies for validation, list and get. Built-in IDs take precedence.
    fn policies(&self) -> &'static [ProjectPolicy] {
        &[]
    }

    /// Adds what a project of the edition can switch on and off besides CE's.
    fn switches(&self, _switches: &mut crate::switches::Switches) {}

    /// The attributes an edition's `account` model renders after CE's for `user`, in order.
    /// Cloud's console account (`consoleAccount`) adds the user's payment methods, which it
    /// reads. None by default.
    fn account_model<'a>(
        &'a self,
        _context: &'a Context,
        _user: &'a User,
    ) -> BoxFuture<'a, Result<crate::response::Extension>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Runs once the request's project is resolved, before the mode, the user, the key and
    /// every other `api` hook: the init hooks an edition registers ahead of CE's `general.php`
    /// (Cloud's region and resource blocks), whose refusal wins over CE's.
    /// It may serve another project in place of the one named with [`ProjectPhase::serve_project`] (Cloud's
    /// environments): the user, the key and the action then act in it, while the mode and the
    /// key's project check still compare the request against the project it named.
    fn project<'a>(&'a self, _phase: ProjectPhase<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// Whether this route uses the platform database for its acting project.
    /// Explicit lookups of another project's database are independent of this choice.
    fn use_platform_database(&self, _route: &Route, _project: &Project, _region: &str) -> bool {
        false
    }

    /// Whether to start speculative loads from the project's own database before project resolution.
    fn project_read_ahead(&self, _project: &Project, _region: &str) -> bool {
        true
    }

    /// Starts the cache loads [`Hooks::project`] and [`Hooks::init`] will make from the platform
    /// database, with [`Database::read_ahead_document`], so that they share the round trip of the
    /// project's lookup. `project` is the copy the process kept from an earlier request, which
    /// that lookup confirms or replaces. It only starts loads: a guess that turns out wrong costs
    /// a load run alongside, and the hooks read as they would without it. It must not wait on
    /// anything itself: the request, and the loads of the project's own database, wait for it to
    /// return. It isn't called for the console, a project this process hasn't served yet, or a
    /// shadow's dry run. Nothing by default.
    fn read_ahead<'a>(&'a self, _project: &'a Project, _platform_db: &'a Database) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    /// An edition's own credentials, resolved at each [`Credential`] step of CE's `mode`, `user`
    /// and `apiKey` resources (Cloud's OAuth2 access tokens and app keys). A key the
    /// [`Credential::Key`] step leaves in [`Context::key`] replaces CE's.
    fn credentials<'a>(&'a self, _context: &'a mut Context, _step: Credential) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// The `$id` of the organization a console route acts on, when the edition names it other than
    /// CE does (in the path, or a param of its own): its keys authenticate and its members' roles
    /// apply. An empty ID is no organization. `None`, the default, resolves CE's.
    fn organization(&self, _context: &Context) -> Option<String> {
        None
    }

    /// The names `project`'s clients address it by: its session cookie, its device cookie and
    /// its callback scheme. CE's are [`ProjectNames::of`] the project's ID. An edition that
    /// serves a project under another one's ID (Cloud's environments, whose own ID is internal)
    /// names it by the IDs its clients send. `project` is the served project, or the console
    /// where PHP reads the console's names (the session cookie in admin mode).
    fn project_names(&self, project: &Project) -> ProjectNames {
        ProjectNames::of(&project.id)
    }

    /// Whether the `user` resource reads the session cookie (CE always does).
    fn session_cookie(&self, _context: &Context) -> bool {
        true
    }

    /// Whether a bearer credential the edition resolved authenticates the request: any URL
    /// passes the origin check, and an origin no platform allows reads the response without
    /// credentials (Cloud's `originValidator` and `cors`).
    fn bearer(&self, _context: &Context) -> bool {
        false
    }

    /// Whether `route` echoes any CORS origin with credentials disabled
    /// (Cloud's `origin: '*'` override in `app/init/resources/request.php`).
    fn permissive_origin(&self, _route: &Route) -> bool {
        false
    }

    /// The platform's own hostnames (`$platform['hostnames']`, `app/config/platform.php`), in place
    /// of CE's (`_APP_DOMAIN`, `_APP_CONSOLE_DOMAIN`, `_APP_MIGRATION_HOST`) when the edition
    /// configures its own: every project allows them as origins, and they get no certificate.
    fn platform_hostnames(&self) -> Option<Vec<String>> {
        None
    }

    /// The platform the request's mail is sent for (`$platform`), whose name, logo and links it
    /// carries, in place of CE's (`app/config/platform.php`).
    fn mail_platform(&self, _context: &Context) -> Option<Value> {
        None
    }

    /// Headers the edition appends to CE's CORS allow and expose lists (`app/config/cors.php`).
    fn cors(&self) -> crate::network::CorsAdditions {
        crate::network::CorsAdditions::default()
    }

    /// The label of a role CE does not have (`roles.php`'s `label`), for the scope error.
    fn role_label(&self, _role: &str) -> Option<&'static str> {
        None
    }

    /// Whether a role CE does not have is privileged (`User::isPrivileged` of the edition's
    /// user document): its holder sees sensitive fields and bypasses abuse limits and
    /// service toggles as CE's owner, developer and admin do.
    fn privileged_role(&self, _role: &str) -> bool {
        false
    }

    /// The attributes an edition's `function` model adds after CE's, each rendered as the
    /// function document holds it or as its default. Cloud's `Func` model adds `emailEnabled`
    /// (default `false`). None by default.
    fn function_attributes(&self, _context: &Context) -> &'static [crate::response::ModelAttribute] {
        &[]
    }

    /// The attributes an edition's `key` model adds after CE's to a project key, each rendered as
    /// the key document holds it or as its default. Cloud's `Key` model adds `guardrailIds`. None by
    /// default.
    fn key_attributes(&self, _context: &Context) -> &'static [crate::response::ModelAttribute] {
        &[]
    }

    /// The permissions of a function, a site, or a variable or repository link of either, for the
    /// project's `team` (`Permission::getPermissions()`), CE's list by default. Only these ask the
    /// hook: other resources with the same list in CE keep it in every edition.
    fn compute_permissions(&self, team: &str, project: &str) -> Vec<String> {
        crate::compute::permissions(team, project)
    }

    /// The function templates an edition offers besides CE's, in the form of
    /// `app/config/templates/function.json`. None by default.
    fn function_templates(&self) -> Vec<crate::compute::templates::FunctionTemplate> {
        Vec::new()
    }

    /// The attributes an edition's `site` model adds after CE's, each rendered as the site
    /// document holds it or as its default. Cloud's `Site` model adds `analyticsEnabled` and
    /// `analyticsPropertyId`. None by default.
    fn site_attributes(&self, _context: &Context) -> &'static [crate::response::ModelAttribute] {
        &[]
    }

    /// The attributes an edition's `proxyRule` model adds after CE's, each rendered as the rule
    /// document holds it or as its default. None by default.
    fn rule_attributes(&self, _context: &Context) -> &'static [crate::response::ModelAttribute] {
        &[]
    }

    /// The attributes an edition's rule list filters and orders on besides CE's. None by default.
    fn rule_filters(&self) -> &'static [crate::database::collections::Field] {
        &[]
    }

    /// The scopes a role grants (`roles.php`'s `scopes`), in place of CE's, when the edition has
    /// roles of its own: a session's `users` or `guests` role and a console member's team roles.
    fn role_scopes(&self, _role: &str) -> Option<Vec<String>> {
        None
    }

    /// Runs after authentication, before the action.
    fn init<'a>(&'a self, _context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// Runs once per handle opened by [`crate::database::Databases::project`], including
    /// background work and tenants on the project's server. The handle is configured and
    /// ready for listeners. Platform and dedicated databases have separate factories.
    fn project_handle(&self, _project: &Project, _db: &Database) -> Result<()> {
        Ok(())
    }

    /// Runs on the request's project database when it is first opened, after CE's listeners.
    /// Use [`Hooks::project_handle`] for listeners that also need to run outside a request.
    /// Not called for the console, whose database is the platform's.
    fn database(&self, _context: &Context, _db: &Database) -> Result<()> {
        Ok(())
    }

    /// Runs once a user is inserted, before its targets are made, for every route that creates one,
    /// sign-up and sign-in included: an edition that bounds the users a project holds
    /// (Cloud's environments hold 100, whatever their user-limit policy allows) counts them here
    /// and refuses. The edition removes the user it refuses: an error fails the request and leaves
    /// the document as it is. The count must be exact (read on the primary, after the insert's
    /// commit, as PHP's `Decorator` on `users` creates does), so that concurrent creations cannot
    /// pass the bound. Nothing by default.
    fn user_created<'a>(
        &'a self,
        _context: &'a Context,
        _db: &'a Database,
        _user: &'a utopia_database::Document,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// The listeners of the event bus, in the order they run, made once at boot
    /// (`app/listeners.php`). An edition's list takes CE's from [`crate::bus::listeners`],
    /// without the listeners it replaces, and adds its own after them.
    fn listeners(&self) -> Vec<Box<dyn crate::bus::Listener>> {
        crate::bus::listeners()
    }

    /// Sends a verified webhook this region has nothing to do for to the edition's other regions
    /// (PHP: `preprocessEvent()`), without waiting for them. `false`, with nothing sent, has PHP
    /// serve the webhook and send the copies. An edition with several regions must override this.
    fn forward_webhook<'a>(&'a self, _context: &'a mut Context) -> BoxFuture<'a, bool> {
        Box::pin(async { true })
    }

    /// Self-hosted installations allow one console organization.
    fn single_organization(&self) -> bool {
        true
    }

    /// Editions may protect a membership that owns a billing resource.
    fn validate_membership_delete<'a>(
        &'a self,
        _db: &'a Database,
        _team: &'a Team,
        _profile: &'a User,
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// Runs once the action of an `api` request succeeded, before its response is sent, which it may
    /// add headers and cookies to: `context.user` is the one the action set. The client waits for it,
    /// so it does nothing unless the request needs it. It cannot fail the request, whose writes are
    /// made. Not called for a failed request, a response a hook sent or in shadow mode. Nothing by
    /// default.
    fn responding<'a>(&'a self, _context: &'a Context, _response: &'a mut Response) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    /// What [`Hooks::shutdown`] needs of a successful `api` request beyond [`Finished`], taken while
    /// its context exists: `context.user` is the one the action set. Keep small owned values, not
    /// the context. Not called for a failed request or in shadow mode, which run no such hook.
    fn finishing(&self, _context: &Context) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        None
    }

    /// Runs after a successful `api` request's shutdown work, in the same background task: the
    /// `shutdown` hooks an edition registers for its groups. Never called in shadow mode, which
    /// has no shutdown work.
    fn shutdown<'a>(&'a self, _request: &'a Finished) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    /// Runs for each slow answer of this process ([`crate::telemetry::slow`]), a failed one too,
    /// before it is sent: an edition starts a task for what takes time. Not called for a request
    /// declined for PHP, one without a project, or in shadow mode.
    fn slow_answer(&self, _answer: SlowAnswer) {}

    /// Runs for each request of this process once it is answered, or dropped by its client before
    /// that, with the time its database connections were held. It runs before the answer is sent,
    /// so it only takes note, and what tasks of the request do later is not in it. Not called for a
    /// request PHP served or in shadow mode, but for one dropped while PHP still had it.
    fn answered(&self, _answered: &Answered<'_>) {}

    /// What to record of an `api` request once its answer is known, a failed one too, taken while
    /// its context exists: keep small owned values, not the context. Called on every request, so it
    /// does nothing for a route the edition does not measure. Not called for a declined request, which
    /// PHP serves and measures, or in shadow mode. Nothing by default.
    fn measure(&self, _context: &Context) -> Option<Measure> {
        None
    }

    /// Edits a request's usage message before it is published: `message` is
    /// `{project, metrics, reduce}` as CE builds it, for `project`, and `query` is the request's
    /// raw query string. Cloud adds what its usage hooks and `Event\Message\Usage` add.
    fn usage(&self, _project: &Project, _query: &str, _message: &mut Value) {}

    /// Edits the usage message of an execution that ran within the request `context` serves,
    /// before it is published: `{project, metrics, reduce}` as CE builds it for `event`. Cloud
    /// adds what its `Usage` listener and `Event\Message\Usage` add: the run's request, the client,
    /// the region, the team and the time.
    fn execution_usage<'a>(
        &'a self,
        _context: &'a Context,
        _event: &'a crate::bus::events::ExecutionCompleted,
        _message: &'a mut Value,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    /// Whether a route's `usage.resource` label names the resource of its usage metrics, as
    /// Cloud's usage hook makes it (`app/controllers/general.php`): the label, rendered over
    /// the route's params and the response, is each metric's `resourcePath`, and the metrics
    /// keep the resource the action last set (none, or the database a document read names)
    /// instead of the project's. CE's PHP never reads the label.
    fn usage_resource_path(&self) -> bool {
        false
    }

    /// Opens a database of the project for its collections (`getDatabasesDB`), with its
    /// `databases` document, where the edition keeps it on a server of its own: `Some` with the
    /// database the edition opened ([`crate::database::Databases::dedicated`]), `None` to open
    /// it as server-ce does ([`crate::database::Databases::tenant`]). An edition refuses a
    /// database it cannot open.
    fn databases_db<'a>(
        &'a self,
        _context: &'a mut Context,
        _database: &'a utopia_database::Document,
    ) -> BoxFuture<'a, Result<Option<Database>>> {
        Box::pin(async { Ok(None) })
    }

    /// Runs before an action writes to the database of a project the request names itself
    /// ([`Context::project_db`]), which no step of the request's own project covers: Cloud leaves
    /// the write to PHP while that project moves databases. Nothing by default.
    fn project_write<'a>(&'a self, _context: &'a mut Context, _project: &'a Project) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// The databases of `product` (a database's `type`) as an edition's `database` model renders
    /// them, one for each of `documents` in their order, for the routes that read databases. `db`
    /// is the handle that read them. `None`, the default, renders CE's model, which an edition with
    /// a model of its own never answers with: the route then stays with PHP. An edition that cannot
    /// read what its model needs fails the request.
    fn database_models<'a>(
        &'a self,
        _context: &'a Context,
        _db: &'a Database,
        _product: &'a str,
        _documents: &'a [utopia_database::Document],
    ) -> BoxFuture<'a, Result<Option<Vec<crate::response::rules::Content>>>> {
        Box::pin(async { Ok(None) })
    }

    /// Runs after a file upload completes (`createFile`), before the response is sent:
    /// Cloud queues a threat scan (`v1-threats`) with the completed file document (including
    /// `$sequence`, which the response model omits). Nothing by default.
    fn file_created(&self, _context: &mut Context, _file: &utopia_database::Document) {}

    /// Runs after a list of a database's documents was read, before the response is sent
    /// (`XList::afterQuery()`, where Cloud logs slow queries). It must not fail the request.
    fn after_query(&self, _context: &Context, _query: &ListedQuery<'_>) {}

    /// Runs when the database stopped the read of a list of a database's documents at its time
    /// limit, before the 408 is sent (`DatabaseQueryTimeout`, where Cloud logs query timeouts). It is
    /// not called for a list refused before it ran, or that failed before its queries were read. It
    /// must not fail the request. Nothing by default.
    fn query_timeout(&self, _context: &Context, _query: &TimedOutQuery<'_>) {}

    /// The broker jobs are published to, made once at boot. `None` is CE's: the Redis queues
    /// of `_APP_CONNECTIONS_QUEUE` (or `_APP_REDIS_*`), and no jobs when that is another
    /// broker. Shadow mode refuses every job before it reaches the broker returned here.
    fn broker<'a>(
        &'a self,
        _config: &'a Config,
    ) -> BoxFuture<'a, std::result::Result<Option<Arc<dyn Broker>>, BootError>> {
        Box::pin(async { Ok(None) })
    }

    /// The hooks added to every platform database (`dbForPlatform`), after CE's, made once at
    /// boot with the publisher the process queues jobs through. CE adds none.
    fn platform_hooks(
        &self,
        _config: &Config,
        _publisher: &crate::queue::Publisher,
    ) -> Vec<utopia_database::database::Hook> {
        Vec::new()
    }

    /// The platform database's cache writer timeout, in seconds: how long a cache writer that
    /// has not finished blocks the cache of the documents it writes before it is treated as
    /// abandoned (`setCacheWriterTimeout()` in an edition's `Factory::platform()`). `None` is
    /// CE's: the library's default, [`utopia_database::cache::Scope::WRITER_TIMEOUT`].
    fn platform_cache_writer_timeout(&self) -> Option<i64> {
        None
    }

    /// The type a request that ended in `failure` ([`crate::Error::database_failure`]) is
    /// answered with, for an edition with types of its own (Cloud's `Pool` throws
    /// `database_unavailable`, 503, for `Failure::isPoolExhaustion()`, and
    /// `database_outcome_unknown` once the request applied a write). `may_have_applied` is
    /// whether an earlier write or transaction of the request may be stored
    /// ([`utopia_database::adapter::pool::may_have_applied`]), and `pool` the name of the
    /// connection pool the failure came from, where it is known.
    /// `None` is CE's: `general_unknown`, 500, as `Http::error()` wraps the library's exception.
    fn database_failure(
        &self,
        _failure: DatabaseFailure,
        _pool: Option<&str>,
        _may_have_applied: bool,
    ) -> Option<crate::ErrorType> {
        None
    }

    /// The type a request of `method` and `route` is answered with when it was handed to PHP
    /// ([`crate::fallback`]) and may have been served, but no answer came back: the connection
    /// broke or timed out. Its description is sent whatever its code is. For a route whose
    /// request must not be repeated blindly. With `None`, the default, a read is answered as
    /// unavailable, as a request that was never sent is, and a write with the refusal.
    fn handover_unconfirmed(&self, _method: &str, _route: &str) -> Option<crate::ErrorType> {
        None
    }

    /// The hooks added to every project database (`dbForProject`, and each database the
    /// project keeps its collections in), after CE's, made once at boot. CE adds none. Cloud's
    /// `Database` rewrites the queries of a few tenants' reads (`applyOverrides()`); a
    /// [`utopia_database::database::Hook::Queries`] here does the same for the API.
    fn project_hooks(&self, _config: &Config) -> Vec<utopia_database::database::Hook> {
        Vec::new()
    }

    /// The hooks added to the project databases of one tenant on shared tables, by tenant (the
    /// project's sequence), after the project hooks, made once at boot. CE adds none. Cloud's
    /// `Database::applyOverrides()` rewrites a read only when `getTenant()` is one of a few
    /// tenants; a [`utopia_database::database::Hook::Queries`] here is on that tenant's
    /// databases alone, so every other project's reads run no hook for it.
    fn tenant_hooks(&self, _config: &Config) -> HashMap<i64, Vec<utopia_database::database::Hook>> {
        HashMap::new()
    }

    /// Drops the public copies of a video's segments an edition keeps at a CDN, by the
    /// `Surrogate-Key` they are served with. CE keeps none.
    fn purge_video_segments<'a>(&'a self, _project_id: &'a str, _video_id: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async { Ok(()) })
    }

    /// Who licenses protected videos for `provider`, a row of `videosDrmProviders` whose type is
    /// not one of CE's: an edition that runs licence services of its own answers for its type.
    /// CE knows no other type.
    fn video_drm(&self, _provider: &utopia_database::Document) -> Option<Arc<dyn utopia_video::drm::Drm>> {
        None
    }

    /// The `Cache-Control` header for a Storage preview (`cacheControlForStorage`).
    ///
    /// CE always answers `private, max-age={max_age}`. An edition may answer `public,
    /// max-age={max_age}` for projects it caches at a CDN when the response is not negotiated
    /// (`output=auto`), carries no resource token, and grants public read access.
    fn storage_cache_control(
        &self,
        _context: &Context,
        _bucket: &utopia_database::Document,
        _file: &utopia_database::Document,
        max_age: i64,
        _negotiated: bool,
    ) -> String {
        format!("private, max-age={max_age}")
    }
}

/// A list of a database's documents, as [`Hooks::after_query`] sees it.
pub struct ListedQuery<'a> {
    /// How long the database took to read the list and count it, in milliseconds.
    pub duration_ms: f64,
    /// The database (`databases` document).
    pub database: &'a utopia_database::Document,
    /// The collection or table (`database_<sequence>` document).
    pub collection: &'a utopia_database::Document,
    /// The parsed queries, the cursor resolved to its document.
    pub queries: &'a [utopia_database::Query],
}

/// A list of a database's documents the database stopped at its time limit, as
/// [`Hooks::query_timeout`] sees it.
pub struct TimedOutQuery<'a> {
    /// How long the list had run, in milliseconds; for `cursor`, how long its lookup had.
    pub duration_ms: f64,
    /// The limit the database stopped it at, in milliseconds (`x-appwrite-timeout` in development).
    pub timeout_ms: i64,
    /// What was being read when it stopped: `cursor` for the document a cursor names, `page` or
    /// `count`, or `transaction` for a list over a transaction's staged rows, whose reads are one.
    pub stage: &'static str,
    /// The database (`databases` document).
    pub database: &'a utopia_database::Document,
    /// The collection or table (`database_<sequence>` document).
    pub collection: &'a utopia_database::Document,
    /// The parsed queries, the cursor resolved to its document except in stage `cursor`.
    pub queries: &'a [utopia_database::Query],
}

/// A successful `api` request, as [`Hooks::shutdown`] sees it after the response.
pub struct Finished {
    pub state: Arc<State>,
    pub project: Arc<Project>,
    pub route: Arc<Route>,
    /// The event an action set (`setEvent()`), over the route's; `None` when it has none or the
    /// action reset it.
    pub event: Option<String>,
    /// The event's params (`$queueForEvents->getParam()`).
    pub params: Vec<(String, String)>,
    /// The request's authorization, shared by its databases.
    pub authorization: Arc<Authorization>,
    /// What [`Hooks::finishing`] kept of the request.
    pub kept: Option<Arc<dyn std::any::Any + Send + Sync>>,
}

impl Finished {
    /// An event param (`getParam()`).
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

/// A request that ended, as [`Hooks::answered`] sees it.
pub struct Answered<'a> {
    /// The project's id: the one the request names, when it was dropped. Empty without a project.
    pub project: &'a str,
    pub pools: &'a utopia_pools::Timings,
}

/// Records a request with its answer's status and the time from its arrival to the answer
/// ([`Hooks::measure`]).
pub type Measure = Arc<dyn Fn(u16, std::time::Duration) + Send + Sync>;

/// The status a synchronous execution ended with, `completed` or `failed`, in
/// [`Context::extensions`] for [`Hooks::measure`].
#[derive(Clone, Copy)]
pub struct ExecutionStatus(pub &'static str);

/// Why a synchronous execution failed, for the warning and the request counter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ExecutionFailure {
    Function5xx,
    RunnerHttp,
    Transport,
    Parse,
    Timeout,
}

impl ExecutionFailure {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Function5xx => "function_5xx",
            Self::RunnerHttp => "runner_http",
            Self::Transport => "transport",
            Self::Parse => "parse",
            Self::Timeout => "timeout",
        }
    }
}

/// A slow answer, as [`Hooks::slow_answer`] sees it.
pub struct SlowAnswer {
    pub state: Arc<State>,
    pub project: Arc<Project>,
    /// The request's plan ([`Hooks::plan`]).
    pub plan: Option<Map<String, Value>>,
    pub route: &'static str,
    /// A synchronous function execution returned a result, including failure or timeout.
    pub waits_outside: bool,
    pub status: u16,
    /// From the request's arrival to its answer.
    pub total: std::time::Duration,
    /// How long it held database connections, added up over those held at once.
    pub connected: std::time::Duration,
    /// How long it waited for them.
    pub wait: std::time::Duration,
}

/// Where [`Hooks::credentials`] runs, in PHP's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    /// After CE's `mode`, before the `user` resource: a credential that raises the mode.
    Mode,
    /// At the end of the `user` resource, after the account key's user and before the
    /// impersonation: the user a credential speaks for.
    User,
    /// Before CE's `apiKey`: a key set here replaces CE's decoding of `X-Appwrite-Key`.
    Key,
    /// After CE's `apiKey`, before the `auth` hook refuses a key header that resolved no key.
    KeyResolved,
}

/// CE hooks (no-ops).
pub struct DefaultHooks;

impl Hooks for DefaultHooks {}

/// The composed API: routes from all modules plus the shared state.
///
/// A [`tower::Service`](tower::Service) running a request's
/// ordered lifecycle: route match, the init hooks sharing the request's
/// [`Context`], the action, the error hook and the response headers the
/// context decides. [`Platform::into_service`] adds the layers that need no
/// context around it; that is what the server runs.
#[derive(Clone)]
pub struct Platform {
    state: Arc<State>,
    routes: Arc<Routes>,
}

/// The routing table, shared by the platform's clones (one per request).
pub(in crate::platform) struct Routes {
    pub(in crate::platform) router: Router<Arc<Route>>,
    wildcard: Arc<Route>,
    paths: Vec<(Method, &'static str)>,
    /// The `GET` routes that only read ([`only_reads`]), by path.
    reads: HashSet<&'static str>,
    /// The routes `_APP_RUST_ROUTES_DISABLED` switches off, by method and path.
    disabled: HashSet<(Method, &'static str)>,
    /// The `_APP_RUST_ROUTES_DISABLED` entries no module or route registered so far matches.
    unmatched: Vec<String>,
    /// The routes `_APP_RUST_FALLBACK_RETIRED` names, by method and path: what they decline is
    /// never sent to the fallback.
    retired: HashSet<(Method, &'static str)>,
    /// The `_APP_RUST_FALLBACK_RETIRED` entries no module or route registered so far matches.
    retired_unmatched: Vec<String>,
}

impl Routes {
    fn disabled(&self, route: &Route) -> bool {
        self.disabled.contains(&(route.method().clone(), route.path()))
    }

    /// Whether a registered `path` is one PHP serves ([`Routes::leave_to_php`]), if it is registered.
    fn php_serves(&self, method: &Method, path: &str) -> Option<bool> {
        let id = *self.router.routes(method.as_str())?.get(path.trim_start_matches('/'))?;
        self.router.get(id).map(|route| Arc::ptr_eq(route, &self.wildcard))
    }

    /// The type a request handed to PHP ([`crate::fallback`]) is answered with when no answer came
    /// back: that it was not applied and may be repeated, unless PHP may have received it and it
    /// does more than read.
    fn unanswered(&self, hooks: &dyn Hooks, lost: Lost, method: &str, route: &str) -> Option<crate::ErrorType> {
        if lost == Lost::Unconfirmed {
            if let Some(kind) = hooks.handover_unconfirmed(method, route) {
                return Some(kind);
            }
            let read = match method {
                "GET" | "HEAD" => self.reads.contains(route),
                // A query too long for a URL.
                "POST" => route.ends_with("/documents/query") || route.ends_with("/rows/query"),
                _ => false,
            };
            if !read {
                return None;
            }
        }
        let api = route.trim_start_matches("/v1/").split('/').next();
        let database = matches!(api, Some("databases" | "tablesdb" | "documentsdb" | "vectorsdb"));
        // The type an edition has for a database that could not take the request.
        let kind = if database { hooks.database_failure(DatabaseFailure::PoolExhausted, None, false) } else { None };
        Some(kind.unwrap_or(crate::ErrorType::GeneralServiceUnavailable))
    }

    /// Has the wildcard answer `path`, so that no Rust route takes it for one of its params:
    /// `/v1/sites/frameworks` is not the site `frameworks`.
    fn leave_to_php(&mut self, method: &Method, path: &str) {
        if !path.contains(':') && self.php_serves(method, path).is_none() {
            self.router.add(method.clone(), path, self.wildcard.clone());
        }
    }
}

/// Whether a repeated request of `route` does nothing the first did not: a `GET` of read scopes
/// only. A sign-in callback is a `GET` too, but its code works once; it and its like are open to
/// everyone or ask for a write scope.
fn only_reads(route: &Route) -> bool {
    let read = |scope: &&str| scope.ends_with(".read") || *scope == "account";
    *route.method() == Method::GET && !route.scopes().is_empty() && route.scopes().iter().all(read)
}

/// Whether `entry` (of `_APP_RUST_ROUTES_DISABLED` or `_APP_RUST_FALLBACK_RETIRED`) names
/// `route` of `module`: by the module's name, or by `METHOD path` with the route's path or one
/// of its aliases.
fn switches_off(entry: &str, module: &str, route: &Route) -> bool {
    entry.eq_ignore_ascii_case(module)
        || entry.split_once(' ').is_some_and(|(method, path)| {
            let path = path.trim();
            method.eq_ignore_ascii_case(route.method().as_str())
                && (path == route.path() || route.aliases().contains(&path))
        })
}

impl Platform {
    pub fn new(state: Arc<State>) -> Self {
        let routes = Routes {
            router: Router::new(),
            wildcard: Arc::new(hooks::wildcard::wildcard_route()),
            paths: Vec::new(),
            reads: HashSet::new(),
            disabled: HashSet::new(),
            unmatched: state.config.routes_disabled.clone(),
            retired: HashSet::new(),
            retired_unmatched: state.config.fallback_retired.clone(),
        };
        Self { state, routes: Arc::new(routes) }
    }

    /// Registers the Rust handlers of a module and leaves the paths it declares for PHP to the
    /// wildcard.
    ///
    /// # Panics
    ///
    /// When the platform was cloned: modules are registered before it serves.
    pub fn module(mut self, module: &dyn Module) -> Self {
        let routes = Arc::get_mut(&mut self.routes).expect("modules are registered before the platform is cloned");
        let config = &self.state.config;
        let ready = config.development && config.ready_routes;
        let (served, php): (Vec<_>, Vec<_>) =
            module.routes().into_iter().partition(|route| route.is_rust() || (ready && route.is_ready()));
        for route in served {
            let entries = &self.state.config.routes_disabled;
            if entries.iter().any(|entry| switches_off(entry, module.name(), &route)) {
                tracing::info!(method = %route.method(), path = route.path(), "route switched off");
                routes.disabled.insert((route.method().clone(), route.path()));
                routes.unmatched.retain(|entry| !switches_off(entry, module.name(), &route));
            }
            let retired = &self.state.config.fallback_retired;
            if retired.iter().any(|entry| switches_off(entry, module.name(), &route)) {
                tracing::info!(method = %route.method(), path = route.path(), "route's fallback retired");
                routes.retired.insert((route.method().clone(), route.path()));
                routes.retired_unmatched.retain(|entry| !switches_off(entry, module.name(), &route));
            }
            if only_reads(&route) {
                routes.reads.insert(route.path());
            }
            let route = Arc::new(route);
            for path in std::iter::once(route.path()).chain(route.aliases().iter().copied()) {
                routes.paths.push((route.method().clone(), path));
                // An edition may serve what CE leaves to PHP.
                let php = routes.php_serves(route.method(), path) == Some(true);
                routes.router.set_allow_override(php);
                routes.router.add(route.method().clone(), path, route.clone());
                routes.router.set_allow_override(false);
            }
        }
        for route in php {
            for path in std::iter::once(route.path()).chain(route.aliases().iter().copied()) {
                routes.leave_to_php(route.method(), path);
            }
        }
        tracing::info!(module = module.name(), "module registered");
        self
    }

    pub fn state(&self) -> &Arc<State> {
        &self.state
    }

    /// Registered `(method, path)` pairs (used to generate proxy rules).
    pub fn paths(&self) -> &[(Method, &'static str)] {
        &self.routes.paths
    }

    /// The platform with its layers, outermost first: shadow mode's 405 for
    /// any method but `GET` and `HEAD` (but a write that may be a dry run), the `OPTIONS` preflight, the shutdown
    /// hooks (scheduled with the size sent), metrics, shadow mode's answer to a request whose long
    /// read was shed ([`crate::shadow::shedding`]), PHP serving what it declines (never in
    /// shadow mode, [`crate::fallback`]),
    /// compression (never in shadow mode) and `X-Debug-Speed`, and errors' `no-cache` headers.
    pub fn into_service(
        self,
    ) -> impl Service<Request, Response = Response, Error = Infallible, Future: Send + 'static> + Clone + Send + 'static
    {
        for entry in &self.routes.unmatched {
            tracing::warn!(entry, "_APP_RUST_ROUTES_DISABLED names no module or route");
        }
        for entry in &self.routes.retired_unmatched {
            tracing::warn!(entry, "_APP_RUST_FALLBACK_RETIRED names no module or route");
        }
        let state = self.state.clone();
        let compression = Compression {
            enabled: state.config.compression && !state.is_shadow(),
            min_size: state.config.compression_min_size,
            supported: Vec::new(),
        };
        let fallback = match &state.config.fallback {
            Some(endpoint) if !state.is_shadow() => {
                if state.config.edition == "cloud" && state.config.telemetry_endpoint.is_some() {
                    let gauge = state.telemetry.gauge("fallback.retirement", None, None);
                    gauge.record(self.routes.retired.len(), &[("status", "retired".into())]);
                    gauge.record(self.routes.retired_unmatched.len(), &[("status", "unknown".into())]);
                }
                let retired = self.routes.retired.iter().map(|(method, path)| (method.as_str().to_owned(), *path));
                let answering = state.clone();
                let routes = self.routes.clone();
                let fallback = Fallback::new(endpoint, state.fallback.clone()).retiring(retired).answering(
                    move |lost, method, route| {
                        let kind = routes.unanswered(&*answering.hooks, lost, method, route)?;
                        Some(hooks::error::described(&answering, kind))
                    },
                );
                Some(Arc::new(fallback))
            }
            _ => None,
        };
        let span = state.config.log_format == crate::config::LogFormat::Json || state.config.access_log.is_some();
        ServiceBuilder::new()
            .layer(layers::RequestIdLayer::new(span))
            .layer(layers::ShadowLayer::new(state.clone()))
            .layer(layers::PreflightLayer::new(state.clone(), self.routes.clone()))
            .layer(layers::ShutdownLayer)
            .layer(layers::TelemetryLayer::new(
                state.http.clone(),
                state.config.slow_request,
                (!state.is_shadow()).then(|| state.hooks.clone()),
                layers::AccessLog::new(&state),
            ))
            .layer(layers::ShedLayer::new(state.is_shadow()))
            .layer(layers::FallbackLayer::new(fallback))
            .layer(CompressionLayer::new(compression))
            // The compression layer writes the headers out, so an ID set only above it never
            // reaches the client of a response it writes.
            .layer(layers::RequestIdLayer::written())
            .layer(layers::NoCacheLayer)
            .service(self)
    }
}

impl Service<Request> for Platform {
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<'static, std::result::Result<Response, Infallible>>;

    /// Always ready: the server bounds the requests in flight.
    fn poll_ready(&mut self, _cx: &mut std::task::Context<'_>) -> Poll<std::result::Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let platform = self.clone();
        Box::pin(async move { Ok(lifecycle::run(&platform, request).await) })
    }
}
