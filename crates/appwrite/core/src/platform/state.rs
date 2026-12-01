//! Process-wide state: pools, caches, publishers and static data.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use utopia_cache::Cache;
use utopia_cache::redis::aio::ConnectionManager;
use utopia_database::Adapter;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config as DriverConfig;
use utopia_database::adapter::sql::{Engine, Sql};

use super::Hooks;
use super::pwned::Pwned;
use crate::config::{Config, DatabaseDsn};
use crate::database::project::ProjectStore;
use crate::database::{Connections, Databases};
use crate::geo::Geo;
use crate::locale::Translations;

/// Shared state, created once at startup.
pub struct State {
    pub config: Config,
    pub databases: Databases,
    pub projects: ProjectStore,
    pub cache: Arc<Cache>,
    /// Publishes onto the Redis queues PHP workers consume.
    pub publisher: crate::queue::Publisher,
    /// Redis pub/sub for realtime fan-out (`PUBLISH realtime`).
    pub pubsub: ConnectionManager,
    pub lock: crate::locking::Locking,
    /// Redis for the abuse limits (PHP's `abuse` pool).
    pub abuse: ConnectionManager,
    pub translations: Translations,
    pub dictionary: HashSet<String>,
    pub geo: Geo,
    pub pwned: Pwned,
    pub hooks: Arc<dyn Hooks>,
    /// The hostnames whose certificate this process has seen to, or found
    /// it need not (PHP's `certifiedDomains` table).
    pub certified: std::sync::Mutex<HashSet<String>>,
}

pub type BootError = Box<dyn std::error::Error + Send + Sync>;

impl State {
    /// Connects to Redis and the databases and loads static data.
    pub async fn new(config: Config, hooks: Arc<dyn Hooks>) -> Result<Self, BootError> {
        // Redis: a few multiplexed connections shared by cache, queues and locks.
        let client = utopia_cache::redis::Client::open(config.redis.url())?;
        let mut redis = Vec::with_capacity(config.redis_connections.max(1));
        for _ in 0..config.redis_connections.max(1) {
            redis.push(ConnectionManager::new(client.clone()).await?);
        }
        // PHP's codec (app/init/registers.php): entries PHP shares are igbinary.
        // Rust-only entries use the native codec (`Cache::save_native`).
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::Redis::with_codec(
            redis[0].clone(),
            utopia_cache::Igbinary,
        ))));
        let pubsub = redis[redis.len() - 1].clone();
        let publisher = crate::queue::Publisher::new(pubsub.clone());
        let lock = crate::locking::Locking::new(redis[0].clone());
        let abuse = redis[0].clone();

        // Database pools, de-duplicated by server so that `console` and
        // `database_db_main` share connections on single-server installs.
        let mut by_server: HashMap<String, Connections> = HashMap::new();
        let mut pools: HashMap<String, Connections> = HashMap::new();
        let mut console: Option<Connections> = None;
        for dsn in &config.databases {
            let engine = engine_of(&dsn.scheme).ok_or_else(|| {
                format!(
                    "database '{}' uses '{}'; the Rust API supports mariadb, mysql and postgresql",
                    dsn.name, dsn.scheme
                )
            })?;
            // The scheme too: a pool keeps the engine it was made with.
            let server = format!("{}://{}:{}/{}@{}", dsn.scheme, dsn.host, dsn.port, dsn.database, dsn.user);
            let connections = match by_server.get(&server) {
                Some(c) => c.clone(),
                None => {
                    let c = connect(dsn, engine, config.db_pool_size).await?;
                    by_server.insert(server, c.clone());
                    c
                }
            };
            if console.is_none() {
                console = Some(connections.clone());
            }
            pools.insert(format!("database_{}", dsn.name), connections);
        }
        let console = console.ok_or("no database configured")?;
        pools.insert("console".to_owned(), console);

        // The email domain lists are embedded in utopia-emails: parse them
        // now rather than on the first request that needs them.
        let _ = utopia_emails::Lists::global();
        let translations = Translations::load(&config.asset("app/config/locale/translations")).await;
        let dictionary = crate::validators::load_dictionary(&config.asset("app/assets/security/10k-common-passwords"));
        let geo = Geo::new(config.geo_endpoint.clone(), config.geo_secret.clone());
        let pwned = Pwned::from_dsn(&config.pwned_dsn, !config.development)?;

        Ok(Self {
            databases: Databases::new(pools, cache.clone(), config.shared_tables.clone(), config.statement_timeout),
            projects: ProjectStore::new(&config.region),
            cache,
            publisher,
            pubsub,
            lock,
            abuse,
            translations,
            dictionary,
            geo,
            pwned,
            hooks,
            certified: std::sync::Mutex::default(),
            config,
        })
    }
}

