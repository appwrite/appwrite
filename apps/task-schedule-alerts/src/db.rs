//! Platform schedule storage (`<namespace>_schedules`) matching `Appwrite\Schedule\Source\Database`
//! and `Appwrite\Alert\Escalations::retry()`.
//!
//! Powered by `utopia-database` (MySQL/MariaDB, PostgreSQL, and MongoDB gated by Cargo features,
//! all enabled by default).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use utopia_cache::Cache;
use utopia_database::adapter::pool::{Pool, PoolOptions};
use utopia_database::database::Hook;
use utopia_database::hook::Permissions;
use utopia_database::value::to_text;
use utopia_database::{Authorization, Database, Document, PermissionType, Query, Value};

use crate::datetime::{format_db, format_tz, parse_datetime};
use crate::source::RESOURCE_TYPE_ESCALATION;

/// Matches `APP_DATABASE` in `app/init/constants.php`.
const DEFAULT_DATABASE: &str = "appwrite";
/// Page size matching `Appwrite\Schedule\Source\Database::rows()`.
const PAGE_SIZE: i64 = 10_000;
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

/// Platform database [`ScheduleStore`] backed by [`utopia_database::Database`].
pub struct PlatformScheduleStore {
    db: Database,
}

impl PlatformScheduleStore {
    /// Connects to `dsn` and prepares a schedule store for `<platform_namespace>_schedules`.
    pub async fn connect(dsn: &str, platform_namespace: &str) -> Result<Self, String> {
        let pool = Pool::connect(dsn, PoolOptions::new("console").size(4))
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

    async fn paginate(&self, base: Vec<Query>, resource_type: &str) -> Result<Vec<ScheduleRow>, String> {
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
            out.extend(page.iter().map(|doc| doc_to_row(doc, resource_type)));
            if done {
                break;
            }
        }

        Ok(out)
    }
}

impl ScheduleStore for PlatformScheduleStore {
    async fn list_active(&self, region: &str, resource_type: &str) -> Result<Vec<ScheduleRow>, String> {
        self.paginate(
            vec![
                Query::equal("region", [region]),
                Query::equal("resourceType", [resource_type]),
                Query::equal("active", [true]),
            ],
            resource_type,
        )
        .await
    }

    async fn list_since(
        &self,
        region: &str,
        resource_type: &str,
        since: OffsetDateTime,
    ) -> Result<Vec<ScheduleRow>, String> {
        self.paginate(
            vec![
                Query::equal("region", [region]),
                Query::equal("resourceType", [resource_type]),
                Query::greater_than_equal("resourceUpdatedAt", format_tz(since)),
            ],
            resource_type,
        )
        .await
    }

