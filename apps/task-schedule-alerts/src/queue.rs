//! Queue publisher for `v1-alerts`, matching `Appwrite\Event\Publisher\Alert` +
//! `Appwrite\Event\Message\Alert`.

use std::fmt;
use std::future::Future;

use serde_json::{Map, Value, json};
use utopia_queue::Publisher;

use crate::source::AlertPayload;

/// Error returned when publishing an alert message fails.
#[derive(Debug, Clone)]
pub struct QueueError(pub String);

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueueError {}

/// Abstract queue sink so dispatch logic is unit-testable without a broker.
pub trait AlertQueue: Send + Sync {
    /// Enqueues a monitor evaluation or escalation step onto `v1-alerts`.
    fn enqueue(&self, payload: &AlertPayload) -> impl Future<Output = Result<(), QueueError>> + Send;
}

/// Builds the exact `Appwrite\Event\Message\Alert::toArray()` JSON payload.
pub fn payload(item: &AlertPayload) -> Value {
    let mut project = Map::new();
    if !item.project_id.is_empty() {
        project.insert("$id".to_owned(), Value::String(item.project_id.clone()));
        if !item.project_sequence.is_empty() {
            project.insert("$sequence".to_owned(), Value::String(item.project_sequence.clone()));
        }
    }

    json!({
        "project": Value::Object(project),
        "monitorId": item.monitor_id,
        "alertId": item.alert_id,
    })
}

/// Production queue backed by `utopia_queue::Publisher`.
pub struct UtopiaAlertQueue {
    queue_name: String,
    publisher: Publisher,
}

impl UtopiaAlertQueue {
    /// Connects to a `nats://` or `redis://` queue DSN.
    pub async fn connect(dsn: &str, queue_name: impl Into<String>) -> Result<Self, String> {
        let publisher =
            Publisher::connect(dsn).await.map_err(|err| format!("Failed to connect queue publisher: {err}"))?;
        Ok(Self { queue_name: queue_name.into(), publisher })
    }
}

impl AlertQueue for UtopiaAlertQueue {
    async fn enqueue(&self, item: &AlertPayload) -> Result<(), QueueError> {
        let message = payload(item);
        self.publisher.publish(&self.queue_name, &message).await.map(|_| ()).map_err(|err| QueueError(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::payload;
    use crate::source::AlertPayload;

    #[test]
    fn builds_php_compatible_alert_payloads() {
        let monitor = AlertPayload {
            monitor_id: "mon-1".to_owned(),
            alert_id: String::new(),
            project_id: "proj-1".to_owned(),
            project_sequence: "42".to_owned(),
        };
        assert_eq!(
            serde_json::to_string(&payload(&monitor)).unwrap(),
            r#"{"project":{"$id":"proj-1","$sequence":"42"},"monitorId":"mon-1","alertId":""}"#
        );

        let org_monitor = AlertPayload {
            monitor_id: "org-monitor-1".to_owned(),
            alert_id: String::new(),
            project_id: String::new(),
            project_sequence: "99".to_owned(),
        };
        assert_eq!(
            serde_json::to_string(&payload(&org_monitor)).unwrap(),
            r#"{"project":{},"monitorId":"org-monitor-1","alertId":""}"#
        );

        let escalation = AlertPayload {
            monitor_id: String::new(),
            alert_id: "alert-7".to_owned(),
            project_id: "proj-1".to_owned(),
            project_sequence: String::new(),
        };
        assert_eq!(
            serde_json::to_string(&payload(&escalation)).unwrap(),
            r#"{"project":{"$id":"proj-1"},"monitorId":"","alertId":"alert-7"}"#
        );
    }
}
