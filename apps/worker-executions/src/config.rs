//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use php_std::encoding::rawurlencode;
use utopia_config::Secret;
use utopia_validators::{Float, Port, Range, Text};

/// Everything the worker is configured with. The README's table lists each key.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: Queue,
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
    /// Seconds from which an insert is slow, and its span is written.
    #[key(env = "_APP_SLOW_REQUEST_THRESHOLD_SECONDS", path = "slow", Float, default = 15.0)]
    pub slow: f64,
}

/// The queue the worker reads.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_EXECUTIONS_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-executions")]
    pub name: String,
    #[key(env = "_APP_CONNECTIONS_QUEUE_EXECUTIONS", path = "queue.dsn")]
    dsn: Option<Secret<String>>,
    #[config]
    redis: Redis,
}

impl Queue {
    /// The queue's `nats://` or `redis://` DSN. Without one, the Redis server the PHP workers
    /// of a self-hosted install read.
    pub fn dsn(&self) -> String {
        if let Some(dsn) = &self.dsn {
            return dsn.expose().clone();
        }
        let encode = |value: Option<&String>| rawurlencode(value.map(String::as_bytes).unwrap_or_default());
        let (user, pass) = (encode(self.redis.user.as_ref()), encode(self.redis.pass.as_ref().map(Secret::expose)));
        format!("redis://{user}:{pass}@{}:{}", self.redis.host, self.redis.port)
    }
}

/// The Redis server of a self-hosted install.
#[derive(utopia_config::Config, Debug)]
struct Redis {
    #[key(env = "_APP_REDIS_HOST", path = "queue.redis.host", Text::new(253), default = "redis")]
    host: String,
    #[key(env = "_APP_REDIS_PORT", path = "queue.redis.port", Port, default = 6379)]
    port: u16,
    #[key(env = "_APP_REDIS_USER", path = "queue.redis.user")]
    user: Option<String>,
    // No path: a password is not written in a file.
    #[key(env = "_APP_REDIS_PASS")]
    pass: Option<Secret<String>>,
}

/// The ClickHouse the snapshots are written to.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    #[key(env = ["_APP_CONNECTIONS_DB_EXECUTIONS", "_APP_CONNECTIONS_DB_USAGE"], path = "database.dsn")]
    dsn: Option<Secret<String>>,
    #[key(env = "_APP_USAGE_PASS", default = "appwrite")]
    pass: Secret<String>,
}

