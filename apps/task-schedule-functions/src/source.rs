//! Schedule source matching `Appwrite\Schedule\Source\Database` + `Appwrite\Schedule\Source\Functions`.
//!
//! Reads function schedules (`resourceType = 'function'`) from `<platform_namespace>_schedules`,
//! hydrates the owning project (with per-source cache and database-move retry) and function
//! (without variable subqueries), deletes orphaned schedules for vanished projects/functions,
//! and constructs shifted `Cron` or `Interval` triggers phased deterministically by CRC-32.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use time::OffsetDateTime;
use utopia_schedule::{BoxError, Cron, Entry, Interval, Row, Shifted, Source};
use utopia_span::Failure;

use crate::datetime::parse_datetime;
use crate::db::{FunctionRecord, FunctionScheduleStore, ProjectRecord, ScheduleRow};

/// Matches `SCHEDULE_RESOURCE_TYPE_FUNCTION` in `app/init/constants.php`.
pub const RESOURCE_TYPE_FUNCTION: &str = "function";
/// Matches `RESOURCE_TYPE_FUNCTIONS` in `app/init/constants.php`.
pub const COLLECTION_FUNCTIONS: &str = "functions";

/// Extension point for edition-specific function scheduling and dispatch policies.
///
/// Mirrors PHP's `getIsResourceBlocked`, `ScheduleFunctions::spreadWindow()`,
/// `ScheduleFunctions::shouldEnqueue()`, and downstream `FunctionPublisher::enqueue()` gates.
pub trait FunctionPolicy: Send + Sync {
    /// Whether `resource_id` of `resource_type` (`"functions"`) is blocked for `project`.
    fn is_resource_blocked(
        &self,
        project: &ProjectRecord,
        resource_type: &str,
        resource_id: &str,
    ) -> impl Future<Output = Result<bool, String>> + Send;

    /// Cron spread window in seconds (`<= 1` means no spread). Only called when `interval == 0`.
    fn spread_window(&self, schedule: &ScheduledFunction) -> impl Future<Output = Result<u64, String>> + Send;

    /// Whether a due occurrence should be enqueued.
    ///
    /// Returning `Ok(false)` skips dispatch with `occurrence.skipped = true`.
    /// Returning `Err` records the error on the enqueue span and proceeds to enqueue anyway
    /// (matching `ScheduleFunctions::dispatch()`).
    fn should_enqueue(&self, schedule: &ScheduledFunction) -> impl Future<Output = Result<bool, String>> + Send;

    /// Optional pre-publish gate (e.g. billing limits, hourly caps, live resource blocks).
    ///
    /// Returning `Ok(Some(reason))` skips publishing with `execution.skipped = reason`.
    /// Returning `Ok(None)` allows publishing. Returning `Err` aborts publishing with an error span.
    fn before_publish(
        &self,
        schedule: &ScheduledFunction,
    ) -> impl Future<Output = Result<Option<String>, String>> + Send;
}

/// Standard Appwrite policy: no blocks, uniform `_APP_FUNCTIONS_SCHEDULE_SPREAD`, always enqueues.
#[derive(Debug, Clone, Copy)]
pub struct DefaultFunctionPolicy {
    spread_seconds: u64,
}

impl DefaultFunctionPolicy {
    /// Creates a policy with a uniform cron spread window in seconds.
    pub fn new(spread_seconds: u64) -> Self {
        Self { spread_seconds }
    }
}

impl FunctionPolicy for DefaultFunctionPolicy {
    async fn is_resource_blocked(
        &self,
        _project: &ProjectRecord,
        _resource_type: &str,
        _resource_id: &str,
    ) -> Result<bool, String> {
        Ok(false)
    }

    async fn spread_window(&self, _schedule: &ScheduledFunction) -> Result<u64, String> {
        Ok(self.spread_seconds)
    }

    async fn should_enqueue(&self, _schedule: &ScheduledFunction) -> Result<bool, String> {
        Ok(true)
    }

    async fn before_publish(&self, _schedule: &ScheduledFunction) -> Result<Option<String>, String> {
        Ok(None)
    }
}

