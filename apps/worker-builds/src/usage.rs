//! Publishes build usage metrics (`Appwrite\Usage\Build::publish`) to `v1-stats-usage`.
//!
//! Only called when `worker-builds` itself terminates a deployment as `failed` (successful builds
//! hand off to `jobs-service`, where `worker-jobs` publishes final usage on completion — fixing
//! the double-counting bug in PHP's `Builds.php` `finally` block).

use serde_json::{Value, json};
use utopia_queue::Publisher;

use crate::payload::{ProjectPayload, ResourcePayload, SpecInfo};

/// Builds the exact `UsageMessage` payload matching `Appwrite\Usage\Build::publish()`.
pub fn build_failed_usage_payload(
    project: &ProjectPayload,
    resource: &ResourcePayload,
    spec: SpecInfo,
    build_started_at: &str,
    build_duration_secs: i64,
    build_size: i64,
) -> Value {
    let resource_type = &resource.collection; // "functions" or "sites"
    let resource_singular = resource_type.trim_end_matches('s');
    let cpus = spec.cpus as i64; // matches PHP `(int) ($spec['cpus'] ?? ...)`
    let memory = spec.memory;

    let (compute_ms, mb_seconds) = if build_started_at.is_empty() {
        (0, 0)
    } else {
        (build_duration_secs * 1000, memory * build_duration_secs * cpus)
    };

    let metric = |key: String, value: i64| {
        json!({
            "key": key,
            "value": value,
            "resource": resource_singular,
            "resourceId": resource.id,
            "resourceInternalId": resource.sequence,
        })
    };

    let metrics = vec![
        metric("builds.failed".into(), 1),
        metric("builds.compute.failed".into(), compute_ms),
        metric(format!("{resource_type}.builds.failed"), 1),
        metric(format!("{resource_type}.builds.compute.failed"), compute_ms),
        metric("builds".into(), 1),
        metric("builds.storage".into(), build_size),
        metric("builds.compute".into(), compute_ms),
        metric("builds.mbSeconds".into(), mb_seconds),
        metric(format!("{resource_type}.builds"), 1),
        metric(format!("{resource_type}.builds.storage"), build_size),
        metric(format!("{resource_type}.builds.compute"), compute_ms),
        metric(format!("{resource_type}.builds.mbSeconds"), mb_seconds),
    ];

    let mut project_ctx = serde_json::Map::new();
    project_ctx.insert("$id".into(), Value::String(project.id.clone()));
    if !project.sequence.is_empty() {
        project_ctx.insert("$sequence".into(), Value::String(project.sequence.clone()));
    }
    if !project.team_id.is_empty() {
        project_ctx.insert("teamId".into(), Value::String(project.team_id.clone()));
    }
    if !project.team_internal_id.is_empty() {
        project_ctx.insert("teamInternalId".into(), Value::String(project.team_internal_id.clone()));
    }
    if !project.region.is_empty() {
        project_ctx.insert("region".into(), Value::String(project.region.clone()));
    }
    if !project.database.is_empty() {
        project_ctx.insert("database".into(), Value::String(project.database.clone()));
    }

    json!({
        "project": project_ctx,
        "metrics": metrics,
        "reduce": [],
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn publish_failed_usage(
    publisher: &Publisher,
    queue_name: &str,
    project: &ProjectPayload,
    resource: &ResourcePayload,
    spec: SpecInfo,
    build_started_at: &str,
    build_duration_secs: i64,
    build_size: i64,
) -> Result<(), String> {
    let payload =
        build_failed_usage_payload(project, resource, spec, build_started_at, build_duration_secs, build_size);
    publisher.publish(queue_name, &payload).await.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_usage_zeroes_compute_when_build_never_started() {
        let project = ProjectPayload { id: "p1".into(), sequence: "9".into(), ..Default::default() };
        let resource =
            ResourcePayload { id: "s1".into(), sequence: "3".into(), collection: "sites".into(), ..Default::default() };
        let payload = build_failed_usage_payload(&project, &resource, SpecInfo { cpus: 2.0, memory: 2048 }, "", 12, 0);
        let metrics = payload["metrics"].as_array().unwrap();
        let compute = metrics.iter().find(|m| m["key"] == "builds.compute").unwrap();
        let mb_sec = metrics.iter().find(|m| m["key"] == "builds.mbSeconds").unwrap();
        assert_eq!(compute["value"], 0);
        assert_eq!(mb_sec["value"], 0);
        assert_eq!(compute["resource"], "site");
    }

    #[test]
    fn failed_usage_computes_ms_and_mb_seconds() {
        let project = ProjectPayload { id: "p1".into(), sequence: "9".into(), ..Default::default() };
        let resource = ResourcePayload {
            id: "f1".into(),
            sequence: "4".into(),
            collection: "functions".into(),
            ..Default::default()
        };
        let payload = build_failed_usage_payload(
            &project,
            &resource,
            SpecInfo { cpus: 2.0, memory: 1024 },
            "2026-12-01T00:00:00.000+00:00",
            5,
            100,
        );
        let metrics = payload["metrics"].as_array().unwrap();
        assert_eq!(metrics.iter().find(|m| m["key"] == "builds.compute").unwrap()["value"], 5000);
        assert_eq!(metrics.iter().find(|m| m["key"] == "builds.mbSeconds").unwrap()["value"], 10240);
        assert_eq!(metrics.iter().find(|m| m["key"] == "functions.builds.failed").unwrap()["value"], 1);
    }
}
