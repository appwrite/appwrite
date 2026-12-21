//! Configuration for `task-schedule-executions`, read from the environment and an optional YAML
//! file named as the first positional argument.

use std::collections::HashMap;
use std::ffi::OsString;
use std::time::Duration;

use serde_json::{Map, Value};
use utopia_config::{Config as _, Environment, Errors, File, Secret, Yaml};
use utopia_dsn::Dsn;
use utopia_validators::Range;

/// Default queue name (`Event::FUNCTIONS_QUEUE_NAME`).
pub const DEFAULT_QUEUE_NAME: &str = "v1-functions";
/// Default platform table namespace (`APP_NAMESPACE`).
pub const DEFAULT_PLATFORM_NAMESPACE: &str = "_console";
/// Connection name used when `_APP_CONNECTIONS_QUEUE_FUNCTIONS` is unset.
const DEFAULT_QUEUE_CONNECTION: &str = "queue";

/// Platform database settings.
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
    #[key(env = "_APP_MIGRATION_HOST", path = "platform.migration_host")]
    pub migration_host: Option<String>,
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
    /// Lock Redis DSN (`_APP_CONNECTIONS_LOCKS`, e.g. `lock=redis://locks:6379?readTimeout=0.5&connectTimeout=0.5`).
    #[key(env = "_APP_CONNECTIONS_LOCKS", path = "locks.dsn")]
    pub locks: Option<Secret<String>>,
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

/// Parsed Redis connection settings for the scheduler leadership claim store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockRedisConfig {
    /// Clean `redis://` URL without PHP-specific query parameters.
    pub url: String,
    /// Optional TCP connect timeout parsed from `connectTimeout` (seconds).
    pub connect_timeout: Option<Duration>,
    /// Optional command response timeout parsed from `readTimeout` (seconds).
    pub response_timeout: Option<Duration>,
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

        Ok(config)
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
            && let Some(dsn) = extract_last_dsn(raw)
        {
            return dsn;
        }
        let adapter = self.database.adapter.trim();
        let auth = format_userinfo(&self.database.user, self.database.pass.expose());
        format!("{adapter}://{auth}{}:{}/{}", self.database.host, self.database.port, self.database.schema)
    }

    /// Resolves the Redis claim-store settings from `_APP_CONNECTIONS_LOCKS` (falling back to `_APP_REDIS_*`).
    ///
    /// Matches Appwrite's `multiple: false` lock pool registration: the last non-empty entry wins.
    pub fn lock_redis(&self) -> Result<LockRedisConfig, String> {
        let raw = self
            .locks
            .as_ref()
            .map(|value| value.expose().trim())
            .filter(|value| !value.is_empty())
            .and_then(extract_last_dsn)
            .unwrap_or_else(|| self.fallback_redis_dsn());

        parse_lock_redis_dsn(&raw)
    }

    /// Resolves the queue DSN for `v1-functions`:
    /// 1. If `_APP_CONNECTIONS_QUEUE_FUNCTIONS` is a DSN (`scheme://...`), use it directly.
    /// 2. If it is a connection name (e.g. `queue-nats-t2`), look it up in `_APP_CONNECTIONS_QUEUE`.
    /// 3. If unset/empty and `_APP_CONNECTIONS_QUEUE` is set, look up `queue` in it.
    /// 4. Otherwise fall back to Redis (`_APP_REDIS_*`).
    pub fn queue_dsn(&self) -> Result<String, String> {
        let override_raw = self.queue.as_ref().map(|value| value.expose().trim()).unwrap_or("");
        if override_raw.contains("://") {
            return Ok(extract_named_or_first_dsn(override_raw, DEFAULT_QUEUE_CONNECTION)
                .unwrap_or_else(|| override_raw.to_owned()));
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

        let map = parse_named_dsns(shared_raw);
        if let Some(dsn) = map.get(target_name) {
            return Ok(dsn.clone());
        }

        if override_raw.is_empty()
            && shared_raw.contains("://")
            && split_connection_entries(shared_raw).len() == 1
            && map.is_empty()
        {
            return Ok(shared_raw.to_owned());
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
        push_unique(self.platform.console_domain.as_deref().filter(|v| !v.is_empty()).unwrap_or("localhost"));
        if let Some(mh) = self.platform.migration_host.as_deref() {
            push_unique(mh);
        }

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
        map.insert("accentColor".into(), Value::String("#fd366e".into()));
        map.insert("footerImageUrl".into(), Value::String("https://appwrite.io/email/footer.png".into()));
        map.insert("twitterUrl".into(), Value::String("https://twitter.com/appwrite".into()));
        map.insert("discordUrl".into(), Value::String("https://appwrite.io/discord".into()));
        map.insert("githubUrl".into(), Value::String("https://github.com/appwrite".into()));
        map.insert("termsUrl".into(), Value::String("https://appwrite.io/terms".into()));
        map.insert("privacyUrl".into(), Value::String("https://appwrite.io/privacy".into()));
        map.insert("websiteUrl".into(), Value::String("https://appwrite.io".into()));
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

fn parse_lock_redis_dsn(raw: &str) -> Result<LockRedisConfig, String> {
    let normalized = if let Some(rest) = raw.strip_prefix("redis-multiplexing://") {
        format!("redis://{rest}")
    } else {
        raw.to_owned()
    };
    let parsed = Dsn::parse(&normalized).map_err(|err| format!("Invalid lock Redis DSN: {err}"))?;
    let scheme = match parsed.scheme() {
        "redis" => "redis",
        other => return Err(format!("Unsupported lock Redis scheme '{other}': expected redis")),
    };
    let host = parsed.host();
    if host.is_empty() {
        return Err("Lock Redis DSN is missing a host".to_owned());
    }
    let port = parsed.port().unwrap_or(6379);
    let user = parsed.user().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).unwrap_or_default();
    let pass = parsed.password().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).unwrap_or_default();
    let auth = format_userinfo(&user, &pass);
    let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
    let db_suffix = if path.is_empty() { String::new() } else { format!("/{path}") };

    let mut connect_timeout = None;
    let mut response_timeout = None;
    for pair in parsed.query().unwrap_or_default().split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key.trim() {
            "connectTimeout" => connect_timeout = parse_positive_seconds(value),
            "readTimeout" => response_timeout = parse_positive_seconds(value),
            _ => {}
        }
    }

    Ok(LockRedisConfig { url: format!("{scheme}://{auth}{host}:{port}{db_suffix}"), connect_timeout, response_timeout })
}

