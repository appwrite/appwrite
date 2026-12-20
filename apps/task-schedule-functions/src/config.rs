//! Configuration for `task-schedule-functions`, read from the environment and an optional YAML file
//! named as the first positional argument.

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
/// The only `_APP_OPTIONS_FORCE_HTTPS` value that forces https (`Https::enabled()`).
const FORCE_HTTPS_ENABLED: &str = "enabled";
const SCHEME_HTTP: &str = "http";
const SCHEME_HTTPS: &str = "https";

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
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "platform.force_https", default = "disabled")]
    pub force_https: String,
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

        Ok(config)
    }

    /// Configured cron spread window in seconds (`_APP_FUNCTIONS_SCHEDULE_SPREAD`), matching
    /// `(int) System::getEnv('_APP_FUNCTIONS_SCHEDULE_SPREAD', '0')` clamped at 0.
    pub fn spread_window(&self) -> u64 {
        let raw = self.spread.as_deref().map(str::trim).unwrap_or("");
        if raw.is_empty() {
            return 0;
        }
        parse_php_int(raw).max(0) as u64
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

    /// `Https::scheme()`: `https` only when `_APP_OPTIONS_FORCE_HTTPS` is `enabled`, else `http`.
    pub fn protocol(&self) -> &'static str {
        if self.platform.force_https == FORCE_HTTPS_ENABLED { SCHEME_HTTPS } else { SCHEME_HTTP }
    }

    /// Builds the `platform` payload matching `app/config/platform.php`.
    pub fn platform_payload(&self) -> Map<String, Value> {
        let api_hostname = if self.platform.domain.is_empty() { "localhost" } else { self.platform.domain.as_str() };
        let console_hostname =
            self.platform.console_domain.as_deref().filter(|v| !v.is_empty()).unwrap_or(api_hostname);
        let default_console_url = format!("{}://{console_hostname}", self.protocol());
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

/// Parses leading base-10 signed integer prefix matching PHP's `(int) $string`.
fn parse_php_int(raw: &str) -> i64 {
    let trimmed = raw.trim_start();
    let bytes = trimmed.as_bytes();
    let mut end = 0;
    if let Some(b'+' | b'-') = bytes.first() {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    trimmed[..end].parse::<i64>().unwrap_or(0)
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

fn split_named_dsn(entry: &str, default_name: &str) -> (String, String) {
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

        let console_url = |force_https: Option<&str>| {
            let mut pairs = vec![("_APP_DOMAIN", "example.test")];
            pairs.extend(force_https.map(|value| ("_APP_OPTIONS_FORCE_HTTPS", value)));
            from_env(&pairs).platform_payload()["consoleUrl"].clone()
        };
        assert_eq!(console_url(None), "http://example.test");
        assert_eq!(console_url(Some("")), "http://example.test");
        assert_eq!(console_url(Some("true")), "http://example.test");
        assert_eq!(console_url(Some("disabled")), "http://example.test");
        assert_eq!(console_url(Some("enabled")), "https://example.test");

        // Named override against an unlabeled _APP_CONNECTIONS_QUEUE must fail rather than silently fallback.
        let missing = from_env(&[
            ("_APP_CONNECTIONS_QUEUE_FUNCTIONS", "queue-alt"),
            ("_APP_CONNECTIONS_QUEUE", "nats://nats:4222"),
        ]);
        assert!(missing.queue_dsn().is_err());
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
