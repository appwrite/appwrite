//! Events: realtime, functions and webhooks (PHP:
//! `app/controllers/shared/api.php`, the `api` group's shutdown hook that
//! triggers `$queueForEvents`; hooks.json `events`).

use bytes::Bytes;
use php_std::json::Flags;
use serde_json::Value;
use serde_json::value::RawValue;
use utopia_database::value::to_text;
use utopia_database::{PermissionType, Query};

use super::{Job, raw};
use crate::database::Databases;
use crate::database::documents::Attributes;
use crate::database::memberships::PRIVACY as MEMBERSHIP_PRIVACY;
use crate::event::{self, FunctionMessage, WebhookMessage};

impl Job {
    pub(super) async fn realtime(&self, events: &[String], user_id: Option<&str>, payload: &RawValue) {
        let Some(first) = events.first() else { return };
        // The member comes from the payload as rendered, before the fields
        // realtime leaves out (`fromPayload()` reads the whole payload).
        let member = serde_json::from_slice::<Value>(&self.payload)
            .ok()
            .and_then(|p| p.get("userId").and_then(Value::as_str).map(str::to_owned));
        let target = match (&self.database, &self.bucket) {
            (Some(database), _) => {
                // `fromPayload()` reads the payload as rendered, before the sensitive keys go.
                let payload = serde_json::from_slice::<Value>(&self.payload).unwrap_or(Value::Null);
                event::database_realtime_target(
                    first,
                    &database.id,
                    &payload,
                    &database.collection_read,
                    database.document_security,
                )
            }
            (None, Some(bucket)) => {
                let payload = serde_json::from_slice::<Value>(&self.payload).unwrap_or(Value::Null);
                event::bucket_realtime_target(first, &payload, &bucket.read, bucket.file_security)
            }
            (None, None) if first.starts_with("functions.") => {
                let payload = serde_json::from_slice(&self.payload).unwrap_or(Value::Null);
                event::execution_realtime_target(first, &self.project.id, &payload)
            }
            (None, None) => event::realtime_target(first, member.as_deref()),
        };
        let Some(target) = target else { return };
        let Some(message) = event::realtime_message(&self.project.id, &target, user_id, events, payload) else {
            return;
        };
        if let Err(e) = self.state.publish("realtime", &message).await {
            self.publish_failure("realtime", &e.to_string());
        }
    }

    pub(super) async fn trigger(&self, events: &[String], project_payload: &Value, trimmed: &Value) {
        let payload = raw(&self.payload);
        let user_id = self.params.iter().find(|(k, _)| k == "userId").map(|(_, v)| v.as_str());
        // Account, user and team events reach realtime in the console too, so
        // a console user's connections end with their access.
        let allowed_on_console = self.route.groups().iter().any(|g| event::CONSOLE_ALLOWLIST.contains(g));
        if !self.project.is_console() || allowed_on_console {
            let hidden = self.hidden_membership_fields(events.first().map(String::as_str).unwrap_or(""));
            if self.sensitive.is_empty() && hidden.is_empty() {
                self.realtime(events, user_id, &payload).await;
            } else {
                // `Realtime::getRealtimePayload()`: the sensitive keys, and the
                // membership fields the project's privacy policy hides, left out.
                let mut trimmed: serde_json::Map<String, Value> =
                    serde_json::from_slice(&self.payload).unwrap_or_default();
                trimmed.retain(|k, _| !self.sensitive.iter().any(|s| s == k) && !hidden.contains(&k.as_str()));
                // A payload left with no key is PHP's empty array.
                let bytes = if trimmed.is_empty() {
                    Bytes::new()
                } else {
                    Bytes::from(
                        php_std::json::to_vec(&Value::Object(trimmed), Flags::UNESCAPED_UNICODE)
                            .unwrap_or_else(|_| b"{}".to_vec()),
                    )
                };
                self.realtime(events, user_id, &raw(&bytes)).await;
            }
        }
        let function_events = self.function_events().await;
        if events.iter().any(|e| function_events.contains(e)) {
            let message =
                FunctionMessage::new(project_payload, &self.actor, &payload, events, &self.state.config.platform);
            self.publish(&self.state.config.queue_functions, &message).await;
        }
        let webhook_events: Vec<&String> =
            self.project.webhooks.iter().filter(|w| w.enabled).flat_map(|w| w.events.iter()).collect();
        if events.iter().any(|e| webhook_events.contains(&e)) {
            let message = WebhookMessage::new(trimmed, &self.actor, &payload, events);
            self.publish(&self.state.config.queue_webhooks, &message).await;
        }
    }

