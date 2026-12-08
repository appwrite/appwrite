//! Platform and project SQL queries + Utopia Database cache invalidation for `worker-screenshots`.
//!
//! Supports both MySQL/MariaDB (`mysql_async`, Appwrite Cloud & MySQL CE installs) and PostgreSQL
//! (`tokio-postgres`, default CE installs), as well as shared tables (`_tenant`) and sharded
//! project databases (`_APP_CONNECTIONS_DB_PROJECT` + `_APP_DATABASE_MIGRATION_MAPPING`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use mysql_async::prelude::*;
use mysql_async::{OptsBuilder as MysqlOpts, Pool as MysqlPool, Row as MysqlRow, Value as MysqlValue};
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use tokio::sync::Mutex;
use tokio_postgres::{Client as PgClient, NoTls, Row as PgRow};
use utopia_cache::Cache;
use utopia_database::datetime;
use utopia_dsn::Dsn;

use crate::config::{Config, dsn_schema};

/// Project context carried in the `v1-screenshots` queue message (`Appwrite\Event\Message\ProjectContext`).
#[derive(Debug, Clone, Default)]
pub struct ProjectContext {
    pub id: String,
    pub sequence: String,
    pub team_id: String,
    pub team_internal_id: String,
    pub database: String,
    pub read_permissions: Vec<String>,
}

impl ProjectContext {
    pub fn from_json(value: &Value) -> Self {
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        let mut read_permissions = vec_of_strings(obj.get("readPermissions"));
        if read_permissions.is_empty()
            && let Some(Value::Array(perms)) = obj.get("$permissions")
        {
            for p in perms {
                if let Some(s) = p.as_str()
                    && let Some(role) = strip_read_permission(s)
                {
                    read_permissions.push(role);
                }
            }
        }
        Self {
            id: val_str(obj.get("$id")),
            sequence: val_str(obj.get("$sequence")),
            team_id: val_str(obj.get("teamId")),
            team_internal_id: val_str(obj.get("teamInternalId")),
            database: val_str(obj.get("database")),
            read_permissions,
        }
    }
}

/// Fresh project row from `{platform_ns}_projects` for `Access::permissions` and Cloud Zero lookup.
#[derive(Debug, Clone, Default)]
pub struct FreshProject {
    pub team_id: String,
    pub team_internal_id: String,
    /// Full `read("...")` permission strings (matching `Access::permissions($project)`).
    pub read_permission_strings: Vec<String>,
    /// Cloud `projects.labels` array (empty on CE).
    pub labels: Vec<String>,
}

impl FreshProject {
    /// Exact parity with `Appwrite\Screenshots\Access::permissions($project)`.
    pub fn screenshot_permissions(&self) -> Vec<String> {
        if self.team_id.is_empty() {
            return Vec::new();
        }
        self.read_permission_strings.clone()
    }
}

/// Deployment proxy rule from `{platform_ns}_rules`.
#[derive(Debug, Clone)]
pub struct RuleRow {
    pub domain: String,
    pub trigger: String,
    pub deployment_id: String,
}

/// Bucket metadata from `{platform_ns}_buckets`.
#[derive(Debug, Clone)]
pub struct BucketRow {
    pub id: String,
    pub sequence: String,
}

/// Site row from the project database.
#[derive(Debug, Clone)]
pub struct SiteRow {
    pub id: String,
    pub framework: String,
}

/// Deployment row from the project database, carrying the full JSON map for Realtime updates.
#[derive(Debug, Clone)]
pub struct DeploymentRow {
    pub id: String,
    pub sequence: String,
    pub resource_id: String,
    pub build_logs: String,
    pub payload: Map<String, Value>,
}

/// File document inserted into `{platform_ns}_bucket_{bucket_sequence}` on the platform DB.
#[derive(Debug, Clone)]
pub struct NewFileRow {
    pub id: String,
    /// Full Appwrite permission strings (e.g. `read("team:abc")`).
    pub permissions: Vec<String>,
    pub bucket_id: String,
    pub bucket_internal_id: String,
    pub name: String,
    pub path: String,
    pub signature: String,
    pub mime_type: String,
    pub size_original: i64,
    pub size_actual: i64,
    pub search: String,
}

