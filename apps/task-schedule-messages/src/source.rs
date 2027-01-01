//! Schedule source matching `Appwrite\Schedule\Source\Database` + `Appwrite\Schedule\Source\Messages`.
//!
//! Reads message schedules (`resourceType = 'message'`) from `<platform_namespace>_schedules`,
//! hydrates the owning project (with per-source cache and database-move retry), checks the message
//! still exists in it, deletes orphaned schedules for vanished projects/messages, and constructs
//! one-shot `At` triggers.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

use time::OffsetDateTime;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use utopia_database::Database;
use utopia_schedule::{At, BoxError, Entry, Row, Source};
use utopia_span::Failure;

use crate::access::ProjectAccess;
use crate::datetime::parse_datetime;
use crate::db::{MessageRecord, MessageScheduleStore, ProjectRecord, ScheduleRow};

/// Matches `SCHEDULE_RESOURCE_TYPE_MESSAGE` in `app/init/constants.php`.
pub const RESOURCE_TYPE_MESSAGE: &str = "message";
/// Matches `RESOURCE_TYPE_MESSAGES` in `app/init/constants.php`.
pub const COLLECTION_MESSAGES: &str = "messages";
/// Max concurrent project-shard message prewarm queries (matches MySQL pool cap of 4).
const PREWARM_MESSAGE_CONCURRENCY: usize = 4;

/// Extension point for edition-specific blocking and access tracking.
///
/// Mirrors PHP's `getIsResourceBlocked` and `ScheduleMessages::updateProjectAccess()`.
pub trait MessagePolicy: Send + Sync {
    /// Whether `resource_id` of `resource_type` (`"messages"`) is blocked for `project`.
    fn is_resource_blocked(
        &self,
        project: &ProjectRecord,
        resource_type: &str,
        resource_id: &str,
    ) -> impl Future<Output = Result<bool, String>> + Send;

    /// Recheck current policy immediately before enqueue, even for an already registered message.
    /// Continue with the project to credit for access, or break with a reason to skip publication.
    fn before_publish(
        &self,
        schedule: &ScheduledMessage,
    ) -> impl Future<Output = Result<ControlFlow<&'static str, ProjectRecord>, String>> + Send {
        std::future::ready(Ok(ControlFlow::Continue(schedule.project.clone())))
    }

    /// Records that `project` was active at `now`. A failure is reported and never holds a message back.
    fn record_access(
        &self,
        project: &ProjectRecord,
        now: OffsetDateTime,
    ) -> impl Future<Output = Result<(), String>> + Send;
}

/// Standard Appwrite policy: no blocks, and the project's `accessedAt` kept within a day.
pub struct DefaultMessagePolicy {
    access: ProjectAccess,
}

impl DefaultMessagePolicy {
    /// Creates a policy recording access in the platform database.
    pub fn new(platform: Database) -> Self {
        Self { access: ProjectAccess::new(platform) }
    }
}

impl MessagePolicy for DefaultMessagePolicy {
    async fn is_resource_blocked(
        &self,
        _project: &ProjectRecord,
        _resource_type: &str,
        _resource_id: &str,
    ) -> Result<bool, String> {
        Ok(false)
    }

    async fn record_access(&self, project: &ProjectRecord, now: OffsetDateTime) -> Result<(), String> {
        self.access.touch(project, now).await.map(|_| ())
    }
}

/// Occurrence payload handed to dispatch for a scheduled message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledMessage {
    /// Schedule internal sequence (`_id` / `$sequence`).
    pub schedule_sequence: String,
    /// Schedule document ID (`_uid` / `$id`).
    pub schedule_id: String,
    /// Owning project ID (`projectId`).
    pub project_id: String,
    /// Message ID (`resourceId`).
    pub resource_id: String,
    /// Resource type (`message`).
    pub resource_type: String,
    /// Scheduled ISO-8601 timestamp (`schedule`).
    pub schedule: String,
    /// Hydrated owning project.
    pub project: ProjectRecord,
    /// Hydrated target message.
    pub message: MessageRecord,
}

