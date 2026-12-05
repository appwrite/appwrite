//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use utopia_client::{IpRange, PublicInternet};
use utopia_config::Secret;
use utopia_smtp::RecursiveLookup;
use utopia_validators::{Range, Text};

/// Everything the worker is configured with.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub redis: Redis,
    #[config]
    pub cache: Cache,
    #[config]
    pub smtp: Smtp,
    #[config]
    pub mail: Mail,
    #[config]
    pub dns: Dns,
    /// Optional Resend API key for default email delivery (`_APP_RESEND_API_KEY`). It has no place in a file.
    #[key(env = "_APP_RESEND_API_KEY", default = "")]
    pub resend_api_key: Secret<String>,
    /// Base asset directory (`_APP_RUST_ASSETS`, e.g. `/usr/src/code`) used to preload extra templates.
    #[key(env = "_APP_RUST_ASSETS", path = "assets_dir")]
    pub rust_assets: Option<String>,
    /// Optional extra directory of `*.tpl` files to preload at startup (`_APP_MAILS_TEMPLATES_DIR`).
    #[key(env = "_APP_MAILS_TEMPLATES_DIR", path = "mail.templates_dir")]
    pub templates_dir: Option<String>,
    /// Maximum concurrent mail deliveries (`_APP_WORKER_MAX_COROUTINES`).
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "worker.concurrency", Range::new(1, 512), default = 1)]
    pub concurrency: u64,
    /// Where utopia-queue and messaging metrics are exported. Without it they are not.
    #[key(env = "_APP_TELEMETRY_ENDPOINT_METRICS", path = "telemetry.metrics")]
    pub metrics: Option<String>,
    /// The pod, the metrics' `service.instance.id`.
    #[key(env = "HOSTNAME")]
    pub hostname: Option<String>,
    /// The spans' `region`.
    #[key(env = "_APP_REGION", path = "region")]
    pub region: Option<String>,
    /// The metrics' `service.namespace`: `cloud` on Appwrite Cloud, `self-hosted` otherwise.
    #[key(env = "_APP_EDITION", path = "edition", default = "self-hosted")]
    pub edition: String,
    /// Sentry DSN in Appwrite's `sentry://PROJECT_ID:KEY@HOST/` format. Without it, errors go to stdout only.
    #[key(env = "_APP_LOGGING_CONFIG", path = "logging.config")]
    pub logging: Option<Secret<String>>,
    /// Appwrite environment (`production`, `staging`, `development`), mapped to Sentry's `environment`.
    #[key(env = "_APP_ENV", path = "env", default = "development")]
    pub environment: String,
    /// Release version tagged on Sentry events.
    #[key(env = "_APP_VERSION", path = "version", default = "UNKNOWN")]
    pub version: String,
    /// Server name tagged on Sentry events; falls back to `HOSTNAME`.
    #[key(env = "_APP_LOGGING_SERVICE_IDENTIFIER", path = "logging.service_identifier")]
    pub service_identifier: Option<String>,
}

impl Config {
    /// Queue DSN: `_APP_CONNECTIONS_QUEUE_MAILS`, then `_APP_CONNECTIONS_QUEUE` (`queue=...`),
    /// otherwise the self-hosted Redis server.
    pub fn queue_dsn(&self) -> String {
        if let Some(dsn) = &self.queue.dsn {
            let trimmed = strip_connection_name(dsn.expose());
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
        if let Some(fallback) = &self.queue.fallback {
            let trimmed = extract_named_connection(fallback.expose(), "queue");
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
        self.redis.dsn()
    }

    /// Cache Redis DSN for the project SMTP circuit breaker, or `None` when cache is disabled.
    pub fn cache_dsn(&self) -> Option<String> {
        if let Some(raw) = &self.cache.dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = strip_connection_name(first);
            if dsn.is_empty() || dsn.starts_with("none://") {
                return None;
            }
            return Some(normalize_redis_dsn(dsn));
        }
        let dsn = self.redis.dsn();
        if dsn.is_empty() { None } else { Some(dsn) }
    }

    /// Scheme used for `variables.host` (`http` only when `_APP_OPTIONS_FORCE_HTTPS=disabled`).
    pub fn protocol(&self) -> &'static str {
        if self.mail.force_https == "disabled" { "http" } else { "https" }
    }

    /// Default sender display name, URL-decoded like `urldecode(_APP_SYSTEM_EMAIL_NAME)`.
    pub fn default_from_name(&self) -> String {
        String::from_utf8_lossy(&php_std::encoding::urldecode(self.mail.from_name.as_bytes())).into_owned()
    }

