//! PHP: `src/Appwrite/Bus/Listeners/Errors.php`.

use md5::{Digest, Md5};
use serde_json::{Map, Value, json};
use utopia_database::datetime;

use crate::Result;
use crate::bus::events::ExecutionCompleted;
use crate::bus::{Event, EventType, Listener, event};
use crate::platform::{BoxFuture, Context};

/// How much of the error output is reported, from its end: the error a runtime caught is the last
/// thing it wrote.
const TAIL: usize = 64 * 1024;

/// Reports failed executions to Errors.
pub struct Errors;

impl Listener for Errors {
    fn name(&self) -> &'static str {
        "errors"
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
            let state = &context.state;
            if !state.config.products.iter().any(|(name, on)| *name == "errors" && *on) {
                return Ok(());
            }
            let Some(message) = message(event) else { return Ok(()) };
            super::publish(state, &state.config.queue_errors, message).await
        })
    }
}

/// The `v1-errors` message of a failed execution or of one that wrote to stderr.
fn message(event: &ExecutionCompleted) -> Option<Value> {
    let ExecutionCompleted { project, execution, runtime, .. } = event;
    let text = |key: &str| execution[key].as_str().unwrap_or_default();
    let (status, errors) = (text("status"), text("errors"));
    if (status != "failed" && errors.is_empty()) || project["services"]["errors"] == false {
        return None;
    }
    let message = if errors.is_empty() {
        format!("The execution failed with status code {}.", execution["responseStatusCode"].as_i64().unwrap_or(0))
    } else {
        let mut start = errors.len().saturating_sub(TAIL);
        while !errors.is_char_boundary(start) {
            start += 1;
        }
        errors[start..].to_owned()
    };
    let tags: Map<String, Value> = [("trigger", text("trigger")), ("runtime", runtime.as_str())]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| (key.to_owned(), json!(value)))
        .collect();
    let sequence = match &project["$sequence"] {
        Value::String(sequence) => sequence.clone(),
        sequence => sequence.to_string(),
    };
    Some(json!({
        "project": {"$id": project["$id"], "$sequence": sequence},
        "event": {
            // A retried execution makes the same event, which the errors worker stores once.
            "event_id": hex::encode(Md5::digest(text("$id").as_bytes())),
            "timestamp": datetime::now(),
            "level": if status == "failed" { "error" } else { "warning" },
            "platform": runtime.split('-').next().unwrap_or_default(),
            "message": message,
            "transaction": text("requestPath"),
            "release": text("deploymentId"),
            "tags": tags,
            "resource_type": if text("resourceType") == "sites" { "site" } else { "function" },
            "resource_id": text("resourceId"),
            "execution_id": text("$id"),
        },
        "receivedAt": datetime::now(),
        "client": {"ipHash": "", "userAgent": "", "country": ""},
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(execution: Value) -> ExecutionCompleted {
        ExecutionCompleted {
            project: json!({"$id": "p1", "$sequence": "1"}),
            execution,
            memory: 512,
            cpus: 0.5,
            runtime: "node-22".to_owned(),
        }
    }

    #[test]
    fn a_failed_execution_is_reported_with_its_deployment_as_release() {
        let message = message(&event(json!({
            "$id": "e1", "resourceType": "functions", "resourceId": "f1", "deploymentId": "d1",
            "trigger": "http", "status": "failed", "errors": "Error: boom\n    at main (index.js:1:1)",
        })))
        .unwrap();
        assert_eq!(message["project"], json!({"$id": "p1", "$sequence": "1"}));
        let reported = &message["event"];
        assert_eq!(reported["event_id"], hex::encode(Md5::digest(b"e1")));
        assert_eq!((&reported["level"], &reported["platform"]), (&json!("error"), &json!("node")));
        assert_eq!((&reported["release"], &reported["resource_type"]), (&json!("d1"), &json!("function")));
        assert_eq!((&reported["resource_id"], &reported["execution_id"]), (&json!("f1"), &json!("e1")));
        assert_eq!(reported["tags"], json!({"trigger": "http", "runtime": "node-22"}));
    }

    #[test]
    fn only_failures_and_error_output_are_reported() {
        assert!(message(&event(json!({"$id": "e1", "status": "completed", "errors": ""}))).is_none());
        let noisy = message(&event(json!({"$id": "e1", "status": "completed", "errors": "warn"}))).unwrap();
        assert_eq!(noisy["event"]["level"], "warning");
        let mut off = event(json!({"$id": "e1", "status": "failed"}));
        off.project["services"] = json!({"errors": false});
        assert!(message(&off).is_none());
    }
}