/// Occurrence payload handed to dispatch for a scheduled function execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledFunction {
    /// Schedule internal sequence (`_id` / `$sequence`).
    pub schedule_sequence: String,
    /// Schedule document ID (`_uid` / `$id`).
    pub schedule_id: String,
    /// Owning project ID (`projectId`).
    pub project_id: String,
    /// Function ID (`resourceId`).
    pub resource_id: String,
    /// Resource type (`function`).
    pub resource_type: String,
    /// Cron expression (`schedule`).
    pub schedule: String,
    /// Interval in minutes (`0` for cron schedules).
    pub interval: i64,
    /// Hydrated owning project.
    pub project: ProjectRecord,
    /// Hydrated target function (without variable subqueries).
    pub function: FunctionRecord,
}

/// Schedule source for recurring function executions.
pub struct FunctionsSource<S, P> {
    store: Arc<S>,
    policy: Arc<P>,
    region: String,
    projects: Mutex<HashMap<String, ProjectRecord>>,
    worker_config: appwrite_worker::Config,
    queue_name: String,
}

impl<S, P> FunctionsSource<S, P> {
    /// Creates a new function schedule source for `region`.
    pub fn new(
        store: Arc<S>,
        policy: Arc<P>,
        region: impl Into<String>,
        worker_config: appwrite_worker::Config,
        queue_name: impl Into<String>,
    ) -> Self {
        Self {
            store,
            policy,
            region: region.into(),
            projects: Mutex::new(HashMap::new()),
            worker_config,
            queue_name: queue_name.into(),
        }
    }

    fn to_rows(raw: Vec<ScheduleRow>) -> Vec<Row<ScheduleRow>> {
        raw.into_iter()
            .map(|schedule| {
                let runnable = schedule.interval.is_some_and(|i| i >= 0);
                let active = schedule.active && runnable;
                let active_from = parse_datetime(&schedule.resource_updated_at);
                Row {
                    id: schedule.sequence.clone(),
                    version: schedule.resource_updated_at.clone(),
                    data: schedule,
                    active,
                    active_from,
                }
            })
            .collect()
    }
}

impl<S, P> FunctionsSource<S, P>
where
    S: FunctionScheduleStore + 'static,
    P: FunctionPolicy,
{
    async fn load_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
        if let Some(cached) = self.projects.lock().unwrap().get(project_id).cloned() {
            return Ok(Some(cached));
        }
        let project = self.store.get_project(project_id).await?;
        // A missing project may become visible before the next reconciliation: never cache misses.
        if let Some(ref found) = project {
            self.projects.lock().unwrap().insert(project_id.to_owned(), found.clone());
        }
        Ok(project)
    }

    async fn lookup_function(
        &self,
        project: Option<&ProjectRecord>,
        resource_id: &str,
    ) -> Result<Option<FunctionRecord>, String> {
        let Some(project) = project else {
            return Ok(None);
        };
        if self.policy.is_resource_blocked(project, COLLECTION_FUNCTIONS, resource_id).await? {
            return Err(format!("Resource blocked: {resource_id}"));
        }
        self.store.get_function(project, resource_id).await
    }

    fn spawn_orphan_delete(&self, schedule_id: String) {
        let store = Arc::clone(&self.store);
        let worker_config = self.worker_config.clone();
        let queue_name = self.queue_name.clone();
        tokio::spawn(async move {
            let span = appwrite_worker::span(&worker_config, &queue_name, "schedule.orphan.delete");
            span.set("schedule.id", schedule_id.as_str());
            let failure = store.delete_schedule(&schedule_id).await.err().map(|e| Failure::new("Database", e));
            span.finish_with(None, failure);
        });
    }
}

