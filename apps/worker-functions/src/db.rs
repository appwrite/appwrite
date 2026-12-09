//! Database operations for function execution and PHP-compatible decryption.

mod mongo;

use std::collections::HashMap;
use std::sync::Arc;

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use base64::Engine as _;
use mongodb::bson::{Bson, Document, doc};
use mysql_async::prelude::*;
use mysql_async::{OptsBuilder as MysqlOpts, Pool as MysqlPool, Row as MysqlRow, Value as MysqlValue};
use serde::Deserialize;
use serde_json::{Map, Value};
use tokio::sync::Mutex;
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client as PgClient, NoTls};
use utopia_dsn::Dsn;

use crate::config::{Config, OpenSslKeys};
use crate::environment;
use crate::events::{DeploymentPayload, FunctionRecord, ProjectContext, UserContext};

/// Decrypted claim of a one-shot execution schedule (`schedules` collection).
#[derive(Debug, Clone)]
pub struct ClaimedSchedule {
    pub data: Map<String, Value>,
}

/// Platform project row read from `{platform_ns}_projects`.
#[derive(Debug, Clone)]
pub struct ProjectRow {
    pub context: ProjectContext,
    pub accessed_at: String,
}

enum Backend {
    Mongo(mongodb::Database),
    Mysql(MysqlPool),
    Postgres { cfg: Box<tokio_postgres::Config>, client: Arc<Mutex<Option<PgClient>>> },
}

impl Backend {
    async fn connect(raw_dsn: &str) -> Result<Self, String> {
        let dsn = Dsn::parse(raw_dsn).map_err(|e| format!("invalid database DSN: {e}"))?;
        match dsn.scheme() {
            "mongodb" => Ok(Self::Mongo(mongo::connect(raw_dsn).await?)),
            "mysql" | "mariadb" => {
                let mut opts = MysqlOpts::default().ip_or_hostname(dsn.host()).tcp_port(dsn.port().unwrap_or(3306));
                if let Some(user) = dsn.user() {
                    opts = opts.user(Some(String::from_utf8_lossy(user).into_owned()));
                }
                if let Some(pass) = dsn.password() {
                    opts = opts.pass(Some(String::from_utf8_lossy(pass).into_owned()));
                }
                let path = String::from_utf8_lossy(dsn.path()).into_owned();
                let db = path.trim_start_matches('/');
                if !db.is_empty() {
                    opts = opts.db_name(Some(db.to_owned()));
                }
                Ok(Self::Mysql(MysqlPool::new(opts)))
            }
            "postgresql" | "postgres" | "pgsql" => {
                let mut cfg = tokio_postgres::Config::new();
                cfg.host(dsn.host()).port(dsn.port().unwrap_or(5432));
                if let Some(user) = dsn.user() {
                    cfg.user(String::from_utf8_lossy(user).as_ref());
                }
                if let Some(pass) = dsn.password() {
                    cfg.password(pass);
                }
                let path = String::from_utf8_lossy(dsn.path()).into_owned();
                let db = path.trim_start_matches('/');
                if !db.is_empty() {
                    cfg.dbname(db);
                }
                let client = connect_postgres(&cfg).await?;
                Ok(Self::Postgres { cfg: Box::new(cfg), client: Arc::new(Mutex::new(Some(client))) })
            }
            scheme => Err(format!("unsupported database scheme '{scheme}'")),
        }
    }
}

fn pg_err(err: &tokio_postgres::Error) -> String {
    match err.as_db_error() {
        Some(db) => format!("{err}: {} (SQLSTATE {})", db.message(), db.code().code()),
        None => err.to_string(),
    }
}

async fn connect_postgres(cfg: &tokio_postgres::Config) -> Result<PgClient, String> {
    let (client, connection) = cfg.connect(NoTls).await.map_err(|e| format!("postgres connect: {}", pg_err(&e)))?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    // Utopia Database stores Postgres tables in a schema named after the database/DSN path
    // (e.g. `"appwrite"."_console_projects"`). Keep `public` as fallback for custom setups.
    if let Some(schema) = cfg.get_dbname().filter(|s| !s.is_empty()) {
        let escaped = schema.replace('"', "\"\"");
        client
            .batch_execute(&format!(r#"SET search_path TO "{escaped}", public"#))
            .await
            .map_err(|e| format!("postgres set search_path: {}", pg_err(&e)))?;
    }
    Ok(client)
}

async fn pg_guard<'a>(
    cfg: &tokio_postgres::Config,
    slot: &'a Mutex<Option<PgClient>>,
) -> Result<tokio::sync::MutexGuard<'a, Option<PgClient>>, String> {
    let mut guard = slot.lock().await;
    let needs_connect = guard.as_ref().is_none_or(PgClient::is_closed);
    if needs_connect {
        *guard = Some(connect_postgres(cfg).await?);
    }
    Ok(guard)
}

/// Platform database handle (`projects`, `teams`, `schedules`) and project shard pools.
pub struct Databases {
    platform: Backend,
    platform_ns: String,
    shards: HashMap<String, Arc<Backend>>,
    shared_tables: Vec<String>,
    migration_mapping: HashMap<String, String>,
    keys: OpenSslKeys,
}

impl Databases {
    pub async fn connect(config: &Config, keys: OpenSslKeys) -> Result<Self, String> {
        let console_dsn = config.console_db_dsn();
        let platform = Backend::connect(&console_dsn).await?;
        let mut by_dsn: HashMap<String, Arc<Backend>> = HashMap::new();
        let mut shards: HashMap<String, Arc<Backend>> = HashMap::new();

        for entry in config.project_db_dsns() {
            let backend = match by_dsn.get(&entry.dsn) {
                Some(existing) => existing.clone(),
                None => {
                    let connected = Arc::new(Backend::connect(&entry.dsn).await?);
                    by_dsn.insert(entry.dsn.clone(), connected.clone());
                    connected
                }
            };
            shards.insert(entry.name, backend);
        }

        Ok(Self {
            platform,
            platform_ns: config.platform_namespace(),
            shards,
            shared_tables: config.shared_tables(),
            migration_mapping: config.migration_mapping(),
            keys,
        })
    }

    fn platform_table(&self, collection: &str) -> String {
        format!("{}_{}", self.platform_ns, collection)
    }

