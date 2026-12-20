//! Request services for execution reads and creation. Preserve the distinction between an
//! account key and a project key when selecting the user forwarded to a function.

use super::ActionContext;
use crate::auth::{KeyType, execution_session};
use crate::database::documents::User;
use serde_json::Value;

impl ActionContext<'_> {
    pub fn execution_store(&self) -> &crate::executions::Store {
        &self.0.state.executions
    }

    pub fn observe_execution_read(&self, stage: &'static str, error: Option<&crate::Error>) {
        let Some(counter) = &self.0.state.execution_list_reads else { return };
        if self.0.request.method() != "GET" {
            return;
        }
        // Classify only the existing ClickHouse HTTP error. Never export its contents.
        let outcome = match error {
            None => "ok",
            Some(e)
                if e.message.starts_with("ClickHouse execution query failed: HTTP ")
                    && e.message.contains("MEMORY_LIMIT_EXCEEDED") =>
            {
                "memory_signature"
            }
            Some(_) => "other_error",
        };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            counter.add(1, &[("stage", stage.into()), ("outcome", outcome.into())]);
        }));
    }

    pub fn execution_user(&self) -> Option<&User> {
        self.roles_user().filter(|_| self.0.key.as_ref().is_none_or(|key| key.kind == KeyType::Account))
    }

    pub fn execution_jwt(&self, user: &User, lifetime: i64) -> String {
        // A session id obtained from a JWT isn't proof of the session secret.
        if let Some(session) = execution_session(&user.sessions, &self.store().secret) {
            self.session_jwt(&user.id, &session.id, lifetime)
        } else {
            self.0.request.header_or_empty("x-appwrite-jwt").to_owned()
        }
    }

    pub fn executions_retention_count(&self) -> i64 {
        self.0
            .state
            .hooks
            .plan(self.0)
            .and_then(|plan| plan.get("executionsRetentionCount").and_then(Value::as_i64))
            .unwrap_or(100)
    }

    /// The caller needs acknowledgement before it can return an accepted execution.
    pub fn publisher(&self) -> &crate::queue::Publisher {
        &self.0.state.publisher
    }

    pub fn execution_publish_failed(&self, step: &'static str) {
        tracing::error!(step, "execution publish failed");
        self.0
            .state
            .telemetry
            .counter("functions.execution.publish.failures", None, None)
            .add(1, &[("step", utopia_telemetry::Value::from(step))]);
    }
}
