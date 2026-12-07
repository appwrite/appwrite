//! Appwrite Rust API.
//!
//! Serves the services that have been migrated to Rust. A reverse proxy
//! (Traefik) routes those paths here and everything else to the PHP API;
//! both share PostgreSQL, Redis, queues and caches.
//!
//! Usage:
//!   appwrite-rust            start the server
//!   appwrite-rust health     exit 0 when the local server answers (container healthcheck)
//!   appwrite-rust routes     print the routes served by this binary
//!   appwrite-rust traefik    print the Traefik matcher of the routes the router sends here

use std::net::SocketAddr;
use std::sync::Arc;

use appwrite_core::config::Config;
use appwrite_core::platform::{DefaultHooks, Module, Platform, State};
use utopia_http::ServerOptions;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "health" => std::process::exit(appwrite_health::probe()),
        "routes" => {
            for (method, path) in routes(MODULES.iter().map(|(module, _)| *module)) {
                println!("{method} {path}");
            }
        }
        "traefik" => println!("{}", traefik()),
        _ => serve(),
    }
}

/// Whether the router sends a module's routes to this binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Routing {
    Live,
    /// PHP serves it; only a shadow tee sends it here.
    Shadow,
    /// Served in development only (`_APP_ENV=development`), to this process's own requests:
    /// the router never sends it here.
    Development,
}

/// Every module this binary serves, in registration order.
const MODULES: [(&dyn Module, Routing); 10] = [
    (&appwrite_users::Users, Routing::Live),
    (&appwrite_account::Account, Routing::Live),
    (&appwrite_teams::Teams, Routing::Live),
    (&appwrite_databases::Databases, Routing::Shadow),
    (&appwrite_storage::Storage, Routing::Live),
    (&appwrite_functions::Functions, Routing::Shadow),
    (&appwrite_messaging::Messaging, Routing::Live),
    (&appwrite_sites::Sites, Routing::Shadow),
    (&appwrite_health::Health, Routing::Shadow),
    (&appwrite_account::mock::Mock, Routing::Development),
];

/// The routes of `modules`, each alias of a route as a route of its own (static list, no I/O).
fn routes<'a>(modules: impl Iterator<Item = &'a dyn Module>) -> Vec<(String, &'static str)> {
    modules
        .flat_map(|module| module.routes())
        .flat_map(|r| {
            let method = r.method.to_string();
            std::iter::once(r.path).chain(r.aliases.iter().copied()).map(move |path| (method.clone(), path))
        })
        .collect()
}

/// The Traefik matcher of the [`Routing::Live`] routes: a `Method` group per method, each route
/// a `Path`, or a `PathRegexp` with `[^/]+` for each param. Compose files escape its `$` as `$$`.
fn traefik() -> String {
    let live = MODULES.iter().filter(|(_, routing)| *routing == Routing::Live).map(|(module, _)| *module);
    let routes = routes(live);
    let mut groups = Vec::new();
    for method in ["GET", "PATCH", "POST", "PUT", "DELETE"] {
        let mut matchers: Vec<String> = Vec::new();
        for (_, path) in routes.iter().filter(|(m, _)| m == method) {
            let matcher = if path.contains(':') {
                let segments: Vec<&str> =
                    path.split('/').map(|segment| if segment.starts_with(':') { "[^/]+" } else { segment }).collect();
                format!("PathRegexp(`^{}$`)", segments.join("/"))
            } else {
                format!("Path(`{path}`)")
            };
            if !matchers.contains(&matcher) {
                matchers.push(matcher);
            }
        }
        if !matchers.is_empty() {
            groups.push(format!("(Method(`{method}`) && ({}))", matchers.join(" || ")));
        }
    }
    groups.join(" || ")
}

