//! Configuration for `worker-functions`, matching the environment variables read by the PHP
//! workers on both Appwrite CE and Appwrite Cloud.

use std::collections::HashMap;

use utopia_config::Secret;
use utopia_dsn::Dsn;
use utopia_validators::{Range, Text};

/// The only `_APP_OPTIONS_FORCE_HTTPS` value that forces https (`Https::enabled()`).
const FORCE_HTTPS_ENABLED: &str = "enabled";
const SCHEME_HTTP: &str = "http";
const SCHEME_HTTPS: &str = "https";

/// Everything the worker reads from the environment (or an optional YAML file).
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: QueueConfig,
    #[config]
    pub executor: ExecutorConfig,
    #[config]
    pub database: DatabaseConfig,
    #[config]
    pub redis: RedisConfig,

    /// Maximum concurrent in-flight function executions (`_APP_WORKER_MAX_COROUTINES`).
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "concurrency", Range::new(1, 1024), default = 1)]
    pub concurrency: i64,

    /// Primary API hostname fallback when `message.platform.apiHostname` is absent.
    #[key(env = "_APP_DOMAIN", path = "domain", default = "localhost")]
    pub domain: String,

    /// `APPWRITE_FUNCTION_API_ENDPOINT` uses `https` only when this is `enabled`.
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "force_https", default = "disabled")]
    pub force_https: String,

    /// Comma-separated allowlist for legacy `v2` runtimes (empty allows all).
    #[key(env = "_APP_FUNCTIONS_RUNTIMES", path = "functions.runtimes", default = "")]
    pub runtimes_allowlist: String,

    /// Current OpenSSL key version index (`_APP_OPENSSL_KEY_CURRENT`).
    #[key(env = "_APP_OPENSSL_KEY_CURRENT", path = "openssl.current", default = "1")]
    pub openssl_key_current: String,

    /// Optional per-tenant execution-log sampling rates, e.g. `383496=0.1`.
    #[key(env = "_APP_EXECUTIONS_SAMPLE_RATES", path = "executions.sample_rates", default = "")]
    pub executions_sample_rates: String,

    /// Whether to also update `teams.accessedAt` after updating `projects.accessedAt` (Cloud).
    #[key(env = "_APP_UPDATE_TEAM_ACCESS", path = "update_team_access", default = "disabled")]
    pub update_team_access: String,

    /// Where utopia-queue's OTLP metrics are exported. Without it they are no-ops.
    #[key(env = "_APP_TELEMETRY_ENDPOINT_METRICS", path = "telemetry.metrics")]
    pub metrics: Option<String>,

    /// The pod name (`service.instance.id`).
    #[key(env = "HOSTNAME")]
    pub hostname: Option<String>,

    /// The spans' `region`.
    #[key(env = "_APP_REGION", path = "region")]
    pub region: Option<String>,

    /// The metrics' `service.namespace`: `cloud` on Appwrite Cloud, `self-hosted` otherwise.
    #[key(env = "_APP_EDITION", path = "edition", default = "self-hosted")]
    pub edition: String,

    /// Sentry DSN in Appwrite's `sentry://PROJECT_ID:KEY@HOST/` format.
    #[key(env = "_APP_LOGGING_CONFIG", path = "logging.config")]
    pub logging: Option<Secret<String>>,

    /// Appwrite environment (`production`, `staging`, `development`).
    #[key(env = "_APP_ENV", path = "env", default = "development")]
    pub environment: String,

    /// Release version tagged on Sentry events.
    #[key(env = "_APP_VERSION", path = "version", default = "UNKNOWN")]
    pub version: String,

    /// Server name tagged on Sentry events; falls back to `HOSTNAME`.
    #[key(env = "_APP_LOGGING_SERVICE_IDENTIFIER", path = "logging.service_identifier")]
    pub service_identifier: Option<String>,
}

/// Queue names and per-queue broker DSNs.
#[derive(utopia_config::Config, Debug)]
pub struct QueueConfig {
    #[key(env = "_APP_FUNCTIONS_QUEUE_NAME", path = "queue.functions", Text::new(256), default = "v1-functions")]
    pub functions_name: String,

