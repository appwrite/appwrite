//! Platform schedule storage (`<namespace>_schedules`) matching `Appwrite\Schedule\Source\Database`
//! and `Appwrite\Alert\Escalations::retry()`.
//!
//! Supports MySQL/MariaDB, PostgreSQL, and MongoDB (gated by Cargo features, all enabled by default).

use std::future::Future;
use std::time::Duration;

#[cfg(feature = "mongodb")]
use futures_util::TryStreamExt;
#[cfg(feature = "mongodb")]
use mongodb::bson::{Bson, DateTime as BsonDateTime, Document, doc};
#[cfg(feature = "mongodb")]
use mongodb::options::{ClientOptions, ConnectionString};
#[cfg(feature = "mysql")]
use mysql_async::prelude::Queryable;
#[cfg(feature = "mysql")]
use mysql_async::{
    OptsBuilder as MysqlOpts, Pool as MysqlPool, PoolConstraints, PoolOpts, Row as MysqlRow, Value as MysqlValue,
};
use time::OffsetDateTime;
#[cfg(feature = "mysql")]
use time::{Date, Month, PrimitiveDateTime, Time, UtcOffset};
#[cfg(feature = "postgres")]
use tokio::sync::Mutex;
#[cfg(feature = "postgres")]
use tokio_postgres::config::SslMode;
#[cfg(feature = "postgres")]
use tokio_postgres::{Client as PgClient, NoTls};
use utopia_dsn::Dsn;

