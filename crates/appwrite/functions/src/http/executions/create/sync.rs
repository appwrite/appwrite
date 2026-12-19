//! Synchronous executions (Executions/Create.php after the `$async` branch): the function runs on
//! the executor while the request waits.

use std::sync::OnceLock;
use std::time::Instant;

use appwrite_core::event::{self, Metric};
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result, unported};
use appwrite_executor::{ExecutionRequest, Executor, ExecutorError};
use appwrite_runtimes::specification;
use serde_json::{Map, Value, json};
use utopia_database::{Document, datetime};
use utopia_http::{Response, StatusCode};

use super::{RUNTIMES, message};
use crate::unported::Unported;
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::database::documents::{Attributes, sequence_text};

/// `APP_FUNCTION_LOG_LENGTH_LIMIT` and `APP_FUNCTION_ERROR_LENGTH_LIMIT`.
const OUTPUT_LIMIT: usize = 1_000_000;
/// `requestTimeout: 30`: how long the request waits for the executor.
const REQUEST_TIMEOUT: u64 = 30;
/// `APP_VERSION_STABLE`.
const VERSION: &str = appwrite_core::VERSION;
/// `FUNCTION_ALLOWLIST_HEADERS_RESPONSE`.
const RESPONSE_HEADERS: [&str; 2] = ["content-type", "content-length"];

/// Whether the first `Accept` type PHP acts on asks for a multipart reply.
pub(super) fn multipart_reply(accept: &str) -> bool {
    for kind in accept.split(", ") {
        if kind.starts_with("application/json") || kind.starts_with("application/*") {
            return false;
        }
        if kind.starts_with("multipart/form-data") || kind.starts_with("multipart/*") {
            return true;
        }
    }
    false
}

/// Keeps the last bytes of `text` within the limit, behind PHP's warning.
fn truncate(kind: &str, text: &str) -> String {
    if text.len() <= OUTPUT_LIMIT {
        return text.to_owned();
    }
    let warning = format!("[WARNING] {kind} truncated. The output exceeded {OUTPUT_LIMIT} characters.\n");
    let mut start = text.len().saturating_sub(OUTPUT_LIMIT.saturating_sub(warning.len()));
    while !text.is_char_boundary(start) {
        start += 1;
    }
    format!("{warning}{}", &text[start..])
}

fn executor(context: &Context) -> &'static Executor {
    static EXECUTOR: OnceLock<Executor> = OnceLock::new();
    let config = &context.state.config;
    EXECUTOR.get_or_init(|| Executor::new(config.executor_host.clone(), config.executor_secret.clone()))
}

fn text(document: &Document, key: &str) -> Value {
    Value::String(document.string(key).unwrap_or_default())
}

fn variables(context: &Context, function: &Document, deployment: &Document, job: &Value) -> Map<String, Value> {
    let version = function.string("version").unwrap_or_else(|| "v2".into());
    let headers = &job["headers"];
    let mut vars = Map::new();
    if version == "v2" {
        vars.insert("APPWRITE_FUNCTION_TRIGGER".into(), headers["x-appwrite-trigger"].clone());
        vars.insert("APPWRITE_FUNCTION_DATA".into(), job["body"].clone());
        vars.insert("APPWRITE_FUNCTION_USER_ID".into(), headers["x-appwrite-user-id"].clone());
        vars.insert("APPWRITE_FUNCTION_JWT".into(), headers["x-appwrite-user-jwt"].clone());
    }
    for key in ["varsProject", "vars"] {
        for var in function.documents(key).unwrap_or_default() {
            vars.insert(var.string_or_empty("key"), text(&var, "value"));
        }
    }
    let config = &context.state.config;
    let protocol = if config.force_https { "https" } else { "http" };
    let hostname = config.platform["apiHostname"].as_str().unwrap_or_default();
    let runtime = RUNTIMES.get(&version, &function.string_or_empty("runtime"));
    let spec = specification(&function.string_or_empty("runtimeSpecification"));
    for (key, value) in [
        ("APPWRITE_FUNCTION_API_ENDPOINT", json!(format!("{protocol}://{hostname}/v1"))),
        ("APPWRITE_FUNCTION_ID", json!(function.id())),
        ("APPWRITE_FUNCTION_NAME", text(function, "name")),
        ("APPWRITE_FUNCTION_DEPLOYMENT", json!(deployment.id())),
        ("APPWRITE_FUNCTION_PROJECT_ID", json!(context.project.id)),
        ("APPWRITE_FUNCTION_RUNTIME_NAME", json!(runtime.map_or("", |r| r.name))),
        ("APPWRITE_FUNCTION_RUNTIME_VERSION", json!(runtime.map_or("", |r| r.version))),
        ("APPWRITE_FUNCTION_CPUS", json!(spec.cpus)),
        ("APPWRITE_FUNCTION_MEMORY", json!(spec.memory)),
        ("APPWRITE_VERSION", json!(VERSION)),
        ("APPWRITE_REGION", text(&context.project.document, "region")),
        ("APPWRITE_DEPLOYMENT_TYPE", text(deployment, "type")),
        ("APPWRITE_VCS_REPOSITORY_ID", text(deployment, "providerRepositoryId")),
        ("APPWRITE_VCS_REPOSITORY_NAME", text(deployment, "providerRepositoryName")),
        ("APPWRITE_VCS_REPOSITORY_OWNER", text(deployment, "providerRepositoryOwner")),
        ("APPWRITE_VCS_REPOSITORY_URL", text(deployment, "providerRepositoryUrl")),
        ("APPWRITE_VCS_REPOSITORY_BRANCH", text(deployment, "providerBranch")),
        ("APPWRITE_VCS_REPOSITORY_BRANCH_URL", text(deployment, "providerBranchUrl")),
        ("APPWRITE_VCS_COMMIT_HASH", text(deployment, "providerCommitHash")),
        ("APPWRITE_VCS_COMMIT_MESSAGE", text(deployment, "providerCommitMessage")),
        ("APPWRITE_VCS_COMMIT_URL", text(deployment, "providerCommitUrl")),
        ("APPWRITE_VCS_COMMIT_AUTHOR_NAME", text(deployment, "providerCommitAuthor")),
        ("APPWRITE_VCS_COMMIT_AUTHOR_URL", text(deployment, "providerCommitAuthorUrl")),
        ("APPWRITE_VCS_ROOT_DIRECTORY", text(deployment, "providerRootDirectory")),
    ] {
        vars.insert(key.into(), value);
    }
    vars
}