    #[key(env = "_APP_EXECUTIONS_QUEUE_NAME", path = "queue.executions", Text::new(256), default = "v1-executions")]
    pub executions_name: String,

    #[key(env = "_APP_USAGE_QUEUE_NAME", path = "queue.usage", Text::new(256), default = "v1-stats-usage")]
    pub usage_name: String,

    #[key(env = "_APP_WEBHOOK_QUEUE_NAME", path = "queue.webhooks", Text::new(256), default = "v1-webhooks")]
    pub webhooks_name: String,

    /// Shared queue connection DSN (`[name=]nats://...` or `redis://...`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "queue.default_dsn")]
    pub default_dsn: Option<Secret<String>>,

    /// Override DSN for `v1-functions`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_FUNCTIONS", path = "queue.functions_dsn")]
    pub functions_dsn: Option<Secret<String>>,

    /// Override DSN for `v1-executions`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_EXECUTIONS", path = "queue.executions_dsn")]
    pub executions_dsn: Option<Secret<String>>,

    /// Override DSN for `v1-stats-usage`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_STATS_USAGE", path = "queue.usage_dsn")]
    pub usage_dsn: Option<Secret<String>>,

    /// Override DSN for `v1-webhooks`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_WEBHOOKS", path = "queue.webhooks_dsn")]
    pub webhooks_dsn: Option<Secret<String>>,
}

/// OpenRuntimes Executor connection settings.
#[derive(utopia_config::Config, Debug)]
pub struct ExecutorConfig {
    #[key(env = "_APP_EXECUTOR_HOST", path = "executor.host", Text::new(2048))]
    pub host: String,

    #[key(env = "_APP_EXECUTOR_SECRET", path = "executor.secret", default = "")]
    pub secret: Secret<String>,
}

/// Platform and project database configuration.
#[derive(utopia_config::Config, Debug)]
pub struct DatabaseConfig {
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "database.console")]
    pub console: Option<Secret<String>>,

    #[key(env = ["_APP_CONNECTIONS_DB_PROJECT", "_APP_CONNECTIONS_DATABASE"], path = "database.project")]
    pub project: Option<Secret<String>>,

    #[key(env = "_APP_DB_ADAPTER", path = "database.adapter", default = "postgresql")]
    pub adapter: String,

    #[key(env = "_APP_DB_HOST", path = "database.host", default = "postgresql")]
    pub host: String,

    #[key(env = "_APP_DB_PORT", path = "database.port", Range::new(1, 65535), default = 5432)]
    pub port: i64,

    #[key(env = "_APP_DB_USER", path = "database.user", default = "")]
    pub user: String,

    #[key(env = "_APP_DB_PASS", path = "database.pass", default = "")]
    pub pass: Secret<String>,

    #[key(env = "_APP_DB_SCHEMA", path = "database.schema", default = "appwrite")]
    pub schema: String,

    /// Platform database table prefix (defaults to `console15x` when `_APP_EDITION=cloud`, else `_console`).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,

    /// Comma-separated pool names (`database_<name>`) that use shared tables (`_tenant`).
    #[key(env = "_APP_DATABASE_SHARED_TABLES", path = "database.shared_tables", default = "")]
    pub shared_tables: String,

    /// Comma-separated `from=to` database shard redirection pairs.
    #[key(env = "_APP_DATABASE_MIGRATION_MAPPING", path = "database.migration_mapping", default = "")]
    pub migration_mapping: String,
}

/// Redis servers for cache, locks, pubsub, and fallback queues.
#[derive(utopia_config::Config, Debug)]
pub struct RedisConfig {
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", default = "redis")]
    pub host: String,

    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Range::new(1, 65535), default = 6379)]
    pub port: i64,

    #[key(env = "_APP_REDIS_USER", path = "redis.user", default = "")]
    pub user: String,

    #[key(env = "_APP_REDIS_PASS", path = "redis.pass", default = "")]
    pub pass: Secret<String>,

    #[key(env = "_APP_CONNECTIONS_CACHE", path = "redis.cache")]
    pub cache: Option<Secret<String>>,

    #[key(env = "_APP_CACHE_NAMESPACE", path = "redis.cache_namespace", default = "")]
    pub cache_namespace: String,

    /// The shared cache's writer (`utopia_cache::AnyCodec::named`): igbinary when empty.
    #[key(env = "_APP_CACHE_CODEC", path = "redis.cache_codec", default = "")]
    pub cache_codec: String,

    #[key(env = "_APP_CONNECTIONS_LOCKS", path = "redis.locks")]
    pub locks: Option<Secret<String>>,

    #[key(env = "_APP_CONNECTIONS_PUBSUB", path = "redis.pubsub")]
    pub pubsub: Option<Secret<String>>,
}

