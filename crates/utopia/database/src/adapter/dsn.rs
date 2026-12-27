//! Opening a storage [`Adapter`] from a database DSN (`mysql://`, `mariadb://`, `postgresql://`,
//! `mongodb://`, `sqlite://`).

use std::sync::Arc;
#[cfg(any(feature = "mariadb", feature = "postgres", feature = "mongo"))]
use std::time::Duration;

use utopia_dsn::Dsn;

use crate::adapter::Adapter;
#[cfg(feature = "mongo")]
use crate::adapter::mongo::{Mongo, from_client};
#[cfg(any(feature = "mariadb", feature = "postgres", feature = "sqlite"))]
use crate::adapter::sql::driver::Config as SqlConfig;
#[cfg(any(feature = "mariadb", feature = "postgres"))]
use crate::adapter::sql::driver::Driver;
#[cfg(any(feature = "mariadb", feature = "postgres", feature = "sqlite"))]
use crate::adapter::sql::{Engine, Sql};
use crate::error::{Error, Kind, Result};

/// A validated database DSN ready to open one or more [`Adapter`] connections.
#[derive(Clone, Debug)]
pub(crate) enum ParsedDsn {
    #[cfg(any(feature = "mariadb", feature = "postgres", feature = "sqlite"))]
    Sql { engine: Engine, config: SqlConfig, database: Option<String> },
    #[cfg(feature = "mongo")]
    Mongo { config: utopia_mongo::Config, database: Option<String> },
}

impl ParsedDsn {
    /// Parses and validates `dsn` without opening a network connection.
    ///
    /// Error messages never quote credentials from `dsn`.
    pub(crate) fn parse(dsn: &str) -> Result<Self> {
        let trimmed = dsn.trim();

        #[cfg(feature = "sqlite")]
        if trimmed == "sqlite::memory:" || trimmed == "sqlite://:memory:" {
            return Ok(Self::Sql { engine: Engine::Sqlite, config: SqlConfig::memory(), database: None });
        }
        #[cfg(not(feature = "sqlite"))]
        if trimmed == "sqlite::memory:" || trimmed == "sqlite://:memory:" {
            return Err(Error::new(Kind::InvalidArgument, "unsupported database scheme 'sqlite'"));
        }

        #[cfg(feature = "sqlite")]
        if trimmed.get(..9).is_some_and(|prefix| prefix.eq_ignore_ascii_case("sqlite://")) {
            let config = SqlConfig::from_url(trimmed)?;
            return Ok(Self::Sql { engine: Engine::Sqlite, config, database: None });
        }

        let parsed = Dsn::parse(trimmed)
            .map_err(|error| Error::new(Kind::InvalidArgument, format!("invalid database DSN: {error}")))?;
        let scheme = parsed.scheme().to_ascii_lowercase();
        #[cfg(any(feature = "mariadb", feature = "postgres", feature = "mongo"))]
        let database = {
            let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
            (!path.is_empty()).then_some(path)
        };

        match scheme.as_str() {
            #[cfg(feature = "mariadb")]
            "mariadb" | "mysql" => {
                let engine = if scheme == "mysql" { Engine::MySql } else { Engine::MariaDb };
                let config = build_sql_config(&parsed, Driver::Mysql, 3306, database.as_deref())?;
                Ok(Self::Sql { engine, config, database })
            }
            #[cfg(feature = "postgres")]
            "postgres" | "postgresql" | "pgsql" => {
                let config = build_sql_config(&parsed, Driver::Postgres, 5432, database.as_deref())?;
                Ok(Self::Sql { engine: Engine::Postgres, config, database })
            }
            #[cfg(feature = "mongo")]
            "mongodb" => {
                let config = build_mongo_config(&parsed, database.as_deref())?;
                Ok(Self::Mongo { config, database })
            }
            _ => Err(Error::new(Kind::InvalidArgument, format!("unsupported database scheme '{scheme}'"))),
        }
    }

