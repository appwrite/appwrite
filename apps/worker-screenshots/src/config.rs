//! Configuration for `worker-screenshots`: reads the same environment variables as the PHP
//! `worker-screenshots` process (and an optional YAML file passed as `argv[1]`).

use std::collections::HashMap;

use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// The only `_APP_OPTIONS_FORCE_HTTPS` value that forces https (`Https::enabled()`).
const FORCE_HTTPS_ENABLED: &str = "enabled";
const SCHEME_HTTP: &str = "http";
const SCHEME_HTTPS: &str = "https";

/// Everything the worker is configured with.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub database: Database,
    #[config]
    pub redis: Redis,
    #[config]
    pub storage: Storage,
    #[config]
    pub screenshots: Screenshots,
    /// Maximum concurrent screenshot jobs (`_APP_WORKER_MAX_COROUTINES`).
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "worker.concurrency", Range::new(1, 512), default = 1)]
    pub concurrency: u64,
    /// Shared worker telemetry, spans, and error reporting settings.
    #[config]
    pub worker: appwrite_worker::Config,
}

/// Queue names and broker DSNs.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    /// Optional screenshots-specific queue name override.
    #[key(env = "_APP_SCREENSHOTS_QUEUE_NAME", path = "queue.screenshots_name")]
    pub screenshots_name: Option<String>,
    /// Generic worker queue name (`_APP_QUEUE_NAME`, default `v1-screenshots`).
    #[key(env = "_APP_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-screenshots")]
    pub name: String,
    #[key(env = "_APP_CONNECTIONS_QUEUE_SCREENSHOTS", path = "queue.dsn")]
    pub screenshots_dsn: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    pub fallback: Option<Secret<String>>,
}

/// Platform (console) and project SQL database settings.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// Named or direct console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, e.g. `console=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "database.console_dsn")]
    pub console_dsn: Option<Secret<String>>,
    /// Comma-separated project shard DSNs (`_APP_CONNECTIONS_DB_PROJECT`, e.g. `shard1=mysql://...,shard2=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_PROJECT", path = "database.project_dsn")]
    pub project_dsn: Option<Secret<String>>,
    /// Comma-separated pool names that use shared tables (`_APP_DATABASE_SHARED_TABLES`).
    #[key(env = "_APP_DATABASE_SHARED_TABLES", path = "database.shared_tables", default = "")]
    pub shared_tables: String,
    /// Shard migration map (`_APP_DATABASE_MIGRATION_MAPPING`, `old=new,...`).
    #[key(env = "_APP_DATABASE_MIGRATION_MAPPING", path = "database.migration_mapping", default = "")]
    pub migration_mapping: String,
    #[key(env = "_APP_DB_ADAPTER", path = "database.adapter", default = "")]
    pub adapter: String,
    #[key(env = "_APP_DB_HOST", path = "database.host", default = "postgresql")]
    pub host: String,
    #[key(env = "_APP_DB_PORT", path = "database.port", Range::new(1, 65535), default = 5432)]
    pub port: u64,
    #[key(env = "_APP_DB_USER", path = "database.user", default = "")]
    pub user: String,
    #[key(env = "_APP_DB_PASS", default = "")]
    pub pass: Secret<String>,
    #[key(env = "_APP_DB_SCHEMA", path = "database.schema", default = "appwrite")]
    pub schema: String,
    /// Platform database table prefix (defaults to `console15x` when `_APP_EDITION=cloud`, else `_console`).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,
}

