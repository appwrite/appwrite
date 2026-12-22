//! Configuration for `task-schedule-alerts`, read from the environment and an optional YAML file
//! named as the first positional argument.

use std::ffi::OsString;

use utopia_config::{Config as _, Environment, Errors, File, Secret, Yaml};
use utopia_validators::Range;

/// Default queue name (`Event::ALERTS_QUEUE_NAME`).
pub const DEFAULT_QUEUE_NAME: &str = "v1-alerts";
/// Default platform table namespace (`APP_NAMESPACE`).
pub const DEFAULT_PLATFORM_NAMESPACE: &str = "_console";
/// Default monitor evaluation interval in seconds (`ScheduleAlerts::interval()`).
pub const DEFAULT_INTERVAL_SECONDS: u64 = 60;
/// Connection name used when `_APP_CONNECTIONS_QUEUE_ALERTS` is unset.
const DEFAULT_QUEUE_CONNECTION: &str = "queue";

/// Platform database settings (`_APP_CONNECTIONS_DB_CONSOLE` or `_APP_DB_*`).
#[derive(utopia_config::Config, Debug)]
pub struct DatabaseConfig {
    /// Platform console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, e.g. `console=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "database.console")]
    pub console: Option<Secret<String>>,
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
    /// Platform table namespace (defaults to `_console`).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,
}

/// Redis fallback settings when `_APP_CONNECTIONS_LOCKS` or `_APP_CONNECTIONS_QUEUE*` are unset.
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
}

/// Everything the task is configured with.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    /// Default monitor evaluation interval in seconds (`_APP_ALERTS_INTERVAL`, default 60, min 1).
    #[key(env = "_APP_ALERTS_INTERVAL", path = "task.interval")]
    pub interval: Option<String>,
    /// Lock Redis DSN (`_APP_CONNECTIONS_LOCKS`, e.g. `lock=redis://locks:6379?readTimeout=0.5&connectTimeout=0.5`).
    #[key(env = "_APP_CONNECTIONS_LOCKS", path = "locks.dsn")]
    pub locks: Option<Secret<String>>,
    /// Database cache DSN (`_APP_CONNECTIONS_CACHE`, e.g. `cache=redis-multiplexing://cache:6379?readTimeout=0.1&connectTimeout=0.5`).
    #[key(env = "_APP_CONNECTIONS_CACHE", path = "cache.dsn")]
    pub cache: Option<Secret<String>>,
    /// Shared cache serialization codec (`_APP_CACHE_CODEC`, default `igbinary`).
    #[key(env = "_APP_CACHE_CODEC", path = "cache.codec", default = "")]
    pub cache_codec: String,
    /// Shared cache key prefix (`_APP_CACHE_NAMESPACE`, default `""`).
    #[key(env = "_APP_CACHE_NAMESPACE", path = "cache.namespace", default = "")]
    pub cache_namespace: String,
    /// Per-queue connection name or DSN (`_APP_CONNECTIONS_QUEUE_ALERTS`).
    #[key(env = "_APP_CONNECTIONS_QUEUE_ALERTS", path = "queue.dsn")]
    pub queue: Option<Secret<String>>,
    /// Shared `name=dsn[,name=dsn]` queue connections (`_APP_CONNECTIONS_QUEUE`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "queue.connections")]
    pub queues: Option<Secret<String>>,
    /// Target queue name (`_APP_ALERTS_QUEUE_NAME`, default `v1-alerts`).
    #[key(env = "_APP_ALERTS_QUEUE_NAME", path = "queue.name", default = "v1-alerts")]
    pub queue_name: String,
    #[config]
    pub database: DatabaseConfig,
    #[config]
    pub redis: RedisConfig,
    #[config]
    pub worker: appwrite_worker::Config,
}