/// mysql_async's shared packet buffers (`MYSQL_ASYNC_BUFFER_POOL_CAP` and
/// `MYSQL_ASYNC_BUFFER_SIZE_CAP`, read once when the first connection opens):
/// how many it keeps for reuse, and the size each is shrunk to when handed back.
const MYSQL_BUFFER_POOL: [(&str, &str); 2] =
    [("MYSQL_ASYNC_BUFFER_POOL_CAP", "16"), ("MYSQL_ASYNC_BUFFER_SIZE_CAP", "65536")];

/// Sets [`MYSQL_BUFFER_POOL`], unless the environment sets them.
///
/// # Safety
///
/// No other thread may be running.
unsafe fn cap_mysql_buffers() {
    for (name, value) in MYSQL_BUFFER_POOL {
        if std::env::var_os(name).is_none() {
            unsafe { std::env::set_var(name, value) };
        }
    }
}

/// mimalloc 3's `mi_option_purge_delay` and `mi_option_generic_collect`.
const MI_OPTION_PURGE_DELAY: std::ffi::c_int = 15;
const MI_OPTION_GENERIC_COLLECT: std::ffi::c_int = 34;

/// What mimalloc is set to at startup, unless the environment sets the option: freed memory
/// goes back to the OS at once rather than after 1 s, and each thread collects its free pages
/// every 1,000 allocations rather than every 10,000. A process that answers in bursts otherwise
/// holds memory it no longer uses.
const ALLOCATOR_OPTIONS: [(&str, std::ffi::c_int, std::ffi::c_long); 2] = [
    ("MIMALLOC_PURGE_DELAY", MI_OPTION_PURGE_DELAY, 0),
    ("MIMALLOC_GENERIC_COLLECT", MI_OPTION_GENERIC_COLLECT, 1_000),
];

unsafe extern "C" {
    fn mi_option_set(option: std::ffi::c_int, value: std::ffi::c_long);
}

/// Sets [`ALLOCATOR_OPTIONS`].
fn tune_allocator() {
    for (name, option, value) in ALLOCATOR_OPTIONS {
        if std::env::var_os(name).is_none() {
            // SAFETY: mimalloc is the global allocator, and its options may be set at any time.
            unsafe { mi_option_set(option, value) };
        }
    }
}

fn serve() {
    // SAFETY: the process has one thread until the runtime is built below.
    unsafe { cap_mysql_buffers() };
    tune_allocator();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("_APP_RUST_LOG").unwrap_or_else(|_| "info".into()))
        .with_target(false)
        .with_ansi(false)
        .init();

    let workers = appwrite_core::config::env_int("_APP_CPU_NUM", appwrite_core::config::cpus() as i64).max(1) as usize;
    let runtime = utopia_async::Builder::multi_thread()
        .threads(workers)
        .blocking_threads((workers * 4).max(8))
        // Headroom for unoptimized builds, whose futures keep every
        // temporary on the stack. Transactions box their callbacks' futures
        // (`Database::with_transaction`), so the deepest routes
        // (`DELETE /v1/account`, an invite accepted with an account claim)
        // fit in the default 2 MiB even there.
        .stack_size(8 * 1024 * 1024)
        .build()
        .expect("async runtime");

    appwrite_core::span::install();
    runtime.block_on(async move {
        let config = Config::from_env();
        let port = config.port;
        let development = config.development;
        let state = match State::new(config, Arc::new(DefaultHooks)).await {
            Ok(s) => Arc::new(s),
            Err(e) => {
                tracing::error!(error = %e, "startup failed");
                std::process::exit(1);
            }
        };
        let telemetry = state.telemetry.clone();
        let shadow = state.shadow.is_some();
        let platform = MODULES
            .iter()
            .filter(|(_, routing)| development || *routing != Routing::Development)
            .fold(Platform::new(state), |platform, (module, _)| platform.module(*module));
        let addr = SocketAddr::from(([0, 0, 0, 0], port));
        // `app/http.php` sets Swoole's package_max_length to 12MB. A larger body is 413.
        let max_body = 12 * 1024 * 1024;
        // Most requests carry no body, so the concurrency cap alone does not
        // bound memory (4,096 × 12 MiB is 48 GiB). Request bodies in memory
        // are bounded together instead: past 1 GiB, a request gets a 503.
        let body_memory = appwrite_core::config::env_int("_APP_RUST_MAX_BODY_MEMORY", 1024 * 1024 * 1024);
        let options = ServerOptions {
            max_body,
            // The shared default of 1,000 rejects this process once a slow minute
            // (a busy machine, preview renders, chunked uploads) holds that many
            // requests. The benchmark client opens up to 1,040 of them at 500
            // req/s, and each rejection was a 503. 4,096 still bounds a flood.
            max_concurrency: max_concurrency(
                appwrite_core::config::env_int("_APP_RUST_MAX_CONCURRENCY", 4_096).max(1) as usize,
                shadow,
            ),
            max_body_memory: body_memory.max(max_body as i64) as usize,
            ..ServerOptions::default()
        };
        let options = if shadow { appwrite_core::shadow::server_options(options) } else { options };
        tracing::info!(workers, "appwrite rust api starting");
        let served = utopia_http::serve(addr, platform.into_service(), options, shutdown_signal()).await;
        telemetry.collect().await;
        appwrite_core::span::flush();
        if let Err(e) = served {
            tracing::error!(error = %e, "server error");
            std::process::exit(1);
        }
        tracing::info!("shutdown complete");
    });
}

