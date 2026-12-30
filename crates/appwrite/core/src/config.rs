//! Process configuration from `_APP_*` environment variables.
//!
//! Read once at startup; values follow PHP `System::getEnv` semantics
//! (unset, empty or `"0"` means "use the default").

use std::path::PathBuf;
use std::time::Duration;

use utopia_system::{env, env_or, env_raw};

/// Shared static data for the HTTP server and offline spec generation.
pub fn assets_root() -> PathBuf {
    PathBuf::from(env_or("_APP_RUST_ASSETS", "/usr/src/code").as_ref())
}

/// Documentation links and contact address for CLI spec generation.
pub fn spec_contacts() -> (String, String) {
    (
        env_or("_APP_HOME", "https://appwrite.io").into_owned(),
        env_or("_APP_SYSTEM_TEAM_EMAIL", "team@appwrite.io").into_owned(),
    )
}

/// An integer setting: the variable (trimmed) when it is set, not empty or
/// `"0"`, and an integer; `default` otherwise.
pub fn env_int(name: &str, default: i64) -> i64 {
    env(name).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// Read one project's share as a whole percentage. Leave capacity for other
/// projects and fall back to the original quarter for invalid settings.
pub fn project_share_percent(raw: &dyn Fn(&str) -> Option<String>) -> usize {
    raw("_APP_RUST_DB_PROJECT_SHARE_PERCENT")
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|value| (1..=99).contains(value))
        .unwrap_or(crate::share::DEFAULT_PERCENT)
}

/// PHP's connection budget for one instance (`app/init/registers.php`): its workers split it, the
/// Rust API's one pool takes it whole.
pub fn instance_connections(max: i64, clients: i64) -> usize {
    (max / clients.max(1)).max(1) as usize
}

/// Number of CPUs available to the process (sizes the Rust runtime's
/// worker and connection pools).
pub fn cpus() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

/// Database connection settings for one pool.
#[derive(Debug, Clone)]
pub struct DatabaseDsn {
    pub name: String,
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub database: String,
}

/// The databases of a product that keeps its collections apart from the projects' own.
#[derive(Debug, Clone)]
pub struct ProductDatabases {
    /// `documentsdb` or `vectorsdb`: the database type, and the prefix of its pools' names.
    pub name: &'static str,
    pub databases: Vec<DatabaseDsn>,
    /// The pools whose tables projects share.
    pub shared_tables: Vec<String>,
    /// The pools of every region, by names that carry it.
    pub keys: Vec<String>,
    /// The pool every new database goes to, where it is among those to choose from.
    pub preferred: String,
    /// The scheme of a new database's DSN.
    pub scheme: String,
}

/// Redis connection settings.
#[derive(Debug, Clone)]
pub struct RedisDsn {
    /// The variable the settings come from, for boot errors.
    pub source: String,
    /// The DSN's scheme; empty when the variable is not a DSN. `redis` and
    /// `redis-multiplexing` are both a multiplexed connection here.
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub password: Option<String>,
    /// How long connecting may take, `None` for no limit.
    pub connect_timeout: Option<Duration>,
    /// How long a reply may take, `None` for no limit.
    pub read_timeout: Option<Duration>,
}

/// PHP's seconds as a Redis timeout: zero or less is no limit.
fn redis_timeout(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds).ok().filter(|timeout| !timeout.is_zero())
}

impl RedisDsn {
    /// The `redis://` URL, credentials percent-encoded: a password with `/`,
    /// `?`, `#` or `@` stays the password (the client decodes it).
    pub fn url(&self) -> String {
        let encode = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
        let auth = match (&self.user, &self.password) {
            (Some(u), Some(p)) => format!("{}:{}@", encode(u), encode(p)),
            (None, Some(p)) => format!(":{}@", encode(p)),
            _ => String::new(),
        };
        format!("redis://{auth}{}:{}/", self.host, self.port)
    }

    /// The `entry` of a `name=dsn` connection list such as
    /// `_APP_CONNECTIONS_CACHE`, the one Cloud's `app/init/registers.php`
    /// connects to. An empty user or password is none. The timeouts are the DSN's `connectTimeout`
    /// and `readTimeout`, 2 seconds without them (`createRedisResource()` there).
    fn from_connections(source: &str, list: &str, entry: Entry) -> Self {
        let dsn = entry.dsn(list);
        let text = |b: Option<&[u8]>| b.filter(|b| !b.is_empty()).map(|b| String::from_utf8_lossy(b).into_owned());
        let timeout = |parsed: &utopia_dsn::Dsn, name: &str| {
            let seconds = parsed.param(name).ok().flatten().map(php_std::format::str_to_float);
            redis_timeout(seconds.unwrap_or(2.0))
        };
        match utopia_dsn::Dsn::parse(dsn) {
            Ok(parsed) => RedisDsn {
                source: source.to_owned(),
                scheme: parsed.scheme().to_owned(),
                host: parsed.host().to_owned(),
                port: parsed.port().unwrap_or(6379),
                user: text(parsed.user()),
                password: text(parsed.password()),
                connect_timeout: timeout(&parsed, "connectTimeout"),
                read_timeout: timeout(&parsed, "readTimeout"),
            },
            Err(_) => RedisDsn {
                source: source.to_owned(),
                scheme: String::new(),
                host: String::new(),
                port: 6379,
                user: None,
                password: None,
                connect_timeout: None,
                read_timeout: None,
            },
        }
    }

    /// Whether the scheme is a Redis server this process can connect to.
    pub fn is_redis(&self) -> bool {
        matches!(self.scheme.as_str(), "redis" | "redis-multiplexing")
    }

    /// Whether the DSN is `none://`: the concern is off, as Cloud's
    /// `app/init/registers.php` builds its `cache`, `pubsub` and `timelimit`
    /// connections for it (nothing cached, published or counted).
    pub fn is_none(&self) -> bool {
        self.scheme == "none"
    }
}

/// The entry of a `name=dsn[,name=dsn]` connection list that Cloud's
/// `app/init/registers.php` connects to.
#[derive(Debug, Clone, Copy)]
enum Entry {
    /// `explode(',', ...)[0]`: the cache, the abuse limits.
    First,
    /// A `multiple => false` connection: every entry registers a pool under
    /// the connection's own name, so the last one with a DSN replaces the
    /// others (the lock, pubsub and console connections).
    Last,
    /// The entry of this name (`publisher_queue`), else the first.
    Named(&'static str),
}

impl Entry {
    /// The DSN of this entry of `list`, trimmed; empty when there is none.
    fn dsn(self, list: &str) -> &str {
        let entries = || list.split(',').map(|entry| entry.split_once('=').unwrap_or((entry, "")));
        let first = || entries().next().map_or("", |(_, dsn)| dsn);
        let dsn = match self {
            Entry::First => first(),
            Entry::Last => entries().rfind(|(_, dsn)| !dsn.is_empty()).map_or("", |(_, dsn)| dsn),
            Entry::Named(name) => entries().find(|(n, _)| n.trim() == name).map_or_else(first, |(_, dsn)| dsn),
        };
        dsn.trim()
    }
}

/// The Redis servers of each concern. Each is `_APP_REDIS_*` unless Cloud's
/// connection variable for it is set (`app/init/registers.php` in Cloud).
#[derive(Debug, Clone)]
pub struct RedisServers {
    /// `_APP_CONNECTIONS_CACHE`: the cache the databases share; `none://`
    /// caches nothing.
    pub cache: RedisDsn,
    /// `_APP_CONNECTIONS_TIMELIMIT`, else the cache's: the abuse limits;
    /// `none://` counts nothing.
    pub abuse: RedisDsn,
    /// `_APP_CONNECTIONS_LOCKS` (Redis only, as in PHP).
    pub locks: RedisDsn,
    /// `_APP_CONNECTIONS_PUBSUB`: realtime fan-out; `none://` publishes
    /// nothing.
    pub pubsub: RedisDsn,
    /// `_APP_CONNECTIONS_QUEUE`: the queues PHP workers consume. A broker
    /// other than Redis (Cloud's `nats`) leaves the publisher off.
    pub queue: RedisDsn,
}

impl RedisServers {
    /// Each concern's server: `var(name)` for each connection variable,
    /// `fallback` (`_APP_REDIS_*`) for those unset.
    fn new(fallback: RedisDsn, var: impl Fn(&str) -> Option<String>) -> Self {
        let server = |names: &[&str], entry: Entry| {
            names
                .iter()
                .find_map(|name| var(name).map(|list| RedisDsn::from_connections(name, &list, entry)))
                .unwrap_or_else(|| fallback.clone())
        };
        RedisServers {
            cache: server(&["_APP_CONNECTIONS_CACHE"], Entry::First),
            abuse: server(&["_APP_CONNECTIONS_TIMELIMIT", "_APP_CONNECTIONS_CACHE"], Entry::First),
            locks: server(&["_APP_CONNECTIONS_LOCKS"], Entry::Last),
            pubsub: server(&["_APP_CONNECTIONS_PUBSUB"], Entry::Last),
            queue: server(&["_APP_CONNECTIONS_QUEUE"], Entry::Named("queue")),
        }
    }
}

/// `SigningKey::current()` and `SigningKey::accepted()`, from the variables `raw` reads
/// (`env_raw`): the key new tokens are signed with, and the keys a token is verified against,
/// current first, without duplicates or empty ones.
///
/// `_APP_SIGNING_KEY_V<_APP_SIGNING_KEY_CURRENT>` signs, and it is an error when it is not set:
/// the encryption key never signs. The signing keys from `_APP_SIGNING_KEY_OLDEST` up to the
/// first missing one verify, then, for tokens signed before the signing key, the
/// `_APP_OPENSSL_KEY_V<n>` from `_APP_OPENSSL_KEY_OLDEST` up to `_APP_OPENSSL_KEY_CURRENT`, never
/// above.
pub fn signing_keys(raw: &dyn Fn(&str) -> Option<String>) -> Result<(String, Vec<String>), String> {
    let or = |name: &str, default: &str| utopia_system::env_value(raw(name)).unwrap_or_else(|| default.to_owned());
    let key = |family: &str, version: &str| raw(&format!("_APP_{family}_KEY_V{version}")).unwrap_or_default();
    // `(int)` of the variable: a non-numeric value is 0.
    let int = |name: &str| php_std::format::str_to_int(or(name, "1").as_bytes());

    let version = or("_APP_SIGNING_KEY_CURRENT", "1");
    let current = key("SIGNING", &version);
    if current.is_empty() {
        return Err(format!("_APP_SIGNING_KEY_V{version} is not set. Set it to sign tokens."));
    }

    let mut keys = vec![current.clone()];
    let mut version = int("_APP_SIGNING_KEY_OLDEST");
    loop {
        let found = key("SIGNING", &version.to_string());
        if found.is_empty() {
            break;
        }
        keys.push(found);
        version += 1;
    }
    // Tokens signed before the signing key, never with a version above current
    keys.push(key("OPENSSL", &or("_APP_OPENSSL_KEY_CURRENT", "1")));
    for version in int("_APP_OPENSSL_KEY_OLDEST")..=int("_APP_OPENSSL_KEY_CURRENT") {
        keys.push(key("OPENSSL", &version.to_string()));
    }

    let mut accepted: Vec<String> = Vec::new();
    for key in keys {
        if !key.is_empty() && !accepted.contains(&key) {
            accepted.push(key);
        }
    }
    Ok((current, accepted))
}

/// Decode and transform limits from PHP's image resource policy.
#[derive(Debug, Clone)]
pub struct AvatarLimits {
    pub width: u64,
    pub height: u64,
    pub memory: u64,
}

impl AvatarLimits {
    fn from_env() -> Self {
        let limit = |name: &str, default: u64| {
            env(name)
                .map(|value| php_std::format::str_to_float(value.trim().as_bytes()) as i64)
                .filter(|value| *value > 0)
                .map_or(default, |value| value as u64)
        };
        Self {
            width: limit("_APP_IMAGES_LIMIT_WIDTH", 50_000),
            height: limit("_APP_IMAGES_LIMIT_HEIGHT", 50_000),
            memory: limit("_APP_IMAGES_LIMIT_MEMORY", 576 * 1024 * 1024),
        }
    }
}

/// How log lines are written: `_APP_RUST_LOG_FORMAT`, `text` (the default) or `json` (one object
/// a line, with the request's span fields).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    #[default]
    Text,
    Json,
}