    /// `Realtime::hiddenMembershipFields()`: a membership event goes to
    /// `team:{teamId}`, which every confirmed member holds, while the payload
    /// was rendered for the writer; the project's privacy policy is applied
    /// again, with no privileged or self exemption.
    fn hidden_membership_fields(&self, event: &str) -> Vec<&'static str> {
        let mut parts = event.split('.');
        if parts.next() != Some("teams") || parts.nth(1) != Some("memberships") {
            return Vec::new();
        }
        MEMBERSHIP_PRIVACY
            .iter()
            .filter(|(_, setting, default)| !self.project.auth_bool(setting, *default))
            .map(|(field, _, _)| *field)
            .collect()
    }

    /// The project's functions events cache key (none for the console).
    pub(super) async fn function_events_key(&self) -> Option<String> {
        if self.project.is_console() {
            return None;
        }
        let db = self.state.databases.project(&self.project, Databases::unchecked()).ok()?;
        Databases::scope(&db, &self.scope);
        Some(format!(
            "{}-cache-{}:{}:{}:project:{}:functions:events",
            db.cache_name(),
            db.hostname().await.ok().flatten().unwrap_or_default(),
            db.namespace(),
            to_text(&db.tenant()),
            self.project.id
        ))
    }

    /// Union of `functions.events` for the project, cached in the same Redis
    /// hash PHP uses (`...:project:<id>:functions:events`), so PHP's purges
    /// drop it, under a field only Rust reads: a native entry.
    async fn function_events(&self) -> Vec<String> {
        let Some(key) = self.function_events_key().await else { return Vec::new() };
        let Ok(db) = self.state.databases.project(&self.project, Databases::unchecked()) else { return Vec::new() };
        Databases::scope(&db, &self.scope);
        // `v2` held a PHP array; `v3` is a native `Vec<String>`.
        const FIELD: &str = "rust:functions:events:v3";
        if let Ok(Some(cached)) = self.state.cache.load_native::<Vec<String>>(&key, 3600, FIELD).await {
            return cached;
        }
        // Read before the database, so a purge in between rejects the save.
        let generation = self.state.cache.lease(&key).await.ok();
        // `EventProcessor::getFunctionsEvents`: every function's events, by
        // pages of 100.
        let mut events: Vec<String> = Vec::new();
        let limit = 100;
        let mut offset = 0;
        loop {
            let page = db
                .find(
                    "functions",
                    vec![
                        Query::select(["$id", "events"]),
                        Query::limit(limit),
                        Query::offset(offset),
                        Query::order_asc("$sequence", None),
                    ],
                    PermissionType::Read,
                )
                .await;
            let functions = match page {
                Ok(functions) => functions,
                Err(e) => {
                    tracing::warn!(error = %e, "functions events lookup failed");
                    return Vec::new();
                }
            };
            for function in &functions {
                for event in function.strings("events") {
                    if !events.contains(&event) {
                        events.push(event);
                    }
                }
            }
            if (functions.len() as i64) < limit {
                break;
            }
            offset += limit;
        }
        if let Some(generation) = generation {
            let _ = self.state.cache.save_native_with_lease(&key, &events, FIELD, &generation).await;
        }
        events
    }
}
