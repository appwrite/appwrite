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
    pub deletes: Deletes,
    #[config]
    pub database: Database,
    #[config]
    pub redis: Redis,
    /// What every Rust process of an install is configured with: metrics, spans and error
    /// reporting.
    #[config]
    pub worker: appwrite_worker::Config,
}

/// The queue the due slots are read from.
#[derive(utopia_config::Config, Debug)]
pub struct Queue {
    #[key(env = "_APP_MAINTENANCE_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-maintenance")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_MAINTENANCE", path = "queue.dsn")]
    pub dsn: Option<Secret<String>>,
    /// Shared queue connection list (`_APP_CONNECTIONS_QUEUE`, e.g. `queue=nats://...`).
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    pub fallback: Option<Secret<String>>,
}

/// The queue projects' maintenance is published to.
#[derive(utopia_config::Config, Debug)]
pub struct Deletes {
    #[key(env = "_APP_DELETE_QUEUE_NAME", path = "deletes.name", Text::new(256), default = "v1-deletes")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_DELETES", path = "deletes.dsn")]
    pub dsn: Option<Secret<String>>,
}

/// The platform database, whose projects are read.
#[derive(utopia_config::Config, Debug)]
pub struct Database {
    /// The platform database's DSN, bare or as `name=dsn`.
    #[key(env = "_APP_CONNECTIONS_DB_CONSOLE", path = "connections.console")]
    pub dsn: Option<Secret<String>>,
    /// The prefix of the platform's tables, unless it is the edition's.
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.namespace", default = "")]
    pub namespace: String,
    #[key(env = "_APP_DB_ADAPTER", path = "database.adapter", default = "postgresql")]
    pub adapter: String,
    #[key(env = "_APP_DB_HOST", path = "database.host", default = "postgresql")]
    pub host: String,
    #[key(env = "_APP_DB_PORT", path = "database.port", Range::new(1, 65535), default = 5432)]
    pub port: u64,
    #[key(env = "_APP_DB_USER", path = "database.user", default = "")]
    pub user: String,
    /// It has no place in a file.
    #[key(env = "_APP_DB_PASS", default = "")]
    pub pass: Secret<String>,
    #[key(env = "_APP_DB_SCHEMA", path = "database.schema", default = "appwrite")]
    pub schema: String,
}

impl Config {
    /// The maintenance queue's DSN.
    pub fn queue_dsn(&self) -> Result<String, String> {
        self.connection(self.queue.dsn.as_ref())
    }

    /// The deletes queue's DSN.
    pub fn deletes_dsn(&self) -> Result<String, String> {
        self.connection(self.deletes.dsn.as_ref())
    }

    /// A queue's DSN, as Appwrite Cloud resolves a publisher's: `own` (`_APP_CONNECTIONS_QUEUE_<QUEUE>`)
    /// when it holds a DSN, else the connection it names (`queue` when empty) in
    /// `_APP_CONNECTIONS_QUEUE`, otherwise the `_APP_REDIS_*` server. A name the list does not hold
    /// is an error, as it is in PHP: another connection would take the messages where no worker reads.
    fn connection(&self, own: Option<&Secret<String>>) -> Result<String, String> {
        let own = own.map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return Ok(own.to_owned());
        }
        let list = self.queue.fallback.as_ref().map_or("", |list| list.expose());
        if !own.is_empty() {
            return utopia_dsn::list::find(list, own)
                .map(str::to_owned)
                .ok_or_else(|| format!("queue connection '{own}' is not in _APP_CONNECTIONS_QUEUE"));
        }
        Ok(match utopia_dsn::list::named(list, "queue") {
            "" => self.redis.dsn(),
            dsn => dsn.to_owned(),
        })
    }

    /// The platform database's DSN: the last entry of `_APP_CONNECTIONS_DB_CONSOLE`, as PHP registers
    /// it, otherwise the `_APP_DB_*` server.
    pub fn database_dsn(&self) -> String {
        if let Some(dsn) = self.database.dsn.as_ref().and_then(|list| utopia_dsn::list::last(list.expose())) {
            return dsn.to_owned();
        }
        let Database { adapter, host, port, user, pass, schema, .. } = &self.database;
        format!("{}://{}{host}:{port}/{schema}", adapter.trim(), userinfo(user, pass.expose()))
    }

    /// The prefix of the platform's tables: Appwrite Cloud's differs from a self-hosted install's.
    pub fn namespace(&self) -> &str {
        match self.database.namespace.trim() {
            "" if self.worker.edition == "cloud" => "console15x",
            "" => "_console",
            namespace => namespace,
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
        if host.is_empty() {
            return String::new();
        }
        format!("redis://{}{host}:{}", userinfo(self.user.trim(), self.pass.expose()), self.port)
    }
}

