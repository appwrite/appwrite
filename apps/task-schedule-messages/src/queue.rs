//! Queue publisher for `v1-messaging`, matching `Appwrite\Event\Publisher\Messaging` +
//! `Appwrite\Event\Message\Messaging`.

use std::fmt;
use std::future::Future;

use serde_json::{Value, json};
use utopia_queue::Publisher;

use crate::source::ScheduledMessage;

/// Matches `MESSAGE_SEND_TYPE_EXTERNAL` in `app/init/constants.php`.
const SEND_TYPE_EXTERNAL: &str = "external";

/// Error returned when publishing a scheduled message fails.
#[derive(Debug, Clone)]
pub struct QueueError(pub String);

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueueError {}

/// Abstract queue sink so dispatch logic is unit-testable without a broker.
pub trait MessageQueue: Send + Sync {
    /// Enqueues a scheduled message onto `v1-messaging`.
    fn enqueue(&self, schedule: &ScheduledMessage) -> impl Future<Output = Result<(), QueueError>> + Send;
}

/// Builds the exact `Appwrite\Event\Message\Messaging::toArray()` JSON payload for a scheduled message.
pub fn payload(schedule: &ScheduledMessage) -> Value {
    json!({
        "type": SEND_TYPE_EXTERNAL,
        "project": schedule.project.to_context_json(),
        "messageId": schedule.resource_id,
        "message": Value::Null,
        "recipients": Value::Null,
        "providerType": Value::Null,
    })
}

/// Production queue backed by `utopia_queue::Publisher`.
pub struct UtopiaMessageQueue {
    queue_name: String,
    publisher: Publisher,
}

impl UtopiaMessageQueue {
    /// Connects to a `nats://` or `redis://` queue DSN.
    pub async fn connect(dsn: &str, queue_name: impl Into<String>) -> Result<Self, String> {
        let publisher =
            Publisher::connect(dsn).await.map_err(|err| format!("Failed to connect queue publisher: {err}"))?;
        Ok(Self { queue_name: queue_name.into(), publisher })
    }
}

impl MessageQueue for UtopiaMessageQueue {
    async fn enqueue(&self, schedule: &ScheduledMessage) -> Result<(), QueueError> {
        let message = payload(schedule);
        self.publisher.publish(&self.queue_name, &message).await.map(|_| ()).map_err(|err| QueueError(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::payload;
    use crate::db::{MessageRecord, ProjectRecord};
    use crate::source::{RESOURCE_TYPE_MESSAGE, ScheduledMessage};

    #[test]
    fn builds_the_payload_php_publishes() {
        let schedule = ScheduledMessage {
            schedule_sequence: "1".to_owned(),
            schedule_id: "sched-1".to_owned(),
            project_id: "proj-1".to_owned(),
            resource_id: "msg-1".to_owned(),
            resource_type: RESOURCE_TYPE_MESSAGE.to_owned(),
            schedule: "2026-12-20T18:00:00.000+00:00".to_owned(),
            project: ProjectRecord {
                id: "proj-1".to_owned(),
                sequence: "42".to_owned(),
                team_id: "team-1".to_owned(),
                database: "database_db_fra1".to_owned(),
                read_permissions: vec!["team:team-1".to_owned()],
                accessed_at: "2026-12-20T00:00:00.000+00:00".to_owned(),
                ..ProjectRecord::default()
            },
            message: MessageRecord { id: "msg-1".to_owned() },
        };

        assert_eq!(
            payload(&schedule),
            json!({
                "type": "external",
                "project": {
                    "$id": "proj-1",
                    "$sequence": "42",
                    "teamId": "team-1",
                    "database": "database_db_fra1",
                    "readPermissions": ["team:team-1"],
                },
                "messageId": "msg-1",
                "message": null,
                "recipients": null,
                "providerType": null,
            })
        );
    }
}
