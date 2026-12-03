//! Console Realtime publisher (`PUBLISH realtime <json>` over `_APP_CONNECTIONS_PUBSUB`).
//!
//! Matches `Appwrite\Event\Realtime::trigger()` + `Appwrite\Messaging\Adapter\Realtime::send()`
//! for deployment update events targeting `subscribers = ['console']`.

use appwrite_core::event::generate_events;
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use utopia_database::datetime;

use crate::payload::{ProjectPayload, ResourcePayload};

#[derive(Clone)]
pub struct RealtimePublisher {
    redis: Option<ConnectionManager>,
}

impl RealtimePublisher {
    pub fn new(redis: Option<ConnectionManager>) -> Self {
        Self { redis }
    }

    /// Publishes a Console deployment update event for `deployment_json`. Best-effort (matches PHP).
    pub async fn publish_deployment_update(
        &self,
        project: &ProjectPayload,
        resource: &ResourcePayload,
        deployment_id: &str,
        deployment_json: &Value,
    ) {
        let Some(mut conn) = self.redis.clone() else { return };
        if project.read_permissions.is_empty() {
            return;
        }
        let Ok(resource_key) = resource.resource_key() else { return };
        let Some(message) =
            build_console_realtime_message(project, resource, resource_key, deployment_id, deployment_json)
        else {
            return;
        };
        let Ok(encoded) = serde_json::to_string(&message) else { return };
        let _ = redis::cmd("PUBLISH").arg("realtime").arg(encoded).query_async::<i64>(&mut conn).await;
    }
}

pub fn build_console_realtime_message(
    project: &ProjectPayload,
    resource: &ResourcePayload,
    resource_key: &str,
    deployment_id: &str,
    deployment_json: &Value,
) -> Option<Value> {
    let pattern = format!("{}.[{resource_key}].deployments.[deploymentId].update", resource.collection);
    let params =
        vec![(resource_key.to_owned(), resource.id.clone()), ("deploymentId".to_owned(), deployment_id.to_owned())];
    let events = generate_events(&pattern, &params).ok()?;
    let channels = vec![
        "console".to_owned(),
        format!("{}.{}", resource.collection, resource.id),
        format!("{}.{}.deployments", resource.collection, resource.id),
        format!("{}.{}.deployments.{deployment_id}", resource.collection, resource.id),
    ];

    Some(json!({
        "project": "console",
        "roles": project.read_permissions,
        "permissionsChanged": false,
        "userId": Value::Null,
        "data": {
            "events": events,
            "channels": channels,
            "timestamp": datetime::format_tz(Some(&datetime::now())).unwrap_or_default(),
            "payload": deployment_json,
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_console_deployment_realtime_envelope() {
        let project =
            ProjectPayload { id: "proj-1".into(), read_permissions: vec!["team:t1".into()], ..Default::default() };
        let resource = ResourcePayload { id: "fn-1".into(), collection: "functions".into(), ..Default::default() };
        let msg = build_console_realtime_message(
            &project,
            &resource,
            "functionId",
            "dep-1",
            &json!({"$id": "dep-1", "status": "processing"}),
        )
        .unwrap();

        assert_eq!(msg["project"], "console");
        assert_eq!(msg["roles"], json!(["team:t1"]));
        let events = msg["data"]["events"].as_array().unwrap();
        assert!(events.iter().any(|e| e == "functions.fn-1.deployments.dep-1.update"));
        let channels = msg["data"]["channels"].as_array().unwrap();
        assert!(channels.iter().any(|c| c == "functions.fn-1.deployments.dep-1"));
    }
}