/// The credentials of a DSN, up to and with the `@`. Nothing without any.
fn userinfo(user: &str, pass: &str) -> String {
    let encode = |value: &str| php_std::encoding::rawurlencode(value.as_bytes());
    match (user, pass) {
        ("", "") => String::new(),
        (user, "") => format!("{}@", encode(user)),
        (user, pass) => format!("{}:{}@", encode(user), encode(pass)),
    }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::Config;

    fn load<const N: usize>(environment: [(&str, &str); N]) -> Config {
        Config::load(&[&Environment::from_iter(environment)]).unwrap()
    }

    #[test]
    fn a_self_hosted_install_needs_no_settings() {
        let config = load([("", ""); 0]);

        assert_eq!(config.queue.name, "v1-maintenance");
        assert_eq!(config.deletes.name, "v1-deletes");
        assert_eq!(config.queue_dsn().unwrap(), "redis://redis:6379");
        assert_eq!(config.deletes_dsn().unwrap(), "redis://redis:6379");
        assert_eq!(config.database_dsn(), "postgresql://postgresql:5432/appwrite");
        assert_eq!(config.namespace(), "_console");
    }

    #[test]
    fn the_platform_database_is_the_last_console_connection_or_the_installs_server() {
        let own = load([
            ("_APP_DB_ADAPTER", "mariadb"),
            ("_APP_DB_HOST", "mariadb"),
            ("_APP_DB_PORT", "3306"),
            ("_APP_DB_USER", "user"),
            ("_APP_DB_PASS", "p@ss"),
        ]);
        assert_eq!(own.database_dsn(), "mariadb://user:p%40ss@mariadb:3306/appwrite");

        let list = "console=mysql://a:b@first:3306/appwrite,console=mysql://a:b@last:3306/appwrite";
        let named = load([("_APP_CONNECTIONS_DB_CONSOLE", list), ("_APP_EDITION", "cloud")]);
        assert_eq!(named.database_dsn(), "mysql://a:b@last:3306/appwrite");
        assert_eq!(named.namespace(), "console15x");

        let set = load([("_APP_DATABASE_PLATFORM_NAMESPACE", "_other"), ("_APP_EDITION", "cloud")]);
        assert_eq!(set.namespace(), "_other");
    }

    #[test]
    fn each_queue_has_its_own_connection() {
        let config = load([
            ("_APP_CONNECTIONS_QUEUE", "queue=redis://shared:6379,big=nats://big:4222"),
            ("_APP_CONNECTIONS_QUEUE_DELETES", "big"),
        ]);
        assert_eq!(config.queue_dsn().unwrap(), "redis://shared:6379");
        assert_eq!(config.deletes_dsn().unwrap(), "nats://big:4222");
    }

    #[test]
    fn redis_credentials_are_encoded_into_the_dsn() {
        let config = load([
            ("_APP_REDIS_HOST", "cache.internal"),
            ("_APP_REDIS_PORT", "6380"),
            ("_APP_REDIS_USER", "app"),
            ("_APP_REDIS_PASS", "p@ss:w/rd"),
        ]);

        assert_eq!(config.queue_dsn().unwrap(), "redis://app:p%40ss%3Aw%2Frd@cache.internal:6380");
    }

    #[test]
    fn the_queue_is_the_maintenance_connection_or_the_shared_one() {
        let list = "feed=redis://dragonfly:6379,queue=nats://nats:4222?backoff=30,120";
        let queue = |own: &str| {
            load([("_APP_CONNECTIONS_QUEUE", list), ("_APP_CONNECTIONS_QUEUE_MAINTENANCE", own)]).queue_dsn()
        };

        assert_eq!(queue("").unwrap(), "nats://nats:4222?backoff=30,120");
        assert_eq!(queue("feed").unwrap(), "redis://dragonfly:6379");
        assert_eq!(queue("maintenance=nats://nats:4222?replicas=3").unwrap(), "nats://nats:4222?replicas=3");
        let own = load([("_APP_CONNECTIONS_QUEUE_MAINTENANCE", "nats://nats:4222")]);
        assert_eq!(own.queue_dsn().unwrap(), "nats://nats:4222");
    }

    #[test]
    fn a_queue_connection_the_list_does_not_hold_is_an_error() {
        let named = |list: &str| {
            load([("_APP_CONNECTIONS_QUEUE", list), ("_APP_CONNECTIONS_QUEUE_MAINTENANCE", "maintenance")]).queue_dsn()
        };

        assert!(named("feed=redis://dragonfly:6379,queue=nats://nats:4222").unwrap_err().contains("'maintenance'"));
        assert!(named("").unwrap_err().contains("'maintenance'"));
    }
}