/// Schedule source for scheduled messages.
pub struct MessagesSource<S, P> {
    store: Arc<S>,
    policy: Arc<P>,
    region: String,
    projects: Mutex<HashMap<String, ProjectRecord>>,
    /// Project IDs whose shard assignment was re-verified via a post-miss batch `get_projects`
    /// check during the current `snapshot()` pass (skip redundant per-row DB-move retry in `make()`).
    verified_projects: Mutex<HashSet<String>>,
    /// Project IDs confirmed absent by the current `snapshot()` batch query (cleared on next pass).
    missing_projects: Mutex<HashSet<String>>,
    /// Snapshot-scoped prewarmed messages keyed by `(project.database, project.sequence, message_id)`.
    /// `Some(message)` is a hit; `None` is a confirmed miss from a successful batch query.
    prewarmed_messages: Mutex<HashMap<(String, String, String), Option<MessageRecord>>>,
    /// Schedule `sequence -> resource_updated_at` successfully constructed in [`Source::make`],
    /// used by [`Source::snapshot`] to skip prewarming unchanged schedules on warm full reconciles.
    seen_versions: Mutex<HashMap<String, String>>,
    worker_config: appwrite_worker::Config,
    queue_name: String,
}

impl<S, P> MessagesSource<S, P> {
    /// Creates a new message schedule source for `region`.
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
            verified_projects: Mutex::new(HashSet::new()),
            missing_projects: Mutex::new(HashSet::new()),
            prewarmed_messages: Mutex::new(HashMap::new()),
            seen_versions: Mutex::new(HashMap::new()),
            worker_config,
            queue_name: queue_name.into(),
        }
    }

    fn clear_snapshot_caches(&self) {
        self.verified_projects.lock().unwrap().clear();
        self.missing_projects.lock().unwrap().clear();
        self.prewarmed_messages.lock().unwrap().clear();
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

impl<S, P> MessagesSource<S, P>
where
    S: MessageScheduleStore + 'static,
    P: MessagePolicy,
{
    async fn load_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
        if let Some(cached) = self.projects.lock().unwrap().get(project_id).cloned() {
            return Ok(Some(cached));
        }
        if self.missing_projects.lock().unwrap().contains(project_id) {
            return Ok(None);
        }
        let project = self.store.get_project(project_id).await?;
        // A missing project may become visible before the next reconciliation: never cache misses across passes.
        if let Some(ref found) = project {
            self.projects.lock().unwrap().insert(project_id.to_owned(), found.clone());
        }
        Ok(project)
    }

    async fn lookup_message(
        &self,
        project: Option<&ProjectRecord>,
        resource_id: &str,
        use_prewarm: bool,
    ) -> Result<Option<MessageRecord>, String> {
        let Some(project) = project else {
            return Ok(None);
        };
        if self.policy.is_resource_blocked(project, COLLECTION_MESSAGES, resource_id).await? {
            return Err(format!("Resource blocked: {resource_id}"));
        }
        if use_prewarm
            && let Some(prewarmed) = self.prewarmed_messages.lock().unwrap().get(&(
                project.database.clone(),
                project.sequence.clone(),
                resource_id.to_owned(),
            ))
        {
            return Ok(prewarmed.clone());
        }
        self.store.get_message(project, resource_id).await
    }

    async fn prewarm_messages_batch(
        &self,
        grouped: Vec<(ProjectRecord, Vec<String>)>,
    ) -> (HashMap<(String, String, String), Option<MessageRecord>>, HashMap<String, (ProjectRecord, Vec<String>)>) {
        if grouped.is_empty() {
            return (HashMap::new(), HashMap::new());
        }
        let semaphore = Arc::new(Semaphore::new(PREWARM_MESSAGE_CONCURRENCY));
        let mut join_set = JoinSet::new();

        for (project, message_ids) in grouped {
            let store = Arc::clone(&self.store);
            let permit = Arc::clone(&semaphore).acquire_owned().await.expect("semaphore not closed");
            join_set.spawn(async move {
                let _permit = permit;
                // Swallow per-project errors here so one unreachable shard never aborts the whole
                // snapshot; `make()` falls back to `get_message()` and reports only affected rows.
                let fetched = store.get_messages(&project, &message_ids).await.ok();
                (project, message_ids, fetched)
            });
        }

        let mut entries = HashMap::new();
        let mut misses_by_project: HashMap<String, (ProjectRecord, Vec<String>)> = HashMap::new();
        while let Some(joined) = join_set.join_next().await {
            if let Ok((project, requested_ids, Some(mut messages))) = joined {
                let mut missing_ids = Vec::new();
                for id in requested_ids {
                    if let Some(message) = messages.remove(&id) {
                        entries.insert((project.database.clone(), project.sequence.clone(), id), Some(message));
                    } else if !messages.keys().any(|k| k.eq_ignore_ascii_case(&id)) {
                        entries.insert((project.database.clone(), project.sequence.clone(), id.clone()), None);
                        missing_ids.push(id);
                    }
                }
                if !missing_ids.is_empty() {
                    misses_by_project.insert(project.id.clone(), (project, missing_ids));
                }
            }
        }
        (entries, misses_by_project)
    }

    async fn prewarm_messages(&self, grouped: Vec<(ProjectRecord, Vec<String>)>) {
        let (mut entries, misses_by_project) = self.prewarm_messages_batch(grouped).await;

        // If any messages were confirmed missing, do one batched `get_projects` re-check to catch
        // projects that moved shards before `prewarm_messages` ran — avoiding both false orphan
        // deletions on mid-reconcile shard moves and N+1 per-row retries for real orphans.
        if !misses_by_project.is_empty() {
            let miss_project_ids: Vec<String> = misses_by_project.keys().cloned().collect();
            if let Ok(refreshed) = self.store.get_projects(&miss_project_ids).await {
                let mut moved = Vec::new();
                {
                    let mut cached = self.projects.lock().unwrap();
                    let mut verified = self.verified_projects.lock().unwrap();
                    let mut absent = self.missing_projects.lock().unwrap();
                    for (project_id, (old_project, missing_ids)) in misses_by_project {
                        if let Some(fresh_project) = refreshed.get(&project_id) {
                            let moved_shard = fresh_project.database != old_project.database
                                || fresh_project.sequence != old_project.sequence;
                            cached.insert(project_id.clone(), fresh_project.clone());
                            verified.insert(project_id);
                            if moved_shard {
                                moved.push((fresh_project.clone(), missing_ids));
                            }
                        } else if !refreshed.keys().any(|k| k.eq_ignore_ascii_case(&project_id)) {
                            cached.remove(&project_id);
                            absent.insert(project_id);
                        }
                    }
                }
                if !moved.is_empty() {
                    let (moved_entries, _) = self.prewarm_messages_batch(moved).await;
                    entries.extend(moved_entries);
                }
            }
        }

        *self.prewarmed_messages.lock().unwrap() = entries;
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

impl<S, P> Source for MessagesSource<S, P>
where
    S: MessageScheduleStore + 'static,
    P: MessagePolicy,
{
    type Data = ScheduleRow;
    type Payload = ScheduledMessage;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        self.clear_snapshot_caches();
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

        // Batch-fetch projects not already cached (eliminates N+1 cross-region console DB RTTs on cold start).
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
                    cached.insert(req_id.clone(), project.clone());
                } else if !fetched.keys().any(|k| k.eq_ignore_ascii_case(req_id)) {
                    absent.insert(req_id.clone());
                }
            }
        }

        // Group messages to prewarm per project.
        let grouped_messages: Vec<(ProjectRecord, Vec<String>)> = {
            let cached = self.projects.lock().unwrap();
            let mut by_project: HashMap<&str, (ProjectRecord, HashSet<&str>, Vec<String>)> = HashMap::new();
            for row in &needing_make {
                let Some(project) = cached.get(&row.project_id) else { continue };
                let entry = by_project
                    .entry(row.project_id.as_str())
                    .or_insert_with(|| (project.clone(), HashSet::new(), Vec::new()));
                if !row.resource_id.is_empty() && entry.1.insert(row.resource_id.as_str()) {
                    entry.2.push(row.resource_id.clone());
                }
            }
            by_project
                .into_values()
                .filter(|(_, _, message_ids)| !message_ids.is_empty())
                .map(|(project, _, message_ids)| (project, message_ids))
                .collect()
        };
        self.prewarm_messages(grouped_messages).await;

        Ok(Self::to_rows(raw))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        self.clear_snapshot_caches();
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
        // Prewarmed entries are safe to clone across distinct schedules sharing a message ID,
        // while a repeat `make()` for an already-built `(id, version)` reads fresh DB state.
        let use_prewarm =
            self.seen_versions.lock().unwrap().get(&row.id).map(String::as_str) != Some(row.version.as_str());
        // Skip the per-row DB-move retry only when `prewarm_messages` already confirmed via a
        // post-miss `get_projects` query that this project's shard had not moved after the miss.
        let unverified_cached = self.projects.lock().unwrap().contains_key(project_id)
            && !self.verified_projects.lock().unwrap().contains(project_id);

        let mut project = self.load_project(project_id).await.map_err(BoxError::from)?;
        let mut message =
            self.lookup_message(project.as_ref(), &schedule.resource_id, use_prewarm).await.map_err(BoxError::from)?;

        // The cached project may route to a database it has since moved away from.
        if message.is_none() && unverified_cached {
            self.projects.lock().unwrap().remove(project_id);
            project = self.load_project(project_id).await.map_err(BoxError::from)?;
            message =
                self.lookup_message(project.as_ref(), &schedule.resource_id, false).await.map_err(BoxError::from)?;
        }

        let Some(project) = project else {
            // Finish cleanup before reporting; a failed delete remains available for retry.
            self.store.delete_schedule(&schedule.id).await.map_err(BoxError::from)?;
            return Err(BoxError::from(format!("Project not found: {project_id}")));
        };

        let Some(message) = message else {
            self.spawn_orphan_delete(schedule.id.clone());
            return Err(BoxError::from(format!("Resource not found: {}", schedule.resource_id)));
        };

        let due = parse_datetime(&schedule.schedule)
            .ok_or_else(|| BoxError::from(format!("Invalid schedule: {}", schedule.schedule)))?;
        let payload = ScheduledMessage {
            schedule_sequence: schedule.sequence.clone(),
            schedule_id: schedule.id.clone(),
            project_id: schedule.project_id.clone(),
            resource_id: schedule.resource_id.clone(),
            resource_type: schedule.resource_type.clone(),
            schedule: schedule.schedule.clone(),
            project,
            message,
        };
        self.seen_versions.lock().unwrap().insert(row.id.clone(), row.version.clone());
        Ok(Entry::new(At::new(due), payload))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::{MemoryStore, Options, Scheduler, Source};

    use super::{MessagePolicy, MessagesSource, RESOURCE_TYPE_MESSAGE};
    use crate::db::{MessageRecord, MessageScheduleStore, ProjectRecord, ScheduleRow};

    #[derive(Default)]
    struct FakeStore {
        schedules: Mutex<Vec<ScheduleRow>>,
        projects: Mutex<HashMap<String, ProjectRecord>>,
        /// Map of `(project.database, message_id)` -> `MessageRecord`.
        messages: Mutex<HashMap<(String, String), MessageRecord>>,
        deleted: Mutex<Vec<String>>,
        read_error: Mutex<Option<String>>,
        /// Optional database name that fails `get_message` / `get_messages`.
        message_error_db: Mutex<Option<String>>,
        /// Optional `(project_id, new_db)` applied right after the first `get_projects` call to simulate
        /// a project moving shards mid-snapshot.
        move_after_first_project_batch: Mutex<Option<(String, String)>>,
        delete_error: Mutex<Option<String>>,
        get_project_calls: Mutex<usize>,
        get_projects_calls: Mutex<usize>,
        get_message_calls: Mutex<usize>,
        get_messages_calls: Mutex<usize>,
    }

    impl FakeStore {
        fn add_schedule(&self, row: ScheduleRow) {
            self.schedules.lock().unwrap().push(row);
        }

        fn add_project(&self, project: ProjectRecord) {
            self.projects.lock().unwrap().insert(project.id.clone(), project);
        }

        fn add_message(&self, db: &str, func: MessageRecord) {
            self.messages.lock().unwrap().insert((db.to_owned(), func.id.clone()), func);
        }
    }

    impl MessageScheduleStore for FakeStore {
        async fn list_active(&self, _region: &str) -> Result<Vec<ScheduleRow>, String> {
            Ok(self.schedules.lock().unwrap().iter().filter(|r| r.active).cloned().collect())
        }

        async fn list_since(&self, _region: &str, _since: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
            Ok(self.schedules.lock().unwrap().clone())
        }

        async fn get_project(&self, project_id: &str) -> Result<Option<ProjectRecord>, String> {
            *self.get_project_calls.lock().unwrap() += 1;
            if let Some(err) = self.read_error.lock().unwrap().clone() {
                return Err(err);
            }
            Ok(self.projects.lock().unwrap().get(project_id).cloned())
        }

        async fn get_projects(&self, project_ids: &[String]) -> Result<HashMap<String, ProjectRecord>, String> {
            let call = {
                let mut count = self.get_projects_calls.lock().unwrap();
                *count += 1;
                *count
            };
            if let Some(err) = self.read_error.lock().unwrap().clone() {
                return Err(err);
            }
            let mut projects = self.projects.lock().unwrap();
            let mut out = HashMap::new();
            for id in project_ids {
                if let Some(project) = projects.get(id) {
                    out.insert(project.id.clone(), project.clone());
                }
            }
            if call == 1
                && let Some((move_id, new_db)) = self.move_after_first_project_batch.lock().unwrap().take()
                && let Some(project) = projects.get_mut(&move_id)
            {
                project.database = new_db;
            }
            Ok(out)
        }

        async fn get_message(
            &self,
            project: &ProjectRecord,
            message_id: &str,
        ) -> Result<Option<MessageRecord>, String> {
            *self.get_message_calls.lock().unwrap() += 1;
            if self.message_error_db.lock().unwrap().as_deref() == Some(project.database.as_str()) {
                return Err(format!("shard {} down", project.database));
            }
            Ok(self.messages.lock().unwrap().get(&(project.database.clone(), message_id.to_owned())).cloned())
        }

        async fn get_messages(
            &self,
            project: &ProjectRecord,
            message_ids: &[String],
        ) -> Result<HashMap<String, MessageRecord>, String> {
            *self.get_messages_calls.lock().unwrap() += 1;
            if self.message_error_db.lock().unwrap().as_deref() == Some(project.database.as_str()) {
                return Err(format!("shard {} down", project.database));
            }
            let messages = self.messages.lock().unwrap();
            let mut out = HashMap::new();
            for id in message_ids {
                if let Some(message) = messages.get(&(project.database.clone(), id.clone())) {
                    out.insert(message.id.clone(), message.clone());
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

    #[derive(Default)]
    struct TestPolicy {
        blocked: bool,
    }

    impl MessagePolicy for TestPolicy {
        async fn is_resource_blocked(
            &self,
            _project: &ProjectRecord,
            _resource_type: &str,
            _resource_id: &str,
        ) -> Result<bool, String> {
            Ok(self.blocked)
        }

        async fn record_access(&self, _project: &ProjectRecord, _now: OffsetDateTime) -> Result<(), String> {
            Ok(())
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
            resource_type: RESOURCE_TYPE_MESSAGE.to_owned(),
            schedule: "2030-01-01T12:00:00.000+00:00".to_owned(),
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

    fn base_message(id: &str) -> MessageRecord {
        MessageRecord { id: id.to_owned() }
    }

    #[tokio::test]
    async fn fires_once_at_the_scheduled_moment_and_rejects_an_invalid_one() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "msg-1"));
        let mut invalid = base_row("2", "sched-2", "project", "msg-1");
        invalid.schedule = "not-a-date".to_owned();
        store.add_schedule(invalid);
        store.add_project(base_project("project", "db_main"));
        store.add_message("db_main", base_message("msg-1"));

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let rows = source.snapshot().await.unwrap();
        let entry = source.make(&rows[0]).await.unwrap();
        let due = datetime!(2030-01-01 12:00:00 UTC);
        assert!(!entry.trigger.recurring());
        assert_eq!(entry.trigger.occurrences_between(due - time::Duration::DAY, due + time::Duration::DAY), vec![due]);

        let err = source.make(&rows[1]).await.unwrap_err().to_string();
        assert!(err.contains("Invalid schedule: not-a-date"), "got: {err}");
        assert!(store.deleted.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn removes_missing_project_schedule_once_and_keeps_live_project() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "orphan", "missing", "msg-1"));
        store.add_schedule(base_row("2", "live", "live-proj", "msg-2"));
        store.add_project(base_project("live-proj", "db_main"));
        store.add_message("db_main", base_message("msg-2"));

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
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
        store.add_schedule(base_row("1", "sched-1", "project", "message"));
        *store.read_error.lock().unwrap() = Some("DB unavailable".to_owned());

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        // Transient console DB failure aborts snapshot cleanly without deleting any schedules.
        assert!(source.snapshot().await.is_err());
        assert!(store.deleted.lock().unwrap().is_empty());

        // Same transient failure on incremental `since()` fails `make()` without deleting.
        let rows = source.since(datetime!(2026-10-06 00:00:00 UTC)).await.unwrap().unwrap();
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
    async fn follows_project_moved_to_another_database_and_deletes_missing_message_orphan() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "msg-old"));
        store.add_project(base_project("project", "old"));
        store.add_message("old", base_message("msg-old"));
        store.add_message("new", base_message("msg-new"));

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        // Prime project cache pointing to "old".
        let rows = source.snapshot().await.unwrap();
        let entry = source.make(&rows[0]).await.unwrap();
        assert_eq!(entry.payload.project.database, "old");

        // Move project to "new" DB and add schedule for "msg-new".
        store.add_project(base_project("project", "new"));
        store.add_schedule(base_row("2", "sched-2", "project", "msg-new"));
        let rows = source.snapshot().await.unwrap();
        let new_row = rows.iter().find(|r| r.data.id == "sched-2").unwrap();
        let entry = source.make(new_row).await.unwrap();
        assert_eq!(entry.payload.message.id, "msg-new");
        assert_eq!(entry.payload.project.database, "new");

        // Remove fn-new and re-make -> spawns async orphan deletion and reports "Resource not found".
        store.messages.lock().unwrap().remove(&("new".to_owned(), "msg-new".to_owned()));
        let err = source.make(new_row).await.unwrap_err().to_string();
        assert!(err.contains("Resource not found: msg-new"), "got: {err}");
        tokio::task::yield_now().await;
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["sched-2".to_owned()]);
    }

    #[tokio::test]
    async fn blocked_resource_errors_without_deleting_schedule() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "msg-1"));
        store.add_project(base_project("project", "db_main"));
        store.add_message("db_main", base_message("msg-1"));

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy { blocked: true }),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let rows = source.snapshot().await.unwrap();
        let err = source.make(&rows[0]).await.unwrap_err().to_string();
        assert!(err.contains("Resource blocked: msg-1"), "got: {err}");
        tokio::task::yield_now().await;
        assert!(store.deleted.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn snapshot_batches_cold_reconcile_and_skips_prewarm_when_unchanged() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-a", "db_1"));
        store.add_project(base_project("proj-b", "db_2"));
        store.add_message("db_1", base_message("msg-a1"));
        store.add_message("db_1", base_message("msg-a2"));
        store.add_message("db_2", base_message("msg-b1"));
        store.add_schedule(base_row("1", "s1", "proj-a", "msg-a1"));
        store.add_schedule(base_row("2", "s2", "proj-a", "msg-a2"));
        // Second schedule referencing the same message verifies prewarm entries remain available to duplicates.
        store.add_schedule(base_row("3", "s3", "proj-a", "msg-a1"));
        store.add_schedule(base_row("4", "s4", "proj-b", "msg-b1"));

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default()).unwrap();

        // Cold reconcile batches all projects in 1 call and messages per project
        // without issuing any per-row `get_project` / `get_message` fallbacks.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 4);
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
        assert_eq!(*store.get_messages_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_message_calls.lock().unwrap(), 0);

        // Warm full reconcile with no changed schedules skips all batch queries.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 4);
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_messages_calls.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn snapshot_isolates_per_project_message_prewarm_failure() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-ok", "db_ok"));
        store.add_project(base_project("proj-bad", "db_bad"));
        store.add_message("db_ok", base_message("msg-ok"));
        store.add_message("db_bad", base_message("msg-bad"));
        store.add_schedule(base_row("1", "s-ok", "proj-ok", "msg-ok"));
        store.add_schedule(base_row("2", "s-bad", "proj-bad", "msg-bad"));
        *store.message_error_db.lock().unwrap() = Some("db_bad".to_owned());

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default())
                .unwrap()
                .on_error(move |err, _| errs_clone.lock().unwrap().push(err.to_string()));

        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 1);
        assert_eq!(errors.lock().unwrap().len(), 1);
        assert!(errors.lock().unwrap()[0].contains("shard db_bad down"));
    }

    #[tokio::test]
    async fn snapshot_confirmed_misses_do_not_trigger_per_row_lookups() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-live", "db_1"));
        store.add_message("db_1", base_message("msg-ok"));
        store.add_schedule(base_row("1", "s-ok", "proj-live", "msg-ok"));
        store.add_schedule(base_row("2", "s-missing-msg-1", "proj-live", "msg-gone-1"));
        store.add_schedule(base_row("3", "s-missing-msg-2", "proj-live", "msg-gone-2"));
        store.add_schedule(base_row("4", "s-missing-proj-1", "proj-gone", "msg-x"));
        store.add_schedule(base_row("5", "s-missing-proj-2", "proj-gone", "msg-y"));

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default())
                .unwrap()
                .on_error(move |err, _| errs_clone.lock().unwrap().push(err.to_string()));

        scheduler.reconcile(true).await.unwrap();
        tokio::task::yield_now().await;

        assert_eq!(scheduler.count(), 1);
        assert_eq!(errors.lock().unwrap().len(), 4);
        // 1 initial project batch + 1 post-miss batch re-verification for proj-live; zero per-row fallbacks.
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
        assert_eq!(*store.get_messages_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_message_calls.lock().unwrap(), 0);
        assert_eq!(store.deleted.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn snapshot_recovers_project_moved_between_project_and_message_batch() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-moving", "db_old"));
        store.add_message("db_new", base_message("msg-live"));
        store.add_schedule(base_row("1", "s-live", "proj-moving", "msg-live"));
        *store.move_after_first_project_batch.lock().unwrap() = Some(("proj-moving".to_owned(), "db_new".to_owned()));

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default())
                .unwrap()
                .on_error(move |err, _| errs_clone.lock().unwrap().push(err.to_string()));

        scheduler.reconcile(true).await.unwrap();
        tokio::task::yield_now().await;

        assert_eq!(scheduler.count(), 1);
        assert!(errors.lock().unwrap().is_empty());
        assert!(store.deleted.lock().unwrap().is_empty());
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
        assert_eq!(*store.get_messages_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_message_calls.lock().unwrap(), 0);
    }
}