    async fn retry_escalation(&self, region: &str, alert_id: &str, now: OffsetDateTime) -> Result<(), String> {
        let doc = self
            .db
            .find_one(
                "schedules",
                vec![
                    Query::equal("region", [region]),
                    Query::equal("resourceType", [RESOURCE_TYPE_ESCALATION]),
                    Query::equal("resourceId", [alert_id]),
                ],
            )
            .await
            .map_err(|error| format!("escalation retry lookup failed: {error}"))?;

        if doc.is_empty() || !doc_bool(&doc, "active") {
            return Ok(());
        }

        let id = doc.id().to_owned();
        let mut updates = Document::empty();
        updates.put("schedule", Value::from(format_db(now + ESCALATION_RETRY_DELAY).as_str()));
        updates.put("resourceUpdatedAt", Value::from(format_tz(now).as_str()));
        self.db
            .update_document("schedules", &id, updates)
            .await
            .map_err(|error| format!("escalation retry update failed: {error}"))?;
        Ok(())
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

fn doc_to_row(doc: &Document, fallback_resource_type: &str) -> ScheduleRow {
    let resource_type = doc_str(doc, "resourceType");
    ScheduleRow {
        sequence: doc.sequence().map(to_text).unwrap_or_default(),
        id: doc.id().to_owned(),
        resource_type: if resource_type.is_empty() { fallback_resource_type.to_owned() } else { resource_type },
        resource_id: doc_str(doc, "resourceId"),
        resource_internal_id: doc_str(doc, "resourceInternalId"),
        project_id: doc_str(doc, "projectId"),
        project_internal_id: doc_str(doc, "projectInternalId"),
        schedule: doc_str(doc, "schedule"),
        active: doc_bool(doc, "active"),
        resource_updated_at: doc_datetime(doc, "resourceUpdatedAt"),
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

    use time::macros::datetime;
    use utopia_cache::Cache;
    use utopia_database::adapter::memory::Memory;
    use utopia_database::attribute::Attribute;
    use utopia_database::collection::Collection;
    use utopia_database::filter::Callback;
    use utopia_database::value::Array;
    use utopia_database::{Authorization, Database, Document, Value};

    use super::{PlatformScheduleStore, ScheduleStore, configure_database};
    use crate::source::RESOURCE_TYPE_ESCALATION;

    #[tokio::test]
    async fn lists_and_retries_schedules_without_encrypt_filter_preserving_data() {
        let adapter = Arc::new(Memory::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None)));
        let encrypt = Arc::new(Callback::new(
            "encrypt",
            |v: Value| Ok(Value::from(format!("cipher:{}", utopia_database::value::to_text(&v)).as_str())),
            |v: Value| {
                let text = utopia_database::value::to_text(&v);
                Ok(Value::from(text.strip_prefix("cipher:").unwrap_or(&text)))
            },
        ));
        let seeder = Database::with_filters(adapter.clone(), cache.clone(), vec![encrypt]).unwrap();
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
                        Attribute::string("resourceInternalId", 64),
                        Attribute::string("projectId", 64),
                        Attribute::string("projectInternalId", 64),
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

        let mut row = Document::empty();
        row.put("$id", Value::from("esc-1"));
        row.put("region", Value::from("fra"));
        row.put("resourceType", Value::from(RESOURCE_TYPE_ESCALATION));
        row.put("resourceId", Value::from("alert-1"));
        row.put("resourceInternalId", Value::from("9"));
        row.put("projectId", Value::from("proj-1"));
        row.put("projectInternalId", Value::from("10"));
        row.put("schedule", Value::from("2026-12-20 10:00:00.000"));
        row.put("active", Value::Bool(true));
        row.put("resourceUpdatedAt", Value::from("2026-12-20T09:00:00.000+00:00"));
        row.put("data", Value::Array([("step".into(), Value::Int(1))].into_iter().collect()));
        seeder.create_document("schedules", row).await.unwrap();

        let raw_before = seeder
            .skip_filters::<_, &str>(None, seeder.get_document("schedules", "esc-1", Vec::new(), false))
            .await
            .unwrap()
            .raw("data")
            .cloned()
            .unwrap();

        let db = Database::new(adapter, cache);
        configure_database(&db, "_console").unwrap();
        let store = PlatformScheduleStore { db };

        let active = store.list_active("fra", RESOURCE_TYPE_ESCALATION).await.unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "esc-1");

        let now = datetime!(2026-12-20 12:00:00 UTC);
        store.retry_escalation("fra", "alert-1", now).await.unwrap();

        let since = store.list_since("fra", RESOURCE_TYPE_ESCALATION, now).await.unwrap();
        assert_eq!(since.len(), 1);
        assert_eq!(since[0].schedule, "2026-12-20 12:00:10.000");
        assert_eq!(since[0].resource_updated_at, "2026-12-20T12:00:00.000+00:00");

        let raw_after = seeder
            .skip_filters::<_, &str>(None, seeder.get_document("schedules", "esc-1", Vec::new(), false))
            .await
            .unwrap()
            .raw("data")
            .cloned()
            .unwrap();
        assert_eq!(raw_after, raw_before);
    }
}
