//! The worker's configuration: what it reads from the environment, as the PHP workers of an
//! install name it, and from the YAML file it is started with, if any.

use std::collections::HashMap;

use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// Everything the worker is configured with. The README's table lists each key.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    /// `disabled` turns Errors off: the worker then waits to be stopped and reads nothing.
    #[key(env = "_APP_ERRORS", path = "errors", default = "enabled")]
    pub errors: String,
    #[config]
    pub queue: Queue,
    #[config]
    pub redis: Redis,
    #[config]
    pub clickhouse: ClickHouse,
    #[config]
    pub database: Database,
    /// Where the source maps uploaded to releases are kept.
    #[config]
    pub storage: Storage,
    /// Days an event is kept; 0 keeps it forever.
    #[key(env = "_APP_MAINTENANCE_RETENTION_ERRORS", path = "retention", Range::new(0, 65535), default = 30)]
    pub retention: u64,
    /// What every worker is configured with: metrics, spans and error reporting.
    #[config]
    pub worker: appwrite_worker::Config,
}

/// The queue the worker reads.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_ERRORS_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-errors")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_ERRORS", path = "queue.dsn")]
    pub dsn: Option<Secret<String>>,
    /// Shared queue connection list (`_APP_CONNECTIONS_QUEUE`, e.g. `queue=nats://...`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    pub fallback: Option<Secret<String>>,
}

/// The Redis server of a self-hosted install (`_APP_REDIS_*`), and the cache.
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
    #[key(env = "_APP_CONNECTIONS_CACHE", path = "cache.dsn")]
    pub cache_dsn: Option<Secret<String>>,
    /// Cache key prefix (defaults to `v2:` when `_APP_EDITION=cloud`, else empty).
    #[key(env = "_APP_CACHE_NAMESPACE", path = "cache.namespace")]
    pub cache_namespace: Option<String>,
    /// The shared cache's writer (`utopia_cache::AnyCodec::named`): igbinary when unset.
    #[key(env = "_APP_CACHE_CODEC", path = "cache.codec")]
    pub cache_codec: Option<String>,
}

/// The ClickHouse the events are written to.
#[derive(utopia_config::Config, Debug)]
pub struct ClickHouse {
    /// `http://user:password@host:port/database[?secure=true]`. Required: a default would hold a
    /// password every install shares.
    #[key(
        env = ["_APP_CONNECTIONS_DB_ERRORS", "_APP_CONNECTIONS_DB_EXECUTIONS", "_APP_CONNECTIONS_DB_USAGE"],
        path = "clickhouse.dsn"
    )]
    pub dsn: Secret<String>,
}