impl<S, P> Source for FunctionsSource<S, P>
where
    S: FunctionScheduleStore + 'static,
    P: FunctionPolicy,
{
    type Data = ScheduleRow;
    type Payload = ScheduledFunction;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        let raw = self.store.list_active(&self.region).await.map_err(BoxError::from)?;
        // Drop cached projects no longer referenced by any active schedule so cache size stays bounded.
        let active_projects: HashSet<&str> = raw.iter().map(|r| r.project_id.as_str()).collect();
        self.projects.lock().unwrap().retain(|id, _| active_projects.contains(id.as_str()));
        Ok(Self::to_rows(raw))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        let raw = self.store.list_since(&self.region, moment).await.map_err(BoxError::from)?;
        Ok(Some(Self::to_rows(raw)))
    }

    async fn make(&self, row: &Row<Self::Data>) -> Result<Entry<Self::Payload>, BoxError> {
        let schedule = &row.data;
        let project_id = schedule.project_id.as_str();
        let cached = self.projects.lock().unwrap().contains_key(project_id);

        let mut project = self.load_project(project_id).await.map_err(BoxError::from)?;
        let mut function =
            self.lookup_function(project.as_ref(), &schedule.resource_id).await.map_err(BoxError::from)?;

        // The cached project may route to a database it has since moved away from.
        if function.is_none() && cached {
            self.projects.lock().unwrap().remove(project_id);
            project = self.load_project(project_id).await.map_err(BoxError::from)?;
            function = self.lookup_function(project.as_ref(), &schedule.resource_id).await.map_err(BoxError::from)?;
        }

        let Some(project) = project else {
            // Finish cleanup before reporting; a failed delete remains available for retry.
            self.store.delete_schedule(&schedule.id).await.map_err(BoxError::from)?;
            return Err(BoxError::from(format!("Project not found: {project_id}")));
        };

        let Some(function) = function else {
            self.spawn_orphan_delete(schedule.id.clone());
            return Err(BoxError::from(format!("Resource not found: {}", schedule.resource_id)));
        };

        let interval = schedule.interval.unwrap_or(0);
        let payload = ScheduledFunction {
            schedule_sequence: schedule.sequence.clone(),
            schedule_id: schedule.id.clone(),
            project_id: schedule.project_id.clone(),
            resource_id: schedule.resource_id.clone(),
            resource_type: schedule.resource_type.clone(),
            schedule: schedule.schedule.clone(),
            interval,
            project,
            function,
        };

        let seconds = u64::try_from(interval).unwrap_or(0).saturating_mul(60);
        if seconds > 0 {
            // Phase each function inside its interval so equal intervals do not fire together.
            let phase = u64::from(crc32_ieee(schedule.resource_id.as_bytes())) % seconds;
            let trigger = Shifted::later(Interval::new(Duration::from_secs(seconds))?, Duration::from_secs(phase));
            return Ok(Entry::new(trigger, payload));
        }

        let window = self.policy.spread_window(&payload).await.map_err(BoxError::from)?;
        let shift = if window <= 1 { 0 } else { u64::from(crc32_ieee(schedule.resource_id.as_bytes())) % window };
        let trigger = Shifted::later(Cron::new(&schedule.schedule)?, Duration::from_secs(shift));
        Ok(Entry::new(trigger, payload))
    }
}

