//! Usage (PHP: `app/controllers/general.php`, the shutdown hook that adds
//! the status and the missing resource to `$usage` and publishes it;
//! hooks.json `usage-status`, with the `usage-context` metadata).

use php_std::encoding::urldecode;

use super::Job;
use crate::event::{self, Metric};

/// `Context::QUERY_NAMES_MAX`.
const QUERY_NAMES_MAX: usize = 20;

/// `Context::QUERY_NAME_MAX_BYTES`.
const QUERY_NAME_MAX_BYTES: usize = 64;

impl Job {
    pub(super) async fn usage(&self) {
        if self.project.is_console() || !self.state.config.usage_stats {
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
        let (resource_type, resource_id, resource_internal_id, resource_path) = match &self.usage_resource {
            None => ("project".to_owned(), self.project.id.clone(), self.project.sequence.clone(), String::new()),
            Some(resource) => {
                let last =
                    self.metrics.iter().rev().find_map(|m| m.resource.clone().map(|r| (r, m.resource_id.clone())));
                let ((kind, internal_id), id) = last.unwrap_or_default();
                (kind, id.unwrap_or_default(), internal_id, resource.render())
            }
        };
        let query_keys = query_keys(&self.request.query);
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
            query_keys: query_keys.clone(),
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
            return;
        }
        // The message is still sent when the key disabled every metric.
        if !self.disabled_metrics.is_empty() {
            metrics.retain(|m| !self.disabled_metrics.iter().any(|p| m.key.ends_with(p.as_str())));
        }
        let mut message = event::usage_message(self.project.trimmed_payload(), &metrics);
        self.state.hooks.usage(&self.project, &self.request.query, &mut message);
        self.publish_value(&self.state.config.queue_usage, message).await;
    }
}

/// The parameter names of a raw query string, never their values (`Context::setQuery()`): in the
/// order they were sent, without repeats, numbered brackets written as empty ones.
///
/// The list is bounded. A name that is too long, is not valid UTF-8 or contains the separator is
/// left out rather than cut, so no name is recorded that nobody sent.
fn query_keys(query: &str) -> String {
    let mut names: Vec<String> = Vec::new();
    for pair in query.split('&') {
        let name = pair.split('=').next().unwrap_or_default();
        let mut decoded = urldecode(name.as_bytes());
        decoded.make_ascii_lowercase();
        let Ok(decoded) = String::from_utf8(decoded) else { continue };
        let name = merge_numbered_brackets(&decoded);
        if name.is_empty() || name.len() > QUERY_NAME_MAX_BYTES || name.contains(',') || names.contains(&name) {
            continue;
        }
        names.push(name);
        if names.len() == QUERY_NAMES_MAX {
            break;
        }
    }
    names.join(",")
}

/// Writes each `[<digits>]` as `[]`, so `queries[0]` and `queries[1]` are one name.
fn merge_numbered_brackets(name: &str) -> String {
    let mut parts = name.split('[');
    let mut merged = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let index = part.trim_start_matches(|letter: char| letter.is_ascii_digit());
        merged.push('[');
        merged.push_str(if index.starts_with(']') { index } else { part });
    }
    merged
}