use crate::datetime::{format_db, format_tz, parse_datetime};
use crate::source::RESOURCE_TYPE_ESCALATION;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Database::rows()`.
const PAGE_SIZE: usize = 10_000;
/// Delay before re-firing an escalation step whose enqueue failed (`Escalations::RETRY`).
const ESCALATION_RETRY_DELAY: Duration = Duration::from_secs(10);

/// One row read from `<platform_namespace>_schedules`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRow {
    /// Internal auto-increment sequence (`_id` / `$sequence`), used as `utopia_schedule::Row::id`.
    pub sequence: String,
    /// Document ID (`_uid` / `$id`), used as the key in `IntervalResolver`.
    pub id: String,
    /// Schedule kind (`monitor` or `escalation`).
    pub resource_type: String,
    /// Target monitor ID or alert ID (`resourceId`).
    pub resource_id: String,
    /// Target monitor or alert internal sequence (`resourceInternalId`).
    pub resource_internal_id: String,
    /// Owning project ID (`projectId`, empty when the monitor has no project).
    pub project_id: String,
    /// Owning project internal sequence (`projectInternalId`, empty when the monitor has no project).
    pub project_internal_id: String,
    /// Escalation due timestamp string (`schedule`, empty for monitors).
    pub schedule: String,
    /// Whether the schedule is active.
    pub active: bool,
    /// Formatted UTC `resourceUpdatedAt` timestamp (`FORMAT_TZ`, empty if NULL).
    pub resource_updated_at: String,
}

/// Abstract platform schedule store so source and dispatch logic are unit-testable without a DB.
pub trait ScheduleStore: Send + Sync {
    /// Lists every active schedule row in `region` for `resource_type`, ordered by `_id ASC`.
    fn list_active(
        &self,
        region: &str,
        resource_type: &str,
    ) -> impl Future<Output = Result<Vec<ScheduleRow>, String>> + Send;

    /// Lists every schedule row in `region` for `resource_type` with `resourceUpdatedAt >= since`
    /// (including inactive rows so deactivations propagate), ordered by `_id ASC`.
    fn list_since(
        &self,
        region: &str,
        resource_type: &str,
        since: OffsetDateTime,
    ) -> impl Future<Output = Result<Vec<ScheduleRow>, String>> + Send;

    /// Re-arms an active escalation schedule 10 seconds from `now` after a failed enqueue,
    /// matching `Appwrite\Alert\Escalations::retry()`.
    fn retry_escalation(
        &self,
        region: &str,
        alert_id: &str,
        now: OffsetDateTime,
    ) -> impl Future<Output = Result<(), String>> + Send;
}

/// Platform database [`ScheduleStore`] supporting MySQL/MariaDB, PostgreSQL, and MongoDB.
pub struct PlatformScheduleStore {
    backend: Backend,
}

enum Backend {
    #[cfg(feature = "mysql")]
    Mysql {
        pool: MysqlPool,
        database: String,
        active_first_sql: String,
        active_next_sql: String,
        since_first_sql: String,
        since_next_sql: String,
        find_escalation_sql: String,
        update_escalation_sql: String,
    },
    #[cfg(feature = "postgres")]
    Postgres {
        cfg: Box<tokio_postgres::Config>,
        ssl_mode: PgSslMode,
        client: Mutex<Option<PgClient>>,
        active_first_sql: String,
        active_next_sql: String,
        since_first_sql: String,
        since_next_sql: String,
        find_escalation_sql: String,
        update_escalation_sql: String,
    },
    #[cfg(feature = "mongodb")]
    Mongo { db: mongodb::Database, collection: String },
}

impl PlatformScheduleStore {
    /// Parses `dsn` and prepares a schedule store for `<platform_namespace>_schedules`.
    pub async fn connect(dsn: &str, platform_namespace: &str) -> Result<Self, String> {
        let parsed = Dsn::parse(dsn).map_err(|error| format!("invalid console DB DSN: {error}"))?;
        let table = format!("{platform_namespace}_schedules");

        match parsed.scheme() {
            #[cfg(feature = "mysql")]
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
                    .stmt_cache_size(8)
                    .pool_opts(pool_opts);

                let qualified = format!("{}.{}", quote_mysql(&database), quote_mysql(&table));
                let cols = "`_id`, `_uid`, `resourceId`, `resourceInternalId`, `projectId`, `projectInternalId`, `schedule`, `active`, `resourceUpdatedAt`";
                let active_first_sql = format!(
                    "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `active` = 1 ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
                );
                let active_next_sql = format!(
                    "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `active` = 1 AND `_id` > ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
                );
                let since_first_sql = format!(
                    "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `resourceUpdatedAt` >= ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
                );
                let since_next_sql = format!(
                    "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `resourceUpdatedAt` >= ? AND `_id` > ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
                );
                let find_escalation_sql = format!(
                    "SELECT `_id`, `active` FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `resourceId` = ? LIMIT 1"
                );
                let update_escalation_sql = format!(
                    "UPDATE {qualified} SET `schedule` = ?, `resourceUpdatedAt` = ?, `_updatedAt` = ? WHERE `_id` = ?"
                );

                Ok(Self {
                    backend: Backend::Mysql {
                        pool: MysqlPool::new(opts),
                        database,
                        active_first_sql,
                        active_next_sql,
                        since_first_sql,
                        since_next_sql,
                        find_escalation_sql,
                        update_escalation_sql,
                    },
                })
            }
            #[cfg(feature = "postgres")]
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
                let cols = concat!(
                    r#""_id"::bigint, "_uid"::text, COALESCE("resourceId"::text, ''), COALESCE("resourceInternalId"::text, ''), "#,
                    r#"COALESCE("projectId"::text, ''), COALESCE("projectInternalId"::text, ''), COALESCE("schedule"::text, ''), "#,
                    r#"COALESCE("active", false), COALESCE("resourceUpdatedAt"::text, '')"#,
                );
                let active_first_sql = format!(
                    r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "active" = TRUE ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
                );
                let active_next_sql = format!(
                    r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "active" = TRUE AND "_id" > $3 ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
                );
                let since_first_sql = format!(
                    r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "resourceUpdatedAt" >= $3::text::timestamp ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
                );
                let since_next_sql = format!(
                    r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "resourceUpdatedAt" >= $3::text::timestamp AND "_id" > $4 ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
                );
                let find_escalation_sql = format!(
                    r#"SELECT "_id"::bigint, COALESCE("active", false) FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "resourceId" = $3 LIMIT 1"#
                );
                let update_escalation_sql = format!(
                    r#"UPDATE {quoted} SET "schedule" = $1, "resourceUpdatedAt" = $2::text::timestamp, "_updatedAt" = $3::text::timestamp WHERE "_id" = $4"#
                );

                Ok(Self {
                    backend: Backend::Postgres {
                        cfg: Box::new(cfg),
                        ssl_mode,
                        client: Mutex::new(None),
                        active_first_sql,
                        active_next_sql,
                        since_first_sql,
                        since_next_sql,
                        find_escalation_sql,
                        update_escalation_sql,
                    },
                })
            }
            #[cfg(feature = "mongodb")]
            "mongodb" | "mongodb+srv" => {
                let mut connection =
                    ConnectionString::parse(dsn).map_err(|error| format!("invalid MongoDB DSN: {error}"))?;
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
            scheme => Err(format!("unsupported console DB scheme '{scheme}'")),
        }
    }

    /// Returns the shared MySQL connection pool when backed by MySQL/MariaDB.
    #[cfg(feature = "mysql")]
    pub fn mysql_pool(&self) -> Option<&MysqlPool> {
        match &self.backend {
            Backend::Mysql { pool, .. } => Some(pool),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }

    /// Returns the MySQL database name when backed by MySQL/MariaDB.
    #[cfg(feature = "mysql")]
    pub fn mysql_database(&self) -> Option<&str> {
        match &self.backend {
            Backend::Mysql { database, .. } => Some(database.as_str()),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }
}

impl ScheduleStore for PlatformScheduleStore {
    async fn list_active(&self, region: &str, resource_type: &str) -> Result<Vec<ScheduleRow>, String> {
        match &self.backend {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, active_first_sql, active_next_sql, .. } => {
                list_mysql(pool, active_first_sql, active_next_sql, region, resource_type, None).await
            }
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client, active_first_sql, active_next_sql, .. } => {
                list_postgres(cfg, *ssl_mode, client, active_first_sql, active_next_sql, region, resource_type, None)
                    .await
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db, collection } => list_mongo(db, collection, region, resource_type, None).await,
        }
    }

    async fn list_since(
        &self,
        region: &str,
        resource_type: &str,
        since: OffsetDateTime,
    ) -> Result<Vec<ScheduleRow>, String> {
        match &self.backend {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, since_first_sql, since_next_sql, .. } => {
                list_mysql(pool, since_first_sql, since_next_sql, region, resource_type, Some(since)).await
            }
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client, since_first_sql, since_next_sql, .. } => {
                list_postgres(
                    cfg,
                    *ssl_mode,
                    client,
                    since_first_sql,
                    since_next_sql,
                    region,
                    resource_type,
                    Some(since),
                )
                .await
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db, collection } => list_mongo(db, collection, region, resource_type, Some(since)).await,
        }
    }

    async fn retry_escalation(&self, region: &str, alert_id: &str, now: OffsetDateTime) -> Result<(), String> {
        let retry_at = now + ESCALATION_RETRY_DELAY;
        let retry_schedule = format_db(retry_at);
        #[cfg(any(feature = "mysql", feature = "postgres"))]
        let now_db = format_db(now);

        match &self.backend {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, find_escalation_sql, update_escalation_sql, .. } => {
                let mut conn =
                    pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
                let found: Option<(MysqlValue, MysqlValue)> = conn
                    .exec_first(find_escalation_sql, (region, RESOURCE_TYPE_ESCALATION, alert_id))
                    .await
                    .map_err(|error| format!("escalation retry lookup failed: {error}"))?;
                let Some((id_val, active_val)) = found else {
                    return Ok(());
                };
                if !parse_mysql_bool(&active_val) {
                    return Ok(());
                }
                let sequence = parse_mysql_sequence(&id_val)?;
                conn.exec_drop(update_escalation_sql, (&retry_schedule, &now_db, &now_db, sequence))
                    .await
                    .map_err(|error| format!("escalation retry update failed: {error}"))?;
                Ok(())
            }
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client, find_escalation_sql, update_escalation_sql, .. } => {
                let mut guard = client.lock().await;
                let pg = match guard.as_ref() {
                    Some(existing) if !existing.is_closed() => existing,
                    _ => {
                        *guard = Some(connect_postgres(cfg, *ssl_mode).await?);
                        guard.as_ref().expect("just connected")
                    }
                };
                let found =
                    match pg.query_opt(find_escalation_sql, &[&region, &RESOURCE_TYPE_ESCALATION, &alert_id]).await {
                        Ok(found) => found,
                        Err(error) => {
                            *guard = None;
                            return Err(format!("escalation retry lookup failed: {}", pg_err(&error)));
                        }
                    };
                let Some(row) = found else {
                    return Ok(());
                };
                let sequence: i64 = row.get(0);
                let active: bool = row.get(1);
                if !active {
                    return Ok(());
                }
                if let Err(error) =
                    pg.execute(update_escalation_sql, &[&retry_schedule, &now_db, &now_db, &sequence]).await
                {
                    *guard = None;
                    return Err(format!("escalation retry update failed: {}", pg_err(&error)));
                }
                Ok(())
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db, collection } => {
                let coll = db.collection::<Document>(collection);
                let filter = doc! {
                    "region": region,
                    "resourceType": RESOURCE_TYPE_ESCALATION,
                    "resourceId": alert_id,
                };
                let Some(doc) =
                    coll.find_one(filter).await.map_err(|error| format!("escalation retry lookup failed: {error}"))?
                else {
                    return Ok(());
                };
                if !parse_mongo_bool(doc.get("active")) {
                    return Ok(());
                }
                let Some(id) = doc.get("_id").cloned() else {
                    return Ok(());
                };
                let now_ms = (now.unix_timestamp_nanos() / 1_000_000) as i64;
                let now_bson = BsonDateTime::from_millis(now_ms);
                coll.update_one(
                    doc! { "_id": id },
                    doc! {
                        "$set": {
                            "schedule": retry_schedule,
                            "resourceUpdatedAt": now_bson,
                            "_updatedAt": now_bson,
                        }
                    },
                )
                .await
                .map_err(|error| format!("escalation retry update failed: {error}"))?;
                Ok(())
            }
        }
    }
}

#[cfg(feature = "mysql")]
async fn list_mysql(
    pool: &MysqlPool,
    first_sql: &str,
    next_sql: &str,
    region: &str,
    resource_type: &str,
    since: Option<OffsetDateTime>,
) -> Result<Vec<ScheduleRow>, String> {
    let mut conn = pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
    let since_text = since.map(format_db);

    let mut out = Vec::new();
    let mut cursor: Option<i64> = None;

    loop {
        let rows: Vec<MysqlRow> = match (&since_text, cursor) {
            (None, None) => conn.exec(first_sql, (region, resource_type)).await,
            (None, Some(last_id)) => conn.exec(next_sql, (region, resource_type, last_id)).await,
            (Some(since), None) => conn.exec(first_sql, (region, resource_type, since)).await,
            (Some(since), Some(last_id)) => conn.exec(next_sql, (region, resource_type, since, last_id)).await,
        }
        .map_err(|error| format!("console DB schedules query failed: {error}"))?;

        let count = rows.len();
        for row in rows {
            let (seq_num, parsed) = decode_mysql_row(row, resource_type)?;
            cursor = Some(seq_num);
            out.push(parsed);
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(out)
}

#[cfg(feature = "mysql")]
fn decode_mysql_row(mut row: MysqlRow, resource_type: &str) -> Result<(i64, ScheduleRow), String> {
    let id_val: MysqlValue = row.take(0).unwrap_or(MysqlValue::NULL);
    let seq_num = parse_mysql_sequence(&id_val)?;
    let uid = parse_mysql_string(row.take(1).unwrap_or(MysqlValue::NULL));
    let resource_id = parse_mysql_string(row.take(2).unwrap_or(MysqlValue::NULL));
    let resource_internal_id = parse_mysql_string(row.take(3).unwrap_or(MysqlValue::NULL));
    let project_id = parse_mysql_string(row.take(4).unwrap_or(MysqlValue::NULL));
    let project_internal_id = parse_mysql_string(row.take(5).unwrap_or(MysqlValue::NULL));
    let schedule = parse_mysql_string(row.take(6).unwrap_or(MysqlValue::NULL));
    let active = parse_mysql_bool(&row.take(7).unwrap_or(MysqlValue::NULL));
    let resource_updated_at = parse_mysql_datetime(row.take(8).unwrap_or(MysqlValue::NULL));

    Ok((
        seq_num,
        ScheduleRow {
            sequence: seq_num.to_string(),
            id: uid,
            resource_type: resource_type.to_owned(),
            resource_id,
            resource_internal_id,
            project_id,
            project_internal_id,
            schedule,
            active,
            resource_updated_at,
        },
    ))
}

#[cfg(feature = "mysql")]
fn parse_mysql_sequence(value: &MysqlValue) -> Result<i64, String> {
    match value {
        MysqlValue::Int(n) => Ok(*n),
        MysqlValue::UInt(n) => i64::try_from(*n).map_err(|_| format!("sequence out of range: {n}")),
        MysqlValue::Bytes(bytes) => std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or_else(|| format!("unexpected _id value: {:?}", String::from_utf8_lossy(bytes))),
        other => Err(format!("unexpected _id column type: {other:?}")),
    }
}

#[cfg(feature = "mysql")]
fn parse_mysql_string(value: MysqlValue) -> String {
    match value {
        MysqlValue::NULL => String::new(),
        MysqlValue::Bytes(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        MysqlValue::Int(n) => n.to_string(),
        MysqlValue::UInt(n) => n.to_string(),
        MysqlValue::Float(f) => f.to_string(),
        MysqlValue::Double(d) => d.to_string(),
        other => format!("{other:?}"),
    }
}

#[cfg(feature = "mysql")]
fn parse_mysql_bool(value: &MysqlValue) -> bool {
    match value {
        MysqlValue::Int(n) => *n != 0,
        MysqlValue::UInt(n) => *n != 0,
        MysqlValue::Bytes(bytes) => {
            if bytes.len() == 1 && bytes[0] <= 1 {
                bytes[0] != 0
            } else {
                let s = String::from_utf8_lossy(bytes);
                let trimmed = s.trim();
                !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
            }
        }
        MysqlValue::NULL => false,
        _ => false,
    }
}

#[cfg(feature = "mysql")]
fn parse_mysql_datetime(value: MysqlValue) -> String {
    match value {
        MysqlValue::NULL => String::new(),
        MysqlValue::Date(year, month, day, hour, minute, second, micros) => {
            let Ok(month) = Month::try_from(month) else {
                return String::new();
            };
            let Ok(date) = Date::from_calendar_date(i32::from(year), month, day) else {
                return String::new();
            };
            let Ok(time) = Time::from_hms_micro(hour, minute, second, micros) else {
                return String::new();
            };
            format_tz(PrimitiveDateTime::new(date, time).assume_offset(UtcOffset::UTC))
        }
        MysqlValue::Bytes(bytes) => {
            let raw = String::from_utf8_lossy(&bytes).into_owned();
            parse_datetime(&raw).map(format_tz).unwrap_or(raw)
        }
        other => format!("{other:?}"),
    }
}

#[cfg(feature = "mysql")]
pub fn quote_mysql(ident: &str) -> String {
    format!("`{}`", ident.replace('`', "``"))
}