    /// Recursive DNS resolver from `_APP_DNS_EXTERNAL` (falling back to `_APP_DNS`, then `8.8.8.8`).
    pub fn dns_lookup(&self) -> Result<RecursiveLookup, String> {
        let raw = self.dns.external.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(&self.dns.fallback);
        let servers: Vec<&str> = raw.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        RecursiveLookup::new(&servers).map_err(|e| e.to_string())
    }

    /// SSRF destination policy for project SMTP hosts.
    pub fn destinations(&self) -> Result<PublicInternet, String> {
        parse_destinations(&self.dns.allowed_internal)
    }
}

/// The queue the worker reads.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_MAILS_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-mails")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN; falls back to `_APP_CONNECTIONS_QUEUE` then `_APP_REDIS_*`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_MAILS", path = "queue.dsn")]
    pub dsn: Option<Secret<String>>,
    /// Shared queue connection list (`_APP_CONNECTIONS_QUEUE`, e.g. `queue=nats://...`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    pub fallback: Option<Secret<String>>,
}

/// Fallback Redis settings of a self-hosted install (`_APP_REDIS_*`).
#[derive(utopia_config::Config, Debug)]
pub struct Redis {
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", default = "redis")]
    pub host: String,
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Range::new(1, 65535), default = 6379)]
    pub port: u64,
    #[key(env = "_APP_REDIS_USER", path = "redis.user", default = "")]
    pub user: String,
    /// Redis password. It has no place in a file.
    #[key(env = "_APP_REDIS_PASS", default = "")]
    pub pass: Secret<String>,
}

impl Redis {
    /// The `redis://` URL, credentials percent-encoded so reserved URI characters (`@`, `:`, `/`,
    /// `?`, `#`) stay in the credentials (decoded by the Redis client).
    pub fn dsn(&self) -> String {
        let host = self.host.trim();
        if host.is_empty() {
            return String::new();
        }
        let encode = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
        let user = self.user.trim();
        let pass = self.pass.expose();
        match (user.is_empty(), pass.is_empty()) {
            (true, true) => format!("redis://{host}:{}", self.port),
            (true, false) => format!("redis://:{}@{host}:{}", encode(pass), self.port),
            (false, true) => format!("redis://{}@{host}:{}", encode(user), self.port),
            (false, false) => format!("redis://{}:{}@{host}:{}", encode(user), encode(pass), self.port),
        }
    }
}

/// Optional explicit cache DSN (`_APP_CONNECTIONS_CACHE`).
#[derive(utopia_config::Config, Debug)]
pub struct Cache {
    #[key(env = "_APP_CONNECTIONS_CACHE", path = "cache.dsn")]
    pub dsn: Option<Secret<String>>,
}

/// Platform/default SMTP server (`_APP_SMTP_*`).
#[derive(utopia_config::Config, Debug)]
pub struct Smtp {
    #[key(env = "_APP_SMTP_HOST", path = "smtp.host", default = "")]
    pub host: String,
    #[key(env = "_APP_SMTP_PORT", path = "smtp.port", Range::new(1, 65535), default = 25)]
    pub port: u64,
    #[key(env = "_APP_SMTP_USERNAME", path = "smtp.username", default = "")]
    pub username: Secret<String>,
    /// SMTP password. It has no place in a file.
    #[key(env = "_APP_SMTP_PASSWORD", default = "")]
    pub password: Secret<String>,
    #[key(env = "_APP_SMTP_SECURE", path = "smtp.secure", default = "")]
    pub secure: String,
}

/// Mail defaults and link generation settings.
#[derive(utopia_config::Config, Debug)]
pub struct Mail {
    #[key(env = "_APP_SYSTEM_EMAIL_ADDRESS", path = "mail.from_email", default = "team@localhost.test")]
    pub from_email: String,
    #[key(env = "_APP_SYSTEM_EMAIL_NAME", path = "mail.from_name", default = "Appwrite Server")]
    pub from_name: String,
    #[key(env = "_APP_CONSOLE_DOMAIN", path = "mail.console_domain", default = "")]
    pub console_domain: String,
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "options.force_https", default = "enabled")]
    pub force_https: String,
}

/// External DNS and SSRF allow-list for project SMTP hosts.
#[derive(utopia_config::Config, Debug)]
pub struct Dns {
    #[key(env = "_APP_DNS_EXTERNAL", path = "dns.external")]
    pub external: Option<String>,
    #[key(env = "_APP_DNS", path = "dns.fallback", default = "8.8.8.8")]
    pub fallback: String,
    #[key(env = "_APP_ALLOWED_INTERNAL_ADDRESSES", path = "dns.allowed_internal", default = "")]
    pub allowed_internal: String,
}

