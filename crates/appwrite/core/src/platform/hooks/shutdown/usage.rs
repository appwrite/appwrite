//! Usage (PHP: `app/controllers/general.php`, the shutdown hook that adds
//! the status and the missing resource to `$usage` and publishes it;
//! hooks.json `usage-status`, with the `usage-context` metadata).

use utopia_telemetry::Value;

use super::Job;
use crate::event::{self, Metric};

impl Job {
    pub(super) async fn usage(&self) {
        let observation = self.state.users_usage_decisions.as_ref().and_then(|counter| {
            if self.status != http::StatusCode::CREATED || self.request.method != "POST" {
                return None;
            }
            match self.route.path {
                "/v1/users" => Some((counter, "create")),
                "/v1/users/:userId/jwts" => Some((counter, "jwt")),
                _ => None,
            }
        });
        let observe = |decision: &'static str| {
            if let Some((counter, operation)) = observation {
                // A diagnostic failure must not prevent the existing publication attempt.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    counter.add(1, &[("operation", Value::from(operation)), ("decision", Value::from(decision))]);
                }));
            }
        };
        let console = self.project.is_console();
        if console || !self.state.config.usage_stats {
            // Rust exits before building metrics. PHP checks stats after filtering.
            observe(if console { "console" } else { "stats_off_early" });
            return;
        }
        // `general.php` looks the IP up for every API request; here it runs
        // after the response, from the in-process cache when it can.
        let country = match self.geo.as_deref().unwrap_or(&self.state.geo).country_code(&self.request.ip).await.as_str()
        {
            "--" => String::new(),
            code => code.to_lowercase(),
        };
        // `$parts[1] ?? $parts[0]` of the URI's segments.
        let parts: Vec<&str> = self.request.path.trim_matches('/').split('/').collect();
        let service = parts.get(1).or(parts.first()).copied().unwrap_or("").to_owned();
        // Without a resource path, CE's usage hook fills what the request left unset with the
        // project (`fillMissingResource()`), the network metrics included. With one (Cloud's
        // `usage.resource`), nothing is filled: the metrics keep the resource the action last set
        // (`setResource()`, as a database read sets its database), else none, and the stats
        // worker reads the resource from the path.
        let (resource_type, resource_id, resource_internal_id, resource_path) = match &self.usage_resource_path {
            None => ("project".to_owned(), self.project.id.clone(), self.project.sequence.clone(), String::new()),
            Some(path) => {
                let last =
                    self.metrics.iter().rev().find_map(|m| m.resource.clone().map(|r| (r, m.resource_id.clone())));
                let ((kind, internal_id), id) = last.unwrap_or_default();
                (kind, id.unwrap_or_default(), internal_id, path.clone())
            }
        };
        let base = |key: &str, value: i64| Metric {
            key: key.to_owned(),
            value,
            path: self.request.path.clone(),
            method: self.request.method.clone(),
            status: self.status.as_u16(),
            service: service.clone(),
            resource_type: resource_type.clone(),
            resource_id: resource_id.clone(),
            resource_internal_id: resource_internal_id.clone(),
            resource_path: resource_path.clone(),
            team_id: String::new(),
            team_internal_id: String::new(),
            country: country.clone(),
            region: self.state.config.region.clone(),
            hostname: self.request.hostname.clone(),
            user_agent: self.request.user_agent.clone(),
            ip: self.request.ip.clone(),
            sdk: self.request.sdk.clone(),
            sdk_version: self.request.sdk_version.clone(),
            protocol: self.request.protocol.clone(),
            accept: self.request.accept.clone(),
            accept_language: self.request.accept_language.clone(),
            query_keys: String::new(),
        };
        let mut metrics: Vec<Metric> = self
            .metrics
            .iter()
            .map(|recorded| {
                let mut metric = base(&recorded.key, recorded.value);
                if let Some((kind, internal_id)) = &recorded.resource {
                    metric.resource_type = kind.clone();
                    metric.resource_internal_id = internal_id.clone();
                }
                if let Some(id) = &recorded.resource_id {
                    metric.resource_id = id.clone();
                }
                metric
            })
            .collect();
        if !self.privileged {
            metrics.push(base("network.requests", 1));
            metrics.push(base("network.inbound", self.request.size as i64));
            metrics.push(base("network.outbound", self.response_size as i64));
        }
        if metrics.is_empty() {
            // Nonprivileged requests always added the three network metrics above.
            observe("privileged");
            return;
        }
        let had_request = observation.is_some() && metrics.iter().any(|m| m.key == "network.requests");
        // The message is still sent when the key disabled every metric.
        if !self.disabled_metrics.is_empty() {
            metrics.retain(|m| !self.disabled_metrics.iter().any(|p| m.key.ends_with(p.as_str())));
        }
        let mut message = event::usage_message(self.project.trimmed_payload(), &metrics);
        self.state.hooks.usage(&self.project, &self.request.query, &mut message);
        if observation.is_some() {
            observe(if !had_request {
                "privileged"
            } else if metrics.iter().any(|m| m.key == "network.requests") {
                "attempted"
            } else {
                "filtered"
            });
        }
        self.publish_value(&self.state.config.queue_usage, message).await;
    }
}
