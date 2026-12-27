//! Queue publisher for `v1-functions`, matching `Appwrite\Event\Message\Func` constructed in
//! `Appwrite\Platform\Tasks\ScheduleExecutions::dispatch()`.

use std::fmt;
use std::future::Future;

use serde_json::{Map, Value, json};
use utopia_queue::Publisher;

use crate::source::ScheduledExecution;

/// Error returned when enqueuing onto `v1-functions` fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueError(pub String);

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueueError {}

/// Abstract queue sink so dispatch logic is unit-testable without a broker.
pub trait ExecutionQueue: Send + Sync {
    /// Enqueues a one-shot scheduled execution onto `v1-functions`.
    fn enqueue(
        &self,
        schedule: &ScheduledExecution,
        platform: &Map<String, Value>,
    ) -> impl Future<Output = Result<(), QueueError>> + Send;
}

/// Builds the exact `Appwrite\Event\Message\Func::toArray()` JSON payload for a one-shot
/// scheduled execution.
pub fn payload(schedule: &ScheduledExecution, platform: &Map<String, Value>) -> Value {
    json!({
        "project": schedule.project.to_context_json(),
        "user": Value::Null,
        "userId": Value::Null,
        "function": Value::Null,
        "functionId": "",
        "deployment": Value::Null,
        "execution": {
            "$id": schedule.execution_id,
            "scheduleId": schedule.schedule_id,
        },
        "type": "schedule",
        "jwt": "",
        "payload": [],
        "events": [],
        "body": "",
        "path": "",
        "headers": [],
        "method": "",
        "platform": Value::Object(platform.clone()),
        "eventId": "",
    })
}

/// Production queue backed by `utopia_queue::Publisher`.
pub struct UtopiaExecutionQueue {
    queue_name: String,
    publisher: Publisher,
}

impl UtopiaExecutionQueue {
    /// Connects to a `nats://` or `redis://` queue DSN.
    pub async fn connect(dsn: &str, queue_name: impl Into<String>) -> Result<Self, String> {
        let publisher =
            Publisher::connect(dsn).await.map_err(|err| format!("Failed to connect queue publisher: {err}"))?;
        Ok(Self { queue_name: queue_name.into(), publisher })
    }
}

impl ExecutionQueue for UtopiaExecutionQueue {
    async fn enqueue(&self, schedule: &ScheduledExecution, platform: &Map<String, Value>) -> Result<(), QueueError> {
        let message = payload(schedule, platform);
        self.publisher.publish(&self.queue_name, &message).await.map(|_| ()).map_err(|err| QueueError(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::{Map, Value};

    use super::payload;
    use crate::db::ProjectRecord;
    use crate::source::ScheduledExecution;

    #[test]
    fn builds_php_and_worker_functions_compatible_payload() {
        let schedule = ScheduledExecution {
            schedule_sequence: "1".to_owned(),
            schedule_id: "sched-1".to_owned(),
            project_id: "proj-1".to_owned(),
            execution_id: "exec-1".to_owned(),
            schedule: "2026-12-20T18:00:00Z".to_owned(),
            project: Arc::new(ProjectRecord {
                id: "proj-1".to_owned(),
                sequence: "42".to_owned(),
                team_id: "team-1".to_owned(),
                team_internal_id: "7".to_owned(),
                created_at: "2026-01-01T00:00:00.000+00:00".to_owned(),
                region: "fra".to_owned(),
                database: "appwrite://database_db_fra1?namespace=_1".to_owned(),
                parent_internal_id: String::new(),
                parent_id: String::new(),
                environment_id: String::new(),
                read_permissions: vec!["team:team-1".to_owned()],
            }),
        };
        let mut platform = Map::new();
        platform.insert("apiHostname".into(), Value::String("fra.cloud.appwrite.io".into()));

        let msg = payload(&schedule, &platform);
        assert_eq!(msg["type"], "schedule");
        assert_eq!(msg["functionId"], "");
        assert_eq!(msg["path"], "");
        assert_eq!(msg["method"], "");
        assert_eq!(msg["project"]["$id"], "proj-1");
        assert_eq!(msg["project"]["$sequence"], "42");
        assert_eq!(msg["project"]["teamId"], "team-1");
        assert_eq!(msg["project"]["readPermissions"][0], "team:team-1");
        assert!(msg["project"].get("parentId").is_none());
        assert!(msg["function"].is_null());
        assert_eq!(msg["execution"]["$id"], "exec-1");
        assert_eq!(msg["execution"]["scheduleId"], "sched-1");
        assert_eq!(msg["platform"]["apiHostname"], "fra.cloud.appwrite.io");
        assert!(msg["user"].is_null());
        assert!(msg["deployment"].is_null());
    }
}