impl LogFormat {
    /// The format `value` names: `json` (any case), or `text` for anything else.
    pub fn parse(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(value) if value.eq_ignore_ascii_case("json") => LogFormat::Json,
            _ => LogFormat::Text,
        }
    }

    /// `_APP_RUST_LOG_FORMAT`.
    pub fn from_env() -> Self {
        Self::parse(env("_APP_RUST_LOG_FORMAT").as_deref())
    }
}

/// The access log's settings ([`crate::telemetry::log_access`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AccessLog {
    /// `_APP_RUST_ACCESS_LOG_SAMPLE_AUTHENTICATED_2XX_GET`: the share, 0 to 1, of the successful
    /// `GET`s a credential (session, JWT, key) authenticated that are logged. 1, the default, logs
    /// them all; every other request, a guest's included, is always logged.
    pub sample_authenticated_2xx_get: f64,
}

impl AccessLog {
    /// `Some` when `_APP_RUST_ACCESS_LOG` is `enabled` (or `true`, `1`); `raw` reads a variable.
    pub fn from_env(raw: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        let enabled = raw("_APP_RUST_ACCESS_LOG")
            .is_some_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "enabled" | "true" | "1"));
        // Read raw so the literal "0" logs none of them.
        let sample_authenticated_2xx_get = raw("_APP_RUST_ACCESS_LOG_SAMPLE_AUTHENTICATED_2XX_GET")
            .and_then(|value| value.trim().parse::<f64>().ok())
            .filter(|value| (0.0..=1.0).contains(value))
            .unwrap_or(1.0);
        enabled.then_some(Self { sample_authenticated_2xx_get })
    }
}

