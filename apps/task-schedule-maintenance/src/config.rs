//! The scheduler's configuration: what it reads from the environment, as the PHP scheduler of an
//! install names it, and from the YAML file it is started with, if any.

use std::time::Duration;

use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// Everything the scheduler is configured with. The README's table lists each key.
#[derive(utopia_config::Config, Debug)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub deletes: Deletes,
    #[config]
    pub database: Database,
    #[config]
    pub lock: Lock,
    #[config]
    pub redis: Redis,
    /// Seconds in which every active project is maintained once: a day.
    #[key(env = "_APP_MAINTENANCE_INTERVAL", path = "maintenance.interval", Range::new(1, i64::MAX), default = 86_400)]
    pub active_period: i64,
    /// Seconds in which every inactive project is maintained once: a week.
    #[key(
        env = "_APP_MAINTENANCE_INACTIVE_INTERVAL",
        path = "maintenance.inactive_interval",
        Range::new(1, i64::MAX),
        default = 604_800
    )]
    pub period: i64,
    /// What every Rust process of an install is configured with: metrics, spans and error
    /// reporting.
    #[config]
    pub worker: appwrite_worker::Config,
}

/// The queue the due slots are published to.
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

/// The queue active projects' maintenance is published to.
#[derive(utopia_config::Config, Debug)]
pub struct Deletes {
    #[key(env = "_APP_DELETE_QUEUE_NAME", path = "deletes.name", Text::new(256), default = "v1-deletes")]
    pub name: String,
    /// The queue's `nats://` or `redis://` DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`.
    #[key(env = "_APP_CONNECTIONS_QUEUE_DELETES", path = "deletes.dsn")]
    pub dsn: Option<Secret<String>>,
}

/// The platform database, whose projects the active cohort is read from.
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

/// Where the scheduler's claims are kept.
#[derive(utopia_config::Config, Debug)]
pub struct Lock {
    /// The `redis://` DSN of the lock connection, bare or as `name=dsn`.
    #[key(env = "_APP_CONNECTIONS_LOCKS", path = "connections.locks")]
    pub dsn: Option<Secret<String>>,
}

impl Config {
    /// The region whose projects the published slots cover, and the one the claim is named after.
    pub fn region(&self) -> &str {
        self.worker.region.as_deref().filter(|region| !region.is_empty()).unwrap_or("default")
    }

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

    /// The Redis the claim lives in, the one the PHP schedulers' `lock` pool connects to: the last
    /// entry of `_APP_CONNECTIONS_LOCKS` whatever its name (PHP registers every entry as `lock`,
    /// so each replaces the one before), otherwise the `_APP_REDIS_*` server. A connect or a reply
    /// may take the DSN's `connectTimeout` and `readTimeout` seconds, as that pool reads them,
    /// otherwise `_APP_REDIS_TIMEOUT`.
    pub fn lock_redis(&self) -> Result<utopia_schedule::RedisConfig, String> {
        let dsn = match self.lock.dsn.as_ref().and_then(|list| utopia_dsn::list::last(list.expose())) {
            Some(dsn) => dsn.to_owned(),
            None => self.redis.dsn(),
        };
        let mut redis = utopia_schedule::RedisConfig::parse(&dsn).map_err(|error| error.to_string())?;
        let timeout = self.redis.timeout();
        redis.connect_timeout.get_or_insert(timeout);
        redis.response_timeout.get_or_insert(timeout);
        Ok(redis)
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
    /// Seconds a connect or a reply may take, unless the lock DSN sets its own. PHP reads it as a
    /// float, so fractions count.
    #[key(env = "_APP_REDIS_TIMEOUT", path = "redis.timeout", Text::new(32), default = "3")]
    pub timeout: String,
}

impl Redis {
    /// PHP's default `_APP_REDIS_TIMEOUT`, also used when the value is not a positive number.
    const TIMEOUT: Duration = Duration::from_secs(3);