    /// Database/schema name carried in the DSN path, if any.
    #[cfg(feature = "pool")]
    pub(crate) fn database(&self) -> Option<&str> {
        match self {
            #[cfg(any(feature = "mariadb", feature = "postgres", feature = "sqlite"))]
            Self::Sql { database, .. } => database.as_deref(),
            #[cfg(feature = "mongo")]
            Self::Mongo { database, .. } => database.as_deref(),
            #[cfg(not(any(feature = "mariadb", feature = "postgres", feature = "sqlite", feature = "mongo")))]
            _ => unreachable!(),
        }
    }

    /// Opens one [`Adapter`] connection with the DSN's database already selected.
    pub(crate) async fn connect(&self) -> Result<Arc<dyn Adapter>> {
        match self {
            #[cfg(any(feature = "mariadb", feature = "postgres", feature = "sqlite"))]
            Self::Sql { engine, config, database } => {
                let adapter = Sql::connect(*engine, config.clone()).await?;
                if let Some(db) = database {
                    adapter.set_database(db);
                }
                Ok(Arc::new(adapter))
            }
            #[cfg(feature = "mongo")]
            Self::Mongo { config, database } => {
                let client = utopia_mongo::Client::new(config.clone()).map_err(from_client)?;
                client.connect().await.map_err(from_client)?;
                let adapter = Mongo::new(Arc::new(client)).await?;
                if let Some(db) = database {
                    adapter.set_database(db);
                }
                Ok(Arc::new(adapter))
            }
            #[cfg(not(any(feature = "mariadb", feature = "postgres", feature = "sqlite", feature = "mongo")))]
            _ => unreachable!(),
        }
    }
}

/// Opens a single storage [`Adapter`] connection from `dsn`.
///
/// Supported schemes depend on the crate's enabled features:
/// - `mariadb://`, `mysql://` (`mariadb` / `mysql`; TLS via `mariadb-tls`)
/// - `postgres://`, `postgresql://`, `pgsql://` (`postgres`; TLS via `postgres-tls`)
/// - `mongodb://` (`mongo`)
/// - `sqlite://...`, `sqlite::memory:` (`sqlite`)
///
/// If the DSN path carries a database/schema name, [`Adapter::set_database`] is set to it before
/// returning. Query parameters `sslmode`, `tls`, `ssl`, `connectTimeout` (seconds), and MongoDB's
/// `authSource` / `connectTimeoutMS` are honored.
///
/// ```no_run
/// # async fn demo() -> utopia_database::Result<()> {
/// use std::sync::Arc;
/// use utopia_cache::Cache;
/// use utopia_database::{Database, adapter};
///
/// let adapter = adapter::connect("postgres://user:pass@localhost:5432/appwrite").await?;
/// let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
/// let db = Database::new(adapter, cache);
/// # let _ = db;
/// # Ok(()) }
/// ```
pub async fn connect(dsn: &str) -> Result<Arc<dyn Adapter>> {
    ParsedDsn::parse(dsn)?.connect().await
}

#[cfg(any(feature = "mariadb", feature = "postgres"))]
fn build_sql_config(parsed: &Dsn, driver: Driver, default_port: u16, database: Option<&str>) -> Result<SqlConfig> {
    let host = parsed.host();
    if host.is_empty() {
        return Err(Error::new(Kind::InvalidArgument, "database DSN is missing host"));
    }
    let port = parsed.port().unwrap_or(default_port);
    let mut cfg = match driver {
        Driver::Mysql => SqlConfig::mysql(host, port),
        Driver::Postgres => SqlConfig::postgres(host, port),
        Driver::Sqlite => unreachable!("build_sql_config only handles network SQL drivers"),
    };
    if let Some(user) = parsed.user() {
        let user = String::from_utf8_lossy(user);
        if !user.is_empty() {
            cfg = cfg.user(user.as_ref());
        }
    }
    if let Some(password) = parsed.password() {
        cfg = cfg.password(String::from_utf8_lossy(password).as_ref());
    }
    if let Some(db) = database {
        cfg = cfg.database(db);
    }
    if parse_tls(parsed)? {
        cfg = cfg.tls(true);
    }
    if let Some(timeout) = parse_connect_timeout(parsed) {
        cfg = cfg.timeout(timeout);
    }
    Ok(cfg)
}