/// Storage backend settings mirroring `getDevice()` in `app/init/resources.php`.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Storage {
    #[key(env = "_APP_STORAGE_DEVICE", path = "storage.device", default = "local")]
    pub device: String,
    #[key(env = "_APP_CONNECTIONS_STORAGE", path = "storage.dsn")]
    pub connection: Option<Secret<String>>,
    /// The device of Errors artifacts, when it is not the one every other file is on.
    #[key(env = "_APP_CONNECTIONS_STORAGE_ERRORS", path = "storage.errors.dsn")]
    pub errors: Option<Secret<String>>,
    #[key(env = "_APP_STORAGE_S3_ACCESS_KEY", path = "storage.s3.access_key", default = "")]
    pub s3_access_key: String,
    #[key(env = "_APP_STORAGE_S3_SECRET", default = "")]
    pub s3_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_S3_REGION", path = "storage.s3.region", default = "")]
    pub s3_region: String,
    #[key(env = "_APP_STORAGE_S3_BUCKET", path = "storage.s3.bucket", default = "")]
    pub s3_bucket: String,
    #[key(env = "_APP_STORAGE_S3_ENDPOINT", path = "storage.s3.endpoint", default = "")]
    pub s3_endpoint: String,
    #[key(env = "_APP_STORAGE_S3_PATH_STYLE", path = "storage.s3.path_style", default = "")]
    pub s3_path_style: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_ACCESS_KEY", path = "storage.do_spaces.access_key", default = "")]
    pub do_spaces_access_key: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_SECRET", default = "")]
    pub do_spaces_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_DO_SPACES_REGION", path = "storage.do_spaces.region", default = "")]
    pub do_spaces_region: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_BUCKET", path = "storage.do_spaces.bucket", default = "")]
    pub do_spaces_bucket: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_ACCESS_KEY", path = "storage.backblaze.access_key", default = "")]
    pub backblaze_access_key: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_SECRET", default = "")]
    pub backblaze_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_BACKBLAZE_REGION", path = "storage.backblaze.region", default = "")]
    pub backblaze_region: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_BUCKET", path = "storage.backblaze.bucket", default = "")]
    pub backblaze_bucket: String,
    #[key(env = "_APP_STORAGE_LINODE_ACCESS_KEY", path = "storage.linode.access_key", default = "")]
    pub linode_access_key: String,
    #[key(env = "_APP_STORAGE_LINODE_SECRET", default = "")]
    pub linode_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_LINODE_REGION", path = "storage.linode.region", default = "")]
    pub linode_region: String,
    #[key(env = "_APP_STORAGE_LINODE_BUCKET", path = "storage.linode.bucket", default = "")]
    pub linode_bucket: String,
    #[key(env = "_APP_STORAGE_WASABI_ACCESS_KEY", path = "storage.wasabi.access_key", default = "")]
    pub wasabi_access_key: String,
    #[key(env = "_APP_STORAGE_WASABI_SECRET", default = "")]
    pub wasabi_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_WASABI_REGION", path = "storage.wasabi.region", default = "")]
    pub wasabi_region: String,
    #[key(env = "_APP_STORAGE_WASABI_BUCKET", path = "storage.wasabi.bucket", default = "")]
    pub wasabi_bucket: String,
}

/// The platform (console) and project databases, where issues and releases are kept.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// Named or direct console DB DSN (`_APP_CONNECTIONS_DB_CONSOLE`, e.g. `console=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "database.console_dsn")]
    pub console_dsn: Option<Secret<String>>,
    /// Comma-separated project shard DSNs (`_APP_CONNECTIONS_DB_PROJECT`, e.g. `shard1=mysql://...,shard2=mysql://...`).
    #[key(env = "_APP_CONNECTIONS_DB_PROJECT", path = "database.project_dsn")]
    pub project_dsn: Option<Secret<String>>,
    /// Comma-separated pool names that use shared tables (`_APP_DATABASE_SHARED_TABLES`).
    #[key(env = "_APP_DATABASE_SHARED_TABLES", path = "database.shared_tables", default = "")]
    pub shared_tables: String,
    /// Shard migration map (`_APP_DATABASE_MIGRATION_MAPPING`, `old=new,...`).
    #[key(env = "_APP_DATABASE_MIGRATION_MAPPING", path = "database.migration_mapping", default = "")]
    pub migration_mapping: String,
    #[key(env = "_APP_DB_ADAPTER", path = "database.adapter", default = "")]
    pub adapter: String,
    #[key(env = "_APP_DB_HOST", path = "database.host", default = "postgresql")]
    pub host: String,
    #[key(env = "_APP_DB_PORT", path = "database.port", Range::new(1, 65535), default = 5432)]
    pub port: u64,
    #[key(env = "_APP_DB_USER", path = "database.user", default = "")]
    pub user: String,
    #[key(env = "_APP_DB_PASS", default = "")]
    pub pass: Secret<String>,
    #[key(env = "_APP_DB_SCHEMA", path = "database.schema", default = "appwrite")]
    pub schema: String,
    /// Platform database table prefix (defaults to `console15x` when `_APP_EDITION=cloud`, else `_console`).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,
}

/// One configured project shard (`pool_name` e.g. `database_db_main` → `dsn`).
#[derive(Debug, Clone)]
pub struct ShardDsn {
    pub name: String,
    pub dsn: String,
}

