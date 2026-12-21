//! Platform database storage for `task-schedule-executions`, matching
//! `Appwrite\Schedule\Source\Database` and `Appwrite\Schedule\Source\Executions`.
//!
//! `Source\Executions` never queries project database shards (executions live outside project
//! shards and `Executions::resource()` builds an in-memory stub document from `resourceId`), so
//! this store connects only to the platform console database. Supports MySQL/MariaDB, PostgreSQL,
//! and MongoDB (gated by Cargo features, all enabled by default).

use std::collections::{HashMap, HashSet};
use std::future::Future;
#[cfg(feature = "mysql")]
use std::time::Duration;

#[cfg(feature = "mongodb")]
use futures_util::TryStreamExt;
#[cfg(feature = "mongodb")]
use mongodb::bson::{Bson, DateTime as BsonDateTime, Document, doc};
#[cfg(feature = "mongodb")]
use mongodb::options::{ClientOptions, Collation, CollationStrength, ConnectionString};
#[cfg(feature = "mysql")]
use mysql_async::prelude::Queryable;
#[cfg(feature = "mysql")]
use mysql_async::{
    OptsBuilder as MysqlOpts, Params as MysqlParams, Pool as MysqlPool, PoolConstraints, PoolOpts, Row as MysqlRow,
    Value as MysqlValue,
};
use serde_json::{Map, Value};
use time::OffsetDateTime;
#[cfg(feature = "mysql")]
use time::{Date, Month, PrimitiveDateTime, Time, UtcOffset};
#[cfg(feature = "postgres")]
use tokio::sync::Mutex;
#[cfg(any(feature = "mysql", feature = "postgres"))]
use tokio::sync::OnceCell;
#[cfg(feature = "postgres")]
use tokio_postgres::config::SslMode;
#[cfg(feature = "postgres")]
use tokio_postgres::{Client as PgClient, NoTls};
use utopia_dsn::Dsn;

