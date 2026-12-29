//! An event as its `errors_events` row (`Appwrite\Errors\Adapter\ClickHouse`).

use std::collections::HashSet;

use appwrite_errors::event::Message;
use appwrite_errors::fingerprint::{Fingerprint, GROUPING_VERSION};
use serde_json::{Value as Json, json};
use utopia_clickhouse::Client as ClickHouse;

use crate::releases::Release;

/// The table the worker writes. Its materialized view fills `errors_issue_hourly`.
pub const TABLE: &str = "errors_events";

/// Which of a project's `ids` are already stored, so a client's retry of an event is written once.
pub async fn stored(clickhouse: &ClickHouse, project: &str, ids: &[&str]) -> Result<HashSet<String>, String> {
    let sql = format!(
        "SELECT DISTINCT eventId FROM {TABLE} WHERE projectId = {{project:String}} AND eventId IN {{ids:Array(String)}} \
         FORMAT JSONEachRow"
    );
    // Event IDs are validated as 32 hex characters, so they need no escaping.
    let list: Vec<String> = ids.iter().map(|id| format!("'{id}'")).collect();
    let params = [("project".to_owned(), project.to_owned()), ("ids".to_owned(), format!("[{}]", list.join(",")))];
    let body = clickhouse.select(&sql, &params).await.map_err(|e| e.to_string())?;
    String::from_utf8_lossy(&body)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let row: Json = serde_json::from_str(line).map_err(|e| format!("stored: {e}"))?;
            Ok(row["eventId"].as_str().unwrap_or_default().to_owned())
        })
        .collect()
}

/// The row of `message`'s event, grouped into `issue`. `retention` is in days.
pub fn row(message: &Message, issue: &str, fingerprint: &Fingerprint, release: &Release, retention: u64) -> Json {
    let event = &message.event;
    let raised = event.exception.last();
    let mechanism = raised.and_then(|exception| exception.mechanism.as_ref());
    let context = |name: &str, keys: &[&str]| -> String {
        let fields = event.contexts.get(name).and_then(Json::as_object);
        keys.iter()
            .find_map(|key| fields?.get(*key)?.as_str().filter(|value| !value.is_empty()))
            .unwrap_or_default()
            .to_owned()
    };
    json!({
        "projectId": message.project.sequence,
        "eventId": event.event_id,
        "issueId": issue,
        "fingerprint": fingerprint.hash,
        "groupingVersion": GROUPING_VERSION,
        "timestamp": event.timestamp,
        "receivedAt": message.received_at,
        "level": event.level,
        "type": raised.map_or("", |exception| exception.kind.as_str()),
        "value": raised.map(|exception| exception.value.as_str()).filter(|value| !value.is_empty()).unwrap_or(&event.message),
        "culprit": event.culprit,
        "transaction": event.transaction,
        "handled": u8::from(mechanism.and_then(|mechanism| mechanism.handled) != Some(false)),
        "mechanism": mechanism.map_or("", |mechanism| mechanism.kind.as_str()),
        "platform": event.platform,
        "sdk": event.sdk.name,
        "sdkVersion": event.sdk.version,
        "environment": release.environment,
        "release": event.release,
        "deploymentId": release.deployment_id,
        "resourceType": event.resource_type,
        "resourceId": event.resource_id,
        "executionId": event.execution_id,
        "userId": event.user.id,
        "userEmail": event.user.email,
        // Counts users who sent no ID: the address the SDK reported, else the API's hash of it.
        "ip": if event.user.ip_address.is_empty() { &message.client.ip_hash } else { &event.user.ip_address },
        "country": message.client.country,
        "os": context("os", &["name"]),
        "osVersion": context("os", &["version"]),
        "browser": context("browser", &["name"]),
        "browserVersion": context("browser", &["version"]),
        "device": context("device", &["model", "family"]),
        "appVersion": context("app", &["app_version"]),
        "tags": event.tags,
        "exception": serde_json::to_string(&event.exception).unwrap_or_default(),
        "breadcrumbs": serde_json::to_string(&event.breadcrumbs).unwrap_or_default(),
        "request": serde_json::to_string(&event.request).unwrap_or_default(),
        "contexts": serde_json::to_string(&event.contexts).unwrap_or_default(),
        "extra": serde_json::to_string(&event.extra).unwrap_or_default(),
        "retentionDays": retention,
    })
}