/// Abstract database store so `ScreenshotRunner` can be unit-tested without SQL/Redis.
#[async_trait]
pub trait ScreenshotStore: Send + Sync {
    async fn get_deployment(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
    ) -> Result<Option<DeploymentRow>, String>;
    async fn get_site(&self, project: &ProjectContext, site_id: &str) -> Result<Option<SiteRow>, String>;
    async fn find_deployment_rule(
        &self,
        project_sequence: &str,
        deployment_sequence: &str,
    ) -> Result<Option<RuleRow>, String>;
    async fn get_bucket(&self, bucket_id: &str) -> Result<Option<BucketRow>, String>;
    async fn get_project_fresh(&self, project_id: &str) -> Result<Option<FreshProject>, String>;
    async fn find_zero_transfer_secret(
        &self,
        project_sequence: &str,
        team_internal_id: &str,
    ) -> Result<Option<String>, String>;
    async fn append_deployment_logs(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        log_line: &str,
    ) -> Result<Option<DeploymentRow>, String>;
    async fn create_file_document(&self, bucket_sequence: &str, file: &NewFileRow) -> Result<(), String>;
    async fn delete_file_document(&self, bucket_sequence: &str, file_id: &str) -> Result<(), String>;
    async fn update_deployment_screenshots(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<Option<DeploymentRow>, String>;
    async fn update_site_screenshots(
        &self,
        project: &ProjectContext,
        site_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<bool, String>;
}

enum SqlBackend {
    Mysql(MysqlPool),
    Postgres { cfg: Box<tokio_postgres::Config>, client: Arc<Mutex<Option<PgClient>>> },
}

struct ShardEntry {
    backend: Arc<SqlBackend>,
    schema: String,
}

/// Production SQL + Utopia cache store backing `worker-screenshots`.
pub struct Databases {
    platform: SqlBackend,
    platform_ns: String,
    platform_schema: String,
    shards: HashMap<String, ShardEntry>,
    shared_tables: Vec<String>,
    migration_mapping: HashMap<String, String>,
    cache: Option<Arc<Cache>>,
    is_cloud: bool,
}

impl Databases {
    pub async fn connect(config: &Config, cache: Option<Arc<Cache>>) -> Result<Self, String> {
        let default_schema = config.default_schema();
        let console_dsn = config.platform_db_dsn();
        let platform_schema = dsn_schema(&console_dsn, &default_schema);
        let platform = SqlBackend::connect(&console_dsn).await?;

        let mut by_dsn: HashMap<String, Arc<SqlBackend>> = HashMap::new();
        let mut shards: HashMap<String, ShardEntry> = HashMap::new();
        for entry in config.project_db_dsns() {
            let backend = match by_dsn.get(&entry.dsn) {
                Some(existing) => existing.clone(),
                None => {
                    let connected = Arc::new(SqlBackend::connect(&entry.dsn).await?);
                    by_dsn.insert(entry.dsn.clone(), connected.clone());
                    connected
                }
            };
            let schema = dsn_schema(&entry.dsn, &default_schema);
            shards.insert(entry.name, ShardEntry { backend, schema });
        }

        Ok(Self {
            platform,
            platform_ns: config.platform_namespace(),
            platform_schema,
            shards,
            shared_tables: config.shared_tables(),
            migration_mapping: config.migration_mapping(),
            cache,
            is_cloud: config.is_cloud(),
        })
    }

    fn platform_table(&self, collection: &str) -> String {
        format!("{}_{}", self.platform_ns, collection)
    }

    fn resolve_project_shard(&self, project: &ProjectContext) -> Result<ProjectTarget<'_>, String> {
        let (pool_name, namespace, shared) =
            resolve_shard_target(&project.database, &project.sequence, &self.shared_tables, &self.migration_mapping)?;
        let (resolved_name, entry) = match self.shards.get(&pool_name) {
            Some(e) => (pool_name, e),
            None => match self.shards.get("database_db_main") {
                Some(e) => ("database_db_main".to_owned(), e),
                None => return Err(format!("unknown project database pool '{pool_name}'")),
            },
        };
        let tenant = if shared {
            Some(
                project
                    .sequence
                    .parse::<i64>()
                    .map_err(|_| format!("invalid project sequence '{}'", project.sequence))?,
            )
        } else {
            None
        };
        Ok(ProjectTarget {
            pool_name: resolved_name,
            backend: entry.backend.as_ref(),
            schema: &entry.schema,
            namespace,
            tenant,
        })
    }

    async fn purge_platform_cache(&self, collection: &str, document_id: &str) {
        purge_utopia_cache(
            self.cache.as_deref(),
            "console",
            &self.platform_schema,
            &self.platform_ns,
            None,
            collection,
            document_id,
        )
        .await;
    }

    async fn purge_project_cache(&self, target: &ProjectTarget<'_>, collection: &str, document_id: &str) {
        purge_utopia_cache(
            self.cache.as_deref(),
            &target.pool_name,
            target.schema,
            &target.namespace,
            target.tenant,
            collection,
            document_id,
        )
        .await;
    }
}

struct ProjectTarget<'a> {
    pool_name: String,
    backend: &'a SqlBackend,
    schema: &'a str,
    namespace: String,
    tenant: Option<i64>,
}

impl ProjectTarget<'_> {
    fn table(&self, collection: &str) -> String {
        format!("{}_{}", self.namespace, collection)
    }
}

#[async_trait]
impl ScreenshotStore for Databases {
    async fn get_deployment(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
    ) -> Result<Option<DeploymentRow>, String> {
        if deployment_id.is_empty() {
            return Ok(None);
        }
        let target = self.resolve_project_shard(project)?;
        select_deployment(&target, deployment_id).await
    }

