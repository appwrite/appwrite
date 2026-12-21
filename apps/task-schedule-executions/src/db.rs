//! Platform database storage for `task-schedule-executions`, matching
//! `Appwrite\Schedule\Source\Database` and `Appwrite\Schedule\Source\Executions`.
//!
//! `Source\Executions` never queries project database shards (executions live outside project
//! shards and `Executions::resource()` builds an in-memory stub document from `resourceId`), so
//! this store connects only to the platform console database via `utopia-database`. Supports
//! MySQL/MariaDB, PostgreSQL, and MongoDB (gated by Cargo features, all enabled by default).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;

use serde_json::{Map, Value as JsonValue};
use time::OffsetDateTime;
use utopia_cache::Cache;
use utopia_database::adapter::pool::{Pool, PoolOptions};
use utopia_database::database::Hook;
use utopia_database::hook::Permissions;
use utopia_database::value::to_text;
use utopia_database::{Authorization, Database, Document, Kind, PermissionType, Query, Value};

use crate::datetime::{format_tz, parse_datetime};
use crate::source::RESOURCE_TYPE_EXECUTION;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Database::rows()`.
const PAGE_SIZE: i64 = 10_000;
/// Maximum IDs per batched `Query::equal("$id", ...)` query during snapshot prewarming.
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

/// Platform database [`ExecutionScheduleStore`] backed by [`utopia_database::Database`].
pub struct PlatformExecutionStore {
    db: Database,
}

impl PlatformExecutionStore {
    /// Connects to the platform console database.
    pub async fn connect(console_dsn: &str, platform_namespace: &str) -> Result<Self, String> {
        let pool = Pool::connect(console_dsn, PoolOptions::new("console").size(4))
            .await
            .map_err(|error| format!("console DB connect failed: {error}"))?;
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
        let db = Database::new(Arc::new(pool), cache);
        configure_database(&db, platform_namespace)?;
        Ok(Self { db })
    }

    /// Returns the shared platform [`Database`] handle.
    pub fn database(&self) -> &Database {
        &self.db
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
                .db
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

impl ExecutionScheduleStore for PlatformExecutionStore {
    async fn list_active(&self, region: &str) -> Result<Vec<ScheduleRow>, String> {
        self.paginate_schedules(vec![
            Query::equal("region", [region]),
            Query::equal("resourceType", [RESOURCE_TYPE_EXECUTION]),
            Query::equal("active", [true]),
        ])
        .await
    }

    async fn list_since(&self, region: &str, since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
        self.paginate_schedules(vec![
            Query::equal("region", [region]),
            Query::equal("resourceType", [RESOURCE_TYPE_EXECUTION]),
            Query::greater_than_equal("resourceUpdatedAt", format_tz(since)),
        ])
        .await
    }

    async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
        if project_id.is_empty() {
            return Ok(None);
        }
        let doc = self
            .db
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
                .db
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

    async fn delete_schedule(&self, schedule_id: &str) -> Result<(), String> {
        if schedule_id.is_empty() {
            return Ok(());
        }
        match self.db.delete_document("schedules", schedule_id).await {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == Kind::NotFound => Ok(()),
            Err(error) => Err(format!("schedule delete failed: {error}")),
        }
    }
}

fn configure_database(db: &Database, platform_namespace: &str) -> Result<(), String> {
    if db.database().is_empty() {
        db.set_database(DEFAULT_DATABASE);
    }
    db.set_namespace(platform_namespace);
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_drop_unknown_attributes(true);
    db.set_filtering(false);
    db.add_hook(Hook::write(Arc::new(Permissions::new())))
        .map_err(|error| format!("console DB permissions hook failed: {error}"))?;
    Ok(())
}

fn doc_to_schedule(doc: &Document) -> ScheduleRow {
    ScheduleRow {
        sequence: doc.sequence().map(to_text).unwrap_or_default(),
        id: doc.id().to_owned(),
        project_id: doc_str(doc, "projectId"),
        resource_id: doc_str(doc, "resourceId"),
        resource_type: RESOURCE_TYPE_EXECUTION.to_owned(),
        schedule: doc_str(doc, "schedule"),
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
    use std::sync::Arc;

    use utopia_cache::Cache;
    use utopia_database::adapter::memory::Memory;
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;
    use utopia_database::filter::Callback;
    use utopia_database::value::Array;
    use utopia_database::{Authorization, Database, Document, Value};

    use super::{ExecutionScheduleStore, PlatformExecutionStore, configure_database, doc_to_project};
    use crate::source::RESOURCE_TYPE_EXECUTION;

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
    async fn reads_and_deletes_schedules_and_projects_with_unregistered_filters() {
        let adapter = Arc::new(Memory::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
        let noop = |name: &'static str| Arc::new(Callback::new(name, Ok, Ok));
        let seeder =
            Database::with_filters(adapter.clone(), cache.clone(), vec![noop("encrypt"), noop("subQueryKeys")])
                .unwrap();
        seeder.set_database("appwrite").set_namespace("_console");
        seeder.set_authorization(Arc::new(Authorization::new(false)));
        seeder.create(None).await.unwrap();
        seeder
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
        seeder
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

        let mut sched = Document::empty();
        sched.put("$id", Value::from("s1"));
        sched.put("region", Value::from("fra"));
        sched.put("resourceType", Value::from(RESOURCE_TYPE_EXECUTION));
        sched.put("resourceId", Value::from("exec-1"));
        sched.put("projectId", Value::from("p1"));
        sched.put("schedule", Value::from("2026-12-20T12:00:00.000+00:00"));
        sched.put("active", Value::Bool(true));
        sched.put("resourceUpdatedAt", Value::from("2026-12-20T10:00:00.000+00:00"));
        sched.put("data", Value::Array([("secret".into(), Value::from("x"))].into_iter().collect()));
        seeder.create_document("schedules", sched).await.unwrap();

        let mut proj = Document::empty();
        proj.put("$id", Value::from("p1"));
        proj.put("teamId", Value::from("t1"));
        proj.put("teamInternalId", Value::from("1"));
        proj.put("region", Value::from("fra"));
        proj.put("database", Value::from("database_db_main"));
        proj.put("smtp", Value::Array([("host".into(), Value::from("mail"))].into_iter().collect()));
        proj.put(
            "$permissions",
            utopia_database::value::list([Value::from(r#"read("team:t1")"#), Value::from(r#"write("team:t1")"#)]),
        );
        seeder.create_document("projects", proj).await.unwrap();

        let db = Database::new(adapter, cache);
        configure_database(&db, "_console").unwrap();
        let store = PlatformExecutionStore { db };

        let rows = store.list_active("fra").await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].resource_id, "exec-1");

        let project = store.get_project("p1").await.unwrap().expect("project found");
        assert_eq!(project.team_id, "t1");
        assert_eq!(project.read_permissions, vec!["team:t1"]);

        let batch = store.get_projects(&["p1".into(), "missing".into()]).await.unwrap();
        assert_eq!(batch.len(), 1);

        store.delete_schedule("s1").await.unwrap();
        assert!(store.list_active("fra").await.unwrap().is_empty());
    }
}