/// Parsed database pool DSN entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedDsn {
    pub name: String,
    pub dsn: String,
}

impl Config {
    /// Fallback Redis URL constructed from `_APP_REDIS_*`.
    pub fn fallback_redis_url(&self) -> String {
        let auth = match (self.redis.user.as_str(), self.redis.pass.expose().as_str()) {
            ("", "") => String::new(),
            ("", pass) => format!(":{}@", percent_encode_userinfo(pass)),
            (user, "") => format!("{}@", percent_encode_userinfo(user)),
            (user, pass) => format!("{}:{}@", percent_encode_userinfo(user), percent_encode_userinfo(pass)),
        };
        format!("redis://{}{}:{}", auth, self.redis.host, self.redis.port)
    }

    /// Resolves a queue's broker DSN:
    /// 1. Per-queue override (`_APP_CONNECTIONS_QUEUE_*`): if it contains `://`, strip optional
    ///    `name=` and use it directly; otherwise treat it as a named pool in `_APP_CONNECTIONS_QUEUE`
    ///    (e.g. `queue-nats-t2`, `queue-usage`).
    /// 2. Named `queue=` entry in `_APP_CONNECTIONS_QUEUE` (falling back to its first entry).
    /// 3. Self-hosted Redis fallback (`_APP_REDIS_*`).
    pub fn resolve_queue_dsn(&self, override_dsn: Option<&Secret<String>>) -> String {
        let shared = self.queue.default_dsn.as_ref().map(|s| s.expose().trim()).unwrap_or("");
        if let Some(raw) = override_dsn.map(|s| s.expose().trim()).filter(|s| !s.is_empty()) {
            if raw.contains("://") {
                return extract_named_connection(raw, "queue");
            }
            if !shared.is_empty()
                && let Some(found) = find_named_connection(shared, raw)
            {
                return found;
            }
        }
        if !shared.is_empty() {
            let resolved = extract_named_connection(shared, "queue");
            if !resolved.is_empty() {
                return resolved;
            }
        }
        self.fallback_redis_url()
    }