/// Standard IEEE 802.3 CRC-32 matching 64-bit PHP's `crc32($string)` (`0xEDB88320`).
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::{MemoryStore, Options, Scheduler, Source};

    use super::{
        DefaultFunctionPolicy, FunctionPolicy, FunctionsSource, RESOURCE_TYPE_FUNCTION, ScheduledFunction, crc32_ieee,
    };
    use crate::db::{FunctionRecord, FunctionScheduleStore, ProjectRecord, ScheduleRow};

    #[derive(Default)]
    struct FakeStore {
        schedules: Mutex<Vec<ScheduleRow>>,
        projects: Mutex<HashMap<String, ProjectRecord>>,
        /// Map of `(project.database, function_id)` -> `FunctionRecord`.
        functions: Mutex<HashMap<(String, String), FunctionRecord>>,
        deleted: Mutex<Vec<String>>,
        read_error: Mutex<Option<String>>,
        delete_error: Mutex<Option<String>>,
    }

    impl FakeStore {
        fn add_schedule(&self, row: ScheduleRow) {
            self.schedules.lock().unwrap().push(row);
        }

        fn add_project(&self, project: ProjectRecord) {
            self.projects.lock().unwrap().insert(project.id.clone(), project);
        }

        fn add_function(&self, db: &str, func: FunctionRecord) {
            self.functions.lock().unwrap().insert((db.to_owned(), func.id.clone()), func);
        }
    }

    impl FunctionScheduleStore for FakeStore {
        async fn list_active(&self, _region: &str) -> Result<Vec<ScheduleRow>, String> {
            Ok(self.schedules.lock().unwrap().iter().filter(|r| r.active).cloned().collect())
        }

        async fn list_since(&self, _region: &str, _since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
            Ok(self.schedules.lock().unwrap().clone())
        }

        async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
            if let Some(err) = self.read_error.lock().unwrap().clone() {
                return Err(err);
            }
            Ok(self.projects.lock().unwrap().get(project_id).cloned())
        }

        async fn get_function(
            &self,
            project: &ProjectRecord,
            function_id: &str,
        ) -> Result<Option<FunctionRecord>, String> {
            Ok(self.functions.lock().unwrap().get(&(project.database.clone(), function_id.to_owned())).cloned())
        }

        async fn delete_schedule(&self, schedule_id: &str) -> Result<(), String> {
            if let Some(err) = self.delete_error.lock().unwrap().clone() {
                return Err(err);
            }
            self.deleted.lock().unwrap().push(schedule_id.to_owned());
            self.schedules.lock().unwrap().retain(|r| r.id != schedule_id);
            Ok(())
        }
    }

    struct BlockingPolicy {
        blocked: bool,
        spread: u64,
    }

    impl FunctionPolicy for BlockingPolicy {
        async fn is_resource_blocked(
            &self,
            _project: &ProjectRecord,
            _resource_type: &str,
            _resource_id: &str,
        ) -> Result<bool, String> {
            Ok(self.blocked)
        }

        async fn spread_window(&self, _schedule: &ScheduledFunction) -> Result<u64, String> {
            Ok(self.spread)
        }

        async fn should_enqueue(&self, _schedule: &ScheduledFunction) -> Result<bool, String> {
            Ok(true)
        }

        async fn before_publish(&self, _schedule: &ScheduledFunction) -> Result<Option<String>, String> {
            Ok(None)
        }
    }

    fn worker_config() -> appwrite_worker::Config {
        appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "fra")])]).unwrap()
    }

    fn base_row(seq: &str, id: &str, project_id: &str, resource_id: &str) -> ScheduleRow {
        ScheduleRow {
            sequence: seq.to_owned(),
            id: id.to_owned(),
            project_id: project_id.to_owned(),
            resource_id: resource_id.to_owned(),
            resource_type: RESOURCE_TYPE_FUNCTION.to_owned(),
            schedule: "* * * * *".to_owned(),
            interval: Some(0),
            active: true,
            resource_updated_at: "2026-10-07T00:00:00.000+00:00".to_owned(),
        }
    }

    fn base_project(id: &str, db: &str) -> ProjectRecord {
        ProjectRecord {
            id: id.to_owned(),
            sequence: "10".to_owned(),
            database: db.to_owned(),
            region: "fra".to_owned(),
            ..ProjectRecord::default()
        }
    }

    fn base_function(id: &str) -> FunctionRecord {
        FunctionRecord {
            id: id.to_owned(),
            sequence: "20".to_owned(),
            name: "fn".to_owned(),
            runtime: "node-22".to_owned(),
            version: "v5".to_owned(),
            timeout: 15,
            logging: true,
            ..FunctionRecord::default()
        }
    }

    #[test]
    fn crc32_matches_php_vectors() {
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b"function"), 0xCAAE_163D);
    }

    #[tokio::test]
    async fn interval_trigger_runs_once_per_period_at_stable_phase() {
        let store = Arc::new(FakeStore::default());
        let mut row = base_row("1", "sched-1", "project", "function");
        row.schedule = String::new();
        row.interval = Some(60);
        store.add_schedule(row);
        store.add_project(base_project("project", "db_main"));
        store.add_function("db_main", base_function("function"));

        let source = FunctionsSource::new(
            store,
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let rows = source.snapshot().await.unwrap();
        let entry = source.make(&rows[0]).await.unwrap();

        let start = datetime!(2026-10-07 00:00:00 UTC);
        let due = entry.trigger.occurrences_between(start, start + Duration::from_secs(3 * 3600));
        let phase = u64::from(crc32_ieee(b"function")) % 3600;
        assert_eq!(
            due,
            vec![
                start + Duration::from_secs(phase),
                start + Duration::from_secs(phase + 3600),
                start + Duration::from_secs(phase + 7200),
            ]
        );
    }

    #[tokio::test]
    async fn cron_trigger_applies_spread_window_by_crc32() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "function"));
        store.add_project(base_project("project", "db_main"));
        store.add_function("db_main", base_function("function"));

        let source = FunctionsSource::new(
            store,
            Arc::new(DefaultFunctionPolicy::new(60)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let rows = source.snapshot().await.unwrap();
        let entry = source.make(&rows[0]).await.unwrap();

        let start = datetime!(2026-10-07 00:00:00 UTC);
        let due = entry.trigger.occurrences_between(start, start + Duration::from_secs(60));
        let expected_shift = u64::from(crc32_ieee(b"function")) % 60;
        assert_eq!(due, vec![start + Duration::from_secs(expected_shift)]);
    }

    #[tokio::test]
    async fn skips_negative_or_non_integer_interval() {
        let store = Arc::new(FakeStore::default());
        let mut neg = base_row("1", "sched-neg", "project", "fn-1");
        neg.interval = Some(-5);
        let mut bad = base_row("2", "sched-bad", "project", "fn-2");
        bad.interval = None;
        store.add_schedule(neg);
        store.add_schedule(bad);

        let source = FunctionsSource::new(
            store,
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let rows = source.snapshot().await.unwrap();
        assert_eq!(rows.len(), 2);
        assert!(!rows[0].active);
        assert!(!rows[1].active);
    }

    #[tokio::test]
    async fn removes_missing_project_schedule_once_and_keeps_live_project() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "orphan", "missing", "fn-1"));
        store.add_schedule(base_row("2", "live", "live-proj", "fn-2"));
        store.add_project(base_project("live-proj", "db_main"));
        store.add_function("db_main", base_function("fn-2"));

        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default())
                .unwrap()
                .on_error(move |err, _| errs_clone.lock().unwrap().push(err.to_string()));

        scheduler.reconcile(true).await.unwrap();
        scheduler.reconcile(true).await.unwrap();

        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["orphan".to_owned()]);
        assert_eq!(scheduler.count(), 1);
        assert_eq!(errors.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn retries_failed_project_read_and_failed_deletion() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "function"));
        *store.read_error.lock().unwrap() = Some("DB unavailable".to_owned());

        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let rows = source.snapshot().await.unwrap();
        assert!(source.make(&rows[0]).await.is_err());
        assert!(store.deleted.lock().unwrap().is_empty());

        // Clear read error, inject delete error: missing project should fail without losing retryability.
        *store.read_error.lock().unwrap() = None;
        *store.delete_error.lock().unwrap() = Some("Delete unavailable".to_owned());
        assert!(source.make(&rows[0]).await.is_err());
        assert!(store.deleted.lock().unwrap().is_empty());

        // Clear delete error: now project miss deletes schedule and reports "Project not found".
        *store.delete_error.lock().unwrap() = None;
        let err = source.make(&rows[0]).await.unwrap_err().to_string();
        assert!(err.contains("Project not found: project"), "got: {err}");
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["sched-1".to_owned()]);
    }

    #[tokio::test]
    async fn follows_project_moved_to_another_database_and_deletes_missing_function_orphan() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "fn-old"));
        store.add_project(base_project("project", "old"));
        store.add_function("old", base_function("fn-old"));
        store.add_function("new", base_function("fn-new"));

        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        // Prime project cache pointing to "old".
        let rows = source.snapshot().await.unwrap();
        let entry = source.make(&rows[0]).await.unwrap();
        assert_eq!(entry.payload.project.database, "old");

        // Move project to "new" DB and add schedule for "fn-new".
        store.add_project(base_project("project", "new"));
        store.add_schedule(base_row("2", "sched-2", "project", "fn-new"));
        let rows = source.snapshot().await.unwrap();
        let new_row = rows.iter().find(|r| r.data.id == "sched-2").unwrap();
        let entry = source.make(new_row).await.unwrap();
        assert_eq!(entry.payload.function.id, "fn-new");
        assert_eq!(entry.payload.project.database, "new");

        // Remove fn-new and re-make -> spawns async orphan deletion and reports "Resource not found".
        store.functions.lock().unwrap().remove(&("new".to_owned(), "fn-new".to_owned()));
        let err = source.make(new_row).await.unwrap_err().to_string();
        assert!(err.contains("Resource not found: fn-new"), "got: {err}");
        tokio::task::yield_now().await;
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["sched-2".to_owned()]);
    }

    #[tokio::test]
    async fn blocked_resource_errors_without_deleting_schedule() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "fn-1"));
        store.add_project(base_project("project", "db_main"));
        store.add_function("db_main", base_function("fn-1"));

        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(BlockingPolicy { blocked: true, spread: 0 }),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let rows = source.snapshot().await.unwrap();
        let err = source.make(&rows[0]).await.unwrap_err().to_string();
        assert!(err.contains("Resource blocked: fn-1"), "got: {err}");
        tokio::task::yield_now().await;
        assert!(store.deleted.lock().unwrap().is_empty());
    }
}
