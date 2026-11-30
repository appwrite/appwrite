//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use utopia_config::Secret;
use utopia_validators::{Float, Range, Text};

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
    /// The queue's `nats://` or `redis://` DSN: the Redis of a self-hosted install.
    #[key(env = "_APP_CONNECTIONS_QUEUE_EXECUTIONS", path = "queue.dsn", default = "redis://redis:6379")]
    pub dsn: Secret<String>,
}

/// The ClickHouse the snapshots are written to.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// The ClickHouse DSN, `http://user:password@host:port/database[?secure=true]`: the
    /// ClickHouse of a self-hosted install.
    #[key(
        env = ["_APP_CONNECTIONS_DB_EXECUTIONS", "_APP_CONNECTIONS_DB_USAGE"],
        path = "database.dsn",
        default = "http://appwrite:appwrite@clickhouse:8123/appwrite"
    )]
    pub dsn: Secret<String>,
}