fn parse_positive_seconds(raw: &str) -> Option<Duration> {
    let seconds: f64 = raw.trim().parse().ok()?;
    if seconds.is_finite() && seconds > 0.0 { Duration::try_from_secs_f64(seconds).ok() } else { None }
}

fn format_userinfo(user: &str, pass: &str) -> String {
    match (user, pass) {
        ("", "") => String::new(),
        ("", pass) => format!(":{}@", percent_encode_userinfo(pass)),
        (user, "") => format!("{}@", percent_encode_userinfo(user)),
        (user, pass) => format!("{}:{}@", percent_encode_userinfo(user), percent_encode_userinfo(pass)),
    }
}

fn percent_encode_userinfo(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(&mut out, "%{byte:02X}");
        }
    }
    out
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

/// Parses comma-separated `name=dsn` pairs (keeping the first entry for duplicate names).
fn parse_named_dsns(raw: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for entry in split_connection_entries(raw) {
        if let Some((name, dsn)) = split_label(entry)
            && !name.is_empty()
            && !dsn.is_empty()
        {
            out.entry(name.to_owned()).or_insert_with(|| dsn.to_owned());
        }
    }
    out
}

/// Extracts the last non-empty DSN from a comma-separated `[name=]dsn` list, matching
/// Appwrite's `multiple: false` pool registration (`Entry::Last`).
fn extract_last_dsn(raw: &str) -> Option<String> {
    split_connection_entries(raw).into_iter().rev().find_map(|entry| {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            return None;
        }
        let dsn = match split_label(trimmed) {
            Some((_, dsn)) => dsn,
            None => trimmed,
        };
        if dsn.is_empty() { None } else { Some(dsn.to_owned()) }
    })
}

/// Extracts `preferred_name`'s DSN from a `name=dsn[,name=dsn]` list, falling back to the first
/// entry (with any leading `name=` label stripped).
fn extract_named_or_first_dsn(raw: &str, preferred_name: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let named = parse_named_dsns(trimmed);
    if let Some(dsn) = named.get(preferred_name) {
        return Some(dsn.clone());
    }
    let first = split_connection_entries(trimmed).into_iter().next()?;
    let dsn = match split_label(first) {
        Some((_, dsn)) => dsn,
        None => first,
    };
    if dsn.is_empty() { None } else { Some(dsn.to_owned()) }
}

/// Splits `name=scheme://...` only when `=` appears before `://` (query params have `=` after `://`).
fn split_label(entry: &str) -> Option<(&str, &str)> {
    let eq_pos = entry.find('=')?;
    if let Some(scheme_pos) = entry.find("://")
        && eq_pos > scheme_pos
    {
        return None;
    }
    Some((entry[..eq_pos].trim(), entry[eq_pos + 1..].trim()))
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
    fn resolves_queue_with_commas_in_query_params_and_console_dsn() {
        let cfg = from_env(&[
            ("_APP_CONNECTIONS_QUEUE_FUNCTIONS", "queue-alt"),
            (
                "_APP_CONNECTIONS_QUEUE",
                "queue=nats://nats:4222?backoff=30,120,600,queue-alt=nats://nats:4222?tier=t2&backoff=5,10",
            ),
            ("_APP_CONNECTIONS_DB_CONSOLE", "console=mysql://u:p@db:3306/appwrite"),
            ("_APP_DATABASE_PLATFORM_NAMESPACE", "custom_ns"),
        ]);
        assert_eq!(cfg.queue_dsn().unwrap(), "nats://nats:4222?tier=t2&backoff=5,10");
        assert_eq!(cfg.console_db_dsn(), "mysql://u:p@db:3306/appwrite");
        assert_eq!(cfg.platform_namespace_or(DEFAULT_PLATFORM_NAMESPACE), "custom_ns");
    }

    #[test]
    fn builds_platform_payload_matching_php_config() {
        let cfg = from_env(&[
            ("_APP_DOMAIN", "fra.cloud.appwrite.io"),
            ("_APP_CONSOLE_DOMAIN", "cloud.appwrite.io"),
            ("_APP_OPTIONS_FORCE_HTTPS", "enabled"),
            ("_APP_DOMAIN_SITES", "appwrite.network,alt.network"),
            ("_APP_DOMAIN_FUNCTIONS", "appwrite.global,alt.global"),
        ]);
        let platform = cfg.platform_payload();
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
    fn parses_optional_yaml_path_and_rejects_unknown_flags() {
        assert_eq!(parse_cli_args([OsString::from("task-schedule-executions")]).unwrap(), None);
        assert_eq!(
            parse_cli_args([OsString::from("task-schedule-executions"), OsString::from("/etc/executions.yaml")])
                .unwrap(),
            Some(OsString::from("/etc/executions.yaml"))
        );
        assert!(parse_cli_args([OsString::from("task-schedule-executions"), OsString::from("--unknown")]).is_err());
    }
}
