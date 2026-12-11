//! Configuration for `task-stats-resources`, supporting both Appwrite CE (`_APP_DB_*`,
//! `_APP_REDIS_*`) and Appwrite Cloud (`_APP_CONNECTIONS_*`), plus an optional YAML file and
//! `--interval` CLI flag.

use std::collections::HashMap;
use std::ffi::OsString;

use utopia_config::{Config as _, Environment, Errors, File, Secret, Yaml};
use utopia_validators::Range;

/// Default queue name (`Event::STATS_RESOURCES_QUEUE_NAME`).
pub const DEFAULT_QUEUE_NAME: &str = "v1-stats-resources";
/// Connection name used when `_APP_CONNECTIONS_QUEUE_STATS_RESOURCES` is unset.
const DEFAULT_QUEUE_CONNECTION: &str = "queue";

/// Platform database settings (`_APP_CONNECTIONS_DB_CONSOLE` or self-hosted `_APP_DB_*`).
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
    /// Platform table namespace (defaults to `console15x` when `_APP_EDITION=cloud`, else `_console`).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,
}

/// Self-hosted Redis fallback settings when `_APP_CONNECTIONS_QUEUE*` are unset.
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
    /// Whether usage statistics are enabled (`_APP_USAGE_STATS`, default `enabled`).
    #[key(env = "_APP_USAGE_STATS", path = "usage.stats", default = "enabled")]
    pub usage_stats: String,
    /// Scheduling interval in seconds (`_APP_STATS_RESOURCES_INTERVAL`, default 3600).
    #[key(env = "_APP_STATS_RESOURCES_INTERVAL", path = "task.interval", Range::new(1, 31_536_000), default = 3600)]
    pub interval: u64,
    /// ClickHouse usage DSN (`_APP_CONNECTIONS_DB_USAGE`, `clickhouse://...`).
    #[key(env = "_APP_CONNECTIONS_DB_USAGE", path = "database.usage", default = "")]
    pub usage_db: Secret<String>,
    /// Per-queue connection name or DSN (`_APP_CONNECTIONS_QUEUE_STATS_RESOURCES`).
    #[key(env = "_APP_CONNECTIONS_QUEUE_STATS_RESOURCES", path = "queue.dsn")]
    pub queue: Option<Secret<String>>,
    /// Shared `name=dsn[,name=dsn]` queue connections (`_APP_CONNECTIONS_QUEUE`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "queue.connections")]
    pub queues: Option<Secret<String>>,
    /// Target queue name (`_APP_STATS_RESOURCES_QUEUE_NAME`, default `v1-stats-resources`).
    #[key(env = "_APP_STATS_RESOURCES_QUEUE_NAME", path = "queue.name", default = "v1-stats-resources")]
    pub queue_name: String,
    #[config]
    pub database: DatabaseConfig,
    #[config]
    pub redis: RedisConfig,
    #[config]
    pub worker: appwrite_worker::Config,
}

/// CLI arguments parsed from `std::env::args_os()`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CliArgs {
    pub config_path: Option<OsString>,
    pub interval: Option<u64>,
}

impl Config {
    /// Loads configuration from optional YAML file + environment + CLI flag overrides.
    pub fn load_from_args(args: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let cli = parse_cli_args(args)?;
        let environment = Environment::new();
        let mut config = match cli.config_path {
            Some(path) => Self::load(&[&File::new(path, Yaml), &environment]),
            None => Self::load(&[&environment]),
        }
        .map_err(|errors: Errors| errors.to_string())?;

        if let Some(interval) = cli.interval {
            if !(1..=31_536_000).contains(&interval) {
                return Err(format!("--interval must be between 1 and 31536000, got {interval}"));
            }
            config.interval = interval;
        }

        if config.usage_enabled() {
            if config.usage_db_dsn().is_none() {
                return Err("missing _APP_CONNECTIONS_DB_USAGE".to_owned());
            }
            let _ = config.queue_dsn()?;
        }

        Ok(config)
    }

    /// Mirrors `System::getEnv('_APP_USAGE_STATS', 'enabled') !== 'disabled'`.
    pub fn usage_enabled(&self) -> bool {
        self.usage_stats.trim() != "disabled"
    }

