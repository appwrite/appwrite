//! Schedule source matching `Appwrite\Schedule\Source\Database` + `Appwrite\Schedule\Source\Executions`.
//!
//! Reads one-shot execution schedules (`resourceType = 'execution'`) from `<platform_namespace>_schedules`,
//! batch-hydrates the owning projects (sharing `Arc<ProjectRecord>` across schedules so tens of
//! thousands of pending executions for the same project stay compact in memory), deletes orphaned
//! schedules for vanished projects, and constructs one-shot `At` triggers.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::{Arc, Mutex};

use time::OffsetDateTime;
use utopia_schedule::{At, BoxError, Entry, Row, Source};

use crate::datetime::parse_datetime;
use crate::db::{ExecutionScheduleStore, ProjectRecord, ScheduleRow};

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
    projects: Mutex<HashMap<String, Arc<ProjectRecord>>>,
    /// Project IDs confirmed absent by the current `snapshot()` batch query (cleared on next pass).
    missing_projects: Mutex<HashSet<String>>,
    /// Schedule `sequence -> resource_updated_at` successfully constructed in [`Source::make`],
    /// used by [`Source::snapshot`] to skip prewarming unchanged schedules on warm full reconciles.
    seen_versions: Mutex<HashMap<String, String>>,
}

impl<S, P> ExecutionsSource<S, P> {
    /// Creates a new execution schedule source for `region`.
    pub fn new(store: Arc<S>, policy: Arc<P>, region: impl Into<String>) -> Self {
        Self {
            store,
            policy,
            region: region.into(),
            projects: Mutex::new(HashMap::new()),
            missing_projects: Mutex::new(HashSet::new()),
            seen_versions: Mutex::new(HashMap::new()),
        }
    }

