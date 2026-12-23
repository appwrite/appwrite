//! Configuration for `task-schedule-functions`, read from the environment and an optional YAML file
//! named as the first positional argument.

use std::collections::HashMap;
use std::ffi::OsString;

use serde_json::{Map, Value};
use utopia_config::{Config as _, Environment, Errors, File, Secret, Yaml};
use utopia_validators::Range;

/// Default queue name (`Event::FUNCTIONS_QUEUE_NAME`).
pub const DEFAULT_QUEUE_NAME: &str = "v1-functions";
/// Default platform table namespace (`APP_NAMESPACE`).
pub const DEFAULT_PLATFORM_NAMESPACE: &str = "_console";
/// Connection name used when `_APP_CONNECTIONS_QUEUE_FUNCTIONS` is unset.
const DEFAULT_QUEUE_CONNECTION: &str = "queue";

/// Platform and project database settings.
#[derive(utopia_config::Config, Debug)]
pub struct DatabaseConfig {
    /// Platform console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, e.g. `console=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "database.console")]
    pub console: Option<Secret<String>>,
    /// Project database shard DSNs (`_APP_CONNECTIONS_DB_PROJECT` / `_APP_CONNECTIONS_DATABASE`).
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
    /// Platform table namespace (defaults to `_console`).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,
    /// Comma-separated pool names (`database_<name>`) that use shared tables (`_tenant`).
    #[key(env = "_APP_DATABASE_SHARED_TABLES", path = "database.shared_tables", default = "")]
    pub shared_tables: String,
    /// Comma-separated `from=to` database shard redirection pairs.
    #[key(env = "_APP_DATABASE_MIGRATION_MAPPING", path = "database.migration_mapping", default = "")]
    pub migration_mapping: String,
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

/// Platform metadata attached to `FunctionMessage.platform` (`app/config/platform.php`).
#[derive(utopia_config::Config, Debug)]
pub struct PlatformConfig {
    #[key(env = "_APP_DOMAIN", path = "platform.domain", default = "localhost")]
    pub domain: String,
    #[key(env = "_APP_CONSOLE_DOMAIN", path = "platform.console_domain")]
    pub console_domain: Option<String>,
    #[key(env = "_APP_CONSOLE_URL", path = "platform.console_url")]
    pub console_url: Option<String>,
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "platform.force_https")]
    pub force_https: Option<String>,
    #[key(env = "_APP_CONSOLE_SCHEMA", path = "platform.console_schema", default = "")]
    pub console_schema: String,
    #[key(env = "_APP_DOMAIN_SITES", path = "platform.sites_domain", default = "")]
    pub sites_domain: String,
    #[key(env = "_APP_DOMAIN_FUNCTIONS", path = "platform.functions_domain", default = "")]
    pub functions_domain: String,
}

/// Everything the task is configured with.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    /// Cron spread window in seconds (`_APP_FUNCTIONS_SCHEDULE_SPREAD`, default `0`).
    #[key(env = "_APP_FUNCTIONS_SCHEDULE_SPREAD", path = "task.spread")]
    pub spread: Option<String>,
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
    /// Per-queue connection name or DSN (`_APP_CONNECTIONS_QUEUE_FUNCTIONS`).
    #[key(env = "_APP_CONNECTIONS_QUEUE_FUNCTIONS", path = "queue.dsn")]
    pub queue: Option<Secret<String>>,
    /// Shared `name=dsn[,name=dsn]` queue connections (`_APP_CONNECTIONS_QUEUE`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "queue.connections")]
    pub queues: Option<Secret<String>>,
    /// Target queue name (`_APP_FUNCTIONS_QUEUE_NAME`, default `v1-functions`).
    #[key(env = "_APP_FUNCTIONS_QUEUE_NAME", path = "queue.name", default = "v1-functions")]
    pub queue_name: String,
    #[config]
    pub database: DatabaseConfig,
    #[config]
    pub redis: RedisConfig,
    #[config]
    pub platform: PlatformConfig,
    #[config]
    pub worker: appwrite_worker::Config,
}

