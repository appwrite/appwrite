//! Platform database queries (`MySQL`/`MariaDB`, `PostgreSQL`, and `MongoDB`), PHP-compatible
//! decryption of `webhooks.httpPass` (legacy AES-128-GCM and project keys), atomic pause-claiming updates, and Utopia cache purges.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;
use std::time::Duration;

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use base64::Engine as _;
use futures_util::TryStreamExt;
use mongodb::bson::{Bson, DateTime as BsonDateTime, Document as BsonDocument, doc};
use mongodb::options::{ClientOptions, Collation, CollationStrength, ConnectionString, ReturnDocument};
use mysql_async::prelude::*;
use mysql_async::{OptsBuilder as MysqlOpts, Pool as MysqlPool, Row as MysqlRow, Value as MysqlValue};
use serde::Deserialize;
use serde_json::Value;
use time::OffsetDateTime;
use tokio::sync::Mutex;
use tokio_postgres::{Client as PgClient, NoTls, Row as PgRow};
use utopia_cache::Cache;
use utopia_database::datetime;
use utopia_dsn::Dsn;

use crate::alert::{OwnerUser, ProjectRecord, WebhookRecord, has_owner_role};
use crate::config::OpenSslKeys;
use crate::project_key;

/// `APP_LIMIT_SUBQUERY` in `app/init/constants.php`.
const LIMIT_SUBQUERY: i64 = 1000;

/// Returned when a failure transaction claims the `enabled: true -> false` pause transition.
#[derive(Debug, Clone)]
pub struct PausedWebhook {
    pub attempts: i64,
    pub updated_at: String,
}

/// Platform (console) database store backing `worker-webhooks`.
pub struct PlatformDb {
    backend: DbBackend,
    namespace: String,
    schema: String,
    keys: OpenSslKeys,
}

enum DbBackend {
    Mysql(MysqlPool),
    Postgres { cfg: Box<tokio_postgres::Config>, client: Arc<Mutex<Option<PgClient>>> },
    Mongo(mongodb::Database),
}

