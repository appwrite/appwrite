//! Console Realtime publisher (`PUBLISH realtime <json>` over `_APP_CONNECTIONS_PUBSUB`).
//!
//! Matches `Appwrite\Event\Realtime::trigger()` + `Appwrite\Messaging\Adapter\Realtime::send()`
//! for deployment update events targeting `subscribers = ['console']`.

use appwrite_core::event::{RealtimeTarget, generate_events, realtime_message};
use redis::aio::ConnectionManager;
use serde_json::Value;
use serde_json::value::to_raw_value;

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
        let Some(message) = message(project, resource, resource_key, deployment_id, deployment_json) else { return };
        let _ = redis::cmd("PUBLISH").arg("realtime").arg(message).query_async::<i64>(&mut conn).await;
    }
}

/// The event as the Console's subscribers receive it.
fn message(
    project: &ProjectPayload,
    resource: &ResourcePayload,
    resource_key: &str,
    deployment_id: &str,
    deployment: &Value,
) -> Option<Vec<u8>> {
    let collection = &resource.collection;
    let pattern = format!("{collection}.[{resource_key}].deployments.[deploymentId].update");
    let params =
        vec![(resource_key.to_owned(), resource.id.clone()), ("deploymentId".to_owned(), deployment_id.to_owned())];
    let events = generate_events(&pattern, &params).ok()?;
    let target = RealtimeTarget {
        channels: vec![
            "console".to_owned(),
            format!("{collection}.{}", resource.id),
            format!("{collection}.{}.deployments", resource.id),
            format!("{collection}.{}.deployments.{deployment_id}", resource.id),
        ],
        roles: project.read_permissions.clone(),
        permissions_changed: false,
    };
    realtime_message("console", &target, None, &events, &to_raw_value(deployment).ok()?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn builds_console_deployment_realtime_envelope() {
        let project =
            ProjectPayload { id: "proj-1".into(), read_permissions: vec!["team:t1".into()], ..Default::default() };
        let resource = ResourcePayload { id: "fn-1".into(), collection: "functions".into(), ..Default::default() };
        let msg = message(&project, &resource, "functionId", "dep-1", &json!({"$id": "dep-1", "status": "processing"}))
            .unwrap();
        let msg: Value = serde_json::from_slice(&msg).unwrap();

        assert_eq!(msg["project"], "console");
        assert_eq!(msg["roles"], json!(["team:t1"]));
        let events = msg["data"]["events"].as_array().unwrap();
        assert!(events.iter().any(|e| e == "functions.fn-1.deployments.dep-1.update"));
        let channels = msg["data"]["channels"].as_array().unwrap();
        assert!(channels.iter().any(|c| c == "functions.fn-1.deployments.dep-1"));
    }
}