    /// Reads a project from `{platform_ns}_projects` (and its `_perms` table for read roles).
    pub async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRow>, String> {
        if project_id.is_empty() {
            return Ok(None);
        }
        let table = self.platform_table("projects");
        let perms_table = self.platform_table("projects_perms");

        match &self.platform {
            Backend::Mongo(db) => {
                let Some(row) = mongo::by_id(db, &table, project_id, None).await? else { return Ok(None) };
                let project = mongo::payload(row)?;
                Ok(Some(ProjectRow {
                    accessed_at: project["accessedAt"].as_str().unwrap_or_default().into(),
                    context: ProjectContext::from_json(&project),
                }))
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let sql = format!(
                    "SELECT `_uid`, `_id`, `_createdAt`, `teamId`, `teamInternalId`, `region`, `database`, `accessedAt`, `_permissions` \
                     FROM `{table}` WHERE `_uid` = ? LIMIT 1"
                );
                let row: Option<MysqlRow> =
                    conn.exec_first(sql, (project_id,)).await.map_err(|e| format!("select project: {e}"))?;
                let Some(row) = row else { return Ok(None) };

                let id = mysql_str(&row, 0);
                let sequence = mysql_str(&row, 1);
                let created_at = mysql_str(&row, 2);
                let team_id = mysql_str(&row, 3);
                let team_internal_id = mysql_str(&row, 4);
                let region = mysql_str(&row, 5);
                let database = mysql_str(&row, 6);
                let accessed_at = mysql_str(&row, 7);
                let perms_raw = mysql_str(&row, 8);
                let mut read_permissions = parse_read_permissions(&perms_raw);

                if read_permissions.is_empty() {
                    let perms_sql =
                        format!("SELECT `_permission` FROM `{perms_table}` WHERE `_document` = ? AND `_type` = 'read'");
                    if let Ok(rows) = conn.exec::<String, _, _>(perms_sql, (&id,)).await {
                        read_permissions = rows;
                    }
                }

                // Best-effort read of Cloud environment columns (`parentInternalId`, `parentId`, `environmentId`).
                let (parent_internal_id, parent_id, environment_id) = match conn
                    .exec_first::<MysqlRow, _, _>(
                        format!(
                            "SELECT `parentInternalId`, `parentId`, `environmentId` FROM `{table}` WHERE `_uid` = ? LIMIT 1"
                        ),
                        (&id,),
                    )
                    .await
                {
                    Ok(Some(env_row)) => (mysql_str(&env_row, 0), mysql_str(&env_row, 1), mysql_str(&env_row, 2)),
                    _ => (String::new(), String::new(), String::new()),
                };

                Ok(Some(ProjectRow {
                    context: ProjectContext {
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
                        read_permissions,
                    },
                    accessed_at,
                }))
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let sql = format!(
                    r#"SELECT "_uid"::text, "_id"::text, "_createdAt"::text, COALESCE("teamId", ''), COALESCE("teamInternalId", ''), COALESCE("region", ''), COALESCE("database", ''), COALESCE("accessedAt"::text, ''), COALESCE("_permissions"::text, '') FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#
                );
                let row = client
                    .query_opt(&sql, &[&project_id])
                    .await
                    .map_err(|e| format!("select project: {}", pg_err(&e)))?;
                let Some(row) = row else { return Ok(None) };

                let id: String = row.get(0);
                let perms_raw: String = row.get(8);
                let mut read_permissions = parse_read_permissions(&perms_raw);
                if read_permissions.is_empty() {
                    let perms_sql = format!(
                        r#"SELECT "_permission" FROM "{perms_table}" WHERE "_document" = $1 AND "_type" = 'read'"#
                    );
                    if let Ok(rows) = client.query(&perms_sql, &[&id]).await {
                        read_permissions = rows.into_iter().map(|r| r.get(0)).collect();
                    }
                }

                Ok(Some(ProjectRow {
                    context: ProjectContext {
                        id,
                        sequence: row.get(1),
                        created_at: row.get(2),
                        team_id: row.get(3),
                        team_internal_id: row.get(4),
                        region: row.get(5),
                        database: row.get(6),
                        parent_internal_id: String::new(),
                        parent_id: String::new(),
                        environment_id: String::new(),
                        read_permissions,
                    },
                    accessed_at: row.get(7),
                }))
            }
        }
    }