    /// Platform database table namespace (`_APP_DATABASE_PLATFORM_NAMESPACE`, else `console15x` on
    /// Cloud and `_console` on self-hosted CE).
    pub fn platform_namespace(&self) -> String {
        if let Some(ns) = self.database.platform_namespace.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return ns.to_owned();
        }
        if self.edition.eq_ignore_ascii_case("cloud") { "console15x".to_owned() } else { "_console".to_owned() }
    }

    /// Resolves a Redis service DSN (`cache`, `locks`), normalizing `redis-multiplexing://`
    /// to `redis://` and stripping leading `name=`.
    pub fn resolve_redis_dsn(&self, override_dsn: Option<&Secret<String>>) -> String {
        let raw = override_dsn
            .map(|s| s.expose().trim())
            .filter(|s| !s.is_empty())
            .map(|s| extract_named_connection(s, ""))
            .unwrap_or_else(|| self.fallback_redis_url());
        normalize_redis_url(&raw)
    }

    /// Resolves the Redis Pub/Sub DSN (`_APP_CONNECTIONS_PUBSUB` -> fallback Redis).
    /// Returns `None` when explicitly disabled with `none://`.
    pub fn resolve_pubsub_dsn(&self) -> Option<String> {
        let raw = self
            .redis
            .pubsub
            .as_ref()
            .map(|s| s.expose().trim())
            .filter(|s| !s.is_empty())
            .map(|s| extract_named_connection(s, "pubsub"))
            .unwrap_or_else(|| self.fallback_redis_url());
        if raw.starts_with("none://") || raw.eq_ignore_ascii_case("none") {
            return None;
        }
        Some(normalize_redis_url(&raw))
    }

    /// Console database DSN (`_APP_CONNECTIONS_DB_CONSOLE` or `_APP_DB_*`).
    pub fn console_db_dsn(&self) -> String {
        if let Some(raw) = self.database.console.as_ref().map(|s| s.expose().trim()).filter(|s| !s.is_empty()) {
            return extract_named_connection(raw, "console");
        }
        let adapter = self.database.adapter.trim();
        let auth = match (self.database.user.as_str(), self.database.pass.expose().as_str()) {
            ("", "") => String::new(),
            ("", pass) => format!(":{}@", percent_encode_userinfo(pass)),
            (user, "") => format!("{}@", percent_encode_userinfo(user)),
            (user, pass) => format!("{}:{}@", percent_encode_userinfo(user), percent_encode_userinfo(pass)),
        };
        format!("{adapter}://{auth}{}:{}/{}", self.database.host, self.database.port, self.database.schema)
    }

    /// Project database shard DSNs (`_APP_CONNECTIONS_DB_PROJECT` / `_APP_CONNECTIONS_DATABASE`),
    /// each keyed by its pool name (`database_<name>`). Falls back to console DB as `database_db_main`.
    pub fn project_db_dsns(&self) -> Vec<NamedDsn> {
        let mut out = Vec::new();
        if let Some(raw) = self.database.project.as_ref().map(|s| s.expose().trim()).filter(|s| !s.is_empty()) {
            for (idx, entry) in split_connection_entries(raw).into_iter().enumerate() {
                let (name, dsn) = split_named_dsn(entry, &format!("db_{idx}"));
                let pool_name = if name.starts_with("database_") { name } else { format!("database_{name}") };
                out.push(NamedDsn { name: pool_name, dsn });
            }
        }
        if out.is_empty() {
            out.push(NamedDsn { name: "database_db_main".to_owned(), dsn: self.console_db_dsn() });
        }
        out
    }

    /// Pool names configured for shared tables (`_tenant`).
    pub fn shared_tables(&self) -> Vec<String> {
        self.database
            .shared_tables
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| if s.starts_with("database_") { s.to_owned() } else { format!("database_{s}") })
            .collect()
    }

    /// Database shard migration redirect map (`from -> to`, both `database_`-prefixed).
    pub fn migration_mapping(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for pair in self.database.migration_mapping.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((from, to)) = pair.split_once('=') {
                let from = from.trim();
                let to = to.trim();
                if from.is_empty() || to.is_empty() {
                    continue;
                }
                let from = if from.starts_with("database_") { from.to_owned() } else { format!("database_{from}") };
                let to = if to.starts_with("database_") { to.to_owned() } else { format!("database_{to}") };
                map.insert(from, to);
            }
        }
        map
    }

    /// Per-tenant execution-log sampling rates (`tenant_sequence -> keep_fraction`).
    pub fn sample_rates(&self) -> Result<HashMap<i64, f64>, String> {
        parse_sample_rates(&self.executions_sample_rates)
    }

    /// Legacy v2 runtime allowlist from `_APP_FUNCTIONS_RUNTIMES`.
    pub fn runtimes_v2_allowlist(&self) -> Vec<String> {
        self.runtimes_allowlist.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
    }

    /// Whether `teams.accessedAt` should be updated alongside `projects.accessedAt`.
    pub fn update_team_access(&self) -> bool {
        self.update_team_access.eq_ignore_ascii_case("enabled")
    }

    /// `Https::scheme()`: `https` only when `_APP_OPTIONS_FORCE_HTTPS` is `enabled`, else `http`.
    pub fn protocol(&self) -> &'static str {
        if self.force_https == FORCE_HTTPS_ENABLED { SCHEME_HTTPS } else { SCHEME_HTTP }
    }
}

/// Loads all `_APP_OPENSSL_KEY_V<n>` environment variables, which decrypt stored values, and
/// the key tokens are signed with, which must be set.
#[derive(Debug, Clone)]
pub struct OpenSslKeys {
    pub versions: HashMap<String, String>,
    /// `SigningKey::current()`: `_APP_SIGNING_KEY_V<_APP_SIGNING_KEY_CURRENT>`, required.
    pub signing: String,
}

