//! Schedule source matching `Appwrite\Schedule\Source\Database` + `Appwrite\Schedule\Source\Messages`.
//!
//! Reads message schedules (`resourceType = 'message'`) from `<platform_namespace>_schedules`,
//! loads their projects and messages in batches (following a project that just moved database),
//! deletes orphaned schedules for vanished projects/messages, and constructs one-shot `At` triggers.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::ops::ControlFlow;
use std::sync::Arc;

use time::OffsetDateTime;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use utopia_database::Database;
use utopia_database::datetime::Timestamp;
use utopia_schedule::{At, BoxError, Entry, Made, Row, Source};
use utopia_span::Failure;

use crate::access::ProjectAccess;
use crate::db::{MessageRecord, MessageScheduleStore, ProjectRecord, ScheduleRow};

/// Matches `SCHEDULE_RESOURCE_TYPE_MESSAGE` in `app/init/constants.php`.
pub const RESOURCE_TYPE_MESSAGE: &str = "message";
/// Matches `RESOURCE_TYPE_MESSAGES` in `app/init/constants.php`.
pub const COLLECTION_MESSAGES: &str = "messages";
/// Max concurrent project-shard message queries (matches MySQL pool cap of 4).
const MESSAGE_QUERY_CONCURRENCY: usize = 4;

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

/// The messages read for one project by ID, or why its database could not be read.
type Messages = Result<HashMap<String, MessageRecord>, String>;

/// The value under `id`, or under an ID the database's case-insensitive collation matched to it.
fn find<'a, T>(found: &'a HashMap<String, T>, id: &str) -> Option<&'a T> {
    found.get(id).or_else(|| found.iter().find(|(key, _)| key.eq_ignore_ascii_case(id)).map(|(_, value)| value))
}

