//! Lists active projects from the platform console database (`<namespace>_projects`).
//!
//! Mirrors `Appwrite\Schedule\Source\Stats::projects()`: keyset-paginates over `_id` in pages
//! of 1000 (`WHERE region = ? AND accessedAt >= ? [AND _id > ?] ORDER BY _id ASC LIMIT 1000`),
//! reading only `_uid` and `_id` so no project subqueries or extra columns are touched.
//!
//! Supports all three Appwrite platform database backends: MySQL/MariaDB, PostgreSQL, and MongoDB.

use std::future::Future;
use std::time::Duration;

use futures_util::TryStreamExt;
use mongodb::bson::{Bson, DateTime as BsonDateTime, Document, doc};
use mongodb::options::{ClientOptions, ConnectionString};
use mysql_async::prelude::Queryable;
use mysql_async::{OptsBuilder as MysqlOpts, Pool as MysqlPool, PoolConstraints, PoolOpts, Value as MysqlValue};
use time::OffsetDateTime;
use tokio::sync::Mutex;
use tokio_postgres::config::SslMode;
use tokio_postgres::{Client as PgClient, NoTls};
use utopia_dsn::Dsn;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Stats::projects()`.
const PAGE_SIZE: usize = 1000;

/// Abstraction over project listing so [`crate::source::StatsSource`] is unit-testable without a DB.
pub trait ProjectLister: Send + Sync {
    /// Returns every project ID in `region` with `accessedAt >= accessed_since`, in `_id` order.
    fn list_active(
        &self,
        region: &str,
        accessed_since: OffsetDateTime,
    ) -> impl Future<Output = Result<Vec<String>, String>> + Send;
}

/// Platform database [`ProjectLister`] supporting MySQL/MariaDB, PostgreSQL, and MongoDB.
pub struct PlatformProjectLister {
    backend: Backend,
}

enum Backend {
    Mysql {
        pool: MysqlPool,
        first_page_sql: String,
        next_page_sql: String,
    },
    Postgres {
        cfg: Box<tokio_postgres::Config>,
        ssl_mode: PgSslMode,
        client: Mutex<Option<PgClient>>,
        first_page_sql: String,
        next_page_sql: String,
    },
    Mongo {
        db: mongodb::Database,
        collection: String,
    },
}

impl PlatformProjectLister {
    /// Parses `dsn` and prepares a project lister for `<platform_namespace>_projects`.
    pub async fn connect(dsn: &str, platform_namespace: &str) -> Result<Self, String> {
        let parsed = Dsn::parse(dsn).map_err(|error| format!("invalid console DB DSN: {error}"))?;
        let table = format!("{platform_namespace}_projects");

        match parsed.scheme() {
            "mysql" | "mariadb" => {
                let host = parsed.host();
                if host.is_empty() {
                    return Err("console DB DSN is missing a host".to_owned());
                }
                let port = parsed.port().unwrap_or(3306);
                let user = parsed
                    .user()
                    .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
                    .filter(|value| !value.is_empty());
                let pass = parsed.password().map(|bytes| String::from_utf8_lossy(bytes).into_owned());
                let database = {
                    let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
                    if path.is_empty() { DEFAULT_DATABASE.to_owned() } else { path }
                };

                let constraints = PoolConstraints::new(0, 4).expect("valid pool constraints");
                let pool_opts = PoolOpts::default()
                    .with_constraints(constraints)
                    .with_inactive_connection_ttl(Duration::from_secs(60));

                let opts = MysqlOpts::default()
                    .ip_or_hostname(host)
                    .tcp_port(port)
                    .user(user)
                    .pass(pass)
                    .db_name(Some(database.clone()))
                    .prefer_socket(false)
                    .stmt_cache_size(4)
                    .pool_opts(pool_opts);

                let qualified = format!("{}.{}", quote_mysql(&database), quote_mysql(&table));
                let first_page_sql = format!(
                    "SELECT `_uid`, `_id` FROM {qualified} WHERE `region` = ? AND `accessedAt` >= ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
                );
                let next_page_sql = format!(
                    "SELECT `_uid`, `_id` FROM {qualified} WHERE `region` = ? AND `accessedAt` >= ? AND `_id` > ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
                );

                Ok(Self { backend: Backend::Mysql { pool: MysqlPool::new(opts), first_page_sql, next_page_sql } })
            }
            "postgresql" | "postgres" | "pgsql" => {
                let host = parsed.host();
                if host.is_empty() {
                    return Err("console DB DSN is missing a host".to_owned());
                }
                let mut cfg = tokio_postgres::Config::new();
                cfg.host(host).port(parsed.port().unwrap_or(5432));
                if let Some(user) = parsed.user() {
                    let user = String::from_utf8_lossy(user);
                    if !user.is_empty() {
                        cfg.user(user.as_ref());
                    }
                }
                if let Some(pass) = parsed.password() {
                    cfg.password(pass);
                }
                let database = {
                    let path = String::from_utf8_lossy(parsed.path()).trim_matches('/').to_owned();
                    if path.is_empty() { DEFAULT_DATABASE.to_owned() } else { path }
                };
                cfg.dbname(&database);
                let ssl_mode = parse_pg_ssl_mode(&parsed)?;

                let quoted = quote_pg(&table);
                let first_page_sql = format!(
                    r#"SELECT "_uid"::text, "_id"::bigint FROM {quoted} WHERE "region" = $1 AND "accessedAt" >= $2::text::timestamp ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
                );
                let next_page_sql = format!(
                    r#"SELECT "_uid"::text, "_id"::bigint FROM {quoted} WHERE "region" = $1 AND "accessedAt" >= $2::text::timestamp AND "_id" > $3 ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
                );

                Ok(Self {
                    backend: Backend::Postgres {
                        cfg: Box::new(cfg),
                        ssl_mode,
                        client: Mutex::new(None),
                        first_page_sql,
                        next_page_sql,
                    },
                })
            }
            "mongodb" | "mongodb+srv" => {
                let mut connection =
                    ConnectionString::parse(dsn).map_err(|error| format!("invalid MongoDB DSN: {error}"))?;
                // PHP's Mongo client defaults authSource to admin even when the DSN names a database.
                if let Some(credential) = connection.credential.as_mut() {
                    credential.source.get_or_insert_with(|| "admin".into());
                }
                let options = ClientOptions::parse(connection)
                    .await
                    .map_err(|error| format!("MongoDB options error: {error}"))?;
                let client =
                    mongodb::Client::with_options(options).map_err(|error| format!("MongoDB client error: {error}"))?;
                let db = client.default_database().unwrap_or_else(|| client.database(DEFAULT_DATABASE));
                Ok(Self { backend: Backend::Mongo { db, collection: table } })
            }
            scheme => {
                Err(format!("invalid console DB scheme '{scheme}': expected mysql, mariadb, postgresql, or mongodb"))
            }
        }
    }
}

impl ProjectLister for PlatformProjectLister {
    async fn list_active(&self, region: &str, accessed_since: OffsetDateTime) -> Result<Vec<String>, String> {
        match &self.backend {
            Backend::Mysql { pool, first_page_sql, next_page_sql } => {
                list_mysql(pool, first_page_sql, next_page_sql, region, accessed_since).await
            }
            Backend::Postgres { cfg, ssl_mode, client, first_page_sql, next_page_sql } => {
                list_postgres(cfg, *ssl_mode, client, first_page_sql, next_page_sql, region, accessed_since).await
            }
            Backend::Mongo { db, collection } => list_mongo(db, collection, region, accessed_since).await,
        }
    }
}

async fn list_mysql(
    pool: &MysqlPool,
    first_page_sql: &str,
    next_page_sql: &str,
    region: &str,
    accessed_since: OffsetDateTime,
) -> Result<Vec<String>, String> {
    let mut conn = pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
    let since_text = format_sql_datetime(accessed_since);

    let mut ids = Vec::new();
    let mut cursor: Option<i64> = None;

    loop {
        let rows: Vec<(String, MysqlValue)> = match cursor {
            None => conn
                .exec(first_page_sql, (region, &since_text))
                .await
                .map_err(|error| format!("console DB query failed: {error}"))?,
            Some(last_id) => conn
                .exec(next_page_sql, (region, &since_text, last_id))
                .await
                .map_err(|error| format!("console DB query failed: {error}"))?,
        };

        let count = rows.len();
        for (uid, id_val) in rows {
            cursor = Some(parse_mysql_sequence(&id_val)?);
            if !uid.is_empty() {
                ids.push(uid);
            }
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(ids)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PgSslMode {
    Disable,
    Allow,
    Prefer,
    Require,
}

fn parse_pg_ssl_mode(dsn: &Dsn) -> Result<PgSslMode, String> {
    let mut mode = None;
    for pair in dsn.query().unwrap_or_default().split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().to_ascii_lowercase();
        match key.as_str() {
            "sslmode" => {
                mode = Some(match value.as_str() {
                    "disable" => PgSslMode::Disable,
                    "allow" => PgSslMode::Allow,
                    "prefer" => PgSslMode::Prefer,
                    "require" | "verify-ca" | "verify-full" => PgSslMode::Require,
                    other => return Err(format!("unsupported PostgreSQL sslmode '{other}'")),
                });
            }
            "ssl" | "tls" if mode.is_none() => match value.as_str() {
                "true" | "1" | "yes" | "require" => mode = Some(PgSslMode::Require),
                "false" | "0" | "no" | "disable" => mode = Some(PgSslMode::Disable),
                _ => {}
            },
            _ => {}
        }
    }
    Ok(mode.unwrap_or(PgSslMode::Prefer))
}

async fn connect_postgres_plain(cfg: &tokio_postgres::Config) -> Result<PgClient, String> {
    let mut plain = cfg.clone();
    plain.ssl_mode(SslMode::Disable);
    let (client, connection) =
        plain.connect(NoTls).await.map_err(|err| format!("postgres connect: {}", pg_err(&err)))?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

async fn connect_postgres_tls(cfg: &tokio_postgres::Config, ssl_mode: SslMode) -> Result<PgClient, String> {
    let mut tls_cfg = cfg.clone();
    tls_cfg.ssl_mode(ssl_mode);
    let (client, connection) = Box::pin(tls_cfg.connect(pg_tls::MakeRustlsConnect::new()))
        .await
        .map_err(|err| format!("postgres tls connect: {}", pg_err(&err)))?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

async fn connect_postgres(cfg: &tokio_postgres::Config, ssl_mode: PgSslMode) -> Result<PgClient, String> {
    let client = match ssl_mode {
        PgSslMode::Disable => connect_postgres_plain(cfg).await?,
        PgSslMode::Allow => match connect_postgres_plain(cfg).await {
            Ok(client) => client,
            Err(_) => connect_postgres_tls(cfg, SslMode::Require).await?,
        },
        PgSslMode::Prefer => connect_postgres_tls(cfg, SslMode::Prefer).await?,
        PgSslMode::Require => connect_postgres_tls(cfg, SslMode::Require).await?,
    };
    if let Some(schema) = cfg.get_dbname().filter(|name| !name.is_empty()) {
        let escaped = quote_pg(schema);
        client
            .batch_execute(&format!("SET search_path TO {escaped}, public"))
            .await
            .map_err(|err| format!("postgres set search_path: {}", pg_err(&err)))?;
    }
    Ok(client)
}

mod pg_tls {
    use std::future::Future;
    use std::io::{self, IoSlice};
    use std::pin::Pin;
    use std::sync::{Arc, OnceLock};
    use std::task::{Context, Poll};

    use rustls::pki_types::ServerName;
    use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
    use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};

    fn client_config() -> Arc<rustls::ClientConfig> {
        static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
        Arc::clone(CONFIG.get_or_init(|| {
            // rustls 0.23.48 deprecated the ring provider (no post-quantum key exchange). Keep ring until the workspace chooses a post-quantum provider.
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("ring supports TLS 1.2 and 1.3")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(config)
        }))
    }

    pub(super) struct MakeRustlsConnect {
        config: Arc<rustls::ClientConfig>,
    }

    impl MakeRustlsConnect {
        pub(super) fn new() -> Self {
            Self { config: client_config() }
        }
    }

    impl<S> MakeTlsConnect<S> for MakeRustlsConnect
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        type Stream = RustlsStream<S>;
        type TlsConnect = RustlsConnect;
        type Error = rustls::pki_types::InvalidDnsNameError;

        fn make_tls_connect(&mut self, domain: &str) -> Result<Self::TlsConnect, Self::Error> {
            let server_name = ServerName::try_from(domain.to_owned())?;
            Ok(RustlsConnect { connector: tokio_rustls::TlsConnector::from(Arc::clone(&self.config)), server_name })
        }
    }

    pub(super) struct RustlsConnect {
        connector: tokio_rustls::TlsConnector,
        server_name: ServerName<'static>,
    }

    impl<S> TlsConnect<S> for RustlsConnect
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        type Stream = RustlsStream<S>;
        type Error = io::Error;
        type Future = Pin<Box<dyn Future<Output = io::Result<RustlsStream<S>>> + Send>>;

        fn connect(self, stream: S) -> Self::Future {
            Box::pin(async move {
                let stream = self.connector.connect(self.server_name, stream).await?;
                Ok(RustlsStream(stream))
            })
        }
    }

    pub(super) struct RustlsStream<S>(tokio_rustls::client::TlsStream<S>);

    impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for RustlsStream<S> {
        fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_read(cx, buf)
        }
    }

    impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for RustlsStream<S> {
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.0).poll_write(cx, buf)
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_flush(cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.0).poll_shutdown(cx)
        }

        fn is_write_vectored(&self) -> bool {
            self.0.is_write_vectored()
        }

        fn poll_write_vectored(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            bufs: &[IoSlice<'_>],
        ) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.0).poll_write_vectored(cx, bufs)
        }
    }

    impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream for RustlsStream<S> {
        fn channel_binding(&self) -> ChannelBinding {
            ChannelBinding::none()
        }
    }
}

async fn list_postgres(
    cfg: &tokio_postgres::Config,
    ssl_mode: PgSslMode,
    slot: &Mutex<Option<PgClient>>,
    first_page_sql: &str,
    next_page_sql: &str,
    region: &str,
    accessed_since: OffsetDateTime,
) -> Result<Vec<String>, String> {
    let mut guard = slot.lock().await;
    if guard.as_ref().is_none_or(PgClient::is_closed) {
        *guard = Some(connect_postgres(cfg, ssl_mode).await?);
    }
    let client = guard.as_ref().expect("postgres client connected");
    let since_text = format_sql_datetime(accessed_since);

    let mut ids = Vec::new();
    let mut cursor: Option<i64> = None;

    loop {
        let rows = match cursor {
            None => client.query(first_page_sql, &[&region, &since_text]).await,
            Some(last_id) => client.query(next_page_sql, &[&region, &since_text, &last_id]).await,
        };
        let rows = match rows {
            Ok(rows) => rows,
            Err(err) => {
                // Drop potentially broken connection so the next sync reconnects cleanly.
                *guard = None;
                return Err(format!("console DB query failed: {}", pg_err(&err)));
            }
        };

        let count = rows.len();
        for row in rows {
            let uid: String = row.get(0);
            let seq: i64 = row.get(1);
            cursor = Some(seq);
            if !uid.is_empty() {
                ids.push(uid);
            }
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(ids)
}

async fn list_mongo(
    db: &mongodb::Database,
    collection_name: &str,
    region: &str,
    accessed_since: OffsetDateTime,
) -> Result<Vec<String>, String> {
    let collection = db.collection::<Document>(collection_name);
    let since_ms = accessed_since.unix_timestamp() * 1_000 + i64::from(accessed_since.millisecond());
    let since_bson = BsonDateTime::from_millis(since_ms);

    let mut ids = Vec::new();
    let mut cursor: Option<Bson> = None;

    loop {
        let mut filter = doc! {
            "region": region,
            "accessedAt": { "$gte": since_bson },
        };
        if let Some(last_id) = &cursor {
            filter.insert("_id", doc! { "$gt": last_id.clone() });
        }

        let mut stream = collection
            .find(filter)
            .sort(doc! { "_id": 1 })
            .projection(doc! { "_uid": 1, "_id": 1 })
            .limit(PAGE_SIZE as i64)
            .await
            .map_err(|error| format!("console MongoDB query failed: {error}"))?;

        let mut count = 0usize;
        while let Some(doc) =
            stream.try_next().await.map_err(|error| format!("console MongoDB cursor failed: {error}"))?
        {
            count += 1;
            if let Some(id) = doc.get("_id") {
                cursor = Some(id.clone());
            }
            if let Ok(uid) = doc.get_str("_uid")
                && !uid.is_empty()
            {
                ids.push(uid.to_owned());
            }
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(ids)
}

fn quote_mysql(identifier: &str) -> String {
    format!("`{}`", identifier.replace('`', "``"))
}