/// Redis settings for cache, pubsub (Realtime), and fallback queue.
#[derive(utopia_config::Config, Debug)]
pub struct Redis {
    #[key(env = "_APP_CONNECTIONS_CACHE", path = "cache.dsn")]
    pub cache_dsn: Option<Secret<String>>,
    /// Cache key prefix (defaults to `v2:` when `_APP_EDITION=cloud`, else empty).
    #[key(env = "_APP_CACHE_NAMESPACE", path = "cache.namespace")]
    pub cache_namespace: Option<String>,
    /// The shared cache's writer (`utopia_cache::AnyCodec::named`): igbinary when unset.
    #[key(env = "_APP_CACHE_CODEC", path = "cache.codec")]
    pub cache_codec: Option<String>,
    #[key(env = "_APP_CONNECTIONS_PUBSUB", path = "pubsub.dsn")]
    pub pubsub_dsn: Option<Secret<String>>,
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", default = "redis")]
    pub host: String,
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Range::new(1, 65535), default = 6379)]
    pub port: u64,
    #[key(env = "_APP_REDIS_USER", path = "redis.user", default = "")]
    pub user: String,
    #[key(env = "_APP_REDIS_PASS", default = "")]
    pub pass: Secret<String>,
}

/// Storage backend settings mirroring `getDevice()` in `app/init/resources.php`.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Storage {
    #[key(env = "_APP_STORAGE_DEVICE", path = "storage.device", default = "local")]
    pub device: String,
    #[key(env = "_APP_CONNECTIONS_STORAGE", path = "storage.dsn")]
    pub connection: Option<Secret<String>>,
    #[key(env = "_APP_STORAGE_S3_ACCESS_KEY", path = "storage.s3.access_key", default = "")]
    pub s3_access_key: String,
    #[key(env = "_APP_STORAGE_S3_SECRET", default = "")]
    pub s3_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_S3_REGION", path = "storage.s3.region", default = "")]
    pub s3_region: String,
    #[key(env = "_APP_STORAGE_S3_BUCKET", path = "storage.s3.bucket", default = "")]
    pub s3_bucket: String,
    #[key(env = "_APP_STORAGE_S3_ENDPOINT", path = "storage.s3.endpoint", default = "")]
    pub s3_endpoint: String,
    #[key(env = "_APP_STORAGE_S3_PATH_STYLE", path = "storage.s3.path_style", default = "")]
    pub s3_path_style: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_ACCESS_KEY", path = "storage.do_spaces.access_key", default = "")]
    pub do_spaces_access_key: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_SECRET", default = "")]
    pub do_spaces_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_DO_SPACES_REGION", path = "storage.do_spaces.region", default = "")]
    pub do_spaces_region: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_BUCKET", path = "storage.do_spaces.bucket", default = "")]
    pub do_spaces_bucket: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_ACCESS_KEY", path = "storage.backblaze.access_key", default = "")]
    pub backblaze_access_key: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_SECRET", default = "")]
    pub backblaze_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_BACKBLAZE_REGION", path = "storage.backblaze.region", default = "")]
    pub backblaze_region: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_BUCKET", path = "storage.backblaze.bucket", default = "")]
    pub backblaze_bucket: String,
    #[key(env = "_APP_STORAGE_LINODE_ACCESS_KEY", path = "storage.linode.access_key", default = "")]
    pub linode_access_key: String,
    #[key(env = "_APP_STORAGE_LINODE_SECRET", default = "")]
    pub linode_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_LINODE_REGION", path = "storage.linode.region", default = "")]
    pub linode_region: String,
    #[key(env = "_APP_STORAGE_LINODE_BUCKET", path = "storage.linode.bucket", default = "")]
    pub linode_bucket: String,
    #[key(env = "_APP_STORAGE_WASABI_ACCESS_KEY", path = "storage.wasabi.access_key", default = "")]
    pub wasabi_access_key: String,
    #[key(env = "_APP_STORAGE_WASABI_SECRET", default = "")]
    pub wasabi_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_WASABI_REGION", path = "storage.wasabi.region", default = "")]
    pub wasabi_region: String,
    #[key(env = "_APP_STORAGE_WASABI_BUCKET", path = "storage.wasabi.bucket", default = "")]
    pub wasabi_bucket: String,
}

