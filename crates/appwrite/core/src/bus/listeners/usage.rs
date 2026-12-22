//! PHP: `src/Appwrite/Bus/Listeners/Usage.php`.

use serde_json::{Value, json};

use crate::Result;
use crate::bus::events::ExecutionCompleted;
use crate::bus::{Event, EventType, Listener, event};
use crate::event::{self, Metric};
use crate::platform::{BoxFuture, Context, State};

/// Records what an execution used.
pub struct Usage;

impl Listener for Usage {
    fn name(&self) -> &'static str {
        "usage"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<ExecutionCompleted>()] }
    }

    /// Its one effect is a job, which a shadow process refuses and a dry run records.
    fn shadow(&self) -> bool {
        true
    }

    fn handle<'a>(&'a self, context: &'a mut Context, event: &'a dyn Event) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let Some(event) = (event as &dyn std::any::Any).downcast_ref() else { return Ok(()) };
            let context = &*context;
            let Some(mut message) = message(event, &context.state.config.region) else { return Ok(()) };
            context.state.hooks.execution_usage(context, &mut message).await;
            publish(&context.state, message).await
        })
    }
}

/// The usage message of a function's execution. A site's has none here: PHP counts only those
/// of sites that render on the server, and under other metrics.
fn message(event: &ExecutionCompleted, region: &str) -> Option<Value> {
    let ExecutionCompleted { project, execution, memory, cpus } = event;
    if execution["resourceType"] != "functions" {
        return None;
    }
    let text = |document: &Value, key: &str| document[key].as_str().unwrap_or_default().to_owned();
    let duration = execution["duration"].as_f64().unwrap_or(0.0);
    let compute = (duration * 1000.0) as i64;
    let mb_seconds = (*memory as f64 * duration * cpus) as i64;
    let metric = |key: &str, value: i64| Metric {
        key: key.to_owned(),
        value,
        path: text(execution, "requestPath"),
        method: text(execution, "requestMethod"),
        status: execution["responseStatusCode"].as_u64().unwrap_or(0) as u16,
        service: String::new(),
        resource_type: "function".to_owned(),
        resource_id: text(execution, "resourceId"),
        resource_internal_id: text(execution, "resourceInternalId"),
        resource_path: String::new(),
        team_id: String::new(),
        team_internal_id: String::new(),
        country: String::new(),
        region: region.to_owned(),
        hostname: String::new(),
        user_agent: String::new(),
        ip: String::new(),
        sdk: String::new(),
        sdk_version: String::new(),
        protocol: String::new(),
        accept: String::new(),
        accept_language: String::new(),
        query_keys: String::new(),
    };
    let metrics = [
        metric("executions", 1),
        metric("functions.executions", 1),
        metric("executions.compute", compute),
        metric("functions.executions.compute", compute),
        metric("executions.mbSeconds", mb_seconds),
        metric("functions.executions.mbSeconds", mb_seconds),
    ];
    // `Project::trimmed_payload`, of the project the event carries.
    let project = json!({
        "$id": text(project, "$id"),
        "$sequence": text(project, "$sequence"),
        "database": text(project, "database"),
    });
    Some(event::usage_message(project, &metrics))
}

/// Publishes the usage of an execution. A failure is counted.
async fn publish(state: &State, message: Value) -> Result<()> {
    let published = super::publish(state, &state.config.queue_usage, message).await;
    if published.is_err() {
        state.execution_publish_failed("completion");
    }
    published
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_function_s_execution_is_counted_as_one() {
        let event = |kind: &str| ExecutionCompleted {
            project: json!({"$id": "p1", "$sequence": "1"}),
            execution: json!({"resourceType": kind, "resourceId": "r1", "duration": 1.5}),
            memory: 512,
            cpus: 0.5,
        };
        let usage = message(&event("functions"), "fra").unwrap();
        assert_eq!(usage["project"], json!({"$id": "p1", "$sequence": "1", "database": ""}));
        assert_eq!(usage["metrics"][5]["value"], 384);
        assert!(message(&event("sites"), "fra").is_none());
    }
}
