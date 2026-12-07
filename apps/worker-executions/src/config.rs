//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// Everything the worker is configured with. The README's table lists each key.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub redis: Redis,
    #[config]
    pub database: Database,
    /// Seconds a snapshot is kept: 14 days.
    #[key(
        env = "_APP_MAINTENANCE_RETENTION_EXECUTION",
        path = "retention",
        Range::new(0, i64::MAX),
        default = 1_209_600
    )]
    pub retention: i64,
    /// Where utopia-queue's metrics are exported. Without it they are not.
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

/// The queue the worker reads.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_EXECUTIONS_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-executions")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN. Without it, the Redis of a self-hosted install.
    #[key(env = "_APP_CONNECTIONS_QUEUE_EXECUTIONS", path = "queue.dsn")]
    pub dsn: Option<Secret<String>>,
}

impl Config {
    /// `_APP_CONNECTIONS_QUEUE_EXECUTIONS`, else the `_APP_REDIS_*` server the API publishes to.
    pub fn queue_dsn(&self) -> String {
        match &self.queue.dsn {
            Some(dsn) if !dsn.expose().trim().is_empty() => dsn.expose().trim().to_owned(),
            _ => self.redis.dsn(),
        }
    }
}

/// The Redis server of a self-hosted install (`_APP_REDIS_*`).
#[derive(utopia_config::Config, Debug)]
pub struct Redis {
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", default = "redis")]
    pub host: String,
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Range::new(1, 65535), default = 6379)]
    pub port: u64,
    #[key(env = "_APP_REDIS_USER", path = "redis.user", default = "")]
    pub user: String,
    /// It has no place in a file.
    #[key(env = "_APP_REDIS_PASS", default = "")]
    pub pass: Secret<String>,
}

impl Redis {
    /// The `redis://` URL, credentials percent-encoded so reserved characters stay in them.
    pub fn dsn(&self) -> String {
        let host = self.host.trim();
        let encode = |value: &str| php_std::encoding::rawurlencode(value.as_bytes());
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

/// The ClickHouse the snapshots are written to.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// The ClickHouse DSN, `http://user:password@host:port/database[?secure=true]`. Required:
    /// a default would hold a password every install shares.
    #[key(env = ["_APP_CONNECTIONS_DB_EXECUTIONS", "_APP_CONNECTIONS_DB_USAGE"], path = "database.dsn")]
    pub dsn: Secret<String>,
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::Config;

    #[test]
    fn the_database_dsn_is_required() {
        let errors = Config::load(&[&Environment::from_iter([("", ""); 0])]).unwrap_err();

        assert!(errors.to_string().contains("_APP_CONNECTIONS_DB_EXECUTIONS"), "{errors}");
    }

    #[test]
    fn the_database_dsn_falls_back_to_the_usage_dsn() {
        let dsn = "http://appwrite:secret@clickhouse:8123/appwrite";
        let config = Config::load(&[&Environment::from_iter([("_APP_CONNECTIONS_DB_USAGE", dsn)])]).unwrap();

        assert_eq!(config.database.dsn.expose(), dsn);
        assert_eq!(config.edition, "self-hosted");
        assert_eq!(config.queue_dsn(), "redis://redis:6379");

        let redis = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_USAGE", dsn),
            ("_APP_REDIS_HOST", "cache.internal"),
            ("_APP_REDIS_PORT", "6380"),
            ("_APP_REDIS_USER", "app"),
            ("_APP_REDIS_PASS", "p@ss:w/rd"),
        ])])
        .unwrap();
        assert_eq!(redis.queue_dsn(), "redis://app:p%40ss%3Aw%2Frd@cache.internal:6380");

        let explicit = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_USAGE", dsn),
            ("_APP_REDIS_HOST", "cache.internal"),
            ("_APP_CONNECTIONS_QUEUE_EXECUTIONS", "nats://nats:4222"),
        ])])
        .unwrap();
        assert_eq!(explicit.queue_dsn(), "nats://nats:4222");
    }

    #[test]
    fn the_edition_sets_the_metrics_namespace() {
        let dsn = "http://appwrite:secret@clickhouse:8123/appwrite";
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_EXECUTIONS", dsn),
            ("_APP_EDITION", "cloud"),
        ])])
        .unwrap();

        assert_eq!(config.edition, "cloud");
    }
}
