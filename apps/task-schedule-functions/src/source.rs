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
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use utopia_schedule::{BoxError, Cron, Entry, Interval, Row, Shifted, Source};
use utopia_span::Failure;

use crate::datetime::parse_datetime;
use crate::db::{FunctionRecord, FunctionScheduleStore, ProjectRecord, ScheduleRow};

/// Matches `SCHEDULE_RESOURCE_TYPE_FUNCTION` in `app/init/constants.php`.
pub const RESOURCE_TYPE_FUNCTION: &str = "function";
/// Matches `RESOURCE_TYPE_FUNCTIONS` in `app/init/constants.php`.
pub const COLLECTION_FUNCTIONS: &str = "functions";
/// Max concurrent project-shard function prewarm queries (matches MySQL pool cap of 4).
const PREWARM_FUNCTION_CONCURRENCY: usize = 4;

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

    /// Optional batch prewarm hook invoked by [`FunctionsSource::snapshot`] with the projects
    /// referenced by schedules about to be constructed in [`Source::make`].
    ///
    /// Implementations can prefetch per-project/team metadata in one batched query instead of
    /// issuing N+1 lookups inside [`Self::spread_window`].
    fn prewarm_reconcile(&self, _projects: &[ProjectRecord]) -> impl Future<Output = Result<(), String>> + Send {
        async { Ok(()) }
    }

    /// Optional hook invoked when leaving a snapshot pass (on incremental [`Source::since`] or an
    /// unchanged snapshot) so snapshot-scoped policy caches are never read on incremental updates.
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
    projects: Mutex<HashMap<String, ProjectRecord>>,
    /// Project IDs whose shard assignment was re-verified via a post-miss batch `get_projects`
    /// check during the current `snapshot()` pass (skip redundant per-row DB-move retry in `make()`).
    verified_projects: Mutex<HashSet<String>>,
    /// Project IDs confirmed absent by the current `snapshot()` batch query (cleared on next pass).
    missing_projects: Mutex<HashSet<String>>,
    /// Snapshot-scoped prewarmed functions keyed by `(project.database, project.sequence, function_id)`.
    /// `Some(func)` is a hit; `None` is a confirmed miss from a successful batch query.
    prewarmed_functions: Mutex<HashMap<(String, String, String), Option<FunctionRecord>>>,
    /// Schedule `sequence -> resource_updated_at` successfully constructed in [`Source::make`],
    /// used by [`Source::snapshot`] to skip prewarming unchanged schedules on warm full reconciles.
    seen_versions: Mutex<HashMap<String, String>>,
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
            verified_projects: Mutex::new(HashSet::new()),
            missing_projects: Mutex::new(HashSet::new()),
            prewarmed_functions: Mutex::new(HashMap::new()),
            seen_versions: Mutex::new(HashMap::new()),
            worker_config,
            queue_name: queue_name.into(),
        }
    }

    fn clear_snapshot_caches(&self) {
        self.verified_projects.lock().unwrap().clear();
        self.missing_projects.lock().unwrap().clear();
        self.prewarmed_functions.lock().unwrap().clear();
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

    async fn lookup_function(
        &self,
        project: Option<&ProjectRecord>,
        resource_id: &str,
        use_prewarm: bool,
    ) -> Result<Option<FunctionRecord>, String> {
        let Some(project) = project else {
            return Ok(None);
        };
        if self.policy.is_resource_blocked(project, COLLECTION_FUNCTIONS, resource_id).await? {
            return Err(format!("Resource blocked: {resource_id}"));
        }
        if use_prewarm
            && let Some(prewarmed) = self.prewarmed_functions.lock().unwrap().get(&(
                project.database.clone(),
                project.sequence.clone(),
                resource_id.to_owned(),
            ))
        {
            return Ok(prewarmed.clone());
        }
        self.store.get_function(project, resource_id).await
    }

    async fn prewarm_functions_batch(
        &self,
        grouped: Vec<(ProjectRecord, Vec<String>)>,
    ) -> (HashMap<(String, String, String), Option<FunctionRecord>>, HashMap<String, (ProjectRecord, Vec<String>)>)
    {
        if grouped.is_empty() {
            return (HashMap::new(), HashMap::new());
        }
        let semaphore = Arc::new(Semaphore::new(PREWARM_FUNCTION_CONCURRENCY));
        let mut join_set = JoinSet::new();

        for (project, function_ids) in grouped {
            let store = Arc::clone(&self.store);
            let permit = Arc::clone(&semaphore).acquire_owned().await.expect("semaphore not closed");
            join_set.spawn(async move {
                let _permit = permit;
                // Swallow per-project errors here so one unreachable shard never aborts the whole
                // snapshot; `make()` falls back to `get_function()` and reports only affected rows.
                let fetched = store.get_functions(&project, &function_ids).await.ok();
                (project, function_ids, fetched)
            });
        }

        let mut entries = HashMap::new();
        let mut misses_by_project: HashMap<String, (ProjectRecord, Vec<String>)> = HashMap::new();
        while let Some(joined) = join_set.join_next().await {
            if let Ok((project, requested_ids, Some(mut functions))) = joined {
                let mut missing_ids = Vec::new();
                for id in requested_ids {
                    if let Some(func) = functions.remove(&id) {
                        entries.insert((project.database.clone(), project.sequence.clone(), id), Some(func));
                    } else if !functions.keys().any(|k| k.eq_ignore_ascii_case(&id)) {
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

    async fn prewarm_functions(&self, grouped: Vec<(ProjectRecord, Vec<String>)>) {
        let (mut entries, misses_by_project) = self.prewarm_functions_batch(grouped).await;

        // If any functions were confirmed missing, do one batched `get_projects` re-check to catch
        // projects that moved shards before `prewarm_functions` ran — avoiding both false orphan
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
                    let (moved_entries, _) = self.prewarm_functions_batch(moved).await;
                    entries.extend(moved_entries);
                }
            }
        }

        *self.prewarmed_functions.lock().unwrap() = entries;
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
                    r.active
                        && r.interval.is_some_and(|i| i >= 0)
                        && seen.get(&r.sequence).map(String::as_str) != Some(r.resource_updated_at.as_str())
                })
                .collect()
        };

        if needing_make.is_empty() {
            self.policy.clear_reconcile_cache();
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

        // Group functions to prewarm per project and collect unique projects for policy prewarm.
        let (prewarm_projects, grouped_functions): (Vec<ProjectRecord>, Vec<(ProjectRecord, Vec<String>)>) = {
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
            let mut projects = Vec::with_capacity(by_project.len());
            let mut grouped = Vec::with_capacity(by_project.len());
            for (_, (project, _, fn_ids)) in by_project {
                projects.push(project.clone());
                if !fn_ids.is_empty() {
                    grouped.push((project, fn_ids));
                }
            }
            (projects, grouped)
        };

        // Run console-DB policy prewarm (e.g. team plans) and local project-shard function fetches concurrently.
        let (policy_res, ()) =
            tokio::join!(self.policy.prewarm_reconcile(&prewarm_projects), self.prewarm_functions(grouped_functions));
        policy_res.map_err(BoxError::from)?;

        Ok(Self::to_rows(raw))
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Self::Data>>>, BoxError> {
        self.clear_snapshot_caches();
        self.policy.clear_reconcile_cache();
        let raw = self.store.list_since(&self.region, moment).await.map_err(BoxError::from)?;
        {
            let mut seen = self.seen_versions.lock().unwrap();
            for row in &raw {
                if !(row.active && row.interval.is_some_and(|i| i >= 0)) {
                    seen.remove(&row.sequence);
                }
            }
        }
        Ok(Some(Self::to_rows(raw)))
    }

    async fn make(&self, row: &Row<Self::Data>) -> Result<Entry<Self::Payload>, BoxError> {
        let schedule = &row.data;
        let project_id = schedule.project_id.as_str();
        // Prewarmed entries are safe to clone across distinct schedules sharing a function ID,
        // while a repeat `make()` for an already-built `(id, version)` reads fresh DB state.
        let use_prewarm =
            self.seen_versions.lock().unwrap().get(&row.id).map(String::as_str) != Some(row.version.as_str());
        // Skip the per-row DB-move retry only when `prewarm_functions` already confirmed via a
        // post-miss `get_projects` query that this project's shard had not moved after the miss.
        let unverified_cached = self.projects.lock().unwrap().contains_key(project_id)
            && !self.verified_projects.lock().unwrap().contains(project_id);

        let mut project = self.load_project(project_id).await.map_err(BoxError::from)?;
        let mut function =
            self.lookup_function(project.as_ref(), &schedule.resource_id, use_prewarm).await.map_err(BoxError::from)?;

        // The cached project may route to a database it has since moved away from.
        if function.is_none() && unverified_cached {
            self.projects.lock().unwrap().remove(project_id);
            project = self.load_project(project_id).await.map_err(BoxError::from)?;
            function =
                self.lookup_function(project.as_ref(), &schedule.resource_id, false).await.map_err(BoxError::from)?;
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
            self.seen_versions.lock().unwrap().insert(row.id.clone(), row.version.clone());
            return Ok(Entry::new(trigger, payload));
        }

        let window = self.policy.spread_window(&payload).await.map_err(BoxError::from)?;
        let shift = if window <= 1 { 0 } else { u64::from(crc32_ieee(schedule.resource_id.as_bytes())) % window };
        let trigger = Shifted::later(Cron::new(&schedule.schedule)?, Duration::from_secs(shift));
        self.seen_versions.lock().unwrap().insert(row.id.clone(), row.version.clone());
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
        /// Optional database name that fails `get_function` / `get_functions`.
        function_error_db: Mutex<Option<String>>,
        /// Optional `(project_id, new_db)` applied right after the first `get_projects` call to simulate
        /// a project moving shards mid-snapshot.
        move_after_first_project_batch: Mutex<Option<(String, String)>>,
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

        // Warm full reconcile with no changed schedules skips all batch queries and clears policy cache.
        scheduler.reconcile(true).await.unwrap();
        assert_eq!(scheduler.count(), 4);
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 1);
        assert_eq!(*store.get_functions_calls.lock().unwrap(), 2);
        assert_eq!(policy.prewarmed_project_counts.lock().unwrap().as_slice(), &[2]);
        assert_eq!(*policy.clears.lock().unwrap(), 1);

        // Incremental `since()` clears the snapshot-scoped policy cache.
        scheduler.reconcile(false).await.unwrap();
        assert_eq!(*policy.clears.lock().unwrap(), 2);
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
        tokio::task::yield_now().await;

        assert_eq!(scheduler.count(), 1);
        assert_eq!(errors.lock().unwrap().len(), 4);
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
        tokio::task::yield_now().await;

        assert_eq!(scheduler.count(), 1);
        assert!(errors.lock().unwrap().is_empty());
        assert!(store.deleted.lock().unwrap().is_empty());
        assert_eq!(*store.get_projects_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_project_calls.lock().unwrap(), 0);
        assert_eq!(*store.get_functions_calls.lock().unwrap(), 2);
        assert_eq!(*store.get_function_calls.lock().unwrap(), 0);
    }
}