/// Browser service, router, and ephemeral JWT settings.
#[derive(utopia_config::Config, Debug)]
pub struct Screenshots {
    #[key(
        env = "_APP_BROWSER_HOST",
        path = "screenshots.browser_host",
        Text::new(1024),
        default = "http://appwrite-browser:3000/v1"
    )]
    pub browser_host: String,
    #[key(env = "_APP_WORKER_SCREENSHOTS_ROUTER", path = "screenshots.router", default = "")]
    pub router: String,
    #[key(env = "_APP_SITES_TIMEOUT", path = "screenshots.timeout", Range::new(1, 3600), default = 60)]
    pub timeout: u64,
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "platform.force_https", default = "disabled")]
    pub force_https: String,
    #[key(env = "_APP_SIGNING_KEY_CURRENT", path = "signing.current", default = "1")]
    pub signing_key_current: String,
}

/// One configured project SQL shard (`pool_name` e.g. `database_selfhosted_fra1_1` → `dsn`).
#[derive(Debug, Clone)]
pub struct ShardDsn {
    pub name: String,
    pub dsn: String,
}

/// Versioned `_APP_SIGNING_KEY_V*` map; the current version signs ephemeral capture JWTs.
#[derive(Debug, Clone, Default)]
pub struct SigningKeys {
    pub versions: HashMap<String, String>,
    pub current: String,
}

impl SigningKeys {
    pub fn from_env(current_version: &str) -> Self {
        let mut versions = HashMap::new();
        for (k, v) in std::env::vars() {
            if let Some(ver) = k.strip_prefix("_APP_SIGNING_KEY_V")
                && !ver.is_empty()
                && !v.is_empty()
            {
                versions.insert(ver.to_owned(), v);
            }
        }
        let current = current_version.trim();
        let current = if current.is_empty() { "1".to_owned() } else { current.to_owned() };
        Self { versions, current }
    }

    /// Returns `_APP_SIGNING_KEY_V{_APP_SIGNING_KEY_CURRENT}`, matching
    /// `Appwrite\Auth\SigningKey::current()`, or the error to stop with when it is not set.
    pub fn signing_key(&self) -> Result<&str, String> {
        self.versions
            .get(&self.current)
            .map(String::as_str)
            .filter(|k| !k.is_empty())
            .ok_or_else(|| format!("_APP_SIGNING_KEY_V{} is not set. Set it to sign tokens.", self.current))
    }
}

impl Config {
    /// Queue name to consume (`_APP_SCREENSHOTS_QUEUE_NAME` → `_APP_QUEUE_NAME` → `v1-screenshots`).
    pub fn queue_name(&self) -> &str {
        self.queue.screenshots_name.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or_else(|| {
            let name = self.queue.name.trim();
            if name.is_empty() { "v1-screenshots" } else { name }
        })
    }

