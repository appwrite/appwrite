//! Synchronous executions (Executions/Create.php after the `$async` branch): the function runs on
//! the executor while the request waits.

use std::sync::OnceLock;
use std::time::Instant;

use appwrite_core::bus::events::ExecutionCompleted;
use appwrite_core::platform::{ActionContext, ExecutionFailure};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_executor::{ExecutionRequest, Executor, ExecutorError};
use appwrite_runtimes::specification;
use php_std::json::ErrorCode;
use serde_json::{Map, Value, json};
use utopia_database::{Document, datetime};
use utopia_http::{Response, StatusCode};

use super::{retain_executions, runtimes};
use crate::unported::Unported;
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::database::documents::Attributes;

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

fn executor(context: &ActionContext<'_>) -> &'static Executor {
    static EXECUTOR: OnceLock<Executor> = OnceLock::new();
    let config = context.config();
    EXECUTOR.get_or_init(|| Executor::new(config.executor_host.clone(), config.executor_secret.expose().clone()))
}

fn text(document: &Document, key: &str) -> Value {
    Value::String(document.string(key).unwrap_or_default())
}

fn variables(
    context: &ActionContext<'_>,
    function: &Document,
    deployment: &Document,
    job: &Value,
) -> Map<String, Value> {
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
    let config = context.config();
    let protocol = if config.force_https { "https" } else { "http" };
    let hostname = config.platform["apiHostname"].as_str().unwrap_or_default();
    let runtime = runtimes(context).get(&version, &function.string_or_empty("runtime"));
    let spec = specification(&function.string_or_empty("runtimeSpecification"));
    for (key, value) in [
        ("APPWRITE_FUNCTION_API_ENDPOINT", json!(format!("{protocol}://{hostname}/v1"))),
        ("APPWRITE_FUNCTION_ID", json!(function.id())),
        ("APPWRITE_FUNCTION_NAME", text(function, "name")),
        ("APPWRITE_FUNCTION_DEPLOYMENT", json!(deployment.id())),
        ("APPWRITE_FUNCTION_PROJECT_ID", json!(context.project().id)),
        ("APPWRITE_FUNCTION_RUNTIME_NAME", json!(runtime.map_or("", |r| r.name))),
        ("APPWRITE_FUNCTION_RUNTIME_VERSION", json!(runtime.map_or("", |r| r.version))),
        ("APPWRITE_FUNCTION_CPUS", if spec.cpus.fract() == 0.0 { json!(spec.cpus as i64) } else { json!(spec.cpus) }),
        ("APPWRITE_FUNCTION_MEMORY", json!(spec.memory)),
        ("APPWRITE_VERSION", json!(VERSION)),
        ("APPWRITE_REGION", text(&context.project().document, "region")),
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
    context: &mut ActionContext<'_>,
    function: &Document,
    deployment: &Document,
    mut job: Value,
) -> Result<Response> {
    // The executor would run the customer's code: never for a copy.
    if context.is_shadow() || appwrite_core::shadow::dry_run().is_some() {
        return Err(context.refuse(Unported::ExecutionForm));
    }
    let version = function.string("version").unwrap_or_else(|| "v2".into());
    let runtime = runtimes(context)
        .get(&version, &function.string_or_empty("runtime"))
        .ok_or_else(|| Error::internal("runtime"))?;
    let spec = specification(&function.string_or_empty("runtimeSpecification"));
    let variables = variables(context, function, deployment, &job);
    // Taken, not copied: the request waits with it while the function runs.
    let body = match job["body"].take() {
        Value::String(body) => body,
        _ => String::new(),
    };
    let headers = job["headers"].as_object().cloned().unwrap_or_default();
    let request = ExecutionRequest {
        project_id: context.project().id.clone(),
        deployment_id: deployment.id().to_owned(),
        body: (!body.is_empty()).then_some(body),
        variables,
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
        runtime_entrypoint: runtime_entrypoint(
            function,
            deployment,
            runtime.function_start_command(&function.string_or_empty("framework")),
        ),
        request_timeout: Some(REQUEST_TIMEOUT),
    };

    let id = job["execution"]["$id"].as_str().unwrap_or_default().to_owned();
    context.event_param("functionId", function.id());
    context.event_param("executionId", &id);
    job["execution"]["status"] = json!("processing");

    // From here the function runs: PHP must not run it again.
    context.commit();
    let start = Instant::now();
    let result = executor(context).for_request(context.executor_context()).create_execution(request).await;
    let duration = start.elapsed().as_secs_f64();

    let mut execution = job["execution"].take();
    execution["duration"] = json!(duration);
    let mut reply = Map::new();
    let mut body = Vec::new();
    let failure = match result {
        Ok(answer) => {
            execution["responseStatusCode"] = json!(answer.status_code);
            execution["responseHeaders"] = Value::Array(name_values(&answer.headers, Some(&RESPONSE_HEADERS)));
            execution["logs"] = json!(truncate("Logs", &answer.logs));
            execution["errors"] = json!(truncate("Errors", &answer.errors));
            reply = answer.headers;
            body = answer.body;
            if answer.missing_status {
                Some(ExecutionFailure::Parse)
            } else {
                (answer.status_code >= 500).then_some(ExecutionFailure::Function5xx)
            }
        }
        Err(error) => {
            let kind = match error {
                ExecutorError::Timeout(_) => ExecutionFailure::Timeout,
                ExecutorError::Transport(_) => ExecutionFailure::Transport,
                ExecutorError::Http { status: 0, .. } => ExecutionFailure::Parse,
                ExecutorError::Http { .. } => ExecutionFailure::RunnerHttp,
            };
            let (message, code) = if kind == ExecutionFailure::Timeout {
                (Error::new(ErrorType::FunctionSynchronousTimeout).message.into_owned(), 408)
            } else {
                error.execution_error()
            };
            execution["responseStatusCode"] = json!(500);
            execution["errors"] = json!(format!("{message}\nError Code: {code}"));
            Some(kind)
        }
    };
    execution["status"] = json!(context.execution_ended(failure));
    // ExecutionCompleted carries the execution as it stands before the body and headers below.
    if let Some(execution) = execution.as_object_mut() {
        execution.remove("responseBody");
    }
    execution["$updatedAt"] = json!(datetime::now());
    let project = job["project"].take();
    let completed = ExecutionCompleted { project, execution, memory: spec.memory, cpus: spec.cpus };
    context.dispatch(&completed).await;
    if failure == Some(ExecutionFailure::Timeout) {
        return Err(Error::new(ErrorType::FunctionSynchronousTimeout));
    }

    retain_executions(context, function).await;

    // The function has run and is recorded: output JSON cannot carry fails the answer only.
    let body = String::from_utf8(body).map_err(|_| {
        Error::with_code(
            ErrorType::GeneralUnknown,
            format!("Failed to parse response: {}", ErrorCode::Utf8.message()),
            400,
        )
    })?;
    reply.insert("x-appwrite-execution-id".into(), json!(id));
    let mut execution = completed.execution;
    execution["responseBody"] = Value::String(body);
    execution["responseHeaders"] = Value::Array(name_values(&reply, None));
    let utopia_database::Value::Array(fields) = utopia_database::Value::from_json(&execution) else {
        return Err(Error::internal("Invalid execution document"));
    };
    let document = Document::new(fields)?;
    let mut response = model::render_one(context.render(), &EXECUTION, &document, &[])?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}
