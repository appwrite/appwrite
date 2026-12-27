//! Queue publisher for `v1-functions`, matching `Appwrite\Event\Publisher\Func` +
//! `Appwrite\Event\Message\Func`.

use std::fmt;
use std::future::Future;

use serde_json::{Map, Value, json};
use utopia_queue::Publisher;

use crate::source::ScheduledFunction;

/// Error returned when publishing a function execution message fails.
#[derive(Debug, Clone)]
pub struct QueueError(pub String);

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueueError {}

/// Abstract queue sink so dispatch logic is unit-testable without a broker.
pub trait FunctionQueue: Send + Sync {
    /// Enqueues a scheduled function execution onto `v1-functions`.
    fn enqueue(
        &self,
        schedule: &ScheduledFunction,
        platform: &Map<String, Value>,
    ) -> impl Future<Output = Result<(), QueueError>> + Send;
}

/// Builds the exact `Appwrite\Event\Message\Func::toArray()` JSON payload for a scheduled run.
pub fn payload(schedule: &ScheduledFunction, platform: &Map<String, Value>) -> Value {
    json!({
        "project": schedule.project.to_context_json(),
        "user": Value::Null,
        "userId": Value::Null,
        "function": schedule.function.to_json(),
        "functionId": Value::Null,
        "deployment": Value::Null,
        "execution": Value::Null,
        "type": "schedule",
        "jwt": "",
        "payload": [],
        "events": [],
        "body": "",
        "path": "/",
        "headers": [],
        "method": "POST",
        "platform": Value::Object(platform.clone()),
        "eventId": "",
    })
}

/// Production queue backed by `utopia_queue::Publisher`.
pub struct UtopiaFunctionQueue {
    queue_name: String,
    publisher: Publisher,
}

impl UtopiaFunctionQueue {
    /// Connects to a `nats://` or `redis://` queue DSN.
    pub async fn connect(dsn: &str, queue_name: impl Into<String>) -> Result<Self, String> {
        let publisher =
            Publisher::connect(dsn).await.map_err(|err| format!("Failed to connect queue publisher: {err}"))?;
        Ok(Self { queue_name: queue_name.into(), publisher })
    }
}

impl FunctionQueue for UtopiaFunctionQueue {
    async fn enqueue(&self, schedule: &ScheduledFunction, platform: &Map<String, Value>) -> Result<(), QueueError> {
        let message = payload(schedule, platform);
        self.publisher.publish(&self.queue_name, &message).await.map(|_| ()).map_err(|err| QueueError(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value};

    use super::payload;
    use crate::db::{FunctionRecord, ProjectRecord};
    use crate::source::{RESOURCE_TYPE_FUNCTION, ScheduledFunction};

    #[test]
    fn builds_php_and_worker_functions_compatible_payload() {
        let schedule = ScheduledFunction {
            schedule_sequence: "1".to_owned(),
            schedule_id: "sched-1".to_owned(),
            project_id: "proj-1".to_owned(),
            resource_id: "fn-1".to_owned(),
            resource_type: RESOURCE_TYPE_FUNCTION.to_owned(),
            schedule: "*/5 * * * *".to_owned(),
            interval: 0,
            project: ProjectRecord {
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
            },
            function: FunctionRecord {
                id: "fn-1".to_owned(),
                sequence: "99".to_owned(),
                name: "Nightly".to_owned(),
                deployment_id: "dep-1".to_owned(),
                runtime: "node-22".to_owned(),
                version: "v5".to_owned(),
                timeout: 30,
                logging: true,
                runtime_specification: "s-0.5vcpu-512mb".to_owned(),
                scopes: vec!["users.read".to_owned()],
            },
        };
        let mut platform = Map::new();
        platform.insert("apiHostname".into(), Value::String("fra.cloud.appwrite.io".into()));

        let msg = payload(&schedule, &platform);
        assert_eq!(msg["type"], "schedule");
        assert_eq!(msg["method"], "POST");
        assert_eq!(msg["path"], "/");
        assert_eq!(msg["project"]["$id"], "proj-1");
        assert_eq!(msg["project"]["$sequence"], "42");
        assert_eq!(msg["project"]["teamId"], "team-1");
        assert_eq!(msg["project"]["readPermissions"][0], "team:team-1");
        assert!(msg["project"].get("parentId").is_none());
        assert_eq!(msg["function"]["$id"], "fn-1");
        assert_eq!(msg["function"]["$sequence"], "99");
        assert_eq!(msg["function"]["timeout"], 30);
        assert_eq!(msg["function"]["scopes"][0], "users.read");
        assert_eq!(msg["platform"]["apiHostname"], "fra.cloud.appwrite.io");
        assert!(msg["user"].is_null());
        assert!(msg["deployment"].is_null());
        assert!(msg["execution"].is_null());
    }
}