impl PlatformDb {
    pub async fn connect(dsn: &str, namespace: String, schema: String, keys: OpenSslKeys) -> Result<Self, String> {
        let backend = DbBackend::connect(dsn).await?;
        Ok(Self { backend, namespace, schema, keys })
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    fn table(&self, name: &str) -> String {
        format!("{}_{name}", self.namespace)
    }

    /// Loads a project row from `{ns}_projects` by `_uid`.
    pub async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
        let table = self.table("projects");
        match &self.backend {
            DbBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("mysql conn: {e}"))?;
                let sql = format!(
                    "SELECT `_id`, `_uid`, `name`, `teamInternalId`, `region`, `database` \
                     FROM `{table}` WHERE `_uid` = ? LIMIT 1"
                );
                let row: Option<MysqlRow> =
                    conn.exec_first(sql, (project_id,)).await.map_err(|e| format!("mysql get_project: {e}"))?;
                Ok(row.map(project_from_mysql))
            }
            DbBackend::Postgres { .. } => {
                let sql = format!(
                    r#"SELECT "_id", "_uid", "name", "teamInternalId", "region", "database"
                       FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#
                );
                let row = self.backend.pg_query_opt(&sql, &[&project_id]).await?;
                Ok(row.map(project_from_pg))
            }
            DbBackend::Mongo(db) => {
                let row = db
                    .collection::<BsonDocument>(&table)
                    .find_one(doc! { "_uid": project_id })
                    .collation(mongo_uid_collation())
                    .await
                    .map_err(|e| format!("mongo get_project: {e}"))?;
                Ok(row.map(project_from_mongo))
            }
        }
    }

    /// Loads up to `APP_LIMIT_SUBQUERY` webhooks for `project_internal_id` from `{ns}_webhooks`.
    pub async fn list_webhooks(&self, project_internal_id: &str) -> Result<Vec<WebhookRecord>, String> {
        let table = self.table("webhooks");
        let mut rows: Vec<WebhookRecord> = match &self.backend {
            DbBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("mysql conn: {e}"))?;
                let sql = format!(
                    "SELECT `_id`, `_uid`, `name`, `url`, `httpUser`, `httpPass`, \
                            `security`, `events`, `signatureKey`, `enabled`, `attempts` \
                     FROM `{table}` WHERE `projectInternalId` = ? LIMIT {LIMIT_SUBQUERY}"
                );
                let rows: Vec<MysqlRow> =
                    conn.exec(sql, (project_internal_id,)).await.map_err(|e| format!("mysql list_webhooks: {e}"))?;
                rows.into_iter().map(webhook_from_mysql).collect()
            }
            DbBackend::Postgres { .. } => {
                let sql = format!(
                    r#"SELECT "_id", "_uid", "name", "url", "httpUser", "httpPass",
                              "security", "events"::text, "signatureKey", "enabled", "attempts"
                       FROM "{table}" WHERE "projectInternalId" = $1 LIMIT {LIMIT_SUBQUERY}"#
                );
                let rows = self.backend.pg_query(&sql, &[&project_internal_id]).await?;
                rows.into_iter().map(webhook_from_pg).collect()
            }
            DbBackend::Mongo(db) => {
                let mut cursor = db
                    .collection::<BsonDocument>(&table)
                    .find(doc! { "projectInternalId": project_internal_id })
                    .collation(mongo_uid_collation())
                    .limit(LIMIT_SUBQUERY)
                    .await
                    .map_err(|e| format!("mongo list_webhooks: {e}"))?;
                let mut out = Vec::new();
                while let Some(doc) = cursor.try_next().await.map_err(|e| format!("mongo list_webhooks next: {e}"))? {
                    out.push(webhook_from_mongo(doc));
                }
                out
            }
        };
        let mut keys = HashMap::new();
        for webhook in &mut rows {
            // Rows written before `signatureKey` was encrypted hold it as it is.
            for (attribute, secret) in
                [("httpPass", &mut webhook.http_pass), ("signatureKey", &mut webhook.signature_key)]
            {
                match self.open(secret, project_internal_id, "webhooks", attribute, &mut keys).await {
                    Ok(plain) => *secret = plain,
                    Err(err) => {
                        secret.clear();
                        webhook.secret_error = Some(format!("{attribute}: {err}"));
                    }
                }
            }
        }
        Ok(rows)
    }

    /// The plaintext of `stored`, the `attribute` of a `collection` row of project `project` (an
    /// internal id). A project-key value decrypts with its key or fails; any other
    /// shape is a legacy envelope or plaintext. `keys` keeps the key rows read for one project.
    async fn open(
        &self,
        stored: &str,
        project: &str,
        collection: &str,
        attribute: &str,
        keys: &mut HashMap<u64, Option<project_key::Row>>,
    ) -> Result<String, String> {
        let Some(fields) = project_key::fields(stored) else {
            return decrypt_openssl_value(stored, &self.keys);
        };
        let sealed = project_key::Sealed::parse(&fields, project, &format!("{collection}.{attribute}"))?;
        let row = match keys.entry(sealed.version) {
            Entry::Occupied(row) => row.into_mut(),
            Entry::Vacant(slot) => slot.insert(self.project_key(project, sealed.version).await?),
        };
        let row = row.as_ref();
        let plain =
            sealed.open(row, project, collection, attribute, |version| self.keys.get(version).map(str::to_owned))?;
        String::from_utf8(plain).map_err(|_| format!("Encrypted value of {collection}.{attribute} is not UTF-8."))
    }

    /// The `projectKeys` row of `version` of the key of project `project`; `None` when missing.
    async fn project_key(&self, project: &str, version: u64) -> Result<Option<project_key::Row>, String> {
        let table = self.table("projectKeys");
        let id = project_key::row_id(project, version);
        match &self.backend {
            DbBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("mysql conn: {e}"))?;
                let sql = format!(
                    "SELECT `wrappedKey`, `wrapper`, `wrapperVersion`, `algorithm` FROM `{table}` WHERE `_uid` = ? LIMIT 1"
                );
                let row: Option<MysqlRow> =
                    conn.exec_first(sql, (&id,)).await.map_err(|e| format!("mysql project key {id}: {e}"))?;
                Ok(row.map(|row| project_key::Row {
                    wrapped_key: mysql_str(&row, "wrappedKey"),
                    wrapper: mysql_str(&row, "wrapper"),
                    wrapper_version: mysql_str(&row, "wrapperVersion"),
                    algorithm: mysql_str(&row, "algorithm"),
                }))
            }
            DbBackend::Postgres { .. } => {
                let sql = format!(
                    r#"SELECT "wrappedKey", "wrapper", "wrapperVersion", "algorithm" FROM "{table}" WHERE "_uid" = $1 LIMIT 1"#
                );
                let row = self.backend.pg_query_opt(&sql, &[&id]).await?;
                Ok(row.map(|row| project_key::Row {
                    wrapped_key: pg_str(&row, "wrappedKey"),
                    wrapper: pg_str(&row, "wrapper"),
                    wrapper_version: pg_str(&row, "wrapperVersion"),
                    algorithm: pg_str(&row, "algorithm"),
                }))
            }
            DbBackend::Mongo(db) => {
                let row = db
                    .collection::<BsonDocument>(&table)
                    .find_one(doc! { "_uid": &id })
                    .collation(mongo_uid_collation())
                    .await
                    .map_err(|e| format!("mongo project key {id}: {e}"))?;
                Ok(row.map(|row| project_key::Row {
                    wrapped_key: bson_str(&row, "wrappedKey"),
                    wrapper: bson_str(&row, "wrapper"),
                    wrapper_version: bson_str(&row, "wrapperVersion"),
                    algorithm: bson_str(&row, "algorithm"),
                }))
            }
        }
    }

    /// Atomically increments `attempts`, writes `logs`, and disables the webhook (`enabled = false`)
    /// if it crosses `threshold` while still enabled.
    /// Returns `Some(PausedWebhook)` iff this call claimed the pause transition.
    pub async fn record_failure_and_claim_pause(
        &self,
        webhook_id: &str,
        logs: &str,
        threshold: i64,
    ) -> Result<Option<PausedWebhook>, String> {
        let table = self.table("webhooks");
        let now_sql = format_sql_now();
        let now_iso = datetime::format_tz(Some(&now_sql)).unwrap_or_else(|| now_sql.clone());

        match &self.backend {
            DbBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("mysql conn: {e}"))?;
                let mut tx = conn
                    .start_transaction(mysql_async::TxOpts::default())
                    .await
                    .map_err(|e| format!("mysql tx start: {e}"))?;

                let select_sql =
                    format!("SELECT `attempts`, `enabled` FROM `{table}` WHERE `_uid` = ? LIMIT 1 FOR UPDATE");
                let row: Option<MysqlRow> = tx
                    .exec_first(select_sql, (webhook_id,))
                    .await
                    .map_err(|e| format!("mysql select for update: {e}"))?;

                let Some(row) = row else {
                    tx.commit().await.map_err(|e| format!("mysql tx commit: {e}"))?;
                    return Ok(None);
                };

                let attempts = mysql_i64(&row, "attempts") + 1;
                let was_enabled = mysql_bool(&row, "enabled");
                let pause = was_enabled && attempts >= threshold;

                if pause {
                    let update_sql = format!(
                        "UPDATE `{table}` SET `attempts` = ?, `logs` = ?, `enabled` = 0, `_updatedAt` = ? \
                         WHERE `_uid` = ?"
                    );
                    tx.exec_drop(update_sql, (attempts, logs, &now_sql, webhook_id))
                        .await
                        .map_err(|e| format!("mysql update pause: {e}"))?;
                } else {
                    let update_sql =
                        format!("UPDATE `{table}` SET `attempts` = ?, `logs` = ?, `_updatedAt` = ? WHERE `_uid` = ?");
                    tx.exec_drop(update_sql, (attempts, logs, &now_sql, webhook_id))
                        .await
                        .map_err(|e| format!("mysql update logs: {e}"))?;
                }

                tx.commit().await.map_err(|e| format!("mysql tx commit: {e}"))?;
                Ok(pause.then_some(PausedWebhook { attempts, updated_at: now_iso }))
            }
            DbBackend::Postgres { .. } => {
                let mut guard = self.backend.pg_lock().await?;
                let client = guard.as_mut().expect("connected pg client");
                let tx = client.transaction().await.map_err(|e| format!("pg tx start: {}", pg_err(&e)))?;

                let select_sql =
                    format!(r#"SELECT "attempts", "enabled" FROM "{table}" WHERE "_uid" = $1 LIMIT 1 FOR UPDATE"#);
                let row = tx
                    .query_opt(&select_sql, &[&webhook_id])
                    .await
                    .map_err(|e| format!("pg select for update: {}", pg_err(&e)))?;

                let Some(row) = row else {
                    tx.commit().await.map_err(|e| format!("pg tx commit: {}", pg_err(&e)))?;
                    return Ok(None);
                };

                let attempts = pg_i64(&row, "attempts") + 1;
                let was_enabled = pg_bool(&row, "enabled");
                let pause = was_enabled && attempts >= threshold;

                if pause {
                    let update_sql = format!(
                        r#"UPDATE "{table}" SET "attempts" = COALESCE("attempts", 0) + 1, "logs" = $1, "enabled" = FALSE,
                                  "_updatedAt" = $2::text::timestamp
                           WHERE "_uid" = $3"#
                    );
                    tx.execute(&update_sql, &[&logs, &now_sql, &webhook_id])
                        .await
                        .map_err(|e| format!("pg update pause: {}", pg_err(&e)))?;
                } else {
                    let update_sql = format!(
                        r#"UPDATE "{table}" SET "attempts" = COALESCE("attempts", 0) + 1, "logs" = $1,
                                  "_updatedAt" = $2::text::timestamp
                           WHERE "_uid" = $3"#
                    );
                    tx.execute(&update_sql, &[&logs, &now_sql, &webhook_id])
                        .await
                        .map_err(|e| format!("pg update logs: {}", pg_err(&e)))?;
                }

                tx.commit().await.map_err(|e| format!("pg tx commit: {}", pg_err(&e)))?;
                Ok(pause.then_some(PausedWebhook { attempts, updated_at: now_iso }))
            }
            DbBackend::Mongo(db) => {
                let coll = db.collection::<BsonDocument>(&table);
                let now_bson = BsonDateTime::parse_rfc3339_str(&now_iso).unwrap_or_else(|_| BsonDateTime::now());
                let next_attempts = doc! { "$add": [{ "$ifNull": ["$attempts", 0_i64] }, 1_i64] };
                let pipeline = vec![doc! {
                    "$set": {
                        "attempts": next_attempts.clone(),
                        "logs": { "$literal": logs },
                        "_updatedAt": now_bson,
                        "enabled": {
                            "$cond": {
                                "if": {
                                    "$and": [
                                        { "$eq": ["$enabled", true] },
                                        { "$gte": [next_attempts, threshold] },
                                    ]
                                },
                                "then": false,
                                "else": "$enabled",
                            }
                        }
                    }
                }];
                let before = coll
                    .find_one_and_update(doc! { "_uid": webhook_id }, pipeline)
                    .collation(mongo_uid_collation())
                    .return_document(ReturnDocument::Before)
                    .await
                    .map_err(|e| format!("mongo record_failure: {e}"))?;

                let Some(before) = before else {
                    return Ok(None);
                };

                let attempts = bson_i64(&before, "attempts") + 1;
                let was_enabled = bson_bool(&before, "enabled");
                let pause = was_enabled && attempts >= threshold;
                Ok(pause.then_some(PausedWebhook { attempts, updated_at: now_iso }))
            }
        }
    }

    /// Resets `attempts = 0` on a webhook after a successful delivery.
    pub async fn reset_attempts(&self, webhook_id: &str) -> Result<(), String> {
        let table = self.table("webhooks");
        let now_sql = format_sql_now();
        match &self.backend {
            DbBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("mysql conn: {e}"))?;
                let sql = format!("UPDATE `{table}` SET `attempts` = 0, `_updatedAt` = ? WHERE `_uid` = ?");
                conn.exec_drop(sql, (&now_sql, webhook_id)).await.map_err(|e| format!("mysql reset_attempts: {e}"))?;
                Ok(())
            }
            DbBackend::Postgres { .. } => {
                let sql = format!(
                    r#"UPDATE "{table}" SET "attempts" = 0, "_updatedAt" = $1::text::timestamp WHERE "_uid" = $2"#
                );
                self.backend.pg_execute(&sql, &[&now_sql, &webhook_id]).await?;
                Ok(())
            }
            DbBackend::Mongo(db) => {
                let now_iso = datetime::format_tz(Some(&now_sql)).unwrap_or_else(|| now_sql.clone());
                let now_bson = BsonDateTime::parse_rfc3339_str(&now_iso).unwrap_or_else(|_| BsonDateTime::now());
                db.collection::<BsonDocument>(&table)
                    .update_one(
                        doc! { "_uid": webhook_id },
                        doc! { "$set": { "attempts": 0_i64, "_updatedAt": now_bson } },
                    )
                    .collation(mongo_uid_collation())
                    .await
                    .map_err(|e| format!("mongo reset_attempts: {e}"))?;
                Ok(())
            }
        }
    }

    /// Finds team owners (`roles` contains `"owner"`, case-insensitive) for `team_internal_id`.
    pub async fn find_team_owners(&self, team_internal_id: &str) -> Result<Vec<OwnerUser>, String> {
        if team_internal_id.is_empty() {
            return Ok(Vec::new());
        }
        let memberships_table = self.table("memberships");
        let users_table = self.table("users");

        let mut user_ids: Vec<String> = Vec::new();
        match &self.backend {
            DbBackend::Mysql(pool) => {
                let mut conn = pool.get_conn().await.map_err(|e| format!("mysql conn: {e}"))?;
                let sql = format!(
                    "SELECT `userId`, `roles` FROM `{memberships_table}` \
                     WHERE `teamInternalId` = ? LIMIT {LIMIT_SUBQUERY}"
                );
                let rows: Vec<MysqlRow> =
                    conn.exec(sql, (team_internal_id,)).await.map_err(|e| format!("mysql memberships: {e}"))?;
                for row in rows {
                    let roles = mysql_json_or_string(&row, "roles");
                    if has_owner_role(&roles) {
                        let uid = mysql_str(&row, "userId");
                        if !uid.is_empty() && !user_ids.contains(&uid) {
                            user_ids.push(uid);
                        }
                    }
                }
                if user_ids.is_empty() {
                    return Ok(Vec::new());
                }
                let placeholders = vec!["?"; user_ids.len()].join(", ");
                let users_sql = format!(
                    "SELECT `_id`, `_uid`, `email`, `name` FROM `{users_table}` \
                     WHERE `_uid` IN ({placeholders}) LIMIT {LIMIT_SUBQUERY}"
                );
                let params: Vec<MysqlValue> = user_ids.iter().map(|id| MysqlValue::from(id.as_str())).collect();
                let urows: Vec<MysqlRow> = conn
                    .exec(users_sql, mysql_async::Params::Positional(params))
                    .await
                    .map_err(|e| format!("mysql users: {e}"))?;
                Ok(urows
                    .into_iter()
                    .map(|r| OwnerUser {
                        id: mysql_str(&r, "_uid"),
                        sequence: mysql_i64(&r, "_id").to_string(),
                        email: mysql_str(&r, "email"),
                        name: mysql_str(&r, "name"),
                    })
                    .collect())
            }
            DbBackend::Postgres { .. } => {
                let sql = format!(
                    r#"SELECT "userId", "roles"::text FROM "{memberships_table}"
                       WHERE "teamInternalId" = $1 LIMIT {LIMIT_SUBQUERY}"#
                );
                let rows = self.backend.pg_query(&sql, &[&team_internal_id]).await?;
                for row in rows {
                    let roles = Value::String(pg_str(&row, "roles"));
                    if has_owner_role(&roles) {
                        let uid = pg_str(&row, "userId");
                        if !uid.is_empty() && !user_ids.contains(&uid) {
                            user_ids.push(uid);
                        }
                    }
                }
                if user_ids.is_empty() {
                    return Ok(Vec::new());
                }
                let users_sql = format!(
                    r#"SELECT "_id", "_uid", "email", "name" FROM "{users_table}"
                       WHERE "_uid" = ANY($1) LIMIT {LIMIT_SUBQUERY}"#
                );
                let urows = self.backend.pg_query(&users_sql, &[&user_ids]).await?;
                Ok(urows
                    .into_iter()
                    .map(|r| OwnerUser {
                        id: pg_str(&r, "_uid"),
                        sequence: pg_i64(&r, "_id").to_string(),
                        email: pg_str(&r, "email"),
                        name: pg_str(&r, "name"),
                    })
                    .collect())
            }
            DbBackend::Mongo(db) => {
                let mut mcursor = db
                    .collection::<BsonDocument>(&memberships_table)
                    .find(doc! { "teamInternalId": team_internal_id })
                    .collation(mongo_uid_collation())
                    .limit(LIMIT_SUBQUERY)
                    .await
                    .map_err(|e| format!("mongo memberships: {e}"))?;
                while let Some(row) = mcursor.try_next().await.map_err(|e| format!("mongo memberships next: {e}"))? {
                    let roles = bson_json_or_string(&row, "roles");
                    if has_owner_role(&roles) {
                        let uid = bson_str(&row, "userId");
                        if !uid.is_empty() && !user_ids.contains(&uid) {
                            user_ids.push(uid);
                        }
                    }
                }
                if user_ids.is_empty() {
                    return Ok(Vec::new());
                }
                let mut ucursor = db
                    .collection::<BsonDocument>(&users_table)
                    .find(doc! { "_uid": { "$in": &user_ids } })
                    .collation(mongo_uid_collation())
                    .limit(LIMIT_SUBQUERY)
                    .await
                    .map_err(|e| format!("mongo users: {e}"))?;
                let mut owners = Vec::new();
                while let Some(row) = ucursor.try_next().await.map_err(|e| format!("mongo users next: {e}"))? {
                    owners.push(OwnerUser {
                        id: bson_str(&row, "_uid"),
                        sequence: bson_id_str(&row, "_id"),
                        email: bson_str(&row, "email"),
                        name: bson_str(&row, "name"),
                    });
                }
                Ok(owners)
            }
        }
    }
}