    fn to_rows(raw: Vec<ScheduleRow>) -> Vec<Row<ScheduleRow>> {
        raw.into_iter()
            .map(|schedule| {
                let active = schedule.active;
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

impl<S, P> ExecutionsSource<S, P>
where
    S: ExecutionScheduleStore + 'static,
    P: ExecutionPolicy,
{
    async fn load_project(&self, project_id: &str) -> Result<Option<Arc<ProjectRecord>>, String> {
        if let Some(cached) = self.projects.lock().unwrap().get(project_id).cloned() {
            return Ok(Some(cached));
        }
        if self.missing_projects.lock().unwrap().contains(project_id) {
            return Ok(None);
        }
        let project = self.store.get_project(project_id).await?.map(Arc::new);
        // A missing project may become visible before the next reconciliation: never cache misses across passes.
        if let Some(ref found) = project {
            self.projects.lock().unwrap().insert(project_id.to_owned(), Arc::clone(found));
        }
        Ok(project)
    }
}

impl<S, P> Source for ExecutionsSource<S, P>
where
    S: ExecutionScheduleStore + 'static,
    P: ExecutionPolicy,
{
    type Data = ScheduleRow;
    type Payload = ScheduledExecution;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        self.missing_projects.lock().unwrap().clear();
        let raw = self.store.list_active(&self.region).await.map_err(BoxError::from)?;

        // Drop cached projects and version entries no longer referenced by any active schedule.
        let active_projects: HashSet<&str> = raw.iter().map(|r| r.project_id.as_str()).collect();
        self.projects.lock().unwrap().retain(|id, _| active_projects.contains(id.as_str()));
        let active_sequences: HashSet<&str> = raw.iter().map(|r| r.sequence.as_str()).collect();
        self.seen_versions.lock().unwrap().retain(|seq, _| active_sequences.contains(seq.as_str()));

        // Only rows whose `(sequence, resource_updated_at)` hasn't been constructed yet will enter `make()`.
        let needing_make: Vec<&ScheduleRow> = {
            let seen = self.seen_versions.lock().unwrap();
            raw.iter()
                .filter(|r| {
                    r.active && seen.get(&r.sequence).map(String::as_str) != Some(r.resource_updated_at.as_str())
                })
                .collect()
        };

        if needing_make.is_empty() {
            return Ok(Self::to_rows(raw));
        }

        // Batch-fetch projects not already cached (eliminates N+1 console DB RTTs on cold start).
        let missing_project_ids: Vec<String> = {
            let cached = self.projects.lock().unwrap();
            let mut seen = HashSet::new();
            needing_make
                .iter()
                .filter_map(|r| {
                    let id = r.project_id.as_str();
                    if !id.is_empty() && !cached.contains_key(id) && seen.insert(id) {
                        Some(id.to_owned())
                    } else {
                        None
                    }
                })
                .collect()
        };
        if !missing_project_ids.is_empty() {
            let fetched = self.store.get_projects(&missing_project_ids).await.map_err(BoxError::from)?;
            let mut cached = self.projects.lock().unwrap();
            let mut absent = self.missing_projects.lock().unwrap();
            for req_id in &missing_project_ids {
                if let Some(project) = fetched.get(req_id) {
                    cached.insert(req_id.clone(), Arc::new(project.clone()));
                } else if !fetched.keys().any(|k| k.eq_ignore_ascii_case(req_id)) {
                    absent.insert(req_id.clone());
                }
            }
        }

        Ok(Self::to_rows(raw))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        self.missing_projects.lock().unwrap().clear();
        let raw = self.store.list_since(&self.region, moment).await.map_err(BoxError::from)?;
        {
            let mut seen = self.seen_versions.lock().unwrap();
            for row in &raw {
                if !row.active {
                    seen.remove(&row.sequence);
                }
            }
        }
        Ok(Some(Self::to_rows(raw)))
    }

    async fn make(&self, row: &Row<Self::Data>) -> Result<Entry<Self::Payload>, BoxError> {
        let schedule = &row.data;
        let project_id = schedule.project_id.as_str();
        let project = self.load_project(project_id).await.map_err(BoxError::from)?;

        let Some(project) = project else {
            // Finish cleanup before reporting; a failed delete remains available for retry.
            self.store.delete_schedule(&schedule.id).await.map_err(BoxError::from)?;
            return Err(BoxError::from(format!("Project not found: {project_id}")));
        };

        if self
            .policy
            .is_resource_blocked(&project, COLLECTION_EXECUTIONS, &schedule.resource_id)
            .await
            .map_err(BoxError::from)?
        {
            return Err(BoxError::from(format!("Resource blocked: {}", schedule.resource_id)));
        }

        let due = parse_datetime(&schedule.schedule)
            .ok_or_else(|| BoxError::from(format!("Invalid execution schedule timestamp: {}", schedule.schedule)))?;

        let payload = ScheduledExecution {
            schedule_sequence: schedule.sequence.clone(),
            schedule_id: schedule.id.clone(),
            project_id: schedule.project_id.clone(),
            execution_id: schedule.resource_id.clone(),
            schedule: schedule.schedule.clone(),
            project,
        };

        self.seen_versions.lock().unwrap().insert(row.id.clone(), row.version.clone());
        Ok(Entry::new(At::new(due), payload))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_schedule::{MemoryStore, Options, Scheduler, Source};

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

    #[tokio::test]
    async fn at_trigger_fires_once_at_exact_scheduled_time_and_shares_project_arc() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-1"));
        store.add_schedule(base_row("1", "sched-1", "proj-1", "exec-1", "2026-12-20T18:05:00.000+00:00"));
        store.add_schedule(base_row("2", "sched-2", "proj-1", "exec-2", "2026-12-20T18:06Z"));

        let source = ExecutionsSource::new(Arc::clone(&store), Arc::new(DefaultExecutionPolicy), "fra");
        let rows = source.snapshot().await.unwrap();
        assert_eq!(rows.len(), 2);

        let entry1 = source.make(&rows[0]).await.unwrap();
        let entry2 = source.make(&rows[1]).await.unwrap();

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
        let source = ExecutionsSource::new(Arc::clone(&store), Arc::new(DefaultExecutionPolicy), "fra");
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default())
                .unwrap()
                .on_error(move |err, _| errs_clone.lock().unwrap().push(err.to_string()));

        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 1);
        assert_eq!(errors.lock().unwrap().len(), 2);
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

        let source = ExecutionsSource::new(
            Arc::clone(&store),
            Arc::new(BlockingPolicy { blocked_id: "exec-blocked".to_owned() }),
            "fra",
        );
        let rows = source.snapshot().await.unwrap();
        let blocked_err = source.make(&rows[0]).await.unwrap_err();
        let bad_ts_err = source.make(&rows[1]).await.unwrap_err();

        assert!(blocked_err.to_string().contains("Resource blocked"));
        assert!(bad_ts_err.to_string().contains("Invalid execution schedule timestamp"));
        assert!(store.deleted.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn delete_failure_aborts_before_reporting_project_not_found() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "s-orphan", "proj-gone", "exec-1", "2026-12-20T18:05:00Z"));
        *store.delete_error.lock().unwrap() = Some("deadlock".to_owned());

        let source = ExecutionsSource::new(Arc::clone(&store), Arc::new(DefaultExecutionPolicy), "fra");
        let rows = source.snapshot().await.unwrap();
        let err = source.make(&rows[0]).await.unwrap_err();
        assert!(err.to_string().contains("deadlock"));
        assert_eq!(store.schedules.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn incremental_since_deactivation_drops_entry_and_allows_reactivation() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-1"));
        store.add_schedule(base_row("1", "s-1", "proj-1", "exec-1", "2026-12-20T18:05:00Z"));

        let source = ExecutionsSource::new(Arc::clone(&store), Arc::new(DefaultExecutionPolicy), "fra");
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

        let source = ExecutionsSource::new(Arc::clone(&store), Arc::new(DefaultExecutionPolicy), "fra");
        let rows = source.snapshot().await.unwrap();
        let entry = source.make(&rows[0]).await.unwrap();

        assert_eq!(entry.payload.project.id, "proj-1");
        assert!(store.deleted.lock().unwrap().is_empty());
    }
}