    async fn get_site(&self, project: &ProjectContext, site_id: &str) -> Result<Option<SiteRow>, String> {
        if site_id.is_empty() {
            return Ok(None);
        }
        let target = self.resolve_project_shard(project)?;
        let table = target.table("sites");
        match target.backend {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                let row: Option<MysqlRow> = if let Some(tenant) = target.tenant {
                    conn.exec_first(
                        format!("SELECT `_uid`, `framework` FROM `{table}` WHERE `_uid` = ? AND `_tenant` = ? LIMIT 1"),
                        (site_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_first(
                        format!("SELECT `_uid`, `framework` FROM `{table}` WHERE `_uid` = ? LIMIT 1"),
                        (site_id,),
                    )
                    .await
                }
                .map_err(|e| format!("select site: {e}"))?;
                Ok(row.map(|r| SiteRow { id: mysql_str(&r, 0), framework: mysql_str(&r, 1) }))
            }
            SqlBackend::Postgres { .. } => {
                let row = if let Some(tenant) = target.tenant {
                    target
                        .backend
                        .pg_query_opt(
                            &format!(r#"SELECT "_uid"::text, COALESCE("framework", '') FROM "{table}" WHERE "_uid" = $1 AND "_tenant" = $2 LIMIT 1"#),
                            &[&site_id, &tenant],
                        )
                        .await?
                } else {
                    target
                        .backend
                        .pg_query_opt(
                            &format!(r#"SELECT "_uid"::text, COALESCE("framework", '') FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#),
                            &[&site_id],
                        )
                        .await?
                };
                Ok(row.map(|r| SiteRow { id: r.get(0), framework: r.get(1) }))
            }
        }
    }

    async fn find_deployment_rule(
        &self,
        project_sequence: &str,
        deployment_sequence: &str,
    ) -> Result<Option<RuleRow>, String> {
        let table = self.platform_table("rules");
        match &self.platform {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let sql = format!(
                    "SELECT `domain`, `trigger`, `deploymentId` FROM `{table}` \
                     WHERE `projectInternalId` = ? AND `type` = 'deployment' AND `deploymentInternalId` = ? AND `owner` = 'Appwrite' \
                     ORDER BY `_id` ASC LIMIT 1"
                );
                let row: Option<MysqlRow> = conn
                    .exec_first(sql, (project_sequence, deployment_sequence))
                    .await
                    .map_err(|e| format!("select rule: {e}"))?;
                Ok(row.map(|r| RuleRow {
                    domain: mysql_str(&r, 0),
                    trigger: mysql_str(&r, 1),
                    deployment_id: mysql_str(&r, 2),
                }))
            }
            SqlBackend::Postgres { .. } => {
                let sql = format!(
                    r#"SELECT COALESCE("domain", ''), COALESCE("trigger", ''), COALESCE("deploymentId", '')
                       FROM "{table}"
                       WHERE "projectInternalId" = $1 AND "type" = 'deployment' AND "deploymentInternalId" = $2 AND "owner" = 'Appwrite'
                       ORDER BY "_id" ASC LIMIT 1"#
                );
                let row = self.platform.pg_query_opt(&sql, &[&project_sequence, &deployment_sequence]).await?;
                Ok(row.map(|r| RuleRow { domain: r.get(0), trigger: r.get(1), deployment_id: r.get(2) }))
            }
        }
    }

    async fn get_bucket(&self, bucket_id: &str) -> Result<Option<BucketRow>, String> {
        let table = self.platform_table("buckets");
        match &self.platform {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let row: Option<MysqlRow> = conn
                    .exec_first(format!("SELECT `_uid`, `_id` FROM `{table}` WHERE `_uid` = ? LIMIT 1"), (bucket_id,))
                    .await
                    .map_err(|e| format!("select bucket: {e}"))?;
                Ok(row.map(|r| BucketRow { id: mysql_str(&r, 0), sequence: mysql_str(&r, 1) }))
            }
            SqlBackend::Postgres { .. } => {
                let row = self
                    .platform
                    .pg_query_opt(
                        &format!(r#"SELECT "_uid"::text, "_id"::text FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#),
                        &[&bucket_id],
                    )
                    .await?;
                Ok(row.map(|r| BucketRow { id: r.get(0), sequence: r.get(1) }))
            }
        }
    }

    async fn get_project_fresh(&self, project_id: &str) -> Result<Option<FreshProject>, String> {
        if project_id.is_empty() {
            return Ok(None);
        }
        let table = self.platform_table("projects");
        let perms_table = self.platform_table("projects_perms");

        match &self.platform {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let row: Option<MysqlRow> = conn
                    .exec_first(
                        format!(
                            "SELECT `teamId`, `teamInternalId`, `_permissions` FROM `{table}` WHERE `_uid` = ? LIMIT 1"
                        ),
                        (project_id,),
                    )
                    .await
                    .map_err(|e| format!("select project: {e}"))?;
                let Some(row) = row else { return Ok(None) };

                let team_id = mysql_str(&row, 0);
                let team_internal_id = mysql_str(&row, 1);
                let mut read_permission_strings = parse_read_permission_strings(&mysql_str(&row, 2));

                if read_permission_strings.is_empty() {
                    let perms_sql =
                        format!("SELECT `_permission` FROM `{perms_table}` WHERE `_document` = ? AND `_type` = 'read'");
                    if let Ok(roles) = conn.exec::<String, _, _>(perms_sql, (project_id,)).await {
                        read_permission_strings = roles.into_iter().map(|r| format!(r#"read("{r}")"#)).collect();
                    }
                }

                let labels = if self.is_cloud {
                    match conn
                        .exec_first::<MysqlRow, _, _>(
                            format!("SELECT `labels` FROM `{table}` WHERE `_uid` = ? LIMIT 1"),
                            (project_id,),
                        )
                        .await
                    {
                        Ok(Some(lrow)) => parse_string_list(&mysql_str(&lrow, 0)),
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                };

                Ok(Some(FreshProject { team_id, team_internal_id, read_permission_strings, labels }))
            }
            SqlBackend::Postgres { .. } => {
                let row = self
                    .platform
                    .pg_query_opt(
                        &format!(
                            r#"SELECT COALESCE("teamId", ''), COALESCE("teamInternalId", ''), COALESCE("_permissions"::text, '')
                               FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#
                        ),
                        &[&project_id],
                    )
                    .await?;
                let Some(row) = row else { return Ok(None) };

                let team_id: String = row.get(0);
                let team_internal_id: String = row.get(1);
                let mut read_permission_strings = parse_read_permission_strings(&row.get::<_, String>(2));

                if read_permission_strings.is_empty()
                    && let Ok(rows) = self
                        .platform
                        .pg_query(
                            &format!(
                                r#"SELECT "_permission" FROM "{perms_table}" WHERE "_document" = $1 AND "_type" = 'read'"#
                            ),
                            &[&project_id],
                        )
                        .await
                {
                    read_permission_strings =
                        rows.into_iter().map(|r| format!(r#"read("{}")"#, r.get::<_, String>(0))).collect();
                }

                let labels = if self.is_cloud {
                    match self
                        .platform
                        .pg_query_opt(
                            &format!(
                                r#"SELECT COALESCE("labels"::text, '[]') FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#
                            ),
                            &[&project_id],
                        )
                        .await
                    {
                        Ok(Some(lrow)) => parse_string_list(&lrow.get::<_, String>(0)),
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                };

                Ok(Some(FreshProject { team_id, team_internal_id, read_permission_strings, labels }))
            }
        }
    }

    async fn find_zero_transfer_secret(
        &self,
        project_sequence: &str,
        team_internal_id: &str,
    ) -> Result<Option<String>, String> {
        if project_sequence.is_empty() || team_internal_id.is_empty() {
            return Ok(None);
        }
        let teams_table = self.platform_table("teams");
        let transfers_table = self.platform_table("transfers");

        match &self.platform {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let team_row: Option<MysqlRow> = conn
                    .exec_first(
                        format!("SELECT `_id` FROM `{teams_table}` WHERE `_id` = ? AND `billingPlan` = 'zero' LIMIT 1"),
                        (team_internal_id,),
                    )
                    .await
                    .map_err(|e| format!("select zero team: {e}"))?;
                if team_row.is_none() {
                    return Ok(None);
                }
                let transfer_row: Option<MysqlRow> = conn
                    .exec_first(
                        format!(
                            "SELECT `secret` FROM `{transfers_table}` \
                             WHERE `resourceType` = 'projects' AND `resourceInternalId` = ? \
                               AND `senderType` = 'teams' AND `senderInternalId` = ? LIMIT 1"
                        ),
                        (project_sequence, team_internal_id),
                    )
                    .await
                    .map_err(|e| format!("select zero transfer: {e}"))?;
                Ok(transfer_row.map(|r| mysql_str(&r, 0)).filter(|s| !s.is_empty()))
            }
            SqlBackend::Postgres { .. } => {
                let Ok(team_id_i64) = team_internal_id.parse::<i64>() else {
                    return Ok(None);
                };
                let team_row = self
                    .platform
                    .pg_query_opt(
                        &format!(
                            r#"SELECT "_id" FROM "{teams_table}" WHERE "_id" = $1 AND "billingPlan" = 'zero' LIMIT 1"#
                        ),
                        &[&team_id_i64],
                    )
                    .await?;
                if team_row.is_none() {
                    return Ok(None);
                }
                let transfer_row = self
                    .platform
                    .pg_query_opt(
                        &format!(
                            r#"SELECT COALESCE("secret", '') FROM "{transfers_table}"
                               WHERE "resourceType" = 'projects' AND "resourceInternalId" = $1
                                 AND "senderType" = 'teams' AND "senderInternalId" = $2 LIMIT 1"#
                        ),
                        &[&project_sequence, &team_internal_id],
                    )
                    .await?;
                Ok(transfer_row.map(|r| r.get::<_, String>(0)).filter(|s| !s.is_empty()))
            }
        }
    }

    async fn append_deployment_logs(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        log_line: &str,
    ) -> Result<Option<DeploymentRow>, String> {
        let target = self.resolve_project_shard(project)?;
        let Some(mut deployment) = select_deployment(&target, deployment_id).await? else {
            return Ok(None);
        };
        let mut new_logs = deployment.build_logs.clone();
        new_logs.push_str(log_line);
        let now_sql = format_sql_now();
        let now_iso = datetime::format_tz(Some(&now_sql)).unwrap_or_else(|| now_sql.clone());
        let table = target.table("deployments");

        let affected = match target.backend {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                if let Some(tenant) = target.tenant {
                    conn.exec_drop(
                        format!(
                            "UPDATE `{table}` SET `buildLogs` = ?, `_updatedAt` = ? WHERE `_uid` = ? AND `_tenant` = ?"
                        ),
                        (&new_logs, &now_sql, deployment_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_drop(
                        format!("UPDATE `{table}` SET `buildLogs` = ?, `_updatedAt` = ? WHERE `_uid` = ?"),
                        (&new_logs, &now_sql, deployment_id),
                    )
                    .await
                }
                .map_err(|e| format!("update deployment logs: {e}"))?;
                conn.affected_rows()
            }
            SqlBackend::Postgres { .. } => {
                if let Some(tenant) = target.tenant {
                    target
                        .backend
                        .pg_execute(
                            &format!(
                                r#"UPDATE "{table}" SET "buildLogs" = $1, "_updatedAt" = $2::text::timestamp WHERE "_uid" = $3 AND "_tenant" = $4"#
                            ),
                            &[&new_logs, &now_sql, &deployment_id, &tenant],
                        )
                        .await?
                } else {
                    target
                        .backend
                        .pg_execute(
                            &format!(
                                r#"UPDATE "{table}" SET "buildLogs" = $1, "_updatedAt" = $2::text::timestamp WHERE "_uid" = $3"#
                            ),
                            &[&new_logs, &now_sql, &deployment_id],
                        )
                        .await?
                }
            }
        };

        self.purge_project_cache(&target, "deployments", deployment_id).await;

        if affected == 0 {
            return Ok(None);
        }

        deployment.build_logs = new_logs.clone();
        deployment.payload.insert("buildLogs".to_owned(), Value::String(new_logs));
        deployment.payload.insert("$updatedAt".to_owned(), Value::String(now_iso));
        Ok(Some(deployment))
    }

    async fn create_file_document(&self, bucket_sequence: &str, file: &NewFileRow) -> Result<(), String> {
        let collection = format!("bucket_{bucket_sequence}");
        let table = self.platform_table(&collection);
        let perms_table = self.platform_table(&format!("{collection}_perms"));
        let now_sql = format_sql_now();
        let perms_json = serde_json::to_string(&file.permissions).unwrap_or_else(|_| "[]".to_owned());
        let metadata_json = serde_json::to_string(&json!({"content_type": file.mime_type}))
            .unwrap_or_else(|_| r#"{"content_type":"image/png"}"#.to_owned());
        let read_roles: Vec<String> = file.permissions.iter().filter_map(|p| strip_read_permission(p)).collect();

        match &self.platform {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                let mut tx = conn
                    .start_transaction(mysql_async::TxOpts::default())
                    .await
                    .map_err(|e| format!("start file tx: {e}"))?;
                let sql = format!(
                    "INSERT INTO `{table}` (\
                        `_uid`, `_createdAt`, `_updatedAt`, `_permissions`, \
                        `bucketId`, `bucketInternalId`, `name`, `path`, `signature`, `mimeType`, `metadata`, \
                        `sizeOriginal`, `sizeActual`, `algorithm`, `comment`, \
                        `openSSLVersion`, `openSSLCipher`, `openSSLTag`, `openSSLIV`, \
                        `chunksTotal`, `chunksUploaded`, `search`\
                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'none', '', NULL, NULL, NULL, NULL, 1, 1, ?)"
                );
                let params = mysql_async::Params::Positional(vec![
                    MysqlValue::from(&file.id),
                    MysqlValue::from(&now_sql),
                    MysqlValue::from(&now_sql),
                    MysqlValue::from(&perms_json),
                    MysqlValue::from(&file.bucket_id),
                    MysqlValue::from(&file.bucket_internal_id),
                    MysqlValue::from(&file.name),
                    MysqlValue::from(&file.path),
                    MysqlValue::from(&file.signature),
                    MysqlValue::from(&file.mime_type),
                    MysqlValue::from(&metadata_json),
                    MysqlValue::from(file.size_original),
                    MysqlValue::from(file.size_actual),
                    MysqlValue::from(&file.search),
                ]);
                tx.exec_drop(sql, params).await.map_err(|e| format!("insert screenshot file: {e}"))?;

                for role in &read_roles {
                    tx.exec_drop(
                        format!(
                            "INSERT IGNORE INTO `{perms_table}` (`_document`, `_type`, `_permission`) VALUES (?, 'read', ?)"
                        ),
                        (&file.id, role),
                    )
                    .await
                    .map_err(|e| format!("insert screenshot file perm: {e}"))?;
                }
                tx.commit().await.map_err(|e| format!("commit file tx: {e}"))?;
            }
            SqlBackend::Postgres { .. } => {
                let mut guard = self.platform.pg_lock().await?;
                let client = guard.as_mut().expect("connected pg client");
                let tx = client.transaction().await.map_err(|e| format!("start file tx: {}", pg_err(&e)))?;
                let sql = format!(
                    r#"INSERT INTO "{table}" (
                        "_uid", "_createdAt", "_updatedAt", "_permissions",
                        "bucketId", "bucketInternalId", "name", "path", "signature", "mimeType", "metadata",
                        "sizeOriginal", "sizeActual", "algorithm", "comment",
                        "openSSLVersion", "openSSLCipher", "openSSLTag", "openSSLIV",
                        "chunksTotal", "chunksUploaded", "search"
                    ) VALUES (
                        $1, $2::text::timestamp, $2::text::timestamp, $3::text::jsonb,
                        $4, $5, $6, $7, $8, $9, $10,
                        $11, $12, 'none', '', NULL, NULL, NULL, NULL, 1, 1, $13
                    )"#
                );
                tx.execute(
                    &sql,
                    &[
                        &file.id,
                        &now_sql,
                        &perms_json,
                        &file.bucket_id,
                        &file.bucket_internal_id,
                        &file.name,
                        &file.path,
                        &file.signature,
                        &file.mime_type,
                        &metadata_json,
                        &file.size_original,
                        &file.size_actual,
                        &file.search,
                    ],
                )
                .await
                .map_err(|e| format!("insert screenshot file: {}", pg_err(&e)))?;

                for role in &read_roles {
                    tx.execute(
                        &format!(
                            r#"INSERT INTO "{perms_table}" ("_document", "_type", "_permission") VALUES ($1, 'read', $2) ON CONFLICT DO NOTHING"#
                        ),
                        &[&file.id, role],
                    )
                    .await
                    .map_err(|e| format!("insert screenshot file perm: {}", pg_err(&e)))?;
                }
                tx.commit().await.map_err(|e| format!("commit file tx: {}", pg_err(&e)))?;
            }
        }

        self.purge_platform_cache(&collection, &file.id).await;
        Ok(())
    }

    async fn delete_file_document(&self, bucket_sequence: &str, file_id: &str) -> Result<(), String> {
        if bucket_sequence.is_empty() || file_id.is_empty() {
            return Ok(());
        }
        let collection = format!("bucket_{bucket_sequence}");
        let table = self.platform_table(&collection);
        let perms_table = self.platform_table(&format!("{collection}_perms"));

        match &self.platform {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("console db conn: {e}"))?;
                conn.exec_drop(format!("DELETE FROM `{table}` WHERE `_uid` = ?"), (file_id,))
                    .await
                    .map_err(|e| format!("delete screenshot file: {e}"))?;
                let _ = conn.exec_drop(format!("DELETE FROM `{perms_table}` WHERE `_document` = ?"), (file_id,)).await;
            }
            SqlBackend::Postgres { .. } => {
                self.platform.pg_execute(&format!(r#"DELETE FROM "{table}" WHERE "_uid" = $1"#), &[&file_id]).await?;
                let _ = self
                    .platform
                    .pg_execute(&format!(r#"DELETE FROM "{perms_table}" WHERE "_document" = $1"#), &[&file_id])
                    .await;
            }
        }

        self.purge_platform_cache(&collection, file_id).await;
        Ok(())
    }

    async fn update_deployment_screenshots(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<Option<DeploymentRow>, String> {
        let target = self.resolve_project_shard(project)?;
        let table = target.table("deployments");
        let now_sql = format_sql_now();

        let affected = match target.backend {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                if let Some(tenant) = target.tenant {
                    conn.exec_drop(
                        format!(
                            "UPDATE `{table}` SET `screenshotLight` = ?, `screenshotDark` = ?, `_updatedAt` = ? \
                             WHERE `_uid` = ? AND `_tenant` = ?"
                        ),
                        (screenshot_light, screenshot_dark, &now_sql, deployment_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_drop(
                        format!(
                            "UPDATE `{table}` SET `screenshotLight` = ?, `screenshotDark` = ?, `_updatedAt` = ? \
                             WHERE `_uid` = ?"
                        ),
                        (screenshot_light, screenshot_dark, &now_sql, deployment_id),
                    )
                    .await
                }
                .map_err(|e| format!("update deployment screenshots: {e}"))?;
                conn.affected_rows()
            }
            SqlBackend::Postgres { .. } => {
                if let Some(tenant) = target.tenant {
                    target
                        .backend
                        .pg_execute(
                            &format!(
                                r#"UPDATE "{table}" SET "screenshotLight" = $1, "screenshotDark" = $2, "_updatedAt" = $3::text::timestamp
                                   WHERE "_uid" = $4 AND "_tenant" = $5"#
                            ),
                            &[&screenshot_light, &screenshot_dark, &now_sql, &deployment_id, &tenant],
                        )
                        .await?
                } else {
                    target
                        .backend
                        .pg_execute(
                            &format!(
                                r#"UPDATE "{table}" SET "screenshotLight" = $1, "screenshotDark" = $2, "_updatedAt" = $3::text::timestamp
                                   WHERE "_uid" = $4"#
                            ),
                            &[&screenshot_light, &screenshot_dark, &now_sql, &deployment_id],
                        )
                        .await?
                }
            }
        };

        self.purge_project_cache(&target, "deployments", deployment_id).await;

        if affected == 0 {
            return Ok(None);
        }
        select_deployment(&target, deployment_id).await
    }

    async fn update_site_screenshots(
        &self,
        project: &ProjectContext,
        site_id: &str,
        screenshot_light: &str,
        screenshot_dark: &str,
    ) -> Result<bool, String> {
        let target = self.resolve_project_shard(project)?;
        let table = target.table("sites");
        let now_sql = format_sql_now();

        let affected = match target.backend {
            SqlBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
                if let Some(tenant) = target.tenant {
                    conn.exec_drop(
                        format!(
                            "UPDATE `{table}` SET `deploymentScreenshotDark` = ?, `deploymentScreenshotLight` = ?, `_updatedAt` = ? \
                             WHERE `_uid` = ? AND `_tenant` = ?"
                        ),
                        (screenshot_dark, screenshot_light, &now_sql, site_id, tenant),
                    )
                    .await
                } else {
                    conn.exec_drop(
                        format!(
                            "UPDATE `{table}` SET `deploymentScreenshotDark` = ?, `deploymentScreenshotLight` = ?, `_updatedAt` = ? \
                             WHERE `_uid` = ?"
                        ),
                        (screenshot_dark, screenshot_light, &now_sql, site_id),
                    )
                    .await
                }
                .map_err(|e| format!("update site screenshots: {e}"))?;
                conn.affected_rows()
            }
            SqlBackend::Postgres { .. } => {
                if let Some(tenant) = target.tenant {
                    target
                        .backend
                        .pg_execute(
                            &format!(
                                r#"UPDATE "{table}" SET "deploymentScreenshotDark" = $1, "deploymentScreenshotLight" = $2, "_updatedAt" = $3::text::timestamp
                                   WHERE "_uid" = $4 AND "_tenant" = $5"#
                            ),
                            &[&screenshot_dark, &screenshot_light, &now_sql, &site_id, &tenant],
                        )
                        .await?
                } else {
                    target
                        .backend
                        .pg_execute(
                            &format!(
                                r#"UPDATE "{table}" SET "deploymentScreenshotDark" = $1, "deploymentScreenshotLight" = $2, "_updatedAt" = $3::text::timestamp
                                   WHERE "_uid" = $4"#
                            ),
                            &[&screenshot_dark, &screenshot_light, &now_sql, &site_id],
                        )
                        .await?
                }
            }
        };

        self.purge_project_cache(&target, "sites", site_id).await;
        Ok(affected > 0)
    }
}

async fn select_deployment(target: &ProjectTarget<'_>, deployment_id: &str) -> Result<Option<DeploymentRow>, String> {
    let table = target.table("deployments");
    match target.backend {
        SqlBackend::Mysql(pool) => {
            let mut conn = pool.get_conn().await.map_err(|e| format!("project db conn: {e}"))?;
            let cols = "`_uid`, `_id`, `_createdAt`, `_updatedAt`, `_permissions`, \
                `type`, `resourceId`, `resourceType`, `entrypoint`, `sourceSize`, `buildSize`, `totalSize`, \
                `activate`, `screenshotLight`, `screenshotDark`, `status`, `buildLogs`, `buildDuration`, \
                `providerRepositoryName`, `providerRepositoryOwner`, `providerRepositoryUrl`, \
                `providerCommitHash`, `providerCommitAuthorUrl`, `providerCommitAuthor`, `providerCommitMessage`, \
                `providerCommitUrl`, `providerBranch`, `providerBranchUrl`";
            let row: Option<MysqlRow> = if let Some(tenant) = target.tenant {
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
            Ok(row.map(deployment_from_mysql))
        }
        SqlBackend::Postgres { .. } => {
            let cols = r#""_uid"::text, "_id"::text, COALESCE("_createdAt"::text, ''), COALESCE("_updatedAt"::text, ''), COALESCE("_permissions"::text, '[]'),
                COALESCE("type", ''), COALESCE("resourceId", ''), COALESCE("resourceType", ''), COALESCE("entrypoint", ''),
                COALESCE("sourceSize", 0), COALESCE("buildSize", 0), COALESCE("totalSize", 0),
                COALESCE("activate", FALSE), COALESCE("screenshotLight", ''), COALESCE("screenshotDark", ''),
                COALESCE("status", ''), COALESCE("buildLogs", ''), COALESCE("buildDuration", 0),
                COALESCE("providerRepositoryName", ''), COALESCE("providerRepositoryOwner", ''), COALESCE("providerRepositoryUrl", ''),
                COALESCE("providerCommitHash", ''), COALESCE("providerCommitAuthorUrl", ''), COALESCE("providerCommitAuthor", ''),
                COALESCE("providerCommitMessage", ''), COALESCE("providerCommitUrl", ''), COALESCE("providerBranch", ''), COALESCE("providerBranchUrl", '')"#;
            let row = if let Some(tenant) = target.tenant {
                target
                    .backend
                    .pg_query_opt(
                        &format!(r#"SELECT {cols} FROM "{table}" WHERE "_uid" = $1 AND "_tenant" = $2 LIMIT 1"#),
                        &[&deployment_id, &tenant],
                    )
                    .await?
            } else {
                target
                    .backend
                    .pg_query_opt(
                        &format!(r#"SELECT {cols} FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#),
                        &[&deployment_id],
                    )
                    .await?
            };
            Ok(row.map(deployment_from_pg))
        }
    }
}

fn deployment_from_mysql(row: MysqlRow) -> DeploymentRow {
    let id = mysql_str(&row, 0);
    let sequence = mysql_str(&row, 1);
    let created_at = mysql_datetime_iso(&row, 2);
    let updated_at = mysql_datetime_iso(&row, 3);
    let permissions = parse_string_list(&mysql_str(&row, 4));
    let resource_id = mysql_str(&row, 6);
    let build_logs = mysql_str(&row, 16);

    let mut payload = Map::new();
    payload.insert("$id".to_owned(), Value::String(id.clone()));
    payload.insert("$sequence".to_owned(), Value::String(sequence.clone()));
    payload.insert("$collection".to_owned(), Value::String("deployments".to_owned()));
    payload.insert("$createdAt".to_owned(), Value::String(created_at));
    payload.insert("$updatedAt".to_owned(), Value::String(updated_at));
    payload.insert("$permissions".to_owned(), Value::Array(permissions.into_iter().map(Value::String).collect()));
    payload.insert("type".to_owned(), Value::String(mysql_str(&row, 5)));
    payload.insert("resourceId".to_owned(), Value::String(resource_id.clone()));
    payload.insert("resourceType".to_owned(), Value::String(mysql_str(&row, 7)));
    payload.insert("entrypoint".to_owned(), Value::String(mysql_str(&row, 8)));
    payload.insert("sourceSize".to_owned(), json!(mysql_i64(&row, 9)));
    payload.insert("buildSize".to_owned(), json!(mysql_i64(&row, 10)));
    payload.insert("totalSize".to_owned(), json!(mysql_i64(&row, 11)));
    payload.insert("activate".to_owned(), Value::Bool(mysql_bool(&row, 12)));
    payload.insert("screenshotLight".to_owned(), Value::String(mysql_str(&row, 13)));
    payload.insert("screenshotDark".to_owned(), Value::String(mysql_str(&row, 14)));
    payload.insert("status".to_owned(), Value::String(mysql_str(&row, 15)));
    payload.insert("buildLogs".to_owned(), Value::String(build_logs.clone()));
    payload.insert("buildDuration".to_owned(), json!(mysql_i64(&row, 17)));
    payload.insert("providerRepositoryName".to_owned(), Value::String(mysql_str(&row, 18)));
    payload.insert("providerRepositoryOwner".to_owned(), Value::String(mysql_str(&row, 19)));
    payload.insert("providerRepositoryUrl".to_owned(), Value::String(mysql_str(&row, 20)));
    payload.insert("providerCommitHash".to_owned(), Value::String(mysql_str(&row, 21)));
    payload.insert("providerCommitAuthorUrl".to_owned(), Value::String(mysql_str(&row, 22)));
    payload.insert("providerCommitAuthor".to_owned(), Value::String(mysql_str(&row, 23)));
    payload.insert("providerCommitMessage".to_owned(), Value::String(mysql_str(&row, 24)));
    payload.insert("providerCommitUrl".to_owned(), Value::String(mysql_str(&row, 25)));
    payload.insert("providerBranch".to_owned(), Value::String(mysql_str(&row, 26)));
    payload.insert("providerBranchUrl".to_owned(), Value::String(mysql_str(&row, 27)));

    DeploymentRow { id, sequence, resource_id, build_logs, payload }
}

fn deployment_from_pg(row: PgRow) -> DeploymentRow {
    let id: String = row.get(0);
    let sequence: String = row.get(1);
    let created_raw: String = row.get(2);
    let updated_raw: String = row.get(3);
    let created_at = datetime::format_tz(Some(&created_raw)).unwrap_or(created_raw);
    let updated_at = datetime::format_tz(Some(&updated_raw)).unwrap_or(updated_raw);
    let permissions = parse_string_list(&row.get::<_, String>(4));
    let resource_id: String = row.get(6);
    let build_logs: String = row.get(16);

    let mut payload = Map::new();
    payload.insert("$id".to_owned(), Value::String(id.clone()));
    payload.insert("$sequence".to_owned(), Value::String(sequence.clone()));
    payload.insert("$collection".to_owned(), Value::String("deployments".to_owned()));
    payload.insert("$createdAt".to_owned(), Value::String(created_at));
    payload.insert("$updatedAt".to_owned(), Value::String(updated_at));
    payload.insert("$permissions".to_owned(), Value::Array(permissions.into_iter().map(Value::String).collect()));
    payload.insert("type".to_owned(), Value::String(row.get(5)));
    payload.insert("resourceId".to_owned(), Value::String(resource_id.clone()));
    payload.insert("resourceType".to_owned(), Value::String(row.get(7)));
    payload.insert("entrypoint".to_owned(), Value::String(row.get(8)));
    payload.insert("sourceSize".to_owned(), json!(pg_i64(&row, 9)));
    payload.insert("buildSize".to_owned(), json!(pg_i64(&row, 10)));
    payload.insert("totalSize".to_owned(), json!(pg_i64(&row, 11)));
    payload.insert("activate".to_owned(), Value::Bool(row.get(12)));
    payload.insert("screenshotLight".to_owned(), Value::String(row.get(13)));
    payload.insert("screenshotDark".to_owned(), Value::String(row.get(14)));
    payload.insert("status".to_owned(), Value::String(row.get(15)));
    payload.insert("buildLogs".to_owned(), Value::String(build_logs.clone()));
    payload.insert("buildDuration".to_owned(), json!(pg_i64(&row, 17)));
    payload.insert("providerRepositoryName".to_owned(), Value::String(row.get(18)));
    payload.insert("providerRepositoryOwner".to_owned(), Value::String(row.get(19)));
    payload.insert("providerRepositoryUrl".to_owned(), Value::String(row.get(20)));
    payload.insert("providerCommitHash".to_owned(), Value::String(row.get(21)));
    payload.insert("providerCommitAuthorUrl".to_owned(), Value::String(row.get(22)));
    payload.insert("providerCommitAuthor".to_owned(), Value::String(row.get(23)));
    payload.insert("providerCommitMessage".to_owned(), Value::String(row.get(24)));
    payload.insert("providerCommitUrl".to_owned(), Value::String(row.get(25)));
    payload.insert("providerBranch".to_owned(), Value::String(row.get(26)));
    payload.insert("providerBranchUrl".to_owned(), Value::String(row.get(27)));

    DeploymentRow { id, sequence, resource_id, build_logs, payload }
}

/// Purges both the document cache entry and the collection query-cache epoch key using Utopia
/// Database's exact key format:
/// `default-cache-{hostname}:{schema}:{namespace}:{tenant}:collection:{collection}:{id}`
/// and `...:collection:{collection}:query`.
async fn purge_utopia_cache(
    cache: Option<&Cache>,
    hostname: &str,
    schema: &str,
    namespace: &str,
    tenant: Option<i64>,
    collection: &str,
    document_id: &str,
) {
    let Some(cache) = cache else {
        return;
    };
    if document_id.is_empty() {
        return;
    }
    let tenant_seg = tenant.map_or_else(String::new, |t| t.to_string());
    let collection_key = format!("default-cache-{hostname}:{schema}:{namespace}:{tenant_seg}:collection:{collection}");
    let doc_key = format!("{collection_key}:{document_id}");
    let query_key = format!("{collection_key}:query");

    for key in [doc_key, query_key] {
        for attempt in 0..3 {
            if cache.purge(&key, "").await.is_ok() {
                break;
            }
            if attempt < 2 {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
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

impl SqlBackend {
    async fn connect(raw_dsn: &str) -> Result<Self, String> {
        let dsn = Dsn::parse(raw_dsn).map_err(|e| format!("invalid database DSN: {e}"))?;
        match dsn.scheme() {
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

    async fn pg_lock(&self) -> Result<tokio::sync::MutexGuard<'_, Option<PgClient>>, String> {
        let Self::Postgres { cfg, client } = self else {
            return Err("expected postgres backend".to_owned());
        };
        let mut guard = client.lock().await;
        if guard.as_ref().is_none_or(PgClient::is_closed) {
            *guard = Some(connect_postgres(cfg).await?);
        }
        Ok(guard)
    }

    async fn pg_query(
        &self,
        sql: &str,
        params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
    ) -> Result<Vec<PgRow>, String> {
        let guard = self.pg_lock().await?;
        let client = guard.as_ref().expect("connected pg client");
        client.query(sql, params).await.map_err(|e| format!("pg query: {}", pg_err(&e)))
    }

    async fn pg_query_opt(
        &self,
        sql: &str,
        params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
    ) -> Result<Option<PgRow>, String> {
        let guard = self.pg_lock().await?;
        let client = guard.as_ref().expect("connected pg client");
        client.query_opt(sql, params).await.map_err(|e| format!("pg query_opt: {}", pg_err(&e)))
    }

    async fn pg_execute(
        &self,
        sql: &str,
        params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
    ) -> Result<u64, String> {
        let guard = self.pg_lock().await?;
        let client = guard.as_ref().expect("connected pg client");
        client.execute(sql, params).await.map_err(|e| format!("pg execute: {}", pg_err(&e)))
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
    if let Some(schema) = cfg.get_dbname().filter(|s| !s.is_empty()) {
        let escaped = schema.replace('"', "\"\"");
        client
            .batch_execute(&format!(r#"SET search_path TO "{escaped}", public"#))
            .await
            .map_err(|e| format!("postgres set search_path: {}", pg_err(&e)))?;
    }
    Ok(client)
}

fn format_sql_now() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        now.millisecond()
    )
}

fn strip_read_permission(perm: &str) -> Option<String> {
    let inner = perm.strip_prefix("read(")?.strip_suffix(')')?;
    Some(inner.replace('"', ""))
}

fn parse_read_permission_strings(raw: &str) -> Vec<String> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).filter(|s| s.starts_with("read(")).collect()
}

fn parse_string_list(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(items)) => items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    }
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_owned(),
        _ => String::new(),
    }
}

fn vec_of_strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(items)) => items.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    }
}

fn mysql_str(row: &MysqlRow, idx: usize) -> String {
    match row.as_ref(idx) {
        Some(MysqlValue::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
        Some(MysqlValue::Int(i)) => i.to_string(),
        Some(MysqlValue::UInt(u)) => u.to_string(),
        Some(MysqlValue::Float(f)) => f.to_string(),
        Some(MysqlValue::Double(d)) => d.to_string(),
        Some(MysqlValue::Date(y, m, d, h, min, s, us)) => {
            format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}.{:03}", us / 1000)
        }
        _ => String::new(),
    }
}

fn mysql_datetime_iso(row: &MysqlRow, idx: usize) -> String {
    let raw = mysql_str(row, idx);
    if raw.is_empty() {
        return raw;
    }
    datetime::format_tz(Some(&raw)).unwrap_or(raw)
}

fn mysql_i64(row: &MysqlRow, idx: usize) -> i64 {
    match row.as_ref(idx) {
        Some(MysqlValue::Int(i)) => *i,
        Some(MysqlValue::UInt(u)) => i64::try_from(*u).unwrap_or(i64::MAX),
        Some(MysqlValue::Bytes(b)) => String::from_utf8_lossy(b).parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

fn mysql_bool(row: &MysqlRow, idx: usize) -> bool {
    match row.as_ref(idx) {
        Some(MysqlValue::Int(i)) => *i != 0,
        Some(MysqlValue::UInt(u)) => *u != 0,
        Some(MysqlValue::Bytes(b)) => {
            let s = String::from_utf8_lossy(b);
            s == "1" || s.eq_ignore_ascii_case("true")
        }
        _ => false,
    }
}

fn pg_i64(row: &PgRow, idx: usize) -> i64 {
    row.try_get::<_, i64>(idx).or_else(|_| row.try_get::<_, i32>(idx).map(i64::from)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_shared_and_dedicated_project_shards() {
        let shared = vec!["database_selfhosted_fra1_2".to_owned()];
        let mapping =
            HashMap::from([("database_selfhosted_fra1_1".to_owned(), "database_selfhosted_fra1_2".to_owned())]);

        let (pool, ns, is_shared) =
            resolve_shard_target("appwrite://database_selfhosted_fra1_2?namespace=_1", "42", &shared, &HashMap::new())
                .unwrap();
        assert_eq!(pool, "database_selfhosted_fra1_2");
        assert_eq!(ns, "_1");
        assert!(is_shared);

        let (pool2, ns2, is_shared2) =
            resolve_shard_target("appwrite://database_selfhosted_fra1_1?namespace=_1", "42", &shared, &mapping)
                .unwrap();
        assert_eq!(pool2, "database_selfhosted_fra1_2");
        assert_eq!(ns2, "_1");
        assert!(is_shared2);

        let (pool3, ns3, is_shared3) = resolve_shard_target("", "42", &shared, &HashMap::new()).unwrap();
        assert_eq!(pool3, "database_db_main");
        assert_eq!(ns3, "_42");
        assert!(!is_shared3);
    }

    #[test]
    fn fresh_project_access_permissions_match_access_php() {
        let with_team = FreshProject {
            team_id: "team1".to_owned(),
            team_internal_id: "7".to_owned(),
            read_permission_strings: vec![r#"read("team:team1")"#.to_owned()],
            labels: vec!["zero".to_owned()],
        };
        assert_eq!(with_team.screenshot_permissions(), vec![r#"read("team:team1")"#]);

        let without_team = FreshProject {
            team_id: String::new(),
            team_internal_id: String::new(),
            read_permission_strings: vec![r#"read("any")"#.to_owned()],
            labels: Vec::new(),
        };
        assert!(without_team.screenshot_permissions().is_empty());
    }
}
