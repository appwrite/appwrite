//! Platform and project database storage for `task-schedule-messages`, matching
//! `Appwrite\Schedule\Source\Database` and `Appwrite\Schedule\Source\Messages`.
//!
//! Powered by `utopia-database` (MySQL/MariaDB, PostgreSQL, and MongoDB gated by Cargo features,
//! all enabled by default).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;

use serde_json::{Map, Value as JsonValue};
use time::OffsetDateTime;
use tokio::sync::OnceCell;
use utopia_cache::Cache;
use utopia_database::adapter::pool::{Pool, PoolOptions, Pooled};
use utopia_database::database::Hook;
use utopia_database::datetime::Timestamp;
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::value::to_text;
use utopia_database::{Authorization, Database, Document, Kind, PermissionType, Query, Value};
use utopia_dsn::Dsn;
use utopia_pools::Channel;

use crate::config::NamedDsn;
use crate::source::RESOURCE_TYPE_MESSAGE;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Database::rows()`.
const PAGE_SIZE: i64 = 10_000;
/// Maximum IDs per batched `Query::equal("$id", ...)` query during snapshot prewarming.
const BATCH_SIZE: usize = 500;

/// One row read from `<platform_namespace>_schedules` (`resourceType = 'message'`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRow {
    /// Internal auto-increment sequence (`_id` / `$sequence`), used as `utopia_schedule::Row::id`.
    pub sequence: String,
    /// Document ID (`_uid` / `$id`).
    pub id: String,
    /// Owning project ID (`projectId`).
    pub project_id: String,
    /// Target message ID (`resourceId`).
    pub resource_id: String,
    /// Resource type (`message`).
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
    /// Last recorded access (`accessedAt`), read by [`crate::access::ProjectAccess`] and never published.
    pub accessed_at: String,
}

impl ProjectRecord {
    /// Serializes to `Appwrite\Event\Message\ProjectContext::toArray()`.
    pub fn to_context_json(&self) -> JsonValue {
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
                map.insert(key.to_owned(), JsonValue::String(value.clone()));
            }
        }
        if !self.read_permissions.is_empty() {
            map.insert(
                "readPermissions".to_owned(),
                JsonValue::Array(self.read_permissions.iter().cloned().map(JsonValue::String).collect()),
            );
        }
        JsonValue::Object(map)
    }
}

/// A project's message: only that it exists, as `v1-messaging` carries its ID and the worker reads the rest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageRecord {
    pub id: String,
}

/// Abstract storage trait so source and dispatch logic are unit-testable without a live database.
pub trait MessageScheduleStore: Send + Sync {
    /// Lists every active message schedule in `region`, ordered by `_id ASC`.
    fn list_active(&self, region: &str) -> impl Future<Output = Result<Vec<ScheduleRow>, String>> + Send;

    /// Lists every message schedule in `region` with `resourceUpdatedAt >= since`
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

    /// Loads a message from the project's database shard.
    fn get_message(
        &self,
        project: &ProjectRecord,
        message_id: &str,
    ) -> impl Future<Output = Result<Option<MessageRecord>, String>> + Send;

    /// Batch-loads messages for one project from its database shard.
    ///
    /// Defaults to sequential [`Self::get_message`] calls for test doubles or simple stores.
    fn get_messages(
        &self,
        project: &ProjectRecord,
        message_ids: &[String],
    ) -> impl Future<Output = Result<HashMap<String, MessageRecord>, String>> + Send {
        async move {
            let mut out = HashMap::new();
            for id in message_ids {
                if !id.is_empty()
                    && !out.contains_key(id)
                    && let Some(message) = self.get_message(project, id).await?
                {
                    out.insert(message.id.clone(), message);
                }
            }
            Ok(out)
        }
    }

    /// Deletes a schedule document (and its permission rows) by `$id` (`_uid`).
    fn delete_schedule(&self, schedule_id: &str) -> impl Future<Output = Result<(), String>> + Send;
}

struct ShardPool {
    pool: Pool<Channel<Pooled>>,
    warmed: OnceCell<()>,
}

/// Platform + project shard [`MessageScheduleStore`] backed by [`utopia_database::Database`].
pub struct PlatformMessageStore {
    platform: Database,
    cache: Arc<Cache>,
    shards: HashMap<String, Arc<ShardPool>>,
    shared_tables: Vec<String>,
    migration_mapping: HashMap<String, String>,
}

impl PlatformMessageStore {
    /// Connects to the platform database and prepares lazy pools for all configured project shards.
    pub async fn connect(
        console_dsn: &str,
        platform_namespace: &str,
        project_dsns: &[NamedDsn],
        shared_tables: Vec<String>,
        migration_mapping: HashMap<String, String>,
        cache: Arc<Cache>,
    ) -> Result<Self, String> {
        let console_pool = Pool::connect(console_dsn, PoolOptions::new("console").size(4))
            .await
            .map_err(|error| format!("console DB connect failed: {error}"))?;
        let platform = Database::new(Arc::new(console_pool), Arc::clone(&cache));
        configure_database(&platform, platform_namespace, "console DB")?;

        let mut by_dsn: HashMap<String, Arc<ShardPool>> = HashMap::new();
        let mut shards: HashMap<String, Arc<ShardPool>> = HashMap::new();
        for entry in project_dsns {
            let shard = match by_dsn.get(&entry.dsn) {
                Some(existing) => Arc::clone(existing),
                None => {
                    let pool = Pool::from_dsn(&entry.dsn, PoolOptions::new(&entry.name).size(4))
                        .map_err(|error| format!("invalid {} DB DSN: {error}", entry.name))?;
                    let shard = Arc::new(ShardPool { pool, warmed: OnceCell::new() });
                    by_dsn.insert(entry.dsn.clone(), Arc::clone(&shard));
                    shard
                }
            };
            shards.insert(entry.name.clone(), shard);
        }

        Ok(Self { platform, cache, shards, shared_tables, migration_mapping })
    }

    /// Returns the shared platform [`Database`] handle.
    pub fn database(&self) -> &Database {
        &self.platform
    }

    async fn project_database(&self, project: &ProjectRecord) -> Result<Database, String> {
        let (pool_name, namespace, shared) =
            resolve_shard_target(&project.database, &project.sequence, &self.shared_tables, &self.migration_mapping)?;
        let shard = self
            .shards
            .get(&pool_name)
            .or_else(|| self.shards.get("database_db_main"))
            .ok_or_else(|| format!("unknown project database pool '{pool_name}'"))?;
        shard
            .warmed
            .get_or_try_init(|| async {
                shard.pool.warm().await.map_err(|error| format!("project DB '{pool_name}' connect failed: {error}"))
            })
            .await?;

        let handle = shard.pool.handle();
        let db = Database::new(Arc::new(handle), Arc::clone(&self.cache));
        configure_database(&db, &namespace, "project DB")?;
        if shared {
            if project.sequence.is_empty() {
                return Err("missing project sequence for shared database".to_owned());
            }
            let tenant: i64 = project
                .sequence
                .parse()
                .map_err(|_| format!("invalid numeric project sequence '{}'", project.sequence))?;
            db.set_shared_tables(true);
            db.set_tenant(Value::from(tenant));
            db.add_hook(Hook::write(Arc::new(Tenancy::default())))
                .map_err(|error| format!("project DB tenancy hook failed: {error}"))?;
        }
        Ok(db)
    }

    async fn paginate_schedules(&self, base: Vec<Query>) -> Result<Vec<ScheduleRow>, String> {
        let mut out = Vec::new();
        let mut cursor: Option<Document> = None;

        loop {
            let mut queries = base.clone();
            queries.push(Query::order_asc("$sequence", None));
            queries.push(Query::limit(PAGE_SIZE));
            if let Some(after) = cursor.as_ref() {
                queries.push(Query::cursor_after(after));
            }

            let page = self
                .platform
                .find("schedules", queries, PermissionType::Read)
                .await
                .map_err(|error| format!("schedules query failed: {error}"))?;
            let done = (page.len() as i64) < PAGE_SIZE;
            cursor = page.last().cloned();
            out.extend(page.iter().map(doc_to_schedule));
            if done {
                break;
            }
        }

        Ok(out)
    }
}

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

impl MessageScheduleStore for PlatformMessageStore {
    async fn list_active(&self, region: &str) -> Result<Vec<ScheduleRow>, String> {
        self.paginate_schedules(vec![
            Query::equal("region", [region]),
            Query::equal("resourceType", [RESOURCE_TYPE_MESSAGE]),
            Query::equal("active", [true]),
        ])
        .await
    }

    async fn list_since(&self, region: &str, since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
        self.paginate_schedules(vec![
            Query::equal("region", [region]),
            Query::equal("resourceType", [RESOURCE_TYPE_MESSAGE]),
            Query::greater_than_equal("resourceUpdatedAt", Timestamp::from(since).format_tz()),
        ])
        .await
    }

    async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
        if project_id.is_empty() {
            return Ok(None);
        }
        let doc = self
            .platform
            .get_document("projects", project_id, Vec::new(), false)
            .await
            .map_err(|error| format!("project lookup failed: {error}"))?;
        Ok((!doc.is_empty()).then(|| doc_to_project(&doc)))
    }

    async fn get_projects(&self, project_ids: &[String]) -> Result<HashMap<String, ProjectRecord>, String> {
        let mut seen = HashSet::with_capacity(project_ids.len());
        let unique: Vec<&str> =
            project_ids.iter().map(String::as_str).filter(|id| !id.is_empty() && seen.insert(*id)).collect();
        if unique.is_empty() {
            return Ok(HashMap::new());
        }
        if unique.len() == 1 {
            let mut out = HashMap::new();
            if let Some(project) = self.get_project(unique[0]).await? {
                out.insert(project.id.clone(), project);
            }
            return Ok(out);
        }

        let mut out = HashMap::with_capacity(unique.len());
        for chunk in unique.chunks(BATCH_SIZE) {
            let docs = self
                .platform
                .find(
                    "projects",
                    vec![Query::equal("$id", chunk.to_vec()), Query::limit(chunk.len() as i64)],
                    PermissionType::Read,
                )
                .await
                .map_err(|error| format!("projects batch lookup failed: {error}"))?;
            for doc in &docs {
                let record = doc_to_project(doc);
                out.insert(record.id.clone(), record);
            }
        }
        Ok(out)
    }

    async fn get_message(&self, project: &ProjectRecord, message_id: &str) -> Result<Option<MessageRecord>, String> {
        if message_id.is_empty() {
            return Ok(None);
        }
        let db = self.project_database(project).await?;
        let doc = db
            .get_document("messages", message_id, Vec::new(), false)
            .await
            .map_err(|error| format!("message lookup failed: {error}"))?;
        Ok((!doc.is_empty()).then(|| MessageRecord { id: doc.id().to_owned() }))
    }

    async fn get_messages(
        &self,
        project: &ProjectRecord,
        message_ids: &[String],
    ) -> Result<HashMap<String, MessageRecord>, String> {
        let mut seen = HashSet::with_capacity(message_ids.len());
        let unique: Vec<&str> =
            message_ids.iter().map(String::as_str).filter(|id| !id.is_empty() && seen.insert(*id)).collect();
        if unique.is_empty() {
            return Ok(HashMap::new());
        }
        if unique.len() == 1 {
            let mut out = HashMap::new();
            if let Some(message) = self.get_message(project, unique[0]).await? {
                out.insert(message.id.clone(), message);
            }
            return Ok(out);
        }

        let db = self.project_database(project).await?;
        let mut out = HashMap::with_capacity(unique.len());
        for chunk in unique.chunks(BATCH_SIZE) {
            let docs = db
                .find(
                    "messages",
                    vec![Query::select(["$id"]), Query::equal("$id", chunk.to_vec()), Query::limit(chunk.len() as i64)],
                    PermissionType::Read,
                )
                .await
                .map_err(|error| format!("messages batch lookup failed: {error}"))?;
            for doc in &docs {
                out.insert(doc.id().to_owned(), MessageRecord { id: doc.id().to_owned() });
            }
        }
        Ok(out)
    }

    async fn delete_schedule(&self, schedule_id: &str) -> Result<(), String> {
        if schedule_id.is_empty() {
            return Ok(());
        }
        match self.platform.delete_document("schedules", schedule_id).await {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == Kind::NotFound => Ok(()),
            Err(error) => Err(format!("schedule delete failed: {error}")),
        }
    }
}

pub(crate) fn configure_database(db: &Database, namespace: &str, label: &str) -> Result<(), String> {
    if db.database().is_empty() {
        db.set_database(DEFAULT_DATABASE);
    }
    db.set_namespace(namespace);
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_drop_unknown_attributes(true);
    db.set_filtering(false);
    db.add_hook(Hook::write(Arc::new(Permissions::new())))
        .map_err(|error| format!("{label} permissions hook failed: {error}"))?;
    Ok(())
}

fn doc_to_schedule(doc: &Document) -> ScheduleRow {
    ScheduleRow {
        sequence: doc.sequence().map(to_text).unwrap_or_default(),
        id: doc.id().to_owned(),
        project_id: doc_str(doc, "projectId"),
        resource_id: doc_str(doc, "resourceId"),
        resource_type: RESOURCE_TYPE_MESSAGE.to_owned(),
        schedule: doc_str(doc, "schedule"),
        active: doc_bool(doc, "active"),
        resource_updated_at: doc_datetime(doc, "resourceUpdatedAt"),
    }
}

/// Project fields used by the scheduler and by dispatch-time access tracking.
pub fn doc_to_project(doc: &Document) -> ProjectRecord {
    let created_at = doc
        .created_at()
        .map(|raw| Timestamp::parse(raw).map(|at| at.format_tz()).unwrap_or_else(|| raw.to_owned()))
        .unwrap_or_default();
    ProjectRecord {
        id: doc.id().to_owned(),
        sequence: doc.sequence().map(to_text).unwrap_or_default(),
        team_id: doc_str(doc, "teamId"),
        team_internal_id: doc_str(doc, "teamInternalId"),
        created_at,
        region: doc_str(doc, "region"),
        database: doc_str(doc, "database"),
        parent_internal_id: doc_str(doc, "parentInternalId"),
        parent_id: doc_str(doc, "parentId"),
        environment_id: doc_str(doc, "environmentId"),
        read_permissions: doc.roles(PermissionType::Read).unwrap_or_default(),
        accessed_at: doc_str(doc, "accessedAt"),
    }
}

fn doc_str(doc: &Document, key: &str) -> String {
    match doc.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(value) => to_text(value),
    }
}

fn doc_bool(doc: &Document, key: &str) -> bool {
    match doc.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Int(n)) => *n != 0,
        Some(Value::Str(s)) => matches!(s.as_str(), Some("1" | "true" | "TRUE")),
        _ => false,
    }
}

fn doc_datetime(doc: &Document, key: &str) -> String {
    let raw = doc_str(doc, key);
    if raw.is_empty() {
        return raw;
    }
    Timestamp::parse(&raw).map(|at| at.format_tz()).unwrap_or(raw)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use tokio::sync::OnceCell;
    use utopia_cache::Cache;
    use utopia_database::adapter::memory::Memory;
    use utopia_database::adapter::pool::{Pool, Pooled};
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;
    use utopia_database::filter::{Callback, Codec};
    use utopia_database::value::Array;
    use utopia_database::{Adapter, Authorization, Database, Document, Value};
    use utopia_pools::Channel;

    use super::{
        MessageScheduleStore, PlatformMessageStore, ShardPool, configure_database, doc_to_project, resolve_shard_target,
    };
    use crate::source::RESOURCE_TYPE_MESSAGE;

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

        let (pool, ns, is_shared) = resolve_shard_target("", "42", &shared, &mapping).unwrap();
        assert_eq!((pool.as_str(), ns.as_str(), is_shared), ("database_db_main", "_42", false));
    }

    #[test]
    fn extracts_read_permissions_only() {
        let mut doc = Document::empty();
        doc.put("$id", Value::from("p1"));
        doc.put(
            "$permissions",
            utopia_database::value::list([
                Value::from(r#"read("team:t1")"#),
                Value::from(r#"write("team:t1")"#),
                Value::from(r#"read("user:u2")"#),
            ]),
        );
        let project = doc_to_project(&doc);
        assert_eq!(project.read_permissions, vec!["team:t1", "user:u2"]);
    }

    #[tokio::test]
    async fn reads_schedules_projects_and_messages_with_unregistered_filters() {
        let console_adapter = Arc::new(Memory::new());
        let project_adapter = Arc::new(Memory::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
        let noop = |name: &'static str| -> Arc<dyn Codec> { Arc::new(Callback::new(name, Ok, Ok)) };
        let codecs: Vec<Arc<dyn Codec>> = vec![noop("encrypt"), noop("subQueryKeys"), noop("subQueryVariables")];

        let console_seeder = Database::with_filters(console_adapter.clone(), cache.clone(), codecs.clone()).unwrap();
        console_seeder.set_database("appwrite").set_namespace("_console");
        console_seeder.set_authorization(Arc::new(Authorization::new(false)));
        console_seeder.create(None).await.unwrap();
        console_seeder
            .create_collection(
                Collection::create(
                    "schedules",
                    "schedules",
                    vec![
                        Attribute::string("region", 64),
                        Attribute::string("resourceType", 64),
                        Attribute::string("resourceId", 64),
                        Attribute::string("projectId", 64),
                        Attribute::string("schedule", 64),
                        Attribute::boolean("active"),
                        Attribute::datetime("resourceUpdatedAt"),
                        Attribute::string("data", 16384).filters(["json", "encrypt"]),
                    ],
                    Vec::new(),
                    None,
                    false,
                    Array::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        console_seeder
            .create_collection(
                Collection::create(
                    "projects",
                    "projects",
                    vec![
                        Attribute::string("teamId", 64),
                        Attribute::string("teamInternalId", 64),
                        Attribute::string("region", 64),
                        Attribute::string("database", 64),
                        Attribute::string("smtp", 16384).filters(["json", "encrypt"]),
                        Attribute::string("keys", 64).filters(["subQueryKeys"]),
                    ],
                    Vec::new(),
                    None,
                    false,
                    Array::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();

        let mut proj = Document::empty();
        proj.put("$id", Value::from("p1"));
        proj.put("teamId", Value::from("t1"));
        proj.put("region", Value::from("fra"));
        proj.put("database", Value::from("database_db_main"));
        proj.put("smtp", Value::Array([("host".into(), Value::from("mail"))].into_iter().collect()));
        let created_proj = console_seeder.create_document("projects", proj).await.unwrap();
        let proj_seq = created_proj.sequence().map(utopia_database::value::to_text).unwrap();

        let mut sched = Document::empty();
        sched.put("$id", Value::from("s1"));
        sched.put("region", Value::from("fra"));
        sched.put("resourceType", Value::from(RESOURCE_TYPE_MESSAGE));
        sched.put("resourceId", Value::from("msg-1"));
        sched.put("projectId", Value::from("p1"));
        sched.put("schedule", Value::from("2026-12-20T18:00:00.000+00:00"));
        sched.put("active", Value::Bool(true));
        sched.put("resourceUpdatedAt", Value::from("2026-12-20T10:00:00.000+00:00"));
        sched.put("data", Value::Array([("secret".into(), Value::from("x"))].into_iter().collect()));
        console_seeder.create_document("schedules", sched).await.unwrap();

        let project_seeder = Database::with_filters(project_adapter.clone(), cache.clone(), codecs).unwrap();
        project_seeder.set_database("appwrite").set_namespace(&format!("_{proj_seq}"));
        project_seeder.set_authorization(Arc::new(Authorization::new(false)));
        project_seeder.create(None).await.unwrap();
        project_seeder
            .create_collection(
                Collection::create(
                    "messages",
                    "messages",
                    vec![
                        Attribute::string("status", 64),
                        Attribute::string("data", 16384).filters(["json", "encrypt"]),
                    ],
                    Vec::new(),
                    None,
                    false,
                    Array::new(),
                )
                .unwrap(),
            )
            .await
            .unwrap();

        let mut message = Document::empty();
        message.put("$id", Value::from("msg-1"));
        message.put("status", Value::from("scheduled"));
        message.put("data", Value::Array([("content".into(), Value::from("hi"))].into_iter().collect()));
        project_seeder.create_document("messages", message).await.unwrap();

        let platform = Database::new(console_adapter, cache.clone());
        configure_database(&platform, "_console", "console DB").unwrap();
        let shard_pool_inner = utopia_pools::Pool::new(
            Channel::new(),
            "database_db_main",
            2,
            move || {
                let adapter = project_adapter.clone();
                async move { Ok::<_, utopia_database::Error>(Pooled(adapter)) }
            },
            5.0,
        )
        .unwrap();
        let shard_pool = Pool::new(shard_pool_inner);
        shard_pool.set_database("appwrite");
        let shards = HashMap::from([(
            "database_db_main".to_owned(),
            Arc::new(ShardPool { pool: shard_pool, warmed: OnceCell::new() }),
        )]);

        let store = PlatformMessageStore {
            platform,
            cache,
            shards,
            shared_tables: Vec::new(),
            migration_mapping: HashMap::new(),
        };

        let rows = store.list_active("fra").await.unwrap();
        assert_eq!(rows.len(), 1);
        let project = store.get_project("p1").await.unwrap().expect("project found");
        let message = store.get_message(&project, "msg-1").await.unwrap().expect("message found");
        assert_eq!(message.id, "msg-1");
        assert!(store.get_message(&project, "missing").await.unwrap().is_none());

        let batch = store.get_messages(&project, &["msg-1".into(), "missing".into()]).await.unwrap();
        assert_eq!(batch.keys().collect::<Vec<_>>(), ["msg-1"]);

        store.delete_schedule("s1").await.unwrap();
        assert!(store.list_active("fra").await.unwrap().is_empty());
    }
}
