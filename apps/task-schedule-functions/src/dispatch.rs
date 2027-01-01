//! Occurrence dispatch matching `Appwrite\Platform\Tasks\ScheduleFunctions::dispatch()`.
//!
//! Nothing here returns an error to the scheduler: each occurrence is processed independently
//! inside its own `schedule.functions.enqueue` span.

use serde_json::{Map, Value};
use time::OffsetDateTime;
use utopia_schedule::Occurrence;
use utopia_span::Failure;

use crate::queue::FunctionQueue;
use crate::source::{FunctionPolicy, ScheduledFunction};
use utopia_database::datetime::Timestamp;

/// Dispatches a batch of due function executions.
#[allow(clippy::too_many_arguments)]
pub async fn dispatch<Q: FunctionQueue, P: FunctionPolicy>(
    occurrences: Vec<Occurrence<ScheduledFunction>>,
    queue: &Q,
    policy: &P,
    platform: &Map<String, Value>,
    worker_config: &appwrite_worker::Config,
    queue_name: &str,
    now_fn: impl Fn() -> OffsetDateTime,
) {
    let batch = occurrences.len() as i64;

    for (index, occurrence) in occurrences.into_iter().enumerate() {
        let schedule = occurrence.payload;
        let span = appwrite_worker::span(worker_config, queue_name, "schedule.functions.enqueue");
        let late = (((now_fn() - occurrence.due).as_seconds_f64()) * 1000.0).round() / 1000.0;

        span.set("project.id", schedule.project.id.as_str());
        span.set("function.id", schedule.function.id.as_str());
        span.set("schedule.id", schedule.schedule_id.as_str());
        span.set("schedule.cron", schedule.schedule.as_str());
        span.set("schedule.interval", schedule.interval);
        span.set("occurrence.due", Timestamp::from(occurrence.due).format_tz());
        span.set("occurrence.late", late);
        span.set("occurrence.batch", batch);
        span.set("occurrence.index", index as i64);

        // A failed check enqueues anyway: the window is committed after
        // dispatch, so a skipped run is lost, while the worker still enforces.
        let mut failure = None;
        let eligible = match policy.should_enqueue(&schedule).await {
            Ok(eligible) => eligible,
            Err(error) => {
                failure = Some(Failure::new("Policy", error));
                true
            }
        };

        if !eligible {
            span.set("occurrence.skipped", true);
            span.finish();
            continue;
        }

        match policy.before_publish(&schedule).await {
            Ok(Some(reason)) => {
                span.set("execution.skipped", reason.as_str());
                span.finish_with(None, failure);
                continue;
            }
            Ok(None) => {}
            Err(error) => {
                span.finish_with(None, Some(Failure::new("Policy", error)));
                continue;
            }
        }

        if let Err(error) = queue.enqueue(&schedule, platform).await {
            failure = Some(Failure::new("Queue", error.to_string()));
        }

        span.finish_with(None, failure);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::Map;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::Occurrence;

    use super::dispatch;
    use crate::db::{FunctionRecord, ProjectRecord};
    use crate::queue::{FunctionQueue, QueueError};
    use crate::source::{FunctionPolicy, RESOURCE_TYPE_FUNCTION, ScheduledFunction};

    struct FakeQueue {
        fail_fn: Option<String>,
        enqueued: Mutex<Vec<String>>,
    }

    impl FunctionQueue for FakeQueue {
        async fn enqueue(
            &self,
            schedule: &ScheduledFunction,
            _platform: &Map<String, serde_json::Value>,
        ) -> Result<(), QueueError> {
            if self.fail_fn.as_deref() == Some(schedule.function.id.as_str()) {
                return Err(QueueError(format!("broker down for {}", schedule.function.id)));
            }
            self.enqueued.lock().unwrap().push(schedule.function.id.clone());
            Ok(())
        }
    }

    struct TestPolicy;

    impl FunctionPolicy for TestPolicy {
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

        async fn should_enqueue(&self, schedule: &ScheduledFunction) -> Result<bool, String> {
            match schedule.function.id.as_str() {
                "fn-skip" => Ok(false),
                "fn-check-err" => Err("transient db failure".to_owned()),
                _ => Ok(true),
            }
        }

        async fn before_publish(&self, schedule: &ScheduledFunction) -> Result<Option<String>, String> {
            match schedule.function.id.as_str() {
                "fn-gated" => Ok(Some("executions_per_hour".to_owned())),
                "fn-gate-err" => Err("gate db failure".to_owned()),
                _ => Ok(None),
            }
        }
    }

    fn worker_config() -> appwrite_worker::Config {
        appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "fra")])]).unwrap()
    }

    fn occ(id: &str, fn_id: &str) -> Occurrence<ScheduledFunction> {
        Occurrence {
            id: id.to_owned(),
            version: String::new(),
            due: datetime!(2026-12-19 10:00:00 UTC),
            payload: ScheduledFunction {
                schedule_sequence: id.to_owned(),
                schedule_id: format!("sched-{id}"),
                project_id: "proj-1".to_owned(),
                resource_id: fn_id.to_owned(),
                resource_type: RESOURCE_TYPE_FUNCTION.to_owned(),
                schedule: "* * * * *".to_owned(),
                interval: 0,
                project: ProjectRecord {
                    id: "proj-1".to_owned(),
                    sequence: "1".to_owned(),
                    ..ProjectRecord::default()
                },
                function: FunctionRecord {
                    id: fn_id.to_owned(),
                    sequence: "2".to_owned(),
                    ..FunctionRecord::default()
                },
            },
        }
    }

    #[tokio::test]
    async fn handles_policy_skips_fail_open_checks_gates_and_queue_errors() {
        let queue = FakeQueue { fail_fn: Some("fn-broker-err".to_owned()), enqueued: Mutex::new(Vec::new()) };
        let platform = Map::new();
        let now = datetime!(2026-12-19 10:00:01 UTC);

        dispatch(
            vec![
                occ("1", "fn-skip"),
                occ("2", "fn-check-err"),
                occ("3", "fn-gated"),
                occ("4", "fn-gate-err"),
                occ("5", "fn-broker-err"),
                occ("6", "fn-ok"),
            ],
            &queue,
            &TestPolicy,
            &platform,
            &worker_config(),
            "v1-functions",
            || now,
        )
        .await;

        // `fn-check-err` failed should_enqueue and still enqueued (fail-open); `fn-ok` enqueued;
        // `fn-skip`, `fn-gated`, `fn-gate-err`, and `fn-broker-err` were not enqueued.
        assert_eq!(queue.enqueued.lock().unwrap().as_slice(), &["fn-check-err".to_owned(), "fn-ok".to_owned()]);
    }
}
