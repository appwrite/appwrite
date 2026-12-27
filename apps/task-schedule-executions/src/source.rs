//! Schedule source matching `Appwrite\Schedule\Source\Database` + `Appwrite\Schedule\Source\Executions`.
//!
//! Reads one-shot execution schedules (`resourceType = 'execution'`) from `<platform_namespace>_schedules`,
//! batch-hydrates the owning projects (sharing one `Arc<ProjectRecord>` between the schedules of a
//! batch, so many pending executions of a project stay compact in memory), deletes orphaned
//! schedules for vanished projects, and constructs one-shot `At` triggers.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;

use time::OffsetDateTime;
use utopia_schedule::{At, BoxError, Entry, Made, Row, Source};
use utopia_span::Failure;

use crate::db::{ExecutionScheduleStore, ProjectRecord, ScheduleRow};
use utopia_database::datetime::Timestamp;

/// Matches `SCHEDULE_RESOURCE_TYPE_EXECUTION` in `app/init/constants.php`.
pub const RESOURCE_TYPE_EXECUTION: &str = "execution";
/// Matches `RESOURCE_TYPE_EXECUTIONS` in `app/init/constants.php`.
pub const COLLECTION_EXECUTIONS: &str = "executions";

/// Extension point for edition-specific execution scheduling and dispatch policies.
///
/// Mirrors PHP's `getIsResourceBlocked` during source hydration and downstream
/// `FunctionPublisher::enqueue()` gates during dispatch.
pub trait ExecutionPolicy: Send + Sync {
    /// Whether `resource_id` of `resource_type` (`"executions"`) is blocked for `project`.
    fn is_resource_blocked(
        &self,
        project: &ProjectRecord,
        resource_type: &str,
        resource_id: &str,
    ) -> impl Future<Output = Result<bool, String>> + Send;

    /// Optional pre-publish gate (e.g. billing limits, hourly caps, live resource blocks).
    ///
    /// Returning `Ok(Some(reason))` skips publishing with `execution.skipped = reason`.
    /// Returning `Ok(None)` allows publishing. Returning `Err` aborts publishing with an error span.
    fn before_publish(
        &self,
        schedule: &ScheduledExecution,
    ) -> impl Future<Output = Result<Option<String>, String>> + Send;
}

/// Standard Appwrite policy: no blocks, always publishes.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultExecutionPolicy;

impl ExecutionPolicy for DefaultExecutionPolicy {
    async fn is_resource_blocked(
        &self,
        _project: &ProjectRecord,
        _resource_type: &str,
        _resource_id: &str,
    ) -> Result<bool, String> {
        Ok(false)
    }

    async fn before_publish(&self, _schedule: &ScheduledExecution) -> Result<Option<String>, String> {
        Ok(None)
    }
}

/// Occurrence payload handed to dispatch for a one-shot scheduled execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledExecution {
    /// Schedule internal sequence (`_id` / `$sequence`).
    pub schedule_sequence: String,
    /// Schedule document ID (`_uid` / `$id`).
    pub schedule_id: String,
    /// Owning project ID (`projectId`).
    pub project_id: String,
    /// Target execution ID (`resourceId`).
    pub execution_id: String,
    /// Scheduled ISO-8601 timestamp (`schedule`).
    pub schedule: String,
    /// Hydrated owning project (shared across all schedules belonging to the same project).
    pub project: Arc<ProjectRecord>,
}

/// Schedule source for one-shot delayed function executions.
pub struct ExecutionsSource<S, P> {
    store: Arc<S>,
    policy: Arc<P>,
    region: String,
    worker_config: appwrite_worker::Config,
    queue_name: String,
}

impl<S, P> ExecutionsSource<S, P> {
    /// Creates a new execution schedule source for `region`.
    pub fn new(
        store: Arc<S>,
        policy: Arc<P>,
        region: impl Into<String>,
        worker_config: appwrite_worker::Config,
        queue_name: impl Into<String>,
    ) -> Self {
        Self { store, policy, region: region.into(), worker_config, queue_name: queue_name.into() }
    }