    /// Resolves the screenshots queue DSN (`_APP_CONNECTIONS_QUEUE_SCREENSHOTS` → `_APP_CONNECTIONS_QUEUE` → Redis fallback).
    pub fn screenshots_queue_dsn(&self) -> String {
        let own = self.queue.screenshots_dsn.as_ref().map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return own.to_owned();
        }
        let name = if own.is_empty() { "queue" } else { own };
        match self.queue.fallback.as_ref().map_or("", |list| utopia_dsn::list::named(list.expose(), name)) {
            "" => self.redis_fallback_dsn(),
            dsn => dsn.to_owned(),
        }
    }

    /// Resolves the Redis cache DSN (`_APP_CONNECTIONS_CACHE` → Redis fallback). Returns `None` when `none://`.
    pub fn cache_dsn(&self) -> Option<String> {
        if let Some(raw) = &self.redis.cache_dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = utopia_dsn::list::unnamed(first);
            if dsn.is_empty() || dsn.starts_with("none://") {
                return None;
            }
            return Some(normalize_redis_url(dsn));
        }
        let dsn = self.redis_fallback_dsn();
        if dsn.is_empty() { None } else { Some(dsn) }
    }

    /// Resolves the Redis Pub/Sub DSN (`_APP_CONNECTIONS_PUBSUB` → Redis fallback). Returns `None` when `none://`.
    pub fn pubsub_dsn(&self) -> Option<String> {
        if let Some(raw) = &self.redis.pubsub_dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = utopia_dsn::list::unnamed(first);
            if dsn.is_empty() || dsn.starts_with("none://") {
                return None;
            }
            return Some(normalize_redis_url(dsn));
        }
        let dsn = self.redis_fallback_dsn();
        if dsn.is_empty() { None } else { Some(dsn) }
    }

    /// Fallback Redis DSN built from `_APP_REDIS_*`.
    pub fn redis_fallback_dsn(&self) -> String {
        let host = self.redis.host.trim();
        if host.is_empty() {
            return String::new();
        }
        let encode = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
        let user = self.redis.user.trim();
        let pass = self.redis.pass.expose();
        match (user.is_empty(), pass.is_empty()) {
            (true, true) => format!("redis://{host}:{}", self.redis.port),
            (true, false) => format!("redis://:{}@{host}:{}", encode(pass), self.redis.port),
            (false, true) => format!("redis://{}@{host}:{}", encode(user), self.redis.port),
            (false, false) => format!("redis://{}:{}@{host}:{}", encode(user), encode(pass), self.redis.port),
        }
    }

    /// Resolves the platform (console) SQL DSN (`_APP_CONNECTIONS_DB_CONSOLE` → `_APP_DB_*`).
    pub fn platform_db_dsn(&self) -> String {
        if let Some(raw) = &self.database.console_dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = utopia_dsn::list::unnamed(first);
            if dsn.contains("://") {
                return dsn.to_owned();
            }
        }
        self.fallback_db_dsn()
    }

    /// Resolves all project database shards (`_APP_CONNECTIONS_DB_PROJECT` → `database_db_main` fallback).
    pub fn project_db_dsns(&self) -> Vec<ShardDsn> {
        let mut out = Vec::new();
        if let Some(raw) = &self.database.project_dsn {
            for entry in raw.expose().split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (name, dsn) = match entry.split_once('=') {
                    Some((n, d)) if !n.contains("://") => (n.trim(), d.trim()),
                    _ => ("db_main", entry),
                };
                if dsn.contains("://") {
                    let pool_name =
                        if name.starts_with("database_") { name.to_owned() } else { format!("database_{name}") };
                    out.push(ShardDsn { name: pool_name, dsn: dsn.to_owned() });
                }
            }
        }
        if out.is_empty() {
            out.push(ShardDsn { name: "database_db_main".to_owned(), dsn: self.fallback_db_dsn() });
        }
        out
    }

    fn fallback_db_dsn(&self) -> String {
        let scheme = match self.database.adapter.trim().to_ascii_lowercase().as_str() {
            "mariadb" | "mysql" => "mysql",
            "postgresql" | "postgres" | "pgsql" => "postgresql",
            "mongodb" | "mongo" => "mongodb",
            _ => {
                let host_lower = self.database.host.to_ascii_lowercase();
                if host_lower.contains("mariadb") || host_lower.contains("mysql") || self.database.port == 3306 {
                    "mysql"
                } else if host_lower.contains("mongo") || self.database.port == 27017 {
                    "mongodb"
                } else {
                    "postgresql"
                }
            }
        };
        let encode = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
        let user = self.database.user.trim();
        let pass = self.database.pass.expose();
        let auth = match (user.is_empty(), pass.is_empty()) {
            (true, true) => String::new(),
            (true, false) => format!(":{}@", encode(pass)),
            (false, true) => format!("{}@", encode(user)),
            (false, false) => format!("{}:{}@", encode(user), encode(pass)),
        };
        let schema = self.database.schema.trim().trim_start_matches('/');
        format!("{scheme}://{auth}{}:{}/{schema}", self.database.host.trim(), self.database.port)
    }

    /// Whether `_APP_EDITION` is `cloud`.
    pub fn is_cloud(&self) -> bool {
        self.worker.edition.eq_ignore_ascii_case("cloud")
    }

    /// Platform database table namespace (`_APP_DATABASE_PLATFORM_NAMESPACE`, else `console15x` on
    /// Cloud and `_console` on self-hosted CE).
    pub fn platform_namespace(&self) -> String {
        if let Some(ns) =
            self.database.platform_namespace.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "0")
        {
            return ns.to_owned();
        }
        if self.is_cloud() { "console15x".to_owned() } else { "_console".to_owned() }
    }

    /// Database cache key namespace (`_APP_CACHE_NAMESPACE`, else `v2:` on Cloud to match
    /// `Appwrite\Cloud\Database\Factory`'s `$cache->withNamespace('v2:')`, and empty on CE).
    pub fn cache_namespace(&self) -> String {
        if let Some(ns) = self.redis.cache_namespace.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "0") {
            return ns.to_owned();
        }
        if self.is_cloud() { "v2:".to_owned() } else { String::new() }
    }

    /// Default SQL schema name (`_APP_DB_SCHEMA`, default `appwrite`).
    pub fn default_schema(&self) -> String {
        let s = self.database.schema.trim();
        if s.is_empty() { "appwrite".to_owned() } else { s.to_owned() }
    }

    /// Shared-table project pool names (`_APP_DATABASE_SHARED_TABLES`).
    pub fn shared_tables(&self) -> Vec<String> {
        self.database
            .shared_tables
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| if s.starts_with("database_") { s.to_owned() } else { format!("database_{s}") })
            .collect()
    }

    /// Shard migration map (`_APP_DATABASE_MIGRATION_MAPPING`).
    pub fn migration_mapping(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for pair in self.database.migration_mapping.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((from, to)) = pair.split_once('=') {
                let norm = |s: &str| {
                    let s = s.trim();
                    if s.starts_with("database_") { s.to_owned() } else { format!("database_{s}") }
                };
                if !from.trim().is_empty() && !to.trim().is_empty() {
                    map.insert(norm(from), norm(to));
                }
            }
        }
        map
    }

    /// Router host URL for capturing `rule_domain` (`_APP_WORKER_SCREENSHOTS_ROUTER` if non-empty,
    /// else `{http|https}://{rule_domain}`).
    #[cfg(test)]
    pub fn router_url(&self, rule_domain: &str) -> String {
        router_url(&self.screenshots.router, self.protocol(), rule_domain)
    }

    /// `Https::scheme()`: `https` only when `_APP_OPTIONS_FORCE_HTTPS` is `enabled`, else `http`.
    pub fn protocol(&self) -> &'static str {
        if self.screenshots.force_https == FORCE_HTTPS_ENABLED { SCHEME_HTTPS } else { SCHEME_HTTP }
    }
}

