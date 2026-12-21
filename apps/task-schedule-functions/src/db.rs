//! Platform and project database storage for `task-schedule-functions`, matching
//! `Appwrite\Schedule\Source\Database` and `Appwrite\Schedule\Source\Functions`.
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
use utopia_database::hook::{Permissions, Tenancy};
use utopia_database::value::{to_long, to_text};
use utopia_database::{Authorization, Database, Document, Kind, PermissionType, Query, Value};
use utopia_dsn::Dsn;
use utopia_pools::Channel;

use crate::config::NamedDsn;
use crate::datetime::{format_tz, parse_datetime};
use crate::source::RESOURCE_TYPE_FUNCTION;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Database::rows()`.
const PAGE_SIZE: i64 = 10_000;
/// Maximum IDs per batched `Query::equal("$id", ...)` query during snapshot prewarming.
const BATCH_SIZE: usize = 500;

/// One row read from `<platform_namespace>_schedules` (`resourceType = 'function'`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleRow {
    /// Internal auto-increment sequence (`_id` / `$sequence`), used as `utopia_schedule::Row::id`.
    pub sequence: String,
    /// Document ID (`_uid` / `$id`).
    pub id: String,
    /// Owning project ID (`projectId`).
    pub project_id: String,
    /// Target function ID (`resourceId`).
    pub resource_id: String,
    /// Resource type (`function`).
    pub resource_type: String,
    /// Cron expression (`schedule`).
    pub schedule: String,
    /// Interval in minutes (`interval`; `Some(0)` when NULL/default, `None` if non-integer).
    pub interval: Option<i64>,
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

/// Project function document without variables (`APP_FUNCTIONS_SUBQUERIES` skipped).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FunctionRecord {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub deployment_id: String,
    pub runtime: String,
    pub version: String,
    pub timeout: u64,
    pub logging: bool,
    pub runtime_specification: String,
    pub scopes: Vec<String>,
}

impl FunctionRecord {
    /// Serializes to the JSON document shape consumed by `worker-functions`.
    pub fn to_json(&self) -> JsonValue {
        let mut map = Map::new();
        map.insert("$id".into(), JsonValue::String(self.id.clone()));
        map.insert("$sequence".into(), JsonValue::String(self.sequence.clone()));
        map.insert("name".into(), JsonValue::String(self.name.clone()));
        map.insert("deploymentId".into(), JsonValue::String(self.deployment_id.clone()));
        map.insert("runtime".into(), JsonValue::String(self.runtime.clone()));
        map.insert(
            "version".into(),
            JsonValue::String(if self.version.is_empty() { "v2".into() } else { self.version.clone() }),
        );
        map.insert("timeout".into(), JsonValue::from(self.timeout));
        map.insert("logging".into(), JsonValue::Bool(self.logging));
        map.insert("runtimeSpecification".into(), JsonValue::String(self.runtime_specification.clone()));
        map.insert("scopes".into(), JsonValue::Array(self.scopes.iter().cloned().map(JsonValue::String).collect()));
        JsonValue::Object(map)
    }
}

/// Abstract storage trait so source and dispatch logic are unit-testable without a live database.
pub trait FunctionScheduleStore: Send + Sync {
    /// Lists every active function schedule in `region`, ordered by `_id ASC`.
    fn list_active(&self, region: &str) -> impl Future<Output = Result<Vec<ScheduleRow>, String>> + Send;

    /// Lists every function schedule in `region` with `resourceUpdatedAt >= since`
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

    /// Loads a function (without variable subqueries) from the project's database shard.
    fn get_function(
        &self,
        project: &ProjectRecord,
        function_id: &str,
    ) -> impl Future<Output = Result<Option<FunctionRecord>, String>> + Send;

    /// Batch-loads functions for one project from its database shard.
    ///
    /// Defaults to sequential [`Self::get_function`] calls for test doubles or simple stores.
    fn get_functions(
        &self,
        project: &ProjectRecord,
        function_ids: &[String],
    ) -> impl Future<Output = Result<HashMap<String, FunctionRecord>, String>> + Send {
        async move {
            let mut out = HashMap::new();
            for id in function_ids {
                if !id.is_empty()
                    && !out.contains_key(id)
                    && let Some(func) = self.get_function(project, id).await?
                {
                    out.insert(func.id.clone(), func);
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

/// Platform + project shard [`FunctionScheduleStore`] backed by [`utopia_database::Database`].
pub struct PlatformFunctionStore {
    platform: Database,
    cache: Arc<Cache>,
    shards: HashMap<String, Arc<ShardPool>>,
    shared_tables: Vec<String>,
    migration_mapping: HashMap<String, String>,
}

impl PlatformFunctionStore {
    /// Connects to the platform database and prepares lazy pools for all configured project shards.
    pub async fn connect(
        console_dsn: &str,
        platform_namespace: &str,
        project_dsns: &[NamedDsn],
        shared_tables: Vec<String>,
        migration_mapping: HashMap<String, String>,
    ) -> Result<Self, String> {
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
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

impl FunctionScheduleStore for PlatformFunctionStore {
    async fn list_active(&self, region: &str) -> Result<Vec<ScheduleRow>, String> {
        self.paginate_schedules(vec![
            Query::equal("region", [region]),
            Query::equal("resourceType", [RESOURCE_TYPE_FUNCTION]),
            Query::equal("active", [true]),
        ])
        .await
    }

    async fn list_since(&self, region: &str, since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
        self.paginate_schedules(vec![
            Query::equal("region", [region]),
            Query::equal("resourceType", [RESOURCE_TYPE_FUNCTION]),
            Query::greater_than_equal("resourceUpdatedAt", format_tz(since)),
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

    async fn get_function(&self, project: &ProjectRecord, function_id: &str) -> Result<Option<FunctionRecord>, String> {
        if function_id.is_empty() {
            return Ok(None);
        }
        let db = self.project_database(project).await?;
        let doc = db
            .get_document("functions", function_id, Vec::new(), false)
            .await
            .map_err(|error| format!("function lookup failed: {error}"))?;
        Ok((!doc.is_empty()).then(|| doc_to_function(&doc)))
    }

    async fn get_functions(
        &self,
        project: &ProjectRecord,
        function_ids: &[String],
    ) -> Result<HashMap<String, FunctionRecord>, String> {
        let mut seen = HashSet::with_capacity(function_ids.len());
        let unique: Vec<&str> =
            function_ids.iter().map(String::as_str).filter(|id| !id.is_empty() && seen.insert(*id)).collect();
        if unique.is_empty() {
            return Ok(HashMap::new());
        }
        if unique.len() == 1 {
            let mut out = HashMap::new();
            if let Some(func) = self.get_function(project, unique[0]).await? {
                out.insert(func.id.clone(), func);
            }
            return Ok(out);
        }

        let db = self.project_database(project).await?;
        let mut out = HashMap::with_capacity(unique.len());
        for chunk in unique.chunks(BATCH_SIZE) {
            let docs = db
                .find(
                    "functions",
                    vec![Query::equal("$id", chunk.to_vec()), Query::limit(chunk.len() as i64)],
                    PermissionType::Read,
                )
                .await
                .map_err(|error| format!("functions batch lookup failed: {error}"))?;
            for doc in &docs {
                let record = doc_to_function(doc);
                out.insert(record.id.clone(), record);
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

fn configure_database(db: &Database, namespace: &str, label: &str) -> Result<(), String> {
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
    let interval = match doc.get("interval") {
        None | Some(Value::Null) => Some(0),
        Some(Value::Int(n)) => Some(*n),
        Some(Value::Str(s)) => s.as_str().and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() { Some(0) } else { trimmed.parse::<i64>().ok() }
        }),
        _ => None,
    };
    ScheduleRow {
        sequence: doc.sequence().map(to_text).unwrap_or_default(),
        id: doc.id().to_owned(),
        project_id: doc_str(doc, "projectId"),
        resource_id: doc_str(doc, "resourceId"),
        resource_type: RESOURCE_TYPE_FUNCTION.to_owned(),
        schedule: doc_str(doc, "schedule"),
        interval,
        active: doc_bool(doc, "active"),
        resource_updated_at: doc_datetime(doc, "resourceUpdatedAt"),
    }
}

fn doc_to_project(doc: &Document) -> ProjectRecord {
    let created_at = doc
        .created_at()
        .map(|raw| parse_datetime(raw).map(format_tz).unwrap_or_else(|| raw.to_owned()))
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
    }
}

fn doc_to_function(doc: &Document) -> FunctionRecord {
    let version = doc_str(doc, "version");
    let timeout = match doc.get("timeout") {
        None | Some(Value::Null) => 900,
        Some(value) => {
            let n = to_long(value);
            if n <= 0 { 900 } else { n as u64 }
        }
    };
    let logging = match doc.get("logging") {
        None | Some(Value::Null) => true,
        _ => doc_bool(doc, "logging"),
    };
    let scopes = doc.array("scopes").iter().map(|(_, value)| to_text(value)).filter(|s| !s.is_empty()).collect();
    FunctionRecord {
        id: doc.id().to_owned(),
        sequence: doc.sequence().map(to_text).unwrap_or_default(),
        name: doc_str(doc, "name"),
        deployment_id: doc_str(doc, "deploymentId"),
        runtime: doc_str(doc, "runtime"),
        version: if version.is_empty() { "v2".to_owned() } else { version },
        timeout,
        logging,
        runtime_specification: doc_str(doc, "runtimeSpecification"),
        scopes,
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
    parse_datetime(&raw).map(format_tz).unwrap_or(raw)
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
        FunctionScheduleStore, PlatformFunctionStore, ShardPool, configure_database, doc_to_project,
        resolve_shard_target,
    };
    use crate::source::RESOURCE_TYPE_FUNCTION;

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
    async fn reads_schedules_projects_and_functions_with_unregistered_filters() {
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
                        Attribute::integer("interval"),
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
        sched.put("resourceType", Value::from(RESOURCE_TYPE_FUNCTION));
        sched.put("resourceId", Value::from("fn-1"));
        sched.put("projectId", Value::from("p1"));
        sched.put("schedule", Value::from("*/5 * * * *"));
        sched.put("interval", Value::Int(0));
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
                    "functions",
                    "functions",
                    vec![
                        Attribute::string("name", 64),
                        Attribute::string("deploymentId", 64),
                        Attribute::string("runtime", 64),
                        Attribute::string("version", 16),
                        Attribute::integer("timeout"),
                        Attribute::boolean("logging"),
                        Attribute::string("runtimeSpecification", 64),
                        Attribute::string("scopes", 64).array(true),
                        Attribute::string("vars", 64).filters(["subQueryVariables"]),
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

        let mut func = Document::empty();
        func.put("$id", Value::from("fn-1"));
        func.put("name", Value::from("cron-fn"));
        func.put("deploymentId", Value::from("dep-1"));
        func.put("runtime", Value::from("node-22"));
        func.put("version", Value::from("v5"));
        func.put("timeout", Value::Int(30));
        func.put("logging", Value::Bool(true));
        func.put("runtimeSpecification", Value::from("s-1vcpu-512mb"));
        func.put("scopes", utopia_database::value::list([Value::from("users.read")]));
        project_seeder.create_document("functions", func).await.unwrap();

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

        let store = PlatformFunctionStore {
            platform,
            cache,
            shards,
            shared_tables: Vec::new(),
            migration_mapping: HashMap::new(),
        };

        let rows = store.list_active("fra").await.unwrap();
        assert_eq!(rows.len(), 1);
        let project = store.get_project("p1").await.unwrap().expect("project found");
        let function = store.get_function(&project, "fn-1").await.unwrap().expect("function found");
        assert_eq!(function.name, "cron-fn");
        assert_eq!(function.scopes, vec!["users.read"]);

        let funcs = store.get_functions(&project, &["fn-1".into(), "missing".into()]).await.unwrap();
        assert_eq!(funcs.len(), 1);

        store.delete_schedule("s1").await.unwrap();
        assert!(store.list_active("fra").await.unwrap().is_empty());
    }
}