impl Config {
    /// Loads configuration from an optional positional YAML file plus environment overrides.
    pub fn load_from_args(args: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let config_path = parse_cli_args(args)?;
        let environment = Environment::new();
        let config = match config_path {
            Some(path) => Self::load(&[&File::new(path, Yaml), &environment]),
            None => Self::load(&[&environment]),
        }
        .map_err(|errors: Errors| errors.to_string())?;

        let _ = config.queue_dsn()?;
        let _ = config.lock_redis()?;
        let _ = config.cache_codec()?;

        Ok(config)
    }

    /// Default monitor evaluation interval in seconds, matching
    /// `max(1, (int) (System::getEnv('_APP_ALERTS_INTERVAL', '') ?: 60))`.
    pub fn interval(&self) -> u64 {
        let raw = self.interval.as_deref().map(str::trim).unwrap_or("");
        if raw.is_empty() || raw == "0" {
            return DEFAULT_INTERVAL_SECONDS;
        }
        php_std::format::str_to_int(raw.as_bytes()).max(1) as u64
    }

    /// Region identifier, defaulting to `default` (matching `System::getEnv('_APP_REGION', 'default')`).
    pub fn region(&self) -> &str {
        self.worker.region.as_deref().filter(|value| !value.is_empty()).unwrap_or("default")
    }

    /// Target queue name, defaulting to `v1-alerts`.
    pub fn queue_name(&self) -> &str {
        let trimmed = self.queue_name.trim();
        if trimmed.is_empty() { DEFAULT_QUEUE_NAME } else { trimmed }
    }

    /// Platform database table namespace (`_APP_DATABASE_PLATFORM_NAMESPACE`, falling back to `default`).
    pub fn platform_namespace_or(&self, default: &str) -> String {
        self.database
            .platform_namespace
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(default)
            .to_owned()
    }

    /// Platform console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, falling back to `_APP_DB_*`).
    ///
    /// Matches Appwrite's `multiple: false` pool registration: the last non-empty entry wins.
    pub fn console_db_dsn(&self) -> String {
        if let Some(raw) = self.database.console.as_ref().map(|v| v.expose().trim()).filter(|v| !v.is_empty())
            && let Some(dsn) = utopia_dsn::list::last(raw)
        {
            return dsn.to_owned();
        }
        let adapter = self.database.adapter.trim();
        let auth = format_userinfo(&self.database.user, self.database.pass.expose());
        format!("{adapter}://{auth}{}:{}/{}", self.database.host, self.database.port, self.database.schema)
    }

    /// Resolves the Redis claim-store settings from `_APP_CONNECTIONS_LOCKS` (falling back to `_APP_REDIS_*`).
    ///
    /// Matches Appwrite's `multiple: false` lock pool registration: the last non-empty entry wins.
    pub fn lock_redis(&self) -> Result<utopia_schedule::RedisConfig, String> {
        let raw = self
            .locks
            .as_ref()
            .map(|value| value.expose().trim())
            .filter(|value| !value.is_empty())
            .and_then(utopia_dsn::list::last)
            .map(str::to_owned)
            .unwrap_or_else(|| self.fallback_redis_dsn());

        utopia_schedule::RedisConfig::parse(&raw).map_err(|err| err.to_string())
    }

    /// Database cache DSN from `_APP_CONNECTIONS_CACHE` (`None` when unset or empty).
    pub fn cache_dsn(&self) -> Option<String> {
        let raw = self.cache.as_ref().map(|value| value.expose().trim()).filter(|value| !value.is_empty())?;
        let dsn = utopia_dsn::list::named(raw, "cache");
        (!dsn.is_empty()).then(|| dsn.to_owned())
    }

    /// Cache writer codec from `_APP_CACHE_CODEC` (defaults to `igbinary`).
    pub fn cache_codec(&self) -> Result<utopia_cache::AnyCodec, String> {
        utopia_cache::AnyCodec::named(&self.cache_codec)
    }

    /// Optional cache key namespace from `_APP_CACHE_NAMESPACE`.
    pub fn cache_namespace(&self) -> &str {
        self.cache_namespace.trim()
    }