/// Computes the target URL to capture: `{router}/` when `_APP_WORKER_SCREENSHOTS_ROUTER` is set,
/// otherwise `{protocol}://{rule_domain}/`.
pub fn router_url(router_override: &str, protocol: &str, rule_domain: &str) -> String {
    let router = router_override.trim();
    if !router.is_empty() {
        return format!("{router}/");
    }
    format!("{protocol}://{rule_domain}/")
}

/// Normalizes PHP Redis DSNs (`redis-multiplexing://...` and PHP-only query params like
/// `readTimeout`, `connectTimeout`, `timeout`) into URLs accepted by the Rust `redis` crate.
pub fn normalize_redis_url(raw: &str) -> String {
    let stripped = if let Some(rest) = raw.strip_prefix("redis-multiplexing://") {
        format!("redis://{rest}")
    } else if let Some(rest) = raw.strip_prefix("rediss-multiplexing://") {
        format!("rediss://{rest}")
    } else {
        raw.to_owned()
    };

    let Some((base, query)) = stripped.split_once('?') else {
        return stripped;
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("").trim();
            !key.is_empty() && !matches!(key, "readTimeout" | "connectTimeout" | "timeout")
        })
        .collect();
    if kept.is_empty() { base.to_owned() } else { format!("{base}?{}", kept.join("&")) }
}