impl<S, P> MessagesSource<S, P>
where
    S: MessageScheduleStore + 'static,
    P: MessagePolicy,
{
    /// Reads each project's messages from its database, keyed by project ID. A database that
    /// cannot be reached fails only its own projects.
    async fn messages(&self, wanted: Vec<(ProjectRecord, Vec<String>)>) -> HashMap<String, Messages> {
        let semaphore = Arc::new(Semaphore::new(MESSAGE_QUERY_CONCURRENCY));
        let mut reads = JoinSet::new();
        for (project, ids) in wanted {
            let store = Arc::clone(&self.store);
            let semaphore = Arc::clone(&semaphore);
            reads.spawn(async move {
                let _permit = semaphore.acquire_owned().await;
                let messages = store.get_messages(&project, &ids).await;
                (project.id, messages)
            });
        }
        let mut messages = HashMap::new();
        while let Some(read) = reads.join_next().await {
            // A read that panicked leaves its project out, which fails its schedules.
            if let Ok((project_id, read)) = read {
                messages.insert(project_id, read);
            }
        }
        messages
    }

    /// Reads again the projects missing a message: one that just moved database has its messages
    /// in the new one, and a schedule is only orphaned once a fresh read says so.
    async fn follow_moves(
        &self,
        projects: &mut HashMap<String, ProjectRecord>,
        messages: &mut HashMap<String, Messages>,
        wanted: &HashMap<String, HashSet<String>>,
    ) {
        let missing: Vec<String> = wanted
            .iter()
            .filter(|(project_id, ids)| {
                matches!(messages.get(*project_id), Some(Ok(found)) if ids.iter().any(|id| find(found, id).is_none()))
            })
            .map(|(project_id, _)| project_id.clone())
            .collect();
        if missing.is_empty() {
            return;
        }

        let fresh = match self.store.get_projects(&missing).await {
            Ok(fresh) => fresh,
            Err(error) => {
                for project_id in missing {
                    messages.insert(project_id, Err(error.clone()));
                }
                return;
            }
        };
        let mut moved = Vec::new();
        for project_id in missing {
            match (find(&fresh, &project_id), projects.get(&project_id)) {
                (Some(new), Some(old)) => {
                    if new.database != old.database || new.sequence != old.sequence {
                        moved.push((new.clone(), wanted[&project_id].iter().cloned().collect()));
                        messages.remove(&project_id);
                    }
                    projects.insert(project_id, new.clone());
                }
                _ => {
                    projects.remove(&project_id);
                }
            }
        }
        messages.extend(self.messages(moved).await);
    }

    async fn hydrate(&self, rows: &[&Row<ScheduleRow>]) -> Result<Loaded, BoxError> {
        let ids: HashSet<&str> =
            rows.iter().map(|row| row.data.project_id.as_str()).filter(|id| !id.is_empty()).collect();
        let ids: Vec<String> = ids.into_iter().map(str::to_owned).collect();
        let mut projects = self.store.get_projects(&ids).await?;

        let mut loaded = HashMap::with_capacity(rows.len());
        let mut wanted: HashMap<String, HashSet<String>> = HashMap::new();
        for row in rows {
            let Some(project) = find(&projects, &row.data.project_id) else { continue };
            let resource_id = &row.data.resource_id;
            match self.policy.is_resource_blocked(project, COLLECTION_MESSAGES, resource_id).await {
                Ok(false) => {
                    wanted.entry(project.id.clone()).or_default().insert(resource_id.clone());
                }
                Ok(true) => {
                    loaded.insert(row.id.clone(), Err(format!("Resource blocked: {resource_id}")));
                }
                Err(error) => {
                    loaded.insert(row.id.clone(), Err(error));
                }
            }
        }

        let reads = wanted.iter().map(|(id, ids)| (projects[id].clone(), ids.iter().cloned().collect())).collect();
        let mut messages = self.messages(reads).await;
        self.follow_moves(&mut projects, &mut messages, &wanted).await;

        for row in rows {
            if loaded.contains_key(&row.id) {
                continue;
            }
            let hydrated = match find(&projects, &row.data.project_id) {
                None => Ok(None),
                Some(project) => match messages.get(&project.id) {
                    None => Err(format!("Messages could not be read: {}", project.id)),
                    Some(Err(error)) => Err(error.clone()),
                    Some(Ok(found)) => match find(found, &row.data.resource_id) {
                        None => Ok(None),
                        Some(message) => Ok(Some((project.clone(), message.clone()))),
                    },
                },
            };
            loaded.insert(row.id.clone(), hydrated);
        }
        Ok(loaded)
    }
}

/// The project and message of each schedule by sequence: `None` when its project or message no longer exists, an error when
/// it could not be read or may not run.
type Loaded = HashMap<String, Result<Option<(ProjectRecord, MessageRecord)>, String>>;