fn quote_pg(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn pg_err(err: &tokio_postgres::Error) -> String {
    match err.as_db_error() {
        Some(db) => format!("{err}: {} (SQLSTATE {})", db.message(), db.code().code()),
        None => err.to_string(),
    }
}

/// Formats `moment` in UTC as `YYYY-MM-DD HH:MM:SS.000`, matching `Utopia\Database\DateTime::format()`.
pub fn format_sql_datetime(moment: OffsetDateTime) -> String {
    let utc = moment.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond(),
    )
}

fn parse_mysql_sequence(value: &MysqlValue) -> Result<i64, String> {
    match value {
        MysqlValue::Int(v) => Ok(*v),
        MysqlValue::UInt(v) => i64::try_from(*v).map_err(|_| format!("_id overflows i64: {v}")),
        MysqlValue::Bytes(bytes) => {
            let text = std::str::from_utf8(bytes).map_err(|error| format!("invalid UTF-8 in _id: {error}"))?;
            text.trim().parse::<i64>().map_err(|error| format!("invalid integer in _id '{text}': {error}"))
        }
        other => Err(format!("unexpected MySQL value for _id: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;
    use utopia_dsn::Dsn;

    use super::{PgSslMode, PlatformProjectLister, format_sql_datetime, parse_pg_ssl_mode};

    #[test]
    fn formats_utc_datetime_like_utopia_database() {
        let moment = OffsetDateTime::from_unix_timestamp_nanos(1_765_480_800_123_000_000).unwrap();
        assert_eq!(format_sql_datetime(moment), "2025-12-11 19:20:00.123");
    }

    #[test]
    fn parses_postgres_ssl_mode_query_params() {
        assert_eq!(
            parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite").unwrap()).unwrap(),
            PgSslMode::Prefer
        );
        assert_eq!(
            parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite?sslmode=disable").unwrap()).unwrap(),
            PgSslMode::Disable
        );
        assert_eq!(
            parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite?sslmode=allow").unwrap()).unwrap(),
            PgSslMode::Allow
        );
        assert_eq!(
            parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite?sslmode=require").unwrap()).unwrap(),
            PgSslMode::Require
        );
        assert_eq!(
            parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite?sslmode=verify-full").unwrap()).unwrap(),
            PgSslMode::Require
        );
        assert_eq!(
            parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite?ssl=true").unwrap()).unwrap(),
            PgSslMode::Require
        );
        assert!(parse_pg_ssl_mode(&Dsn::parse("postgresql://u:p@db:5432/appwrite?sslmode=bogus").unwrap()).is_err());
    }

    #[tokio::test]
    async fn accepts_mysql_mariadb_and_postgres_schemes_and_rejects_unknown() {
        assert!(PlatformProjectLister::connect("mysql://user:pass@localhost:3306/appwrite", "_console").await.is_ok());
        assert!(
            PlatformProjectLister::connect("mariadb://user:pass@localhost:3306/appwrite", "_console").await.is_ok()
        );
        assert!(
            PlatformProjectLister::connect(
                "postgresql://user:pass@localhost:5432/appwrite?sslmode=require",
                "_console"
            )
            .await
            .is_ok()
        );
        assert!(PlatformProjectLister::connect("sqlite:///tmp/test.db", "_console").await.is_err());
    }
}
