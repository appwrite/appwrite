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
    #[key(env = "_APP_SMS_PROVIDER", default = "")]
    pub sms: Secret<String>,
    #[key(env = "_APP_SMS_FROM", default = "")]
    pub from: Secret<String>,
    #[key(env = "_APP_SMS_PROJECTS_DENY_LIST", default = "")]
    pub denied: Secret<String>,
    /// Refuse old envelopes once maintenance may have removed the SMS receipt.
    #[key(env = "_APP_MAINTENANCE_RETENTION_CACHE", default = 2592000)]
    pub receipt_retention: u64,
    #[key(env = "_APP_STATS_USAGE_QUEUE_NAME", default = "v1-stats-usage")]
    pub usage: String,
    #[key(env = "_APP_WORKERS_NUM", Range::new(1, 512), default = 1)]
    pub workers: u64,
    #[config]
    pub dns: Dns,
    /// Maximum concurrent jobs per worker (`_APP_WORKER_MAX_COROUTINES`).
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "worker.concurrency", Range::new(1, 512), default = 1)]
    pub concurrency: u64,
    /// What every worker is configured with: metrics, spans and error reporting.
    #[config]
    pub worker: appwrite_worker::Config,
}

impl Config {
    /// Queue DSN, as PHP resolves a worker's: `_APP_CONNECTIONS_QUEUE_MESSAGING` when it holds a
    /// DSN, else the connection it names (`queue` when empty) in `_APP_CONNECTIONS_QUEUE`,
    /// otherwise the self-hosted Redis server.
    pub fn queue_dsn(&self) -> String {
        self.connection(self.queue.dsn.as_ref())
    }

    pub fn usage_dsn(&self) -> String {
        self.connection(self.queue.stats.as_ref())
    }

    fn connection(&self, override_dsn: Option<&Secret<String>>) -> String {
        let own = override_dsn.map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return own.to_owned();
        }
        let name = if own.is_empty() { "queue" } else { own };
        match self.queue.fallback.as_ref().map_or("", |list| utopia_dsn::list::named(list.expose(), name)) {
            "" => self.redis.dsn(),
            dsn => dsn.to_owned(),
        }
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
    #[key(env = "_APP_MESSAGING_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-messaging")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_MESSAGING", path = "queue.dsn")]
    pub dsn: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE_STATS_USAGE", path = "queue.stats")]
    pub stats: Option<Secret<String>>,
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

/// Parse `_APP_ALLOWED_INTERNAL_ADDRESSES` into a `PublicInternet` policy.
pub fn parse_destinations(raw: &str) -> Result<PublicInternet, String> {
    let mut allowed = Vec::new();
    for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let range = IpRange::parse(entry).map_err(|e| e.to_string())?;
        allowed.push(range);
    }
    Ok(PublicInternet::with_allowed(allowed))
}
