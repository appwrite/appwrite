//! Configuration for `worker-webhooks`: reads the same environment variables as the PHP
//! `worker-webhooks` process (and an optional YAML file passed as `argv[1]`).

use std::collections::HashMap;

use utopia_client::{IpRange, PublicInternet};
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
    pub webhook: Webhook,
    /// Maximum concurrent webhook jobs (`_APP_WORKER_MAX_COROUTINES`).
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "worker.concurrency", Range::new(1, 512), default = 1)]
    pub concurrency: u64,
    /// Usage metrics toggle (`_APP_USAGE_STATS`, disabled when `"disabled"`).
    #[key(env = "_APP_USAGE_STATS", path = "usage.stats", default = "enabled")]
    pub usage_stats: String,
    /// Shared worker telemetry, spans, and error reporting settings.
    #[config]
    pub worker: appwrite_worker::Config,
}

/// Queue names and broker DSNs.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_WEBHOOK_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-webhooks")]
    pub name: String,
    #[key(
        env = "_APP_NOTIFICATIONS_QUEUE_NAME",
        path = "queue.notifications",
        Text::new(256),
        default = "v1-notifications"
    )]
    pub notifications_name: String,
    #[key(env = "_APP_STATS_USAGE_QUEUE_NAME", path = "queue.stats_usage", Text::new(256), default = "v1-stats-usage")]
    pub usage_name: String,
    #[key(env = "_APP_CONNECTIONS_QUEUE_WEBHOOKS", path = "queue.dsn")]
    pub webhooks_dsn: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE_NOTIFICATIONS", path = "queue.notifications_dsn")]
    pub notifications_dsn: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE_STATS_USAGE", path = "queue.stats_usage_dsn")]
    pub usage_dsn: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    pub fallback: Option<Secret<String>>,
}

/// Platform (console) database settings.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// Named or direct console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, e.g. `console=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "database.console_dsn")]
    pub console_dsn: Option<Secret<String>>,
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

/// Redis settings for cache and fallback queue.
#[derive(utopia_config::Config, Debug)]
pub struct Redis {
    #[key(env = "_APP_CONNECTIONS_CACHE", path = "cache.dsn")]
    pub cache_dsn: Option<Secret<String>>,
    #[key(env = "_APP_CACHE_NAMESPACE", path = "cache.namespace", default = "")]
    pub cache_namespace: String,
    /// The shared cache's writer (`utopia_cache::AnyCodec::named`): igbinary when empty.
    #[key(env = "_APP_CACHE_CODEC", path = "cache.codec", default = "")]
    pub cache_codec: String,
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", default = "redis")]
    pub host: String,
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Range::new(1, 65535), default = 6379)]
    pub port: u64,
    #[key(env = "_APP_REDIS_USER", path = "redis.user", default = "")]
    pub user: String,
    #[key(env = "_APP_REDIS_PASS", default = "")]
    pub pass: Secret<String>,
}

/// Webhook delivery, SSRF policy, and failure alert settings.
#[derive(utopia_config::Config, Debug)]
pub struct Webhook {
    #[key(
        env = "_APP_WEBHOOK_MAX_FAILED_ATTEMPTS",
        path = "webhook.max_failed_attempts",
        Range::new(1, 10000),
        default = 10
    )]
    pub max_failed_attempts: i64,
    #[key(env = "_APP_ALLOWED_INTERNAL_ADDRESSES", path = "webhook.allowed_internal_addresses", default = "")]
    pub allowed_internal_addresses: String,
    #[key(env = "_APP_EMAIL_SECURITY", path = "webhook.email_security")]
    pub email_security: Option<String>,
    #[key(env = "_APP_SYSTEM_SECURITY_EMAIL_ADDRESS", path = "webhook.system_email_security", default = "")]
    pub system_email_security: String,
    #[key(env = "_APP_CONSOLE_URL", path = "platform.console_url")]
    pub console_url: Option<String>,
    #[key(env = "_APP_CONSOLE_DOMAIN", path = "platform.console_domain")]
    pub console_domain: Option<String>,
    #[key(env = "_APP_DOMAIN", path = "platform.domain", default = "localhost")]
    pub domain: String,
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "platform.force_https", default = "disabled")]
    pub force_https: String,
    /// Optional override for `bodyTemplate` passed to `worker-notifications`.
    #[key(env = "_APP_WEBHOOK_EMAIL_BASE_TEMPLATE", path = "webhook.email_base_template")]
    pub email_base_template: Option<String>,
}