impl OpenSslKeys {
    pub fn from_env(current_version: &str) -> Result<Self, String> {
        Self::from_iter(current_version, std::env::vars())
    }

    pub fn from_iter(current_version: &str, vars: impl IntoIterator<Item = (String, String)>) -> Result<Self, String> {
        let mut versions = HashMap::new();
        let mut signing_versions = HashMap::new();
        let mut signing_version = "1".to_owned();
        for (k, v) in vars {
            if let Some(ver) = k.strip_prefix("_APP_OPENSSL_KEY_V")
                && !ver.is_empty()
                && !v.is_empty()
            {
                versions.insert(ver.to_owned(), v);
            } else if let Some(ver) = k.strip_prefix("_APP_SIGNING_KEY_V")
                && !ver.is_empty()
                && !v.is_empty()
            {
                signing_versions.insert(ver.to_owned(), v);
            } else if k == "_APP_SIGNING_KEY_CURRENT" && !v.is_empty() && v != "0" {
                signing_version = v;
            }
        }
        versions
            .get(current_version)
            .or_else(|| versions.get("1"))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("missing _APP_OPENSSL_KEY_V{current_version}"))?;
        let signing = signing_versions
            .remove(&signing_version)
            .ok_or_else(|| format!("_APP_SIGNING_KEY_V{signing_version} is not set. Set it to sign tokens."))?;
        Ok(Self { versions, signing })
    }
}

/// Parses `_APP_EXECUTIONS_SAMPLE_RATES` (`"383496=0.1,123=0.5"`).
pub fn parse_sample_rates(raw: &str) -> Result<HashMap<i64, f64>, String> {
    let mut rates = HashMap::new();
    for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((tenant_str, rate_str)) = entry.split_once('=') else {
            return Err(format!("invalid _APP_EXECUTIONS_SAMPLE_RATES entry '{entry}': expected tenant=rate"));
        };
        let tenant: i64 = tenant_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid tenant id '{}' in _APP_EXECUTIONS_SAMPLE_RATES", tenant_str.trim()))?;
        let rate: f64 = rate_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid sample rate '{}' in _APP_EXECUTIONS_SAMPLE_RATES", rate_str.trim()))?;
        if !rate.is_finite() || !(0.0..=1.0).contains(&rate) {
            return Err(format!("sample rate {rate} for tenant {tenant} must be in [0.0, 1.0]"));
        }
        rates.insert(tenant, rate);
    }
    Ok(rates)
}

/// Splits a comma-separated Appwrite `_APP_CONNECTIONS_*` list into entries without splitting
/// commas inside query parameters such as `backoff=30,120,600`.
pub fn split_connection_entries(raw: &str) -> Vec<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut entries = Vec::new();
    let mut start = 0usize;
    let bytes = trimmed.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b',' {
            let rest = trimmed[i + 1..].trim_start();
            let starts_new = rest.find("://").is_some_and(|s| !rest[..s].contains([',', '&', '?', ' ']));
            if starts_new {
                let entry = trimmed[start..i].trim();
                if !entry.is_empty() {
                    entries.push(entry);
                }
                start = i + 1;
            }
        }
    }
    if start < trimmed.len() {
        let entry = trimmed[start..].trim();
        if !entry.is_empty() {
            entries.push(entry);
        }
    }
    entries
}

/// Finds an entry with exact name `target_name` in a comma-separated `_APP_CONNECTIONS_*` list.
pub fn find_named_connection(raw: &str, target_name: &str) -> Option<String> {
    for entry in split_connection_entries(raw) {
        let (name, dsn) = split_named_dsn(entry, "");
        if name == target_name && !dsn.is_empty() {
            return Some(dsn);
        }
    }
    None
}

