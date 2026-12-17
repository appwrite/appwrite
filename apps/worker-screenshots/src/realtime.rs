//! Realtime event expansion and Redis Pub/Sub publishing for `sites.[siteId].deployments.[deploymentId].update`.
//!
//! Mirrors `Appwrite\Event\Event::generateEvents`, `Appwrite\Event\Realtime::trigger`, and
//! `Appwrite\Messaging\Adapter\Realtime::{fromPayload, send}`.

use async_trait::async_trait;
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use utopia_database::datetime::Timestamp;

/// Deployment fields `Appwrite\Event\Realtime::hiddenDeploymentFields` keeps out of payloads.
const HIDDEN: &[&str] = &["overrides", "runtimeDropPending"];

/// Abstract publisher so `ScreenshotRunner` can verify Realtime events in unit tests.
#[async_trait]
pub trait RealtimePublisher: Send + Sync {
    async fn publish_deployment_update(
        &self,
        project_id: &str,
        project_read_roles: &[String],
        site_id: &str,
        deployment_id: &str,
        deployment_payload: Value,
    ) -> Result<(), String>;
}

/// Redis `PUBLISH realtime` publisher.
#[derive(Clone)]
pub struct RedisRealtimePublisher {
    conn: Option<ConnectionManager>,
}

impl RedisRealtimePublisher {
    pub async fn connect(pubsub_dsn: Option<&str>) -> Result<Self, String> {
        let Some(url) = pubsub_dsn else {
            return Ok(Self { conn: None });
        };
        let client = redis::Client::open(url).map_err(|e| format!("pubsub redis config: {e}"))?;
        let mgr = client.get_connection_manager().await.map_err(|e| format!("pubsub redis connect: {e}"))?;
        Ok(Self { conn: Some(mgr) })
    }
}

#[async_trait]
impl RealtimePublisher for RedisRealtimePublisher {
    async fn publish_deployment_update(
        &self,
        project_id: &str,
        project_read_roles: &[String],
        site_id: &str,
        deployment_id: &str,
        deployment_payload: Value,
    ) -> Result<(), String> {
        let Some(mut conn) = self.conn.clone() else {
            return Ok(());
        };
        let Some(message) = build_deployment_realtime_message(
            project_id,
            project_read_roles,
            site_id,
            deployment_id,
            deployment_payload,
            &Timestamp::now().format_tz(),
        ) else {
            return Ok(());
        };
        let encoded = serde_json::to_string(&message).map_err(|e| e.to_string())?;
        redis::cmd("PUBLISH").arg("realtime").arg(encoded).exec_async(&mut conn).await.map_err(|e| e.to_string())
    }
}

/// Generates the exact 10 wildcard events matching
/// `Event::generateEvents('sites.[siteId].deployments.[deploymentId].update', ...)`.
pub fn generate_site_deployment_update_events(site_id: &str, deployment_id: &str) -> Vec<String> {
    vec![
        format!("sites.{site_id}.deployments.{deployment_id}.update"),
        "sites.*.deployments.*.update".to_owned(),
        format!("sites.{site_id}.deployments.*.update"),
        format!("sites.*.deployments.{deployment_id}.update"),
        format!("sites.{site_id}.deployments.{deployment_id}"),
        "sites.*.deployments.*".to_owned(),
        format!("sites.{site_id}.deployments.*"),
        format!("sites.*.deployments.{deployment_id}"),
        format!("sites.{site_id}"),
        "sites.*".to_owned(),
    ]
}

/// Builds the Realtime Pub/Sub payload matching `Realtime::fromPayload` + `Realtime::send` for
/// `sites.[siteId].deployments.[deploymentId].update` with subscriber `['console']`.
///
/// Returns `None` when `project_read_roles` or `project_id` is empty (matching `Realtime::send()`).
pub fn build_deployment_realtime_message(
    project_id: &str,
    project_read_roles: &[String],
    site_id: &str,
    deployment_id: &str,
    mut deployment_payload: Value,
    timestamp: &str,
) -> Option<Value> {
    if project_id.is_empty() || project_read_roles.is_empty() {
        return None;
    }
    if let Some(payload) = deployment_payload.as_object_mut() {
        for field in HIDDEN {
            payload.remove(*field);
        }
    }
    let events = generate_site_deployment_update_events(site_id, deployment_id);
    let channels = vec!["console".to_owned(), format!("projects.{project_id}")];
    Some(json!({
        "project": "console",
        "roles": project_read_roles,
        "permissionsChanged": false,
        "userId": Value::Null,
        "data": {
            "events": events,
            "channels": channels,
            "timestamp": timestamp,
            "payload": deployment_payload,
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_exact_site_deployment_update_events() {
        let events = generate_site_deployment_update_events("site1", "dep2");
        assert_eq!(
            events,
            vec![
                "sites.site1.deployments.dep2.update",
                "sites.*.deployments.*.update",
                "sites.site1.deployments.*.update",
                "sites.*.deployments.dep2.update",
                "sites.site1.deployments.dep2",
                "sites.*.deployments.*",
                "sites.site1.deployments.*",
                "sites.*.deployments.dep2",
                "sites.site1",
                "sites.*",
            ]
        );
    }

    #[test]
    fn builds_console_realtime_message_and_skips_when_roles_empty() {
        let msg = build_deployment_realtime_message(
            "proj1",
            &["team:t1".to_owned()],
            "site1",
            "dep1",
            json!({"$id": "dep1", "screenshotLight": "f1"}),
            "2026-12-08T12:00:00.000+00:00",
        )
        .unwrap();

        assert_eq!(msg["project"], "console");
        assert_eq!(msg["roles"], json!(["team:t1"]));
        assert_eq!(msg["permissionsChanged"], false);
        assert_eq!(msg["userId"], Value::Null);
        assert_eq!(msg["data"]["channels"], json!(["console", "projects.proj1"]));
        assert_eq!(msg["data"]["events"][0], "sites.site1.deployments.dep1.update");
        assert_eq!(msg["data"]["payload"]["screenshotLight"], "f1");

        assert!(build_deployment_realtime_message("proj1", &[], "site1", "dep1", json!({}), "now").is_none());
    }

    #[test]
    fn keeps_preview_overrides_out_of_the_payload() {
        let msg = build_deployment_realtime_message(
            "proj1",
            &["team:t1".to_owned()],
            "site1",
            "dep1",
            json!({"$id": "dep1", "overrides": {"data": "ciphertext"}, "runtimeDropPending": true}),
            "2026-12-08T12:00:00.000+00:00",
        )
        .unwrap();

        assert_eq!(msg["data"]["payload"], json!({"$id": "dep1"}));
    }
}