/// The SQL engine of a database DSN's scheme, as `app/init/registers.php` picks the adapter:
/// `mariadb` and `mysql` (MariaDB's adapter with MySQL's differences) and `postgresql`.
fn engine_of(scheme: &str) -> Option<Engine> {
    match scheme {
        "mariadb" => Some(Engine::MariaDb),
        "mysql" => Some(Engine::MySql),
        "postgresql" | "postgres" => Some(Engine::Postgres),
        _ => None,
    }
}

/// How a database pool's connections reach `dsn`: the server, credentials and database
/// `app/init/registers.php` opens its PDO connections with (utf8mb4 on MariaDB and MySQL, a
/// 3-second connect timeout), as the drivers' own config.
fn driver_config(dsn: &DatabaseDsn, engine: Engine) -> DriverConfig {
    let config = match engine {
        Engine::MariaDb | Engine::MySql => DriverConfig::mysql(&dsn.host, dsn.port),
        _ => DriverConfig::postgres(&dsn.host, dsn.port),
    };
    config.user(&dsn.user).password(&dsn.password).database(&dsn.database)
}

/// A pool of `size` connections to `dsn` (opened as they are needed), as
/// `app/init/registers.php` builds a `database` pool: the engine's adapter over
/// [`driver_config`], on the DSN's database. Waits up to 30 seconds for the server,
/// then answers ahead what every connection answers alike ([`Pool::warm`]).
async fn connect(dsn: &DatabaseDsn, engine: Engine, size: usize) -> Result<Connections, BootError> {
    let config = driver_config(dsn, engine);
    let database = dsn.database.clone();
    let pool = utopia_pools::Pool::new(
        utopia_pools::Channel::new(),
        &format!("database_{}", dsn.name),
        size.max(1),
        move || {
            let (config, database) = (config.clone(), database.clone());
            async move {
                let adapter = Sql::connect(engine, config).await?;
                adapter.set_database(&database);
                Ok::<_, utopia_database::Error>(Pooled::new(adapter))
            }
        },
        10.0,
    )?;
    let mut attempt = 0;
    loop {
        match Pool::new(pool.clone()).warm().await {
            Ok(()) => break,
            Err(e) if attempt < 30 => {
                tracing::warn!(error = %e, database = dsn.name, "waiting for the database");
                attempt += 1;
                utopia_async::sleep(Duration::from_secs(1)).await;
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(Connections { pool })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dsn(scheme: &str, port: u16) -> DatabaseDsn {
        DatabaseDsn {
            name: "db_main".to_owned(),
            scheme: scheme.to_owned(),
            host: "db".to_owned(),
            port,
            user: "user".to_owned(),
            password: "password".to_owned(),
            database: "appwrite".to_owned(),
        }
    }

    #[test]
    fn each_scheme_opens_the_adapter_and_server_php_opens() {
        assert!(matches!(engine_of("mariadb"), Some(Engine::MariaDb)));
        assert!(matches!(engine_of("mysql"), Some(Engine::MySql)));
        assert!(matches!(engine_of("postgresql"), Some(Engine::Postgres)));
        assert!(matches!(engine_of("postgres"), Some(Engine::Postgres)));
        assert!(engine_of("mongodb").is_none());

        let mariadb = driver_config(&dsn("mariadb", 3306), Engine::MariaDb);
        assert_eq!(mariadb, DriverConfig::mysql("db", 3306).user("user").password("password").database("appwrite"));
        assert_eq!(mariadb.timeout, Duration::from_secs(3));
        assert_eq!(
            driver_config(&dsn("mysql", 3307), Engine::MySql),
            DriverConfig::mysql("db", 3307).user("user").password("password").database("appwrite")
        );
        assert_eq!(
            driver_config(&dsn("postgresql", 5432), Engine::Postgres),
            DriverConfig::postgres("db", 5432).user("user").password("password").database("appwrite")
        );
    }
}