    /// Updates `projects.accessedAt` (`_updatedAt` untouched or updated along with `accessedAt`).
    pub async fn update_project_accessed_at(&self, project_id: &str, now_sql: &str) -> Result<(), String> {
        let table = self.platform_table("projects");
        match &self.platform {
            Backend::Mongo(db) => {
                let now = mongo::date(now_sql)?;
                mongo::update(db, &table, doc! { "_uid": project_id }, doc! { "accessedAt": now, "_updatedAt": now })
                    .await
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                conn.exec_drop(
                    format!("UPDATE `{table}` SET `accessedAt` = ?, `_updatedAt` = ? WHERE `_uid` = ?"),
                    (now_sql, now_sql, project_id),
                )
                .await
                .map_err(|e| format!("update project accessedAt: {e}"))
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                client
                    .execute(
                        &format!(r#"UPDATE "{table}" SET "accessedAt" = $1::text::timestamp, "_updatedAt" = $1::text::timestamp WHERE "_uid" = $2"#),
                        &[&now_sql, &project_id],
                    )
                    .await
                    .map(|_| ())
                    .map_err(|e| format!("update project accessedAt: {}", pg_err(&e)))
            }
        }
    }

    /// Optional Cloud team `accessedAt` update (24h throttled).
    pub async fn update_team_accessed_at_if_stale(
        &self,
        team_id: &str,
        cutoff_sql: &str,
        now_sql: &str,
    ) -> Result<(), String> {
        if team_id.is_empty() {
            return Ok(());
        }
        let table = self.platform_table("teams");
        match &self.platform {
            Backend::Mongo(db) => {
                let now = mongo::date(now_sql)?;
                let filter = doc! { "_uid": team_id, "$or": [{"accessedAt": null}, {"accessedAt": {"$lt": mongo::date(cutoff_sql)?}}] };
                mongo::update(db, &table, filter, doc! { "accessedAt": now, "_updatedAt": now }).await
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                conn.exec_drop(
                    format!(
                        "UPDATE `{table}` SET `accessedAt` = ?, `_updatedAt` = ? \
                         WHERE `_uid` = ? AND (`accessedAt` IS NULL OR `accessedAt` < ?)"
                    ),
                    (now_sql, now_sql, team_id, cutoff_sql),
                )
                .await
                .map_err(|e| format!("update team accessedAt: {e}"))
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                client
                    .execute(
                        &format!(
                            r#"UPDATE "{table}" SET "accessedAt" = $1::text::timestamp, "_updatedAt" = $1::text::timestamp
                               WHERE "_uid" = $2 AND ("accessedAt" IS NULL OR "accessedAt" < $3::text::timestamp)"#
                        ),
                        &[&now_sql, &team_id, &cutoff_sql],
                    )
                    .await
                    .map(|_| ())
                    .map_err(|e| format!("update team accessedAt: {}", pg_err(&e)))
            }
        }
    }

    /// Atomically claims an active one-shot execution schedule (`SELECT ... FOR UPDATE`, sets
    /// `active = false`, commits, and decrypts `data`).
    pub async fn claim_schedule(&self, schedule_id: &str, now_sql: &str) -> Result<Option<ClaimedSchedule>, String> {
        let table = self.platform_table("schedules");
        match &self.platform {
            Backend::Mongo(db) => {
                let now = mongo::date(now_sql)?;
                let row = db
                    .collection::<Document>(&table)
                    .find_one_and_update(
                        doc! { "_uid": schedule_id, "active": true },
                        doc! { "$set": { "active": false, "resourceUpdatedAt": now, "_updatedAt": now } },
                    )
                    .collation(mongo::uid_collation())
                    .await
                    .map_err(mongo::error)?;
                row.map(|r| {
                    self.decode_encrypted_json_object(r.get_str("data").unwrap_or_default())
                        .map(|data| ClaimedSchedule { data })
                })
                .transpose()
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let mut tx = conn
                    .start_transaction(mysql_async::TxOpts::default())
                    .await
                    .map_err(|e| format!("start tx: {e}"))?;
                let row: Option<MysqlRow> = tx
                    .exec_first(
                        format!("SELECT `active`, `data` FROM `{table}` WHERE `_uid` = ? LIMIT 1 FOR UPDATE"),
                        (schedule_id,),
                    )
                    .await
                    .map_err(|e| format!("select schedule for update: {e}"))?;
                let Some(row) = row else {
                    let _ = tx.rollback().await;
                    return Ok(None);
                };
                let active = mysql_bool(&row, 0);
                if !active {
                    let _ = tx.rollback().await;
                    return Ok(None);
                }
                let raw_data = mysql_str(&row, 1);
                tx.exec_drop(
                    format!(
                        "UPDATE `{table}` SET `active` = 0, `resourceUpdatedAt` = ?, `_updatedAt` = ? WHERE `_uid` = ?"
                    ),
                    (now_sql, now_sql, schedule_id),
                )
                .await
                .map_err(|e| format!("claim schedule update: {e}"))?;
                tx.commit().await.map_err(|e| format!("claim schedule commit: {e}"))?;

                let data = self.decode_encrypted_json_object(&raw_data)?;
                Ok(Some(ClaimedSchedule { data }))
            }
            Backend::Postgres { cfg, client } => {
                let mut guard = pg_guard(cfg, client).await?;
                let client = guard.as_mut().expect("pg_guard ensures client");
                let tx = client.transaction().await.map_err(|e| format!("start tx: {}", pg_err(&e)))?;
                let row = tx
                    .query_opt(
                        &format!(r#"SELECT "active", COALESCE("data", '') FROM "{table}" WHERE "_uid" = $1 LIMIT 1 FOR UPDATE"#),
                        &[&schedule_id],
                    )
                    .await
                    .map_err(|e| format!("select schedule for update: {}", pg_err(&e)))?;
                let Some(row) = row else {
                    let _ = tx.rollback().await;
                    return Ok(None);
                };
                let active: bool = row.get(0);
                if !active {
                    let _ = tx.rollback().await;
                    return Ok(None);
                }
                let raw_data: String = row.get(1);
                tx.execute(
                    &format!(
                        r#"UPDATE "{table}" SET "active" = FALSE, "resourceUpdatedAt" = $1::text::timestamp, "_updatedAt" = $1::text::timestamp WHERE "_uid" = $2"#
                    ),
                    &[&now_sql, &schedule_id],
                )
                .await
                .map_err(|e| format!("claim schedule update: {}", pg_err(&e)))?;
                tx.commit().await.map_err(|e| format!("claim schedule commit: {}", pg_err(&e)))?;

                let data = self.decode_encrypted_json_object(&raw_data)?;
                Ok(Some(ClaimedSchedule { data }))
            }
        }
    }

    /// Releases a schedule claim (`active = true`) when publishing the follow-up message fails.
    pub async fn release_schedule(&self, schedule_id: &str, now_sql: &str) -> Result<(), String> {
        let table = self.platform_table("schedules");
        match &self.platform {
            Backend::Mongo(db) => {
                let now = mongo::date(now_sql)?;
                mongo::update(
                    db,
                    &table,
                    doc! { "_uid": schedule_id },
                    doc! { "active": true, "resourceUpdatedAt": now, "_updatedAt": now },
                )
                .await
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                conn.exec_drop(
                    format!(
                        "UPDATE `{table}` SET `active` = 1, `resourceUpdatedAt` = ?, `_updatedAt` = ? WHERE `_uid` = ?"
                    ),
                    (now_sql, now_sql, schedule_id),
                )
                .await
                .map_err(|e| format!("release schedule: {e}"))
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                client
                    .execute(
                        &format!(
                            r#"UPDATE "{table}" SET "active" = TRUE, "resourceUpdatedAt" = $1::text::timestamp, "_updatedAt" = $1::text::timestamp WHERE "_uid" = $2"#
                        ),
                        &[&now_sql, &schedule_id],
                    )
                    .await
                    .map(|_| ())
                    .map_err(|e| format!("release schedule: {}", pg_err(&e)))
            }
        }
    }

    /// Deletes a claimed schedule row (and its `_perms` rows).
    pub async fn delete_schedule(&self, schedule_id: &str) -> Result<bool, String> {
        let table = self.platform_table("schedules");
        let perms_table = self.platform_table("schedules_perms");
        match &self.platform {
            Backend::Mongo(db) => {
                let result = db
                    .collection::<Document>(&table)
                    .delete_one(doc! { "_uid": schedule_id })
                    .collation(mongo::uid_collation())
                    .await
                    .map_err(mongo::error)?;
                Ok(result.deleted_count > 0)
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                conn.exec_drop(format!("DELETE FROM `{table}` WHERE `_uid` = ?"), (schedule_id,))
                    .await
                    .map_err(|e| format!("delete schedule: {e}"))?;
                let affected = conn.affected_rows();
                let _ =
                    conn.exec_drop(format!("DELETE FROM `{perms_table}` WHERE `_document` = ?"), (schedule_id,)).await;
                Ok(affected > 0)
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let affected = client
                    .execute(&format!(r#"DELETE FROM "{table}" WHERE "_uid" = $1"#), &[&schedule_id])
                    .await
                    .map_err(|e| format!("delete schedule: {e}"))?;
                let _ = client
                    .execute(&format!(r#"DELETE FROM "{perms_table}" WHERE "_document" = $1"#), &[&schedule_id])
                    .await;
                Ok(affected > 0)
            }
        }
    }

    fn resolve_project_shard<'a>(&'a self, project: &'a ProjectContext) -> Result<ProjectTarget<'a>, String> {
        let (pool_name, namespace, shared) =
            resolve_shard_target(&project.database, &project.sequence, &self.shared_tables, &self.migration_mapping)?;
        let backend = self
            .shards
            .get(&pool_name)
            .or_else(|| self.shards.get("database_db_main"))
            .ok_or_else(|| format!("unknown project database pool '{pool_name}'"))?;
        let tenant = shared.then_some(project.sequence.as_str());
        if tenant == Some("") {
            return Err("missing project sequence for shared database".into());
        }
        Ok(ProjectTarget { backend, namespace, tenant })
    }

    /// Reads a user (`$id`, `$sequence`, `name`, `email`, `type`) from the project database.
    pub async fn get_user(&self, project: &ProjectContext, user_id: &str) -> Result<Option<UserContext>, String> {
        if user_id.is_empty() {
            return Ok(None);
        }
        let target = self.resolve_project_shard(project)?;
        let table = target.table("users");
        match target.backend {
            Backend::Mongo(db) => mongo::by_id(db, &table, user_id, target.tenant)
                .await?
                .map(|row| mongo::payload(row).map(|p| UserContext::from_json(&p)))
                .transpose(),
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                let row: Option<MysqlRow> = if let Some(tenant) = target.numeric_tenant::<i64>()? {
                    conn.exec_first(
                        format!(
                            "SELECT `_uid`, `_id`, `name`, `email` FROM `{table}` WHERE `_uid` = ? AND `_tenant` = ? LIMIT 1"
                        ),
                        (user_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_first(
                        format!("SELECT `_uid`, `_id`, `name`, `email` FROM `{table}` WHERE `_uid` = ? LIMIT 1"),
                        (user_id,),
                    )
                    .await
                }
                .map_err(|e| format!("select user: {e}"))?;
                Ok(row.map(|r| UserContext {
                    id: mysql_str(&r, 0),
                    sequence: mysql_str(&r, 1),
                    name: mysql_str(&r, 2),
                    email: mysql_str(&r, 3),
                    kind: String::new(),
                }))
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let row = if let Some(tenant) = target.numeric_tenant::<i32>()? {
                    client
                        .query_opt(
                            &format!(r#"SELECT "_uid"::text, "_id"::text, COALESCE("name", ''), COALESCE("email", '') FROM "{table}" WHERE "_uid" = $1 AND "_tenant" = $2 LIMIT 1"#),
                            &[&user_id, &tenant],
                        )
                        .await
                } else {
                    client
                        .query_opt(
                            &format!(r#"SELECT "_uid"::text, "_id"::text, COALESCE("name", ''), COALESCE("email", '') FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#),
                            &[&user_id],
                        )
                        .await
                }
                .map_err(|e| format!("select user: {e}"))?;
                Ok(row.map(|r| UserContext {
                    id: r.get(0),
                    sequence: r.get(1),
                    name: r.get(2),
                    email: r.get(3),
                    kind: String::new(),
                }))
            }
        }
    }

    /// Reads a full function document (including decrypted `vars` and `varsProject`) from the
    /// project database.
    pub async fn get_function(
        &self,
        project: &ProjectContext,
        function_id: &str,
    ) -> Result<Option<FunctionRecord>, String> {
        if function_id.is_empty() {
            return Ok(None);
        }
        let target = self.resolve_project_shard(project)?;
        let fn_table = target.table("functions");
        let vars_table = target.table("variables");

        let mut func = match target.backend {
            Backend::Mongo(db) => {
                let Some(row) = mongo::by_id(db, &fn_table, function_id, target.tenant).await? else { return Ok(None) };
                let mut function = FunctionRecord::from_json(&mongo::payload(row)?).ok_or("missing function id")?;
                // PHP resolves varsProject and vars independently, each capped at APP_LIMIT_SUBQUERY.
                for (filter, values) in [
                    (doc! { "resourceType": "project" }, &mut function.vars_project),
                    (doc! { "resourceType": "function", "resourceInternalId": &function.sequence }, &mut function.vars),
                ] {
                    let mut variables = db
                        .collection::<Document>(&vars_table)
                        .find(mongo::scope(filter, target.tenant))
                        .projection(doc! { "key": 1, "value": 1 })
                        .sort(doc! { "_id": 1 })
                        .limit(1000)
                        .await
                        .map_err(mongo::error)?;
                    while variables.advance().await.map_err(mongo::error)? {
                        let row = variables.deserialize_current().map_err(mongo::error)?;
                        let key = row.get_str("key").map_err(mongo::error)?.into();
                        let value = self.decrypt_or_plain(row.get_str("value").map_err(mongo::error)?);
                        values.push((key, value));
                    }
                }
                function
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                let cols = "`_uid`, `_id`, `name`, `deploymentId`, `runtime`, `version`, `timeout`, `logging`, `runtimeSpecification`, `scopes`";
                let row: Option<MysqlRow> = if let Some(tenant) = target.numeric_tenant::<i64>()? {
                    conn.exec_first(
                        format!("SELECT {cols} FROM `{fn_table}` WHERE `_uid` = ? AND `_tenant` = ? LIMIT 1"),
                        (function_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_first(format!("SELECT {cols} FROM `{fn_table}` WHERE `_uid` = ? LIMIT 1"), (function_id,))
                        .await
                }
                .map_err(|e| format!("select function: {e}"))?;
                let Some(row) = row else { return Ok(None) };

                let seq = mysql_str(&row, 1);
                let mut f = FunctionRecord {
                    id: mysql_str(&row, 0),
                    sequence: seq.clone(),
                    name: mysql_str(&row, 2),
                    deployment_id: mysql_str(&row, 3),
                    runtime: mysql_str(&row, 4),
                    version: non_empty_or(mysql_str(&row, 5), "v2"),
                    timeout: mysql_u64(&row, 6, 900),
                    logging: mysql_bool_default(&row, 7, true),
                    runtime_specification: mysql_str(&row, 8),
                    scopes: parse_string_list(&mysql_str(&row, 9)),
                    vars_project: Vec::new(),
                    vars: Vec::new(),
                };

                // Load project variables (`resourceType = 'project'`) and function variables
                // (`resourceType = 'function' AND resourceInternalId = seq`).
                let var_rows: Vec<MysqlRow> = if let Some(tenant) = target.numeric_tenant::<i64>()? {
                    conn.exec(
                        format!(
                            "SELECT `resourceType`, `key`, `value` FROM `{vars_table}` \
                             WHERE `_tenant` = ? AND (`resourceType` = 'project' OR (`resourceType` = 'function' AND `resourceInternalId` = ?)) \
                             LIMIT 2000"
                        ),
                        (tenant, &seq),
                    )
                    .await
                } else {
                    conn.exec(
                        format!(
                            "SELECT `resourceType`, `key`, `value` FROM `{vars_table}` \
                             WHERE (`resourceType` = 'project' OR (`resourceType` = 'function' AND `resourceInternalId` = ?)) \
                             LIMIT 2000"
                        ),
                        (&seq,),
                    )
                    .await
                }
                .map_err(|e| format!("select variables: {e}"))?;

                for vr in var_rows {
                    let rt = mysql_str(&vr, 0);
                    let key = mysql_str(&vr, 1);
                    let raw_val = mysql_str(&vr, 2);
                    let val = self.decrypt_or_plain(&raw_val);
                    if rt == "project" {
                        f.vars_project.push((key, val));
                    } else {
                        f.vars.push((key, val));
                    }
                }
                f
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let cols = r#""_uid"::text, "_id"::text, COALESCE("name", ''), COALESCE("deploymentId", ''), COALESCE("runtime", ''), COALESCE("version", 'v2'), COALESCE("timeout", 900)::bigint, COALESCE("logging", true), COALESCE("runtimeSpecification", ''), COALESCE("scopes"::text, '[]')"#;
                let row = if let Some(tenant) = target.numeric_tenant::<i32>()? {
                    client
                        .query_opt(
                            &format!(r#"SELECT {cols} FROM "{fn_table}" WHERE "_uid" = $1 AND "_tenant" = $2 LIMIT 1"#),
                            &[&function_id, &tenant],
                        )
                        .await
                } else {
                    client
                        .query_opt(
                            &format!(r#"SELECT {cols} FROM "{fn_table}" WHERE "_uid" = $1 LIMIT 1"#),
                            &[&function_id],
                        )
                        .await
                }
                .map_err(|e| format!("select function: {}", pg_err(&e)))?;
                let Some(row) = row else { return Ok(None) };

                let seq: String = row.get(1);
                let timeout_i64: i64 = row.get(6);
                let mut f = FunctionRecord {
                    id: row.get(0),
                    sequence: seq.clone(),
                    name: row.get(2),
                    deployment_id: row.get(3),
                    runtime: row.get(4),
                    version: non_empty_or(row.get(5), "v2"),
                    timeout: timeout_i64.max(0) as u64,
                    logging: row.get(7),
                    runtime_specification: row.get(8),
                    scopes: parse_string_list(&row.get::<_, String>(9)),
                    vars_project: Vec::new(),
                    vars: Vec::new(),
                };

                let var_rows = if let Some(tenant) = target.numeric_tenant::<i32>()? {
                    client
                        .query(
                            &format!(
                                r#"SELECT COALESCE("resourceType", ''), COALESCE("key", ''), COALESCE("value", '') FROM "{vars_table}"
                                   WHERE "_tenant" = $1 AND ("resourceType" = 'project' OR ("resourceType" = 'function' AND "resourceInternalId" = $2)) LIMIT 2000"#
                            ),
                            &[&tenant, &seq],
                        )
                        .await
                } else {
                    client
                        .query(
                            &format!(
                                r#"SELECT COALESCE("resourceType", ''), COALESCE("key", ''), COALESCE("value", '') FROM "{vars_table}"
                                   WHERE ("resourceType" = 'project' OR ("resourceType" = 'function' AND "resourceInternalId" = $1)) LIMIT 2000"#
                            ),
                            &[&seq],
                        )
                        .await
                }
                .map_err(|e| format!("select variables: {}", pg_err(&e)))?;

                for vr in var_rows {
                    let rt: String = vr.get(0);
                    let key: String = vr.get(1);
                    let raw_val: String = vr.get(2);
                    let val = self.decrypt_or_plain(&raw_val);
                    if rt == "project" {
                        f.vars_project.push((key, val));
                    } else {
                        f.vars.push((key, val));
                    }
                }
                f
            }
        };

        // Ensure sensible default timeout when stored as 0 or empty.
        if func.timeout == 0 {
            func.timeout = 900;
        }
        Ok(Some(func))
    }

    /// Paginates functions whose `events` array overlaps `events` (`Query::containsAny('events', ...)`),
    /// ordered by `_id ASC` (`$sequence`).
    pub async fn find_functions_by_events(
        &self,
        project: &ProjectContext,
        events: &[String],
        limit: usize,
        offset: usize,
    ) -> Result<Vec<(String, Vec<String>)>, String> {
        if events.is_empty() {
            return Ok(Vec::new());
        }
        let target = self.resolve_project_shard(project)?;
        let table = target.table("functions");

        match target.backend {
            Backend::Mongo(db) => {
                let filter = mongo::scope(doc! { "events": { "$in": events } }, target.tenant);
                let mut cursor = db
                    .collection::<Document>(&table)
                    .find(filter)
                    .projection(doc! { "_uid": 1, "events": 1 })
                    .sort(doc! { "_id": 1 })
                    .limit(limit as i64)
                    .skip(offset as u64)
                    .await
                    .map_err(mongo::error)?;
                let mut functions = Vec::new();
                while cursor.advance().await.map_err(mongo::error)? {
                    let row = cursor.deserialize_current().map_err(mongo::error)?;
                    let events = row
                        .get_array("events")
                        .map_err(mongo::error)?
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect();
                    functions.push((row.get_str("_uid").map_err(mongo::error)?.into(), events));
                }
                Ok(functions)
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                let mut conds = Vec::with_capacity(events.len());
                let mut params: Vec<MysqlValue> = Vec::new();
                if let Some(tenant) = target.numeric_tenant::<i64>()? {
                    params.push(MysqlValue::Int(tenant));
                }
                for ev in events {
                    conds.push("JSON_CONTAINS(`events`, ?)");
                    let encoded = serde_json::to_string(ev).unwrap_or_else(|_| "\"\"".to_owned());
                    params.push(MysqlValue::Bytes(encoded.into_bytes()));
                }
                params.push(MysqlValue::UInt(limit as u64));
                params.push(MysqlValue::UInt(offset as u64));

                let where_clause = if target.tenant.is_some() {
                    format!("`_tenant` = ? AND ({})", conds.join(" OR "))
                } else {
                    conds.join(" OR ")
                };
                let sql = format!(
                    "SELECT `_uid`, `events` FROM `{table}` WHERE {where_clause} ORDER BY `_id` ASC LIMIT ? OFFSET ?"
                );
                let rows: Vec<MysqlRow> =
                    conn.exec(sql, params).await.map_err(|e| format!("find functions by events: {e}"))?;
                Ok(rows.into_iter().map(|r| (mysql_str(&r, 0), parse_string_list(&mysql_str(&r, 1)))).collect())
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let events_slice: Vec<&str> = events.iter().map(String::as_str).collect();
                let limit_i64 = limit as i64;
                let offset_i64 = offset as i64;
                let rows = if let Some(tenant) = target.numeric_tenant::<i32>()? {
                    client
                        .query(
                            &format!(
                                r#"SELECT "_uid"::text, COALESCE("events"::text, '[]') FROM "{table}"
                                   WHERE "_tenant" = $1 AND NULLIF("events"::text, '')::jsonb ?| $2
                                   ORDER BY "_id" ASC LIMIT $3 OFFSET $4"#
                            ),
                            &[&tenant, &events_slice, &limit_i64, &offset_i64],
                        )
                        .await
                } else {
                    client
                        .query(
                            &format!(
                                r#"SELECT "_uid"::text, COALESCE("events"::text, '[]') FROM "{table}"
                                   WHERE NULLIF("events"::text, '')::jsonb ?| $1
                                   ORDER BY "_id" ASC LIMIT $2 OFFSET $3"#
                            ),
                            &[&events_slice, &limit_i64, &offset_i64],
                        )
                        .await
                }
                .map_err(|e| format!("find functions by events: {}", pg_err(&e)))?;
                Ok(rows
                    .into_iter()
                    .map(|r| (r.get::<_, String>(0), parse_string_list(&r.get::<_, String>(1))))
                    .collect())
            }
        }
    }

    /// Reads a deployment row from the project database.
    pub async fn get_deployment(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
    ) -> Result<Option<DeploymentPayload>, String> {
        if deployment_id.is_empty() {
            return Ok(None);
        }
        let target = self.resolve_project_shard(project)?;
        let table = target.table("deployments");
        match target.backend {
            Backend::Mongo(db) => {
                let Some(row) = mongo::by_id(db, &table, deployment_id, target.tenant).await? else { return Ok(None) };
                Ok(DeploymentPayload::from_json(&mongo::payload(row)?))
            }
            Backend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                let cols = "`_uid`, `_id`, `resourceId`, `status`, `buildPath`, `entrypoint`, `startCommand`, `type`, \
                    `providerRepositoryName`, `providerRepositoryOwner`, `providerRepositoryUrl`, \
                    `providerBranch`, `providerBranchUrl`, `providerCommitHash`, `providerCommitMessage`, `providerCommitUrl`, \
                    `providerCommitAuthor`, `providerCommitAuthorUrl`";
                let row: Option<MysqlRow> = if let Some(tenant) = target.numeric_tenant::<i64>()? {
                    conn.exec_first(
                        format!("SELECT {cols} FROM `{table}` WHERE `_uid` = ? AND `_tenant` = ? LIMIT 1"),
                        (deployment_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_first(format!("SELECT {cols} FROM `{table}` WHERE `_uid` = ? LIMIT 1"), (deployment_id,))
                        .await
                }
                .map_err(|e| format!("select deployment: {e}"))?;
                Ok(row.map(|r| DeploymentPayload {
                    id: mysql_str(&r, 0),
                    sequence: mysql_str(&r, 1),
                    resource_id: mysql_str(&r, 2),
                    status: mysql_str(&r, 3),
                    build_path: mysql_str(&r, 4),
                    entrypoint: mysql_str(&r, 5),
                    start_command: mysql_str(&r, 6),
                    deploy_type: mysql_str(&r, 7),
                    provider_repository_id: String::new(),
                    provider_repository_name: mysql_str(&r, 8),
                    provider_repository_owner: mysql_str(&r, 9),
                    provider_repository_url: mysql_str(&r, 10),
                    provider_branch: mysql_str(&r, 11),
                    provider_branch_url: mysql_str(&r, 12),
                    provider_commit_hash: mysql_str(&r, 13),
                    provider_commit_message: mysql_str(&r, 14),
                    provider_commit_url: mysql_str(&r, 15),
                    provider_commit_author: mysql_str(&r, 16),
                    provider_commit_author_url: mysql_str(&r, 17),
                    provider_root_directory: String::new(),
                }))
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let cols = r#""_uid"::text, "_id"::text, COALESCE("resourceId", ''), COALESCE("status", ''), COALESCE("buildPath", ''), COALESCE("entrypoint", ''), COALESCE("startCommand", ''), COALESCE("type", ''), COALESCE("providerRepositoryName", ''), COALESCE("providerRepositoryOwner", ''), COALESCE("providerRepositoryUrl", ''), COALESCE("providerBranch", ''), COALESCE("providerBranchUrl", ''), COALESCE("providerCommitHash", ''), COALESCE("providerCommitMessage", ''), COALESCE("providerCommitUrl", ''), COALESCE("providerCommitAuthor", ''), COALESCE("providerCommitAuthorUrl", '')"#;
                let row = if let Some(tenant) = target.numeric_tenant::<i32>()? {
                    client
                        .query_opt(
                            &format!(r#"SELECT {cols} FROM "{table}" WHERE "_uid" = $1 AND "_tenant" = $2 LIMIT 1"#),
                            &[&deployment_id, &tenant],
                        )
                        .await
                } else {
                    client
                        .query_opt(
                            &format!(r#"SELECT {cols} FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#),
                            &[&deployment_id],
                        )
                        .await
                }
                .map_err(|e| format!("select deployment: {}", pg_err(&e)))?;
                Ok(row.map(|r| DeploymentPayload {
                    id: r.get(0),
                    sequence: r.get(1),
                    resource_id: r.get(2),
                    status: r.get(3),
                    build_path: r.get(4),
                    entrypoint: r.get(5),
                    start_command: r.get(6),
                    deploy_type: r.get(7),
                    provider_repository_id: String::new(),
                    provider_repository_name: r.get(8),
                    provider_repository_owner: r.get(9),
                    provider_repository_url: r.get(10),
                    provider_branch: r.get(11),
                    provider_branch_url: r.get(12),
                    provider_commit_hash: r.get(13),
                    provider_commit_message: r.get(14),
                    provider_commit_url: r.get(15),
                    provider_commit_author: r.get(16),
                    provider_commit_author_url: r.get(17),
                    provider_root_directory: String::new(),
                }))
            }
        }
    }

    pub async fn get_deployment_environment(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
    ) -> Result<Vec<(String, String)>, environment::Failure> {
        if deployment_id.is_empty() {
            return Ok(Vec::new());
        }
        let target = self.resolve_project_shard(project).map_err(environment::Failure::Query)?;
        let table = target.table("deployments");
        let stored: Option<String> = match target.backend {
            Backend::Mongo(db) => {
                let row = mongo::by_id(db, &table, deployment_id, target.tenant)
                    .await
                    .map_err(|e| environment::Failure::Query(format!("select deployment environment: {e}")))?;
                mongo_environment(row.as_ref().and_then(|row| row.get("environment")))?
            }
            Backend::Mysql(pool) => {
                let mut connection =
                    pool.get_conn().await.map_err(|e| environment::Failure::Query(format!("project db conn: {e}")))?;
                let row: Result<Option<MysqlRow>, mysql_async::Error> = if let Some(tenant) =
                    target.numeric_tenant::<i64>().map_err(environment::Failure::Query)?
                {
                    connection
                        .exec_first(
                            format!("SELECT `environment` FROM `{table}` WHERE `_uid` = ? AND `_tenant` = ? LIMIT 1"),
                            (deployment_id, tenant),
                        )
                        .await
                } else {
                    connection
                        .exec_first(
                            format!("SELECT `environment` FROM `{table}` WHERE `_uid` = ? LIMIT 1"),
                            (deployment_id,),
                        )
                        .await
                };
                mysql_environment(row.map(|row| row.map(|row| mysql_str(&row, 0))))?
            }
            Backend::Postgres { cfg, client } => {
                let guard = pg_guard(cfg, client).await.map_err(environment::Failure::Query)?;
                let client = guard.as_ref().expect("pg_guard ensures client");
                let row = if let Some(tenant) = target.numeric_tenant::<i32>().map_err(environment::Failure::Query)? {
                    client
                        .query_opt(
                            &format!(
                                r#"SELECT COALESCE("environment", '') FROM "{table}" WHERE "_uid" = $1 AND "_tenant" = $2 LIMIT 1"#
                            ),
                            &[&deployment_id, &tenant],
                        )
                        .await
                } else {
                    client
                        .query_opt(
                            &format!(r#"SELECT COALESCE("environment", '') FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#),
                            &[&deployment_id],
                        )
                        .await
                };
                postgres_environment(row.map(|row| row.map(|row| row.get(0))))?
            }
        };
        decode_environment(stored, |stored| {
            decrypt_openssl_aes128_gcm(stored, |version| self.keys.versions.get(version).cloned())
        })
    }

    fn decrypt_or_plain(&self, stored: &str) -> String {
        decrypt_openssl_aes128_gcm(stored, |ver| self.keys.versions.get(ver).cloned())
            .unwrap_or_else(|| stored.to_owned())
    }

    fn decode_encrypted_json_object(&self, stored: &str) -> Result<Map<String, Value>, String> {
        let plain = self.decrypt_or_plain(stored);
        if plain.trim().is_empty() {
            return Ok(Map::new());
        }
        match serde_json::from_str::<Value>(&plain) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Ok(Map::new()),
            Err(e) => Err(format!("invalid schedule data JSON: {e}")),
        }
    }
}

const MYSQL_UNKNOWN_COLUMN: u16 = 1054;

fn mysql_environment(
    result: Result<Option<String>, mysql_async::Error>,
) -> Result<Option<String>, environment::Failure> {
    match result {
        Ok(stored) => Ok(stored),
        Err(mysql_async::Error::Server(error)) if error.code == MYSQL_UNKNOWN_COLUMN => Ok(None),
        Err(error) => Err(environment::Failure::Query(format!("select deployment environment: {error}"))),
    }
}

fn postgres_environment(
    result: Result<Option<String>, tokio_postgres::Error>,
) -> Result<Option<String>, environment::Failure> {
    match result {
        Ok(stored) => Ok(stored),
        Err(error) if is_undefined_column(error.code()) => Ok(None),
        Err(error) => Err(environment::Failure::Query(format!("select deployment environment: {}", pg_err(&error)))),
    }
}

fn mongo_environment(stored: Option<&Bson>) -> Result<Option<String>, environment::Failure> {
    match stored {
        None | Some(Bson::Null) => Ok(None),
        Some(Bson::String(stored)) => Ok(Some(stored.clone())),
        Some(_) => Err(environment::Failure::Unreadable("deployment environment is not a string".to_owned())),
    }
}

fn is_undefined_column(code: Option<&SqlState>) -> bool {
    code == Some(&SqlState::UNDEFINED_COLUMN)
}

fn decode_environment(
    stored: Option<String>,
    decrypt: impl Fn(&str) -> Option<String>,
) -> Result<Vec<(String, String)>, environment::Failure> {
    let Some(stored) = stored.filter(|stored| !stored.is_empty()) else {
        return Ok(Vec::new());
    };
    let plain = decrypt(&stored)
        .ok_or_else(|| environment::Failure::Unreadable("deployment environment could not be decrypted".to_owned()))?;
    environment::parse(&plain).map_err(environment::Failure::Unreadable)
}

struct ProjectTarget<'a> {
    backend: &'a Backend,
    namespace: String,
    tenant: Option<&'a str>,
}

impl ProjectTarget<'_> {
    fn numeric_tenant<T: std::str::FromStr>(&self) -> Result<Option<T>, String> {
        self.tenant.map(|s| s.parse().map_err(|_| format!("invalid numeric project sequence '{s}'"))).transpose()
    }

    fn table(&self, collection: &str) -> String {
        format!("{}_{}", self.namespace, collection)
    }
}

/// Resolves a project's `database` attribute (`appwrite://database_foo?namespace=_1` or `database_foo`)
/// into `(pool_name, table_namespace, is_shared_tables)`.
pub fn resolve_shard_target(
    project_database: &str,
    project_sequence: &str,
    shared_tables: &[String],
    migration_mapping: &HashMap<String, String>,
) -> Result<(String, String, bool), String> {
    let raw = if project_database.is_empty() { "database_db_main" } else { project_database };
    let dsn = Dsn::parse(raw)
        .or_else(|_| Dsn::parse(&format!("mysql://{raw}")))
        .map_err(|e| format!("invalid project database DSN '{raw}': {e}"))?;
    let host = dsn.host();
    let mut pool_name = if host.starts_with("database_") { host.to_owned() } else { format!("database_{host}") };
    if let Some(mapped) = migration_mapping.get(&pool_name) {
        pool_name = mapped.clone();
    }
    let shared = shared_tables.iter().any(|s| s == &pool_name);
    let namespace = if shared {
        match dsn.param("namespace") {
            Ok(Some(ns)) => String::from_utf8_lossy(ns).into_owned(),
            _ => String::new(),
        }
    } else {
        format!("_{project_sequence}")
    };
    Ok((pool_name, namespace, shared))
}

#[derive(Deserialize)]
struct OpenSslEnvelope {
    data: String,
    method: String,
    iv: String,
    tag: String,
    version: Value,
}

/// Decrypts an Appwrite `encrypt` database filter value (`aes-128-gcm` JSON envelope).
pub fn decrypt_openssl_aes128_gcm(stored: &str, lookup_key: impl Fn(&str) -> Option<String>) -> Option<String> {
    let env: OpenSslEnvelope = serde_json::from_str(stored).ok()?;
    if env.method != "aes-128-gcm" {
        return None;
    }
    let version = match &env.version {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let key_str = lookup_key(&version)?;
    let mut key_bytes = [0u8; 16];
    let raw = key_str.as_bytes();
    let n = raw.len().min(16);
    key_bytes[..n].copy_from_slice(&raw[..n]);
    let cipher = Aes128Gcm::new(&key_bytes.into());
    let iv = hex::decode(&env.iv).ok()?;
    let tag = hex::decode(&env.tag).ok()?;
    if iv.len() != 12 || tag.len() != 16 {
        return None;
    }
    let mut buf = base64::engine::general_purpose::STANDARD.decode(env.data.as_bytes()).ok()?;
    cipher.decrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buf, Tag::from_slice(&tag)).ok()?;
    String::from_utf8(buf).ok()
}

/// Extracts `read("...")` roles from a JSON array of Appwrite permission strings.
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

fn parse_string_list(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(items)) => items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    }
}

fn non_empty_or(s: String, fallback: &str) -> String {
    if s.is_empty() { fallback.to_owned() } else { s }
}

fn mysql_str(row: &MysqlRow, idx: usize) -> String {
    match row.as_ref(idx) {
        Some(MysqlValue::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
        Some(MysqlValue::Int(i)) => i.to_string(),
        Some(MysqlValue::UInt(u)) => u.to_string(),
        Some(MysqlValue::Float(f)) => f.to_string(),
        Some(MysqlValue::Double(d)) => d.to_string(),
        Some(MysqlValue::Date(y, m, d, h, min, s, us)) => {
            if *us > 0 {
                format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{:03}+00:00", us / 1000)
            } else {
                format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.000+00:00")
            }
        }
        _ => String::new(),
    }
}

fn mysql_u64(row: &MysqlRow, idx: usize, default: u64) -> u64 {
    match row.as_ref(idx) {
        Some(MysqlValue::Int(i)) if *i >= 0 => *i as u64,
        Some(MysqlValue::UInt(u)) => *u,
        Some(MysqlValue::Bytes(b)) => String::from_utf8_lossy(b).parse().unwrap_or(default),
        _ => default,
    }
}

fn mysql_bool(row: &MysqlRow, idx: usize) -> bool {
    mysql_bool_default(row, idx, false)
}

fn mysql_bool_default(row: &MysqlRow, idx: usize, default: bool) -> bool {
    match row.as_ref(idx) {
        Some(MysqlValue::Int(i)) => *i != 0,
        Some(MysqlValue::UInt(u)) => *u != 0,
        Some(MysqlValue::Bytes(b)) => b != b"0" && !b.is_empty() && !b.eq_ignore_ascii_case(b"false"),
        Some(MysqlValue::NULL) | None => default,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mysql_server_error(code: u16) -> mysql_async::Error {
        mysql_async::Error::Server(mysql_async::ServerError {
            code,
            message: "server error".to_owned(),
            state: "42S22".to_owned(),
        })
    }

    #[test]
    fn a_missing_mysql_column_reads_as_no_environment() {
        assert_eq!(mysql_environment(Err(mysql_server_error(MYSQL_UNKNOWN_COLUMN))), Ok(None));
    }

    #[test]
    fn any_other_mysql_failure_is_an_error() {
        for error in [
            mysql_server_error(1146),
            mysql_server_error(1205),
            mysql_async::Error::Io(mysql_async::IoError::Io(std::io::Error::other("reset"))),
        ] {
            let result = mysql_environment(Err(error));
            assert!(
                matches!(result, Err(environment::Failure::Query(_))),
                "{result:?} must be retried, not fall back to the production variables"
            );
        }
    }

    #[test]
    fn a_mysql_row_passes_through() {
        assert_eq!(mysql_environment(Ok(Some("stored".to_owned()))), Ok(Some("stored".to_owned())));
        assert_eq!(mysql_environment(Ok(None)), Ok(None));
    }

    #[test]
    fn only_an_undefined_postgres_column_reads_as_no_environment() {
        assert!(is_undefined_column(Some(&SqlState::from_code("42703"))));
        for code in [SqlState::UNDEFINED_TABLE, SqlState::T_R_SERIALIZATION_FAILURE, SqlState::ADMIN_SHUTDOWN] {
            assert!(!is_undefined_column(Some(&code)), "{code:?} must be an error");
        }
        assert!(!is_undefined_column(None), "a connection failure has no SQLSTATE and must be an error");
    }

    #[test]
    fn a_missing_mongo_field_reads_as_no_environment() {
        assert_eq!(mongo_environment(None), Ok(None));
        assert_eq!(mongo_environment(Some(&Bson::Null)), Ok(None));
        assert_eq!(mongo_environment(Some(&Bson::String("stored".to_owned()))), Ok(Some("stored".to_owned())));
    }

    #[test]
    fn a_non_string_mongo_environment_is_unreadable() {
        let result = mongo_environment(Some(&Bson::Int32(1)));
        assert!(
            matches!(result, Err(environment::Failure::Unreadable(_))),
            "a non-string Mongo environment must be refused, got {result:?}"
        );
    }

    #[test]
    fn an_unset_environment_is_empty() {
        let never = |_: &str| -> Option<String> { panic!("an unset value must not be decrypted") };
        assert_eq!(decode_environment(None, never), Ok(Vec::new()));
        assert_eq!(decode_environment(Some(String::new()), never), Ok(Vec::new()));
    }

    #[test]
    fn an_undecryptable_environment_is_an_error() {
        let result = decode_environment(Some("ciphertext".to_owned()), |_| None);
        assert!(
            matches!(result, Err(environment::Failure::Unreadable(_))),
            "a value the keys cannot open must fail the execution, not fall back to the production variables"
        );
    }

    #[test]
    fn an_unparseable_environment_is_an_error() {
        for plain in ["{not json", "\"text\"", "5"] {
            let result = decode_environment(Some("ciphertext".to_owned()), |_| Some(plain.to_owned()));
            assert!(
                matches!(result, Err(environment::Failure::Unreadable(_))),
                "{plain} must fail the execution, not fall back to the production variables"
            );
        }
    }

    #[test]
    fn a_decrypted_environment_is_parsed() {
        let result = decode_environment(Some("ciphertext".to_owned()), |_| {
            Some(r#"{"DATABASE_URL":"postgres://branch"}"#.to_owned())
        });
        assert_eq!(result, Ok(vec![("DATABASE_URL".to_owned(), "postgres://branch".to_owned())]));
    }

    #[test]
    fn decrypts_php_openssl_aes_128_gcm_envelope() {
        let mut key_bytes = [0u8; 16];
        key_bytes[..11].copy_from_slice(b"secret-key!");
        let cipher = Aes128Gcm::new(&key_bytes.into());
        let iv = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let mut buf = b"hello-secret-value".to_vec();
        let tag = cipher.encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buf).unwrap();
        let envelope = serde_json::json!({
            "data": base64::engine::general_purpose::STANDARD.encode(&buf),
            "method": "aes-128-gcm",
            "iv": hex::encode(iv),
            "tag": hex::encode(tag),
            "version": "1",
        })
        .to_string();

        let decrypted =
            decrypt_openssl_aes128_gcm(&envelope, |v| (v == "1").then(|| "secret-key!".to_owned())).unwrap();
        assert_eq!(decrypted, "hello-secret-value");
        assert!(decrypt_openssl_aes128_gcm(&envelope, |_| Some("wrong-key!".to_owned())).is_none());
    }

    #[test]
    fn resolves_shared_dedicated_and_migrated_project_shards() {
        let shared = vec!["database_db_fra1".to_owned()];
        let mapping = HashMap::from([("database_db_old".to_owned(), "database_db_fra1".to_owned())]);

        let (pool, ns, is_shared) =
            resolve_shard_target("appwrite://database_db_fra1?namespace=_1", "42", &shared, &mapping).unwrap();
        assert_eq!((pool.as_str(), ns.as_str(), is_shared), ("database_db_fra1", "_1", true));

        let (pool, ns, is_shared) = resolve_shard_target("db_old", "42", &shared, &mapping).unwrap();
        assert_eq!((pool.as_str(), ns.as_str(), is_shared), ("database_db_fra1", "", true));

        let (pool, ns, is_shared) = resolve_shard_target("database_db_main", "42", &shared, &mapping).unwrap();
        assert_eq!((pool.as_str(), ns.as_str(), is_shared), ("database_db_main", "_42", false));

        let (pool, ns, is_shared) =
            resolve_shard_target("appwrite://database_db_main", "42", &shared, &mapping).unwrap();
        assert_eq!((pool.as_str(), ns.as_str(), is_shared), ("database_db_main", "_42", false));
    }

    #[test]
    fn extracts_read_permissions_only() {
        let perms = parse_read_permissions(r#"["read(\"team:t1\")","write(\"team:t1\")","read(\"user:u2\")"]"#);
        assert_eq!(perms, vec!["team:t1", "user:u2"]);
    }
}