    /// Resolves the queue DSN for `v1-alerts`:
    /// 1. If `_APP_CONNECTIONS_QUEUE_ALERTS` is a DSN (`scheme://...`), use it directly.
    /// 2. If it is a connection name (e.g. `queue-t2`), look it up in `_APP_CONNECTIONS_QUEUE`.
    /// 3. If unset/empty and `_APP_CONNECTIONS_QUEUE` is set, look up `queue` in it.
    /// 4. Otherwise fall back to Redis (`_APP_REDIS_*`).
    pub fn queue_dsn(&self) -> Result<String, String> {
        let override_raw = self.queue.as_ref().map(|value| value.expose().trim()).unwrap_or("");
        if override_raw.contains("://") {
            let dsn = utopia_dsn::list::named(override_raw, DEFAULT_QUEUE_CONNECTION);
            return Ok(if dsn.is_empty() { override_raw } else { dsn }.to_owned());
        }

        let shared_raw = self.queues.as_ref().map(|value| value.expose().trim()).unwrap_or("");
        if override_raw.is_empty() && shared_raw.is_empty() {
            return Ok(self.fallback_redis_dsn());
        }

        let target_name = if override_raw.is_empty() { DEFAULT_QUEUE_CONNECTION } else { override_raw };
        if shared_raw.is_empty() {
            return Err(format!(
                "queue connection '{target_name}' requested, but _APP_CONNECTIONS_QUEUE is unset or empty"
            ));
        }

        if let Some(dsn) = utopia_dsn::list::find(shared_raw, target_name) {
            return Ok(dsn.to_owned());
        }

        if override_raw.is_empty() && shared_raw.contains("://") {
            let mut items = utopia_dsn::list::entries(shared_raw);
            if let (Some(single), None) = (items.next(), items.next())
                && utopia_dsn::list::split(single).0.is_none()
            {
                return Ok(single.to_owned());
            }
        }

        Err(format!("queue connection '{target_name}' not found in _APP_CONNECTIONS_QUEUE"))
    }

    fn fallback_redis_dsn(&self) -> String {
        let auth = format_userinfo(&self.redis.user, self.redis.pass.expose());
        format!("redis://{auth}{}:{}", self.redis.host, self.redis.port)
    }
}

fn format_userinfo(user: &str, pass: &str) -> String {
    let encode = |value: &str| php_std::encoding::rawurlencode(value.as_bytes());
    match (user, pass) {
        ("", "") => String::new(),
        ("", pass) => format!(":{}@", encode(pass)),
        (user, "") => format!("{}@", encode(user)),
        (user, pass) => format!("{}:{}@", encode(user), encode(pass)),
    }
}

