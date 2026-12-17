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
//!   appwrite-rust spec-routes print route metadata for SDK generation
//!   appwrite-rust traefik    print the Traefik matcher of the routes the router sends here

mod spec;

use std::sync::Arc;

use appwrite_core::config::Config;
use appwrite_core::platform::{DefaultHooks, Module, Platform, State};
use appwrite_server::{Routing, runtime_modules};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "health" => std::process::exit(appwrite_health::probe()),
        "routes" => {
            for (method, path) in routes(runtime_modules().map(|(module, _)| module)) {
                println!("{method} {path}");
            }
        }
        "spec-routes" => println!("{}", spec::routes()),
        "traefik" => println!("{}", traefik()),
        _ => serve(),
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

fn serve() {
    // SAFETY: the process has one thread until the runtime is built below.
    unsafe { appwrite_core::process::init() };
    let workers = appwrite_core::config::env_int("_APP_CPU_NUM", appwrite_core::config::cpus() as i64).max(1) as usize;
    let runtime = appwrite_core::process::runtime(workers);

    runtime.block_on(async move {
        let config = Config::from_env();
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
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use appwrite_server::{MODULES, Routing};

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

    fn traefik_rule() -> Rule {
        let compose = std::fs::read_to_string(root().join("docker-compose.override.yml")).unwrap();
        // Compose's escape of a literal `$`.
        let rule_of = |router: &str| normalised(&compose_rule(&compose, router)).replace("$$", "$");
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
                if let Some((_, rest)) = source
                    .split_once("setHttpMethod(Action::HTTP_REQUEST_METHOD_")
                    .or_else(|| source.split_once("setHttpMethod(self::HTTP_REQUEST_METHOD_"))
                {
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

    /// Compose exercises these routes before the database module goes live.
    fn compose_only() -> BTreeSet<(String, &'static str)> {
        use appwrite_core::platform::Module;
        appwrite_databases::Databases
            .routes()
            .into_iter()
            .filter(|route| {
                matches!(
                    route.name(),
                    "createDatabasesTransaction"
                        | "createTransaction"
                        | "createDatabasesTransactionOperations"
                        | "createOperations"
                        | "createDocument"
                        | "createRow"
                        | "createDocumentsQuery"
                        | "createRowsQuery"
                        | "upsertDocument"
                        | "incrementDocumentAttribute"
                        | "decrementDocumentAttribute"
                        | "upsertRow"
                        | "incrementRowColumn"
                        | "decrementRowColumn"
                        | "getDatabasesTransaction"
                        | "getTransaction"
                        | "listDatabasesTransactions"
                        | "listTransactions"
                        | "listDatabases"
                        | "getDatabase"
                        | "listTablesDatabases"
                        | "getTablesDatabase"
                        | "listCollections"
                        | "getCollection"
                        | "listTables"
                        | "getTable"
                        | "listAttributes"
                        | "listDocuments"
                        | "listRows"
                        | "getDocument"
                        | "getRow"
                        | "getAttribute"
                        | "listColumns"
                        | "getColumn"
                        | "listIndexes"
                        | "getIndex"
                        | "listColumnIndexes"
                        | "getColumnIndex"
                )
            })
            .map(|route| (route.method().to_string(), route.path()))
            .collect()
    }

    #[test]
    fn the_compose_rule_matches_live_and_test_routes() {
        let compose = std::fs::read_to_string(root().join("docker-compose.override.yml")).unwrap();
        let live = super::traefik();
        for path in ["/v1/databases", "/v1/tablesdb"] {
            assert!(!live.contains(path), "{path} must stay out of the live matcher");
        }
        let mut routes = super::live_routes();
        routes.extend(compose_only());
        let printed = super::matcher(&routes).replace('$', "$$");
        let lines: Vec<&str> = compose.lines().map(str::trim).collect();
        let printed_lines: Vec<&str> = printed.lines().collect();
        assert!(
            lines.windows(printed_lines.len()).any(|window| window == printed_lines.as_slice()),
            "Compose must match the generated live and test routes: {printed}"
        );
        let generated = normalised(&printed);
        for router in ["appwrite_rust_http", "appwrite_rust_https"] {
            let rule = normalised(&compose_rule(&compose, router));
            assert!(
                rule.contains(&format!(" && ({generated}) && ")),
                "{router}: expected live and test routes: {printed}"
            );
        }
    }

    #[test]
    fn traefik_sends_rust_exactly_the_live_and_test_routes() {
        let test_routes = compose_only();
        let rule = traefik_rule();
        assert!(!rule.methods.is_empty(), "the rule matches no path");
        let php: BTreeSet<(String, String)> =
            php_routes().into_iter().filter(|(method, path)| rule.routes(method, path)).collect();
        let mut rust = BTreeSet::new();
        for &(module, routing) in MODULES {
            for (method, path) in super::routes(std::iter::once(module)) {
                if matches!(routing, Routing::Live(_))
                    || (matches!(routing, Routing::Shadow(_)) && test_routes.contains(&(method.clone(), path)))
                {
                    rust.insert((method, path.to_owned()));
                } else {
                    assert!(!rule.routes(&method, path), "{method} {path} of {} reaches Rust", module.name());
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

    /// The Storage writes and push stay on PHP, and so does the S3 API.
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
            "/v1/storage/buckets/:bucketId/files/:fileId/download",
            "/v1/storage/buckets/:bucketId/files/:fileId/view",
            "/v1/storage/buckets/:bucketId/files/:fileId/preview",
        ] {
            assert!(rule.routes("GET", path), "GET {path} reaches Rust");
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
    fn php_declarations_are_documented_but_unreachable_in_rust() {
        let docs = super::spec::routes();
        let routes = super::routes(super::runtime_modules().map(|(module, _)| module));
        let mut count = 0;
        for (module, _) in MODULES {
            for route in module.routes().into_iter().filter(|route| !route.is_rust()) {
                count += 1;
                let exported = docs[module.name()].as_array().expect("missing module");
                assert!(exported.iter().any(|entry| entry["name"] == route.name()), "{}", route.name());
                for path in std::iter::once(route.path()).chain(route.aliases().iter().copied()) {
                    assert!(!routes.contains(&(route.method().to_string(), path)), "{path}");
                }
            }
        }
        assert!(count > 0);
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