#[cfg(feature = "postgres")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PgSslMode {
    Disable,
    Allow,
    Prefer,
    Require,
}

#[cfg(feature = "postgres")]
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

#[cfg(feature = "postgres")]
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

#[cfg(feature = "postgres")]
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

#[cfg(feature = "postgres")]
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

#[cfg(feature = "postgres")]
#[allow(clippy::too_many_arguments)]
async fn list_postgres(
    cfg: &tokio_postgres::Config,
    ssl_mode: PgSslMode,
    client_slot: &Mutex<Option<PgClient>>,
    first_sql: &str,
    next_sql: &str,
    region: &str,
    resource_type: &str,
    since: Option<OffsetDateTime>,
) -> Result<Vec<ScheduleRow>, String> {
    let mut guard = client_slot.lock().await;
    let pg = match guard.as_ref() {
        Some(existing) if !existing.is_closed() => existing,
        _ => {
            *guard = Some(connect_postgres(cfg, ssl_mode).await?);
            guard.as_ref().expect("just connected")
        }
    };

    let since_text = since.map(format_db);
    let mut out = Vec::new();
    let mut cursor: Option<i64> = None;

    loop {
        let result = match (&since_text, cursor) {
            (None, None) => pg.query(first_sql, &[&region, &resource_type]).await,
            (None, Some(last_id)) => pg.query(next_sql, &[&region, &resource_type, &last_id]).await,
            (Some(since), None) => pg.query(first_sql, &[&region, &resource_type, &since]).await,
            (Some(since), Some(last_id)) => pg.query(next_sql, &[&region, &resource_type, &since, &last_id]).await,
        };
        let rows = match result {
            Ok(rows) => rows,
            Err(error) => {
                *guard = None;
                return Err(format!("console DB schedules query failed: {}", pg_err(&error)));
            }
        };

        let count = rows.len();
        for row in rows {
            let seq_num: i64 = row.get(0);
            cursor = Some(seq_num);
            let raw_updated: String = row.get(8);
            let resource_updated_at = parse_datetime(&raw_updated).map(format_tz).unwrap_or(raw_updated);
            out.push(ScheduleRow {
                sequence: seq_num.to_string(),
                id: row.get(1),
                resource_type: resource_type.to_owned(),
                resource_id: row.get(2),
                resource_internal_id: row.get(3),
                project_id: row.get(4),
                project_internal_id: row.get(5),
                schedule: row.get(6),
                active: row.get(7),
                resource_updated_at,
            });
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(out)
}

#[cfg(feature = "postgres")]
fn quote_pg(ident: &str) -> String {
    format!(r#""{}""#, ident.replace('"', r#""""#))
}

#[cfg(feature = "postgres")]
fn pg_err(error: &tokio_postgres::Error) -> String {
    if let Some(db) = error.as_db_error() {
        format!("{}: {}", db.code().code(), db.message())
    } else {
        error.to_string()
    }
}

#[cfg(feature = "postgres")]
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

#[cfg(feature = "mongodb")]
async fn list_mongo(
    db: &mongodb::Database,
    collection: &str,
    region: &str,
    resource_type: &str,
    since: Option<OffsetDateTime>,
) -> Result<Vec<ScheduleRow>, String> {
    let coll = db.collection::<Document>(collection);
    let mut out = Vec::new();
    let mut cursor_id: Option<Bson> = None;

    loop {
        let mut filter = doc! {
            "region": region,
            "resourceType": resource_type,
        };
        match since {
            None => {
                filter.insert("active", true);
            }
            Some(moment) => {
                let millis = (moment.unix_timestamp_nanos() / 1_000_000) as i64;
                filter.insert("resourceUpdatedAt", doc! { "$gte": BsonDateTime::from_millis(millis) });
            }
        }
        if let Some(ref last) = cursor_id {
            filter.insert("_id", doc! { "$gt": last.clone() });
        }

        let mut cursor = coll
            .find(filter)
            .sort(doc! { "_id": 1 })
            .limit(PAGE_SIZE as i64)
            .await
            .map_err(|error| format!("MongoDB schedules query failed: {error}"))?;

        let mut count = 0usize;
        while let Some(doc) =
            cursor.try_next().await.map_err(|error| format!("MongoDB schedules cursor failed: {error}"))?
        {
            count += 1;
            let raw_id = doc.get("_id").cloned();
            let sequence = raw_id.as_ref().map(bson_to_string).unwrap_or_default();
            cursor_id = raw_id;

            out.push(ScheduleRow {
                sequence,
                id: doc.get("_uid").map(bson_to_string).unwrap_or_default(),
                resource_type: resource_type.to_owned(),
                resource_id: doc.get("resourceId").map(bson_to_string).unwrap_or_default(),
                resource_internal_id: doc.get("resourceInternalId").map(bson_to_string).unwrap_or_default(),
                project_id: doc.get("projectId").map(bson_to_string).unwrap_or_default(),
                project_internal_id: doc.get("projectInternalId").map(bson_to_string).unwrap_or_default(),
                schedule: doc.get("schedule").map(bson_to_string).unwrap_or_default(),
                active: parse_mongo_bool(doc.get("active")),
                resource_updated_at: parse_mongo_datetime(doc.get("resourceUpdatedAt")),
            });
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(out)
}

#[cfg(feature = "mongodb")]
fn bson_to_string(value: &Bson) -> String {
    match value {
        Bson::String(s) => s.clone(),
        Bson::Int32(n) => n.to_string(),
        Bson::Int64(n) => n.to_string(),
        Bson::ObjectId(oid) => oid.to_hex(),
        Bson::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(feature = "mongodb")]
fn parse_mongo_bool(value: Option<&Bson>) -> bool {
    match value {
        Some(Bson::Boolean(b)) => *b,
        Some(Bson::Int32(n)) => *n != 0,
        Some(Bson::Int64(n)) => *n != 0,
        _ => false,
    }
}

#[cfg(feature = "mongodb")]
fn parse_mongo_datetime(value: Option<&Bson>) -> String {
    match value {
        Some(Bson::DateTime(dt)) => {
            let millis = dt.timestamp_millis();
            OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000).map(format_tz).unwrap_or_default()
        }
        Some(Bson::String(raw)) => parse_datetime(raw).map(format_tz).unwrap_or_else(|| raw.clone()),
        _ => String::new(),
    }
}