/// Purges a cached platform document in Redis using Utopia Database's exact key format:
/// `default-cache-console:{schema}:{namespace}::collection:{collection}:{id}`.
pub async fn purge_cached_platform_document(
    cache: Option<&Cache>,
    schema: &str,
    namespace: &str,
    collection: &str,
    document_id: &str,
) {
    let Some(cache) = cache else {
        return;
    };
    if document_id.is_empty() {
        return;
    }
    let key = format!("default-cache-console:{schema}:{namespace}::collection:{collection}:{document_id}");
    for attempt in 0..3 {
        if cache.purge(&key, "").await.is_ok() {
            return;
        }
        if attempt < 2 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

impl DbBackend {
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
            "mongodb" | "mongodb+srv" => {
                let mut connection =
                    ConnectionString::parse(raw_dsn).map_err(|e| format!("invalid mongodb DSN: {e}"))?;
                // PHP's Mongo client defaults authSource to admin even when the DSN selects a data database.
                if let Some(credential) = connection.credential.as_mut() {
                    credential.source.get_or_insert_with(|| "admin".into());
                }
                let options = ClientOptions::parse(connection).await.map_err(|e| format!("mongodb options: {e}"))?;
                let db = mongodb::Client::with_options(options)
                    .map_err(|e| format!("mongodb client: {e}"))?
                    .default_database()
                    .ok_or_else(|| "missing MongoDB database name".to_owned())?;
                Ok(Self::Mongo(db))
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

fn project_from_mysql(row: MysqlRow) -> ProjectRecord {
    ProjectRecord {
        id: mysql_str(&row, "_uid"),
        sequence: mysql_i64(&row, "_id").to_string(),
        name: mysql_str(&row, "name"),
        team_internal_id: mysql_str(&row, "teamInternalId"),
        region: mysql_str(&row, "region"),
        database: mysql_str(&row, "database"),
    }
}

fn project_from_pg(row: PgRow) -> ProjectRecord {
    ProjectRecord {
        id: pg_str(&row, "_uid"),
        sequence: pg_i64(&row, "_id").to_string(),
        name: pg_str(&row, "name"),
        team_internal_id: pg_str(&row, "teamInternalId"),
        region: pg_str(&row, "region"),
        database: pg_str(&row, "database"),
    }
}

fn webhook_from_mysql(row: MysqlRow) -> WebhookRecord {
    WebhookRecord {
        id: mysql_str(&row, "_uid"),
        sequence: mysql_i64(&row, "_id").to_string(),
        name: mysql_str(&row, "name"),
        url: mysql_str(&row, "url"),
        http_user: mysql_str(&row, "httpUser"),
        // Stored as is: `PlatformDb::open()` decrypts it.
        http_pass: mysql_str(&row, "httpPass"),
        secret_error: None,
        security: mysql_bool(&row, "security"),
        events: parse_events_array(&mysql_str(&row, "events")),
        signature_key: mysql_str(&row, "signatureKey"),
        enabled: mysql_bool(&row, "enabled"),
        attempts: mysql_i64(&row, "attempts"),
    }
}

fn webhook_from_pg(row: PgRow) -> WebhookRecord {
    WebhookRecord {
        id: pg_str(&row, "_uid"),
        sequence: pg_i64(&row, "_id").to_string(),
        name: pg_str(&row, "name"),
        url: pg_str(&row, "url"),
        http_user: pg_str(&row, "httpUser"),
        // Stored as is: `PlatformDb::open()` decrypts it.
        http_pass: pg_str(&row, "httpPass"),
        secret_error: None,
        security: pg_bool(&row, "security"),
        events: parse_events_array(&pg_str(&row, "events")),
        signature_key: pg_str(&row, "signatureKey"),
        enabled: pg_bool(&row, "enabled"),
        attempts: pg_i64(&row, "attempts"),
    }
}

fn parse_events_array(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(trimmed) {
        return items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    }
    Vec::new()
}

#[derive(Deserialize)]
struct OpenSslEnvelope {
    data: String,
    #[serde(default)]
    method: String,
    iv: String,
    tag: String,
    version: String,
}

/// Decrypts a PHP `Appwrite\OpenSSL\OpenSSL::encrypt()` JSON envelope (`aes-128-gcm`).
/// Returns `Ok(plaintext)` when `raw` is a valid encrypted envelope and the matching key is present,
/// or `Ok(raw.to_owned())` if `raw` is empty or plaintext.
pub fn decrypt_openssl_value(raw: &str, keys: &OpenSslKeys) -> Result<String, String> {
    if raw.is_empty() || !raw.trim_start().starts_with('{') {
        return Ok(raw.to_owned());
    }
    let Ok(env) = serde_json::from_str::<OpenSslEnvelope>(raw) else {
        return Ok(raw.to_owned());
    };
    if !env.method.is_empty() && !env.method.eq_ignore_ascii_case("aes-128-gcm") {
        return Err(format!("unsupported OpenSSL cipher method '{}'", env.method));
    }
    let key_str = keys.get(&env.version).ok_or_else(|| format!("missing _APP_OPENSSL_KEY_V{}", env.version))?;

    // PHP openssl_decrypt with aes-128-gcm truncates or zero-pads the key to 16 bytes.
    let mut key = [0u8; 16];
    let raw_key = key_str.as_bytes();
    let copy_len = raw_key.len().min(16);
    key[..copy_len].copy_from_slice(&raw_key[..copy_len]);

    let iv = hex::decode(&env.iv).map_err(|e| format!("invalid openssl iv hex: {e}"))?;
    let tag_bytes = hex::decode(&env.tag).map_err(|e| format!("invalid openssl tag hex: {e}"))?;
    let mut ciphertext = base64::engine::general_purpose::STANDARD
        .decode(&env.data)
        .map_err(|e| format!("invalid openssl data base64: {e}"))?;

    if iv.len() != 12 || tag_bytes.len() != 16 {
        return Err(format!("invalid AES-128-GCM iv/tag lengths ({}/{})", iv.len(), tag_bytes.len()));
    }

    let cipher = Aes128Gcm::new_from_slice(&key).map_err(|e| format!("aes key init: {e}"))?;
    let nonce = Nonce::from_slice(&iv);
    let tag = Tag::from_slice(&tag_bytes);
    cipher
        .decrypt_in_place_detached(nonce, b"", &mut ciphertext, tag)
        .map_err(|_| "AES-128-GCM authentication failed".to_owned())?;

    String::from_utf8(ciphertext).map_err(|e| format!("decrypted payload is not UTF-8: {e}"))
}

fn mysql_str(row: &MysqlRow, col: &str) -> String {
    match row.get_opt::<MysqlValue, _>(col) {
        Some(Ok(MysqlValue::Bytes(b))) => String::from_utf8_lossy(&b).into_owned(),
        Some(Ok(MysqlValue::Int(v))) => v.to_string(),
        Some(Ok(MysqlValue::UInt(v))) => v.to_string(),
        Some(Ok(MysqlValue::Date(y, m, d, h, mi, s, us))) => {
            format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}.{:03}", us / 1000)
        }
        _ => String::new(),
    }
}

fn mysql_json_or_string(row: &MysqlRow, col: &str) -> Value {
    let s = mysql_str(row, col);
    serde_json::from_str(&s).unwrap_or(Value::String(s))
}

fn mysql_i64(row: &MysqlRow, col: &str) -> i64 {
    match row.get_opt::<MysqlValue, _>(col) {
        Some(Ok(MysqlValue::Int(v))) => v,
        Some(Ok(MysqlValue::UInt(v))) => v as i64,
        Some(Ok(MysqlValue::Bytes(b))) => String::from_utf8_lossy(&b).parse().unwrap_or(0),
        _ => 0,
    }
}

fn mysql_bool(row: &MysqlRow, col: &str) -> bool {
    match row.get_opt::<MysqlValue, _>(col) {
        Some(Ok(MysqlValue::Int(v))) => v != 0,
        Some(Ok(MysqlValue::UInt(v))) => v != 0,
        Some(Ok(MysqlValue::Bytes(b))) => matches!(b.as_slice(), b"1" | b"true" | b"TRUE"),
        _ => false,
    }
}

fn pg_str(row: &PgRow, col: &str) -> String {
    row.try_get::<_, Option<String>>(col).ok().flatten().unwrap_or_default()
}

fn pg_i64(row: &PgRow, col: &str) -> i64 {
    if let Ok(Some(v)) = row.try_get::<_, Option<i64>>(col) {
        return v;
    }
    if let Ok(Some(v)) = row.try_get::<_, Option<i32>>(col) {
        return i64::from(v);
    }
    0
}

fn pg_bool(row: &PgRow, col: &str) -> bool {
    row.try_get::<_, Option<bool>>(col).ok().flatten().unwrap_or(false)
}

fn mongo_uid_collation() -> Collation {
    Collation::builder().locale("en").strength(CollationStrength::Primary).build()
}

fn project_from_mongo(row: BsonDocument) -> ProjectRecord {
    ProjectRecord {
        id: bson_str(&row, "_uid"),
        sequence: bson_id_str(&row, "_id"),
        name: bson_str(&row, "name"),
        team_internal_id: bson_str(&row, "teamInternalId"),
        region: bson_str(&row, "region"),
        database: bson_str(&row, "database"),
    }
}

fn webhook_from_mongo(row: BsonDocument) -> WebhookRecord {
    WebhookRecord {
        id: bson_str(&row, "_uid"),
        sequence: bson_id_str(&row, "_id"),
        name: bson_str(&row, "name"),
        url: bson_str(&row, "url"),
        http_user: bson_str(&row, "httpUser"),
        // Stored as is: `PlatformDb::open()` decrypts it.
        http_pass: bson_str(&row, "httpPass"),
        secret_error: None,
        security: bson_bool(&row, "security"),
        events: bson_events(&row, "events"),
        signature_key: bson_str(&row, "signatureKey"),
        enabled: bson_bool(&row, "enabled"),
        attempts: bson_i64(&row, "attempts"),
    }
}

fn bson_id_str(doc: &BsonDocument, key: &str) -> String {
    match doc.get(key) {
        Some(Bson::ObjectId(oid)) => oid.to_hex(),
        Some(Bson::Int64(v)) => v.to_string(),
        Some(Bson::Int32(v)) => v.to_string(),
        Some(Bson::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn bson_str(doc: &BsonDocument, key: &str) -> String {
    match doc.get(key) {
        Some(Bson::String(s)) => s.clone(),
        Some(Bson::Int64(v)) => v.to_string(),
        Some(Bson::Int32(v)) => v.to_string(),
        Some(Bson::ObjectId(oid)) => oid.to_hex(),
        _ => String::new(),
    }
}

fn bson_i64(doc: &BsonDocument, key: &str) -> i64 {
    match doc.get(key) {
        Some(Bson::Int64(v)) => *v,
        Some(Bson::Int32(v)) => i64::from(*v),
        Some(Bson::Double(v)) => *v as i64,
        Some(Bson::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn bson_bool(doc: &BsonDocument, key: &str) -> bool {
    match doc.get(key) {
        Some(Bson::Boolean(b)) => *b,
        Some(Bson::Int32(v)) => *v != 0,
        Some(Bson::Int64(v)) => *v != 0,
        Some(Bson::String(s)) => matches!(s.as_str(), "1" | "true" | "TRUE"),
        _ => false,
    }
}

fn bson_events(doc: &BsonDocument, key: &str) -> Vec<String> {
    match doc.get(key) {
        Some(Bson::Array(items)) => items.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        Some(Bson::String(s)) => parse_events_array(s),
        _ => Vec::new(),
    }
}

fn bson_json_or_string(doc: &BsonDocument, key: &str) -> Value {
    match doc.get(key) {
        Some(Bson::Array(items)) => {
            Value::Array(items.iter().filter_map(|v| v.as_str().map(|s| Value::String(s.to_owned()))).collect())
        }
        Some(Bson::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.clone())),
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use aes_gcm::aead::{AeadInPlace, KeyInit};
    use aes_gcm::{Aes128Gcm, Nonce};
    use base64::Engine as _;
    use serde_json::json;

    use super::{OpenSslKeys, bson_json_or_string, decrypt_openssl_value, project_from_mongo, webhook_from_mongo};
    use mongodb::bson::{doc, oid::ObjectId};

    #[test]
    fn decodes_mongo_project_webhook_and_roles() {
        let oid = ObjectId::parse_str("65a1b2c3d4e5f60708090a0b").unwrap();
        let proj = project_from_mongo(doc! {
            "_id": oid,
            "_uid": "proj1",
            "name": "Demo",
            "teamInternalId": "65a1b2c3d4e5f60708090a0c",
            "region": "default",
            "database": "console",
        });
        assert_eq!(proj.id, "proj1");
        assert_eq!(proj.sequence, "65a1b2c3d4e5f60708090a0b");
        assert_eq!(proj.team_internal_id, "65a1b2c3d4e5f60708090a0c");

        let wh = webhook_from_mongo(doc! {
            "_id": oid,
            "_uid": "wh1",
            "name": "Hook",
            "url": "https://example.test/hook",
            "httpUser": "alice",
            "httpPass": "plain",
            "security": true,
            "events": ["users.*.create", "databases.*.documents.*.create"],
            "signatureKey": "sig",
            "enabled": true,
            "attempts": 3_i32,
        });
        assert_eq!(wh.id, "wh1");
        assert_eq!(wh.sequence, "65a1b2c3d4e5f60708090a0b");
        assert_eq!(wh.http_pass, "plain");
        assert!(wh.secret_error.is_none());
        assert!(wh.security);
        assert!(wh.enabled);
        assert_eq!(wh.attempts, 3);
        assert_eq!(wh.events, vec!["users.*.create", "databases.*.documents.*.create"]);

        let roles = bson_json_or_string(&doc! { "roles": ["owner", "developer"] }, "roles");
        assert!(crate::alert::has_owner_role(&roles));
    }

    #[test]
    fn decrypts_php_aes_128_gcm_envelope() {
        let secret_key = "my-super-secret-openssl-key-v1";
        let mut key_bytes = [0u8; 16];
        key_bytes.copy_from_slice(&secret_key.as_bytes()[..16]);
        let cipher = Aes128Gcm::new_from_slice(&key_bytes).unwrap();
        let iv = [7u8; 12];
        let mut buf = b"hunter2".to_vec();
        let tag = cipher.encrypt_in_place_detached(Nonce::from_slice(&iv), b"", &mut buf).unwrap();

        let envelope = json!({
            "data": base64::engine::general_purpose::STANDARD.encode(&buf),
            "method": "aes-128-gcm",
            "iv": hex::encode(iv),
            "tag": hex::encode(tag),
            "version": "1",
        })
        .to_string();

        let keys = OpenSslKeys { keys: HashMap::from([("1".into(), secret_key.into())]) };

        assert_eq!(decrypt_openssl_value(&envelope, &keys).unwrap(), "hunter2");
        assert_eq!(decrypt_openssl_value("plain-password", &keys).unwrap(), "plain-password");
        assert_eq!(decrypt_openssl_value("", &keys).unwrap(), "");
        assert!(decrypt_openssl_value(&envelope, &OpenSslKeys::default()).is_err());
        let wrong_keys = OpenSslKeys { keys: HashMap::from([("1".into(), "wrong-secret-key-0000".into())]) };
        assert!(decrypt_openssl_value(&envelope, &wrong_keys).is_err());
    }
}