/// Extracts `preferred_name=dsn` from a comma-separated `_APP_CONNECTIONS_*` list, falling back to
/// the first entry if `preferred_name` is empty or absent.
pub fn extract_named_connection(raw: &str, preferred_name: &str) -> String {
    let mut first: Option<String> = None;
    for entry in split_connection_entries(raw) {
        let (name, dsn) = split_named_dsn(entry, "");
        if !preferred_name.is_empty() && name == preferred_name && !dsn.is_empty() {
            return dsn;
        }
        if !dsn.is_empty() {
            first.get_or_insert(dsn);
        }
    }
    first.unwrap_or_default()
}

/// Splits an optional `name=scheme://...` entry into `(name, dsn)`.
pub fn split_named_dsn(entry: &str, default_name: &str) -> (String, String) {
    if let Some(scheme_pos) = entry.find("://") {
        let prefix = &entry[..scheme_pos];
        if let Some(eq_pos) = prefix.find('=') {
            let name = entry[..eq_pos].trim();
            let dsn = entry[eq_pos + 1..].trim();
            return (if name.is_empty() { default_name.to_owned() } else { name.to_owned() }, dsn.to_owned());
        }
    }
    (default_name.to_owned(), entry.trim().to_owned())
}

/// Normalizes Appwrite's `redis-multiplexing://` scheme (and strips query params unknown to `redis-rs`)
/// into a standard `redis://` connection URL.
pub fn normalize_redis_url(raw: &str) -> String {
    let normalized = if let Some(rest) = raw.strip_prefix("redis-multiplexing://") {
        format!("redis://{rest}")
    } else {
        raw.to_owned()
    };
    let Ok(dsn) = Dsn::parse(&normalized) else {
        return normalized;
    };
    let scheme = match dsn.scheme() {
        "rediss" | "tls" => "rediss",
        _ => "redis",
    };
    let auth = match (dsn.user(), dsn.password()) {
        (None, None) => String::new(),
        (None, Some(pass)) => format!(":{}@", percent_encode_userinfo(&String::from_utf8_lossy(pass))),
        (Some(user), None) => format!("{}@", percent_encode_userinfo(&String::from_utf8_lossy(user))),
        (Some(user), Some(pass)) => format!(
            "{}:{}@",
            percent_encode_userinfo(&String::from_utf8_lossy(user)),
            percent_encode_userinfo(&String::from_utf8_lossy(pass))
        ),
    };
    let port = dsn.port().unwrap_or(6379);
    format!("{scheme}://{auth}{}:{port}", dsn.host())
}

