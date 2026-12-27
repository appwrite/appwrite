//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use utopia_client::{IpRange, PublicInternet};
use utopia_config::Secret;
use utopia_smtp::RecursiveLookup;
use utopia_validators::{Range, Text, WhiteList};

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
    /// What every worker is configured with: metrics, spans and error reporting.
    #[config]
    pub worker: appwrite_worker::Config,
}

impl Config {
    /// Queue DSN, as PHP resolves a worker's: `_APP_CONNECTIONS_QUEUE_MAILS` when it holds a
    /// DSN, else the connection it names (`queue` when empty) in `_APP_CONNECTIONS_QUEUE`,
    /// otherwise the self-hosted Redis server.
    pub fn queue_dsn(&self) -> String {
        let own = self.queue.dsn.as_ref().map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return own.to_owned();
        }
        let name = if own.is_empty() { "queue" } else { own };
        match self.queue.fallback.as_ref().map_or("", |list| utopia_dsn::list::named(list.expose(), name)) {
            "" => self.redis.dsn(),
            dsn => dsn.to_owned(),
        }
    }

    /// Cache Redis DSN for the project SMTP circuit breaker, or `None` when cache is disabled.
    pub fn cache_dsn(&self) -> Option<String> {
        if let Some(raw) = &self.cache.dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = utopia_dsn::list::unnamed(first);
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
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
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
    /// `tls` for STARTTLS, `ssl` for implicit TLS, `none` for plaintext. Left empty it is plaintext
    /// too, which is deprecated.
    #[key(env = "_APP_SMTP_SECURE", path = "smtp.secure", WhiteList::new(&["tls", "ssl", "none", ""]), default = "")]
    pub secure: String,
}

impl Smtp {
    /// Why mail to the server goes out in plaintext, or `None` when it is encrypted.
    pub fn plaintext_warning(&self) -> Option<&'static str> {
        match self.secure.as_str() {
            "none" => Some(
                "_APP_SMTP_SECURE is none, so mail and SMTP credentials are sent in plaintext. Set it to tls for \
                 STARTTLS or ssl for implicit TLS.",
            ),
            "" => Some(
                "_APP_SMTP_SECURE is empty, so mail and SMTP credentials are sent in plaintext. An empty value is \
                 deprecated: set it to tls for STARTTLS, ssl for implicit TLS, or none to keep plaintext explicitly.",
            ),
            _ => None,
        }
    }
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
    use utopia_config::{Config as _, Environment, Found, Key, Source, Value};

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
    fn warns_only_when_the_server_is_reached_in_plaintext() {
        let smtp = |secure: &str| Smtp {
            host: "smtp.example.com".to_owned(),
            port: 587,
            username: Secret::new(String::new()),
            password: Secret::new(String::new()),
            secure: secure.to_owned(),
        };

        assert_eq!(smtp("tls").plaintext_warning(), None);
        assert_eq!(smtp("ssl").plaintext_warning(), None);

        let none = smtp("none").plaintext_warning().unwrap();
        assert!(none.contains("plaintext") && none.contains("tls") && none.contains("ssl"));

        let empty = smtp("").plaintext_warning().unwrap();
        assert!(
            empty.contains("deprecated") && empty.contains("tls") && empty.contains("ssl") && empty.contains("none")
        );
    }

    #[test]
    fn loads_an_explicitly_empty_secure_value() {
        struct EmptySecure(Value);

        impl Source for EmptySecure {
            fn get(&self, key: &Key<'_>) -> Option<Found<'_>> {
                (key.path == Some("smtp.secure"))
                    .then(|| Found { value: &self.0, origin: "smtp.secure (test)".to_owned() })
            }
        }

        let environment = Environment::from_iter([("_APP_SMTP_SECURE", "")]);
        let file = EmptySecure(Value::Str("".into()));

        for sources in [&[&environment as &dyn Source][..], &[&file]] {
            let config = Config::load(sources).unwrap();
            assert_eq!(config.smtp.secure, "");
            assert!(config.smtp.plaintext_warning().unwrap().contains("deprecated"));
        }
    }

    #[test]
    fn normalizes_redis_cache_dsn() {
        assert_eq!(
            normalize_redis_dsn("redis-multiplexing://cache:6379?readTimeout=0.5&connectTimeout=0.5"),
            "redis://cache:6379"
        );
    }
}
