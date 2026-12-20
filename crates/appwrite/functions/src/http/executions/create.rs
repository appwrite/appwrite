//! Immediate synchronous and asynchronous executions (Modules/Functions/Http/Executions/Create.php).

mod message;
mod sync;

use std::sync::OnceLock;

use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{Context, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, unported};
use appwrite_runtimes::RuntimeRegistry;
use serde_json::{Map, Value, json};
use utopia_database::Document;
use utopia_database::validator::authorization::Input;
use utopia_http::{Method, Response, StatusCode};
use utopia_validators::object::{Text, WhiteList, json::Object};

use crate::unported::Unported;

pub const ROUTE: Route = appwrite_core::route! {
    Method::POST, "/v1/functions/:functionId/executions",
    namespace: "functions",
    name: "createExecution",
    sdk: "createExecution",
    scopes: crate::EXECUTIONS_WRITE,
    event: Some("functions.[functionId].executions.[executionId].create"),
    groups: crate::GROUPS,
    labels: Labels {
        before_auth: Some(before_auth),
        usage_resource: "function/{request.functionId}",
        dry_run: true,
        ..crate::LABELS
    },
    action: action,
};

// POST parameters come from the body. Never admit a conflicting query or a partial form.
fn before_auth(context: &mut Context) -> Result<()> {
    let request = &context.request;
    // A multipart parser can return only the fields preceding an incomplete part.
    // Accept the complete JSON object decoded by the same parser as the action.
    if request.header_or_empty("content-type").split(';').next() != Some("application/json") {
        return Err(unported::refuse(context, Unported::ExecutionForm));
    }
    let params = request.payload_params();
    if params.get("scheduledAt").is_some_and(|v| !v.is_null())
        || request.query_params().contains_key("scheduledAt")
        || request.query_params().contains_key("async")
    {
        return Err(unported::refuse(context, Unported::ExecutionForm));
    }
    // Boolean(true) accepts these only. Anything else is PHP's validation error.
    let valid = match params.get("async") {
        None | Some(Value::Null | Value::Bool(_)) => true,
        Some(Value::Number(n)) => matches!(n.as_i64(), Some(0 | 1)),
        Some(Value::String(s)) => matches!(s.as_str(), "true" | "false" | "1" | "0"),
        _ => false,
    };
    // A copy never reaches the executor, and a multipart reply is not rendered here.
    if !valid
        || (!is_async(params.get("async"))
            && (context.state.config.executor_host.is_empty()
                || context.state.is_shadow()
                || appwrite_core::shadow::dry_run().is_some()
                || sync::multipart_reply(request.header_or_empty("accept"))))
    {
        return Err(unported::refuse(context, Unported::ExecutionForm));
    }
    Ok(())
}

// PHP validates with Boolean(true) before strval. JSON floats fail validation.
fn is_async(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(true)) => true,
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        Some(Value::String(s)) => matches!(s.as_str(), "true" | "1"),
        _ => false,
    }
}

struct Form {
    body: String,
    path: String,
    method: String,
    headers: Map<String, Value>,
}

impl Form {
    fn read(context: &Context) -> Result<Self> {
        let body = context.optional_str("body", "", &Text::with_min(10485760, 0))?.unwrap_or_default();
        let path = context.optional_str("path", "/", &Text::new(2048))?.unwrap_or_else(|| "/".into());
        let methods = WhiteList::strict(&["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"]);
        let method = context.optional_str("method", "POST", &methods)?.unwrap_or_default();
        let headers = context.optional("headers", json!([]), &Object { length: 65535 })?;
        let headers = match headers {
            Value::String(s) => serde_json::from_str(&s).map_err(|_| invalid_headers())?,
            Value::Object(map) => map,
            Value::Array(a) if a.is_empty() => Map::new(),
            _ => return Err(invalid_headers()),
        };
        validate(&headers)?;
        Ok(Self { body, path, method, headers })
    }
}

// Functions/Validator/Headers.php. PHP turns integer string keys into non-string keys.
fn validate(headers: &Map<String, Value>) -> Result<()> {
    if headers.len() > 100 {
        return Err(invalid_headers());
    }
    let mut size = 0;
    for (name, value) in headers {
        if value.is_array() || value.is_object() {
            return Err(invalid_headers());
        }
        let value = php_std::value::to_string(value).unwrap_or_default();
        size += name.len() + value.len();
        if size >= 16384
            || name.is_empty()
            || name.starts_with('-')
            || name.ends_with('-')
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || name.parse::<i64>().is_ok_and(|n| n.to_string() == *name)
            || name.to_ascii_lowercase().starts_with("x-appwrite-")
            || value.bytes().any(|c| c.is_ascii_control() && c != b'\t')
        {
            return Err(invalid_headers());
        }
    }
    Ok(())
}