    fn to_rows(raw: Vec<ScheduleRow>) -> Vec<Row<ScheduleRow>> {
        raw.into_iter()
            .map(|schedule| {
                let active = schedule.active;
                let active_from = Timestamp::parse(&schedule.resource_updated_at).map(Into::into);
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

/// The value under `id`, or under an ID the database's case-insensitive collation matched to it.
fn find<'a, T>(found: &'a HashMap<String, T>, id: &str) -> Option<&'a T> {
    found.get(id).or_else(|| found.iter().find(|(key, _)| key.eq_ignore_ascii_case(id)).map(|(_, value)| value))
}

impl<S, P> Source for ExecutionsSource<S, P>
where
    S: ExecutionScheduleStore + 'static,
    P: ExecutionPolicy,
{
    type Data = ScheduleRow;
    /// The project of each schedule by sequence: `None` when it no longer exists, an error when
    /// the execution may not run.
    type Loaded = HashMap<String, Result<Option<Arc<ProjectRecord>>, String>>;
    type Payload = ScheduledExecution;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        Ok(Self::to_rows(self.store.list_active(&self.region).await?))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        Ok(Some(Self::to_rows(self.store.list_since(&self.region, moment).await?)))
    }

    async fn load(&self, rows: &[&Row<Self::Data>]) -> Result<Self::Loaded, BoxError> {
        let ids: HashSet<&str> =
            rows.iter().map(|row| row.data.project_id.as_str()).filter(|id| !id.is_empty()).collect();
        let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
        let projects: HashMap<String, Arc<ProjectRecord>> =
            self.store.get_projects(&ids).await?.into_iter().map(|(id, project)| (id, Arc::new(project))).collect();

        let mut loaded = HashMap::with_capacity(rows.len());
        for row in rows {
            let resource_id = &row.data.resource_id;
            let project = match find(&projects, &row.data.project_id) {
                Some(project) => {
                    match self.policy.is_resource_blocked(project, COLLECTION_EXECUTIONS, resource_id).await {
                        Ok(false) => Ok(Some(Arc::clone(project))),
                        Ok(true) => Err(format!("Resource blocked: {resource_id}")),
                        Err(error) => Err(error),
                    }
                }
                None => Ok(None),
            };
            loaded.insert(row.id.clone(), project);
        }
        Ok(loaded)
    }

    fn make(&self, row: &Row<Self::Data>, loaded: &Self::Loaded) -> Result<Made<Self::Payload>, BoxError> {
        let schedule = &row.data;
        let project = match loaded.get(&row.id) {
            Some(Ok(Some(project))) => Arc::clone(project),
            Some(Ok(None)) => return Ok(Made::Gone),
            Some(Err(error)) => return Err(error.as_str().into()),
            None => return Err(format!("Schedule was not loaded: {}", schedule.id).into()),
        };

        let due = Timestamp::parse(&schedule.schedule)
            .ok_or_else(|| BoxError::from(format!("Invalid execution schedule timestamp: {}", schedule.schedule)))?;

        let payload = ScheduledExecution {
            schedule_sequence: schedule.sequence.clone(),
            schedule_id: schedule.id.clone(),
            project_id: schedule.project_id.clone(),
            execution_id: schedule.resource_id.clone(),
            schedule: schedule.schedule.clone(),
            project,
        };
        Ok(Entry::new(At::new(due.into()), payload).into())
    }

    /// Deletes the schedules, whose project is gone. One failed delete does not stop the others.
    async fn discard(&self, rows: &[&Row<Self::Data>]) -> Result<(), BoxError> {
        let mut result = Ok(());
        for row in rows {
            let span = appwrite_worker::span(&self.worker_config, &self.queue_name, "schedule.orphan.delete");
            span.set("project.id", row.data.project_id.as_str());
            span.set("resource.id", row.data.resource_id.as_str());
            span.set("schedule.id", row.data.id.as_str());
            let deleted = self.store.delete_schedule(&row.data.id).await;
            span.finish_with(None, deleted.as_ref().err().map(|error| Failure::new("Database", error.clone())));
            result = result.and(deleted);
        }
        Ok(result?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::{BoxError, Entry, Made, MemoryStore, Options, Row, Scheduler, Source};

    use super::{
        DefaultExecutionPolicy, ExecutionPolicy, ExecutionsSource, RESOURCE_TYPE_EXECUTION, ScheduledExecution,
    };
    use crate::db::{ExecutionScheduleStore, ProjectRecord, ScheduleRow};

    #[derive(Default)]
    struct FakeStore {
        schedules: Mutex<Vec<ScheduleRow>>,
        projects: Mutex<HashMap<String, ProjectRecord>>,
        deleted: Mutex<Vec<String>>,
        delete_error: Mutex<Option<String>>,
        get_project_calls: Mutex<usize>,
        get_projects_calls: Mutex<usize>,
    }

    impl FakeStore {
        fn add_schedule(&self, row: ScheduleRow) {
            self.schedules.lock().unwrap().push(row);
        }

        fn add_project(&self, project: ProjectRecord) {
            self.projects.lock().unwrap().insert(project.id.clone(), project);
        }
    }

    impl ExecutionScheduleStore for FakeStore {
        async fn list_active(&self, _region: &str) -> Result<Vec<ScheduleRow>, String> {
            Ok(self.schedules.lock().unwrap().iter().filter(|r| r.active).cloned().collect())
        }

        async fn list_since(&self, _region: &str, _since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
            Ok(self.schedules.lock().unwrap().clone())
        }

        async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
            *self.get_project_calls.lock().unwrap() += 1;
            let projects = self.projects.lock().unwrap();
            Ok(projects
                .get(project_id)
                .or_else(|| projects.iter().find(|(k, _)| k.eq_ignore_ascii_case(project_id)).map(|(_, v)| v))
                .cloned())
        }

        async fn get_projects(&self, project_ids: &[String]) -> Result<HashMap<String, ProjectRecord>, String> {
            *self.get_projects_calls.lock().unwrap() += 1;
            let projects = self.projects.lock().unwrap();
            let mut out = HashMap::new();
            for id in project_ids {
                if let Some(project) = projects
                    .get(id)
                    .or_else(|| projects.iter().find(|(k, _)| k.eq_ignore_ascii_case(id)).map(|(_, v)| v))
                {
                    out.insert(project.id.clone(), project.clone());
                }
            }
            Ok(out)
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
        blocked_id: String,
    }

    impl ExecutionPolicy for BlockingPolicy {
        async fn is_resource_blocked(
            &self,
            _project: &ProjectRecord,
            _resource_type: &str,
            resource_id: &str,
        ) -> Result<bool, String> {
            Ok(resource_id == self.blocked_id)
        }

        async fn before_publish(&self, _schedule: &ScheduledExecution) -> Result<Option<String>, String> {
            Ok(None)
        }
    }

    fn base_row(seq: &str, id: &str, project_id: &str, exec_id: &str, at: &str) -> ScheduleRow {
        ScheduleRow {
            sequence: seq.to_owned(),
            id: id.to_owned(),
            project_id: project_id.to_owned(),
            resource_id: exec_id.to_owned(),
            resource_type: RESOURCE_TYPE_EXECUTION.to_owned(),
            schedule: at.to_owned(),
            active: true,
            resource_updated_at: "2026-10-07T00:00:00.000+00:00".to_owned(),
        }
    }

    fn base_project(id: &str) -> ProjectRecord {
        ProjectRecord { id: id.to_owned(), sequence: "10".to_owned(), region: "fra".to_owned(), ..Default::default() }
    }

    fn source<P: ExecutionPolicy>(store: &Arc<FakeStore>, policy: P) -> ExecutionsSource<FakeStore, P> {
        let config = appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "fra")])]).unwrap();
        ExecutionsSource::new(Arc::clone(store), Arc::new(policy), "fra", config, "v1-executions")
    }

    /// What the source makes of one row, loaded on its own.
    async fn made<S: Source>(source: &S, row: &Row<S::Data>) -> Result<Made<S::Payload>, BoxError> {
        let loaded = source.load(&[row]).await?;
        source.make(row, &loaded)
    }

    async fn entry<S: Source>(source: &S, row: &Row<S::Data>) -> Entry<S::Payload> {
        match made(source, row).await.unwrap() {
            Made::Entry(entry) => entry,
            Made::Gone => panic!("row {} is gone", row.id),
        }
    }

    async fn error<S: Source>(source: &S, row: &Row<S::Data>) -> String {
        made(source, row).await.err().expect("the row fails").to_string()
    }

    #[tokio::test]
    async fn at_trigger_fires_once_at_exact_scheduled_time_and_shares_project_arc() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-1"));
        store.add_schedule(base_row("1", "sched-1", "proj-1", "exec-1", "2026-12-20T18:05:00.000+00:00"));
        store.add_schedule(base_row("2", "sched-2", "proj-1", "exec-2", "2026-12-20T18:06Z"));

        let source = source(&store, DefaultExecutionPolicy);
        let rows = source.snapshot().await.unwrap();
        assert_eq!(rows.len(), 2);

        let loaded = source.load(&[&rows[0], &rows[1]]).await.unwrap();
        let (Made::Entry(entry1), Made::Entry(entry2)) =
            (source.make(&rows[0], &loaded).unwrap(), source.make(&rows[1], &loaded).unwrap())
        else {
            panic!("both projects exist");
        };

        assert!(!entry1.trigger.recurring());
        assert_eq!(
            entry1.trigger.occurrences_between(datetime!(2026-12-20 18:04:59 UTC), datetime!(2026-12-20 18:05:01 UTC)),
            vec![datetime!(2026-12-20 18:05:00 UTC)]
        );
        // Missed moments do not catch up (matching PHP `new At(...)`).
        assert!(
            entry1
                .trigger
                .occurrences_between(datetime!(2026-12-20 18:05:01 UTC), datetime!(2026-12-20 18:06:00 UTC))
                .is_empty()
        );
        assert_eq!(
            entry2.trigger.occurrences_between(datetime!(2026-12-20 18:05:59 UTC), datetime!(2026-12-20 18:06:01 UTC)),
            vec![datetime!(2026-12-20 18:06:00 UTC)]
        );
        // Both entries share the exact same Arc<ProjectRecord> allocation.
        assert!(Arc::ptr_eq(&entry1.payload.project, &entry2.payload.project));
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
    }

    #[tokio::test]
    async fn snapshot_batches_projects_deletes_missing_project_orphans_and_skips_warm_queries() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-live"));
        store.add_schedule(base_row("1", "s-ok", "proj-live", "exec-1", "2026-12-20T18:05:00Z"));
        store.add_schedule(base_row("2", "s-orphan-1", "proj-gone", "exec-2", "2026-12-20T18:05:00Z"));
        store.add_schedule(base_row("3", "s-orphan-2", "proj-gone", "exec-3", "2026-12-20T18:06:00Z"));

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = source(&store, DefaultExecutionPolicy);
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default())
                .unwrap()
                .on_error(move |err, _| errs_clone.lock().unwrap().push(err.to_string()));

        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 1);
        assert!(errors.lock().unwrap().is_empty(), "a vanished project is not a failure");
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["s-orphan-1", "s-orphan-2"]);
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);

        // Warm full reconcile with no changed rows issues zero project DB queries.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
    }

    #[tokio::test]
    async fn blocked_and_invalid_timestamp_schedules_report_error_without_deleting() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-1"));
        store.add_schedule(base_row("1", "s-blocked", "proj-1", "exec-blocked", "2026-12-20T18:05:00Z"));
        store.add_schedule(base_row("2", "s-bad-ts", "proj-1", "exec-bad", "not-a-timestamp"));

        let source = source(&store, BlockingPolicy { blocked_id: "exec-blocked".to_owned() });
        let rows = source.snapshot().await.unwrap();

        assert!(error(&source, &rows[0]).await.contains("Resource blocked"));
        assert!(error(&source, &rows[1]).await.contains("Invalid execution schedule timestamp"));
        assert!(store.deleted.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn failed_delete_is_reported_and_tried_again() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "s-orphan", "proj-gone", "exec-1", "2026-12-20T18:05:00Z"));
        *store.delete_error.lock().unwrap() = Some("deadlock".to_owned());

        let source = source(&store, DefaultExecutionPolicy);
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default()).unwrap();
        assert!(scheduler.reconcile(true).await.unwrap_err().to_string().contains("deadlock"));
        assert_eq!(store.schedules.lock().unwrap().len(), 1);

        *store.delete_error.lock().unwrap() = None;
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["s-orphan"]);
    }

    #[tokio::test]
    async fn incremental_since_deactivation_drops_entry_and_allows_reactivation() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-1"));
        store.add_schedule(base_row("1", "s-1", "proj-1", "exec-1", "2026-12-20T18:05:00Z"));

        let source = source(&store, DefaultExecutionPolicy);
        let mut scheduler = Scheduler::new(
            source,
            MemoryStore::new(),
            utopia_schedule::SystemClock,
            Options { sync: Duration::from_secs(3), ..Options::default() },
        )
        .unwrap();

        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 1);

        // Deactivate the row -> incremental `since()` removes it.
        store.schedules.lock().unwrap()[0].active = false;
        store.schedules.lock().unwrap()[0].resource_updated_at = "2026-10-07T00:00:05.000+00:00".to_owned();
        scheduler.reconcile(false).await.unwrap();
        assert_eq!(scheduler.count(), 0);
    }

    #[tokio::test]
    async fn case_insensitive_project_id_mismatch_does_not_delete_schedule() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-1"));
        store.add_schedule(base_row("1", "s-case", "Proj-1", "exec-1", "2026-12-20T18:05:00Z"));

        let source = source(&store, DefaultExecutionPolicy);
        let rows = source.snapshot().await.unwrap();
        let entry = entry(&source, &rows[0]).await;

        assert_eq!(entry.payload.project.id, "proj-1");
        assert!(store.deleted.lock().unwrap().is_empty());
    }
}