fn parse_cli_args(args: impl IntoIterator<Item = OsString>) -> Result<Option<OsString>, String> {
    let mut config_path = None;
    for arg in args.into_iter().skip(1) {
        let text = arg.to_string_lossy();
        if text.starts_with('-') {
            return Err(format!("unknown argument: {text}"));
        }
        if config_path.is_none() {
            config_path = Some(arg);
        } else {
            return Err(format!("unexpected positional argument: {text}"));
        }
    }
    Ok(config_path)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::time::Duration;

    use utopia_config::{Config as _, Environment};

    use super::{Config, DEFAULT_PLATFORM_NAMESPACE, parse_cli_args};

    fn from_env(pairs: &[(&str, &str)]) -> Config {
        Config::load(&[&Environment::from_iter(pairs.iter().copied())]).unwrap()
    }

    #[test]
    fn resolves_interval_matching_php_semantics() {
        assert_eq!(from_env(&[]).interval(), 60);
        assert_eq!(from_env(&[("_APP_ALERTS_INTERVAL", "")]).interval(), 60);
        assert_eq!(from_env(&[("_APP_ALERTS_INTERVAL", "0")]).interval(), 60);
        assert_eq!(from_env(&[("_APP_ALERTS_INTERVAL", "-5")]).interval(), 1);
        assert_eq!(from_env(&[("_APP_ALERTS_INTERVAL", "15")]).interval(), 15);
    }

    #[test]
    fn resolves_lock_redis_with_timeouts_and_strips_php_query_params() {
        let cfg = from_env(&[("_APP_CONNECTIONS_LOCKS", "lock=redis://locks:6379?readTimeout=0.5&connectTimeout=0.5")]);
        let lock = cfg.lock_redis().unwrap();
        assert_eq!(lock.url, "redis://locks:6379");
        assert_eq!(lock.connect_timeout, Some(Duration::from_millis(500)));
        assert_eq!(lock.response_timeout, Some(Duration::from_millis(500)));

        let fallback =
            from_env(&[("_APP_REDIS_HOST", "redis-ce"), ("_APP_REDIS_PORT", "6380"), ("_APP_REDIS_PASS", "p@ss")]);
        let lock = fallback.lock_redis().unwrap();
        assert_eq!(lock.url, "redis://:p%40ss@redis-ce:6380");
        assert_eq!(lock.connect_timeout, None);
        assert_eq!(lock.response_timeout, None);

        // Multi-entry lists pick the last non-empty entry, matching PHP's single-slot lock pool.
        let multi = from_env(&[("_APP_CONNECTIONS_LOCKS", "lock=redis://one:6379,backup=redis://two:6380, ")]);
        assert_eq!(multi.lock_redis().unwrap().url, "redis://two:6380");
    }

    #[test]
    fn resolves_queue_and_console_dsn() {
        let cfg = from_env(&[
            ("_APP_CONNECTIONS_QUEUE_ALERTS", "queue-alt"),
            ("_APP_CONNECTIONS_QUEUE", "queue=redis://q:6379,queue-alt=nats://nats:4222?replicas=3"),
            ("_APP_CONNECTIONS_DB_CONSOLE", "console=mysql://u:p@old:3306/appwrite,other=mysql://u:p@db:3306/appwrite"),
            ("_APP_DATABASE_PLATFORM_NAMESPACE", "custom_ns"),
        ]);
        assert_eq!(cfg.queue_dsn().unwrap(), "nats://nats:4222?replicas=3");
        assert_eq!(cfg.console_db_dsn(), "mysql://u:p@db:3306/appwrite");
        assert_eq!(cfg.platform_namespace_or(DEFAULT_PLATFORM_NAMESPACE), "custom_ns");
    }

    #[test]
    fn resolves_cache_dsn_codec_and_namespace() {
        assert_eq!(from_env(&[]).cache_dsn(), None);
        assert_eq!(from_env(&[]).cache_codec().unwrap(), utopia_cache::AnyCodec::Igbinary);
        assert_eq!(from_env(&[]).cache_namespace(), "");

        let cfg = from_env(&[
            (
                "_APP_CONNECTIONS_CACHE",
                "other=redis://a:6379,cache=redis-multiplexing://cache:6379?readTimeout=0.1&connectTimeout=0.5",
            ),
            ("_APP_CACHE_CODEC", "msgpack"),
            ("_APP_CACHE_NAMESPACE", " v2: "),
        ]);
        assert_eq!(
            cfg.cache_dsn().as_deref(),
            Some("redis-multiplexing://cache:6379?readTimeout=0.1&connectTimeout=0.5")
        );
        assert_eq!(cfg.cache_codec().unwrap(), utopia_cache::AnyCodec::MessagePack);
        assert_eq!(cfg.cache_namespace(), "v2:");
        assert!(from_env(&[("_APP_CACHE_CODEC", "bogus")]).cache_codec().is_err());
    }

    #[test]
    fn parses_optional_yaml_path_and_rejects_unknown_flags() {
        assert_eq!(parse_cli_args([OsString::from("task-schedule-alerts")]).unwrap(), None);
        assert_eq!(
            parse_cli_args([OsString::from("task-schedule-alerts"), OsString::from("/etc/alerts.yaml")]).unwrap(),
            Some(OsString::from("/etc/alerts.yaml"))
        );
        assert!(parse_cli_args([OsString::from("task-schedule-alerts"), OsString::from("--unknown")]).is_err());
    }
}