impl Config {
    pub fn enabled(&self) -> bool {
        self.errors.trim() != "disabled"
    }

    /// Queue DSN, as PHP resolves a worker's: `_APP_CONNECTIONS_QUEUE_ERRORS` when it holds a DSN,
    /// else the connection it names (`queue` when empty) in `_APP_CONNECTIONS_QUEUE`, otherwise
    /// the `_APP_REDIS_*` server the API publishes to.
    pub fn queue_dsn(&self) -> String {
        let own = self.queue.dsn.as_ref().map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return own.to_owned();
        }
        let name = if own.is_empty() { "queue" } else { own };
        match self.queue.fallback.as_ref().map_or("", |list| utopia_dsn::list::named(list.expose(), name)) {
            "" => self.redis_dsn(),
            dsn => dsn.to_owned(),
        }
    }

    /// The cache's Redis (`_APP_CONNECTIONS_CACHE`, else `_APP_REDIS_*`); `None` for `none://`.
    pub fn cache_dsn(&self) -> Option<String> {
        if let Some(raw) = &self.redis.cache_dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = utopia_dsn::list::unnamed(first);
            if dsn.is_empty() || dsn.starts_with("none://") {
                return None;
            }
            return Some(normalize_redis_url(dsn));
        }
        Some(self.redis_dsn()).filter(|dsn| !dsn.is_empty())
    }

    /// The `redis://` URL of `_APP_REDIS_*`, credentials percent-encoded so reserved characters
    /// stay in them.
    fn redis_dsn(&self) -> String {
        let host = self.redis.host.trim();
        if host.is_empty() {
            return String::new();
        }
        let encode = |value: &str| php_std::encoding::rawurlencode(value.as_bytes());
        let user = self.redis.user.trim();
        let pass = self.redis.pass.expose();
        let port = self.redis.port;
        match (user.is_empty(), pass.is_empty()) {
            (true, true) => format!("redis://{host}:{port}"),
            (true, false) => format!("redis://:{}@{host}:{port}", encode(pass)),
            (false, true) => format!("redis://{}@{host}:{port}", encode(user)),
            (false, false) => format!("redis://{}:{}@{host}:{port}", encode(user), encode(pass)),
        }
    }

    /// The platform (console) DSN (`_APP_CONNECTIONS_DB_CONSOLE` → `_APP_DB_*`).
    pub fn platform_db_dsn(&self) -> String {
        if let Some(raw) = &self.database.console_dsn {
            let first = raw.expose().split(',').next().unwrap_or("").trim();
            let dsn = utopia_dsn::list::unnamed(first);
            if dsn.contains("://") {
                return dsn.to_owned();
            }
        }
        self.fallback_db_dsn()
    }

    /// Every project shard (`_APP_CONNECTIONS_DB_PROJECT` → `database_db_main` on `_APP_DB_*`).
    pub fn project_db_dsns(&self) -> Vec<ShardDsn> {
        let mut out = Vec::new();
        if let Some(raw) = &self.database.project_dsn {
            for entry in raw.expose().split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (name, dsn) = match entry.split_once('=') {
                    Some((n, d)) if !n.contains("://") => (n.trim(), d.trim()),
                    _ => ("db_main", entry),
                };
                if dsn.contains("://") {
                    out.push(ShardDsn { name: pool_name(name), dsn: dsn.to_owned() });
                }
            }
        }
        if out.is_empty() {
            out.push(ShardDsn { name: "database_db_main".to_owned(), dsn: self.fallback_db_dsn() });
        }
        out
    }

    fn fallback_db_dsn(&self) -> String {
        let scheme = match self.database.adapter.trim().to_ascii_lowercase().as_str() {
            "mariadb" | "mysql" => "mysql",
            "postgresql" | "postgres" | "pgsql" => "postgresql",
            "mongodb" | "mongo" => "mongodb",
            _ => {
                let host = self.database.host.to_ascii_lowercase();
                if host.contains("mariadb") || host.contains("mysql") || self.database.port == 3306 {
                    "mysql"
                } else if host.contains("mongo") || self.database.port == 27017 {
                    "mongodb"
                } else {
                    "postgresql"
                }
            }
        };
        let encode = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
        let user = self.database.user.trim();
        let pass = self.database.pass.expose();
        let auth = match (user.is_empty(), pass.is_empty()) {
            (true, true) => String::new(),
            (true, false) => format!(":{}@", encode(pass)),
            (false, true) => format!("{}@", encode(user)),
            (false, false) => format!("{}:{}@", encode(user), encode(pass)),
        };
        let schema = self.database.schema.trim().trim_start_matches('/');
        format!("{scheme}://{auth}{}:{}/{schema}", self.database.host.trim(), self.database.port)
    }

    pub fn is_cloud(&self) -> bool {
        self.worker.edition.eq_ignore_ascii_case("cloud")
    }

    /// `_APP_DATABASE_PLATFORM_NAMESPACE`, else `console15x` on Cloud and `_console` on CE.
    pub fn platform_namespace(&self) -> String {
        match self.database.platform_namespace.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "0") {
            Some(namespace) => namespace.to_owned(),
            None if self.is_cloud() => "console15x".to_owned(),
            None => "_console".to_owned(),
        }
    }

    /// `_APP_CACHE_NAMESPACE`, else `v2:` on Cloud, as `Appwrite\Cloud\Database\Factory` keys it.
    pub fn cache_namespace(&self) -> String {
        match self.redis.cache_namespace.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "0") {
            Some(namespace) => namespace.to_owned(),
            None if self.is_cloud() => "v2:".to_owned(),
            None => String::new(),
        }
    }

    pub fn default_schema(&self) -> String {
        let schema = self.database.schema.trim();
        if schema.is_empty() { "appwrite".to_owned() } else { schema.to_owned() }
    }

    pub fn shared_tables(&self) -> Vec<String> {
        self.database.shared_tables.split(',').map(str::trim).filter(|s| !s.is_empty()).map(pool_name).collect()
    }

    pub fn migration_mapping(&self) -> HashMap<String, String> {
        self.database
            .migration_mapping
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .filter(|(from, to)| !from.trim().is_empty() && !to.trim().is_empty())
            .map(|(from, to)| (pool_name(from.trim()), pool_name(to.trim())))
            .collect()
    }
}

