//! Appwrite Rust API.
//!
//! Serves the services that have been migrated to Rust. A reverse proxy
//! (Traefik) routes those paths here and everything else to the PHP API;
//! both share PostgreSQL, Redis, queues and caches.
//!
//! Usage:
//!   appwrite-rust            start the server; a word that names no command exits with 1
//!   appwrite-rust health     exit 0 when the local server answers (container healthcheck)
//!   appwrite-rust assets     exit 0 when the image has every file the server reads
//!   appwrite-rust routes     print the routes served by this binary
//!   appwrite-rust spec-routes print route metadata for SDK generation
//!   appwrite-rust specs --mode=normal|preview [--platform=client|server|console]
//!   appwrite-rust specs --output=DIR [--version=latest] [--mode=normal|preview|mocks]
//!   appwrite-rust traefik    print the Traefik matcher of the routes the router sends here
//!   appwrite-rust vars       print the server's environment variables
//!   appwrite-rust version    print the server's version

mod spec;

use std::sync::Arc;

use appwrite_core::config::Config;
use appwrite_core::platform::{DefaultHooks, Module, Platform, State};
use appwrite_core::task::Task;
use appwrite_server::{Routing, runtime_modules};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "health" => std::process::exit(appwrite_health::probe()),
        "assets" => {
            if let Err(error) = appwrite_core::assets::verify(&appwrite_core::config::assets_root()) {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        "routes" => {
            for (method, path) in routes(runtime_modules().map(|(module, _)| module)) {
                println!("{method} {path}");
            }
        }
        "spec-routes" => println!("{}", spec::routes()),
        "specs" => {
            if let Err(error) = appwrite_core::specification::command::run(
                std::env::args().skip(2),
                &["client", "server", "console"],
                spec::render,
            ) {
                eprintln!("Spec generation failed: {error}");
                std::process::exit(1);
            }
        }
        "traefik" => println!("{}", traefik()),
        "" => serve(),
        name => match appwrite_core::task::find(appwrite_server::task::TASKS, name) {
            Some(task) => run(task),
            None => unknown(name),
        },
    }
}

/// The routes of `modules`, each alias of a route as a route of its own (static list, no I/O).
fn routes<'a>(modules: impl Iterator<Item = &'a dyn Module>) -> Vec<(String, &'static str)> {
    modules
        .flat_map(|module| module.rust_routes())
        .flat_map(|r| {
            let method = r.method().to_string();
            std::iter::once(r.path()).chain(r.aliases().iter().copied()).map(move |path| (method.clone(), path))
        })
        .collect()
}

/// The Traefik matcher of the [`Routing::Live`] routes: a `Method` group per method, each route
/// a `Path`, or a `PathRegexp` with `[^/]+` for each param, one per line. Compose files escape its `$` as `$$`.
fn traefik() -> String {
    matcher(&live_routes())
}

fn live_routes() -> Vec<(String, &'static str)> {
    routes(runtime_modules().filter(|(_, routing)| matches!(routing, Routing::Live(_))).map(|(module, _)| module))
}

fn matcher(routes: &[(String, &str)]) -> String {
    let mut lines: Vec<String> = Vec::new();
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
        if matchers.is_empty() {
            continue;
        }
        let or = if lines.is_empty() { "" } else { "|| " };
        lines.push(format!("{or}(Method(`{method}`) && ("));
        for (i, matcher) in matchers.iter().enumerate() {
            lines.push(if i == 0 { matcher.clone() } else { format!("|| {matcher}") });
        }
        lines.push("))".to_owned());
    }
    lines.join("\n")
}

/// A word that names no command: the commands are listed and the process exits with 1.
fn unknown(name: &str) {
    eprintln!("Unknown command: {name}\n\nCommands:");
    let builtin = [
        ("health", "Exit 0 when the local server answers"),
        ("assets", "Exit 0 when the image has every file the server reads"),
        ("routes", "Print the routes served by this binary"),
        ("spec-routes", "Print route metadata for SDK generation"),
        ("specs", "Print one OpenAPI document or write a specification family"),
        ("traefik", "Print the Traefik matcher of the routes the router sends here"),
    ];
    let tasks = appwrite_server::task::TASKS.iter().map(|task| (task.name(), task.description()));
    for (name, description) in builtin.into_iter().chain(tasks) {
        eprintln!("  {name:<12} {description}");
    }
    std::process::exit(1);
}