    /// True when running under Appwrite Cloud (`_APP_EDITION=cloud`).
    pub fn is_cloud(&self) -> bool {
        self.worker.edition.eq_ignore_ascii_case("cloud")
    }

    /// Region identifier, defaulting to `default` (matching `System::getEnv('_APP_REGION', 'default')`).
    pub fn region(&self) -> &str {
        self.worker.region.as_deref().filter(|value| !value.is_empty()).unwrap_or("default")
    }

    /// Target queue name, defaulting to `v1-stats-resources`.
    pub fn queue_name(&self) -> &str {
        let trimmed = self.queue_name.trim();
        if trimmed.is_empty() { DEFAULT_QUEUE_NAME } else { trimmed }
    }

    /// Platform database table namespace (`_APP_DATABASE_PLATFORM_NAMESPACE`, else `console15x` on
    /// Cloud and `_console` on self-hosted CE).
    pub fn platform_namespace(&self) -> String {
        if let Some(ns) = self.database.platform_namespace.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
            return ns.to_owned();
        }
        if self.is_cloud() { "console15x".to_owned() } else { "_console".to_owned() }
    }

    /// Platform console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, falling back to `_APP_DB_*`).
    pub fn console_db_dsn(&self) -> String {
        if let Some(raw) = self.database.console.as_ref().map(|v| v.expose().trim()).filter(|v| !v.is_empty())
            && let Some(dsn) = extract_named_or_first_dsn(raw, "console")
        {
            return dsn;
        }
        let adapter = self.database.adapter.trim();
        let auth = format_userinfo(&self.database.user, self.database.pass.expose());
        format!("{adapter}://{auth}{}:{}/{}", self.database.host, self.database.port, self.database.schema)
    }

    /// The ClickHouse usage DSN with any leading `name=` label stripped.
    pub fn usage_db_dsn(&self) -> Option<String> {
        extract_named_or_first_dsn(self.usage_db.expose(), "usage")
    }

    /// Resolves the queue DSN for `v1-stats-resources`:
    /// 1. If `_APP_CONNECTIONS_QUEUE_STATS_RESOURCES` is a DSN (`scheme://...`), use it directly.
    /// 2. If it is a connection name (e.g. `queue-t2`), look it up in `_APP_CONNECTIONS_QUEUE`.
    /// 3. If unset/empty and `_APP_CONNECTIONS_QUEUE` is set, look up `queue` in it.
    /// 4. Otherwise fall back to self-hosted Redis (`_APP_REDIS_*`).
    pub fn queue_dsn(&self) -> Result<String, String> {
        let override_raw = self.queue.as_ref().map(|value| value.expose().trim()).unwrap_or("");
        if override_raw.contains("://") {
            return Ok(extract_named_or_first_dsn(override_raw, DEFAULT_QUEUE_CONNECTION)
                .unwrap_or_else(|| override_raw.to_owned()));
        }

        let shared_raw = self.queues.as_ref().map(|value| value.expose().trim()).unwrap_or("");
        if override_raw.is_empty() && shared_raw.is_empty() {
            let auth = format_userinfo(&self.redis.user, self.redis.pass.expose());
            return Ok(format!("redis://{auth}{}:{}", self.redis.host, self.redis.port));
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

        // Single unnamed DSN in _APP_CONNECTIONS_QUEUE.
        if shared_raw.contains("://") && !shared_raw.contains(',') && map.is_empty() {
            return Ok(shared_raw.to_owned());
        }

        Err(format!("queue connection '{target_name}' not found in _APP_CONNECTIONS_QUEUE"))
    }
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

/// Parses comma-separated `name=dsn` pairs (keeping the first entry for duplicate names, matching
/// PHP `QueueConnections::parse()`).
fn parse_named_dsns(raw: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for entry in raw.split(',') {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((name, dsn)) = split_label(trimmed)
            && !name.is_empty()
            && !dsn.is_empty()
        {
            out.entry(name.to_owned()).or_insert_with(|| dsn.to_owned());
        }
    }
    out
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
    let first = trimmed.split(',').next()?.trim();
    if first.is_empty() {
        return None;
    }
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

/// Parses optional `[config.yaml]` and `--interval[=N]` flags from argv.
pub fn parse_cli_args(args: impl IntoIterator<Item = OsString>) -> Result<CliArgs, String> {
    let mut parsed = CliArgs::default();
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        let text = arg.to_string_lossy();
        if let Some(raw) = text.strip_prefix("--interval=") {
            parsed.interval = Some(parse_u64_flag("--interval", raw)?);
        } else if text == "--interval" {
            let value = iter.next().ok_or_else(|| "--interval requires a value".to_owned())?;
            parsed.interval = Some(parse_u64_flag("--interval", &value.to_string_lossy())?);
        } else if text.starts_with('-') {
            return Err(format!("unknown argument: {text}"));
        } else if parsed.config_path.is_none() {
            parsed.config_path = Some(arg);
        } else {
            return Err(format!("unexpected positional argument: {text}"));
        }
    }
    Ok(parsed)
}

fn parse_u64_flag(flag: &str, raw: &str) -> Result<u64, String> {
    raw.parse::<u64>().map_err(|_| format!("invalid value for {flag}: '{raw}'"))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use utopia_config::{Config as _, Environment};

    use super::{Config, parse_cli_args};

    fn from_env(pairs: &[(&str, &str)]) -> Config {
        Config::load(&[&Environment::from_iter(pairs.iter().copied())]).unwrap()
    }

    #[test]
    fn resolves_queue_dsn_from_shared_list_override_or_ce_redis_fallback() {
        let fallback =
            from_env(&[("_APP_REDIS_HOST", "redis-ce"), ("_APP_REDIS_PORT", "6380"), ("_APP_REDIS_PASS", "s@cret")]);
        assert_eq!(fallback.queue_dsn().unwrap(), "redis://:s%40cret@redis-ce:6380");

        let shared =
            from_env(&[("_APP_CONNECTIONS_QUEUE", "queue=nats://nats.cloud:4222?replicas=3,queue-t2=nats://t2:4222")]);
        assert_eq!(shared.queue_dsn().unwrap(), "nats://nats.cloud:4222?replicas=3");

        let named = from_env(&[
            ("_APP_CONNECTIONS_QUEUE_STATS_RESOURCES", "queue-t2"),
            ("_APP_CONNECTIONS_QUEUE", "queue=nats://nats.cloud:4222,queue-t2=nats://t2:4222"),
        ]);
        assert_eq!(named.queue_dsn().unwrap(), "nats://t2:4222");

        let direct = from_env(&[("_APP_CONNECTIONS_QUEUE_STATS_RESOURCES", "redis://redis:6379")]);
        assert_eq!(direct.queue_dsn().unwrap(), "redis://redis:6379");
    }

    #[test]
    fn resolves_console_db_and_platform_namespace_for_ce_and_cloud() {
        let ce = from_env(&[
            ("_APP_DB_ADAPTER", "postgresql"),
            ("_APP_DB_HOST", "postgres"),
            ("_APP_DB_PORT", "5432"),
            ("_APP_DB_USER", "user"),
            ("_APP_DB_PASS", "pass"),
            ("_APP_DB_SCHEMA", "appwrite"),
        ]);
        assert_eq!(ce.console_db_dsn(), "postgresql://user:pass@postgres:5432/appwrite");
        assert_eq!(ce.platform_namespace(), "_console");
        assert!(!ce.is_cloud());

        let cloud = from_env(&[
            ("_APP_EDITION", "cloud"),
            ("_APP_CONNECTIONS_DB_CONSOLE", "other=mysql://u:p@other/db,console=mysql://u:p@proxysql:6033/appwrite"),
            ("_APP_CONNECTIONS_DB_USAGE", "clickhouse://u:p@ch:8123/usage?secure=true"),
        ]);
        assert_eq!(cloud.console_db_dsn(), "mysql://u:p@proxysql:6033/appwrite");
        assert_eq!(cloud.usage_db_dsn().as_deref(), Some("clickhouse://u:p@ch:8123/usage?secure=true"));
        assert_eq!(cloud.platform_namespace(), "console15x");
        assert!(cloud.is_cloud());
    }

    #[test]
    fn parses_cli_flags_and_optional_yaml_path() {
        let args = parse_cli_args([
            OsString::from("task-stats-resources"),
            OsString::from("/etc/stats-resources.yaml"),
            OsString::from("--interval=60"),
        ])
        .unwrap();
        assert_eq!(args.config_path, Some(OsString::from("/etc/stats-resources.yaml")));
        assert_eq!(args.interval, Some(60));
    }
}