/// Extracts the database schema name from a SQL DSN path, falling back to `fallback`.
pub fn dsn_schema(dsn: &str, fallback: &str) -> String {
    if let Ok(parsed) = utopia_dsn::Dsn::parse(dsn) {
        let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
        if !path.is_empty() {
            return path;
        }
    }
    if fallback.is_empty() { "appwrite".to_owned() } else { fallback.to_owned() }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::*;

    #[test]
    fn resolves_named_nats_queue_and_queue_name_precedence() {
        let cfg = Config::load(&[&Environment::from_iter([
            ("_APP_QUEUE_NAME", "v1-screenshots"),
            ("_APP_CONNECTIONS_QUEUE_SCREENSHOTS", "queue-nats-t2"),
            ("_APP_CONNECTIONS_QUEUE", "queue=redis://queue-dragonfly:6379,queue-nats-t2=nats://nats:4222?replicas=3"),
        ])])
        .unwrap();
        assert_eq!(cfg.queue_name(), "v1-screenshots");
        assert_eq!(cfg.screenshots_queue_dsn(), "nats://nats:4222?replicas=3");

        let overridden = Config::load(&[&Environment::from_iter([
            ("_APP_QUEUE_NAME", "v1-screenshots"),
            ("_APP_SCREENSHOTS_QUEUE_NAME", "v1-screenshots-canary"),
        ])])
        .unwrap();
        assert_eq!(overridden.queue_name(), "v1-screenshots-canary");
    }

    #[test]
    fn normalizes_redis_multiplexing_and_strips_php_query_params() {
        assert_eq!(
            normalize_redis_url("redis-multiplexing://cache:6379/2?readTimeout=0.1&connectTimeout=0.5"),
            "redis://cache:6379/2"
        );
        assert_eq!(
            normalize_redis_url("redis://:secret@pubsub-dragonfly:6379?readTimeout=-1&protocol=resp3"),
            "redis://:secret@pubsub-dragonfly:6379?protocol=resp3"
        );
    }

    #[test]
    fn resolves_project_shards_shared_tables_and_router_url() {
        let cfg = Config::load(&[&Environment::from_iter([
            ("_APP_EDITION", "cloud"),
            (
                "_APP_CONNECTIONS_DB_PROJECT",
                "selfhosted_fra1_1=mysql://u:p@db1:3306/appwrite,selfhosted_fra1_2=mysql://u:p@db2:3306/appwrite",
            ),
            ("_APP_DATABASE_SHARED_TABLES", "database_selfhosted_fra1_2"),
            ("_APP_DATABASE_MIGRATION_MAPPING", "selfhosted_fra1_1=selfhosted_fra1_2"),
            ("_APP_OPTIONS_FORCE_HTTPS", "enabled"),
        ])])
        .unwrap();

        assert_eq!(cfg.platform_namespace(), "console15x");
        let shards = cfg.project_db_dsns();
        assert_eq!(shards.len(), 2);
        assert_eq!(shards[0].name, "database_selfhosted_fra1_1");
        assert_eq!(shards[1].name, "database_selfhosted_fra1_2");
        assert_eq!(cfg.shared_tables(), vec!["database_selfhosted_fra1_2"]);
        assert_eq!(
            cfg.migration_mapping().get("database_selfhosted_fra1_1").map(String::as_str),
            Some("database_selfhosted_fra1_2")
        );
        assert_eq!(cfg.router_url("abc.appwrite.network"), "https://abc.appwrite.network/");

        let routed = Config::load(&[&Environment::from_iter([
            ("_APP_WORKER_SCREENSHOTS_ROUTER", "http://traefik:80"),
            ("_APP_OPTIONS_FORCE_HTTPS", "enabled"),
        ])])
        .unwrap();
        assert_eq!(routed.router_url("abc.appwrite.network"), "http://traefik:80/");
    }

    #[test]
    fn protocol_is_https_only_when_force_https_is_enabled() {
        let protocol = |force_https: Option<&str>| {
            let pairs: Vec<_> = force_https.map(|value| ("_APP_OPTIONS_FORCE_HTTPS", value)).into_iter().collect();
            Config::load(&[&Environment::from_iter(pairs)]).unwrap().protocol()
        };
        assert_eq!(protocol(None), "http");
        assert_eq!(protocol(Some("")), "http");
        assert_eq!(protocol(Some("true")), "http");
        assert_eq!(protocol(Some("disabled")), "http");
        assert_eq!(protocol(Some("enabled")), "https");
    }

    #[test]
    fn signing_keys_picks_current_version() {
        let mut keys = SigningKeys { versions: HashMap::new(), current: "2".to_owned() };
        keys.versions.insert("1".to_owned(), "old-secret".to_owned());
        keys.versions.insert("2".to_owned(), "new-secret".to_owned());
        assert_eq!(keys.signing_key().unwrap(), "new-secret");
    }

    #[test]
    fn signing_key_is_required() {
        let keys = SigningKeys { versions: HashMap::new(), current: "1".to_owned() };
        assert_eq!(keys.signing_key().unwrap_err(), "_APP_SIGNING_KEY_V1 is not set. Set it to sign tokens.");
    }

    #[test]
    fn resolves_edition_cache_and_platform_namespaces() {
        let ce = Config::load(&[&Environment::from_iter([("_APP_EDITION", "community")])]).unwrap();
        assert_eq!(ce.platform_namespace(), "_console");
        assert_eq!(ce.cache_namespace(), "");

        let cloud = Config::load(&[&Environment::from_iter([("_APP_EDITION", "cloud")])]).unwrap();
        assert_eq!(cloud.platform_namespace(), "console15x");
        assert_eq!(cloud.cache_namespace(), "v2:");

        for unset in ["", "0"] {
            let cloud_unset = Config::load(&[&Environment::from_iter([
                ("_APP_EDITION", "cloud"),
                ("_APP_DATABASE_PLATFORM_NAMESPACE", unset),
                ("_APP_CACHE_NAMESPACE", unset),
            ])])
            .unwrap();
            assert_eq!(cloud_unset.platform_namespace(), "console15x");
            assert_eq!(cloud_unset.cache_namespace(), "v2:");
        }

        let overridden = Config::load(&[&Environment::from_iter([
            ("_APP_EDITION", "cloud"),
            ("_APP_DATABASE_PLATFORM_NAMESPACE", "_custom"),
            ("_APP_CACHE_NAMESPACE", "v3:"),
        ])])
        .unwrap();
        assert_eq!(overridden.platform_namespace(), "_custom");
        assert_eq!(overridden.cache_namespace(), "v3:");
    }

    #[test]
    fn resolves_mongodb_fallback_dsn() {
        let by_adapter = Config::load(&[&Environment::from_iter([
            ("_APP_DB_ADAPTER", "mongodb"),
            ("_APP_DB_HOST", "mongodb"),
            ("_APP_DB_PORT", "27017"),
            ("_APP_DB_USER", "user"),
            ("_APP_DB_PASS", "p@ss"),
            ("_APP_DB_SCHEMA", "appwrite"),
        ])])
        .unwrap();
        assert_eq!(by_adapter.platform_db_dsn(), "mongodb://user:p%40ss@mongodb:27017/appwrite");

        let by_host = Config::load(&[&Environment::from_iter([
            ("_APP_DB_HOST", "mongodb"),
            ("_APP_DB_PORT", "27017"),
            ("_APP_DB_SCHEMA", "appwrite"),
        ])])
        .unwrap();
        assert_eq!(by_host.platform_db_dsn(), "mongodb://mongodb:27017/appwrite");
    }
}
