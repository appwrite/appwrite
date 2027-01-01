//! Schedule source matching `Appwrite\Schedule\Source\Database` + `Appwrite\Schedule\Source\Functions`.
//!
//! Reads function schedules (`resourceType = 'function'`) from `<platform_namespace>_schedules`,
//! batch-hydrates the owning projects and their functions (without variable subqueries, following a
//! project that just moved database), deletes orphaned schedules for vanished projects/functions,
//! and constructs shifted `Cron` or `Interval` triggers phased deterministically by CRC-32.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use utopia_schedule::{BoxError, Cron, Entry, Interval, Made, Row, Shifted, Source};
use utopia_span::Failure;

use crate::db::{FunctionRecord, FunctionScheduleStore, ProjectRecord, ScheduleRow};
use utopia_database::datetime::Timestamp;

/// Matches `SCHEDULE_RESOURCE_TYPE_FUNCTION` in `app/init/constants.php`.
pub const RESOURCE_TYPE_FUNCTION: &str = "function";
/// Matches `RESOURCE_TYPE_FUNCTIONS` in `app/init/constants.php`.
pub const COLLECTION_FUNCTIONS: &str = "functions";
/// Max concurrent project-shard function queries (matches MySQL pool cap of 4).
const FUNCTION_QUERY_CONCURRENCY: usize = 4;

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

    /// Optional batch prewarm hook invoked by [`Source::load`] with the projects of the schedules
    /// it is loading.
    ///
    /// Implementations can prefetch per-project/team metadata in one batched query instead of
    /// issuing N+1 lookups inside [`Self::spread_window`].
    fn prewarm_reconcile(&self, _projects: &[ProjectRecord]) -> impl Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    /// Optional hook invoked when [`Source::load`] is done, so what [`Self::prewarm_reconcile`]
    /// cached is never read for a later batch.
    fn clear_reconcile_cache(&self) {}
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
        Self { store, policy, region: region.into(), worker_config, queue_name: queue_name.into() }
    }

    fn to_rows(raw: Vec<ScheduleRow>) -> Vec<Row<ScheduleRow>> {
        raw.into_iter()
            .map(|schedule| {
                let runnable = schedule.interval.is_some_and(|i| i >= 0);
                let active = schedule.active && runnable;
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

/// The functions read for one project by ID, or why its database could not be read.
type Functions = Result<HashMap<String, FunctionRecord>, String>;

/// What a schedule needs to run.
#[derive(Debug)]
pub struct Hydrated {
    payload: ScheduledFunction,
    /// Cron spread window in seconds.
    window: u64,
}

/// The value under `id`, or under an ID the database's case-insensitive collation matched to it.
fn find<'a, T>(found: &'a HashMap<String, T>, id: &str) -> Option<&'a T> {
    found.get(id).or_else(|| found.iter().find(|(key, _)| key.eq_ignore_ascii_case(id)).map(|(_, value)| value))
}

impl<S, P> FunctionsSource<S, P>
where
    S: FunctionScheduleStore + 'static,
    P: FunctionPolicy,
{
    /// Reads each project's functions from its database, keyed by project ID. A database that
    /// cannot be reached fails only its own projects.
    async fn functions(&self, wanted: Vec<(ProjectRecord, Vec<String>)>) -> HashMap<String, Functions> {
        let semaphore = Arc::new(Semaphore::new(FUNCTION_QUERY_CONCURRENCY));
        let mut reads = JoinSet::new();
        for (project, ids) in wanted {
            let store = Arc::clone(&self.store);
            let semaphore = Arc::clone(&semaphore);
            reads.spawn(async move {
                let _permit = semaphore.acquire_owned().await;
                let functions = store.get_functions(&project, &ids).await;
                (project.id, functions)
            });
        }
        let mut functions = HashMap::new();
        while let Some(read) = reads.join_next().await {
            // A read that panicked leaves its project out, which fails its schedules.
            if let Ok((project_id, read)) = read {
                functions.insert(project_id, read);
            }
        }
        functions
    }

    /// Reads again the projects missing a function: one that just moved database has its functions
    /// in the new one, and a schedule is only orphaned once a fresh read says so.
    async fn follow_moves(
        &self,
        projects: &mut HashMap<String, ProjectRecord>,
        functions: &mut HashMap<String, Functions>,
        wanted: &HashMap<String, HashSet<String>>,
    ) {
        let missing: Vec<String> = wanted
            .iter()
            .filter(|(project_id, ids)| {
                matches!(functions.get(*project_id), Some(Ok(found)) if ids.iter().any(|id| find(found, id).is_none()))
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
                    functions.insert(project_id, Err(error.clone()));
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
                        functions.remove(&project_id);
                    }
                    projects.insert(project_id, new.clone());
                }
                _ => {
                    projects.remove(&project_id);
                }
            }
        }
        functions.extend(self.functions(moved).await);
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
            match self.policy.is_resource_blocked(project, COLLECTION_FUNCTIONS, resource_id).await {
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

        let hydrating: Vec<ProjectRecord> = projects.values().cloned().collect();
        let reads = wanted.iter().map(|(id, ids)| (projects[id].clone(), ids.iter().cloned().collect())).collect();
        // The policy reads the console database (e.g. team plans) while the functions come from their shards.
        let (prewarmed, mut functions) = tokio::join!(self.policy.prewarm_reconcile(&hydrating), self.functions(reads));
        prewarmed?;
        self.follow_moves(&mut projects, &mut functions, &wanted).await;

        for row in rows {
            if loaded.contains_key(&row.id) {
                continue;
            }
            let hydrated = match find(&projects, &row.data.project_id) {
                None => Ok(None),
                Some(project) => match functions.get(&project.id) {
                    None => Err(format!("Functions could not be read: {}", project.id)),
                    Some(Err(error)) => Err(error.clone()),
                    Some(Ok(found)) => match find(found, &row.data.resource_id) {
                        None => Ok(None),
                        Some(function) => self.schedule(&row.data, project, function).await.map(Some),
                    },
                },
            };
            loaded.insert(row.id.clone(), hydrated);
        }
        Ok(loaded)
    }

    async fn schedule(
        &self,
        schedule: &ScheduleRow,
        project: &ProjectRecord,
        function: &FunctionRecord,
    ) -> Result<Hydrated, String> {
        let payload = ScheduledFunction {
            schedule_sequence: schedule.sequence.clone(),
            schedule_id: schedule.id.clone(),
            project_id: schedule.project_id.clone(),
            resource_id: schedule.resource_id.clone(),
            resource_type: schedule.resource_type.clone(),
            schedule: schedule.schedule.clone(),
            interval: schedule.interval.unwrap_or(0),
            project: project.clone(),
            function: function.clone(),
        };
        let window = if payload.interval > 0 { 0 } else { self.policy.spread_window(&payload).await? };
        Ok(Hydrated { payload, window })
    }
}

