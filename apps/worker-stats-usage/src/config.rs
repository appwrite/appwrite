//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// Everything the worker is configured with.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub redis: Redis,
    #[config]
    pub database: Database,
    #[config]
    pub geo: Geo,
    /// `disabled` stops usage being written: the worker then takes messages and drops them, as
    /// the PHP worker did. Producers publish none while it is disabled.
    #[key(env = "_APP_USAGE_STATS", path = "usage.stats", default = "enabled")]
    pub stats: String,
    /// Seconds a batch has to fill after its first message. 0 writes each batch as soon as it
    /// is taken, which the E2E tests need: they read usage right after the requests that made it.
    #[key(env = "_APP_STATS_USAGE_BATCH_WAIT", path = "batch.wait", Range::new(0, 3600), default = 5)]
    pub wait: u64,
    /// What every worker is configured with: metrics, spans and error reporting.
    #[config]
    pub worker: appwrite_worker::Config,
}

impl Config {
    /// Queue DSN, as PHP resolves a worker's: `_APP_CONNECTIONS_QUEUE_STATS_USAGE` when it holds
    /// a DSN, else the connection it names (`queue` when empty) in `_APP_CONNECTIONS_QUEUE`,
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

    /// The ClickHouse DSN, as the `usageConnection` resource resolves it: the configured one, or
    /// the install's own ClickHouse when it has a password. `None` is an install without one.
    pub fn database_dsn(&self) -> Option<String> {
        let dsn = self.database.dsn.as_ref().map_or("", |dsn| dsn.expose().as_str());
        if !dsn.is_empty() {
            return Some(dsn.to_owned());
        }
        let password = self.database.password.expose();
        if password.is_empty() {
            return None;
        }
        let password = php_std::encoding::rawurlencode(password.as_bytes());
        Some(format!("http://appwrite:{password}@clickhouse:8123/appwrite"))
    }

    pub fn enabled(&self) -> bool {
        self.stats != "disabled"
    }
}

/// The queue the worker reads.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_STATS_USAGE_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-stats-usage")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_STATS_USAGE", path = "queue.dsn")]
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

/// The usage database.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// The ClickHouse DSN, `clickhouse://` or `http(s)://user:password@host:port/database`.
    #[key(env = "_APP_CONNECTIONS_DB_USAGE", path = "database.dsn")]
    pub dsn: Option<Secret<String>>,
    /// The password of the install's own ClickHouse, used when no DSN is set. It has no place in a file.
    #[key(env = "_APP_USAGE_PASS", default = "")]
    pub password: Secret<String>,
}

/// A geo service that locates each event's client. Without an endpoint, events keep only the
/// country their producer sent.
#[derive(utopia_config::Config, Debug)]
pub struct Geo {
    /// The service's base URL, e.g. `http://appwrite-geo-premium/v1`.
    #[key(env = "_APP_STATS_USAGE_GEO_ENDPOINT", path = "geo.endpoint")]
    pub endpoint: Option<String>,
    /// The service's bearer token. It has no place in a file.
    #[key(env = "_APP_GEO_SECRET", default = "")]
    pub secret: Secret<String>,
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::Config;

    fn config(environment: &[(&'static str, &'static str)]) -> Config {
        Config::load(&[&Environment::from_iter(environment.iter().copied())]).unwrap()
    }

    #[test]
    fn the_queue_is_the_install_s_redis_unless_a_connection_is_named() {
        assert_eq!(config(&[]).queue_dsn(), "redis://redis:6379");
        assert_eq!(
            config(&[("_APP_CONNECTIONS_QUEUE", "queue=nats://nats:4222,other=redis://other:6379")]).queue_dsn(),
            "nats://nats:4222"
        );
        assert_eq!(
            config(&[
                ("_APP_CONNECTIONS_QUEUE", "queue=nats://nats:4222,other=redis://other:6379"),
                ("_APP_CONNECTIONS_QUEUE_STATS_USAGE", "other"),
            ])
            .queue_dsn(),
            "redis://other:6379"
        );
        assert_eq!(
            config(&[("_APP_CONNECTIONS_QUEUE_STATS_USAGE", "nats://usage:4222")]).queue_dsn(),
            "nats://usage:4222"
        );
    }

    #[test]
    fn the_database_is_the_install_s_clickhouse_unless_a_dsn_is_set() {
        assert_eq!(config(&[]).database_dsn(), None, "no password, no ClickHouse");
        assert_eq!(
            config(&[("_APP_USAGE_PASS", "p@ss/word")]).database_dsn().as_deref(),
            Some("http://appwrite:p%40ss%2Fword@clickhouse:8123/appwrite")
        );
        assert_eq!(
            config(&[("_APP_USAGE_PASS", "password"), ("_APP_CONNECTIONS_DB_USAGE", "clickhouse://ch:8123/usage")])
                .database_dsn()
                .as_deref(),
            Some("clickhouse://ch:8123/usage")
        );
    }

    #[test]
    fn usage_is_written_unless_it_is_disabled() {
        assert!(config(&[]).enabled());
        assert!(!config(&[("_APP_USAGE_STATS", "disabled")]).enabled());
    }
}