impl Database {
    /// The ClickHouse DSN, `http://user:password@host:port/database[?secure=true]`. Without
    /// one, the ClickHouse of a self-hosted install.
    pub fn dsn(&self) -> String {
        match &self.dsn {
            Some(dsn) => dsn.expose().clone(),
            None => {
                format!("http://appwrite:{}@clickhouse:8123/appwrite", rawurlencode(self.pass.expose().as_bytes()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment, File, Yaml};

    use super::*;

    fn environment<const N: usize>(variables: [(&str, &str); N]) -> Environment {
        Environment::from_iter(variables)
    }

    #[test]
    fn a_self_hosted_install_needs_no_configuration() {
        let config = Config::load(&[&environment([])]).unwrap();

        assert_eq!(config.queue.name, "v1-executions");
        assert_eq!(config.queue.dsn(), "redis://:@redis:6379");
        assert_eq!(config.database.dsn(), "http://appwrite:appwrite@clickhouse:8123/appwrite");
        assert_eq!((config.retention, config.slow), (1_209_600, 15.0));
        assert_eq!((config.metrics, config.hostname, config.region), (None, None, None));
    }

    #[test]
    fn redis_and_clickhouse_are_reached_with_the_install_credentials() {
        let config = Config::load(&[&environment([
            ("_APP_REDIS_HOST", "cache"),
            ("_APP_REDIS_PORT", "6380"),
            ("_APP_REDIS_USER", "worker"),
            ("_APP_REDIS_PASS", "p@ss/word"),
            ("_APP_USAGE_PASS", "s3cr:t"),
        ])])
        .unwrap();

        assert_eq!(config.queue.dsn(), "redis://worker:p%40ss%2Fword@cache:6380");
        assert_eq!(config.database.dsn(), "http://appwrite:s3cr%3At@clickhouse:8123/appwrite");
    }

    #[test]
    fn a_dsn_replaces_the_install_servers() {
        let config = Config::load(&[&environment([
            ("_APP_CONNECTIONS_QUEUE_EXECUTIONS", "nats://nats:4222"),
            ("_APP_CONNECTIONS_DB_USAGE", "http://usage@clickhouse:8123/usage"),
            ("_APP_REDIS_HOST", "cache"),
        ])])
        .unwrap();
        assert_eq!(config.queue.dsn(), "nats://nats:4222");
        assert_eq!(config.database.dsn(), "http://usage@clickhouse:8123/usage");

        let config = Config::load(&[&environment([
            ("_APP_CONNECTIONS_DB_EXECUTIONS", "http://executions@clickhouse:8123/executions"),
            ("_APP_CONNECTIONS_DB_USAGE", "http://usage@clickhouse:8123/usage"),
        ])])
        .unwrap();
        assert_eq!(config.database.dsn(), "http://executions@clickhouse:8123/executions");
    }

    #[test]
    fn a_value_that_is_not_valid_stops_the_worker() {
        let errors = Config::load(&[&environment([
            ("_APP_MAINTENANCE_RETENTION_EXECUTION", "two weeks"),
            ("_APP_REDIS_PORT", "0"),
            ("_APP_SLOW_REQUEST_THRESHOLD_SECONDS", "slow"),
        ])])
        .unwrap_err();

        assert_eq!(
            errors.to_string(),
            "Invalid configuration: _APP_REDIS_PORT (environment): Value must be a port between 1 and 65535; \
             _APP_MAINTENANCE_RETENTION_EXECUTION (environment): Value must be a valid range between 0 and \
             9,223,372,036,854,775,807; _APP_SLOW_REQUEST_THRESHOLD_SECONDS (environment): Value must be a valid float"
        );
    }

    #[test]
    fn the_environment_overrides_the_file() {
        let path = std::env::temp_dir().join(format!("worker-executions-{}.yaml", std::process::id()));
        let yaml = "queue:\n  name: v1-file\n  redis:\n    host: cache\n    port: 6380\ndatabase:\n  dsn: http://file@clickhouse:8123/file\n\
                    retention: 86400\ntelemetry:\n  metrics: http://otel:4318/v1/metrics\nregion: fra\nslow: 2.5\n";
        std::fs::write(&path, yaml).unwrap();

        let config = Config::load(&[
            &File::new(&path, Yaml),
            &environment([("_APP_REDIS_PORT", "6381"), ("_APP_REGION", "nyc")]),
        ]);
        std::fs::remove_file(&path).unwrap();
        let config = config.unwrap();

        assert_eq!(config.queue.name, "v1-file");
        assert_eq!(config.queue.dsn(), "redis://:@cache:6381");
        assert_eq!(config.database.dsn(), "http://file@clickhouse:8123/file");
        assert_eq!((config.retention, config.slow), (86_400, 2.5));
        assert_eq!(config.metrics.as_deref(), Some("http://otel:4318/v1/metrics"));
        assert_eq!(config.region.as_deref(), Some("nyc"));
    }

    #[test]
    fn passwords_are_not_printed() {
        let config = Config::load(&[&environment([
            ("_APP_REDIS_PASS", "hunter2"),
            ("_APP_USAGE_PASS", "hunter3"),
            ("_APP_CONNECTIONS_QUEUE_EXECUTIONS", "redis://user:hunter4@cache"),
            ("_APP_CONNECTIONS_DB_EXECUTIONS", "http://user:hunter5@clickhouse"),
        ])])
        .unwrap();

        assert!(!format!("{config:?}").contains("hunter"));
    }
}