impl Config {
    /// Resolves a queue DSN (`_APP_CONNECTIONS_QUEUE_<NAME>` → `_APP_CONNECTIONS_QUEUE` → Redis fallback).
    pub fn resolve_queue_dsn(&self, override_dsn: Option<&Secret<String>>) -> String {
        let own = override_dsn.map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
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

    /// Platform database table namespace (`_APP_DATABASE_PLATFORM_NAMESPACE`, else `console15x` on
    /// Cloud and `_console` on self-hosted CE).
    pub fn platform_namespace(&self) -> String {
        if let Some(ns) = self.database.platform_namespace.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return ns.to_owned();
        }
        if self.worker.edition.eq_ignore_ascii_case("cloud") { "console15x".to_owned() } else { "_console".to_owned() }
    }

    /// Database schema name for Utopia cache keys (`APP_DATABASE`, default `appwrite`).
    pub fn platform_schema(&self) -> String {
        let dsn = self.platform_db_dsn();
        if let Ok(parsed) = utopia_dsn::Dsn::parse(&dsn) {
            let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
            if !path.is_empty() {
                return path;
            }
        }
        let s = self.database.schema.trim();
        if s.is_empty() { "appwrite".to_owned() } else { s.to_owned() }
    }

    /// Security abuse contact email included in `User-Agent`.
    pub fn security_email(&self) -> &str {
        self.webhook
            .email_security
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(self.webhook.system_email_security.as_str())
    }

    /// `Appwrite-Server v{version}. Please report abuse at {email}`.
    pub fn user_agent(&self) -> String {
        format!("Appwrite-Server v{}. Please report abuse at {}", self.worker.version, self.security_email())
    }

    /// `platform['consoleUrl']`, matching `app/config/platform.php`.
    pub fn console_url(&self) -> String {
        if let Some(url) = self.webhook.console_url.as_deref().filter(|s| !s.is_empty()) {
            return url.trim_end_matches('/').to_owned();
        }
        let host =
            self.webhook.console_domain.as_deref().filter(|s| !s.is_empty()).unwrap_or(self.webhook.domain.as_str());
        format!("{}://{host}", self.protocol()).trim_end_matches('/').to_owned()
    }

    /// `Https::scheme()`: `https` only when `_APP_OPTIONS_FORCE_HTTPS` is `enabled`, else `http`.
    pub fn protocol(&self) -> &'static str {
        if self.webhook.force_https == FORCE_HTTPS_ENABLED { SCHEME_HTTPS } else { SCHEME_HTTP }
    }

    /// Path to `email-base-styled.tpl` inside the `worker-notifications` PHP container.
    pub fn email_base_template(&self) -> String {
        if let Some(path) = self.webhook.email_base_template.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return path.to_owned();
        }
        if self.worker.edition.eq_ignore_ascii_case("cloud") {
            "/usr/src/code/vendor/appwrite/server-ce/app/config/locale/templates/email-base-styled.tpl".to_owned()
        } else {
            "/usr/src/code/app/config/locale/templates/email-base-styled.tpl".to_owned()
        }
    }

    /// Whether usage stats publishing is enabled (`_APP_USAGE_STATS != "disabled"`).
    pub fn usage_stats_enabled(&self) -> bool {
        self.usage_stats != "disabled"
    }

    /// SSRF destination policy built from `_APP_ALLOWED_INTERNAL_ADDRESSES`.
    pub fn destinations(&self) -> Result<PublicInternet, String> {
        let mut ranges = Vec::new();
        for raw in self.webhook.allowed_internal_addresses.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let range = IpRange::parse(raw)
                .map_err(|e| format!("invalid _APP_ALLOWED_INTERNAL_ADDRESSES entry '{raw}': {e}"))?;
            ranges.push(range);
        }
        Ok(PublicInternet::with_allowed(ranges))
    }
}

