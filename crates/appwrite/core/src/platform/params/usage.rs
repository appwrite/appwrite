//! Readiness checks for the usage store, matching Appwrite's Usage Connection.

use super::ActionContext;
use crate::platform::State;
use crate::{Error, ErrorType, Result};
use serde_json::Value;
use utopia_clickhouse::Client;

impl ActionContext<'_> {
    pub fn usage_path(&mut self, path: String) {
        self.0.usage_path = Some(path);
    }

    /// Zeroes the storage gauge of a deleted resource. The hourly sweep skips it, so its last size
    /// would count for another 24 hours.
    pub async fn clear_storage(&self, service: &str, kind: &str, id: &str) {
        let config = &self.0.state.config;
        if !config.usage_stats {
            return;
        }
        let message = serde_json::json!({
            "project": self.project().message_payload(),
            "gauges": [{
                "metric": "storage",
                "value": 0,
                "service": service,
                "resourceType": kind,
                "resourceId": id,
            }],
        });
        self.0.enqueue(&config.queue_stats_resources, &message).await;
    }

    /// Use the same reserved tenant as PHP so that no project data is needed.
    pub async fn check_usage_health(&self) -> Result<()> {
        self.0.state.check_usage_health().await
    }
}

impl State {
    /// Checks the usage store without reading any project's rows.
    pub async fn check_usage_health(&self) -> Result<()> {
        let client = self.usage_health.as_ref().ok_or_else(not_ready)?;
        // Give the whole probe one request deadline, including all three schema reads.
        utopia_async::timeout(utopia_clickhouse::DEFAULT_TIMEOUT, probe(client)).await.map_err(|_| not_ready())?
    }
}

async fn probe(client: &Client) -> Result<()> {
    let body = client.select("SELECT 1 AS ping FORMAT JSON", &[]).await.map_err(|_| not_ready())?;
    let response: Value = serde_json::from_slice(&body).map_err(|_| not_ready())?;
    if response["data"][0]["ping"].is_null() {
        return Err(not_ready());
    }

    // Version and uptime are optional diagnostics in PHP, never part of readiness.
    let params = [("tenant".to_owned(), "__health__".to_owned())];
    for sql in SCHEMA_READS {
        let body = client.select(sql, &params).await.map_err(|_| not_ready())?;
        let response: Value = serde_json::from_slice(&body).map_err(|_| not_ready())?;
        if !response["data"].is_array() {
            return Err(not_ready());
        }
    }
    Ok(())
}

fn not_ready() -> Error {
    Error::with_message(ErrorType::GeneralServerError, "Usage storage is not ready")
}

// Project the fields read by find(event), find(gauge) and findDaily so an incomplete
// schema fails the check even when the reserved tenant has no rows.
const SCHEMA_READS: [&str; 3] = [
    "SELECT `id`, `metric`, `value`, `time`, `path`, `method`, `status`, `service`, `resourceType`,
     `resourceId`, `resourceInternalId`, `ordinal`, `teamId`, `teamInternalId`, `country`, `region`,
     `hostname`, `ip`, `protocol`, `accept`, `acceptLanguage`, `queryKeys`, `ipReputation`, `city`,
     `continentCode`, `subdivisions`, `postalCode`, `latitude`, `longitude`, `timeZone`, `weatherCode`,
     `isp`, `autonomousSystemNumber`, `autonomousSystemOrganization`, `connectionType`,
     `connectionUsageType`, `connectionOrganization`, `osCode`, `osName`, `osVersion`, `clientType`,
     `clientCode`, `clientName`, `clientVersion`, `clientEngine`, `clientEngineVersion`, `sdk`,
     `sdkVersion`, `deviceName`, `deviceBrand`, `deviceModel`, `tenant` FROM `projects_usage_events`
     WHERE `tenant` = {tenant:String} LIMIT 1 FORMAT JSON",
    "SELECT `id`, `metric`, `value`, `time`, `service`, `resourceType`, `teamId`, `teamInternalId`,
     `resourceId`, `resourceInternalId`, `ordinal`, `parentInternalId`, `tenant` FROM
     `projects_usage_gauges` WHERE `tenant` = {tenant:String} LIMIT 1 FORMAT JSON",
    "SELECT `tenant`, `metric`, `time`, `resourceType`, `resourceId`, `resourceInternalId`, `teamId`,
     `teamInternalId`, sum(`value`) AS `value` FROM `projects_usage_events_daily` WHERE `tenant` =
     {tenant:String} GROUP BY `tenant`, `metric`, `time`, `resourceType`, `resourceId`,
     `resourceInternalId`, `teamId`, `teamInternalId` LIMIT 1 FORMAT JSON",
];
