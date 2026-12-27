//! Occurrence dispatch matching `Appwrite\Platform\Tasks\ScheduleExecutions::dispatch()`.
//!
//! Nothing here returns an error to the scheduler: each occurrence is processed independently
//! inside its own `schedule.executions.enqueue` span.

use serde_json::{Map, Value};
use time::OffsetDateTime;
use utopia_schedule::Occurrence;
use utopia_span::Failure;

use crate::queue::ExecutionQueue;
use crate::source::{ExecutionPolicy, ScheduledExecution};
use utopia_database::datetime::Timestamp;

/// Dispatches a batch of due one-shot scheduled executions.
#[allow(clippy::too_many_arguments)]
pub async fn dispatch<Q: ExecutionQueue, P: ExecutionPolicy>(
    occurrences: Vec<Occurrence<ScheduledExecution>>,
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
        let span = appwrite_worker::span(worker_config, queue_name, "schedule.executions.enqueue");
        let late = (((now_fn() - occurrence.due).as_seconds_f64()) * 1000.0).round() / 1000.0;

        span.set("project.id", schedule.project.id.as_str());
        span.set("schedule.id", schedule.schedule_id.as_str());
        span.set("execution.id", schedule.execution_id.as_str());
        // Matches PHP `$schedule['resource']->getAttribute('resourceId', '')`, which is always
        // empty because `Source\Executions::resource()` builds `new Document(['$id' => $resourceId])`.
        span.set("function.id", "");
        span.set("occurrence.due", Timestamp::from(occurrence.due).format_tz());
        span.set("occurrence.late", late);
        span.set("occurrence.batch", batch);
        span.set("occurrence.index", index as i64);

        match policy.before_publish(&schedule).await {
            Ok(Some(reason)) => {
                span.set("execution.skipped", reason.as_str());
                span.finish();
                continue;
            }
            Ok(None) => {}
            Err(error) => {
                span.finish_with(None, Some(Failure::new("Policy", error)));
                continue;
            }
        }

        let failure = queue.enqueue(&schedule, platform).await.err().map(|e| Failure::new("Queue", e.to_string()));
        span.finish_with(None, failure);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::Map;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::Occurrence;

    use super::dispatch;
    use crate::db::ProjectRecord;
    use crate::queue::{ExecutionQueue, QueueError};
    use crate::source::{ExecutionPolicy, ScheduledExecution};

    struct FakeQueue {
        fail_exec: Option<String>,
        enqueued: Mutex<Vec<String>>,
    }

    impl ExecutionQueue for FakeQueue {
        async fn enqueue(
            &self,
            schedule: &ScheduledExecution,
            _platform: &Map<String, serde_json::Value>,
        ) -> Result<(), QueueError> {
            if self.fail_exec.as_deref() == Some(schedule.execution_id.as_str()) {
                return Err(QueueError(format!("broker down for {}", schedule.execution_id)));
            }
            self.enqueued.lock().unwrap().push(schedule.execution_id.clone());
            Ok(())
        }
    }

    struct TestPolicy;

    impl ExecutionPolicy for TestPolicy {
        async fn is_resource_blocked(
            &self,
            _project: &ProjectRecord,
            _resource_type: &str,
            _resource_id: &str,
        ) -> Result<bool, String> {
            Ok(false)
        }

        async fn before_publish(&self, schedule: &ScheduledExecution) -> Result<Option<String>, String> {
            match schedule.execution_id.as_str() {
                "exec-gated" => Ok(Some("executions_per_hour".to_owned())),
                "exec-gate-err" => Err("gate db failure".to_owned()),
                _ => Ok(None),
            }
        }
    }

    fn worker_config() -> appwrite_worker::Config {
        appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "fra")])]).unwrap()
    }

    fn occ(id: &str, exec_id: &str) -> Occurrence<ScheduledExecution> {
        Occurrence {
            id: id.to_owned(),
            version: String::new(),
            due: datetime!(2026-12-20 18:00:00 UTC),
            payload: ScheduledExecution {
                schedule_sequence: id.to_owned(),
                schedule_id: format!("sched-{id}"),
                project_id: "proj-1".to_owned(),
                execution_id: exec_id.to_owned(),
                schedule: "2026-12-20T18:00:00Z".to_owned(),
                project: Arc::new(ProjectRecord {
                    id: "proj-1".to_owned(),
                    sequence: "1".to_owned(),
                    ..ProjectRecord::default()
                }),
            },
        }
    }

    #[tokio::test]
    async fn handles_policy_skips_policy_errors_and_queue_errors() {
        let queue = FakeQueue { fail_exec: Some("exec-broker-err".to_owned()), enqueued: Mutex::new(Vec::new()) };
        let platform = Map::new();
        let now = datetime!(2026-12-20 18:00:01 UTC);

        dispatch(
            vec![occ("1", "exec-gated"), occ("2", "exec-gate-err"), occ("3", "exec-broker-err"), occ("4", "exec-ok")],
            &queue,
            &TestPolicy,
            &platform,
            &worker_config(),
            "v1-functions",
            || now,
        )
        .await;

        assert_eq!(queue.enqueued.lock().unwrap().as_slice(), &["exec-ok".to_owned()]);
    }
}