/// Runs an operator command to its end; an error is printed and exits with 1.
fn run(task: &dyn Task) {
    let arguments: Vec<String> = std::env::args().skip(2).collect();
    if let Err(error) = appwrite_core::process::runtime(1).block_on(task.run(&arguments)) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn serve() {
    // SAFETY: the process has one thread until the runtime is built below.
    unsafe { appwrite_core::process::init() };
    let workers = appwrite_core::config::env_int("_APP_CPU_NUM", appwrite_core::config::cpus() as i64).max(1) as usize;
    let runtime = appwrite_core::process::runtime(workers);

    runtime.block_on(async move {
        let mut config = Config::from_env();
        appwrite_server::scope(&mut config, &std::env::var("_APP_RUST_MODULES").unwrap_or_default());
        let development = config.development;
        let state = match State::new(config, Arc::new(DefaultHooks)).await {
            Ok(s) => Arc::new(s),
            Err(e) => {
                tracing::error!(error = %e, "startup failed");
                std::process::exit(1);
            }
        };
        let platform = runtime_modules()
            .filter(|(_, routing)| development || !matches!(routing, Routing::Development(_)))
            .fold(Platform::new(state.clone()), |platform, (module, _)| platform.module(module));
        tracing::info!(workers, "appwrite rust api starting");
        let served = appwrite_core::process::serve(&state, platform.into_service()).await;
        appwrite_core::process::finish(&state, served).await;
    });
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use appwrite_core::platform::Route;
    use appwrite_server::{MODULES, Routing};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    /// `rule` as Traefik reads it: whitespace collapsed, none inside parentheses.
    fn normalised(rule: &str) -> String {
        let mut rule = rule.split_whitespace().collect::<Vec<_>>().join(" ");
        loop {
            let tightened = rule.replace("( ", "(").replace(" )", ")");
            if tightened == rule {
                return rule;
            }
            rule = tightened;
        }
    }

    /// The `rule` label of `router` as Compose reads it, through a `*alias` and a `>-` block.
    fn compose_rule(compose: &str, router: &str) -> String {
        let lines: Vec<&str> = compose.lines().collect();
        let key = format!("traefik.http.routers.{router}.rule:");
        let at = lines
            .iter()
            .position(|line| line.trim_start().starts_with(&key))
            .unwrap_or_else(|| panic!("the {router} router (labels as a map, `{key} ...`)"));
        let value = lines[at].trim_start()[key.len()..].trim();
        let at = match value.strip_prefix('*') {
            Some(anchor) => {
                let anchored = format!("&{anchor} ");
                lines
                    .iter()
                    .position(|line| line.contains(&anchored))
                    .unwrap_or_else(|| panic!("the anchor &{anchor} the {router} router names"))
            }
            None => at,
        };
        let indent = |line: &str| line.len() - line.trim_start().len();
        let head = lines[at];
        let value = head.split_once(':').map_or("", |(_, value)| value).trim();
        let value =
            value.strip_prefix('&').map_or(value, |anchored| anchored.split_once(' ').map_or("", |(_, rest)| rest));
        if value != ">-" {
            return value.to_owned();
        }
        lines[at + 1..]
            .iter()
            .take_while(|line| !line.trim().is_empty() && indent(line) > indent(head))
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The `rule` label of `router` in a compose file whose labels are a list (`- key=value`).
    fn compose_list_rule(compose: &str, router: &str) -> String {
        let key = format!("- traefik.http.routers.{router}.rule=");
        compose
            .lines()
            .find_map(|line| line.trim_start().strip_prefix(&key))
            .unwrap_or_else(|| panic!("the {router} router (labels as a list, `{key}...`)"))
            .to_owned()
    }

    #[test]
    fn compose_routes_module_prefixes_on_both_entrypoints() {
        let prefixes = |modules: &[&str]| {
            modules.iter().map(|module| format!("PathPrefix(`/v1/{module}`)")).collect::<Vec<_>>().join(" || ")
        };
        let modules = ["account", "users", "teams", "databases", "tablesdb", "messaging", "functions", "sites"];
        let guard = "!HeaderRegexp(`x-appwrite-hostname`, `.+`)";

        // Development also routes Avatars, DocumentsDB, VectorsDB, Locale, Project, Proxy, Reviews, Console reads, Storage, S3, Videos,
        // Webhooks, monitors and escalations, and the Advisor, Alerts and Migrations reads, and accepts `localhost`.
        let development = std::fs::read_to_string(root().join("docker-compose.override.yml")).unwrap();
        let hosts =
            "(Host(`${_APP_DOMAIN:-localhost}`) || Host(`${_APP_CONSOLE_DOMAIN:-localhost}`) || Host(`localhost`))";
        let expected = format!(
            "{hosts} && ({} || PathPrefix(`/v1/avatars`) || PathPrefix(`/v1/locale`) || Path(`/v1/project`) || PathPrefix(`/v1/project/`) || PathPrefix(`/v1/proxy`) || PathPrefix(`/v1/reviews`) || PathPrefix(`/v1/console/scopes/`) || Path(`/v1/console/variables`) || Path(`/v1/console/oauth2-providers`) || PathPrefix(`/v1/console/templates/email/`) || Path(`/v1/console/resources`) || PathPrefix(`/v1/storage`) || PathPrefix(`/v1/s3`) || PathRegexp(`^/v1/vcs/(github|gitlab|gitea|bitbucket|origin|entire)/authorize$`) || PathPrefix(`/v1/vcs/installations`) || PathPrefix(`/v1/vcs/github/installations/`) || Path(`/v1/presences`) || PathPrefix(`/v1/presences/`) || Path(`/v1/notifications`) || PathPrefix(`/v1/notifications/`) || PathPrefix(`/v1/tokens/`) || PathPrefix(`/v1/videos`) || PathPrefix(`/v1/webhooks`) || PathRegexp(`^/v1/projects/[^/]+/webhooks`) || PathPrefix(`/v1/monitors`) || PathPrefix(`/v1/organization/escalations`) || (Method(`PATCH`) && PathRegexp(`^/v1/migrations/[^/]+$`)) || (Method(`POST`) && PathRegexp(`^/v1/migrations/(appwrite|firebase|nhost|supabase|csv/exports|json/exports)$`)) || (Method(`GET`) && (PathPrefix(`/v1/reports`) || PathPrefix(`/v1/alerts`) || PathRegexp(`^/v1/migrations/(nhost|supabase)/report$`) || Path(`/v1/migrations`))) || ((Method(`GET`) || Method(`DELETE`)) && PathRegexp(`^/v1/migrations/[^/]+$`))) && {guard}",
            prefixes(&[&modules[..5], &["documentsdb", "vectorsdb"], &modules[5..]].concat())
        );
        for router in ["appwrite_rust_http", "appwrite_rust_https"] {
            assert_eq!(normalised(&compose_rule(&development, router)), expected, "{router}");
        }

        // The self-hosted file routes the same modules plus Avatars, Storage, Locale, S3, Videos and Tokens on the configured domains.
        let self_hosted = std::fs::read_to_string(root().join("docker-compose.yml")).unwrap();
        let hosts = "(Host(`${_APP_DOMAIN:-localhost}`) || Host(`${_APP_CONSOLE_DOMAIN:-localhost}`))";
        let expected = format!(
            "{hosts} && ({} || PathPrefix(`/v1/avatars`) || PathPrefix(`/v1/storage`) || PathPrefix(`/v1/locale`) || PathPrefix(`/v1/s3`) || PathPrefix(`/v1/videos`) || Path(`/v1/presences`) || PathPrefix(`/v1/presences/`) || Path(`/v1/notifications`) || PathPrefix(`/v1/notifications/`) || PathPrefix(`/v1/tokens/`)) && {guard}",
            prefixes(&modules)
        );
        for router in ["appwrite_rust_http", "appwrite_rust_https"] {
            assert_eq!(normalised(&compose_list_rule(&self_hosted, router)), expected, "{router}");
        }
    }

    #[test]
    fn the_live_matcher_still_selects_individual_routes() {
        let live = super::traefik();
        assert!(live.contains("Method(`GET`)"));
        assert!(live.contains("Path(`/v1/teams`)"));
        assert!(live.contains("PathRegexp(`^/v1/tokens/[^/]+$`)"));
        assert!(live.contains("PathRegexp(`^/v1/tokens/buckets/[^/]+/files/[^/]+$`)"));
        assert!(live.contains("Path(`/v1/presences`)"));
        assert!(live.contains("PathRegexp(`^/v1/presences/[^/]+$`)"));
        assert!(live.contains("Path(`/v1/notifications`)"));
        assert!(live.contains("PathRegexp(`^/v1/notifications/[^/]+$`)"));
        assert!(!live.contains("PathPrefix("));
        for path in [
            "/v1/databases",
            "/v1/tablesdb",
            "/v1/functions",
            "/v1/sites",
            "/v1/health",
            "/v1/project",
            "/v1/projects",
            "/v1/reports",
            "/v1/alerts",
            "/v1/monitors",
            "/v1/organization/escalations",
            "/v1/migrations",
            "/v1/webhooks",
            "/v1/vcs/installations",
            "/v1/ping",
            "/v1/proxy",
            "/v1/reviews",
            "/v1/console/resources",
            "/v1/console/variables",
            "/v1/console/oauth2-providers",
            "/v1/console/templates/email",
            "/v1/console/scopes",
            "/v1/mock",
        ] {
            assert!(!live.contains(path), "{path} must stay out of the live matcher");
        }
    }

    #[test]
    fn every_module_has_its_own_order() {
        let mut orders = std::collections::HashSet::new();
        for (module, routing) in super::runtime_modules() {
            let (Routing::Live(order) | Routing::Shadow(order) | Routing::Development(order)) = routing else {
                continue;
            };
            assert!(orders.insert(order), "{} repeats order {order}", module.name());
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
    fn php_declarations_are_documented_but_unreachable_in_rust() {
        let docs = super::spec::routes();
        let routes = super::routes(super::runtime_modules().map(|(module, _)| module));
        let mut count = 0;
        for (module, _) in MODULES {
            for route in module.routes().into_iter().filter(|route| !route.is_rust()) {
                count += 1;
                // An internal route that is ready has no contract; `spec::routes` requires PHP's.
                if route.spec().is_some() {
                    let exported = docs[module.name()].as_array().expect("missing module");
                    assert!(exported.iter().any(|entry| entry["name"] == route.name()), "{}", route.name());
                }
                for path in std::iter::once(route.path()).chain(route.aliases().iter().copied()) {
                    assert!(!routes.contains(&(route.method().to_string(), path)), "{path}");
                }
            }
        }
        assert!(count > 0);
    }

    /// `Platform::module` keeps a module's PHP paths without params from its Rust routes. Any other
    /// PHP path a Rust route also matches would be answered by Rust.
    #[test]
    fn no_rust_route_takes_a_php_path() {
        let catches = |rust: &str, php: &str| {
            let (rust, php): (Vec<_>, Vec<_>) = (rust.split('/').collect(), php.split('/').collect());
            rust.len() == php.len() && rust.iter().zip(&php).all(|(rust, php)| rust.starts_with(':') || rust == php)
        };
        assert!(catches("/v1/sites/:siteId", "/v1/sites/frameworks"));
        // `_APP_RUST_MODULES=ready` serves the ready routes too.
        for ready in [false, true] {
            let served = |route: &Route| route.is_rust() || (ready && route.is_ready());
            let paths = |route: &Route| std::iter::once(route.path()).chain(route.aliases().iter().copied());
            let rust: Vec<_> = super::runtime_modules()
                .flat_map(|(module, _)| module.routes())
                .filter(served)
                .flat_map(|route| paths(&route).map(|path| (route.method().to_string(), path)).collect::<Vec<_>>())
                .collect();
            for (module, routing) in MODULES {
                for route in module.routes().into_iter().filter(|route| !served(route)) {
                    for php in paths(&route) {
                        let method = route.method().to_string();
                        let kept = *routing != Routing::Php && !php.contains(':');
                        let taken = rust.iter().find(|(m, path)| !kept && *m == method && catches(path, php));
                        assert!(taken.is_none(), "{method} {php} is PHP's, but Rust's {taken:?} matches it");
                    }
                }
            }
        }
    }

    #[test]
    fn the_routes_command_lists_every_module_s_routes() {
        let routes = super::routes(super::runtime_modules().map(|(module, _)| module));
        for path in [
            "/v1/locale",
            "/v1/projects/:projectId/stages",
            "/v1/avatars/qr",
            "/v1/avatars/initials",
            "/v1/avatars/flags/:code",
            "/v1/avatars/browsers/:code",
            "/v1/avatars/credit-cards/:code",
            "/v1/avatars/image",
            "/v1/avatars/favicon",
            "/v1/avatars/screenshots",
            "/v1/avatars/photo",
            "/v1/avatars/teams/:teamId/photo",
            "/v1/locale/codes",
            "/v1/locale/currencies",
            "/v1/locale/languages",
            "/v1/locale/continents",
            "/v1/locale/countries",
            "/v1/locale/countries/eu",
            "/v1/locale/countries/phones",
            "/v1/users",
            "/v1/proxy/rules",
            "/v1/proxy/rules/:ruleId",
            "/v1/teams",
            "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
            "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
            "/v1/storage/buckets/:bucketId/files/:fileId",
            "/v1/health",
            "/v1/health/version",
            "/v1/health/anti-virus",
            "/v1/health/cache",
            "/v1/health/pubsub",
            "/v1/health/db",
            "/v1/health/geo",
            "/v1/health/time",
            "/v1/health/usage",
            "/v1/functions/:functionId/executions",
            "/v1/reviews",
            "/v1/reviews/:reviewId",
            "/v1/reviews/:reviewId/events",
            "/v1/reviews/authors",
            "/v1/reviews/categories",
            "/v1/reviews/learnings",
            "/v1/reviews/repositories",
            "/v1/reviews/summary",
            "/v1/videos",
            "/v1/videos/codecs",
            "/v1/videos/:videoId/outputs/hls/master.m3u8",
            "/v1/videos/:videoId/outputs/dash/master.mpd",
            "/v1/console/resources",
            "/v1/console/variables",
            "/v1/console/oauth2-providers",
            "/v1/console/templates/email/:templateId",
            "/v1/console/scopes/project",
            "/v1/console/scopes/organization",
            "/v1/messaging/topics/:topicId/subscribers",
            "/v1/sites/:siteId/logs",
        ] {
            assert!(routes.iter().any(|(method, p)| method == "GET" && *p == path), "GET {path} is not listed");
        }
    }
}