fn pool_name(name: &str) -> String {
    if name.starts_with("database_") { name.to_owned() } else { format!("database_{name}") }
}

/// PHP's Redis DSNs (`redis-multiplexing://`, and its PHP-only timeouts) as the `redis` crate
/// reads them.
fn normalize_redis_url(raw: &str) -> String {
    let stripped = match raw.split_once("-multiplexing://") {
        Some((scheme, rest)) if scheme == "redis" || scheme == "rediss" => format!("{scheme}://{rest}"),
        _ => raw.to_owned(),
    };
    let Some((base, query)) = stripped.split_once('?') else {
        return stripped;
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("").trim();
            !key.is_empty() && !matches!(key, "readTimeout" | "connectTimeout" | "timeout")
        })
        .collect();
    if kept.is_empty() { base.to_owned() } else { format!("{base}?{}", kept.join("&")) }
}

/// The schema a SQL DSN's path names, else `fallback`.
pub fn dsn_schema(dsn: &str, fallback: &str) -> String {
    if let Ok(parsed) = utopia_dsn::Dsn::parse(dsn) {
        let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
        if !path.is_empty() {
            return path;
        }
    }
    if fallback.is_empty() { "appwrite".to_owned() } else { fallback.to_owned() }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::Config;

    const DSN: &str = "http://appwrite:secret@clickhouse:8123/appwrite";

    #[test]
    fn the_clickhouse_dsn_is_required() {
        let errors = Config::load(&[&Environment::from_iter([("", ""); 0])]).unwrap_err();

        assert!(errors.to_string().contains("_APP_CONNECTIONS_DB_ERRORS"), "{errors}");
    }

    #[test]
    fn the_clickhouse_dsn_falls_back_to_executions_then_usage() {
        let load = |vars: &[(&str, &str)]| Config::load(&[&Environment::from_iter(vars.iter().copied())]).unwrap();

        let usage = load(&[("_APP_CONNECTIONS_DB_USAGE", DSN)]);
        assert_eq!(usage.clickhouse.dsn.expose(), DSN);
        assert_eq!(usage.retention, 30);
        assert!(usage.enabled());
        assert_eq!(usage.queue.name, "v1-errors");
        assert_eq!(usage.queue_dsn(), "redis://redis:6379");

        let executions =
            load(&[("_APP_CONNECTIONS_DB_USAGE", "http://u@usage:8123/a"), ("_APP_CONNECTIONS_DB_EXECUTIONS", DSN)]);
        assert_eq!(executions.clickhouse.dsn.expose(), DSN);

        let own = load(&[
            ("_APP_CONNECTIONS_DB_EXECUTIONS", "http://u@executions:8123/a"),
            ("_APP_CONNECTIONS_DB_ERRORS", DSN),
        ]);
        assert_eq!(own.clickhouse.dsn.expose(), DSN);
    }

    #[test]
    fn the_queue_is_named_and_found_like_the_other_workers() {
        let list = "feed=redis://dragonfly:6379,queue=nats://nats:4222?backoff=30,120";
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_USAGE", DSN),
            ("_APP_CONNECTIONS_QUEUE", list),
            ("_APP_CONNECTIONS_QUEUE_ERRORS", "feed"),
            ("_APP_ERRORS_QUEUE_NAME", "v1-errors-canary"),
            ("_APP_ERRORS", "disabled"),
            ("_APP_MAINTENANCE_RETENTION_ERRORS", "90"),
        ])])
        .unwrap();

        assert_eq!(config.queue_dsn(), "redis://dragonfly:6379");
        assert_eq!(config.queue.name, "v1-errors-canary");
        assert!(!config.enabled());
        assert_eq!(config.retention, 90);
    }

    #[test]
    fn project_shards_resolve_like_the_server() {
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_USAGE", DSN),
            ("_APP_EDITION", "cloud"),
            (
                "_APP_CONNECTIONS_DB_PROJECT",
                "fra1_1=mysql://u:p@db1:3306/appwrite,fra1_2=mysql://u:p@db2:3306/appwrite",
            ),
            ("_APP_DATABASE_SHARED_TABLES", "database_fra1_2"),
            ("_APP_DATABASE_MIGRATION_MAPPING", "fra1_1=fra1_2"),
            ("_APP_CONNECTIONS_CACHE", "redis-multiplexing://cache:6379?readTimeout=0.1"),
        ])])
        .unwrap();

        let shards = config.project_db_dsns();
        assert_eq!(
            shards.iter().map(|shard| shard.name.as_str()).collect::<Vec<_>>(),
            ["database_fra1_1", "database_fra1_2"]
        );
        assert_eq!(config.shared_tables(), ["database_fra1_2"]);
        assert_eq!(config.migration_mapping()["database_fra1_1"], "database_fra1_2");
        assert_eq!((config.platform_namespace(), config.cache_namespace()), ("console15x".into(), "v2:".into()));
        assert_eq!(config.cache_dsn().as_deref(), Some("redis://cache:6379"));

        let ce = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_USAGE", DSN),
            ("_APP_DB_HOST", "mariadb"),
            ("_APP_DB_PORT", "3306"),
            ("_APP_DB_USER", "user"),
            ("_APP_DB_PASS", "p@ss"),
        ])])
        .unwrap();
        assert_eq!(ce.platform_db_dsn(), "mysql://user:p%40ss@mariadb:3306/appwrite");
        assert_eq!(ce.project_db_dsns()[0].name, "database_db_main");
        assert_eq!((ce.platform_namespace(), ce.cache_namespace()), ("_console".into(), String::new()));
    }
}