    /// `_APP_REDIS_TIMEOUT` as a duration.
    fn timeout(&self) -> Duration {
        let seconds: Option<f64> = self.timeout.trim().parse().ok();
        seconds
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .filter(|timeout| !timeout.is_zero())
            .unwrap_or(Self::TIMEOUT)
    }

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
    use std::time::Duration;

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
        assert_eq!((config.active_period, config.period), (86_400, 604_800));
        assert_eq!(config.region(), "default");
        assert_eq!(config.queue_dsn().unwrap(), "redis://redis:6379");
        assert_eq!(config.deletes_dsn().unwrap(), "redis://redis:6379");
        assert_eq!(config.lock_redis().unwrap().url, "redis://redis:6379");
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
    fn redis_credentials_are_encoded_into_both_dsns() {
        let config = load([
            ("_APP_REDIS_HOST", "cache.internal"),
            ("_APP_REDIS_PORT", "6380"),
            ("_APP_REDIS_USER", "app"),
            ("_APP_REDIS_PASS", "p@ss:w/rd"),
        ]);

        assert_eq!(config.queue_dsn().unwrap(), "redis://app:p%40ss%3Aw%2Frd@cache.internal:6380");
        assert_eq!(config.lock_redis().unwrap().url, config.queue_dsn().unwrap());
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

    #[test]
    fn the_claim_lives_on_the_lock_connection_whatever_the_queue_is() {
        let config = load([
            ("_APP_CONNECTIONS_QUEUE", "queue=nats://nats:4222"),
            ("_APP_CONNECTIONS_LOCKS", "lock=redis://locks:6379"),
            ("_APP_REGION", "fra"),
        ]);

        assert_eq!(config.queue_dsn().unwrap(), "nats://nats:4222");
        assert_eq!(config.lock_redis().unwrap().url, "redis://locks:6379");
        assert_eq!(config.region(), "fra");
        let lock = |list: &str| load([("_APP_CONNECTIONS_LOCKS", list)]).lock_redis();
        assert_eq!(lock("redis://locks:6379").unwrap().url, "redis://locks:6379");
        assert_eq!(lock("lock=redis://first:6379,other=redis://last:6379").unwrap().url, "redis://last:6379");
        assert_eq!(lock("lock=redis-multiplexing://locks?persistent=1").unwrap().url, "redis://locks:6379");
        assert!(lock("lock=rediss://locks:6379").is_err());
    }

    #[test]
    fn a_period_under_a_second_is_refused() {
        for name in ["_APP_MAINTENANCE_INTERVAL", "_APP_MAINTENANCE_INACTIVE_INTERVAL"] {
            for period in ["0", "-5", "soon"] {
                let errors = Config::load(&[&Environment::from_iter([(name, period)])]);
                assert!(errors.unwrap_err().to_string().contains(name), "{name}={period}");
            }
        }
    }

    #[test]
    fn the_lock_timeouts_come_from_the_dsn_or_the_redis_timeout() {
        let timeouts = |config: &Config| {
            let redis = config.lock_redis().unwrap();
            (redis.connect_timeout.unwrap(), redis.response_timeout.unwrap())
        };

        let config = load([]);
        assert_eq!(timeouts(&config), (Duration::from_secs(3), Duration::from_secs(3)));

        let config = load([
            ("_APP_REDIS_TIMEOUT", "5"),
            ("_APP_CONNECTIONS_LOCKS", "lock=redis://locks:6379?readTimeout=0.5&connectTimeout=0"),
        ]);
        assert_eq!(timeouts(&config), (Duration::from_secs(5), Duration::from_millis(500)));

        let config = load([("_APP_REDIS_TIMEOUT", "0.5")]);
        assert_eq!(timeouts(&config), (Duration::from_millis(500), Duration::from_millis(500)));

        for value in ["soon", "0", "-1", "1e20", "inf", "nan"] {
            let config = load([("_APP_REDIS_TIMEOUT", value)]);
            assert_eq!(timeouts(&config), (Duration::from_secs(3), Duration::from_secs(3)), "{value}");
        }
    }
}