fn percent_encode_userinfo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::*;

    #[test]
    fn resolves_cloud_named_connections_and_fallbacks() {
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_EXECUTOR_HOST", "http://executor/v1"),
            ("_APP_EDITION", "cloud"),
            ("_APP_WORKER_MAX_COROUTINES", "30"),
            (
                "_APP_CONNECTIONS_QUEUE",
                "feed=redis://queue-dragonfly:6379,queue=nats://nats.cloud:4222?backoff=30,120,600,queue-nats-t2=nats://nats.cloud:4222?tier=t2,queue-nats-t3=nats://nats.cloud:4222?tier=t3",
            ),
            ("_APP_CONNECTIONS_QUEUE_FUNCTIONS", "nats://nats.cloud:4222?ackWait=300"),
            ("_APP_CONNECTIONS_QUEUE_STATS_USAGE", "queue-nats-t3"),
            ("_APP_CONNECTIONS_QUEUE_WEBHOOKS", "queue-nats-t2"),
            ("_APP_CONNECTIONS_CACHE", "cache=redis-multiplexing://:s%40cret@cache:6379?readTimeout=0.1"),
            ("_APP_CACHE_NAMESPACE", "v2:"),
            ("_APP_CACHE_CODEC", "msgpack"),
            ("_APP_CONNECTIONS_DB_PROJECT", "db_a=mysql://u:p@h1:3306/appwrite,db_b=mysql://u:p@h2:3306/appwrite"),
            ("_APP_DATABASE_SHARED_TABLES", "database_db_a,db_b"),
            ("_APP_DATABASE_MIGRATION_MAPPING", "db_a=db_b"),
            ("_APP_EXECUTIONS_SAMPLE_RATES", "383496=0.1"),
        ])])
        .unwrap();

        assert_eq!(config.concurrency, 30);
        assert_eq!(config.resolve_queue_dsn(config.queue.functions_dsn.as_ref()), "nats://nats.cloud:4222?ackWait=300");
        assert_eq!(
            config.resolve_queue_dsn(config.queue.executions_dsn.as_ref()),
            "nats://nats.cloud:4222?backoff=30,120,600"
        );
        assert_eq!(config.resolve_queue_dsn(config.queue.usage_dsn.as_ref()), "nats://nats.cloud:4222?tier=t3");
        assert_eq!(config.resolve_queue_dsn(config.queue.webhooks_dsn.as_ref()), "nats://nats.cloud:4222?tier=t2");
        assert_eq!(config.resolve_redis_dsn(config.redis.cache.as_ref()), "redis://:s%40cret@cache:6379");
        assert_eq!(config.resolve_pubsub_dsn().as_deref(), Some("redis://redis:6379"));
        assert_eq!(config.redis.cache_namespace, "v2:");
        assert_eq!(config.redis.cache_codec, "msgpack");
        assert_eq!(config.platform_namespace(), "console15x");
        assert_eq!(
            config.project_db_dsns(),
            vec![
                NamedDsn { name: "database_db_a".into(), dsn: "mysql://u:p@h1:3306/appwrite".into() },
                NamedDsn { name: "database_db_b".into(), dsn: "mysql://u:p@h2:3306/appwrite".into() },
            ]
        );
        assert_eq!(config.shared_tables(), vec!["database_db_a", "database_db_b"]);
        assert_eq!(config.migration_mapping().get("database_db_a").map(String::as_str), Some("database_db_b"));
        assert_eq!(config.sample_rates().unwrap().get(&383496), Some(&0.1));
    }

    #[test]
    fn protocol_is_https_only_when_force_https_is_enabled() {
        let protocol = |force_https: Option<&str>| {
            let mut pairs = vec![("_APP_EXECUTOR_HOST", "http://executor/v1")];
            pairs.extend(force_https.map(|value| ("_APP_OPTIONS_FORCE_HTTPS", value)));
            Config::load(&[&Environment::from_iter(pairs)]).unwrap().protocol()
        };
        assert_eq!(protocol(None), "http");
        assert_eq!(protocol(Some("")), "http");
        assert_eq!(protocol(Some("true")), "http");
        assert_eq!(protocol(Some("disabled")), "http");
        assert_eq!(protocol(Some("enabled")), "https");
    }

    #[test]
    fn none_pubsub_disables_realtime_connection() {
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_EXECUTOR_HOST", "http://executor/v1"),
            ("_APP_CONNECTIONS_PUBSUB", "pubsub=none://localhost"),
        ])])
        .unwrap();
        assert_eq!(config.resolve_pubsub_dsn(), None);
    }

    #[test]
    fn rejects_out_of_range_sample_rates() {
        assert!(parse_sample_rates("383496=1.5").is_err());
        assert!(parse_sample_rates("383496=-0.1").is_err());
        assert!(parse_sample_rates("bad").is_err());
    }

    #[test]
    fn refuses_to_start_without_a_signing_key() {
        let error = OpenSslKeys::from_iter(
            "2",
            vec![("_APP_OPENSSL_KEY_V1".into(), "key-one".into()), ("_APP_OPENSSL_KEY_V2".into(), "key-two".into())],
        )
        .unwrap_err();
        assert_eq!(error, "_APP_SIGNING_KEY_V1 is not set. Set it to sign tokens.");
    }

    #[test]
    fn signs_with_the_current_signing_key() {
        let keys = OpenSslKeys::from_iter(
            "1",
            vec![
                ("_APP_OPENSSL_KEY_V1".into(), "key-one".into()),
                ("_APP_SIGNING_KEY_V1".into(), "signing-one".into()),
                ("_APP_SIGNING_KEY_V2".into(), "signing-two".into()),
                ("_APP_SIGNING_KEY_CURRENT".into(), "2".into()),
            ],
        )
        .unwrap();
        assert_eq!(keys.signing, "signing-two");
        assert_eq!(
            keys.versions.get("1").map(String::as_str),
            Some("key-one"),
            "Data keeps decrypting with the encryption key"
        );
    }
}