/// Named project database shard DSN (`database_<name>` -> DSN).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedDsn {
    /// Pool name (`database_<name>`).
    pub name: String,
    /// Database DSN.
    pub dsn: String,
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

    /// Configured cron spread window in seconds (`_APP_FUNCTIONS_SCHEDULE_SPREAD`), matching
    /// `(int) System::getEnv('_APP_FUNCTIONS_SCHEDULE_SPREAD', '0')` clamped at 0.
    pub fn spread_window(&self) -> u64 {
        let raw = self.spread.as_deref().map(str::trim).unwrap_or("");
        if raw.is_empty() {
            return 0;
        }
        php_std::format::str_to_int(raw.as_bytes()).max(0) as u64
    }

    /// Region identifier, defaulting to `default` (matching `System::getEnv('_APP_REGION', 'default')`).
    pub fn region(&self) -> &str {
        self.worker.region.as_deref().filter(|value| !value.is_empty()).unwrap_or("default")
    }

    /// Target queue name, defaulting to `v1-functions`.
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

    /// Project database shard DSNs (`_APP_CONNECTIONS_DB_PROJECT` / `_APP_CONNECTIONS_DATABASE`),
    /// each keyed by its pool name (`database_<name>`). Falls back to console DB as `database_db_main`.
    pub fn project_db_dsns(&self) -> Vec<NamedDsn> {
        let mut out = Vec::new();
        if let Some(raw) = self.database.project.as_ref().map(|s| s.expose().trim()).filter(|s| !s.is_empty()) {
            for (idx, entry) in utopia_dsn::list::entries(raw).enumerate() {
                let (name, dsn) = utopia_dsn::list::split(entry);
                let name = name.map_or_else(|| format!("db_{idx}"), str::to_owned);
                let pool_name = if name.starts_with("database_") { name } else { format!("database_{name}") };
                out.push(NamedDsn { name: pool_name, dsn: dsn.to_owned() });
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

    /// Resolves the queue DSN for `v1-functions`:
    /// 1. If `_APP_CONNECTIONS_QUEUE_FUNCTIONS` is a DSN (`scheme://...`), use it directly.
    /// 2. If it is a connection name (e.g. `queue-nats-t2`), look it up in `_APP_CONNECTIONS_QUEUE`.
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

    /// Builds the `platform` payload matching `app/config/platform.php`.
    pub fn platform_payload(&self) -> Map<String, Value> {
        let api_hostname = if self.platform.domain.is_empty() { "localhost" } else { self.platform.domain.as_str() };
        let console_hostname =
            self.platform.console_domain.as_deref().filter(|v| !v.is_empty()).unwrap_or(api_hostname);
        let scheme = if self.platform.force_https.as_deref() == Some("disabled") { "http" } else { "https" };
        let default_console_url = format!("{scheme}://{console_hostname}");
        let console_url = self
            .platform
            .console_url
            .as_deref()
            .filter(|v| !v.is_empty())
            .unwrap_or(&default_console_url)
            .trim_end_matches('/')
            .to_owned();

        let mut hostnames: Vec<Value> = Vec::new();
        let mut push_unique = |candidate: &str| {
            if !candidate.is_empty() && !hostnames.iter().any(|v| v.as_str() == Some(candidate)) {
                hostnames.push(Value::String(candidate.to_owned()));
            }
        };
        push_unique(api_hostname);
        push_unique(self.platform.console_domain.as_deref().unwrap_or("localhost"));

        let schemas: Vec<Value> = self
            .platform
            .console_schema
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| Value::String(s.to_owned()))
            .collect();

        let sites_domain = self.platform.sites_domain.split(',').next().unwrap_or("").to_owned();
        let functions_domain = self.platform.functions_domain.split(',').next().unwrap_or("").to_owned();

        let mut map = Map::new();
        map.insert("apiHostname".into(), Value::String(api_hostname.to_owned()));
        map.insert("consoleHostname".into(), Value::String(console_hostname.to_owned()));
        map.insert("consoleUrl".into(), Value::String(console_url));
        map.insert("hostnames".into(), Value::Array(hostnames));
        map.insert("schemas".into(), Value::Array(schemas));
        map.insert("platformName".into(), Value::String("Appwrite".to_owned()));
        map.insert("logoUrl".into(), Value::String("https://cloud.appwrite.io/images/logos/appwrite-icon.png".into()));
        map.insert("accentColor".into(), Value::String("#fd366e".to_owned()));
        map.insert("footerImageUrl".into(), Value::String("https://appwrite.io/email/footer.png".to_owned()));
        map.insert("twitterUrl".into(), Value::String("https://twitter.com/appwrite".to_owned()));
        map.insert("discordUrl".into(), Value::String("https://appwrite.io/discord".to_owned()));
        map.insert("githubUrl".into(), Value::String("https://github.com/appwrite".to_owned()));
        map.insert("termsUrl".into(), Value::String("https://appwrite.io/terms".to_owned()));
        map.insert("privacyUrl".into(), Value::String("https://appwrite.io/privacy".to_owned()));
        map.insert("websiteUrl".into(), Value::String("https://appwrite.io".to_owned()));
        map.insert("emailSenderName".into(), Value::String("Appwrite".to_owned()));
        map.insert("sitesDomain".into(), Value::String(sites_domain));
        map.insert("functionsDomain".into(), Value::String(functions_domain));
        map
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

    use super::{Config, DEFAULT_PLATFORM_NAMESPACE, NamedDsn, parse_cli_args};

    fn from_env(pairs: &[(&str, &str)]) -> Config {
        Config::load(&[&Environment::from_iter(pairs.iter().copied())]).unwrap()
    }

    #[test]
    fn resolves_spread_window_matching_php_semantics() {
        assert_eq!(from_env(&[]).spread_window(), 0);
        assert_eq!(from_env(&[("_APP_FUNCTIONS_SCHEDULE_SPREAD", "")]).spread_window(), 0);
        assert_eq!(from_env(&[("_APP_FUNCTIONS_SCHEDULE_SPREAD", "-10")]).spread_window(), 0);
        assert_eq!(from_env(&[("_APP_FUNCTIONS_SCHEDULE_SPREAD", "60")]).spread_window(), 60);
        assert_eq!(from_env(&[("_APP_FUNCTIONS_SCHEDULE_SPREAD", "45s")]).spread_window(), 45);
    }

    #[test]
    fn resolves_lock_redis_with_timeouts_and_strips_php_query_params() {
        let cfg = from_env(&[("_APP_CONNECTIONS_LOCKS", "lock=redis://locks:6379?readTimeout=0.5&connectTimeout=0.5")]);
        let lock = cfg.lock_redis().unwrap();
        assert_eq!(lock.url, "redis://locks:6379");
        assert_eq!(lock.connect_timeout, Some(Duration::from_millis(500)));
        assert_eq!(lock.response_timeout, Some(Duration::from_millis(500)));

        let multi = from_env(&[("_APP_CONNECTIONS_LOCKS", "lock=redis://one:6379,backup=redis://two:6380")]);
        assert_eq!(multi.lock_redis().unwrap().url, "redis://two:6380");
    }

    #[test]
    fn resolves_queue_with_commas_in_query_params_and_project_shards() {
        let cfg = from_env(&[
            ("_APP_CONNECTIONS_QUEUE_FUNCTIONS", "queue-alt"),
            (
                "_APP_CONNECTIONS_QUEUE",
                "queue=nats://nats:4222?backoff=30,120,600,queue-alt=nats://nats:4222?tier=t2&backoff=5,10",
            ),
            ("_APP_CONNECTIONS_DB_CONSOLE", "console=mysql://u:p@db:3306/appwrite"),
            ("_APP_CONNECTIONS_DB_PROJECT", "db_a=mysql://u:p@h1:3306/appwrite,db_b=mysql://u:p@h2:3306/appwrite"),
            ("_APP_DATABASE_SHARED_TABLES", "db_a,database_db_b"),
            ("_APP_DATABASE_MIGRATION_MAPPING", "db_a=db_b"),
            ("_APP_DATABASE_PLATFORM_NAMESPACE", "custom_ns"),
        ]);
        assert_eq!(cfg.queue_dsn().unwrap(), "nats://nats:4222?tier=t2&backoff=5,10");
        assert_eq!(cfg.console_db_dsn(), "mysql://u:p@db:3306/appwrite");
        assert_eq!(cfg.platform_namespace_or(DEFAULT_PLATFORM_NAMESPACE), "custom_ns");
        assert_eq!(
            cfg.project_db_dsns(),
            vec![
                NamedDsn { name: "database_db_a".into(), dsn: "mysql://u:p@h1:3306/appwrite".into() },
                NamedDsn { name: "database_db_b".into(), dsn: "mysql://u:p@h2:3306/appwrite".into() },
            ]
        );
        assert_eq!(cfg.shared_tables(), vec!["database_db_a", "database_db_b"]);
        assert_eq!(cfg.migration_mapping().get("database_db_a").map(String::as_str), Some("database_db_b"));
    }

    #[test]
    fn builds_platform_payload_matching_php_config() {
        let cfg = from_env(&[
            ("_APP_DOMAIN", "fra.cloud.appwrite.io"),
            ("_APP_CONSOLE_DOMAIN", "cloud.appwrite.io"),
            ("_APP_OPTIONS_FORCE_HTTPS", "enabled"),
            ("_APP_DOMAIN_SITES", "appwrite.network,alt.network"),
            ("_APP_DOMAIN_FUNCTIONS", "appwrite.global,alt.global"),
            ("_APP_MIGRATION_HOST", "appwrite"),
        ]);
        let platform = cfg.platform_payload();
        assert_eq!(
            platform["hostnames"],
            serde_json::json!(["fra.cloud.appwrite.io", "cloud.appwrite.io"]),
            "the migration host is not a platform hostname"
        );
        assert_eq!(platform["apiHostname"], "fra.cloud.appwrite.io");
        assert_eq!(platform["consoleHostname"], "cloud.appwrite.io");
        assert_eq!(platform["consoleUrl"], "https://cloud.appwrite.io");
        assert_eq!(platform["sitesDomain"], "appwrite.network");
        assert_eq!(platform["functionsDomain"], "appwrite.global");
        assert_eq!(platform["platformName"], "Appwrite");

        // Unset _APP_OPTIONS_FORCE_HTTPS defaults to https (matching app/config/platform.php).
        assert_eq!(
            from_env(&[("_APP_DOMAIN", "example.test")]).platform_payload()["consoleUrl"],
            "https://example.test"
        );
        assert_eq!(
            from_env(&[("_APP_DOMAIN", "example.test"), ("_APP_OPTIONS_FORCE_HTTPS", "disabled")]).platform_payload()["consoleUrl"],
            "http://example.test"
        );

        // Named override against an unlabeled _APP_CONNECTIONS_QUEUE must fail rather than silently fallback.
        let missing = from_env(&[
            ("_APP_CONNECTIONS_QUEUE_FUNCTIONS", "queue-alt"),
            ("_APP_CONNECTIONS_QUEUE", "nats://nats:4222"),
        ]);
        assert!(missing.queue_dsn().is_err());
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
        assert_eq!(parse_cli_args([OsString::from("task-schedule-functions")]).unwrap(), None);
        assert_eq!(
            parse_cli_args([OsString::from("task-schedule-functions"), OsString::from("/etc/functions.yaml")]).unwrap(),
            Some(OsString::from("/etc/functions.yaml"))
        );
        assert!(parse_cli_args([OsString::from("task-schedule-functions"), OsString::from("--unknown")]).is_err());
    }
}