/// All configuration used by the Rust API.
#[derive(Debug, Clone)]
pub struct Config {
    pub development: bool,
    pub avatar_limits: AvatarLimits,
    /// The build's version: `_APP_VERSION`, which a Cloud image sets to its release tag, or
    /// [`crate::VERSION`] when it is not set.
    pub version: String,
    pub edition: String,
    pub locale: String,
    pub region: String,
    pub openssl_key_v1: String,
    /// `SigningKey::current()`: the key new tokens are signed with ([`signing_keys`]).
    pub signing_key: String,
    /// `SigningKey::accepted()`: the keys tokens are verified against, current first
    /// ([`signing_keys`]).
    pub signing_keys: Vec<String>,
    pub domain: String,
    pub console_domain: String,
    pub migration_host: Option<String>,
    /// `app/config/platform.php`, as PHP's function messages carry it.
    pub platform: serde_json::Value,
    pub console_url: String,
    pub console_schemas: Vec<String>,
    pub force_https: bool,
    pub trusted_headers: Vec<String>,
    pub trusted_proxies: Vec<String>,
    pub compression: bool,
    pub compression_min_size: usize,
    pub response_format: Option<String>,
    pub databases: Vec<DatabaseDsn>,
    pub shared_tables: Vec<String>,
    pub product_databases: Vec<ProductDatabases>,
    pub redis: RedisServers,
    /// `_APP_DATABASE_PLATFORM_NAMESPACE`: the platform database's table
    /// prefix (`_console`; Cloud's is `console15x`).
    pub platform_namespace: String,
    /// `_APP_CACHE_NAMESPACE`: prefixed to every cache key, as
    /// `$cache->withNamespace()` does (empty; Cloud's is `v2:`).
    pub cache_namespace: String,
    /// `_APP_CACHE_CODEC`: the format shared cache entries are written in
    /// (`igbinary` when empty, `json` or `msgpack`); every format is read.
    /// Cloud sets it with Cloud PHP's `Cloud\Cache::codec()`, which reads the
    /// same variable. CE PHP always writes igbinary, so leave it unset on CE.
    pub cache_codec: String,
    /// Milliseconds after a dedicated database purge during which Redis refuses leased refills.
    /// CE PHP leaves this at zero. All peers sharing a cache should agree.
    pub dedicated_cache_lease_grace_ms: i64,
    /// Whether a database's cache keys carry the host of its connections
    /// instead of its pool's name. CE's factory names each pooled adapter
    /// after its pool; Cloud's does not, so its keys carry the DSN's host.
    pub connection_hostnames: bool,
    /// Where the image installs server-ce's `app/init/database/filters.php`:
    /// the path PHP's filter signatures carry, and so the document cache
    /// keys (`database::filters::register`). A property of the image, not
    /// read from the environment: [`filters::FILTERS_PHP`] in CE's; a binary
    /// built for another layout sets its own.
    ///
    /// [`filters::FILTERS_PHP`]: crate::database::filters::FILTERS_PHP
    pub filters_path: String,
    pub usage_stats: bool,
    /// ClamAV host and port for Health. Keep invalid ports local to the probe.
    pub antivirus_endpoint: Option<(String, String)>,
    pub abuse: bool,
    pub pwned_dsn: String,
    /// A geo service to ask where IPs are in place of the embedded database. No environment
    /// variable sets it: a test's fake service does.
    pub geo_endpoint: Option<String>,
    /// `_APP_GEO_SECRET`: the secret of that service and of an edition's ([`ProjectPhase::geo_secret`]).
    ///
    /// [`ProjectPhase::geo_secret`]: crate::platform::ProjectPhase::geo_secret
    pub geo_secret: Option<String>,
    pub assets: PathBuf,
    /// `APP_STORAGE_CACHE`: the response cache's files (`app-<projectId>/<key>`).
    pub storage_cache: PathBuf,
    /// `_APP_AUTOGRAVITY_HOST`: empty when automatic preview gravity is disabled.
    pub autogravity_host: String,
    pub port: u16,
    pub db_pool_size: usize,
    /// `_APP_RUST_DB_PROJECT_SHARE_PERCENT` limits one project's concurrent list
    /// reads per pool. Whole percentages 1–99, default 25. At least one permit.
    pub db_project_share_percent: usize,
    /// `_APP_RUST_REDIS_CONNECTIONS`: the cache's connections, each command on the next. One by
    /// default: at 16 to 64 commands in flight, more connections cost more CPU per command than
    /// they save in latency.
    pub redis_connections: usize,
    pub statement_timeout: Duration,
    /// `_APP_TELEMETRY_ENDPOINT_METRICS`.
    pub telemetry_endpoint: Option<String>,
    /// `_APP_TELEMETRY_SERVICE_NAME`.
    pub telemetry_service: String,
    /// `_APP_LIMIT_DATABASE_BATCH`: the most documents a bulk write takes or answers with, without a plan.
    pub database_batch: i64,
    /// `_APP_RUST_SLOW_REQUEST_MS`; zero disables the log.
    pub slow_request: Duration,
    /// `_APP_RUST_LOG_FORMAT`: how log lines are written ([`LogFormat`]).
    pub log_format: LogFormat,
    /// `_APP_RUST_ACCESS_LOG` and `_APP_RUST_ACCESS_LOG_SAMPLE_AUTHENTICATED_2XX_GET`: one line
    /// for each request ([`crate::telemetry::log_access`], `AccessLayer` in
    /// `platform/layers.rs`); `None`, the default, writes none.
    pub access_log: Option<AccessLog>,
    /// Temporary Cloud create and PATCH verification fraction. Zero disables readback.
    pub create_readback_rate: f64,
    /// `_APP_RUST_FALLBACK_ENDPOINT`: the PHP API that serves what this process declines
    /// ([`crate::fallback`]); `None` answers the refusal.
    pub fallback: Option<String>,
    /// `_APP_RUST_FALLBACK_RETIRED`: modules (`users`) and routes (`GET /v1/users/:userId`)
    /// whose declined requests this process answers itself rather than sending to the
    /// fallback, comma-separated as `_APP_RUST_ROUTES_DISABLED`: a route family past its
    /// fallback's expiry ([`crate::fallback`]). A request declined for its host is still sent on.
    /// Empty, the default, retires nothing.
    pub fallback_retired: Vec<String>,
    /// `_APP_RUST_ROUTES_DISABLED`: modules (`databases`) and routes
    /// (`GET /v1/functions/:functionId`) declined as not implemented
    /// ([`crate::unported::Disabled`]), comma-separated.
    pub routes_disabled: Vec<String>,
    /// `_APP_RUST_MODULES=ready`: serves the routes whose Rust handler is complete while PHP
    /// still serves them ([`crate::platform::Serve::Ready`]). Only a development process does.
    pub ready_routes: bool,
    /// `_APP_RUST_PROFILING_URL` and the other `_APP_RUST_PROFILING_*` ([`crate::profiling`]):
    /// CPU profiles pushed to Pyroscope; `None`, the default, samples nothing.
    pub profiling: Option<crate::profiling::Settings>,
    pub queue_executions: String,
    pub executions_limit_on_route: bool,
    pub queue_functions: String,
    /// `_APP_EXECUTOR_HOST` and `_APP_EXECUTOR_SECRET`: the OpenRuntimes executor synchronous
    /// executions run on.
    pub executor_host: String,
    pub executor_secret: utopia_config::Secret<String>,
    /// `_APP_JOBS_HOST` and `_APP_JOBS_SECRET`: the OpenRuntimes jobs service builds run on.
    pub jobs_host: String,
    pub jobs_secret: utopia_config::Secret<String>,
    /// `_APP_VCS_GITHUB_WEBHOOK_SECRET`: what GitHub signs its webhooks with; empty when unset.
    pub github_webhook_secret: utopia_config::Secret<String>,
    pub vcs: Vcs,
    /// `_APP_REVIEWS_SECRET`: what the review service proves itself with; empty when unset.
    pub reviews_secret: utopia_config::Secret<String>,
    pub functions_runtimes: Vec<String>,
    /// `_APP_SITES_RUNTIMES`, read like `functions_runtimes`.
    pub sites_runtimes: Vec<String>,
    /// `_APP_SITES_TIMEOUT`: the longest request timeout a site may have, in seconds.
    pub sites_timeout: i64,
    /// `_APP_COMPUTE_RUNTIMES_FILE`: the JSON the empty one of `functions_runtimes` and
    /// `sites_runtimes` is read from at boot ([`crate::runtimes::fill_enabled`]); empty when unset.
    pub runtimes_file: String,
    /// `_APP_COMPUTE_RUNTIME_STAGES` and `_APP_COMPUTE_RUNTIME_STAGES_OVERRIDES` ([`crate::runtimes::Stages`]).
    pub runtime_stages: String,
    pub runtime_stages_overrides: String,
    /// `_APP_COMPUTE_CPUS` and `_APP_COMPUTE_MEMORY`: the largest specification offered; 0 is no limit.
    pub compute_cpus: f64,
    pub compute_memory: f64,
    pub queue_webhooks: String,
    pub queue_deletes: String,
    pub queue_usage: String,
    pub queue_stats_resources: String,
    pub queue_audits: String,
    pub queue_mails: String,
    pub queue_messaging: String,
    pub queue_notifications: String,
    /// `_APP_NOTIFICATIONS_TRACKING_SECRET`: signs the tokens of the logo in notification emails.
    pub notifications_tracking_secret: utopia_config::Secret<String>,
    /// `_APP_SMTP_HOST`: empty when the instance sends no email.
    pub smtp_host: String,
    /// `_APP_SMS_PROVIDER`: empty when the instance sends no SMS.
    pub sms_provider: String,
    /// `_APP_SYSTEM_EMAIL_ADDRESS` (`APP_EMAIL_TEAM` by default).
    pub system_email_address: String,
    /// `_APP_SYSTEM_EMAIL_NAME` (`APP_NAME . ' Server'` by default).
    pub system_email_name: String,
    /// `_APP_CONSOLE_URL` is set explicitly (it then carries its own port).
    pub console_url_explicit: bool,
    /// The scheme the OAuth2 and magic URL links use: `http` when
    /// `_APP_OPTIONS_FORCE_HTTPS` is `disabled`, else `https`.
    pub link_scheme: &'static str,
    /// The scheme of the links to a deployment's own address, which the router serves: `https` when
    /// either `_APP_OPTIONS_FORCE_HTTPS` or `_APP_OPTIONS_ROUTER_FORCE_HTTPS` forces it.
    pub preview_scheme: &'static str,
    /// `_APP_CONSOLE_ROOT_SESSION=enabled`: console cookies go on the
    /// registrable domain.
    pub console_root_session: bool,
    pub console_trusted_projects: Vec<String>,
    /// `_APP_OPTIONS_ABUSE_INCREASED_LIMIT_PROJECTS`: projects whose limits
    /// are a hundred times higher.
    pub abuse_increased_projects: Vec<String>,
    /// `_APP_CONSOLE_COUNTRIES_DENYLIST`: countries (upper case) refused
    /// the console's `auth` routes.
    pub console_countries_denylist: Vec<String>,
    /// `_APP_RULES_FORMAT=md5`: rules are stored under the MD5 of their
    /// domain (before the 1.7 migration).
    pub rules_md5: bool,
    pub locking: bool,
    /// The products an operator turns on (`_APP_DOCUMENTSDB`,
    /// `_APP_VECTORSDB`, `_APP_EMBEDDING`): an SDK namespace and whether it
    /// is on.
    pub products: Vec<(&'static str, bool)>,
    /// `_APP_CERTIFICATES_QUEUE_NAME`.
    pub queue_certificates: String,
    /// The databases worker's queue for a project without a database host.
    pub queue_databases: String,
    /// `_APP_BUILDS_QUEUE_NAME`.
    pub queue_builds: String,
    /// `_APP_SCREENSHOTS_QUEUE_NAME`.
    pub queue_screenshots: String,
    /// `_APP_MIGRATIONS_QUEUE_NAME`.
    pub queue_migrations: String,
    /// `_APP_VIDEOS_QUEUE_NAME`.
    pub queue_videos: String,
    /// The domains Appwrite owns (`_APP_DOMAIN_FUNCTIONS_FALLBACK`,
    /// `_APP_DOMAIN_FUNCTIONS`, `_APP_DOMAIN_SITES`, each a list).
    pub appwrite_domains: Vec<String>,
    /// Console resource checks exclude the router-only fallback domains.
    pub rule_domains: crate::console::resources::RuleDomains,
    /// `_APP_DOMAIN_FUNCTIONS_FALLBACK`, a list: the router serves only one level below each.
    pub functions_fallback_domains: Vec<String>,
    /// `_APP_OPTIONS_ROUTER_PROTECTION=enabled`: a host that is neither the platform's nor a
    /// rule's is refused.
    pub router_protection: bool,
    /// The ClickHouse the executions are kept in (`executionStore`, `app/init/resources.php`):
    /// `_APP_CONNECTIONS_DB_EXECUTIONS`, else `_APP_CONNECTIONS_DB_USAGE`, else the bundled
    /// ClickHouse when `_APP_USAGE_PASS` is set; empty when there is none.
    pub executions_dsn: String,
    /// `_APP_MAINTENANCE_RETENTION_EXECUTION`: how long an execution is kept, in seconds; 0 keeps it forever.
    pub executions_retention: i64,
}

/// How the Git providers are reached (`app/config/vcs.php`). What a provider does not use, or this
/// server does not set, is empty.
#[derive(Debug, Clone)]
pub struct Vcs {
    pub github_app_id: String,
    pub github_private_key: utopia_config::Secret<String>,
    pub gitlab_endpoint: String,
    pub gitlab_webhook_secret: utopia_config::Secret<String>,
    pub gitea_endpoint: String,
    pub gitea_webhook_secret: utopia_config::Secret<String>,
    pub bitbucket_webhook_secret: utopia_config::Secret<String>,
    pub origin_client_id: String,
    pub origin_private_key: utopia_config::Secret<String>,
    pub entire_plugin: String,
    pub entire_private_key: utopia_config::Secret<String>,
    pub entire_issuer: String,
    pub entire_endpoint: String,
    /// `_APP_VCS_WEBHOOK_URL`: where the providers send their webhooks, when it is not
    /// `_APP_DOMAIN`.
    pub webhook_url: String,
}

impl Vcs {
    fn from_env() -> Self {
        let text = |name: &str, default: &str| env_or(name, default).into_owned();
        Self {
            github_app_id: text("_APP_VCS_GITHUB_APP_ID", ""),
            github_private_key: text("_APP_VCS_GITHUB_PRIVATE_KEY", "").into(),
            gitlab_endpoint: text("_APP_VCS_GITLAB_ENDPOINT", "https://gitlab.com"),
            gitlab_webhook_secret: text("_APP_VCS_GITLAB_WEBHOOK_SECRET", "").into(),
            gitea_endpoint: text("_APP_VCS_GITEA_ENDPOINT", ""),
            gitea_webhook_secret: text("_APP_VCS_GITEA_WEBHOOK_SECRET", "").into(),
            bitbucket_webhook_secret: text("_APP_VCS_BITBUCKET_WEBHOOK_SECRET", "").into(),
            origin_client_id: text("_APP_VCS_ORIGIN_CLIENT_ID", ""),
            origin_private_key: text("_APP_VCS_ORIGIN_PRIVATE_KEY", "").into(),
            entire_plugin: text("_APP_VCS_ENTIRE_PLUGIN", ""),
            entire_private_key: text("_APP_VCS_ENTIRE_PRIVATE_KEY", "").into(),
            entire_issuer: text("_APP_VCS_ENTIRE_ISSUER", ""),
            entire_endpoint: text("_APP_VCS_ENTIRE_ENDPOINT", "https://us.auth.entire.io"),
            webhook_url: text("_APP_VCS_WEBHOOK_URL", ""),
        }
    }
}

/// The entries of a comma-separated list of domains as `general.php` reads them: `explode(',')`
/// without trimming, and what `empty()` holds empty (`""` and `"0"`) skipped.
fn domain_list(value: &str) -> Vec<String> {
    value.split(',').filter(|d| !d.is_empty() && *d != "0").map(str::to_owned).collect()
}

/// Usage always uses its own connection, even when execution storage is overridden.
pub(crate) fn usage_dsn() -> String {
    if let Some(dsn) = env("_APP_CONNECTIONS_DB_USAGE") {
        return dsn;
    }
    let password = env_or("_APP_USAGE_PASS", "");
    if password.is_empty() {
        String::new()
    } else {
        format!("http://appwrite:{}@clickhouse:8123/appwrite", php_std::encoding::rawurlencode(password.as_bytes()))
    }
}

/// `executionStore`'s DSN, from the variables PHP reads for it.
fn executions_dsn() -> String {
    env("_APP_CONNECTIONS_DB_EXECUTIONS").unwrap_or_else(usage_dsn)
}

/// The port a database server of `scheme` listens on unless told otherwise.
fn default_port(scheme: &str) -> u16 {
    match scheme {
        "mariadb" | "mysql" => 3306,
        "mongodb" => 27017,
        _ => 5432,
    }
}

/// The named databases of a connection list ("name=scheme://user:pass@host:port/db,...");
/// entries that are not a DSN are skipped.
fn named_databases(connections: &str) -> Vec<DatabaseDsn> {
    let mut databases = Vec::new();
    for entry in connections.split(',') {
        let Some((name, dsn)) = entry.split_once('=') else { continue };
        let Ok(parsed) = utopia_dsn::Dsn::parse(dsn.trim()) else { continue };
        let text = |b: Option<&[u8]>| b.map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        databases.push(DatabaseDsn {
            name: name.trim().to_owned(),
            scheme: parsed.scheme().to_owned(),
            host: parsed.host().to_owned(),
            port: parsed.port().unwrap_or_else(|| default_port(parsed.scheme())),
            user: text(parsed.user()),
            password: text(parsed.password()),
            database: String::from_utf8_lossy(parsed.path()).into_owned(),
        });
    }
    databases
}

/// The database DSNs: `main` (from `_APP_DB_*`) first, then the named project databases of
/// `connections`. The first is the `console` pool, so it is always the primary database, as
/// PHP's `console` pool is; an entry named like `main` replaces it as a project database only.
fn databases(main: DatabaseDsn, connections: Option<&str>) -> Vec<DatabaseDsn> {
    let mut databases = vec![main];
    databases.extend(named_databases(connections.unwrap_or("")));
    databases
}

/// A product's databases as `app/init/registers.php` reads them: the named ones, else the one of
/// its own `_APP_DB_*` settings, whose credentials and schema default to the main database's.
/// `var(name)` is each variable, as [`env`] reads it.
fn product(name: &'static str, suffix: &str, engine: &str, var: impl Fn(&str) -> Option<String>) -> ProductDatabases {
    let own = |setting: &str, default: &str| {
        var(&format!("_APP_DB_{setting}_{suffix}")).unwrap_or_else(|| default.to_owned())
    };
    let shared = |setting: &str| {
        var(&format!("_APP_DB_{setting}_{suffix}")).or_else(|| var(&format!("_APP_DB_{setting}"))).unwrap_or_default()
    };
    let port = var(&format!("_APP_DB_PORT_{suffix}")).and_then(|port| port.trim().parse::<i64>().ok());
    let databases = match var(&format!("_APP_CONNECTIONS_DATABASE_{suffix}")) {
        Some(connections) => named_databases(&connections),
        None => vec![DatabaseDsn {
            name: "db_main".to_owned(),
            scheme: own("ADAPTER", engine),
            host: own("HOST", engine),
            port: port.unwrap_or_else(|| default_port(engine).into()) as u16,
            user: shared("USER"),
            password: shared("PASS"),
            database: shared("SCHEMA"),
        }],
    };
    let setting = |name: &str| var(&format!("_APP_DATABASE_{suffix}_{name}"));
    ProductDatabases {
        name,
        databases,
        shared_tables: list(setting("SHARED_TABLES")),
        keys: list(setting("KEYS")),
        preferred: setting("OVERRIDE").unwrap_or_default(),
        // `Pool::dsn()`: the engine, which a new database's DSN starts with. Not the host: a
        // server under a name of its own is still that engine.
        scheme: own("ADAPTER", engine),
    }
}

/// The first DSN supplies Console. It doubles as the project pool only on
/// single-database installs. Explicit project aliases keep their own order.
pub(crate) fn database_health_pools(databases: &[DatabaseDsn]) -> Vec<String> {
    let projects = match databases {
        [_, projects @ ..] if !projects.is_empty() => projects,
        _ => databases,
    };
    // Pool registration is keyed by alias. Report each alias at its first project position.
    let mut seen = std::collections::HashSet::new();
    let mut names = vec![String::from("console")];
    for db in projects {
        if seen.insert(db.name.as_str()) {
            names.push(format!("database_{}", db.name));
        }
    }
    names
}

/// The console database: the last entry of `console` (Cloud's
/// `_APP_CONNECTIONS_DB_CONSOLE`, an [`Entry::Last`] connection) when it has
/// one, else `main`.
fn console_database(main: DatabaseDsn, console: Option<&str>) -> DatabaseDsn {
    console.and_then(|c| named_databases(c).pop()).unwrap_or(main)
}

fn list(value: Option<String>) -> Vec<String> {
    value.map(|v| v.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

impl Config {
    /// Sample Cloud creates and PATCH independently of route selection and shadow traffic.
    pub fn sample_create_readback(&self) -> bool {
        let rate = self.create_readback_rate;
        rate == 1.0 || (rate > 0.0 && getrandom::u32().is_ok_and(|n| f64::from(n) < rate * 4294967296.0))
    }

    /// Loads configuration from the environment.
    pub fn from_env() -> Self {
        let domain = env_or("_APP_DOMAIN", "localhost").into_owned();
        let console_domain = env("_APP_CONSOLE_DOMAIN").unwrap_or_else(|| domain.clone());
        let force_https = env_or("_APP_OPTIONS_FORCE_HTTPS", "disabled") == "enabled";
        let console_url = env("_APP_CONSOLE_URL")
            .unwrap_or_else(|| format!("{}://{}", if force_https { "https" } else { "http" }, console_domain))
            .trim_end_matches('/')
            .to_owned();

        let scheme = env_or("_APP_DB_ADAPTER", "postgresql").into_owned();
        let main = DatabaseDsn {
            name: "db_main".to_owned(),
            host: env_or("_APP_DB_HOST", "postgresql").into_owned(),
            port: env_int("_APP_DB_PORT", default_port(&scheme).into()) as u16,
            scheme,
            user: env_or("_APP_DB_USER", "").into_owned(),
            password: env_or("_APP_DB_PASS", "").into_owned(),
            database: env_or("_APP_DB_SCHEMA", "appwrite").into_owned(),
        };
        let redis_seconds = redis_timeout(php_std::format::str_to_float(env_or("_APP_REDIS_TIMEOUT", "3").as_bytes()));
        // Cloud names its databases in `_APP_CONNECTIONS_DB_CONSOLE` and `_APP_CONNECTIONS_DB_PROJECT`.
        let main = console_database(main, env("_APP_CONNECTIONS_DB_CONSOLE").as_deref());
        let projects = env("_APP_CONNECTIONS_DB_PROJECT").or_else(|| env("_APP_CONNECTIONS_DATABASE"));
        let databases = databases(main, projects.as_deref());
        // Empty without a signing key: `State::new` refuses to start then.
        let (signing_key, signing_keys) = signing_keys(&env_raw).unwrap_or_default();

        Self {
            avatar_limits: AvatarLimits::from_env(),
            development: env_or("_APP_ENV", "production") == "development",
            version: env("_APP_VERSION").filter(|v| !v.is_empty()).unwrap_or_else(|| crate::VERSION.to_owned()),
            edition: env_or("_APP_EDITION", "self-hosted").into_owned(),
            locale: env_or("_APP_LOCALE", "en").into_owned(),
            region: env_or("_APP_REGION", "default").into_owned(),
            openssl_key_v1: env_raw("_APP_OPENSSL_KEY_V1").unwrap_or_default(),
            signing_key,
            signing_keys,
            migration_host: env("_APP_MIGRATION_HOST"),
            platform: platform(),
            console_url,
            console_schemas: list(env("_APP_CONSOLE_SCHEMA")),
            force_https,
            trusted_headers: list(Some(env_or("_APP_TRUSTED_HEADERS", "x-forwarded-for").into_owned()))
                .into_iter()
                .map(|h| h.to_lowercase())
                .collect(),
            trusted_proxies: match env_raw("_APP_TRUSTED_PROXIES") {
                Some(v) => list(Some(v)),
                None => list(Some("127.0.0.1,::1,10.0.0.0/8,100.64.0.0/10,172.16.0.0/12,192.168.0.0/16".to_owned())),
            },
            compression: env_or("_APP_COMPRESSION_ENABLED", "enabled") == "enabled",
            compression_min_size: env_int("_APP_COMPRESSION_MIN_SIZE_BYTES", 1024) as usize,
            response_format: env("_APP_SYSTEM_RESPONSE_FORMAT"),
            databases,
            shared_tables: list(env("_APP_DATABASE_SHARED_TABLES")),
            product_databases: vec![
                product("documentsdb", "DOCUMENTSDB", "mongodb", env),
                product("vectorsdb", "VECTORSDB", "postgresql", env),
            ],
            redis: RedisServers::new(
                RedisDsn {
                    source: "_APP_REDIS_HOST".to_owned(),
                    scheme: "redis".to_owned(),
                    host: env_or("_APP_REDIS_HOST", "redis").into_owned(),
                    port: env_int("_APP_REDIS_PORT", 6379) as u16,
                    user: env("_APP_REDIS_USER"),
                    password: env("_APP_REDIS_PASS"),
                    connect_timeout: redis_seconds,
                    read_timeout: redis_seconds,
                },
                env,
            ),
            platform_namespace: env_or("_APP_DATABASE_PLATFORM_NAMESPACE", "_console").into_owned(),
            cache_namespace: env_or("_APP_CACHE_NAMESPACE", "").into_owned(),
            cache_codec: env_or("_APP_CACHE_CODEC", "").into_owned(),
            dedicated_cache_lease_grace_ms: 0,
            connection_hostnames: false,
            filters_path: crate::database::filters::FILTERS_PHP.to_owned(),
            usage_stats: env_or("_APP_USAGE_STATS", "enabled") != "disabled",
            antivirus_endpoint: (env("_APP_STORAGE_ANTIVIRUS").as_deref() != Some("disabled")).then(|| {
                (
                    env_or("_APP_STORAGE_ANTIVIRUS_HOST", "clamav").into_owned(),
                    env_or("_APP_STORAGE_ANTIVIRUS_PORT", "3310").into_owned(),
                )
            }),
            abuse: env_or("_APP_OPTIONS_ABUSE", "enabled") != "disabled",
            pwned_dsn: env_or("_APP_PWNED_PASSWORDS_DSN", "none://localhost").into_owned(),
            geo_endpoint: None,
            geo_secret: env("_APP_GEO_SECRET"),
            assets: assets_root(),
            storage_cache: PathBuf::from(env_or("_APP_RUST_STORAGE_CACHE", "/storage/cache").as_ref()),
            autogravity_host: env_or("_APP_AUTOGRAVITY_HOST", "").into_owned(),
            port: env_int("_APP_RUST_PORT", 8080) as u16,
            db_pool_size: instance_connections(env_int("_APP_CONNECTIONS_MAX", 151), env_int("_APP_POOL_CLIENTS", 15))
                .max(env_int("_APP_WORKER_MAX_COROUTINES", 1).max(1) as usize),
            db_project_share_percent: project_share_percent(&env_raw),
            redis_connections: env_int("_APP_RUST_REDIS_CONNECTIONS", 1).max(1) as usize,
            statement_timeout: Duration::from_millis(env_int("_APP_RUST_DB_TIMEOUT_MS", 15000) as u64),
            telemetry_endpoint: env("_APP_TELEMETRY_ENDPOINT_METRICS"),
            telemetry_service: env_or("_APP_TELEMETRY_SERVICE_NAME", "appwrite-rust").into_owned(),
            database_batch: env_int("_APP_LIMIT_DATABASE_BATCH", 100).max(1),
            slow_request: Duration::from_millis(env_int("_APP_RUST_SLOW_REQUEST_MS", 1000).max(0) as u64),
            log_format: LogFormat::from_env(),
            access_log: AccessLog::from_env(&env_raw),
            // Read raw so the literal "0" disables sampling.
            create_readback_rate: env_raw("_APP_RUST_CREATE_READBACK_RATE")
                .and_then(|v| v.trim().parse().ok())
                .filter(|v| (0.0..=1.0).contains(v))
                .unwrap_or(1.0),
            fallback: env("_APP_RUST_FALLBACK_ENDPOINT"),
            fallback_retired: list(env("_APP_RUST_FALLBACK_RETIRED")),
            routes_disabled: list(env("_APP_RUST_ROUTES_DISABLED")),
            ready_routes: false,
            profiling: crate::profiling::Settings::from_env(),
            queue_executions: env_or("_APP_EXECUTIONS_QUEUE_NAME", "v1-executions").into_owned(),
            executions_limit_on_route: env_or("_APP_EXECUTIONS_LIMIT_ON_ROUTE", "disabled") == "enabled",
            queue_functions: env_or("_APP_FUNCTIONS_QUEUE_NAME", "v1-functions").into_owned(),
            executor_host: env_or("_APP_EXECUTOR_HOST", "").into_owned(),
            executor_secret: env_or("_APP_EXECUTOR_SECRET", "").into_owned().into(),
            jobs_host: env_or("_APP_JOBS_HOST", "").into_owned(),
            jobs_secret: env_or("_APP_JOBS_SECRET", "").into_owned().into(),
            github_webhook_secret: env_or("_APP_VCS_GITHUB_WEBHOOK_SECRET", "").into_owned().into(),
            vcs: Vcs::from_env(),
            reviews_secret: env_or("_APP_REVIEWS_SECRET", "").into_owned().into(),
            // Only an unset, empty or "0" setting means unrestricted. Preserve empty
            // entries and whitespace in a configured list, just like PHP explode().
            functions_runtimes: env("_APP_FUNCTIONS_RUNTIMES")
                .map(|raw| raw.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
            sites_timeout: env_int("_APP_SITES_TIMEOUT", 30),
            sites_runtimes: env("_APP_SITES_RUNTIMES")
                .map(|raw| raw.split(',').map(str::to_owned).collect())
                .unwrap_or_default(),
            runtimes_file: env_or("_APP_COMPUTE_RUNTIMES_FILE", "").into_owned(),
            runtime_stages: env_or("_APP_COMPUTE_RUNTIME_STAGES", "disabled").into_owned(),
            runtime_stages_overrides: env_or("_APP_COMPUTE_RUNTIME_STAGES_OVERRIDES", "").into_owned(),
            compute_cpus: env("_APP_COMPUTE_CPUS").and_then(|cpus| cpus.trim().parse().ok()).unwrap_or_default(),
            compute_memory: env("_APP_COMPUTE_MEMORY")
                .and_then(|memory| memory.trim().parse().ok())
                .unwrap_or_default(),
            queue_webhooks: env_or("_APP_WEBHOOK_QUEUE_NAME", "v1-webhooks").into_owned(),
            queue_deletes: env_or("_APP_DELETE_QUEUE_NAME", "v1-deletes").into_owned(),
            queue_usage: env_or("_APP_STATS_USAGE_QUEUE_NAME", "v1-stats-usage").into_owned(),
            queue_stats_resources: env_or("_APP_STATS_RESOURCES_QUEUE_NAME", "v1-stats-resources").into_owned(),
            queue_audits: env_or("_APP_AUDITS_QUEUE_NAME", "v1-audits").into_owned(),
            queue_mails: env_or("_APP_MAILS_QUEUE_NAME", "v1-mails").into_owned(),
            queue_messaging: env_or("_APP_MESSAGING_QUEUE_NAME", "v1-messaging").into_owned(),
            queue_notifications: env_or("_APP_NOTIFICATIONS_QUEUE_NAME", "v1-notifications").into_owned(),
            notifications_tracking_secret: env_or("_APP_NOTIFICATIONS_TRACKING_SECRET", "").into_owned().into(),
            smtp_host: env_or("_APP_SMTP_HOST", "").into_owned(),
            sms_provider: env_or("_APP_SMS_PROVIDER", "").into_owned(),
            system_email_address: env_or("_APP_SYSTEM_EMAIL_ADDRESS", "team@localhost.test").into_owned(),
            system_email_name: env_or("_APP_SYSTEM_EMAIL_NAME", "Appwrite Server").into_owned(),
            console_url_explicit: env("_APP_CONSOLE_URL").is_some(),
            link_scheme: if env("_APP_OPTIONS_FORCE_HTTPS").as_deref() == Some("disabled") { "http" } else { "https" },
            preview_scheme: if env("_APP_OPTIONS_FORCE_HTTPS").as_deref() == Some("disabled")
                && env_or("_APP_OPTIONS_ROUTER_FORCE_HTTPS", "disabled") != "enabled"
            {
                "http"
            } else {
                "https"
            },
            console_root_session: env_or("_APP_CONSOLE_ROOT_SESSION", "disabled") == "enabled",
            console_trusted_projects: list(env("_APP_CONSOLE_TRUSTED_PROJECTS")),
            rules_md5: env_or("_APP_RULES_FORMAT", "") == "md5",
            abuse_increased_projects: list(env("_APP_OPTIONS_ABUSE_INCREASED_LIMIT_PROJECTS")),
            console_countries_denylist: list(env("_APP_CONSOLE_COUNTRIES_DENYLIST"))
                .into_iter()
                .map(|c| c.to_uppercase())
                .collect(),
            locking: env_or("_APP_LOCKING_ENABLED", "enabled") == "enabled",
            products: vec![
                ("documentsdb", env_or("_APP_DOCUMENTSDB", "disabled") == "enabled"),
                ("vectorsdb", env_or("_APP_VECTORSDB", "disabled") == "enabled"),
                ("embeddings", env_or("_APP_EMBEDDING", "enabled") == "enabled"),
            ],
            queue_certificates: env_or("_APP_CERTIFICATES_QUEUE_NAME", "v1-certificates").into_owned(),
            queue_databases: env_or("_APP_DATABASE_QUEUE_NAME", "v1-database").into_owned(),
            queue_builds: env_or("_APP_BUILDS_QUEUE_NAME", "v1-builds").into_owned(),
            queue_screenshots: env_or("_APP_SCREENSHOTS_QUEUE_NAME", "v1-screenshots").into_owned(),
            queue_migrations: env_or("_APP_MIGRATIONS_QUEUE_NAME", "v1-migrations").into_owned(),
            queue_videos: env_or("_APP_VIDEOS_QUEUE_NAME", "v1-videos").into_owned(),
            // `explode(',')` without trimming, `empty()` entries skipped.
            appwrite_domains: ["_APP_DOMAIN_FUNCTIONS_FALLBACK", "_APP_DOMAIN_FUNCTIONS", "_APP_DOMAIN_SITES"]
                .iter()
                .flat_map(|name| domain_list(&env_or(name, "")))
                .collect(),
            rule_domains: crate::console::resources::RuleDomains::new(
                domain_list(&env_or("_APP_DOMAIN_SITES", "")),
                domain_list(&env_or("_APP_DOMAIN_FUNCTIONS", "")),
                &env_or("_APP_CUSTOM_DOMAIN_DENY_LIST", ""),
            ),
            functions_fallback_domains: domain_list(&env_or("_APP_DOMAIN_FUNCTIONS_FALLBACK", "")),
            router_protection: env_or("_APP_OPTIONS_ROUTER_PROTECTION", "disabled") == "enabled",
            executions_dsn: executions_dsn(),
            executions_retention: php_std::format::str_to_int(
                env_or("_APP_MAINTENANCE_RETENTION_EXECUTION", "1209600").as_bytes(),
            ),
            domain,
            console_domain,
        }
    }

    /// `platform.hostnames`: API, console and migration hosts (as a list).
    pub fn platform_hostnames(&self) -> Vec<String> {
        let console = utopia_system::env_or("_APP_CONSOLE_DOMAIN", "localhost").into_owned();
        let mut out: Vec<String> = Vec::new();
        for h in [Some(self.domain.clone()), Some(console), self.migration_host.clone()].into_iter().flatten() {
            if !h.is_empty() && h != "0" && !out.contains(&h) {
                out.push(h);
            }
        }
        out
    }

    /// Where the image installs server-ce, as [`Config::filters_path`] places it: the root of
    /// the paths PHP's actions name with `__DIR__` for the PHP workers to read (the mail
    /// templates under `APP_CE_CONFIG_DIR`).
    pub fn php_root(&self) -> &str {
        self.filters_path.strip_suffix("/app/init/database/filters.php").unwrap_or("/usr/src/code")
    }

    /// Path of a bundled asset (relative to the repository root).
    pub fn asset(&self, relative: &str) -> PathBuf {
        self.assets.join(relative)
    }
}

/// The values of `app/config/platform.php` that no variable changes.
const PLATFORM_CONSTANTS: [(&str, &str); 11] = [
    ("platformName", "Appwrite"),
    ("logoUrl", "https://cloud.appwrite.io/images/logos/appwrite-icon.png"),
    ("accentColor", "#fd366e"),
    ("footerImageUrl", "https://appwrite.io/email/footer.png"),
    ("twitterUrl", "https://twitter.com/appwrite"),
    ("discordUrl", "https://appwrite.io/discord"),
    ("githubUrl", "https://github.com/appwrite"),
    ("termsUrl", "https://appwrite.io/terms"),
    ("privacyUrl", "https://appwrite.io/privacy"),
    ("websiteUrl", "https://appwrite.io"),
    ("emailSenderName", "Appwrite"),
];

/// `app/config/platform.php`.
fn platform() -> serde_json::Value {
    use serde_json::{Map, Value};
    // `array_filter()` and `array_unique()` keep keys: with a gap, PHP
    // encodes the array as an object.
    fn php_array(items: Vec<Option<String>>) -> Value {
        let mut kept: Vec<(usize, String)> = Vec::new();
        for (i, item) in items.into_iter().enumerate() {
            let item = item.unwrap_or_default();
            if kept.iter().any(|(_, k)| *k == item) || item.is_empty() || item == "0" {
                continue;
            }
            kept.push((i, item));
        }
        if kept.iter().enumerate().all(|(n, (i, _))| n == *i) {
            Value::Array(kept.into_iter().map(|(_, v)| Value::String(v)).collect())
        } else {
            Value::Object(kept.into_iter().map(|(i, v)| (i.to_string(), Value::String(v))).collect::<Map<_, _>>())
        }
    }
    let first = |name: &str| env_or(name, "").split(',').next().unwrap_or("").to_owned();
    let domain = env_or("_APP_DOMAIN", "localhost").into_owned();
    let console_domain = env_or("_APP_CONSOLE_DOMAIN", &domain).into_owned();
    let scheme = if env("_APP_OPTIONS_FORCE_HTTPS").as_deref() == Some("disabled") { "http" } else { "https" };
    let console_url =
        env_or("_APP_CONSOLE_URL", &format!("{scheme}://{console_domain}")).trim_end_matches('/').to_owned();
    let mut m = Map::new();
    m.insert("apiHostname".into(), Value::String(domain.clone()));
    m.insert("consoleHostname".into(), Value::String(console_domain));
    m.insert("consoleUrl".into(), Value::String(console_url));
    m.insert(
        "hostnames".into(),
        php_array(vec![
            Some(domain),
            Some(env_or("_APP_CONSOLE_DOMAIN", "localhost").into_owned()),
            env("_APP_MIGRATION_HOST"),
        ]),
    );
    m.insert(
        "schemas".into(),
        php_array(env_or("_APP_CONSOLE_SCHEMA", "").split(',').map(|s| Some(s.to_owned())).collect()),
    );
    for (k, v) in PLATFORM_CONSTANTS {
        m.insert(k.into(), Value::String(v.into()));
    }
    m.insert("sitesDomain".into(), Value::String(first("_APP_DOMAIN_SITES")));
    m.insert("functionsDomain".into(), Value::String(first("_APP_DOMAIN_FUNCTIONS")));
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use crate::auth::jwt;

    use super::{AccessLog, LogFormat};

    #[test]
    fn logs_are_text_unless_json_is_asked_for() {
        assert_eq!(LogFormat::parse(None), LogFormat::Text);
        assert_eq!(LogFormat::default(), LogFormat::Text);
        for value in ["text", "", "logfmt", "jsonl"] {
            assert_eq!(LogFormat::parse(Some(value)), LogFormat::Text, "{value}");
        }
        for value in ["json", "JSON", " json "] {
            assert_eq!(LogFormat::parse(Some(value)), LogFormat::Json, "{value}");
        }
    }

    #[test]
    fn the_access_log_is_off_unless_enabled() {
        let from = |vars: &[(&str, &str)]| {
            let vars: Vec<(String, String)> = vars.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
            AccessLog::from_env(&move |name| vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()))
        };
        assert_eq!(from(&[]), None);
        assert_eq!(from(&[("_APP_RUST_ACCESS_LOG", "disabled")]), None);
        assert_eq!(from(&[("_APP_RUST_ACCESS_LOG", "0")]), None);
        assert_eq!(from(&[("_APP_RUST_ACCESS_LOG_SAMPLE_AUTHENTICATED_2XX_GET", "0.5")]), None);
        for value in ["enabled", "true", "1", "Enabled"] {
            let all = Some(AccessLog { sample_authenticated_2xx_get: 1.0 });
            assert_eq!(from(&[("_APP_RUST_ACCESS_LOG", value)]), all, "{value}");
        }
        let sampled = |name: &str, rate: &str| {
            from(&[("_APP_RUST_ACCESS_LOG", "enabled"), (name, rate)]).map(|log| log.sample_authenticated_2xx_get)
        };
        // The variable before it sampled the requests without credentials: it is not read.
        assert_eq!(sampled("_APP_RUST_ACCESS_LOG_SAMPLE_2XX_GET", "0.25"), Some(1.0));
        let sampled = |rate: &str| sampled("_APP_RUST_ACCESS_LOG_SAMPLE_AUTHENTICATED_2XX_GET", rate);
        assert_eq!(sampled("0.25"), Some(0.25));
        assert_eq!(sampled("0"), Some(0.0));
        // Out of range or not a number: all of them.
        for rate in ["1.5", "-0.1", "half", "NaN"] {
            assert_eq!(sampled(rate), Some(1.0), "{rate}");
        }
    }

    /// Mails, function jobs and the notifications' jobs carry the platform to PHP's workers.
    #[test]
    fn the_platform_s_constants_are_php_s() {
        let constants = include_str!("../../../../app/init/constants.php");
        let platform = include_str!("../../../../app/config/platform.php");
        let constant = |name: &str| {
            let line = constants.lines().find_map(|line| line.strip_prefix(&format!("const {name} = '")));
            line.and_then(|rest| rest.split('\'').next()).unwrap_or_else(|| panic!("no text constant {name}"))
        };
        for (key, value) in super::PLATFORM_CONSTANTS {
            let entry = platform.lines().find_map(|line| line.trim().strip_prefix(&format!("'{key}' => ")));
            let entry = entry.and_then(|rest| rest.strip_suffix(',')).unwrap_or_else(|| panic!("no entry {key}"));
            let expected = match entry.strip_prefix("'https://' . ") {
                Some(domain) => format!("https://{}", constant(domain)),
                None => constant(entry).to_owned(),
            };
            assert_eq!(value, expected, "{key}");
        }
    }

    /// The variables `pairs` names, as `env_raw` reads them.
    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect();
        move |name: &str| pairs.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
    }

    /// `tests/unit/Auth/SigningKeyTest.php`'s `PHP_TOKEN`: signed by `adhocore/jwt` with
    /// `parity-signing-key`, `{"userId":"php"}` until 2035.
    const PHP_TOKEN: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJ1c2VySWQiOiJwaHAiLCJleHAiOjIwODA3OTIxMDB9.ExQbmz2gaNPz3p2BlRDPNHne_bkil_ZaOhIr63DqE44";
    /// `tests/unit/Auth/SigningKeyTest.php`'s `RUST_TOKEN`, which PHP verifies.
    const RUST_TOKEN: &str = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJ1c2VySWQiOiJydXN0IiwiaWF0IjoxNzY1NDMyMTAwLCJleHAiOjIwODA3OTIxMDB9.lITjAi_6BlzGq2VoLDYA4SqCoD6lCe6Z8f2O07c1GHI";
    const TEN_YEARS: i64 = 315_360_000;

    #[test]
    fn without_signing_key_nothing_signs() {
        let missing = signing_keys(&vars(&[("_APP_OPENSSL_KEY_V1", "first"), ("_APP_OPENSSL_KEY_V2", "second")]));
        assert_eq!(missing.unwrap_err(), "_APP_SIGNING_KEY_V1 is not set. Set it to sign tokens.");
        let rotated = signing_keys(&vars(&[("_APP_SIGNING_KEY_V1", "signing-one"), ("_APP_SIGNING_KEY_CURRENT", "2")]));
        assert_eq!(rotated.unwrap_err(), "_APP_SIGNING_KEY_V2 is not set. Set it to sign tokens.");
    }

    #[test]
    fn signing_key_signs_and_verifies_first() {
        let env = vars(&[
            ("_APP_OPENSSL_KEY_V1", "first"),
            ("_APP_OPENSSL_KEY_V2", "second"),
            ("_APP_OPENSSL_KEY_CURRENT", "2"),
            ("_APP_SIGNING_KEY_V1", "signing-one"),
            ("_APP_SIGNING_KEY_V2", "signing-two"),
        ]);
        let (current, accepted) = signing_keys(&env).unwrap();
        assert_eq!(current, "signing-one");
        // The next signing key verifies before it is current, then the encryption keys
        assert_eq!(accepted, ["signing-one", "signing-two", "second", "first"]);
    }

    #[test]
    fn retired_signing_key_is_refused() {
        let env = vars(&[
            ("_APP_OPENSSL_KEY_V1", "first"),
            ("_APP_SIGNING_KEY_V1", "signing-one"),
            ("_APP_SIGNING_KEY_V2", "signing-two"),
            ("_APP_SIGNING_KEY_CURRENT", "2"),
            ("_APP_SIGNING_KEY_OLDEST", "2"),
        ]);
        let (current, accepted) = signing_keys(&env).unwrap();
        let token = jwt::encode("signing-one", serde_json::Map::new(), 900);
        assert_eq!(jwt::decode_accepted(&accepted, &token, 3600, 0).unwrap_err(), "Invalid token: Signature failed");
        assert_eq!(current, "signing-two");
    }

    #[test]
    fn encryption_key_above_current_never_verifies() {
        let env = vars(&[
            ("_APP_OPENSSL_KEY_V1", "first"),
            ("_APP_OPENSSL_KEY_V2", "second"),
            ("_APP_OPENSSL_KEY_V3", "third"),
            ("_APP_OPENSSL_KEY_CURRENT", "2"),
            ("_APP_SIGNING_KEY_V1", "signing-one"),
        ]);
        let (_, accepted) = signing_keys(&env).unwrap();
        let signed = |key: &str| jwt::encode(key, serde_json::Map::new(), 900);
        assert_eq!(
            jwt::decode_accepted(&accepted, &signed("third"), 3600, 0).unwrap_err(),
            "Invalid token: Signature failed"
        );
        assert!(jwt::decode_accepted(&accepted, &signed("first"), 3600, 0).is_ok());
        assert!(jwt::decode_accepted(&accepted, &signed("second"), 3600, 0).is_ok());
        assert_eq!(accepted, ["signing-one", "second", "first"]);
    }

    /// The documented rotation from the encryption key to signing key V2, the same steps and
    /// accepted keys as `SigningKeyTest::testRotationKeepsEarlierTokensValid`: at every step, a
    /// user JWT and a resource token made at each earlier step are checked.
    #[test]
    fn rotation_keeps_earlier_tokens_valid() {
        // `RESOURCE_TOKEN_MAX_AGE` and `RESOURCE_TOKEN_LEEWAY`.
        const RESOURCE_MAX_AGE: i64 = 86_400 * 365 * 10;
        const RESOURCE_LEEWAY: i64 = 10;
        let mint = |key: &str| {
            let mut resource = serde_json::Map::new();
            resource.insert("tokenId".into(), "token".into());
            (jwt::encode(key, serde_json::Map::new(), 900), jwt::encode(key, resource, RESOURCE_MAX_AGE))
        };
        let verifies = |accepted: &[String], (user, resource): &(String, String)| {
            jwt::decode_accepted(accepted, user, 3600, 0).is_ok()
                && jwt::decode_accepted(accepted, resource, RESOURCE_MAX_AGE, RESOURCE_LEEWAY).is_ok()
        };
        let refused = |accepted: &[String], (user, resource): &(String, String)| {
            let failed = Err("Invalid token: Signature failed".to_owned());
            jwt::decode_accepted(accepted, user, 3600, 0).map(|_| ()) == failed
                && jwt::decode_accepted(accepted, resource, RESOURCE_MAX_AGE, RESOURCE_LEEWAY).map(|_| ()) == failed
        };
        let mut env = vec![("_APP_OPENSSL_KEY_V1", "first-key")];

        // Before: the encryption key signs, as releases without a signing key did
        let encryption = mint("first-key");

        // 1. Signing key V1 is configured everywhere and signs
        env.push(("_APP_SIGNING_KEY_V1", "signing-one"));
        let (current, accepted) = signing_keys(&vars(&env)).unwrap();
        assert_eq!(accepted, ["signing-one", "first-key"]);
        let one = mint(&current);
        assert!(verifies(&accepted, &encryption) && verifies(&accepted, &one));

        // 2. V2 is staged: V1 still signs, and servers already on V2 are accepted
        env.push(("_APP_SIGNING_KEY_V2", "signing-two"));
        let (current, accepted) = signing_keys(&vars(&env)).unwrap();
        assert_eq!(current, "signing-one");
        assert_eq!(accepted, ["signing-one", "signing-two", "first-key"]);
        let staged = mint("signing-two");
        assert!(verifies(&accepted, &encryption) && verifies(&accepted, &one) && verifies(&accepted, &staged));

        // 3. CURRENT=2: V2 signs, V1 tokens keep verifying
        env.push(("_APP_SIGNING_KEY_CURRENT", "2"));
        let (current, accepted) = signing_keys(&vars(&env)).unwrap();
        assert_eq!(accepted, ["signing-two", "signing-one", "first-key"]);
        let two = mint(&current);
        for tokens in [&encryption, &one, &staged, &two] {
            assert!(verifies(&accepted, tokens));
        }

        // 4. OLDEST=2: V1 tokens end, resource tokens included; the encryption key is never dropped
        env.push(("_APP_SIGNING_KEY_OLDEST", "2"));
        let (_, accepted) = signing_keys(&vars(&env)).unwrap();
        assert_eq!(accepted, ["signing-two", "first-key"]);
        assert!(refused(&accepted, &one));
        for tokens in [&encryption, &staged, &two] {
            assert!(verifies(&accepted, tokens));
        }
    }

    /// PHP and Rust verify each other's tokens signed with the signing key.
    #[test]
    fn php_and_rust_tokens_verify_each_other() {
        let (current, accepted) =
            signing_keys(&vars(&[("_APP_OPENSSL_KEY_V1", "first"), ("_APP_SIGNING_KEY_V1", "parity-signing-key")]))
                .unwrap();
        let php = jwt::decode_accepted(&accepted, PHP_TOKEN, TEN_YEARS, 0).unwrap();
        assert_eq!(php.get("userId").and_then(serde_json::Value::as_str), Some("php"));

        let mut claims = serde_json::Map::new();
        claims.insert("userId".into(), "rust".into());
        claims.insert("iat".into(), 1_765_432_100.into());
        claims.insert("exp".into(), 2_080_792_100.into());
        assert_eq!(jwt::encode(&current, claims, 0), RUST_TOKEN);
    }
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn redis_url_encodes_credentials() {
        let dsn = |user: Option<&str>, password: Option<&str>| RedisDsn {
            source: "_APP_REDIS_HOST".to_owned(),
            scheme: "redis".to_owned(),
            host: "redis".to_owned(),
            port: 6379,
            user: user.map(str::to_owned),
            password: password.map(str::to_owned),
            connect_timeout: None,
            read_timeout: None,
        };
        assert_eq!(dsn(None, None).url(), "redis://redis:6379/");
        assert_eq!(dsn(None, Some("p/a?s#s@")).url(), "redis://:p%2Fa%3Fs%23s%40@redis:6379/");
        assert_eq!(dsn(Some("us:er"), Some("pass")).url(), "redis://us%3Aer:pass@redis:6379/");
        let info = redis_info(&dsn(Some("us:er"), Some("p/a?s#s@")).url());
        assert_eq!(info, (Some("us:er".to_owned()), Some("p/a?s#s@".to_owned())));
    }

    /// The user and password the Redis client reads from `url`.
    fn redis_info(url: &str) -> (Option<String>, Option<String>) {
        use utopia_cache::redis::IntoConnectionInfo;
        let info = url.into_connection_info().unwrap();
        let redis = info.redis_settings();
        (redis.username().map(str::to_owned), redis.password().map(str::to_owned))
    }

    /// A new database's DSN starts with the product's engine, whatever its server is called.
    #[test]
    fn product_scheme_is_the_engine() {
        let product_of = |vars: &[(&str, &str)]| {
            let vars: HashMap<String, String> =
                vars.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
            product("documentsdb", "DOCUMENTSDB", "mongodb", |name| utopia_system::env_value(vars.get(name).cloned()))
        };

        let default = product_of(&[]);
        assert_eq!((default.scheme.as_str(), default.databases[0].host.as_str()), ("mongodb", "mongodb"));

        let hosted = product_of(&[("_APP_DB_HOST_DOCUMENTSDB", "documents.internal")]);
        assert_eq!(hosted.scheme, "mongodb");
        assert_eq!(hosted.databases[0].scheme, "mongodb");
        assert_eq!(hosted.databases[0].host, "documents.internal");

        let other = product_of(&[
            ("_APP_DB_HOST_DOCUMENTSDB", "documents.internal"),
            ("_APP_DB_ADAPTER_DOCUMENTSDB", "postgresql"),
        ]);
        assert_eq!(other.scheme, "postgresql");
    }

    fn main_dsn() -> DatabaseDsn {
        DatabaseDsn {
            name: "db_main".to_owned(),
            scheme: "mariadb".to_owned(),
            host: "primary".to_owned(),
            port: 3306,
            user: "user".to_owned(),
            password: "pass".to_owned(),
            database: "appwrite".to_owned(),
        }
    }

    #[test]
    fn the_primary_database_stays_first_for_the_console() {
        let all = databases(
            main_dsn(),
            Some(
                "db_fra1_01=mysql://u:p@shard-1:3307/appwrite,db_fra1_02=mysql://u:p@shard-2/appwrite,db_fra1_03=mongodb://u:p@shard-3/appwrite",
            ),
        );
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["db_main", "db_fra1_01", "db_fra1_02", "db_fra1_03"]);
        assert_eq!(
            database_health_pools(&all),
            ["console", "database_db_fra1_01", "database_db_fra1_02", "database_db_fra1_03"]
        );
        assert_eq!(all[0].host, "primary");
        assert_eq!((all[1].host.as_str(), all[1].port, all[1].scheme.as_str()), ("shard-1", 3307, "mysql"));
        assert_eq!((all[2].port, all[3].port), (3306, 27017), "the scheme's default port");
    }

    #[test]
    fn without_connections_only_the_primary_database() {
        let single = databases(main_dsn(), None);
        assert_eq!(single.len(), 1);
        assert_eq!(database_health_pools(&single), ["console", "database_db_main"]);
        assert_eq!(databases(main_dsn(), Some("")).len(), 1);
        assert_eq!(databases(main_dsn(), Some("no-equals-sign")).len(), 1);
    }

    #[test]
    fn an_entry_named_like_the_primary_is_an_extra_project_database() {
        let all = databases(main_dsn(), Some("alpha=mysql://shard/appwrite,db_main=mysql://u:p@elsewhere/appwrite"));
        assert_eq!(database_health_pools(&all), ["console", "database_alpha", "database_db_main"]);
        assert_eq!(all[0].host, "primary", "the console keeps the primary database");
        assert_eq!((all[2].name.as_str(), all[2].host.as_str()), ("db_main", "elsewhere"));

        let repeated = databases(main_dsn(), Some("alpha=mysql://a/db,db_main=mysql://b/db,alpha=mysql://c/db"));
        assert_eq!(repeated.len(), 4);
        assert_eq!(database_health_pools(&repeated), ["console", "database_alpha", "database_db_main"]);
    }

    fn fallback() -> RedisDsn {
        RedisDsn {
            source: "_APP_REDIS_HOST".to_owned(),
            scheme: "redis".to_owned(),
            host: "redis".to_owned(),
            port: 6379,
            user: None,
            password: Some("secret".to_owned()),
            connect_timeout: Some(Duration::from_secs(3)),
            read_timeout: Some(Duration::from_secs(3)),
        }
    }

    fn servers(vars: &[(&str, &str)]) -> RedisServers {
        let vars: HashMap<String, String> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        RedisServers::new(fallback(), |name| utopia_system::env_value(vars.get(name).cloned()))
    }

    #[test]
    fn without_connection_variables_every_concern_uses_app_redis() {
        let servers = servers(&[("_APP_CONNECTIONS_CACHE", ""), ("_APP_CONNECTIONS_LOCKS", "0")]);
        for dsn in [&servers.cache, &servers.abuse, &servers.locks, &servers.pubsub, &servers.queue] {
            assert_eq!(dsn.url(), "redis://:secret@redis:6379/");
            assert_eq!(dsn.source, "_APP_REDIS_HOST");
            assert!(dsn.is_redis());
        }
    }

    /// Cloud's production values (application-configuration
    /// `cloud/production/cloud/default.yaml`).
    #[test]
    fn cloud_connection_variables_pick_each_server() {
        let servers = servers(&[
            (
                "_APP_CONNECTIONS_CACHE",
                "cache=redis-multiplexing://:p%2Fa%2Bss@cache:6379?readTimeout=0.1&connectTimeout=0.5",
            ),
            (
                "_APP_CONNECTIONS_TIMELIMIT",
                "timelimit=redis://:p%2Fa%2Bss@cache:6379?readTimeout=0.5&connectTimeout=0.5",
            ),
            ("_APP_CONNECTIONS_LOCKS", "lock=redis://:p%2Fa%2Bss@locks:6379?readTimeout=0.5&connectTimeout=0.5"),
            ("_APP_CONNECTIONS_PUBSUB", "pubsub=redis://:p%2Fa%2Bss@pubsub-dragonfly:6379?readTimeout=-1"),
            (
                "_APP_CONNECTIONS_QUEUE",
                "queue=nats://appwrite:n@nats.cloud:4222?replicas=3&deadMaxAge=604800&discard=new",
            ),
        ]);
        assert_eq!(servers.cache.scheme, "redis-multiplexing");
        assert!(servers.cache.is_redis());
        assert_eq!((servers.cache.host.as_str(), servers.cache.port), ("cache", 6379));
        assert_eq!(servers.cache.user, None, "an empty user is none");
        assert_eq!(servers.cache.password.as_deref(), Some("p/a+ss"));
        assert_eq!(servers.cache.url(), "redis://:p%2Fa%2Bss@cache:6379/");
        assert_eq!(
            (servers.abuse.source.as_str(), servers.abuse.host.as_str()),
            ("_APP_CONNECTIONS_TIMELIMIT", "cache")
        );
        let half = Some(Duration::from_millis(500));
        for dsn in [&servers.abuse, &servers.locks] {
            assert_eq!((dsn.connect_timeout, dsn.read_timeout), (half, half));
        }
        assert_eq!(servers.pubsub.read_timeout, None, "-1 is no limit");
        assert_eq!(servers.locks.url(), "redis://:p%2Fa%2Bss@locks:6379/");
        assert_eq!(servers.pubsub.url(), "redis://:p%2Fa%2Bss@pubsub-dragonfly:6379/");
        assert_eq!(servers.queue.scheme, "nats");
        assert!(!servers.queue.is_redis());
    }

    #[test]
    fn the_abuse_limits_follow_the_cache_without_a_timelimit_connection() {
        let servers = servers(&[("_APP_CONNECTIONS_CACHE", "a=redis://cache-1:6380,b=redis://cache-2")]);
        assert_eq!(servers.cache.url(), "redis://cache-1:6380/", "the first entry");
        assert_eq!(servers.abuse.url(), "redis://cache-1:6380/");
        assert_eq!(servers.abuse.source, "_APP_CONNECTIONS_CACHE");
        assert_eq!(servers.abuse.read_timeout, Some(Duration::from_secs(2)), "the default of a DSN without one");
        assert_eq!(servers.locks.read_timeout, Some(Duration::from_secs(3)));
        assert_eq!(servers.locks.url(), "redis://:secret@redis:6379/");
    }

    /// Cloud's `none://` turns a concern off; the abuse limits follow a
    /// cache that is off unless they have their own connection.
    #[test]
    fn none_connections_are_none() {
        let off = servers(&[
            ("_APP_CONNECTIONS_TIMELIMIT", "timelimit=none://localhost"),
            ("_APP_CONNECTIONS_PUBSUB", "pubsub=none://localhost"),
        ]);
        assert!(off.abuse.is_none());
        assert!(!off.abuse.is_redis());
        assert_eq!(off.abuse.source, "_APP_CONNECTIONS_TIMELIMIT");
        assert!(off.pubsub.is_none());
        assert!(!off.cache.is_none());
        assert!(off.cache.is_redis());

        let off = servers(&[("_APP_CONNECTIONS_CACHE", "cache=none://localhost")]);
        assert!(off.cache.is_none());
        assert!(off.abuse.is_none(), "the abuse limits follow the cache");
        assert!(off.locks.is_redis());
    }

    #[test]
    fn a_connection_that_is_not_a_dsn_has_no_scheme() {
        let servers = servers(&[("_APP_CONNECTIONS_LOCKS", "lock=not a dsn"), ("_APP_CONNECTIONS_PUBSUB", "no-name")]);
        assert_eq!((servers.locks.scheme.as_str(), servers.locks.source.as_str()), ("", "_APP_CONNECTIONS_LOCKS"));
        assert!(!servers.locks.is_redis());
        assert_eq!(servers.pubsub.scheme, "");
    }

    #[test]
    fn the_console_database_comes_from_its_connection_when_set() {
        assert_eq!(console_database(main_dsn(), None).host, "primary");
        assert_eq!(console_database(main_dsn(), Some("no-equals-sign")).host, "primary");
        let console =
            console_database(main_dsn(), Some("db_fra1_v14x_01=mysql://u:p%40ss@mysql-console:3306/appwrite"));
        assert_eq!(
            (console.name.as_str(), console.scheme.as_str(), console.host.as_str(), console.password.as_str()),
            ("db_fra1_v14x_01", "mysql", "mysql-console", "p@ss")
        );
        assert_eq!(console.database, "appwrite");
        let all = databases(console, Some("selfhosted_fra1_1=mysql://u:p@mysql-console:3306/appwrite"));
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["db_fra1_v14x_01", "selfhosted_fra1_1"]);
        assert_eq!(database_health_pools(&all), ["console", "database_selfhosted_fra1_1"]);
    }

