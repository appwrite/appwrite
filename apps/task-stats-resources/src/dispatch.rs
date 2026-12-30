//! Occurrence dispatch matching `Appwrite\Platform\Tasks\StatsResources::dispatch()`.
//!
//! Nothing here returns an error to the scheduler: a failure costs one occurrence, never the
//! scheduler loop.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utopia_schedule::Occurrence;
use utopia_span::{Failure, Level};

use crate::concurrency::{self, SampleOutcome, UsageStore};
use crate::queue::StatsQueue;
use crate::source::ScheduleItem;

/// Dispatches a batch of due occurrences:
/// 1. Checks ClickHouse usage schema readiness (when enabled via `UsageStore::is_ready()`).
/// 2. Checks advisory queue backpressure (`pending >= batch` skips the round with a
///    `schedule.stats.backpressure` span; a probe failure logs a warning and continues).
/// 3. For each occurrence, records a `schedule.stats.enqueue` span and either samples realtime
///    concurrency directly (`ScheduleItem::Concurrency`) or enqueues the project onto
///    `v1-stats-resources` (`ScheduleItem::Project`).
pub async fn dispatch<Q: StatsQueue, U: UsageStore>(
    occurrences: Vec<Occurrence<ScheduleItem>>,
    queue: &Q,
    usage_store: &U,
    worker_config: &appwrite_worker::Config,
    queue_name: &str,
    schedule_interval: u64,
    now_fn: impl Fn() -> OffsetDateTime,
) {
    if occurrences.is_empty() {
        return;
    }

    let batch = occurrences.len() as u64;

    if !usage_store.is_ready().await {
        let span = appwrite_worker::span(worker_config, queue_name, "schedule.stats.not_ready");
        span.set("occurrence.batch", batch as i64);
        span.set("warning.message", format!("usage schema is not ready, skipping {batch} occurrences"));
        span.finish_with(Some(Level::Warn), None);
        return;
    }

    // Advisory backpressure check matching `StatsResources::dispatch()`.
    match queue.pending().await {
        Ok(pending) if pending >= batch => {
            let span = appwrite_worker::span(worker_config, queue_name, "schedule.stats.backpressure");
            span.set("queue.pending", pending as i64);
            span.set("occurrence.batch", batch as i64);
            span.finish();
            return;
        }
        Ok(_) => {}
        Err(err) => {
            let span = appwrite_worker::span(worker_config, queue_name, "schedule.stats.backpressure");
            span.set("occurrence.batch", batch as i64);
            span.set("warning.message", format!("could not read queue size: {err}"));
            span.finish_with(Some(Level::Warn), None);
        }
    }

    for (index, occurrence) in occurrences.into_iter().enumerate() {
        let span = appwrite_worker::span(worker_config, queue_name, "schedule.stats.enqueue");
        let now = now_fn();
        let due_str = occurrence.due.format(&Rfc3339).unwrap_or_else(|_| occurrence.due.unix_timestamp().to_string());
        let late_secs = ((now - occurrence.due).as_seconds_f64() * 1000.0).round() / 1000.0;

        span.set("occurrence.due", due_str);
        span.set("occurrence.late", late_secs);
        span.set("occurrence.batch", batch as i64);
        span.set("occurrence.index", index as i64);

        let mut level = None;
        let failure = match occurrence.payload {
            ScheduleItem::Concurrency => {
                match concurrency::sample(usage_store, now, schedule_interval, concurrency::MAX_ROWS).await {
                    Ok(SampleOutcome::Written(written)) => {
                        // A run that writes nothing looks like any other without this.
                        span.set("concurrency.samples", written as i64);
                        None
                    }
                    Ok(SampleOutcome::TruncatedBucket) => {
                        span.set(
                            "warning.message",
                            format!(
                                "realtime concurrency bucket exceeded {} tenants; skipped without advancing",
                                concurrency::MAX_ROWS
                            ),
                        );
                        level = Some(Level::Warn);
                        None
                    }
                    Err(err) => Some(Failure::new("Concurrency", err)),
                }
            }
            ScheduleItem::Project(project_id) => {
                span.set("project.id", project_id.as_str());
                queue.enqueue(&project_id).await.err().map(|err| Failure::new("Queue", err.to_string()))
            }
        };

        span.finish_with(level, failure);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use time::OffsetDateTime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::Occurrence;

    use super::dispatch;
    use crate::concurrency::{DeltaRow, GaugeSample, UsageStore};
    use crate::queue::{QueueError, StatsQueue};
    use crate::source::ScheduleItem;

    struct FakeQueue {
        pending: Result<u64, String>,
        fail_project: Option<String>,
        enqueued: Mutex<Vec<String>>,
    }

    impl FakeQueue {
        fn new(pending: Result<u64, String>) -> Self {
            Self { pending, fail_project: None, enqueued: Mutex::new(Vec::new()) }
        }

        fn failing(mut self, project_id: &str) -> Self {
            self.fail_project = Some(project_id.to_owned());
            self
        }

        fn take_enqueued(&self) -> Vec<String> {
            self.enqueued.lock().unwrap().clone()
        }
    }

    impl StatsQueue for FakeQueue {
        async fn pending(&self) -> Result<u64, QueueError> {
            self.pending.clone().map_err(QueueError)
        }

        async fn enqueue(&self, project_id: &str) -> Result<(), QueueError> {
            if self.fail_project.as_deref() == Some(project_id) {
                return Err(QueueError(format!("boom on {project_id}")));
            }
            self.enqueued.lock().unwrap().push(project_id.to_owned());
            Ok(())
        }
    }

    struct FakeUsage {
        ready: bool,
        calls: Mutex<usize>,
        fail: bool,
    }

    impl FakeUsage {
        fn ok() -> Self {
            Self { ready: true, calls: Mutex::new(0), fail: false }
        }

        fn not_ready() -> Self {
            Self { ready: false, calls: Mutex::new(0), fail: false }
        }

        fn failing() -> Self {
            Self { ready: true, calls: Mutex::new(0), fail: true }
        }

        fn calls(&self) -> usize {
            *self.calls.lock().unwrap()
        }
    }

    impl UsageStore for FakeUsage {
        async fn is_ready(&self) -> bool {
            self.ready
        }

        async fn last_sample_at(&self, _floor: i64) -> Result<Option<i64>, String> {
            *self.calls.lock().unwrap() += 1;
            if self.fail {
                return Err("clickhouse down".to_owned());
            }
            Ok(None)
        }

        async fn read_deltas_page(&self, _from: i64, _to: i64, _limit: usize) -> Result<Vec<DeltaRow>, String> {
            Ok(Vec::new())
        }

        async fn write_gauges(&self, _samples: &[GaugeSample]) -> Result<(), String> {
            Ok(())
        }
    }

    fn worker_config() -> appwrite_worker::Config {
        appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "default")])]).unwrap()
    }

    fn occ(id: &str, payload: ScheduleItem, due_secs: i64) -> Occurrence<ScheduleItem> {
        Occurrence {
            id: id.to_owned(),
            version: String::new(),
            due: OffsetDateTime::from_unix_timestamp(due_secs).unwrap(),
            payload,
        }
    }

    #[tokio::test]
    async fn skips_round_when_usage_schema_is_not_ready() {
        let queue = FakeQueue::new(Ok(0));
        let usage = FakeUsage::not_ready();
        let now = OffsetDateTime::from_unix_timestamp(1_700_000_100).unwrap();

        dispatch(
            vec![occ("proj-a", ScheduleItem::Project("proj-a".to_owned()), 1_700_000_000)],
            &queue,
            &usage,
            &worker_config(),
            "v1-stats-resources",
            3600,
            || now,
        )
        .await;

        assert!(queue.take_enqueued().is_empty());
        assert_eq!(usage.calls(), 0);
    }

    #[tokio::test]
    async fn skips_round_when_queue_pending_meets_or_exceeds_batch() {
        let queue = FakeQueue::new(Ok(2));
        let usage = FakeUsage::ok();
        let now = OffsetDateTime::from_unix_timestamp(1_700_000_100).unwrap();

        dispatch(
            vec![
                occ("concurrency", ScheduleItem::Concurrency, 1_700_000_000),
                occ("proj-a", ScheduleItem::Project("proj-a".to_owned()), 1_700_000_000),
            ],
            &queue,
            &usage,
            &worker_config(),
            "v1-stats-resources",
            3600,
            || now,
        )
        .await;

        assert!(queue.take_enqueued().is_empty());
        assert_eq!(usage.calls(), 0);
    }

    #[tokio::test]
    async fn proceeds_when_queue_probe_fails_and_isolates_per_occurrence_errors() {
        let queue = FakeQueue::new(Err("nats timeout".to_owned())).failing("proj-bad");
        let usage = FakeUsage::failing();
        let now = OffsetDateTime::from_unix_timestamp(1_700_000_100).unwrap();

        dispatch(
            vec![
                occ("concurrency", ScheduleItem::Concurrency, 1_700_000_000),
                occ("proj-bad", ScheduleItem::Project("proj-bad".to_owned()), 1_700_000_000),
                occ("proj-ok", ScheduleItem::Project("proj-ok".to_owned()), 1_700_000_000),
                occ("console", ScheduleItem::Project("console".to_owned()), 1_700_000_000),
            ],
            &queue,
            &usage,
            &worker_config(),
            "v1-stats-resources",
            3600,
            || now,
        )
        .await;

        assert_eq!(usage.calls(), 1);
        assert_eq!(queue.take_enqueued(), vec!["proj-ok".to_owned(), "console".to_owned()]);
    }
}