/// Requests a shadow process holds before it answers 503. A request keeps running after the API
/// stops waiting for its copy, so without a cap a burst piles up until the pod runs out of memory.
const SHADOW_MAX_CONCURRENCY: usize = 256;

/// The server's cap on requests in flight: `configured`, and at most [`SHADOW_MAX_CONCURRENCY`]
/// in shadow mode.
fn max_concurrency(configured: usize, shadow: bool) -> usize {
    if shadow { configured.min(SHADOW_MAX_CONCURRENCY) } else { configured }
}

async fn shutdown_signal() {
    use utopia_async::signal::{Kind, Signal};
    let mut term = Signal::new(Kind::Terminate).expect("SIGTERM handler");
    utopia_async::select! {
        _ = term.recv() => {}
        _ = utopia_async::signal::ctrl_c() => {}
    }
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::{MI_OPTION_GENERIC_COLLECT, MI_OPTION_PURGE_DELAY, mi_option_set};

    unsafe extern "C" {
        fn mi_option_get(option: std::ffi::c_int) -> std::ffi::c_long;
    }
    use super::{MODULES, Routing, SHADOW_MAX_CONCURRENCY, max_concurrency};

    /// The option numbers name the options meant: mimalloc 3's defaults for them are 1,000 ms
    /// and 10,000 allocations (unless the environment sets them).
    #[test]
    fn allocator_options_are_the_ones_meant() {
        // SAFETY: mimalloc is this test binary's global allocator too.
        unsafe {
            for (name, option, default) in [
                ("MIMALLOC_PURGE_DELAY", MI_OPTION_PURGE_DELAY, 1_000),
                ("MIMALLOC_GENERIC_COLLECT", MI_OPTION_GENERIC_COLLECT, 10_000),
            ] {
                if std::env::var_os(name).is_none() {
                    assert_eq!(mi_option_get(option), default, "{name}");
                }
            }
            let purge_delay = mi_option_get(MI_OPTION_PURGE_DELAY);
            mi_option_set(MI_OPTION_PURGE_DELAY, purge_delay + 1);
            assert_eq!(mi_option_get(MI_OPTION_PURGE_DELAY), purge_delay + 1);
            mi_option_set(MI_OPTION_PURGE_DELAY, purge_delay);
        }
    }

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    /// What the Traefik rule that sends requests to this binary matches: on any method, the
    /// `Path` and `PathPrefix` values outside its `(Method(`X`) && (...))` groups; on method
    /// `X`, that group's `Path` and `PathRegexp` values.
    struct Rule {
        paths: Vec<String>,
        prefixes: Vec<String>,
        methods: Vec<MethodGroup>,
    }

    struct MethodGroup {
        method: String,
        paths: Vec<String>,
        regexps: Vec<String>,
    }

    impl Rule {
        /// Whether Traefik sends `method path` (a route's path, `:param`s included) to Rust.
        fn routes(&self, method: &str, path: &str) -> bool {
            self.paths.iter().any(|p| p == path)
                || self.prefixes.iter().any(|p| path.starts_with(p))
                || self.methods.iter().any(|group| {
                    group.method == method
                        && (group.paths.iter().any(|p| p == path)
                            || group.regexps.iter().any(|regexp| segments_match(regexp, path)))
                })
        }
    }

    /// Whether `path` matches `regexp`, which must read `^/<segment>/...$` with `[^/]+` for
    /// each path parameter: the only form the rule uses.
    fn segments_match(regexp: &str, path: &str) -> bool {
        let pattern = regexp
            .strip_prefix('^')
            .and_then(|rest| rest.strip_suffix('$'))
            .filter(|pattern| pattern.contains("/[^/]+"))
            .unwrap_or_else(|| panic!("{regexp}: not ^<segments with [^/]+>$"));
        // A parameter's class holds a `/` of its own.
        let pattern = pattern.replace("[^/]+", ":");
        let (pattern, path): (Vec<&str>, Vec<&str>) = (pattern.split('/').collect(), path.split('/').collect());
        pattern.len() == path.len()
            && pattern.iter().zip(&path).all(|(expected, segment)| match *expected {
                ":" => !segment.is_empty(),
                literal => literal == *segment,
            })
    }

    fn traefik_rule() -> Rule {
        let compose = std::fs::read_to_string(root().join("docker-compose.override.yml")).unwrap();
        let rule_of = |router: &str| -> String {
            let label = format!("traefik.http.routers.{router}.rule=");
            compose
                .lines()
                .find_map(|line| line.split_once(label.as_str()).map(|(_, rule)| rule))
                .unwrap_or_else(|| panic!("the {router} router"))
                // Compose's escape of a literal `$`.
                .replace("$$", "$")
        };
        let rule = rule_of("appwrite_rust_http");
        assert_eq!(rule, rule_of("appwrite_rust_https"), "the HTTP and HTTPS routers match different requests");
        let values = |rule: &str, matcher: &str| -> Vec<String> {
            rule.split(matcher)
                .skip(1)
                .filter_map(|rest| rest.split_once('`').map(|(value, _)| value.to_owned()))
                .collect()
        };
        let mut any = String::new();
        let mut methods = Vec::new();
        let mut rest = rule.as_str();
        while let Some((before, group)) = rest.split_once("(Method(`") {
            any.push_str(before);
            let (method, group) = group.split_once("`) && (").expect("a method group's paths");
            let (group, after) = group.split_once("))").expect("the end of a method group");
            assert!(values(group, "PathPrefix(`").is_empty(), "a PathPrefix in the {method} group");
            methods.push(MethodGroup {
                method: method.to_owned(),
                paths: values(group, "Path(`"),
                regexps: values(group, "PathRegexp(`"),
            });
            rest = after;
        }
        any.push_str(rest);
        assert!(values(&any, "PathRegexp(`").is_empty(), "a PathRegexp outside a method group");
        Rule { paths: values(&any, "Path(`"), prefixes: values(&any, "PathPrefix(`"), methods }
    }

    /// Every `METHOD path` the PHP API registers, aliases included.
    fn php_routes() -> BTreeSet<(String, String)> {
        fn walk(directory: &Path, routes: &mut BTreeSet<(String, String)>) {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, routes);
                    continue;
                }
                if path.extension().is_none_or(|extension| extension != "php") {
                    continue;
                }
                let source = std::fs::read_to_string(&path).unwrap();
                let quoted = |marker: &str| -> Vec<String> {
                    source
                        .split(marker)
                        .skip(1)
                        .filter_map(|rest| rest.split_once('\'').map(|(value, _)| value.to_owned()))
                        .collect()
                };
                // A module action: one method, its path and its aliases.
                if let Some((_, rest)) = source.split_once("setHttpMethod(Action::HTTP_REQUEST_METHOD_") {
                    let method = rest.split_once(')').map(|(method, _)| method.to_owned()).unwrap_or_default();
                    for path in [quoted("setHttpPath('"), quoted("httpAlias('")].concat() {
                        routes.insert((method.clone(), path));
                    }
                }
                // A controller: `Http::get('/v1/...')`.
                for method in ["get", "post", "put", "patch", "delete"] {
                    for path in quoted(&format!("Http::{method}('")) {
                        routes.insert((method.to_uppercase(), path));
                    }
                }
            }
        }
        let mut routes = BTreeSet::new();
        walk(&root().join("src/Appwrite/Platform/Modules"), &mut routes);
        walk(&root().join("app/controllers"), &mut routes);
        routes
    }

    /// The compose file's rule is the one `appwrite-rust traefik` prints, so adding a route to a
    /// live module routes it.
    #[test]
    fn a_shadow_process_holds_at_most_the_shadow_cap() {
        assert_eq!(max_concurrency(4_096, true), SHADOW_MAX_CONCURRENCY);
        assert_eq!(max_concurrency(64, true), 64);
        assert_eq!(max_concurrency(4_096, false), 4_096);
    }

    #[test]
    fn the_traefik_rule_is_generated_from_the_live_modules() {
        let compose = std::fs::read_to_string(root().join("docker-compose.override.yml")).unwrap();
        let generated = super::traefik().replace('$', "$$");
        for router in ["appwrite_rust_http", "appwrite_rust_https"] {
            let label = format!("traefik.http.routers.{router}.rule=");
            let rule = compose.lines().find_map(|line| line.split_once(label.as_str()).map(|(_, rule)| rule));
            let rule = rule.unwrap_or_else(|| panic!("the {router} router"));
            assert!(
                rule.contains(&format!(" && ({generated}) && ")),
                "{router}: replace its matcher with the output of `appwrite-rust traefik`, each `$` doubled"
            );
        }
    }

    /// Traefik sends this binary every request its rule matches, so each live module must serve
    /// exactly the PHP routes under it: one PHP adds there is otherwise a 404, and one Rust
    /// serves outside it is never reached. A shadow module has none of its routes under it.
    #[test]
    fn traefik_sends_rust_exactly_the_routes_its_live_modules_serve() {
        let rule = traefik_rule();
        assert!(!rule.methods.is_empty(), "the rule matches no path");
        let php: BTreeSet<(String, String)> =
            php_routes().into_iter().filter(|(method, path)| rule.routes(method, path)).collect();
        let mut rust = BTreeSet::new();
        for (module, routing) in MODULES {
            for (method, path) in super::routes(std::iter::once(module)) {
                match routing {
                    Routing::Live => {
                        rust.insert((method, path.to_owned()));
                    }
                    Routing::Shadow | Routing::Development => {
                        assert!(!rule.routes(&method, path), "{method} {path} of {} reaches Rust", module.name());
                    }
                }
            }
        }
        assert!(!php.is_empty(), "no PHP route under the rule");
        assert_eq!(php, rust, "the PHP routes Traefik sends to Rust (left) and the routes Rust serves (right)");
    }

    /// Everything else under `/v1/account` stays on PHP: ID token and passkey sign-ins, logs,
    /// the device list, passkey and MFA enrolment. The mock OAuth2 provider stays there too.
    #[test]
    fn traefik_keeps_the_other_account_routes_on_php() {
        let rule = traefik_rule();
        for (method, path) in [
            ("POST", "/v1/account/sessions/id-token"),
            ("POST", "/v1/account/tokens/passkey"),
            ("GET", "/v1/account/logs"),
            ("GET", "/v1/account/devices"),
            ("DELETE", "/v1/account/devices/:deviceId"),
            ("POST", "/v1/account/passkeys"),
            ("PUT", "/v1/account/passkeys/:passkeyId/verification"),
            ("POST", "/v1/account/targets/:targetId/push"),
            ("PUT", "/v1/account/targets/push"),
        ] {
            assert!(!rule.routes(method, path), "{method} {path} would reach Rust");
        }
        assert!(rule.routes("GET", "/v1/account/sessions/current"));
        assert!(rule.routes("PATCH", "/v1/account/prefs"));
        assert!(rule.routes("PATCH", "/v1/account/status"));
        assert!(rule.routes("PATCH", "/v1/account/email"));
        assert!(rule.routes("POST", "/v1/account/recovery/otp"));
        assert!(rule.routes("PUT", "/v1/account/verifications/phone"));
        assert!(rule.routes("POST", "/v1/account/mfa/authenticators/totp"));
        assert!(rule.routes("PUT", "/v1/account/mfa/challenges"));
        assert!(rule.routes("DELETE", "/v1/account"));
        assert!(rule.routes("DELETE", "/v1/account/sessions"));
        assert!(rule.routes("DELETE", "/v1/account/sessions/:sessionId"));
        assert!(rule.routes("POST", "/v1/account/targets/push"));
        assert!(rule.routes("PUT", "/v1/account/targets/:targetId/push"));
        assert!(rule.routes("DELETE", "/v1/account/targets/:targetId/push"));
        assert!(rule.routes("DELETE", "/v1/account/passkeys/:passkeyId"));
        assert!(rule.routes("POST", "/v1/account/jwt"));
        assert!(rule.routes("POST", "/v1/account"));
        assert!(rule.routes("POST", "/v1/account/sessions"));
        assert!(rule.routes("POST", "/v1/account/sessions/email"));
        assert!(rule.routes("PUT", "/v1/account/sessions/phone"));
        assert!(rule.routes("PATCH", "/v1/account/sessions/:sessionId"));
        assert!(rule.routes("GET", "/v1/account/sessions/oauth2/:provider"));
        assert!(rule.routes("GET", "/v1/account/sessions/oauth2/:provider/redirect"));
        assert!(rule.routes("GET", "/v1/account/sessions/oauth2/callback/:provider/:projectId"));
        assert!(rule.routes("POST", "/v1/account/sessions/oauth2/callback/:provider/:projectId"));
        assert!(rule.routes("GET", "/v1/account/tokens/oauth2/:provider"));
        assert!(!rule.routes("GET", "/v1/mock/tests/general/oauth2/token"));
        assert!(!rule.routes("GET", "/v1/mock/tests/general/oauth2"));
        assert!(rule.routes("POST", "/v1/users"));
    }
    /// The Teams writes stay on PHP, and so do the routes of other services under `/v1/teams`
    /// an edition adds.
    #[test]
    fn traefik_keeps_the_teams_writes_on_php() {
        let rule = traefik_rule();
        for (method, path) in [
            ("POST", "/v1/teams"),
            ("PUT", "/v1/teams/:teamId"),
            ("DELETE", "/v1/teams/:teamId"),
            ("PUT", "/v1/teams/:teamId/prefs"),
            ("POST", "/v1/teams/:teamId/memberships"),
            ("PATCH", "/v1/teams/:teamId/memberships/:membershipId"),
            ("DELETE", "/v1/teams/:teamId/memberships/:membershipId"),
            ("PATCH", "/v1/teams/:teamId/memberships/:membershipId/status"),
            ("GET", "/v1/teams/:teamId/installations"),
            ("GET", "/v1/teams/:teamId/sso/providers/:providerId"),
            ("GET", "/v1/avatars/teams/:teamId/photo"),
        ] {
            assert!(!rule.routes(method, path), "{method} {path} would reach Rust");
        }
        for path in [
            "/v1/teams",
            "/v1/teams/:teamId",
            "/v1/teams/:teamId/prefs",
            "/v1/teams/:teamId/memberships",
            "/v1/teams/:teamId/memberships/:membershipId",
        ] {
            assert!(rule.routes("GET", path), "GET {path} stays on PHP");
        }
    }

    /// The Storage writes and the file contents (download, view, preview, push) stay on PHP,
    /// and so does the S3 API.
    #[test]
    fn traefik_keeps_the_storage_writes_and_contents_on_php() {
        let rule = traefik_rule();
        for (method, path) in [
            ("POST", "/v1/storage/buckets"),
            ("PUT", "/v1/storage/buckets/:bucketId"),
            ("DELETE", "/v1/storage/buckets/:bucketId"),
            ("POST", "/v1/storage/buckets/:bucketId/files"),
            ("PUT", "/v1/storage/buckets/:bucketId/files/:fileId"),
            ("DELETE", "/v1/storage/buckets/:bucketId/files/:fileId"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/download"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/view"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/preview"),
            ("GET", "/v1/storage/buckets/:bucketId/files/:fileId/push"),
            ("GET", "/v1/s3"),
            ("GET", "/v1/s3/*"),
        ] {
            assert!(!rule.routes(method, path), "{method} {path} would reach Rust");
        }
        for path in [
            "/v1/storage/buckets",
            "/v1/storage/buckets/:bucketId",
            "/v1/storage/buckets/:bucketId/files",
            "/v1/storage/buckets/:bucketId/files/:fileId",
        ] {
            assert!(rule.routes("GET", path), "GET {path} stays on PHP");
        }
    }

    /// The Messaging writes stay on PHP: they create, schedule and send messages.
    #[test]
    fn traefik_keeps_the_messaging_writes_on_php() {
        let rule = traefik_rule();
        for (method, path) in [
            ("POST", "/v1/messaging/providers/mailgun"),
            ("PATCH", "/v1/messaging/providers/mailgun/:providerId"),
            ("DELETE", "/v1/messaging/providers/:providerId"),
            ("POST", "/v1/messaging/topics"),
            ("PATCH", "/v1/messaging/topics/:topicId"),
            ("DELETE", "/v1/messaging/topics/:topicId"),
            ("POST", "/v1/messaging/topics/:topicId/subscribers"),
            ("DELETE", "/v1/messaging/topics/:topicId/subscribers/:subscriberId"),
            ("POST", "/v1/messaging/messages/email"),
            ("PATCH", "/v1/messaging/messages/push/:messageId"),
            ("DELETE", "/v1/messaging/messages/:messageId"),
        ] {
            assert!(!rule.routes(method, path), "{method} {path} would reach Rust");
        }
        for path in [
            "/v1/messaging/providers",
            "/v1/messaging/providers/:providerId",
            "/v1/messaging/topics",
            "/v1/messaging/topics/:topicId",
            "/v1/messaging/topics/:topicId/subscribers",
            "/v1/messaging/topics/:topicId/subscribers/:subscriberId",
            "/v1/messaging/messages",
            "/v1/messaging/messages/:messageId",
            "/v1/messaging/messages/:messageId/targets",
        ] {
            assert!(rule.routes("GET", path), "GET {path} stays on PHP");
        }
    }

    #[test]
    fn the_routes_command_lists_a_route_s_aliases() {
        let routes = super::routes(MODULES.iter().map(|(module, _)| *module));
        for path in ["/v1/account/jwts", "/v1/account/jwt"] {
            assert!(routes.iter().any(|(method, p)| method == "POST" && *p == path), "POST {path} is not listed");
        }
    }

    #[test]
    fn the_routes_command_lists_every_module_s_routes() {
        let routes = super::routes(MODULES.iter().map(|(module, _)| *module));
        for path in [
            "/v1/users",
            "/v1/teams",
            "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
            "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
            "/v1/storage/buckets/:bucketId/files/:fileId",
            "/v1/functions/:functionId/executions",
            "/v1/messaging/topics/:topicId/subscribers",
            "/v1/sites/:siteId/logs",
        ] {
            assert!(routes.iter().any(|(method, p)| method == "GET" && *p == path), "GET {path} is not listed");
        }
    }
}