#[cfg(feature = "mongo")]
fn build_mongo_config(parsed: &Dsn, database: Option<&str>) -> Result<utopia_mongo::Config> {
    let host = parsed.host();
    if host.is_empty() {
        return Err(Error::new(Kind::InvalidArgument, "database DSN is missing host"));
    }
    let port = i64::from(parsed.port().unwrap_or(27017));
    let user = parsed.user().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let password = parsed.password().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let mut cfg = utopia_mongo::Config::new(database.unwrap_or("admin"), host, port, user, password);
    cfg.tls = parse_tls(parsed)?;
    if let Some(auth_source) = param_str(parsed, "authSource").filter(|s| !s.is_empty()) {
        cfg.auth_source = Some(auth_source.to_owned());
    }
    if let Some(timeout) = parse_connect_timeout(parsed) {
        cfg.connect_timeout = Some(timeout.as_secs_f64());
    } else if let Some(ms) = param_str(parsed, "connectTimeoutMS").and_then(|s| s.parse::<f64>().ok())
        && ms.is_finite()
        && ms > 0.0
    {
        cfg.connect_timeout = Some(ms / 1000.0);
    }
    Ok(cfg)
}

#[cfg(any(feature = "mariadb", feature = "postgres", feature = "mongo"))]
fn param_str<'a>(parsed: &'a Dsn, key: &str) -> Option<&'a str> {
    let bytes = parsed.param(key).ok()??;
    std::str::from_utf8(bytes).ok().map(str::trim)
}

#[cfg(any(feature = "mariadb", feature = "postgres", feature = "mongo"))]
fn parse_tls(parsed: &Dsn) -> Result<bool> {
    if let Some(mode) = param_str(parsed, "sslmode") {
        return match mode.to_ascii_lowercase().as_str() {
            "disable" | "" => Ok(false),
            "require" | "verify-ca" | "verify-full" => Ok(true),
            other => Err(Error::new(Kind::InvalidArgument, format!("unsupported database sslmode '{other}'"))),
        };
    }
    for key in ["tls", "ssl"] {
        if let Some(raw) = param_str(parsed, key) {
            return match raw.to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Ok(true),
                "false" | "0" | "no" | "off" | "" => Ok(false),
                other => Err(Error::new(Kind::InvalidArgument, format!("invalid boolean '{other}' for '{key}'"))),
            };
        }
    }
    Ok(false)
}

#[cfg(any(feature = "mariadb", feature = "postgres", feature = "mongo"))]
fn parse_connect_timeout(parsed: &Dsn) -> Option<Duration> {
    let secs: f64 = param_str(parsed, "connectTimeout")?.parse().ok()?;
    if secs.is_finite() && secs > 0.0 { Duration::try_from_secs_f64(secs).ok() } else { None }
}