/// Each schedule by sequence: `None` when its project or function no longer exists, an error when
/// it could not be read or may not run.
type Loaded = HashMap<String, Result<Option<Hydrated>, String>>;

impl<S, P> Source for FunctionsSource<S, P>
where
    S: FunctionScheduleStore + 'static,
    P: FunctionPolicy,
{
    type Data = ScheduleRow;
    type Loaded = Loaded;
    type Payload = ScheduledFunction;

    async fn snapshot(&self) -> Result<Vec<Row<Self::Data>>, BoxError> {
        Ok(Self::to_rows(self.store.list_active(&self.region).await?))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        Ok(Some(Self::to_rows(self.store.list_since(&self.region, moment).await?)))
    }

    async fn load(&self, rows: &[&Row<Self::Data>]) -> Result<Self::Loaded, BoxError> {
        let loaded = self.hydrate(rows).await;
        self.policy.clear_reconcile_cache();
        loaded
    }

    fn make(&self, row: &Row<Self::Data>, loaded: &Self::Loaded) -> Result<Made<Self::Payload>, BoxError> {
        let Hydrated { payload, window } = match loaded.get(&row.id) {
            Some(Ok(Some(hydrated))) => hydrated,
            Some(Ok(None)) => return Ok(Made::Gone),
            Some(Err(error)) => return Err(error.as_str().into()),
            None => return Err(format!("Schedule was not loaded: {}", row.data.id).into()),
        };
        let slot = u64::from(crc32_ieee(payload.resource_id.as_bytes()));

        let seconds = u64::try_from(payload.interval).unwrap_or(0).saturating_mul(60);
        if seconds > 0 {
            // Phase each function inside its interval so equal intervals do not fire together.
            let phase = Duration::from_secs(slot % seconds);
            let trigger = Shifted::later(Interval::new(Duration::from_secs(seconds))?, phase);
            return Ok(Entry::new(trigger, payload.clone()).into());
        }

        let shift = if *window <= 1 { 0 } else { slot % window };
        let trigger = Shifted::later(Cron::new(&payload.schedule)?, Duration::from_secs(shift));
        Ok(Entry::new(trigger, payload.clone()).into())
    }

    /// Deletes the schedules, whose project or function is gone. One failed delete does not stop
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
    use utopia_schedule::{BoxError, Entry, Made, MemoryStore, Options, Row, Scheduler, Source};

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
        /// Optional database name that fails `get_function` / `get_functions`.
        function_error_db: Mutex<Option<String>>,
        /// Optional `(project_id, new_db)` applied right after the first `get_projects` call to simulate
        /// a project moving shards mid-snapshot.
        move_after_first_project_batch: Mutex<Option<(String, String)>>,
        /// Fails every `get_projects` call after the first.
        fail_after_first_project_batch: Mutex<bool>,
        delete_error: Mutex<Option<String>>,
        get_project_calls: Mutex<usize>,
        get_projects_calls: Mutex<usize>,
        get_function_calls: Mutex<usize>,
        get_functions_calls: Mutex<usize>,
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

        async fn get_function(
            &self,
            project: &ProjectRecord,
            function_id: &str,
        ) -> Result<Option<FunctionRecord>, String> {
            *self.get_function_calls.lock().unwrap() += 1;
            if self.function_error_db.lock().unwrap().as_deref() == Some(project.database.as_str()) {
                return Err(format!("shard {} down", project.database));
            }
            Ok(self.functions.lock().unwrap().get(&(project.database.clone(), function_id.to_owned())).cloned())
        }

        async fn get_functions(
            &self,
            project: &ProjectRecord,
            function_ids: &[String],
        ) -> Result<HashMap<String, FunctionRecord>, String> {
            *self.get_functions_calls.lock().unwrap() += 1;
            if self.function_error_db.lock().unwrap().as_deref() == Some(project.database.as_str()) {
                return Err(format!("shard {} down", project.database));
            }
            let functions = self.functions.lock().unwrap();
            let mut out = HashMap::new();
            for id in function_ids {
                if let Some(func) = functions.get(&(project.database.clone(), id.clone())) {
                    out.insert(func.id.clone(), func.clone());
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
        let entry = entry(&source, &rows[0]).await;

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
        let entry = entry(&source, &rows[0]).await;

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
        assert!(errors.lock().unwrap().is_empty(), "a vanished project is not a failure");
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
    async fn follows_project_moved_to_another_database_and_deletes_missing_function_orphan() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "fn-new"));
        store.add_project(base_project("project", "old"));
        store.add_function("new", base_function("fn-new"));
        *store.move_after_first_project_batch.lock().unwrap() = Some(("project".to_owned(), "new".to_owned()));

        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        // The project moves right after it is read, so its functions are looked up in "old" first.
        let rows = source.snapshot().await.unwrap();
        let entry = entry(&source, &rows[0]).await;
        assert_eq!(entry.payload.function.id, "fn-new");
        assert_eq!(entry.payload.project.database, "new");

        store.functions.lock().unwrap().clear();
        assert!(matches!(made(&source, &rows[0]).await.unwrap(), Made::Gone));
        assert!(store.deleted.lock().unwrap().is_empty(), "only discard deletes");
        source.discard(&[&rows[0]]).await.unwrap();
        assert_eq!(store.deleted.lock().unwrap().as_slice(), &["sched-1".to_owned()]);
    }

    #[tokio::test]
    async fn failed_check_for_a_moved_project_keeps_the_schedule() {
        let store = Arc::new(FakeStore::default());
        store.add_schedule(base_row("1", "sched-1", "project", "fn-new"));
        store.add_project(base_project("project", "old"));
        *store.fail_after_first_project_batch.lock().unwrap() = true;

        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
        );
        let rows = source.snapshot().await.unwrap();
        assert!(error(&source, &rows[0]).await.contains("DB unavailable"));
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
        let err = error(&source, &rows[0]).await;
        assert!(err.contains("Resource blocked: fn-1"), "got: {err}");
        assert!(store.deleted.lock().unwrap().is_empty());
    }

    #[derive(Default)]
    struct TrackingPolicy {
        prewarmed_project_counts: Mutex<Vec<usize>>,
        clears: Mutex<usize>,
    }

    impl FunctionPolicy for TrackingPolicy {
        async fn is_resource_blocked(
            &self,
            _project: &ProjectRecord,
            _resource_type: &str,
            _resource_id: &str,
        ) -> Result<bool, String> {
            Ok(false)
        }

        async fn spread_window(&self, _schedule: &ScheduledFunction) -> Result<u64, String> {
            Ok(0)
        }

        async fn should_enqueue(&self, _schedule: &ScheduledFunction) -> Result<bool, String> {
            Ok(true)
        }

        async fn before_publish(&self, _schedule: &ScheduledFunction) -> Result<Option<String>, String> {
            Ok(None)
        }

        async fn prewarm_reconcile(&self, projects: &[ProjectRecord]) -> Result<(), String> {
            self.prewarmed_project_counts.lock().unwrap().push(projects.len());
            Ok(())
        }

        fn clear_reconcile_cache(&self) {
            *self.clears.lock().unwrap() += 1;
        }
    }

    #[tokio::test]
    async fn snapshot_batches_cold_reconcile_and_skips_prewarm_when_unchanged() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-a", "db_1"));
        store.add_project(base_project("proj-b", "db_2"));
        store.add_function("db_1", base_function("fn-a1"));
        store.add_function("db_1", base_function("fn-a2"));
        store.add_function("db_2", base_function("fn-b1"));
        store.add_schedule(base_row("1", "s1", "proj-a", "fn-a1"));
        store.add_schedule(base_row("2", "s2", "proj-a", "fn-a2"));
        // Second schedule referencing the same function verifies prewarm entries remain available to duplicates.
        store.add_schedule(base_row("3", "s3", "proj-a", "fn-a1"));
        store.add_schedule(base_row("4", "s4", "proj-b", "fn-b1"));

        let policy = Arc::new(TrackingPolicy::default());
        let source =
            FunctionsSource::new(Arc::clone(&store), Arc::clone(&policy), "fra", worker_config(), "v1-functions");
        let mut scheduler =
            Scheduler::new(source, MemoryStore::new(), utopia_schedule::SystemClock, Options::default()).unwrap();

        // Cold reconcile batches all projects in 1 call, functions per project, and prewarms policy once
        // without issuing any per-row `get_project` / `get_function` fallbacks.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 4);
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
        assert_eq!(*store.get_functions_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_function_calls.lock().unwrap(), 0);
        assert_eq!(policy.prewarmed_project_counts.lock().unwrap().as_slice(), &[2]);

        // What the policy prewarmed is cleared with the batch it was read for.
        assert_eq!(*policy.clears.lock().unwrap(), 1);

        // Warm full reconcile with no changed schedules skips all batch queries.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 4);
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_functions_calls.lock().unwrap(), 2);
        assert_eq!(policy.prewarmed_project_counts.lock().unwrap().as_slice(), &[2]);
    }

    #[tokio::test]
    async fn snapshot_isolates_per_project_function_prewarm_failure() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-ok", "db_ok"));
        store.add_project(base_project("proj-bad", "db_bad"));
        store.add_function("db_ok", base_function("fn-ok"));
        store.add_function("db_bad", base_function("fn-bad"));
        store.add_schedule(base_row("1", "s-ok", "proj-ok", "fn-ok"));
        store.add_schedule(base_row("2", "s-bad", "proj-bad", "fn-bad"));
        *store.function_error_db.lock().unwrap() = Some("db_bad".to_owned());

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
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
        store.add_function("db_1", base_function("fn-ok"));
        store.add_schedule(base_row("1", "s-ok", "proj-live", "fn-ok"));
        store.add_schedule(base_row("2", "s-missing-fn-1", "proj-live", "fn-gone-1"));
        store.add_schedule(base_row("3", "s-missing-fn-2", "proj-live", "fn-gone-2"));
        store.add_schedule(base_row("4", "s-missing-proj-1", "proj-gone", "fn-x"));
        store.add_schedule(base_row("5", "s-missing-proj-2", "proj-gone", "fn-y"));

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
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
        assert_eq!(*store.get_functions_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_function_calls.lock().unwrap(), 0);
        assert_eq!(store.deleted.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn snapshot_recovers_project_moved_between_project_and_function_batch() {
        let store = Arc::new(FakeStore::default());
        store.add_project(base_project("proj-moving", "db_old"));
        store.add_function("db_new", base_function("fn-live"));
        store.add_schedule(base_row("1", "s-live", "proj-moving", "fn-live"));
        *store.move_after_first_project_batch.lock().unwrap() = Some(("proj-moving".to_owned(), "db_new".to_owned()));

        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs_clone = Arc::clone(&errors);
        let source = FunctionsSource::new(
            Arc::clone(&store),
            Arc::new(DefaultFunctionPolicy::new(0)),
            "fra",
            worker_config(),
            "v1-functions",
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
        assert_eq!(*store.get_functions_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_function_calls.lock().unwrap(), 0);
    }
}