    /// Every entry registers PHP's `console` pool under the same name, so the
    /// last one with a DSN is the one it connects to.
    #[test]
    fn the_console_database_is_the_last_entry_of_its_connection() {
        let console = console_database(
            main_dsn(),
            Some(
                "db_sgp1_01=mysql://u:p@replica-sgp1:3306/appwrite,db_fra1_01=mysql://u:p@primary-fra1:3307/appwrite,empty=",
            ),
        );
        assert_eq!((console.name.as_str(), console.host.as_str(), console.port), ("db_fra1_01", "primary-fra1", 3307));
    }

    #[test]
    fn each_concern_picks_the_entry_php_connects_to() {
        let picked = servers(&[
            ("_APP_CONNECTIONS_CACHE", "a=redis://cache-1,b=redis://cache-2"),
            ("_APP_CONNECTIONS_TIMELIMIT", "a=redis://limit-1,b=redis://limit-2"),
            ("_APP_CONNECTIONS_LOCKS", "a=redis://locks-1,b=redis://locks-2,c="),
            ("_APP_CONNECTIONS_PUBSUB", "a=redis://pubsub-1,b=redis://pubsub-2"),
            ("_APP_CONNECTIONS_QUEUE", "redis-queue=redis://queue-1, queue=redis://queue-2,other=redis://queue-3"),
        ]);
        assert_eq!(picked.cache.host, "cache-1");
        assert_eq!(picked.abuse.host, "limit-1");
        assert_eq!(picked.locks.host, "locks-2");
        assert_eq!(picked.pubsub.host, "pubsub-2");
        assert_eq!(picked.queue.host, "queue-2");

        let unnamed = servers(&[("_APP_CONNECTIONS_QUEUE", "a=redis://queue-1,b=redis://queue-2")]);
        assert_eq!(unnamed.queue.host, "queue-1", "without a `queue` entry, the first");
    }
}