/// Extract a named connection (`preferred_name=dsn`) from a comma-separated connection list
/// such as `feed=redis://queue-dragonfly:6379,queue=nats://nats:4222?backoff=30,120,600`,
/// without splitting commas inside query parameters like `backoff=30,120,600`.
pub fn extract_named_connection<'a>(raw: &'a str, preferred_name: &str) -> &'a str {
    let trimmed = raw.trim();
    let mut entries = Vec::new();
    let mut start = 0usize;
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b',' {
            // A comma starts a new entry only when followed by `<name>=<scheme>://` or `<scheme>://`.
            let rest = trimmed[i + 1..].trim_start();
            let starts_new = rest.find("://").is_some_and(|s| !rest[..s].contains('&') && !rest[..s].contains('?'));
            if starts_new {
                entries.push(trimmed[start..i].trim());
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < trimmed.len() {
        entries.push(trimmed[start..].trim());
    }

    let mut first: Option<&'a str> = None;
    for entry in entries.into_iter().filter(|e| !e.is_empty()) {
        if let Some(eq) = entry.find('=') {
            let before = &entry[..eq];
            if !before.contains("://") && !before.contains('?') {
                let dsn = entry[eq + 1..].trim();
                if before.trim() == preferred_name {
                    return dsn;
                }
                first.get_or_insert(dsn);
                continue;
            }
        }
        first.get_or_insert(entry);
    }
    first.unwrap_or("")
}

/// Strip an optional `name=` prefix from a `name=scheme://...` connection string.
pub fn strip_connection_name(entry: &str) -> &str {
    let trimmed = entry.trim();
    if let Some(eq) = trimmed.find('=') {
        let before = &trimmed[..eq];
        if !before.contains("://") && !before.contains('?') {
            return trimmed[eq + 1..].trim();
        }
    }
    trimmed
}

/// Convert `redis-multiplexing://` to `redis://` and strip PHP-only query parameters that
/// `redis-rs` rejects (such as `readTimeout` / `connectTimeout`).
pub fn normalize_redis_dsn(dsn: &str) -> String {
    let base = if let Some(rest) = dsn.strip_prefix("redis-multiplexing://") {
        format!("redis://{rest}")
    } else {
        dsn.to_owned()
    };
    match base.split_once('?') {
        Some((prefix, _)) => prefix.to_owned(),
        None => base,
    }
}

/// Parse `_APP_ALLOWED_INTERNAL_ADDRESSES` into a `PublicInternet` policy.
pub fn parse_destinations(raw: &str) -> Result<PublicInternet, String> {
    let mut allowed = Vec::new();
    for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let range = IpRange::parse(entry).map_err(|e| e.to_string())?;
        allowed.push(range);
    }
    Ok(PublicInternet::with_allowed(allowed))
}

#[cfg(test)]
mod tests {
    use redis::IntoConnectionInfo as _;

    use super::*;

    #[test]
    fn redis_dsn_encodes_credentials() {
        let dsn = |user: &str, pass: &str| {
            Redis { host: "redis".to_owned(), port: 6379, user: user.to_owned(), pass: Secret::new(pass.to_owned()) }
                .dsn()
        };

        assert_eq!(dsn("", ""), "redis://redis:6379");
        assert_eq!(dsn("", "p/a?s#s@:"), "redis://:p%2Fa%3Fs%23s%40%3A@redis:6379");
        assert_eq!(dsn("us:er@1", ""), "redis://us%3Aer%401@redis:6379");
        assert_eq!(dsn("us:er", "p/a?s#s@"), "redis://us%3Aer:p%2Fa%3Fs%23s%40@redis:6379");

        let info = dsn("us:er", "p/a?s#s@").into_connection_info().unwrap();
        let settings = info.redis_settings();
        assert_eq!(settings.username(), Some("us:er"));
        assert_eq!(settings.password(), Some("p/a?s#s@"));
    }

    #[test]
    fn extracts_named_queue_dsn_and_normalizes_redis_cache_dsn() {
        let raw =
            "feed=redis://dragonfly:6379,queue=nats://nats.cloud:4222?replicas=3&backoff=30,120,600&maxAckPending=12";
        assert_eq!(
            extract_named_connection(raw, "queue"),
            "nats://nats.cloud:4222?replicas=3&backoff=30,120,600&maxAckPending=12"
        );
        assert_eq!(extract_named_connection(raw, "feed"), "redis://dragonfly:6379");
        assert_eq!(
            normalize_redis_dsn("redis-multiplexing://cache:6379?readTimeout=0.5&connectTimeout=0.5"),
            "redis://cache:6379"
        );
    }
}