#[cfg(test)]
#[allow(irrefutable_let_patterns)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_and_unsupported_dsns_without_leaking_credentials() {
        let err = ParsedDsn::parse("redis://user:supersecret@localhost:6379/0").unwrap_err();
        assert_eq!(err.kind(), Kind::InvalidArgument);
        assert!(!err.message().contains("supersecret"), "error must not leak credentials: {}", err.message());

        let err = ParsedDsn::parse("not-a-dsn").unwrap_err();
        assert_eq!(err.kind(), Kind::InvalidArgument);

        let err = ParsedDsn::parse("12345678é://host/db").unwrap_err();
        assert_eq!(err.kind(), Kind::InvalidArgument);
    }

    #[cfg(feature = "postgres")]
    #[test]
    fn parses_postgres_dsn_with_credentials_tls_and_timeout() {
        let parsed =
            ParsedDsn::parse("postgresql://app:p%40ss@pg.internal:5433/appwrite?sslmode=require&connectTimeout=5")
                .unwrap();
        let ParsedDsn::Sql { engine, config, database } = parsed else { panic!("expected Sql") };
        assert_eq!(engine, Engine::Postgres);
        assert_eq!(config.host, "pg.internal");
        assert_eq!(config.port, Some(5433));
        assert_eq!(config.user.as_deref(), Some("app"));
        assert_eq!(config.password.as_deref(), Some("p@ss"));
        assert_eq!(database.as_deref(), Some("appwrite"));
        assert!(config.tls);
        assert_eq!(config.timeout, Duration::from_secs(5));

        for mode in ["prefer", "allow", "bogus"] {
            let bad_ssl = ParsedDsn::parse(&format!("postgresql://pg.internal/appwrite?sslmode={mode}")).unwrap_err();
            assert_eq!(bad_ssl.kind(), Kind::InvalidArgument, "sslmode={mode} must be rejected");
        }

        let no_host = ParsedDsn::parse("postgresql:///appwrite").unwrap_err();
        assert_eq!(no_host.kind(), Kind::InvalidArgument);
    }

    #[cfg(feature = "mariadb")]
    #[test]
    fn parses_mysql_and_mariadb_dsns() {
        let mysql = ParsedDsn::parse("mysql://root:secret@db.internal/appwrite?tls=true").unwrap();
        let ParsedDsn::Sql { engine, config, database } = mysql else { panic!("expected Sql") };
        assert_eq!(engine, Engine::MySql);
        assert_eq!(config.port, Some(3306));
        assert_eq!(database.as_deref(), Some("appwrite"));
        assert!(config.tls);

        let mariadb = ParsedDsn::parse("mariadb://db.internal:3307/appwrite?tls=false").unwrap();
        let ParsedDsn::Sql { engine, config, .. } = mariadb else { panic!("expected Sql") };
        assert_eq!(engine, Engine::MariaDb);
        assert_eq!(config.port, Some(3307));
        assert!(!config.tls);
    }

    #[cfg(feature = "mongo")]
    #[test]
    fn parses_mongodb_dsn_with_auth_source_and_timeout() {
        let mongo = ParsedDsn::parse(
            "mongodb://root:p%40ss@mongo.internal:27018/appwrite?authSource=custom&tls=true&connectTimeoutMS=2500",
        )
        .unwrap();
        let ParsedDsn::Mongo { config, database } = mongo else { panic!("expected Mongo") };
        assert_eq!(config.host, "mongo.internal");
        assert_eq!(config.port, 27018);
        assert_eq!(config.user, "root");
        assert_eq!(config.password, "p@ss");
        assert_eq!(config.auth_source.as_deref(), Some("custom"));
        assert_eq!(database.as_deref(), Some("appwrite"));
        assert!(config.tls);
        assert_eq!(config.connect_timeout, Some(2.5));
    }

    #[cfg(feature = "sqlite")]
    #[test]
    fn parses_sqlite_memory_dsn() {
        let parsed = ParsedDsn::parse("sqlite::memory:").unwrap();
        let ParsedDsn::Sql { engine, config, database } = parsed else { panic!("expected Sql") };
        assert_eq!(engine, Engine::Sqlite);
        assert_eq!(config.database.as_deref(), Some(":memory:"));
        assert_eq!(database, None);
    }

    #[cfg(all(feature = "pool", feature = "sqlite"))]
    #[utopia_async::test]
    async fn pool_connects_and_warms_from_sqlite_memory_dsn() {
        use crate::adapter::Connection;
        use crate::adapter::pool::{Pool, PoolOptions};

        let pool = Pool::connect("sqlite::memory:", PoolOptions::new("mem").size(2)).await.unwrap();
        assert!(pool.ping().await.unwrap());
        let handle = pool.handle();
        assert!(handle.ping().await.unwrap());
        assert!(Pool::from_dsn("redis://localhost:6379", PoolOptions::default()).is_err());
    }
}
