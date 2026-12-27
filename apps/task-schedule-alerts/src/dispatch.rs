//! Occurrence dispatch matching `Appwrite\Platform\Tasks\ScheduleAlerts::dispatch()`.
//!
//! Nothing here returns an error to the scheduler: a failed enqueue costs a monitor one evaluation
//! and re-arms an escalation step 10 seconds later (`Escalations::retry()`).

use time::OffsetDateTime;
use utopia_schedule::Occurrence;
use utopia_span::Failure;

use crate::db::ScheduleStore;
use crate::queue::AlertQueue;
use crate::source::AlertPayload;
use utopia_database::datetime::Timestamp;

/// Dispatches a batch of due monitor evaluations and escalation timers.
pub async fn dispatch<Q: AlertQueue, S: ScheduleStore>(
    occurrences: Vec<Occurrence<AlertPayload>>,
    queue: &Q,
    store: &S,
    region: &str,
    worker_config: &appwrite_worker::Config,
    queue_name: &str,
    now_fn: impl Fn() -> OffsetDateTime,
) {
    for occurrence in occurrences {
        let span = appwrite_worker::span(worker_config, queue_name, "schedule.alerts.enqueue");
        span.set("monitor.id", occurrence.payload.monitor_id.as_str());
        span.set("alert.id", occurrence.payload.alert_id.as_str());
        span.set("project.id", occurrence.payload.project_id.as_str());
        span.set("occurrence.due", Timestamp::from(occurrence.due).format_tz());

        let failure = match queue.enqueue(&occurrence.payload).await {
            Ok(()) => None,
            Err(error) => {
                // A monitor is evaluated again on its next interval, but an escalation step
                // fires once: one that was not enqueued is armed to fire again.
                if !occurrence.payload.alert_id.is_empty() {
                    let _ = store.retry_escalation(region, &occurrence.payload.alert_id, now_fn()).await;
                }
                Some(Failure::new("Queue", error.to_string()))
            }
        };

        span.finish_with(None, failure);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use time::OffsetDateTime;
    use time::macros::datetime;
    use utopia_config::{Config as _, Environment};
    use utopia_schedule::Occurrence;

    use super::dispatch;
    use crate::db::{ScheduleRow, ScheduleStore};
    use crate::queue::{AlertQueue, QueueError};
    use crate::source::AlertPayload;

    struct FakeQueue {
        fail_alert: Option<String>,
        fail_monitor: Option<String>,
        enqueued: Mutex<Vec<AlertPayload>>,
    }

    impl AlertQueue for FakeQueue {
        async fn enqueue(&self, payload: &AlertPayload) -> Result<(), QueueError> {
            if self.fail_alert.as_deref() == Some(payload.alert_id.as_str()) && !payload.alert_id.is_empty() {
                return Err(QueueError(format!("broker down for alert {}", payload.alert_id)));
            }
            if self.fail_monitor.as_deref() == Some(payload.monitor_id.as_str()) && !payload.monitor_id.is_empty() {
                return Err(QueueError(format!("broker down for monitor {}", payload.monitor_id)));
            }
            self.enqueued.lock().unwrap().push(payload.clone());
            Ok(())
        }
    }

    struct FakeStore {
        fail_retry: bool,
        retried: Mutex<Vec<(String, String, OffsetDateTime)>>,
    }

    impl ScheduleStore for FakeStore {
        async fn list_active(&self, _region: &str, _resource_type: &str) -> Result<Vec<ScheduleRow>, String> {
            Ok(Vec::new())
        }

        async fn list_since(
            &self,
            _region: &str,
            _resource_type: &str,
            _since: OffsetDateTime,
        ) -> Result<Vec<ScheduleRow>, String> {
            Ok(Vec::new())
        }

        async fn retry_escalation(&self, region: &str, alert_id: &str, now: OffsetDateTime) -> Result<(), String> {
            self.retried.lock().unwrap().push((region.to_owned(), alert_id.to_owned(), now));
            if self.fail_retry {
                return Err("db down".to_owned());
            }
            Ok(())
        }
    }

    fn worker_config() -> appwrite_worker::Config {
        appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "fra")])]).unwrap()
    }

    fn occ(id: &str, payload: AlertPayload) -> Occurrence<AlertPayload> {
        Occurrence { id: id.to_owned(), version: String::new(), due: datetime!(2026-12-17 15:00:00 UTC), payload }
    }

    #[tokio::test]
    async fn retries_failed_escalation_without_blocking_subsequent_occurrences() {
        let queue = FakeQueue {
            fail_alert: Some("alert-fail".to_owned()),
            fail_monitor: Some("mon-fail".to_owned()),
            enqueued: Mutex::new(Vec::new()),
        };
        let store = FakeStore { fail_retry: true, retried: Mutex::new(Vec::new()) };
        let now = datetime!(2026-12-17 15:00:01 UTC);

        dispatch(
            vec![
                occ(
                    "1",
                    AlertPayload {
                        monitor_id: "mon-fail".to_owned(),
                        alert_id: String::new(),
                        project_id: "p1".to_owned(),
                        project_sequence: "1".to_owned(),
                    },
                ),
                occ(
                    "2",
                    AlertPayload {
                        monitor_id: String::new(),
                        alert_id: "alert-fail".to_owned(),
                        project_id: "p1".to_owned(),
                        project_sequence: "1".to_owned(),
                    },
                ),
                occ(
                    "3",
                    AlertPayload {
                        monitor_id: "mon-ok".to_owned(),
                        alert_id: String::new(),
                        project_id: "p2".to_owned(),
                        project_sequence: "2".to_owned(),
                    },
                ),
            ],
            &queue,
            &store,
            "fra",
            &worker_config(),
            "v1-alerts",
            || now,
        )
        .await;

        let enqueued = queue.enqueued.lock().unwrap();
        assert_eq!(enqueued.len(), 1);
        assert_eq!(enqueued[0].monitor_id, "mon-ok");

        // Only the failed escalation triggered retry_escalation, not the failed monitor.
        let retried = store.retried.lock().unwrap();
        assert_eq!(retried.as_slice(), &[("fra".to_owned(), "alert-fail".to_owned(), now)]);
    }
}
