use std::future::Future;

use crate::config::Config;
use crate::events::ProjectContext;

/// Decides whether a run taken from the queue may start.
pub trait RunPolicy: Send + Sync {
    /// Called before each event and scheduled run, once per subscribed function for an event.
    ///
    /// `Ok(Some(reason))` skips the run and records the reason on the span: `execution.skipped` for
    /// a scheduled run, `event.subscriber.skipped.<functionId>` for an event's. `Err` does not start
    /// the run and returns the message to the queue.
    ///
    /// A delayed execution is a scheduled run that already has an execution: skipped, it is marked as
    /// failed, and after an `Err` it starts anyway, with the error on the span as
    /// `execution.policy.error`.
    fn before_run(
        &self,
        project: &ProjectContext,
        function_id: &str,
    ) -> impl Future<Output = Result<Option<String>, String>> + Send;

    /// Called before each async run created through the API, which checked it then. Only what may
    /// change while the run waits needs an answer here; every run may start unless overridden.
    ///
    /// Its answers are handled as those for a delayed execution.
    fn before_api_run(
        &self,
        _project: &ProjectContext,
        _function_id: &str,
    ) -> impl Future<Output = Result<Option<String>, String>> + Send {
        async { Ok(None) }
    }
}

/// Standard Appwrite policy: every run may start.
#[derive(Debug, Clone, Copy)]
pub struct DefaultRunPolicy;

impl RunPolicy for DefaultRunPolicy {
    async fn before_run(&self, _project: &ProjectContext, _function_id: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
}

/// Read-only context handed to a custom [`RunPolicy`] builder in [`crate::run_with`].
pub struct PolicyContext<'a> {
    /// Loaded runtime configuration.
    pub config: &'a Config,
    /// Resolved platform table namespace (e.g. `_console`).
    pub platform_namespace: &'a str,
    /// Resolved console database DSN.
    pub console_dsn: &'a str,
}
