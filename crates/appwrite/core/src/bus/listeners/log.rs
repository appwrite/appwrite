//! PHP: `src/Appwrite/Bus/Listeners/Log.php`.

use serde_json::{Value, json};

use crate::Result;
use crate::bus::events::{ExecutionCompleted, ExecutionScheduled};
use crate::bus::{Event, EventType, Listener, event};
use crate::platform::{BoxFuture, Context, State};

/// Sends executions to the queue that stores their logs.
pub struct Log;

impl Listener for Log {
    fn name(&self) -> &'static str {
        "log"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<ExecutionCompleted>(), event::<ExecutionScheduled>()] }
    }

    /// Its one effect is a job, which a shadow process refuses and a dry run records.
    fn shadow(&self) -> bool {
        true
    }

    fn handle<'a>(&'a self, context: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let event = event as &dyn std::any::Any;
            if let Some(ExecutionCompleted { project, execution, .. }) = event.downcast_ref() {
                return publish(&context.state, project, execution, "completion").await;
            }
            if let Some(ExecutionScheduled { project, execution }) = event.downcast_ref() {
                return publish(&context.state, project, execution, "waiting").await;
            }
            Ok(())
        })
    }
}

/// Publishes the execution as it stands. A failure is counted as one of `step`.
async fn publish(state: &State, project: &Value, execution: &Value, step: &'static str) -> Result<()> {
    let message = json!({"project": project, "execution": execution});
    let published = super::publish(state, &state.config.queue_executions, message).await;
    if published.is_err() {
        state.execution_publish_failed(step);
    }
    published
}
