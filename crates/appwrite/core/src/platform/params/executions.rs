//! Request services for execution reads and creation.

use super::ActionContext;
use crate::auth::execution_session;
use crate::database::documents::User;
use crate::platform::{ExecutionFailure, ExecutionStatus};
use serde_json::Value;

impl ActionContext<'_> {
    /// Correlation for an executor call. The HTTP layer already resolved the ID used on
    /// the access line and response. Keep trace state local to this request.
    pub fn executor_context(&self) -> (String, String) {
        use crate::request_id;
        use utopia_span::Span;

        let id = request_id::resolve(Some(self.0.request_id()));
        let traceparent = Span::current_traceparent().unwrap_or_else(|| {
            // PHP starts an http.request span even without an incoming trace. Avoid
            // installing a current span in storage shared with other requests.
            let span = Span::new("http.request");
            if let Some(trace) = self.0.request.header(request_id::TRACEPARENT).and_then(request_id::trace_id) {
                span.set("span.trace_id", trace);
            }
            span.traceparent()
        });
        (id, traceparent)
    }

    /// The ClickHouse of the executions, or why there is none.
    pub fn executions(&self) -> &Result<utopia_clickhouse::Client, String> {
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

    /// The user a function runs for: the one the request signed in as, whatever key it sends too.
    pub fn execution_user(&self) -> Option<&User> {
        self.user()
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

    /// Keeps the status a synchronous execution ended with for [`crate::platform::Hooks::measure`].
    pub fn execution_ended(&mut self, failure: Option<ExecutionFailure>) -> &'static str {
        let status = if let Some(failure) = failure {
            tracing::warn!(kind = failure.kind(), "Synchronous function execution failed");
            self.0.extensions.insert(failure);
            "failed"
        } else {
            "completed"
        };
        self.0.extensions.insert(ExecutionStatus(status));
        status
    }

    pub fn execution_publish_failed(&self, step: &'static str) {
        self.0.state.execution_publish_failed(step);
    }
}
