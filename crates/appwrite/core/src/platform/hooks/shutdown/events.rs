//! Events: realtime, functions and webhooks (PHP:
//! `app/controllers/shared/api.php`, the `api` group's shutdown hook that
//! triggers `$queueForEvents`; hooks.json `events`).

use std::sync::atomic::Ordering;
use std::time::Duration;

use bytes::Bytes;
use futures_util::TryStreamExt;
use php_std::json::Flags;
use serde_json::Value;
use serde_json::value::RawValue;
use utopia_database::value::to_text;
use utopia_database::{Database, PermissionType, Query};

use super::{Job, raw};
use crate::database::Databases;
use crate::database::documents::Attributes;
use crate::database::memberships::PRIVACY as MEMBERSHIP_PRIVACY;
use crate::event::{self, FunctionMessage, WebhookMessage};

/// For both tries of the functions events lookup together.
const FUNCTION_EVENTS_TIMEOUT: Duration = Duration::from_secs(5);

impl Job {
    pub(super) async fn realtime(
        &self,
        events: &[String],
        pattern: &str,
        params: &[(String, String)],
        payload: &RawValue,
    ) {
        let Some(first) = events.first() else { return };
        // Rules, migrations, monitors, deployments, a database's columns, attributes and indexes,
        // and the project's own events are project data for the Console (`fromPayload()`'s
        // `projectId` of `console`). They are decided here, before any target of the project,
        // and published to the Console only (`Realtime::trigger()` skips every other project):
        // their roles are the project's read roles, which inside the project could match one of
        // its own teams with the same ID. Whatever the outcome, nothing below runs for them.
        // The users, teams and presences events that `trigger()` lets through for the console
        // project are none of these, so no event takes both paths.
        if event::is_console_only(pattern) {
            let read = self.project.read_roles();
            let user_id = params.iter().find(|(key, _)| key == "userId").map(|(_, value)| value.as_str());
            let message = event::console_realtime_target(pattern, params, &self.project.id, &read)
                .and_then(|target| target.message(user_id, events, payload));
            if let Some(message) = message
                && let Err(e) = self.state.publish("realtime", &message).await
            {
                self.publish_failure("realtime", &e.to_string());
            }
            return;
        }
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
            (None, None) if pattern.starts_with("presences.") => {
                let payload = serde_json::from_slice(&self.payload).unwrap_or(Value::Null);
                event::presence_realtime_target(pattern, params, &payload)
            }
            (None, None) if pattern.starts_with("reports.") => {
                event::report_realtime_target(pattern, params, self.project.team_id.as_deref())
            }
            (None, None) => event::realtime_target(pattern, params, member.as_deref()),
        };
        let Some(target) = target else { return };
        let user_id = params.iter().find(|(key, _)| key == "userId").map(|(_, value)| value.as_str());
        let Some(message) = event::realtime_message(&self.project.id, &target, user_id, events, payload) else {
            return;
        };
        if let Err(e) = self.state.publish("realtime", &message).await {
            self.publish_failure("realtime", &e.to_string());
        }
    }

    pub(super) async fn trigger(&self, events: &[String], pattern: &str, project_payload: &Value, trimmed: &Value) {
        let payload = raw(&self.payload);
        // Account, user and team events reach realtime in the console too, so
        // a console user's connections end with their access.
        let allowed_on_console = self.route.groups().iter().any(|g| event::CONSOLE_ALLOWLIST.contains(g));
        if !self.project.is_console() || allowed_on_console {
            let hidden = self.hidden_membership_fields(pattern);
            if self.sensitive.is_empty() && hidden.is_empty() {
                self.realtime(events, pattern, &self.params, &payload).await;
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
                self.realtime(events, pattern, &self.params, &raw(&bytes)).await;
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
    fn hidden_membership_fields(&self, pattern: &str) -> Vec<&'static str> {
        if !event::is_membership(pattern) {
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
        Some(self.events_key(&db).await)
    }

    async fn events_key(&self, db: &Database) -> String {
        format!(
            "{}-cache-{}:{}:{}:project:{}:functions:events",
            db.cache_name(),
            db.hostname().await.ok().flatten().unwrap_or_default(),
            db.namespace(),
            to_text(&db.tenant()),
            self.project.id
        )
    }

    /// The events the project's functions subscribe to. The request has
    /// already taken effect, so a failed lookup is retried once, then counted
    /// and read as no subscribers. It never fails the request.
    async fn function_events(&self) -> Vec<String> {
        if self.project.is_console() {
            return Vec::new();
        }
        let lookup = async {
            match self.load_function_events().await {
                Ok(events) => Ok(events),
                // From the start, with a new lease: a purge may have come in between.
                Err(_) => self.load_function_events().await,
            }
        };
        let reason = match utopia_async::timeout(FUNCTION_EVENTS_TIMEOUT, lookup).await {
            Ok(Ok(events)) => return events,
            Ok(Err(e)) => {
                tracing::warn!(error = %e, "functions events lookup failed");
                "error"
            }
            Err(_) => {
                tracing::warn!("functions events lookup timed out");
                "timeout"
            }
        };
        self.unsent.store(true, Ordering::Relaxed);
        // A dry run sends nothing, so it lost no event.
        if crate::shadow::dry_run().is_none() {
            self.state.telemetry.counter("functions.events.lookup.failures", Some("{request}"), None).add(
                1,
                &[
                    ("route", utopia_telemetry::Value::from(self.route.name())),
                    ("reason", utopia_telemetry::Value::from(reason)),
                ],
            );
        }
        Vec::new()
    }

    /// Union of `functions.events` for the project, cached in the same Redis
    /// hash PHP uses (`...:project:<id>:functions:events`), so PHP's purges
    /// drop it, under a field only Rust reads: a native entry.
    async fn load_function_events(&self) -> crate::Result<Vec<String>> {
        let db = self.state.databases.project(&self.project, Databases::unchecked())?;
        Databases::scope(&db, &self.scope);
        let key = self.events_key(&db).await;
        // `v2` held a PHP array; `v3` is a native `Vec<String>`.
        const FIELD: &str = "rust:functions:events:v3";
        if let Ok(Some(cached)) = self.state.cache.load_native::<Vec<String>>(&key, 3600, FIELD).await {
            return Ok(cached);
        }
        // Read before the database, so a purge in between rejects the save.
        let generation = self.state.cache.lease(&key).await.ok();
        let events = subscriber_events(&db).await?;
        if let Some(generation) = generation {
            let _ = self.state.cache.save_native_with_lease(&key, &events, FIELD, &generation).await;
        }
        Ok(events)
    }
}

// Continue from the last sequence so deleting an earlier function cannot
// shift an unchanged subscriber past the next page.
async fn subscriber_events(db: &Database) -> utopia_database::Result<Vec<String>> {
    let mut functions = db
        .cursor(
            "functions",
            vec![Query::select(["$id", "events"]), Query::order_asc("$sequence", None)],
            100,
            PermissionType::Read,
        )
        .await?;
    let mut events = Vec::new();
    while let Some(function) = functions.try_next().await? {
        for event in function.strings("events") {
            if !events.contains(&event) {
                events.push(event);
            }
        }
    }
    Ok(events)
}
