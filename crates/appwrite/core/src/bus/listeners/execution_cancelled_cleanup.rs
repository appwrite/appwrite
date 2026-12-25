//! PHP: `src/Appwrite/Bus/Listeners/ExecutionCancelledCleanup.php`.

use serde_json::json;

use crate::Result;
use crate::bus::events::ExecutionCancelled;
use crate::bus::{Event, EventType, Listener, event};
use crate::platform::{BoxFuture, Context};

/// Has the worker that stores executions delete a cancelled one, after the insert that may
/// still be on its way.
pub struct ExecutionCancelledCleanup;

impl Listener for ExecutionCancelledCleanup {
    fn name(&self) -> &'static str {
        "executionCancelledCleanup"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<ExecutionCancelled>()] }
    }

    /// Its one effect is a job, which a shadow process refuses and a dry run records.
    fn shadow(&self) -> bool {
        true
    }

    fn handle<'a>(&'a self, context: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let event = event as &dyn std::any::Any;
            let Some(ExecutionCancelled { project, execution }) = event.downcast_ref() else { return Ok(()) };
            let message = json!({"operation": "delete", "project": project, "execution": execution});
            super::publish(&context.state, &context.state.config.queue_executions, message).await
        })
    }
}