impl<S, P> Source for MessagesSource<S, P>
where
    S: MessageScheduleStore + 'static,
    P: MessagePolicy,
{
    type Data = ScheduleRow;
    type Loaded = Loaded;
    type Payload = ScheduledMessage;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        Ok(Self::to_rows(self.store.list_active(&self.region).await?))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        Ok(Some(Self::to_rows(self.store.list_since(&self.region, moment).await?)))
    }

    async fn load(&self, rows: &[&Row<Self::Data>]) -> Result<Self::Loaded, BoxError> {
        self.hydrate(rows).await
    }

    fn make(&self, row: &Row<Self::Data>, loaded: &Self::Loaded) -> Result<Made<Self::Payload>, BoxError> {
        let schedule = &row.data;
        let (project, message) = match loaded.get(&row.id) {
            Some(Ok(Some(hydrated))) => hydrated,
            Some(Ok(None)) => return Ok(Made::Gone),
            Some(Err(error)) => return Err(error.as_str().into()),
            None => return Err(format!("Schedule was not loaded: {}", schedule.id).into()),
        };
        let due = Timestamp::parse(&schedule.schedule)
            .ok_or_else(|| BoxError::from(format!("Invalid schedule: {}", schedule.schedule)))?;
        let payload = ScheduledMessage {
            schedule_sequence: schedule.sequence.clone(),
            schedule_id: schedule.id.clone(),
            project_id: schedule.project_id.clone(),
            resource_id: schedule.resource_id.clone(),
            resource_type: schedule.resource_type.clone(),
            schedule: schedule.schedule.clone(),
            project: project.clone(),
            message: message.clone(),
        };
        Ok(Entry::new(At::new(due.into()), payload).into())
    }

    /// Deletes the schedules, whose project or message is gone. One failed delete does not stop
    /// the others.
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

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::{BoxError, Entry, Made, MemoryStore, Options, Row, Scheduler, Source};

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
        /// Fails every `get_projects` call after the first.
        fail_after_first_project_batch: Mutex<bool>,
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
            if call > 1 && *self.fail_after_first_project_batch.lock().unwrap() {
                return Err("DB unavailable".to_owned());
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
        let entry = entry(&source, &rows[0]).await;
        let due = datetime!(2030-01-01 12:00:00 UTC);
        assert!(!entry.trigger.recurring());
        assert_eq!(entry.trigger.occurrences_between(due - time::Duration::DAY, due + time::Duration::DAY), vec![due]);

        let err = error(&source, &rows[1]).await;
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
        assert!(errors.lock().unwrap().is_empty(), "a vanished project is not a failure");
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
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default()).unwrap();

        // A failed read says nothing about the project, so nothing is deleted.
        assert!(scheduler.reconcile(true).await.unwrap_err().to_string().contains("DB unavailable"));
        assert!(store.deleted.lock().unwrap().is_empty());

        // Now the project reads as missing, but the delete fails.
        *store.read_error.lock().unwrap() = None;
        *store.delete_error.lock().unwrap() = Some("Delete unavailable".to_owned());
        assert!(scheduler.reconcile(true).await.unwrap_err().to_string().contains("Delete unavailable"));
        assert!(store.deleted.lock().unwrap().is_empty());

        *store.delete_error.lock().unwrap() = None;
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["sched-1".to_owned()]);
    }

    #[tokio::test]
    async fn follows_project_moved_to_another_database_and_deletes_missing_message_orphan() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "msg-new"));
        store.add_project(base_project("project", "old"));
        store.add_message("new", base_message("msg-new"));
        *store.move_after_first_project_batch.lock().unwrap() = Some(("project".to_owned(), "new".to_owned()));

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        // The project moves right after it is read, so its messages are looked up in "old" first.
        let rows = source.snapshot().await.unwrap();
        let entry = entry(&source, &rows[0]).await;
        assert_eq!(entry.payload.message.id, "msg-new");
        assert_eq!(entry.payload.project.database, "new");

        store.messages.lock().unwrap().clear();
        assert!(matches!(made(&source, &rows[0]).await.unwrap(), Made::Gone));
        assert!(store.deleted.lock().unwrap().is_empty(), "only discard deletes");
        source.discard(&[&rows[0]]).await.unwrap();
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["sched-1".to_owned()]);
    }

    #[tokio::test]
    async fn failed_check_for_a_moved_project_keeps_the_schedule() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "msg-new"));
        store.add_project(base_project("project", "old"));
        *store.fail_after_first_project_batch.lock().unwrap() = true;

        let source = MessagesSource::new(
            Arc::clone(&store),
            Arc::new(TestPolicy::default()),
            "fra",
            worker_config(),
            "v1-messaging",
        );
        let rows = source.snapshot().await.unwrap();
        assert!(error(&source, &rows[0]).await.contains("DB unavailable"));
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
        let err = error(&source, &rows[0]).await;
        assert!(err.contains("Resource blocked: msg-1"), "got: {err}");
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

        assert_eq!(scheduler.count(), 1);
        assert!(errors.lock().unwrap().is_empty());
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

        assert_eq!(scheduler.count(), 1);
        assert!(errors.lock().unwrap().is_empty());
        assert!(store.deleted.lock().unwrap().is_empty());
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
        assert_eq!(*store.get_messages_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_message_calls.lock().unwrap(), 0);
    }
}