/// Versioned `_APP_OPENSSL_KEY_V*` keyring used to decrypt `webhooks.httpPass`.
#[derive(Debug, Clone, Default)]
pub struct OpenSslKeys {
    pub keys: HashMap<String, String>,
}

impl OpenSslKeys {
    /// Reads all `_APP_OPENSSL_KEY_V<n>` environment variables.
    pub fn from_env() -> Self {
        let mut keys = HashMap::new();
        for (name, value) in std::env::vars() {
            if let Some(version) = name.strip_prefix("_APP_OPENSSL_KEY_V")
                && !version.is_empty()
                && !value.is_empty()
            {
                keys.insert(version.to_owned(), value);
            }
        }
        Self { keys }
    }

    pub fn get(&self, version: &str) -> Option<&str> {
        self.keys.get(version).map(String::as_str)
    }
}

/// Normalizes Appwrite's `redis-multiplexing://` / `rediss-multiplexing://` schemes and strips
/// PHP-only query parameters (`readTimeout`, `connectTimeout`, etc.) that `redis-rs` rejects.
fn normalize_redis_url(raw: &str) -> String {
    let normalized = if let Some(rest) = raw.strip_prefix("redis-multiplexing://") {
        format!("redis://{rest}")
    } else if let Some(rest) = raw.strip_prefix("rediss-multiplexing://") {
        format!("rediss://{rest}")
    } else {
        raw.to_owned()
    };
    let Ok(dsn) = utopia_dsn::Dsn::parse(&normalized) else {
        return normalized;
    };
    let scheme = match dsn.scheme() {
        "rediss" | "tls" => "rediss",
        _ => "redis",
    };
    let encode = |b: &[u8]| php_std::encoding::rawurlencode(b);
    let auth = match (dsn.user(), dsn.password()) {
        (None, None) => String::new(),
        (None, Some(pass)) => format!(":{}@", encode(pass)),
        (Some(user), None) => format!("{}@", encode(user)),
        (Some(user), Some(pass)) => format!("{}:{}@", encode(user), encode(pass)),
    };
    let port = dsn.port().unwrap_or(6379);
    let path = String::from_utf8_lossy(dsn.path());
    let path = path.trim_start_matches('/');
    if path.is_empty() {
        format!("{scheme}://{auth}{}:{port}", dsn.host())
    } else {
        format!("{scheme}://{auth}{}:{port}/{path}", dsn.host())
    }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::Config;

    #[test]
    fn console_url_is_https_only_when_force_https_is_enabled() {
        let console_url = |force_https: Option<&str>| {
            let mut pairs = vec![("_APP_DOMAIN", "example.test")];
            pairs.extend(force_https.map(|value| ("_APP_OPTIONS_FORCE_HTTPS", value)));
            Config::load(&[&Environment::from_iter(pairs)]).unwrap().console_url()
        };
        assert_eq!(console_url(None), "http://example.test");
        assert_eq!(console_url(Some("")), "http://example.test");
        assert_eq!(console_url(Some("true")), "http://example.test");
        assert_eq!(console_url(Some("disabled")), "http://example.test");
        assert_eq!(console_url(Some("enabled")), "https://example.test");
    }

    #[test]
    fn resolves_cloud_and_ce_defaults() {
        let cloud = Config::load(&[&Environment::from_iter([
            ("_APP_EDITION", "cloud"),
            ("_APP_VERSION", "1.53.292"),
            ("_APP_EMAIL_SECURITY", "security@appwrite.io"),
            ("_APP_CONSOLE_URL", "https://cloud.appwrite.io/console/"),
            ("_APP_CONNECTIONS_QUEUE", "queue=nats://nats.cloud:4222,usage=nats://nats.cloud:4222?tier=t3"),
            ("_APP_CONNECTIONS_QUEUE_WEBHOOKS", "nats://nats.cloud:4222?tier=t2"),
            ("_APP_CONNECTIONS_QUEUE_STATS_USAGE", "usage"),
            ("_APP_CONNECTIONS_DB_CONSOLE", "console=mysql://u:p@db.internal:3306/appwrite"),
            (
                "_APP_CONNECTIONS_CACHE",
                "cache=redis-multiplexing://:secret@cache:6379/2?readTimeout=3&connectTimeout=5",
            ),
            ("_APP_ALLOWED_INTERNAL_ADDRESSES", "127.0.0.1/32, 10.0.0.0/8"),
        ])])
        .unwrap();

        assert_eq!(cloud.platform_namespace(), "console15x");
        assert_eq!(cloud.platform_schema(), "appwrite");
        assert_eq!(cloud.queue.usage_name, "v1-stats-usage");
        assert!(cloud.usage_stats_enabled());
        assert_eq!(cloud.resolve_queue_dsn(cloud.queue.webhooks_dsn.as_ref()), "nats://nats.cloud:4222?tier=t2");
        assert_eq!(cloud.resolve_queue_dsn(cloud.queue.usage_dsn.as_ref()), "nats://nats.cloud:4222?tier=t3");
        assert_eq!(cloud.resolve_queue_dsn(cloud.queue.notifications_dsn.as_ref()), "nats://nats.cloud:4222");
        assert_eq!(cloud.cache_dsn().as_deref(), Some("redis://:secret@cache:6379/2"));
        assert_eq!(cloud.console_url(), "https://cloud.appwrite.io/console");
        assert_eq!(cloud.user_agent(), "Appwrite-Server v1.53.292. Please report abuse at security@appwrite.io");
        assert_eq!(
            cloud.email_base_template(),
            "/usr/src/code/vendor/appwrite/server-ce/app/config/locale/templates/email-base-styled.tpl"
        );
        let dest = cloud.destinations().unwrap();
        use utopia_client::Destinations as _;
        assert!(dest.allows("127.0.0.1".parse().unwrap()));
        assert!(dest.allows("10.1.2.3".parse().unwrap()));
        assert!(!dest.allows("192.168.1.1".parse().unwrap()));

        let ce = Config::load(&[&Environment::from_iter([
            ("_APP_DB_HOST", "postgresql"),
            ("_APP_DB_USER", "user"),
            ("_APP_DB_PASS", "p@ss"),
            ("_APP_DOMAIN", "example.test"),
            ("_APP_OPTIONS_FORCE_HTTPS", "enabled"),
            ("_APP_USAGE_STATS", "disabled"),
        ])])
        .unwrap();
        assert_eq!(ce.platform_namespace(), "_console");
        assert_eq!(ce.platform_db_dsn(), "postgresql://user:p%40ss@postgresql:5432/appwrite");
        assert_eq!(ce.console_url(), "https://example.test");
        assert_eq!(ce.email_base_template(), "/usr/src/code/app/config/locale/templates/email-base-styled.tpl");
        assert!(!ce.usage_stats_enabled());

        let mongo = Config::load(&[&Environment::from_iter([
            ("_APP_DB_ADAPTER", "mongodb"),
            ("_APP_DB_HOST", "mongodb"),
            ("_APP_DB_PORT", "27017"),
            ("_APP_DB_USER", "user"),
            ("_APP_DB_PASS", "p@ss"),
            ("_APP_DB_SCHEMA", "appwrite"),
        ])])
        .unwrap();
        assert_eq!(mongo.platform_db_dsn(), "mongodb://user:p%40ss@mongodb:27017/appwrite");
        assert_eq!(mongo.platform_schema(), "appwrite");
    }
}
