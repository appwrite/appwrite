//! Occurrence dispatch matching `Appwrite\Platform\Tasks\ScheduleMessages::dispatch()`.
//!
//! Nothing here returns an error to the scheduler: each occurrence is processed independently
//! inside its own `schedule.messages.enqueue` span.

use std::ops::ControlFlow;

use time::OffsetDateTime;
use utopia_database::datetime::Timestamp;
use utopia_schedule::Occurrence;
use utopia_span::Failure;

use crate::db::MessageScheduleStore;
use crate::queue::MessageQueue;
use crate::source::{MessagePolicy, ScheduledMessage};

/// Dispatches a batch of due messages.
///
/// A schedule is deleted only once its message is queued. Unlike PHP, access is recorded last and
/// a failure there is only reported: PHP records it first, so a failed write kept the message from
/// being sent.
pub async fn dispatch<Q: MessageQueue, P: MessagePolicy, S: MessageScheduleStore>(
    occurrences: Vec<Occurrence<ScheduledMessage>>,
    queue: &Q,
    policy: &P,
    store: &S,
    worker_config: &appwrite_worker::Config,
    queue_name: &str,
    now_fn: impl Fn() -> OffsetDateTime,
) {
    let batch = occurrences.len() as i64;

    for (index, occurrence) in occurrences.into_iter().enumerate() {
        let schedule = occurrence.payload;
        let span = appwrite_worker::span(worker_config, queue_name, "schedule.messages.enqueue");
        let now = now_fn();
        let late = (((now - occurrence.due).as_seconds_f64()) * 1000.0).round() / 1000.0;

        span.set("project.id", schedule.project.id.as_str());
        span.set("schedule.id", schedule.schedule_id.as_str());
        span.set("message.id", schedule.resource_id.as_str());
        span.set("occurrence.due", Timestamp::from(occurrence.due).format_tz());
        span.set("occurrence.late", late);
        span.set("occurrence.batch", batch);
        span.set("occurrence.index", index as i64);

        // The schedule can outlive the project snapshot used to register it.
        let access_project = match policy.before_publish(&schedule).await {
            Ok(ControlFlow::Continue(project)) => project,
            Ok(ControlFlow::Break(reason)) => {
                span.set("message.skipped", reason);
                span.finish();
                continue;
            }
            Err(error) => {
                span.finish_with(None, Some(Failure::new("Policy", error)));
                continue;
            }
        };

        let recorded = policy.record_access(&access_project, now).await;
        if let Err(error) = queue.enqueue(&schedule).await {
            span.finish_with(None, Some(Failure::new("Queue", error.to_string())));
            continue;
        }

        let deleted = store.delete_schedule(&schedule.schedule_id).await;
        let failure = match (deleted, recorded) {
            (Err(error), _) => Some(Failure::new("Database", error)),
            (Ok(()), Err(error)) => Some(Failure::new("Access", error)),
            (Ok(()), Ok(())) => None,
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
    use crate::db::{MessageRecord, MessageScheduleStore, ProjectRecord, ScheduleRow};
    use crate::queue::{MessageQueue, QueueError};
    use crate::source::{MessagePolicy, RESOURCE_TYPE_MESSAGE, ScheduledMessage};

    /// Records every call in order, failing those named in `fails`.
    #[derive(Default)]
    struct Fake {
        fails: Vec<&'static str>,
        calls: Mutex<Vec<String>>,
    }

    impl Fake {
        fn call(&self, call: String) -> Result<(), String> {
            let failed = self.fails.contains(&call.as_str());
            self.calls.lock().unwrap().push(call);
            if failed { Err("down".to_owned()) } else { Ok(()) }
        }
    }

    impl MessageQueue for Fake {
        async fn enqueue(&self, schedule: &ScheduledMessage) -> Result<(), QueueError> {
            self.call(format!("enqueue {}", schedule.resource_id)).map_err(QueueError)
        }
    }

    impl MessagePolicy for Fake {
        async fn is_resource_blocked(&self, _: &ProjectRecord, _: &str, _: &str) -> Result<bool, String> {
            Ok(false)
        }

        async fn record_access(&self, project: &ProjectRecord, _: OffsetDateTime) -> Result<(), String> {
            self.call(format!("access {}", project.id))
        }
    }

    impl MessageScheduleStore for Fake {
        async fn list_active(&self, _: &str) -> Result<Vec<ScheduleRow>, String> {
            Ok(Vec::new())
        }

        async fn list_since(&self, _: &str, _: OffsetDateTime) -> Result<Vec<ScheduleRow>, String> {
            Ok(Vec::new())
        }

        async fn get_project(&self, _: &str) -> Result<Option<ProjectRecord>, String> {
            Ok(None)
        }

        async fn get_message(&self, _: &ProjectRecord, _: &str) -> Result<Option<MessageRecord>, String> {
            Ok(None)
        }

        async fn delete_schedule(&self, schedule_id: &str) -> Result<(), String> {
            self.call(format!("delete {schedule_id}"))
        }
    }

    fn occurrence(id: &str) -> Occurrence<ScheduledMessage> {
        Occurrence {
            id: id.to_owned(),
            version: String::new(),
            due: datetime!(2026-12-19 10:00:00 UTC),
            payload: ScheduledMessage {
                schedule_sequence: id.to_owned(),
                schedule_id: format!("sched-{id}"),
                project_id: format!("proj-{id}"),
                resource_id: format!("msg-{id}"),
                resource_type: RESOURCE_TYPE_MESSAGE.to_owned(),
                schedule: "2026-12-19T10:00:00.000+00:00".to_owned(),
                project: ProjectRecord { id: format!("proj-{id}"), ..ProjectRecord::default() },
                message: MessageRecord { id: format!("msg-{id}") },
            },
        }
    }

    #[tokio::test]
    async fn keeps_an_unqueued_schedule_and_carries_on_past_failures() {
        let fake = Fake { fails: vec!["enqueue msg-1", "delete sched-2", "access proj-3"], ..Fake::default() };
        let config = appwrite_worker::Config::load(&[&Environment::from_iter([("_APP_REGION", "fra")])]).unwrap();

        dispatch(
            vec![occurrence("1"), occurrence("2"), occurrence("3"), occurrence("4")],
            &fake,
            &fake,
            &fake,
            &config,
            "v1-messaging",
            || datetime!(2026-12-19 10:00:01 UTC),
        )
        .await;

        assert_eq!(
            fake.calls.lock().unwrap().as_slice(),
            [
                "access proj-1",
                "enqueue msg-1",
                "access proj-2",
                "enqueue msg-2",
                "delete sched-2",
                "access proj-3",
                "enqueue msg-3",
                "delete sched-3",
                "access proj-4",
                "enqueue msg-4",
                "delete sched-4",
            ]
        );
    }
}
