//! The modules the Appwrite Rust API serves, and where the router sends each: shared by the
//! binary and the tests that check every route against PHP's.

use std::sync::LazyLock;

use appwrite_core::platform::{Module, Route};

mod http;
pub mod task;

/// Whether the router sends a module's routes to this binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    Live(u8),
    /// PHP serves it; only a shadow tee sends it here.
    Shadow(u8),
    /// Served in development only (`_APP_ENV=development`), to this process's own requests:
    /// the router never sends it here.
    Development(u8),
    /// Documentation only. PHP handles the requests.
    Php,
}

/// A PHP service reserves its specification position while its declarations migrate.
struct PhpService(&'static str, &'static [Route]);

impl Module for PhpService {
    fn name(&self) -> &'static str {
        self.0
    }

    fn routes(&self) -> Vec<Route> {
        self.1.to_vec()
    }
}

/// general.php registers ping before Appwrite initializes its modules.
/// The numbers preserve HTTP registration precedence and the generated Traefik rule.
pub const MODULES: &[(&dyn Module, Routing)] = &[
    (&appwrite_ping::Ping, Routing::Shadow(17)),
    (&appwrite_account::Account, Routing::Live(1)),
    (&appwrite_avatars::Avatars, Routing::Live(14)),
    (&appwrite_databases::Databases, Routing::Shadow(3)),
    (&appwrite_projects::Projects, Routing::Shadow(15)),
    (&appwrite_presences::Presences, Routing::Live(18)),
    (&appwrite_functions::Functions, Routing::Shadow(5)),
    (&PhpService("graphql", http::graphql::ROUTES), Routing::Php),
    (&appwrite_health::Health, Routing::Shadow(8)),
    (&appwrite_locale::Locale, Routing::Live(10)),
    (&appwrite_messaging::Messaging, Routing::Live(6)),
    (&appwrite_account::mock::Mock, Routing::Development(9)),
    (&appwrite_notifications::Notifications, Routing::Live(20)),
    (&appwrite_sites::Sites, Routing::Shadow(7)),
    (&appwrite_console::Console, Routing::Shadow(13)),
    (&appwrite_proxy::Proxy, Routing::Shadow(11)),
    (&appwrite_s3::S3, Routing::Live(16)),
    (&appwrite_teams::Teams, Routing::Live(2)),
    (&appwrite_tokens::Tokens, Routing::Live(27)),
    (&appwrite_users::Users, Routing::Live(0)),
    (&PhpService("usage", http::usage::ROUTES), Routing::Php),
    (&appwrite_storage::Storage, Routing::Live(4)),
    (&appwrite_vcs::Installations, Routing::Shadow(28)),
    (&appwrite_vcs::Vcs, Routing::Shadow(19)),
    (&appwrite_webhooks::Webhooks, Routing::Shadow(25)),
    (&appwrite_migrations::Migrations, Routing::Shadow(23)),
    (&PhpService("organization", http::organization::ROUTES), Routing::Shadow(26)),
    (&appwrite_project::Project, Routing::Shadow(21)),
    (&appwrite_advisor::Advisor, Routing::Shadow(24)),
    (&appwrite_reviews::Reviews, Routing::Shadow(12)),
    (&appwrite_videos::Videos, Routing::Live(29)),
    (&appwrite_alerts::Alerts, Routing::Shadow(22)),
];

/// Modules whose PHP actions are deleted: only Rust serves them, and nothing is left for its
/// fallback to send their declined requests to. Retiring a module is one entry here.
pub const RETIRED: &[&str] = &[
    "users",
    "storage",
    "teams",
    "locale",
    "s3",
    "avatars",
    "messaging",
    "videos",
    "tokens",
    "presences",
    "notifications",
];

/// The routes whose PHP actions are deleted one by one, as `METHOD path`, in modules that may keep
/// other PHP routes. PHP reads the same file.
pub static RETIRED_ROUTES: LazyLock<Vec<String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../app/config/retired-routes.json"))
        .expect("app/config/retired-routes.json is a list of strings")
});

/// Whether `route` is one of [`RETIRED_ROUTES`].
pub fn is_retired_route(route: &Route) -> bool {
    let name = format!("{} {}", route.method(), route.path());
    RETIRED_ROUTES.contains(&name)
}

/// Applies `_APP_RUST_MODULES` to `config`. `retired` serves the [`RETIRED`] modules and
/// [`RETIRED_ROUTES`] only: everything else is declined (`_APP_RUST_ROUTES_DISABLED`) for the fallback to send to PHP, as the
/// PHP E2E lanes run. Unset or `all`, every module runs. `ready` is `all` and, in development
/// only, the routes PHP still serves whose Rust handler is complete. Always, a declined request of a
/// retired module is answered here rather than sent to PHP (`_APP_RUST_FALLBACK_RETIRED`).
pub fn scope(config: &mut appwrite_core::config::Config, modules: &str) {
    if modules.eq_ignore_ascii_case("retired") {
        for (module, _) in runtime_modules() {
            if RETIRED.contains(&module.name()) {
                continue;
            }
            let routes = module.routes();
            if !routes.iter().any(is_retired_route) {
                disable(config, module.name().to_owned());
                continue;
            }
            for route in routes.iter().filter(|route| route.is_rust() && !is_retired_route(route)) {
                disable(config, format!("{} {}", route.method(), route.path()));
            }
        }
    }
    if modules.eq_ignore_ascii_case("ready") {
        config.ready_routes = config.development;
        if !config.development {
            tracing::warn!("_APP_RUST_MODULES=ready is for development only: serving `all`");
        }
    }
    let partial = runtime_modules()
        .filter(|(module, _)| !RETIRED.contains(&module.name()))
        .flat_map(|(module, _)| module.routes())
        .filter(is_retired_route)
        .map(|route| format!("{} {}", route.method(), route.path()));
    for entry in RETIRED.iter().map(|module| (*module).to_owned()).chain(partial) {
        if !config.fallback_retired.contains(&entry) {
            config.fallback_retired.push(entry);
        }
    }
}

fn disable(config: &mut appwrite_core::config::Config, entry: String) {
    if !config.routes_disabled.contains(&entry) {
        config.routes_disabled.push(entry);
    }
}

/// Keep HTTP precedence stable as declarations are added to the specification.
pub fn runtime_modules() -> impl Iterator<Item = (&'static dyn Module, Routing)> {
    let mut modules = MODULES.iter().copied().filter(|(_, routing)| *routing != Routing::Php).collect::<Vec<_>>();
    modules.sort_by_key(|(_, routing)| match routing {
        Routing::Live(order) | Routing::Shadow(order) | Routing::Development(order) => *order,
        Routing::Php => unreachable!(),
    });
    modules.into_iter()
}