fn invalid_headers() -> Error {
    Error::with_message(
        ErrorType::GeneralArgumentInvalid,
        "Headers must contain at most 100 keys and 16384 bytes in total. Valid key chars are a-z, A-Z, 0-9, and hyphen. Keys can't start or end with a hyphen, or start with \"x-appwrite\". Values can't be arrays or objects, or contain control characters other than tab.",
    )
}

fn runtimes(context: &Context) -> &'static RuntimeRegistry {
    static RUNTIMES: OnceLock<RuntimeRegistry> = OnceLock::new();
    RUNTIMES.get_or_init(|| RuntimeRegistry::for_host(&context.state.config.functions_runtimes))
}

async fn deployment(context: &mut Context, function: &Document) -> Result<Document> {
    let version = function.string("version").unwrap_or_else(|| "v2".into());
    let runtime = function.string_or_empty("runtime");
    if runtimes(context).get(&version, &runtime).is_none() {
        return Err(Error::with_message(
            ErrorType::FunctionRuntimeUnsupported,
            format!("Runtime \"{runtime}\" is not supported"),
        ));
    }
    let id = function.string_or_empty("deploymentId");
    let missing = || {
        Error::with_message(
            ErrorType::DeploymentNotFound,
            "Deployment not found. Create a deployment before trying to execute a function",
        )
    };
    if id.is_empty() {
        return Err(missing());
    }
    let db = context.db()?;
    let deployment = context.authorization.skip(db.get_document("deployments", &id, Vec::new(), false)).await?;
    if deployment.is_empty() || deployment.string_or_empty("resourceId") != function.id() {
        return Err(missing());
    }
    if deployment.string_or_empty("status") != "ready" {
        return Err(Error::new(ErrorType::BuildNotReady));
    }
    if !context.authorization.is_valid(&Input::new("execute", function.strings("execute"))) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
    }
    Ok(deployment)
}

fn lost(context: &Context, step: &'static str) {
    tracing::error!(step, "execution publish failed");
    context
        .state
        .telemetry
        .counter("functions.execution.publish.failures", None, None)
        .add(1, &[("step", utopia_telemetry::Value::from(step))]);
}

async fn retain_executions(context: &Context, function: &Document) {
    let config = &context.state.config;
    let retention = config.executions_limit_on_route
        && !context.project.is_console()
        && context
            .state
            .hooks
            .plan(context)
            .and_then(|plan| plan.get("executionsRetentionCount").and_then(Value::as_i64))
            .unwrap_or(100)
            > 0;

    if retention {
        let delete = json!({
            "project": message::project(context),
            "type": "executionsLimit",
            "document": null,
            "resource": sequence_text(function),
            "resourceType": "functions",
            "datetime": null
        });
        if context.state.publisher.publish_value(&config.queue_deletes, delete).await.is_err() {
            lost(context, "retention");
        }
    }
}

async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let function_id = context.required_str("functionId", &appwrite_core::validators::uid_for(&db))?;
    let form = Form::read(context)?;

    let function = super::load(context, &db, &function_id).await?;
    let deployment = deployment(context, &function).await?;

    let immediate = is_async(context.request.payload_params().get("async"));
    let mut job = message::build(context, &function, &deployment, form).await;
    if !immediate {
        return sync::run(context, &function, &deployment, &mut job).await;
    }
    let execution = &job["execution"];
    let utopia_database::Value::Array(fields) = utopia_database::Value::from_json(execution) else {
        return Err(Error::internal("Invalid execution document"));
    };
    let document = Document::new(fields)?;
    let mut response = model::one(context, &EXECUTION, &document, &[])?;
    response.set_status(StatusCode::ACCEPTED);
    let id = document.id().to_owned();
    context.event_param("functionId", function.id());
    context.event_param("executionId", &id);
    let snapshot = json!({"project": job["project"], "execution": execution});

    // The broker may have accepted the job even when it did not acknowledge it.
    context.commit();
    let state = &context.state;
    let config = &state.config;
    if state.publisher.publish_value(&config.queue_functions, job).await.is_err() {
        lost(context, "uncertain");
        return Err(Error::internal("Could not enqueue function execution"));
    }
    if state.publisher.publish_value(&config.queue_executions, snapshot).await.is_err() {
        lost(context, "waiting");
    }
    retain_executions(context, &function).await;

    Ok(response)
}