// Deployments::startCommand($deployment, $default) for a non-v2 function, else no command.
fn runtime_entrypoint(function: &Document, deployment: &Document, default: &str) -> String {
    if function.string("version").unwrap_or_else(|| "v2".into()) == "v2" {
        return String::new();
    }
    let custom = deployment.string_or_empty("startCommand");
    let command = if custom.is_empty() || custom == default {
        default.to_owned()
    } else {
        let escaped = custom.replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$");
        format!("cd /usr/local/server/src/function/ && {escaped}")
    };
    format!("nohup helpers/start.sh \"{command}\"")
}

fn name_values(headers: &Map<String, Value>, only: Option<&[&str]>) -> Vec<Value> {
    headers
        .iter()
        .filter(|(name, _)| only.is_none_or(|list| list.contains(&name.to_ascii_lowercase().as_str())))
        .map(|(name, value)| json!({"name": name, "value": value}))
        .collect()
}

pub(super) async fn run(
    context: &mut Context,
    function: &Document,
    deployment: &Document,
    job: &mut Value,
) -> Result<Response> {
    // The executor would run the customer's code: never for a copy.
    if context.state.is_shadow() || appwrite_core::shadow::dry_run().is_some() {
        return Err(unported::refuse(context, Unported::ExecutionForm));
    }
    let version = function.string("version").unwrap_or_else(|| "v2".into());
    let runtime =
        RUNTIMES.get(&version, &function.string_or_empty("runtime")).ok_or_else(|| Error::internal("runtime"))?;
    let spec = specification(&function.string_or_empty("runtimeSpecification"));
    let body = job["body"].as_str().unwrap_or_default().to_owned();
    let headers = job["headers"].as_object().cloned().unwrap_or_default();
    let request = ExecutionRequest {
        project_id: context.project.id.clone(),
        deployment_id: deployment.id().to_owned(),
        body: (!body.is_empty()).then_some(body),
        variables: variables(context, function, deployment, job),
        timeout: function.get("timeout").map_or(0, utopia_database::value::to_long).max(0) as u64,
        image: runtime.image.clone(),
        source: deployment.string_or_empty("buildPath"),
        entrypoint: deployment.string_or_empty("entrypoint"),
        version,
        path: job["path"].as_str().unwrap_or("/").to_owned(),
        method: job["method"].as_str().unwrap_or("POST").to_owned(),
        headers,
        cpus: spec.cpus,
        memory: spec.memory,
        logging: function.get("logging").is_none_or(|v| utopia_database::value::to_plain(v).truthy()),
        runtime_entrypoint: runtime_entrypoint(function, deployment, runtime.start_command),
        request_timeout: Some(REQUEST_TIMEOUT),
    };

    let id = job["execution"]["$id"].as_str().unwrap_or_default().to_owned();
    context.event_param("functionId", function.id());
    context.event_param("executionId", &id);
    job["execution"]["status"] = json!("processing");

    // From here the function runs: PHP must not run it again.
    context.commit();
    let start = Instant::now();
    let result = executor(context).create_execution(request).await;
    let duration = start.elapsed().as_secs_f64();

    let project = job["project"].clone();
    let execution = &mut job["execution"];
    execution["duration"] = json!(duration);
    let mut reply = Map::new();
    let mut timeout = false;
    match result {
        Ok(answer) => {
            let status = if answer.status_code >= 500 { "failed" } else { "completed" };
            execution["status"] = json!(status);
            execution["responseStatusCode"] = json!(answer.status_code);
            execution["responseHeaders"] = Value::Array(name_values(&answer.headers, Some(&RESPONSE_HEADERS)));
            execution["logs"] = json!(truncate("Logs", &answer.logs));
            execution["errors"] = json!(truncate("Errors", &answer.errors));
            reply = answer.headers;
            execution["responseBody"] = json!(answer.body);
        }
        Err(error) => {
            timeout = matches!(error, ExecutorError::Timeout(_));
            let (message, code) = if timeout {
                (Error::new(ErrorType::FunctionSynchronousTimeout).to_string(), 408)
            } else {
                error.execution_error()
            };
            execution["status"] = json!("failed");
            execution["responseStatusCode"] = json!(500);
            execution["errors"] = json!(format!("{message}\nError Code: {code}"));
        }
    }
    // ExecutionCompleted carries the execution as it stands before the body and headers below.
    let body = execution.as_object_mut().and_then(|e| e.remove("responseBody")).unwrap_or_else(|| json!(""));
    execution["$updatedAt"] = json!(datetime::now());
    let snapshot = json!({"project": project, "execution": execution.clone()});
    let usage = usage(context, function, execution, spec.memory, spec.cpus);
    let config = &context.state.config;
    let publisher = &context.state.publisher;
    for (queue, message) in [(&config.queue_executions, snapshot), (&config.queue_usage, usage)] {
        if publisher.publish_value(queue, message).await.is_err() {
            tracing::error!(execution_id = id, "execution completion publish failed");
        }
    }
    if timeout {
        return Err(Error::new(ErrorType::FunctionSynchronousTimeout));
    }

    reply.insert("x-appwrite-execution-id".into(), json!(id));
    let execution = &mut job["execution"];
    execution["responseBody"] = body;
    execution["responseHeaders"] = Value::Array(name_values(&reply, None));
    let utopia_database::Value::Array(fields) = utopia_database::Value::from_json(execution) else {
        return Err(Error::internal("Invalid execution document"));
    };
    let document = Document::new(fields)?;
    if context.state.config.executions_limit_on_route && retention(context) {
        let delete = json!({
            "project": message::project(context),
            "type": "executionsLimit",
            "document": null,
            "resource": sequence_text(function),
            "resourceType": "functions",
            "datetime": null
        });
        if context.state.publisher.publish_value(&context.state.config.queue_deletes, delete).await.is_err() {
            tracing::error!(execution_id = id, "execution retention publish failed");
        }
    }
    let mut response = model::one(context, &EXECUTION, &document, &[])?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

fn retention(context: &Context) -> bool {
    !context.project.is_console()
        && context
            .state
            .hooks
            .plan(context)
            .and_then(|plan| plan.get("executionsRetentionCount").and_then(Value::as_i64))
            .unwrap_or(100)
            > 0
}

/// Usage/Listener `handleExecutionCompleted`.
fn usage(context: &Context, function: &Document, execution: &Value, memory: i64, cpus: f64) -> Value {
    let duration = execution["duration"].as_f64().unwrap_or(0.0);
    let compute = (duration * 1000.0) as i64;
    let mb_seconds = (memory as f64 * duration * cpus) as i64;
    let metric = |key: &str, value: i64| Metric {
        key: key.to_owned(),
        value,
        path: execution["requestPath"].as_str().unwrap_or_default().to_owned(),
        method: execution["requestMethod"].as_str().unwrap_or_default().to_owned(),
        status: execution["responseStatusCode"].as_u64().unwrap_or(0) as u16,
        service: String::new(),
        resource_type: "function".to_owned(),
        resource_id: function.id().to_owned(),
        resource_internal_id: sequence_text(function),
        resource_path: String::new(),
        team_id: String::new(),
        team_internal_id: String::new(),
        country: String::new(),
        region: context.state.config.region.clone(),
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
    event::usage_message(context.project.trimmed_payload(), &metrics)
}