#[cfg(any(feature = "mysql", feature = "postgres"))]
use crate::datetime::format_db;
use crate::datetime::{format_tz, parse_datetime};
use crate::source::RESOURCE_TYPE_EXECUTION;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Database::rows()`.
const PAGE_SIZE: usize = 10_000;
/// Maximum IDs per batched `WHERE _uid IN (...)` query during snapshot prewarming.
const BATCH_SIZE: usize = 500;

/// One row read from `<platform_namespace>_schedules` (`resourceType = 'execution'`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRow {
    /// Internal auto-increment sequence (`_id` / `$sequence`), used as `utopia_schedule::Row::id`.
    pub sequence: String,
    /// Document ID (`_uid` / `$id`).
    pub id: String,
    /// Owning project ID (`projectId`).
    pub project_id: String,
    /// Target execution ID (`resourceId`).
    pub resource_id: String,
    /// Resource type (`execution`).
    pub resource_type: String,
    /// ISO-8601 due timestamp (`schedule`).
    pub schedule: String,
    /// Whether the schedule is active.
    pub active: bool,
    /// Formatted UTC `resourceUpdatedAt` timestamp (`FORMAT_TZ`, empty if NULL).
    pub resource_updated_at: String,
}

/// Platform project document (`<platform_namespace>_projects`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectRecord {
    pub id: String,
    pub sequence: String,
    pub team_id: String,
    pub team_internal_id: String,
    pub created_at: String,
    pub region: String,
    pub database: String,
    pub parent_internal_id: String,
    pub parent_id: String,
    pub environment_id: String,
    pub read_permissions: Vec<String>,
}

impl ProjectRecord {
    /// Serializes to `Appwrite\Event\Message\ProjectContext::toArray()`.
    pub fn to_context_json(&self) -> Value {
        let mut map = Map::new();
        for (key, value) in [
            ("$id", &self.id),
            ("$sequence", &self.sequence),
            ("teamId", &self.team_id),
            ("teamInternalId", &self.team_internal_id),
            ("$createdAt", &self.created_at),
            ("region", &self.region),
            ("database", &self.database),
            ("parentInternalId", &self.parent_internal_id),
            ("parentId", &self.parent_id),
            ("environmentId", &self.environment_id),
        ] {
            if !value.is_empty() {
                map.insert(key.to_owned(), Value::String(value.clone()));
            }
        }
        if !self.read_permissions.is_empty() {
            map.insert(
                "readPermissions".to_owned(),
                Value::Array(self.read_permissions.iter().cloned().map(Value::String).collect()),
            );
        }
        Value::Object(map)
    }
}

/// Abstract storage trait so source and dispatch logic are unit-testable without a live database.
pub trait ExecutionScheduleStore: Send + Sync {
    /// Lists every active execution schedule in `region`, ordered by `_id ASC`.
    fn list_active(&self, region: &str) -> impl Future<Output = Result<Vec<ScheduleRow>, String>> + Send;

    /// Lists every execution schedule in `region` with `resourceUpdatedAt >= since`
    /// (including inactive rows so deactivations propagate), ordered by `_id ASC`.
    fn list_since(
        &self,
        region: &str,
        since: OffsetDateTime,
    ) -> impl Future<Output = Result<Vec<ScheduleRow>, String>> + Send;

    /// Loads a project from the platform database by `$id` (`_uid`).
    fn get_project(&self, project_id: &str) -> impl Future<Output = Result<Option<ProjectRecord>, String>> + Send;

    /// Batch-loads projects from the platform database by `$id` (`_uid`).
    ///
    /// Defaults to sequential [`Self::get_project`] calls for test doubles or simple stores.
    fn get_projects(
        &self,
        project_ids: &[String],
    ) -> impl Future<Output = Result<HashMap<String, ProjectRecord>, String>> + Send {
        async move {
            let mut out = HashMap::new();
            for id in project_ids {
                if !id.is_empty()
                    && !out.contains_key(id)
                    && let Some(project) = self.get_project(id).await?
                {
                    out.insert(project.id.clone(), project);
                }
            }
            Ok(out)
        }
    }

    /// Deletes a schedule document (and its permission rows) by `$id` (`_uid`).
    fn delete_schedule(&self, schedule_id: &str) -> impl Future<Output = Result<(), String>> + Send;
}

/// Platform database [`ExecutionScheduleStore`] supporting MySQL/MariaDB, PostgreSQL, and MongoDB.
pub struct PlatformExecutionStore {
    platform: Backend,
    platform_namespace: String,
    #[cfg(any(feature = "mysql", feature = "postgres"))]
    has_env_columns: OnceCell<bool>,
}

enum Backend {
    #[cfg(feature = "mysql")]
    Mysql { pool: MysqlPool, database: String },
    #[cfg(feature = "postgres")]
    Postgres { cfg: Box<tokio_postgres::Config>, ssl_mode: PgSslMode, client: Mutex<Option<PgClient>> },
    #[cfg(feature = "mongodb")]
    Mongo { db: mongodb::Database },
}

impl Backend {
    async fn connect(dsn: &str) -> Result<Self, String> {
        let parsed = Dsn::parse(dsn).map_err(|error| format!("invalid console DB DSN: {error}"))?;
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

                Ok(Self::Mysql { pool: MysqlPool::new(opts), database })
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
                Ok(Self::Postgres { cfg: Box::new(cfg), ssl_mode, client: Mutex::new(None) })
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
                Ok(Self::Mongo { db })
            }
            scheme => Err(format!("unsupported console DB scheme '{scheme}'")),
        }
    }
}

impl PlatformExecutionStore {
    /// Connects to the platform console database.
    pub async fn connect(console_dsn: &str, platform_namespace: &str) -> Result<Self, String> {
        let platform = Backend::connect(console_dsn).await?;
        Ok(Self {
            platform,
            platform_namespace: platform_namespace.to_owned(),
            #[cfg(any(feature = "mysql", feature = "postgres"))]
            has_env_columns: OnceCell::new(),
        })
    }

    /// Returns the shared MySQL connection pool when the console DB is MySQL/MariaDB.
    #[cfg(feature = "mysql")]
    pub fn mysql_pool(&self) -> Option<&MysqlPool> {
        match &self.platform {
            Backend::Mysql { pool, .. } => Some(pool),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }

    /// Returns the MySQL database name when the console DB is MySQL/MariaDB.
    #[cfg(feature = "mysql")]
    pub fn mysql_database(&self) -> Option<&str> {
        match &self.platform {
            Backend::Mysql { database, .. } => Some(database.as_str()),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }

    fn platform_table(&self, collection: &str) -> String {
        format!("{}_{collection}", self.platform_namespace)
    }
}

impl ExecutionScheduleStore for PlatformExecutionStore {
    async fn list_active(&self, region: &str) -> Result<Vec<ScheduleRow>, String> {
        let table = self.platform_table("schedules");
        match &self.platform {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, database } => list_mysql(pool, database, &table, region, None).await,
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client } => {
                list_postgres(cfg, *ssl_mode, client, &table, region, None).await
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db } => list_mongo(db, &table, region, None).await,
        }
    }

    async fn list_since(&self, region: &str, since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
        let table = self.platform_table("schedules");
        match &self.platform {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, database } => list_mysql(pool, database, &table, region, Some(since)).await,
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client } => {
                list_postgres(cfg, *ssl_mode, client, &table, region, Some(since)).await
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db } => list_mongo(db, &table, region, Some(since)).await,
        }
    }

    async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
        if project_id.is_empty() {
            return Ok(None);
        }
        let table = self.platform_table("projects");
        #[cfg(any(feature = "mysql", feature = "postgres"))]
        let perms_table = self.platform_table("projects_perms");

        match &self.platform {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, database } => {
                let has_env = *self
                    .has_env_columns
                    .get_or_try_init(|| async { mysql_has_env_columns(pool, database, &table).await })
                    .await?;
                let mut conn =
                    pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;

                let qualified = format!("{}.{}", quote_mysql(database), quote_mysql(&table));
                let sql = format!("SELECT {} FROM {qualified} WHERE `_uid` = ? LIMIT 1", mysql_project_cols(has_env));
                let row: Option<MysqlRow> =
                    conn.exec_first(sql, (project_id,)).await.map_err(|error| format!("select project: {error}"))?;
                let Some(row) = row else {
                    return Ok(None);
                };

                let mut project = parse_mysql_project_row(row, has_env);
                if project.read_permissions.is_empty() {
                    let qualified_perms = format!("{}.{}", quote_mysql(database), quote_mysql(&perms_table));
                    let perms_sql = format!(
                        "SELECT `_permission` FROM {qualified_perms} WHERE `_document` = ? AND `_type` = 'read'"
                    );
                    if let Ok(rows) = conn.exec::<String, _, _>(perms_sql, (&project.id,)).await {
                        project.read_permissions = rows;
                    }
                }

                Ok(Some(project))
            }
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client } => {
                let has_env = *self
                    .has_env_columns
                    .get_or_try_init(|| async { pg_has_env_columns(cfg, *ssl_mode, client, &table).await })
                    .await?;
                let mut guard = client.lock().await;
                let pg = ensure_pg_client(cfg, *ssl_mode, &mut guard).await?;
                let quoted = quote_pg(&table);
                let sql = format!("SELECT {} FROM {quoted} WHERE \"_uid\" = $1 LIMIT 1", pg_project_cols(has_env));
                let row = match pg.query_opt(&sql, &[&project_id]).await {
                    Ok(row) => row,
                    Err(error) => {
                        *guard = None;
                        return Err(format!("select project: {}", pg_err(&error)));
                    }
                };
                let Some(row) = row else {
                    return Ok(None);
                };

                let mut project = parse_pg_project_row(&row, has_env);
                if project.read_permissions.is_empty() {
                    let quoted_perms = quote_pg(&perms_table);
                    let perms_sql = format!(
                        r#"SELECT "_permission" FROM {quoted_perms} WHERE "_document" = $1 AND "_type" = 'read'"#
                    );
                    if let Ok(rows) = pg.query(&perms_sql, &[&project.id]).await {
                        project.read_permissions = rows.into_iter().map(|r| r.get(0)).collect();
                    }
                }

                Ok(Some(project))
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db } => {
                let doc = db
                    .collection::<Document>(&table)
                    .find_one(doc! { "_uid": project_id })
                    .collation(mongo_uid_collation())
                    .await
                    .map_err(|error| format!("MongoDB select project: {error}"))?;
                Ok(doc.as_ref().map(parse_mongo_project_doc))
            }
        }
    }

    async fn get_projects(&self, project_ids: &[String]) -> Result<HashMap<String, ProjectRecord>, String> {
        let unique = dedup_non_empty(project_ids);
        if unique.is_empty() {
            return Ok(HashMap::new());
        }
        if unique.len() == 1 {
            let mut out = HashMap::new();
            if let Some(project) = self.get_project(&unique[0]).await? {
                out.insert(project.id.clone(), project);
            }
            return Ok(out);
        }

        let table = self.platform_table("projects");
        #[cfg(any(feature = "mysql", feature = "postgres"))]
        let perms_table = self.platform_table("projects_perms");
        let mut out = HashMap::with_capacity(unique.len());

        match &self.platform {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, database } => {
                let has_env = *self
                    .has_env_columns
                    .get_or_try_init(|| async { mysql_has_env_columns(pool, database, &table).await })
                    .await?;
                let mut conn =
                    pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
                let qualified = format!("{}.{}", quote_mysql(database), quote_mysql(&table));
                let qualified_perms = format!("{}.{}", quote_mysql(database), quote_mysql(&perms_table));
                let cols = mysql_project_cols(has_env);

                for chunk in unique.chunks(BATCH_SIZE) {
                    let placeholders = vec!["?"; chunk.len()].join(", ");
                    let sql = format!("SELECT {cols} FROM {qualified} WHERE `_uid` IN ({placeholders})");
                    let params =
                        MysqlParams::Positional(chunk.iter().map(|id| MysqlValue::from(id.as_str())).collect());
                    let rows: Vec<MysqlRow> =
                        conn.exec(sql, params).await.map_err(|error| format!("select projects batch: {error}"))?;

                    let mut need_perms = Vec::new();
                    for row in rows {
                        let project = parse_mysql_project_row(row, has_env);
                        if project.read_permissions.is_empty() {
                            need_perms.push(project.id.clone());
                        }
                        out.insert(project.id.clone(), project);
                    }

                    if !need_perms.is_empty() {
                        let perm_placeholders = vec!["?"; need_perms.len()].join(", ");
                        let perms_sql = format!(
                            "SELECT `_document`, `_permission` FROM {qualified_perms} \
                             WHERE `_document` IN ({perm_placeholders}) AND `_type` = 'read'"
                        );
                        let perm_params = MysqlParams::Positional(
                            need_perms.iter().map(|id| MysqlValue::from(id.as_str())).collect(),
                        );
                        if let Ok(perm_rows) = conn.exec::<(String, String), _, _>(perms_sql, perm_params).await {
                            for (doc_id, perm) in perm_rows {
                                if let Some(project) = out.get_mut(&doc_id) {
                                    project.read_permissions.push(perm);
                                }
                            }
                        }
                    }
                }
            }
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client } => {
                let has_env = *self
                    .has_env_columns
                    .get_or_try_init(|| async { pg_has_env_columns(cfg, *ssl_mode, client, &table).await })
                    .await?;
                let mut guard = client.lock().await;
                let pg = ensure_pg_client(cfg, *ssl_mode, &mut guard).await?;
                let quoted = quote_pg(&table);
                let quoted_perms = quote_pg(&perms_table);
                let sql = format!(r#"SELECT {} FROM {quoted} WHERE "_uid" = ANY($1)"#, pg_project_cols(has_env));
                let perms_sql = format!(
                    r#"SELECT "_document"::text, "_permission"::text FROM {quoted_perms} WHERE "_document" = ANY($1) AND "_type" = 'read'"#
                );

                for chunk in unique.chunks(BATCH_SIZE) {
                    let rows = match pg.query(&sql, &[&chunk]).await {
                        Ok(rows) => rows,
                        Err(error) => {
                            *guard = None;
                            return Err(format!("select projects batch: {}", pg_err(&error)));
                        }
                    };
                    let mut need_perms = Vec::new();
                    for row in rows {
                        let project = parse_pg_project_row(&row, has_env);
                        if project.read_permissions.is_empty() {
                            need_perms.push(project.id.clone());
                        }
                        out.insert(project.id.clone(), project);
                    }
                    if !need_perms.is_empty()
                        && let Ok(perm_rows) = pg.query(&perms_sql, &[&need_perms]).await
                    {
                        for row in perm_rows {
                            let doc_id: String = row.get(0);
                            let perm: String = row.get(1);
                            if let Some(project) = out.get_mut(&doc_id) {
                                project.read_permissions.push(perm);
                            }
                        }
                    }
                }
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db } => {
                let coll = db.collection::<Document>(&table);
                for chunk in unique.chunks(BATCH_SIZE) {
                    let mut cursor = coll
                        .find(doc! { "_uid": { "$in": chunk } })
                        .collation(mongo_uid_collation())
                        .await
                        .map_err(|error| format!("MongoDB select projects batch: {error}"))?;
                    while let Some(doc) =
                        cursor.try_next().await.map_err(|error| format!("MongoDB select projects cursor: {error}"))?
                    {
                        let project = parse_mongo_project_doc(&doc);
                        out.insert(project.id.clone(), project);
                    }
                }
            }
        }

        Ok(out)
    }

    async fn delete_schedule(&self, schedule_id: &str) -> Result<(), String> {
        let table = self.platform_table("schedules");
        #[cfg(any(feature = "mysql", feature = "postgres"))]
        let perms_table = self.platform_table("schedules_perms");

        match &self.platform {
            #[cfg(feature = "mysql")]
            Backend::Mysql { pool, database } => {
                let mut conn =
                    pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
                let qualified = format!("{}.{}", quote_mysql(database), quote_mysql(&table));
                let qualified_perms = format!("{}.{}", quote_mysql(database), quote_mysql(&perms_table));
                conn.exec_drop(format!("DELETE FROM {qualified} WHERE `_uid` = ?"), (schedule_id,))
                    .await
                    .map_err(|error| format!("delete schedule: {error}"))?;
                let _ = conn
                    .exec_drop(format!("DELETE FROM {qualified_perms} WHERE `_document` = ?"), (schedule_id,))
                    .await;
                Ok(())
            }
            #[cfg(feature = "postgres")]
            Backend::Postgres { cfg, ssl_mode, client } => {
                let mut guard = client.lock().await;
                let pg = ensure_pg_client(cfg, *ssl_mode, &mut guard).await?;
                let quoted = quote_pg(&table);
                let quoted_perms = quote_pg(&perms_table);
                if let Err(error) =
                    pg.execute(&format!(r#"DELETE FROM {quoted} WHERE "_uid" = $1"#), &[&schedule_id]).await
                {
                    *guard = None;
                    return Err(format!("delete schedule: {}", pg_err(&error)));
                }
                let _ =
                    pg.execute(&format!(r#"DELETE FROM {quoted_perms} WHERE "_document" = $1"#), &[&schedule_id]).await;
                Ok(())
            }
            #[cfg(feature = "mongodb")]
            Backend::Mongo { db } => {
                db.collection::<Document>(&table)
                    .delete_one(doc! { "_uid": schedule_id })
                    .collation(mongo_uid_collation())
                    .await
                    .map_err(|error| format!("MongoDB delete schedule: {error}"))?;
                Ok(())
            }
        }
    }
}

fn dedup_non_empty(ids: &[String]) -> Vec<String> {
    let mut seen = HashSet::with_capacity(ids.len());
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if !id.is_empty() && seen.insert(id.as_str()) {
            out.push(id.clone());
        }
    }
    out
}

#[cfg(feature = "mysql")]
fn mysql_project_cols(has_env: bool) -> &'static str {
    if has_env {
        "`_uid`, `_id`, `_createdAt`, `teamId`, `teamInternalId`, `region`, `database`, `_permissions`, \
         `parentInternalId`, `parentId`, `environmentId`"
    } else {
        "`_uid`, `_id`, `_createdAt`, `teamId`, `teamInternalId`, `region`, `database`, `_permissions`"
    }
}

#[cfg(feature = "mysql")]
fn parse_mysql_project_row(mut row: MysqlRow, has_env: bool) -> ProjectRecord {
    let id = parse_mysql_string(row.take(0).unwrap_or(MysqlValue::NULL));
    let sequence = parse_mysql_string(row.take(1).unwrap_or(MysqlValue::NULL));
    let created_at = parse_mysql_datetime(row.take(2).unwrap_or(MysqlValue::NULL));
    let team_id = parse_mysql_string(row.take(3).unwrap_or(MysqlValue::NULL));
    let team_internal_id = parse_mysql_string(row.take(4).unwrap_or(MysqlValue::NULL));
    let region = parse_mysql_string(row.take(5).unwrap_or(MysqlValue::NULL));
    let database = parse_mysql_string(row.take(6).unwrap_or(MysqlValue::NULL));
    let perms_raw = parse_mysql_string(row.take(7).unwrap_or(MysqlValue::NULL));
    let (parent_internal_id, parent_id, environment_id) = if has_env {
        (
            parse_mysql_string(row.take(8).unwrap_or(MysqlValue::NULL)),
            parse_mysql_string(row.take(9).unwrap_or(MysqlValue::NULL)),
            parse_mysql_string(row.take(10).unwrap_or(MysqlValue::NULL)),
        )
    } else {
        (String::new(), String::new(), String::new())
    };
    ProjectRecord {
        id,
        sequence,
        team_id,
        team_internal_id,
        created_at,
        region,
        database,
        parent_internal_id,
        parent_id,
        environment_id,
        read_permissions: parse_read_permissions(&perms_raw),
    }
}

#[cfg(feature = "postgres")]
fn pg_project_cols(has_env: bool) -> &'static str {
    if has_env {
        r#""_uid"::text, "_id"::text, COALESCE("_createdAt"::text, ''), COALESCE("teamId"::text, ''), COALESCE("teamInternalId"::text, ''), COALESCE("region"::text, ''), COALESCE("database"::text, ''), COALESCE("_permissions"::text, ''), COALESCE("parentInternalId"::text, ''), COALESCE("parentId"::text, ''), COALESCE("environmentId"::text, '')"#
    } else {
        r#""_uid"::text, "_id"::text, COALESCE("_createdAt"::text, ''), COALESCE("teamId"::text, ''), COALESCE("teamInternalId"::text, ''), COALESCE("region"::text, ''), COALESCE("database"::text, ''), COALESCE("_permissions"::text, '')"#
    }
}

#[cfg(feature = "postgres")]
fn parse_pg_project_row(row: &tokio_postgres::Row, has_env: bool) -> ProjectRecord {
    let raw_created: String = row.get(2);
    let created_at = parse_datetime(&raw_created).map(format_tz).unwrap_or(raw_created);
    let perms_raw: String = row.get(7);
    let (parent_internal_id, parent_id, environment_id) =
        if has_env { (row.get(8), row.get(9), row.get(10)) } else { (String::new(), String::new(), String::new()) };
    ProjectRecord {
        id: row.get(0),
        sequence: row.get(1),
        created_at,
        team_id: row.get(3),
        team_internal_id: row.get(4),
        region: row.get(5),
        database: row.get(6),
        parent_internal_id,
        parent_id,
        environment_id,
        read_permissions: parse_read_permissions(&perms_raw),
    }
}

#[cfg(feature = "mongodb")]
fn parse_mongo_project_doc(doc: &Document) -> ProjectRecord {
    ProjectRecord {
        id: doc.get("_uid").map(bson_to_string).unwrap_or_default(),
        sequence: doc.get("_id").map(bson_to_string).unwrap_or_default(),
        team_id: doc.get("teamId").map(bson_to_string).unwrap_or_default(),
        team_internal_id: doc.get("teamInternalId").map(bson_to_string).unwrap_or_default(),
        created_at: parse_mongo_datetime(doc.get("_createdAt")),
        region: doc.get("region").map(bson_to_string).unwrap_or_default(),
        database: doc.get("database").map(bson_to_string).unwrap_or_default(),
        parent_internal_id: doc.get("parentInternalId").map(bson_to_string).unwrap_or_default(),
        parent_id: doc.get("parentId").map(bson_to_string).unwrap_or_default(),
        environment_id: doc.get("environmentId").map(bson_to_string).unwrap_or_default(),
        read_permissions: parse_mongo_read_permissions(doc.get("_permissions")),
    }
}

/// Extracts `read("<role>")` entries from a JSON array of Appwrite permission strings.
pub fn parse_read_permissions(raw: &str) -> Vec<String> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(s) = item.as_str() else { continue };
        if let Some(inner) = s.strip_prefix("read(\"").and_then(|r| r.strip_suffix("\")")) {
            out.push(inner.to_owned());
        }
    }
    out
}

#[cfg(feature = "mysql")]
async fn mysql_has_env_columns(pool: &MysqlPool, database: &str, table: &str) -> Result<bool, String> {
    let mut conn = pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
    let count: Option<i64> = conn
        .exec_first(
            "SELECT COUNT(*) FROM information_schema.COLUMNS \
             WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
             AND COLUMN_NAME IN ('parentInternalId', 'parentId', 'environmentId')",
            (database, table),
        )
        .await
        .map_err(|error| format!("inspect project columns: {error}"))?;
    Ok(count == Some(3))
}

#[cfg(feature = "mysql")]
async fn list_mysql(
    pool: &MysqlPool,
    database: &str,
    table: &str,
    region: &str,
    since: Option<OffsetDateTime>,
) -> Result<Vec<ScheduleRow>, String> {
    let mut conn = pool.get_conn().await.map_err(|error| format!("console DB connection failed: {error}"))?;
    let qualified = format!("{}.{}", quote_mysql(database), quote_mysql(table));
    let cols = "`_id`, `_uid`, `projectId`, `resourceId`, `schedule`, `active`, `resourceUpdatedAt`";

    let first_sql = match since {
        None => format!(
            "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `active` = 1 ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
        ),
        Some(_) => format!(
            "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `resourceUpdatedAt` >= ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
        ),
    };
    let next_sql = match since {
        None => format!(
            "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `active` = 1 AND `_id` > ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
        ),
        Some(_) => format!(
            "SELECT {cols} FROM {qualified} WHERE `region` = ? AND `resourceType` = ? AND `resourceUpdatedAt` >= ? AND `_id` > ? ORDER BY `_id` ASC LIMIT {PAGE_SIZE}"
        ),
    };

    let since_text = since.map(format_db);
    let mut out = Vec::new();
    let mut cursor: Option<i64> = None;

    loop {
        let rows: Vec<MysqlRow> = match (&since_text, cursor) {
            (None, None) => conn.exec(&first_sql, (region, RESOURCE_TYPE_EXECUTION)).await,
            (None, Some(last_id)) => conn.exec(&next_sql, (region, RESOURCE_TYPE_EXECUTION, last_id)).await,
            (Some(since), None) => conn.exec(&first_sql, (region, RESOURCE_TYPE_EXECUTION, since)).await,
            (Some(since), Some(last_id)) => {
                conn.exec(&next_sql, (region, RESOURCE_TYPE_EXECUTION, since, last_id)).await
            }
        }
        .map_err(|error| format!("console DB schedules query failed: {error}"))?;

        let count = rows.len();
        for mut row in rows {
            let seq_num = parse_mysql_sequence(&row.take(0).unwrap_or(MysqlValue::NULL))?;
            cursor = Some(seq_num);
            out.push(ScheduleRow {
                sequence: seq_num.to_string(),
                id: parse_mysql_string(row.take(1).unwrap_or(MysqlValue::NULL)),
                project_id: parse_mysql_string(row.take(2).unwrap_or(MysqlValue::NULL)),
                resource_id: parse_mysql_string(row.take(3).unwrap_or(MysqlValue::NULL)),
                resource_type: RESOURCE_TYPE_EXECUTION.to_owned(),
                schedule: parse_mysql_string(row.take(4).unwrap_or(MysqlValue::NULL)),
                active: parse_mysql_bool_default(&row.take(5).unwrap_or(MysqlValue::NULL), false),
                resource_updated_at: parse_mysql_datetime(row.take(6).unwrap_or(MysqlValue::NULL)),
            });
        }

        if count < PAGE_SIZE {
            break;
        }
    }

    Ok(out)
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
fn parse_mysql_bool_default(value: &MysqlValue, default: bool) -> bool {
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
        MysqlValue::NULL => default,
        _ => default,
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

/// Quotes a MySQL identifier with backticks.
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
async fn ensure_pg_client<'a>(
    cfg: &tokio_postgres::Config,
    ssl_mode: PgSslMode,
    guard: &'a mut Option<PgClient>,
) -> Result<&'a PgClient, String> {
    let needs_connect = guard.as_ref().is_none_or(PgClient::is_closed);
    if needs_connect {
        *guard = Some(connect_postgres(cfg, ssl_mode).await?);
    }
    Ok(guard.as_ref().expect("just connected"))
}

#[cfg(feature = "postgres")]
async fn pg_has_env_columns(
    cfg: &tokio_postgres::Config,
    ssl_mode: PgSslMode,
    client_slot: &Mutex<Option<PgClient>>,
    table: &str,
) -> Result<bool, String> {
    let mut guard = client_slot.lock().await;
    let pg = ensure_pg_client(cfg, ssl_mode, &mut guard).await?;
    let row = match pg
        .query_one(
            "SELECT COUNT(*)::bigint FROM information_schema.columns \
             WHERE table_schema = ANY(current_schemas(false)) AND table_name = $1 \
             AND column_name IN ('parentInternalId', 'parentId', 'environmentId')",
            &[&table],
        )
        .await
    {
        Ok(row) => row,
        Err(error) => {
            *guard = None;
            return Err(format!("inspect project columns: {}", pg_err(&error)));
        }
    };
    let count: i64 = row.get(0);
    Ok(count == 3)
}

#[cfg(feature = "postgres")]
async fn list_postgres(
    cfg: &tokio_postgres::Config,
    ssl_mode: PgSslMode,
    client_slot: &Mutex<Option<PgClient>>,
    table: &str,
    region: &str,
    since: Option<OffsetDateTime>,
) -> Result<Vec<ScheduleRow>, String> {
    let mut guard = client_slot.lock().await;
    let pg = ensure_pg_client(cfg, ssl_mode, &mut guard).await?;
    let quoted = quote_pg(table);
    let cols = concat!(
        r#""_id"::bigint, "_uid"::text, COALESCE("projectId"::text, ''), COALESCE("resourceId"::text, ''), "#,
        r#"COALESCE("schedule"::text, ''), COALESCE("active", false), COALESCE("resourceUpdatedAt"::text, '')"#,
    );

    let first_sql = match since {
        None => format!(
            r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "active" = TRUE ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
        ),
        Some(_) => format!(
            r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "resourceUpdatedAt" >= $3::text::timestamp ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
        ),
    };
    let next_sql = match since {
        None => format!(
            r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "active" = TRUE AND "_id" > $3 ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
        ),
        Some(_) => format!(
            r#"SELECT {cols} FROM {quoted} WHERE "region" = $1 AND "resourceType" = $2 AND "resourceUpdatedAt" >= $3::text::timestamp AND "_id" > $4 ORDER BY "_id" ASC LIMIT {PAGE_SIZE}"#
        ),
    };

    let since_text = since.map(format_db);
    let mut out = Vec::new();
    let mut cursor: Option<i64> = None;

    loop {
        let result = match (&since_text, cursor) {
            (None, None) => pg.query(&first_sql, &[&region, &RESOURCE_TYPE_EXECUTION]).await,
            (None, Some(last_id)) => pg.query(&next_sql, &[&region, &RESOURCE_TYPE_EXECUTION, &last_id]).await,
            (Some(since), None) => pg.query(&first_sql, &[&region, &RESOURCE_TYPE_EXECUTION, &since]).await,
            (Some(since), Some(last_id)) => {
                pg.query(&next_sql, &[&region, &RESOURCE_TYPE_EXECUTION, &since, &last_id]).await
            }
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
            let raw_updated: String = row.get(6);
            let resource_updated_at = parse_datetime(&raw_updated).map(format_tz).unwrap_or(raw_updated);
            out.push(ScheduleRow {
                sequence: seq_num.to_string(),
                id: row.get(1),
                project_id: row.get(2),
                resource_id: row.get(3),
                resource_type: RESOURCE_TYPE_EXECUTION.to_owned(),
                schedule: row.get(4),
                active: row.get(5),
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
            let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("aws-lc-rs supports TLS 1.2 and 1.3")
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
fn mongo_uid_collation() -> Collation {
    Collation::builder().locale("en").strength(CollationStrength::Primary).build()
}

#[cfg(feature = "mongodb")]
async fn list_mongo(
    db: &mongodb::Database,
    collection: &str,
    region: &str,
    since: Option<OffsetDateTime>,
) -> Result<Vec<ScheduleRow>, String> {
    let coll = db.collection::<Document>(collection);
    let mut out = Vec::new();
    let mut cursor_id: Option<Bson> = None;

    loop {
        let mut filter = doc! {
            "region": region,
            "resourceType": RESOURCE_TYPE_EXECUTION,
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
                project_id: doc.get("projectId").map(bson_to_string).unwrap_or_default(),
                resource_id: doc.get("resourceId").map(bson_to_string).unwrap_or_default(),
                resource_type: RESOURCE_TYPE_EXECUTION.to_owned(),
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

#[cfg(feature = "mongodb")]
fn parse_mongo_read_permissions(value: Option<&Bson>) -> Vec<String> {
    let Some(Bson::Array(items)) = value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(s) = item.as_str() else { continue };
        if let Some(inner) = s.strip_prefix("read(\"").and_then(|r| r.strip_suffix("\")")) {
            out.push(inner.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::parse_read_permissions;

    #[test]
    fn extracts_read_permissions_only() {
        let perms = parse_read_permissions(r#"["read(\"team:t1\")","write(\"team:t1\")","read(\"user:u2\")"]"#);
        assert_eq!(perms, vec!["team:t1", "user:u2"]);
    }
}
