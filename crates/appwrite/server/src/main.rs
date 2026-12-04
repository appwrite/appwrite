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

use std::net::SocketAddr;
use std::sync::Arc;

use appwrite_core::config::Config;
use appwrite_core::platform::{DefaultHooks, Platform, State};
use utopia_http::ServerOptions;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "health" => std::process::exit(appwrite_health::probe()),
        "routes" => {
            for (method, path) in routes() {
                println!("{method} {path}");
            }
        }
        _ => serve(),
    }
}

/// Routes served by this binary (static list, no I/O).
fn routes() -> Vec<(String, &'static str)> {
    use appwrite_core::platform::Module;
    let modules: [&dyn Module; 3] = [&appwrite_users::Users, &appwrite_account::Account, &appwrite_health::Health];
    modules.iter().flat_map(|module| module.routes()).map(|r| (r.method.to_string(), r.path)).collect()
}

fn serve() {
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

    runtime.block_on(async move {
        let config = Config::from_env();
        let port = config.port;
        let state = match State::new(config, Arc::new(DefaultHooks)).await {
            Ok(s) => Arc::new(s),
            Err(e) => {
                tracing::error!(error = %e, "startup failed");
                std::process::exit(1);
            }
        };
        let telemetry = state.telemetry.clone();
        let platform = Platform::new(state)
            .module(&appwrite_users::Users)
            .module(&appwrite_account::Account)
            .module(&appwrite_health::Health);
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
            max_concurrency: appwrite_core::config::env_int("_APP_RUST_MAX_CONCURRENCY", 4_096).max(1) as usize,
            max_body_memory: body_memory.max(max_body as i64) as usize,
            ..ServerOptions::default()
        };
        tracing::info!(workers, "appwrite rust api starting");
        let served = utopia_http::serve(addr, platform.into_service(), options, shutdown_signal()).await;
        telemetry.collect().await;
        if let Err(e) = served {
            tracing::error!(error = %e, "server error");
            std::process::exit(1);
        }
        tracing::info!("shutdown complete");
    });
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

    use appwrite_core::platform::Module;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    /// What the Traefik rule that sends requests to this binary matches: on any method, the
    /// `Path` and `PathPrefix` values outside its `Method(`GET`) && (...)` group; on `GET`, that
    /// group's `Path` and `PathRegexp` values.
    struct Rule {
        paths: Vec<String>,
        prefixes: Vec<String>,
        get_paths: Vec<String>,
        get_regexps: Vec<String>,
    }

    impl Rule {
        /// Whether Traefik sends `method path` (a route's path, `:param`s included) to Rust.
        fn routes(&self, method: &str, path: &str) -> bool {
            self.paths.iter().any(|p| p == path)
                || self.prefixes.iter().any(|p| path.starts_with(p))
                || (method == "GET"
                    && (self.get_paths.iter().any(|p| p == path)
                        || self.get_regexps.iter().any(|regexp| one_segment_under(regexp, path))))
        }
    }

    /// Whether `path` is one segment under the prefix of `regexp`, which must read
    /// `^<prefix>/[^/]+$`: the only form the rule uses, for a route's last path parameter.
    fn one_segment_under(regexp: &str, path: &str) -> bool {
        let prefix = regexp
            .strip_prefix('^')
            .and_then(|rest| rest.strip_suffix("/[^/]+$"))
            .unwrap_or_else(|| panic!("{regexp}: not ^<prefix>/[^/]+$"));
        path.strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|segment| !segment.is_empty() && !segment.contains('/'))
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
        let (any, get) = match rule.split_once("(Method(`GET`) && (") {
            Some((before, rest)) => {
                let (group, after) = rest.split_once("))").expect("the end of the GET group");
                (format!("{before}{after}"), group.to_owned())
            }
            None => (rule, String::new()),
        };
        assert!(values(&any, "PathRegexp(`").is_empty(), "a PathRegexp outside the GET group");
        assert!(values(&get, "PathPrefix(`").is_empty(), "a PathPrefix in the GET group");
        Rule {
            paths: values(&any, "Path(`"),
            prefixes: values(&any, "PathPrefix(`"),
            get_paths: values(&get, "Path(`"),
            get_regexps: values(&get, "PathRegexp(`"),
        }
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

    /// Traefik sends this binary every request its rule matches, so the Users and Account
    /// modules must serve exactly the PHP routes under it: one PHP adds there is otherwise a
    /// 404, and one Rust serves outside it is never reached.
    #[test]
    fn traefik_sends_rust_exactly_the_routes_its_modules_serve() {
        let rule = traefik_rule();
        assert!(!rule.paths.is_empty() || !rule.prefixes.is_empty(), "the rule matches no path");
        let php: BTreeSet<(String, String)> =
            php_routes().into_iter().filter(|(method, path)| rule.routes(method, path)).collect();
        let modules: [&dyn Module; 2] = [&appwrite_users::Users, &appwrite_account::Account];
        let rust: BTreeSet<(String, String)> = modules
            .iter()
            .flat_map(|module| module.routes())
            .map(|route| (route.method.to_string(), route.path.to_owned()))
            .collect();
        assert!(!php.is_empty(), "no PHP route under the rule");
        assert_eq!(php, rust, "the PHP routes Traefik sends to Rust (left) and the routes Rust serves (right)");
    }

    /// Everything else under `/v1/account` stays on PHP: its writes, OAuth2 and logs.
    #[test]
    fn traefik_keeps_account_writes_and_oauth2_on_php() {
        let rule = traefik_rule();
        for (method, path) in [
            ("POST", "/v1/account"),
            ("DELETE", "/v1/account"),
            ("PATCH", "/v1/account/prefs"),
            ("DELETE", "/v1/account/sessions"),
            ("DELETE", "/v1/account/sessions/:sessionId"),
            ("PATCH", "/v1/account/sessions/:sessionId"),
            ("POST", "/v1/account/sessions/email"),
            ("GET", "/v1/account/sessions/oauth2/:provider"),
            ("GET", "/v1/account/sessions/oauth2/:provider/redirect"),
            ("GET", "/v1/account/sessions/oauth2/callback/:provider/:projectId"),
            ("GET", "/v1/account/tokens/oauth2/:provider"),
            ("GET", "/v1/account/logs"),
            ("GET", "/v1/account/devices"),
            ("DELETE", "/v1/account/passkeys/:passkeyId"),
            ("PATCH", "/v1/account/mfa/recovery-codes"),
        ] {
            assert!(!rule.routes(method, path), "{method} {path} would reach Rust");
        }
        assert!(rule.routes("GET", "/v1/account/sessions/current"));
        assert!(rule.routes("POST", "/v1/users"));
    }
}
