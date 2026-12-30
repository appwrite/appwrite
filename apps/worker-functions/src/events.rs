//! Wire-compatible queue messages, header allowlists, log truncation, redelivery tracking,
//! wildcard event expansion, and Realtime pub/sub publishing.

use std::collections::HashMap;
use std::sync::Arc;

use appwrite_errors::event::{Client, Event, Level, Message, Project as ErrorsProject};
use md5::{Digest, Md5};
use php_std::Value as PhpValue;
use redis::aio::ConnectionManager;
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utopia_cache::Cache;
use utopia_queue::Publisher;
use utopia_span::Span;

use crate::config::Config;
use crate::runtimes::Specification;

/// `APP_FUNCTION_LOG_LENGTH_LIMIT` / `APP_FUNCTION_ERROR_LENGTH_LIMIT` (`APP_LOG_LENGTH_LIMIT`).
pub const LOG_LENGTH_LIMIT: usize = 1_000_000;

/// `FUNCTION_ALLOWLIST_HEADERS_REQUEST`.
pub const ALLOWLIST_HEADERS_REQUEST: &[&str] =
    &["content-type", "agent", "content-length", "host", "x-appwrite-client-ip"];

/// `FUNCTION_ALLOWLIST_HEADERS_RESPONSE`.
pub const ALLOWLIST_HEADERS_RESPONSE: &[&str] = &["content-type", "content-length"];

/// How much of a failed execution's error output goes to `v1-errors`, from its end.
const ERROR_TAIL: usize = 64 * 1024;

/// `Appwrite\Event\Redelivery::TTL` (7 days).
pub const REDELIVERY_TTL_SECS: i64 = 60 * 60 * 24 * 7;

/// `Appwrite\Event\Message\ProjectContext`.
#[derive(Debug, Clone, Default)]
pub struct ProjectContext {
    pub id: String,
    pub sequence: String,
    pub team_id: String,
    pub team_internal_id: String,
    pub created_at: String,
    pub region: String,
    pub database: String,
    pub parent_internal_id: String,
    pub parent_id: String,
    pub environment_id: String,
    pub read_permissions: Vec<String>,
}

impl ProjectContext {
    pub fn from_json(value: &Value) -> Self {
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        let mut read_permissions = vec_of_strings(obj.get("readPermissions"));
        if read_permissions.is_empty()
            && let Some(Value::Array(perms)) = obj.get("$permissions")
        {
            for p in perms {
                if let Some(s) = p.as_str()
                    && let Some(role) = s.strip_prefix("read(\"").and_then(|r| r.strip_suffix("\")"))
                {
                    read_permissions.push(role.to_owned());
                }
            }
        }
        Self {
            id: val_str(obj.get("$id")),
            sequence: val_str(obj.get("$sequence")),
            team_id: val_str(obj.get("teamId")),
            team_internal_id: val_str(obj.get("teamInternalId")),
            created_at: val_str(obj.get("$createdAt")),
            region: val_str(obj.get("region")),
            database: val_str(obj.get("database")),
            parent_internal_id: val_str(obj.get("parentInternalId")),
            parent_id: val_str(obj.get("parentId")),
            environment_id: val_str(obj.get("environmentId")),
            read_permissions,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    pub fn is_console(&self) -> bool {
        self.id == "console"
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        for (k, v) in [
            ("$id", &self.id),
            ("$sequence", &self.sequence),
            ("teamId", &self.team_id),
            ("teamInternalId", &self.team_internal_id),
            ("$createdAt", &self.created_at),
            ("region", &self.region),
            ("database", &self.database),
            ("parentInternalId", &self.parent_internal_id),
            ("parentId", &self.parent_id),
            ("environmentId", &self.environment_id),
        ] {
            if !v.is_empty() {
                map.insert(k.to_owned(), Value::String(v.clone()));
            }
        }
        if !self.read_permissions.is_empty() {
            map.insert(
                "readPermissions".to_owned(),
                Value::Array(self.read_permissions.iter().cloned().map(Value::String).collect()),
            );
        }
        Value::Object(map)
    }

    pub fn sequence_i64(&self) -> Option<i64> {
        self.sequence.parse::<i64>().ok()
    }
}

/// `Appwrite\Event\Message\UserContext`.
#[derive(Debug, Clone, Default)]
pub struct UserContext {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub email: String,
    pub kind: String,
}

impl UserContext {
    pub fn from_json(value: &Value) -> Self {
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        Self {
            id: val_str(obj.get("$id")),
            sequence: val_str(obj.get("$sequence")),
            name: val_str(obj.get("name")),
            email: val_str(obj.get("email")),
            kind: val_str(obj.get("type")),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
            && self.sequence.is_empty()
            && self.name.is_empty()
            && self.email.is_empty()
            && self.kind.is_empty()
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        for (k, v) in [
            ("$id", &self.id),
            ("$sequence", &self.sequence),
            ("name", &self.name),
            ("email", &self.email),
            ("type", &self.kind),
        ] {
            if !v.is_empty() {
                map.insert(k.to_owned(), Value::String(v.clone()));
            }
        }
        Value::Object(map)
    }
}

/// Deployment snapshot (from enriched `FunctionMessage.deployment` or Project DB).
#[derive(Debug, Clone, Default)]
pub struct DeploymentPayload {
    pub id: String,
    pub sequence: String,
    pub resource_id: String,
    pub status: String,
    pub build_path: String,
    pub entrypoint: String,
    pub start_command: String,
    pub deploy_type: String,
    pub provider_repository_id: String,
    pub provider_repository_name: String,
    pub provider_repository_owner: String,
    pub provider_repository_url: String,
    pub provider_branch: String,
    pub provider_branch_url: String,
    pub provider_commit_hash: String,
    pub provider_commit_message: String,
    pub provider_commit_url: String,
    pub provider_commit_author: String,
    pub provider_commit_author_url: String,
    pub provider_root_directory: String,
}

impl DeploymentPayload {
    pub fn from_json(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let id = val_str(obj.get("$id"));
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            sequence: val_str(obj.get("$sequence")),
            resource_id: val_str(obj.get("resourceId")),
            status: val_str(obj.get("status")),
            build_path: val_str(obj.get("buildPath")),
            entrypoint: val_str(obj.get("entrypoint")),
            start_command: val_str(obj.get("startCommand")),
            deploy_type: val_str(obj.get("type")),
            provider_repository_id: val_str(obj.get("providerRepositoryId")),
            provider_repository_name: val_str(obj.get("providerRepositoryName")),
            provider_repository_owner: val_str(obj.get("providerRepositoryOwner")),
            provider_repository_url: val_str(obj.get("providerRepositoryUrl")),
            provider_branch: val_str(obj.get("providerBranch")),
            provider_branch_url: val_str(obj.get("providerBranchUrl")),
            provider_commit_hash: val_str(obj.get("providerCommitHash")),
            provider_commit_message: val_str(obj.get("providerCommitMessage")),
            provider_commit_url: val_str(obj.get("providerCommitUrl")),
            provider_commit_author: val_str(obj.get("providerCommitAuthor")),
            provider_commit_author_url: val_str(obj.get("providerCommitAuthorUrl")),
            provider_root_directory: val_str(obj.get("providerRootDirectory")),
        })
    }
}

/// Function document needed to run an execution.
#[derive(Debug, Clone, Default)]
pub struct FunctionRecord {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub deployment_id: String,
    pub runtime: String,
    pub version: String,
    pub timeout: u64,
    pub logging: bool,
    pub runtime_specification: String,
    pub scopes: Vec<String>,
    pub vars_project: Vec<(String, String)>,
    pub vars: Vec<(String, String)>,
}

impl FunctionRecord {
    pub fn from_json(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let id = val_str(obj.get("$id"));
        if id.is_empty() {
            return None;
        }
        let version = val_str(obj.get("version"));
        let timeout = obj
            .get("timeout")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
            .unwrap_or(900);
        let logging = obj.get("logging").and_then(Value::as_bool).unwrap_or(true);
        Some(Self {
            id,
            sequence: val_str(obj.get("$sequence")),
            name: val_str(obj.get("name")),
            deployment_id: val_str(obj.get("deploymentId")),
            runtime: val_str(obj.get("runtime")),
            version: if version.is_empty() { "v2".to_owned() } else { version },
            timeout,
            logging,
            runtime_specification: val_str(obj.get("runtimeSpecification")),
            scopes: vec_of_strings(obj.get("scopes")),
            vars_project: parse_var_pairs(obj.get("varsProject")),
            vars: parse_var_pairs(obj.get("vars")),
        })
    }
}

/// Incoming `v1-functions` message (`Appwrite\Event\Message\Func`).
#[derive(Debug, Clone)]
pub struct FunctionMessage {
    pub project: ProjectContext,
    pub user: UserContext,
    pub user_id: String,
    pub function: Option<FunctionRecord>,
    pub function_id: String,
    pub deployment: Option<DeploymentPayload>,
    pub execution: Map<String, Value>,
    pub msg_type: String,
    pub jwt: String,
    pub payload: Value,
    pub events: Vec<String>,
    pub body: String,
    pub path: String,
    pub headers: Map<String, Value>,
    pub method: String,
    pub platform: Map<String, Value>,
    pub event_id: String,
}

impl FunctionMessage {
    pub fn from_json(value: &Value) -> Result<Self, &'static str> {
        let obj = value.as_object().ok_or("Functions worker: missing payload in schedule execution")?;
        if obj.is_empty() {
            return Err("Functions worker: missing payload in schedule execution");
        }
        let project = obj.get("project").map(ProjectContext::from_json).unwrap_or_default();
        let user = obj.get("user").map(UserContext::from_json).unwrap_or_default();
        let function = obj.get("function").and_then(FunctionRecord::from_json);
        let deployment = obj.get("deployment").and_then(DeploymentPayload::from_json);
        let execution = obj.get("execution").and_then(Value::as_object).cloned().unwrap_or_default();
        let headers = obj.get("headers").and_then(Value::as_object).cloned().unwrap_or_default();
        let platform = obj.get("platform").and_then(Value::as_object).cloned().unwrap_or_default();

        Ok(Self {
            project,
            user,
            user_id: val_str(obj.get("userId")),
            function,
            function_id: val_str(obj.get("functionId")),
            deployment,
            execution,
            msg_type: val_str(obj.get("type")),
            jwt: val_str(obj.get("jwt")),
            payload: obj.get("payload").cloned().unwrap_or_else(|| json!([])),
            events: vec_of_strings(obj.get("events")),
            body: val_str(obj.get("body")),
            path: {
                let p = val_str(obj.get("path"));
                if p.is_empty() { "/".to_owned() } else { p }
            },
            headers,
            method: {
                let m = val_str(obj.get("method"));
                if m.is_empty() { "POST".to_owned() } else { m }
            },
            platform,
            event_id: val_str(obj.get("eventId")),
        })
    }

    pub fn execution_id(&self) -> String {
        val_str(self.execution.get("$id"))
    }

    pub fn execution_created_at(&self) -> String {
        val_str(self.execution.get("$createdAt"))
    }

    pub fn schedule_id(&self) -> String {
        val_str(self.execution.get("scheduleId"))
    }
}

/// Drops reserved `x-appwrite-*` headers case-insensitively except names in `keep` (matched exactly).
pub fn strip_reserved_headers(headers: &Map<String, Value>, keep: &[&str]) -> Map<String, Value> {
    let mut out = Map::with_capacity(headers.len());
    for (k, v) in headers {
        if k.to_ascii_lowercase().starts_with("x-appwrite-") && !keep.contains(&k.as_str()) {
            continue;
        }
        out.insert(k.clone(), v.clone());
    }
    out
}

/// Filters a headers map into `[{"name": k, "value": stringify(v)}]` keeping only allowlisted names.
pub fn filter_allowlisted_headers(headers: &Map<String, Value>, allowlist: &[&str]) -> Vec<Value> {
    let mut out = Vec::new();
    for (k, v) in headers {
        let lower = k.to_ascii_lowercase();
        if allowlist.contains(&lower.as_str()) {
            out.push(json!({ "name": k, "value": stringify_header_value(v) }));
        }
    }
    out
}

/// Mirrors `Appwrite\Utopia\Response\Model\Execution::stringify()`.
pub fn stringify_header_value(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
        Value::Number(n) => n.to_string(),
        Value::Array(items) => items.iter().map(stringify_header_value).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

/// Tail-truncates logs or errors at `LOG_LENGTH_LIMIT` bytes, matching `Functions.php`.
pub fn truncate_output(kind: &str, text: &str) -> String {
    if text.len() <= LOG_LENGTH_LIMIT {
        return text.to_owned();
    }
    let warning = format!("[WARNING] {kind} truncated. The output exceeded {LOG_LENGTH_LIMIT} characters.\n");
    let max_content = LOG_LENGTH_LIMIT.saturating_sub(warning.len());
    let start = text.len().saturating_sub(max_content);
    // Avoid slicing inside a UTF-8 codepoint if possible while matching byte budget.
    let mut safe_start = start;
    while safe_start < text.len() && !text.is_char_boundary(safe_start) {
        safe_start += 1;
    }
    format!("{warning}{}", &text[safe_start..])
}

/// Mirrors `Appwrite\Utopia\Response\Model::formatDatetime()`.
fn format_datetime_iso(value: &str) -> String {
    if value.as_bytes().get(10) != Some(&b' ') {
        return value.to_owned();
    }
    utopia_database::datetime::format_tz(Some(value)).unwrap_or_else(|| value.to_owned())
}

/// Extracts `read("<role>")` role names from a `$permissions` JSON array.
fn extract_read_roles(permissions: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(perms)) = permissions else {
        return Vec::new();
    };
    let mut roles = Vec::new();
    for p in perms {
        if let Some(s) = p.as_str()
            && let Some(role) = s.strip_prefix("read(\"").and_then(|r| r.strip_suffix("\")"))
        {
            roles.push(role.to_owned());
        }
    }
    roles
}

/// Builds the public `Execution` model payload (`(new Execution())->payload($execution)`).
pub fn execution_public_payload(execution: &Map<String, Value>, include_sensitive: bool) -> Map<String, Value> {
    let mut out = Map::new();
    let copy_str = |key: &str| Value::String(val_str(execution.get(key)));
    out.insert("$id".into(), copy_str("$id"));
    out.insert("$createdAt".into(), Value::String(format_datetime_iso(&val_str(execution.get("$createdAt")))));
    out.insert("$updatedAt".into(), Value::String(format_datetime_iso(&val_str(execution.get("$updatedAt")))));
    out.insert("$permissions".into(), execution.get("$permissions").cloned().unwrap_or_else(|| json!([])));
    out.insert("resourceId".into(), copy_str("resourceId"));
    let resource_type = val_str(execution.get("resourceType"));
    out.insert(
        "resourceType".into(),
        Value::String(if resource_type.is_empty() { "functions".to_owned() } else { resource_type }),
    );
    out.insert("deploymentId".into(), copy_str("deploymentId"));
    out.insert("trigger".into(), copy_str("trigger"));
    out.insert("status".into(), copy_str("status"));
    out.insert("requestMethod".into(), copy_str("requestMethod"));
    out.insert("requestPath".into(), copy_str("requestPath"));
    out.insert("requestHeaders".into(), normalize_headers_array(execution.get("requestHeaders")));
    out.insert(
        "responseStatusCode".into(),
        Value::from(execution.get("responseStatusCode").and_then(Value::as_i64).unwrap_or(0)),
    );
    if let Some(body) = execution.get("responseBody") {
        out.insert("responseBody".into(), body.clone());
    }
    out.insert("responseHeaders".into(), normalize_headers_array(execution.get("responseHeaders")));
    if include_sensitive {
        out.insert("logs".into(), copy_str("logs"));
        out.insert("errors".into(), copy_str("errors"));
    }
    out.insert("duration".into(), Value::from(execution.get("duration").and_then(Value::as_f64).unwrap_or(0.0)));
    if let Some(scheduled) = execution.get("scheduledAt")
        && !scheduled.is_null()
    {
        let formatted =
            scheduled.as_str().map(format_datetime_iso).map(Value::String).unwrap_or_else(|| scheduled.clone());
        out.insert("scheduledAt".into(), formatted);
    }
    out
}

fn normalize_headers_array(val: Option<&Value>) -> Value {
    let Some(Value::Array(items)) = val else {
        return json!([]);
    };
    let normalized = items
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = val_str(obj.get("name"));
            let value = obj.get("value").map(stringify_header_value).unwrap_or_default();
            Some(json!({ "name": name, "value": value }))
        })
        .collect();
    Value::Array(normalized)
}

/// Wildcard event list for `functions.[functionId].executions.[executionId].update`, matching
/// `Appwrite\Event\Event::generateEvents()`.
pub fn generate_execution_update_events(function_id: &str, execution_id: &str) -> Vec<String> {
    let patterns = [
        "functions.[functionId].executions.[executionId].update",
        "functions.[functionId].executions.[executionId]",
        "functions.[functionId]",
    ];
    let params = [("[functionId]", function_id), ("[executionId]", execution_id)];
    let mut events = Vec::new();
    let mut push_unique = |s: String| {
        if !events.contains(&s) {
            events.push(s);
        }
    };

    for pat in patterns {
        let mut concrete = pat.to_owned();
        let mut all_wild = pat.to_owned();
        for (k, v) in params {
            concrete = concrete.replace(k, v);
            all_wild = all_wild.replace(k, "*");
        }
        push_unique(concrete);
        push_unique(all_wild);

        let mut wildcards = Vec::new();
        for (key, _) in params {
            for (cur, _) in params {
                if cur == key {
                    continue;
                }
                let w = pat.replace(cur, "*");
                if !wildcards.contains(&w) {
                    wildcards.push(w);
                }
            }
        }
        for w in wildcards {
            let mut resolved = w;
            for (k, v) in params {
                resolved = resolved.replace(k, v);
            }
            push_unique(resolved);
        }
    }
    events
}

/// Builds the unified `v1-stats-usage` payload consumed by both CE `StatsUsage` and Cloud's Rust
/// `worker-stats-usage`.
pub fn build_usage_message(
    project: &ProjectContext,
    execution: &Map<String, Value>,
    function: &FunctionRecord,
    spec: Specification,
) -> Value {
    let duration = execution.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    let compute = (duration * 1000.0) as i64;
    let mb_seconds = ((spec.memory as f64) * duration * spec.cpus) as i64;
    let method = val_str(execution.get("requestMethod"));
    let path = val_str(execution.get("requestPath"));
    let status = execution.get("responseStatusCode").and_then(Value::as_i64).unwrap_or(0);
    let now_rfc3339 = OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_default();

    let metric = |key: &str, value: i64| -> Value {
        json!({
            "key": key,
            "value": value,
            "method": method,
            "path": path,
            "status": status,
            "region": project.region,
            "resourceType": "function",
            "resourceId": function.id,
            "resourceInternalId": function.sequence,
            "teamId": project.team_id,
            "teamInternalId": project.team_internal_id,
        })
    };

    let mut project_obj = Map::new();
    project_obj.insert("$id".into(), Value::String(project.id.clone()));
    project_obj.insert("$sequence".into(), Value::String(project.sequence.clone()));
    project_obj.insert("database".into(), Value::String(project.database.clone()));
    if !project.team_id.is_empty() {
        project_obj.insert("teamId".into(), Value::String(project.team_id.clone()));
    }
    if !project.team_internal_id.is_empty() {
        project_obj.insert("teamInternalId".into(), Value::String(project.team_internal_id.clone()));
    }
    if !project.parent_internal_id.is_empty() {
        project_obj.insert("parentInternalId".into(), Value::String(project.parent_internal_id.clone()));
    }

    json!({
        "project": Value::Object(project_obj),
        "metrics": [
            metric("executions", 1),
            metric("functions.executions", 1),
            metric("executions.compute", compute),
            metric("functions.executions.compute", compute),
            metric("executions.mbSeconds", mb_seconds),
            metric("functions.executions.mbSeconds", mb_seconds),
        ],
        "reduce": [],
        "timestamp": now_rfc3339,
    })
}

/// Builds the `v1-executions` message (`Appwrite\Event\Message\Execution`).
pub fn build_execution_message(project: &ProjectContext, execution: &Map<String, Value>) -> Value {
    json!({
        "project": project.to_json(),
        "execution": Value::Object(execution.clone()),
    })
}

/// Builds the `v1-errors` message (`appwrite_errors::event::Message`) of a failed execution, or
/// of one that wrote to stderr; `None` for any other. `worker-errors` reads the trace from it.
pub fn build_error_message(
    project: &ProjectContext,
    function: &FunctionRecord,
    execution: &Map<String, Value>,
) -> Option<Value> {
    let status = val_str(execution.get("status"));
    let errors = val_str(execution.get("errors"));
    if status != "failed" && errors.is_empty() {
        return None;
    }
    let execution_id = val_str(execution.get("$id"));
    let message = if errors.is_empty() {
        let code = execution.get("responseStatusCode").and_then(Value::as_i64).unwrap_or(0);
        format!("The execution failed with status code {code}.")
    } else {
        // The error a runtime caught is the last thing it wrote.
        let mut start = errors.len().saturating_sub(ERROR_TAIL);
        while !errors.is_char_boundary(start) {
            start += 1;
        }
        errors[start..].to_owned()
    };
    let runtime = function.runtime.split('-').next().unwrap_or_default();
    let message = Message {
        project: ErrorsProject { id: project.id.clone(), sequence: project.sequence.clone() },
        event: Event {
            // A redelivered execution makes the same event, which the errors worker stores once.
            event_id: hex::encode(Md5::digest(execution_id.as_bytes())),
            timestamp: val_str(execution.get("$updatedAt")),
            level: if status == "failed" { Level::Error } else { Level::Warning },
            platform: runtime.to_owned(),
            message,
            transaction: val_str(execution.get("requestPath")),
            release: val_str(execution.get("deploymentId")),
            tags: [("trigger", val_str(execution.get("trigger"))), ("runtime", function.runtime.clone())]
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
            resource_type: "function".to_owned(),
            resource_id: function.id.clone(),
            execution_id,
            ..Event::default()
        },
        received_at: utopia_database::datetime::now(),
        client: Client::default(),
    };
    serde_json::to_value(message).ok()
}

/// Builds the `v1-webhooks` message (`Appwrite\Event\Webhook`).
pub fn build_webhook_message(
    project: &ProjectContext,
    user: &UserContext,
    events: &[String],
    public_payload: &Map<String, Value>,
    event_id: &str,
) -> Value {
    let mut msg = Map::new();
    msg.insert("project".into(), project.to_json());
    msg.insert("user".into(), user.to_json());
    msg.insert("payload".into(), Value::Object(public_payload.clone()));
    msg.insert("events".into(), Value::Array(events.iter().cloned().map(Value::String).collect()));
    msg.insert("eventId".into(), Value::String(event_id.to_owned()));
    msg.insert("context".into(), json!([]));
    Value::Object(msg)
}

/// Builds the cascading `v1-functions` event message (`FunctionMessage::fromEvent`).
pub fn build_function_event_message(
    project: &ProjectContext,
    user: &UserContext,
    events: &[String],
    public_payload: &Map<String, Value>,
    platform: &Map<String, Value>,
    event_id: &str,
) -> Value {
    json!({
        "project": project.to_json(),
        "user": if user.is_empty() { Value::Null } else { user.to_json() },
        "userId": Value::Null,
        "function": Value::Null,
        "functionId": Value::Null,
        "deployment": Value::Null,
        "execution": Value::Null,
        "type": "",
        "jwt": "",
        "payload": Value::Object(public_payload.clone()),
        "events": events,
        "body": "",
        "path": "",
        "headers": [],
        "method": "",
        "platform": Value::Object(platform.clone()),
        "eventId": event_id,
    })
}

/// Builds the Realtime Redis pub/sub messages (`PUBLISH realtime <json>`) for subscribers
/// `["console", project.$id]`, matching `Appwrite\Messaging\Adapter\Realtime::fromPayload()`,
/// `Appwrite\Event\Realtime::trigger()`, and `Cloud\Event\Realtime::trigger()`.
///
/// Mirrors PHP `Realtime::fromPayload()` (`case 'functions': if ($parts[2] === 'executions')`):
/// read roles come from `execution.$permissions`; when that has no read permissions, `channels`
/// is empty and PHP publishes nothing to either subscriber.
pub fn build_realtime_messages(
    project: &ProjectContext,
    function_id: &str,
    execution_id: &str,
    events: &[String],
    execution: &Map<String, Value>,
    timestamp: &str,
) -> Vec<Value> {
    let execution_read_roles = extract_read_roles(execution.get("$permissions"));
    if execution_read_roles.is_empty() {
        return Vec::new();
    }
    let mut channels = vec![
        "console".to_owned(),
        format!("projects.{}", project.id),
        "executions".to_owned(),
        format!("executions.{execution_id}"),
        format!("functions.{function_id}"),
        "executions.update".to_owned(),
        format!("executions.{execution_id}.update"),
        format!("functions.{function_id}.update"),
    ];

    // Cloud environment renaming (no-op in CE when parentId / environmentId are empty).
    if !project.parent_id.is_empty() && !project.environment_id.is_empty() {
        let internal = format!("projects.{}", project.id);
        let env_name = format!("projects.{}.environments.{}", project.parent_id, project.environment_id);
        for ch in &mut channels {
            if *ch == internal {
                *ch = env_name.clone();
            } else if let Some(rest) = ch.strip_prefix(&format!("{internal}.")) {
                *ch = format!("{env_name}.{rest}");
            }
        }
    }

    let payload = Value::Object(execution_public_payload(execution, false));
    let mut messages = Vec::new();
    for subscriber in ["console", project.id.as_str()] {
        if subscriber.is_empty() {
            continue;
        }
        let roles = if subscriber == "console" && !project.is_console() {
            project.read_permissions.clone()
        } else {
            execution_read_roles.clone()
        };
        if roles.is_empty() {
            continue;
        }
        messages.push(json!({
            "project": subscriber,
            "roles": roles,
            "permissionsChanged": false,
            "userId": Value::Null,
            "data": {
                "events": events,
                "channels": channels,
                "timestamp": timestamp,
                "payload": payload,
            }
        }));
    }
    messages
}

/// Evaluates whether an execution log for `tenant` should be sampled out (`Cloud\Bus\Listeners\Log`).
pub fn should_drop_execution_log(tenant: Option<i64>, sample_rates: &HashMap<i64, f64>) -> bool {
    let Some(tenant) = tenant else { return false };
    let Some(&keep_rate) = sample_rates.get(&tenant) else { return false };
    if keep_rate >= 1.0 {
        return false;
    }
    if keep_rate <= 0.0 {
        return true;
    }
    let mut bytes = [0u8; 8];
    let _ = getrandom::fill(&mut bytes);
    let unit = (u64::from_le_bytes(bytes) as f64) / (u64::MAX as f64);
    unit >= keep_rate
}

/// Fan-out redelivery tracker matching `Appwrite\Event\Redelivery` over the shared `utopia-cache`.
pub struct Redelivery<'a> {
    cache: &'a Cache,
    event_id: Option<String>,
    pid: String,
    redelivered: bool,
    handled_when_unknown: bool,
}

impl<'a> Redelivery<'a> {
    pub fn new(cache: &'a Cache, event_id: &str, pid: &str, attempts: u64, handled_when_unknown: bool) -> Self {
        let event_id = if event_id.is_empty() { None } else { Some(event_id.to_owned()) };
        Self { cache, event_id, pid: pid.to_owned(), redelivered: attempts > 0, handled_when_unknown }
    }

    pub fn id(&self, target: &str) -> String {
        let seed = match &self.event_id {
            Some(eid) => format!("{eid}:{target}"),
            None => format!("pid:{}:{target}", self.pid),
        };
        let digest = Md5::digest(seed.as_bytes());
        hex::encode(digest)
    }

    pub fn key(&self, target: &str) -> String {
        format!("redelivery:functions:{}", self.id(target))
    }

    pub async fn was_handled(&self, target: &str, span: &Span) -> bool {
        if !self.redelivered || self.event_id.is_none() {
            return false;
        }
        match self.cache.load(&self.key(target), REDELIVERY_TTL_SECS, "").await {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(err) => {
                span.set("redelivery.lookup.error", err.to_string());
                self.handled_when_unknown
            }
        }
    }

    pub async fn record(&self, targets: &[String], span: &Span) -> bool {
        if targets.is_empty() {
            return true;
        }
        if self.event_id.is_none() {
            span.set("redelivery.record.skipped", "message carries no eventId");
            return false;
        }
        let mut ok = true;
        for target in targets {
            match self.cache.save(&self.key(target), &PhpValue::from("1"), "", REDELIVERY_TTL_SECS).await {
                Ok(true) => {}
                Ok(false) => {
                    span.set("redelivery.record.error", "cache refused the write");
                    ok = false;
                }
                Err(err) => {
                    span.set("redelivery.record.error", err.to_string());
                    ok = false;
                }
            }
        }
        ok
    }
}

/// Multi-queue publisher router + optional Redis Pub/Sub connection for Realtime.
pub struct Publishers {
    functions: Arc<Publisher>,
    executions: Arc<Publisher>,
    usage: Arc<Publisher>,
    webhooks: Arc<Publisher>,
    errors: Arc<Publisher>,
    pubsub: Option<ConnectionManager>,
    pub functions_queue: String,
    pub executions_queue: String,
    pub usage_queue: String,
    pub webhooks_queue: String,
    pub errors_queue: String,
}

impl Publishers {
    pub async fn connect(config: &Config) -> Result<Self, String> {
        let mut by_dsn: HashMap<String, Arc<Publisher>> = HashMap::new();
        let mut get_or_connect = async |dsn: String| -> Result<Arc<Publisher>, String> {
            if let Some(existing) = by_dsn.get(&dsn) {
                return Ok(existing.clone());
            }
            let pub_client =
                Arc::new(Publisher::connect(&dsn).await.map_err(|e| format!("queue publisher connect ({dsn}): {e}"))?);
            by_dsn.insert(dsn, pub_client.clone());
            Ok(pub_client)
        };

        let functions_dsn = config.resolve_queue_dsn(config.queue.functions_dsn.as_ref());
        let executions_dsn = config.resolve_queue_dsn(config.queue.executions_dsn.as_ref());
        let usage_dsn = config.resolve_queue_dsn(config.queue.usage_dsn.as_ref());
        let webhooks_dsn = config.resolve_queue_dsn(config.queue.webhooks_dsn.as_ref());
        let errors_dsn = config.resolve_queue_dsn(config.queue.errors_dsn.as_ref());

        let functions = get_or_connect(functions_dsn).await?;
        let executions = get_or_connect(executions_dsn).await?;
        let usage = get_or_connect(usage_dsn).await?;
        let webhooks = get_or_connect(webhooks_dsn).await?;
        // Disabled capture never publishes, so its broker need not be reachable.
        let errors = if config.errors() { get_or_connect(errors_dsn).await? } else { functions.clone() };

        let pubsub = match config.resolve_pubsub_dsn() {
            Some(pubsub_url) => {
                let pubsub_client =
                    redis::Client::open(pubsub_url.as_str()).map_err(|e| format!("pubsub redis config: {e}"))?;
                Some(pubsub_client.get_connection_manager().await.map_err(|e| format!("pubsub redis connect: {e}"))?)
            }
            None => None,
        };

        Ok(Self {
            functions,
            executions,
            usage,
            webhooks,
            errors,
            pubsub,
            functions_queue: config.queue.functions_name.clone(),
            executions_queue: config.queue.executions_name.clone(),
            usage_queue: config.queue.usage_name.clone(),
            webhooks_queue: config.queue.webhooks_name.clone(),
            errors_queue: config.queue.errors_name.clone(),
        })
    }

    pub async fn publish_function(&self, payload: &Value) -> Result<String, String> {
        self.functions.publish(&self.functions_queue, payload).await.map_err(|e| e.to_string())
    }

    pub async fn publish_execution(&self, payload: &Value) -> Result<String, String> {
        self.executions.publish(&self.executions_queue, payload).await.map_err(|e| e.to_string())
    }

    pub async fn publish_usage(&self, payload: &Value) -> Result<String, String> {
        self.usage.publish(&self.usage_queue, payload).await.map_err(|e| e.to_string())
    }

    pub async fn publish_webhook(&self, payload: &Value) -> Result<String, String> {
        self.webhooks.publish(&self.webhooks_queue, payload).await.map_err(|e| e.to_string())
    }

    pub async fn publish_error(&self, payload: &Value) -> Result<String, String> {
        self.errors.publish(&self.errors_queue, payload).await.map_err(|e| e.to_string())
    }

    pub async fn publish_realtime(&self, messages: &[Value]) -> Result<(), String> {
        let Some(mut conn) = self.pubsub.clone() else {
            return Ok(());
        };
        for message in messages {
            let encoded = serde_json::to_string(message).map_err(|e| e.to_string())?;
            redis::cmd("PUBLISH")
                .arg("realtime")
                .arg(encoded)
                .exec_async(&mut conn)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_owned(),
        _ => String::new(),
    }
}

fn vec_of_strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(items)) => items.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    }
}

fn parse_var_pairs(v: Option<&Value>) -> Vec<(String, String)> {
    let Some(Value::Array(items)) = v else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let key = val_str(obj.get("key"));
            if key.is_empty() {
                return None;
            }
            let val = val_str(obj.get("value"));
            Some((key, val))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_reserved_keeps_exact_client_ip_only() {
        let mut headers = Map::new();
        headers.insert("content-type".into(), json!("application/json"));
        headers.insert("x-appwrite-client-ip".into(), json!("1.2.3.4"));
        headers.insert("X-Appwrite-Client-IP".into(), json!("spoofed"));
        headers.insert("X-Appwrite-Key".into(), json!("secret"));
        let stripped = strip_reserved_headers(&headers, &["x-appwrite-client-ip"]);
        assert_eq!(stripped.len(), 2);
        assert_eq!(stripped.get("x-appwrite-client-ip").and_then(Value::as_str), Some("1.2.3.4"));
        assert!(!stripped.contains_key("X-Appwrite-Key"));
        assert!(!stripped.contains_key("X-Appwrite-Client-IP"));
    }

    #[test]
    fn generates_exact_execution_update_wildcard_events() {
        let events = generate_execution_update_events("fn1", "ex2");
        assert_eq!(
            events,
            vec![
                "functions.fn1.executions.ex2.update",
                "functions.*.executions.*.update",
                "functions.fn1.executions.*.update",
                "functions.*.executions.ex2.update",
                "functions.fn1.executions.ex2",
                "functions.*.executions.*",
                "functions.fn1.executions.*",
                "functions.*.executions.ex2",
                "functions.fn1",
                "functions.*",
            ]
        );
    }

    #[test]
    fn tail_truncates_logs_with_php_warning_prefix() {
        let huge = "a".repeat(LOG_LENGTH_LIMIT + 500);
        let truncated = truncate_output("Logs", &huge);
        assert!(truncated.starts_with("[WARNING] Logs truncated. The output exceeded 1000000 characters.\n"));
        assert_eq!(truncated.len(), LOG_LENGTH_LIMIT);
    }

    #[test]
    fn builds_realtime_console_and_project_messages_without_sensitive_fields() {
        let project = ProjectContext {
            id: "proj1".into(),
            sequence: "10".into(),
            read_permissions: vec!["team:t1".into()],
            ..Default::default()
        };
        let events = generate_execution_update_events("fn1", "ex1");
        let mut execution = Map::new();
        execution.insert("$id".into(), json!("ex1"));
        execution.insert("$createdAt".into(), json!("2026-12-08 12:31:41.091"));
        execution.insert("$updatedAt".into(), json!("2026-12-08 12:31:41.093"));
        execution.insert("$permissions".into(), json!(["read(\"user:u1\")"]));
        execution.insert("resourceId".into(), json!("fn1"));
        execution.insert("resourceType".into(), json!("functions"));
        execution.insert("logs".into(), json!("secret-log"));
        execution.insert("errors".into(), json!("secret-err"));

        let msgs =
            build_realtime_messages(&project, "fn1", "ex1", &events, &execution, "2026-12-08T12:31:41.093+00:00");
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0]["project"], "console");
        assert_eq!(msgs[0]["roles"], json!(["team:t1"]));
        assert_eq!(msgs[1]["project"], "proj1");
        assert_eq!(msgs[1]["roles"], json!(["user:u1"]));
        assert_eq!(msgs[0]["data"]["payload"]["resourceId"], "fn1");
        assert_eq!(msgs[0]["data"]["payload"]["resourceType"], "functions");
        assert_eq!(msgs[0]["data"]["payload"]["$createdAt"], "2026-12-08T12:31:41.091+00:00");
        assert_eq!(msgs[0]["data"]["payload"]["$updatedAt"], "2026-12-08T12:31:41.093+00:00");
        assert!(msgs[0]["data"]["payload"].get("functionId").is_none());
        assert!(msgs[0]["data"]["payload"].get("responseBody").is_none());
        assert!(msgs[0]["data"]["payload"].get("logs").is_none());
        assert!(msgs[0]["data"]["payload"].get("errors").is_none());
        assert!(msgs[0]["data"]["channels"].as_array().unwrap().contains(&json!("functions.fn1.update")));

        // Executions with empty read permissions produce no Realtime messages, matching PHP Realtime::fromPayload().
        let mut no_perms = execution.clone();
        no_perms.insert("$permissions".into(), json!([]));
        let empty_msgs =
            build_realtime_messages(&project, "fn1", "ex1", &events, &no_perms, "2026-12-08T12:31:41.093+00:00");
        assert!(empty_msgs.is_empty());
    }

    #[test]
    fn redelivery_id_matches_php_md5() {
        let cache = Cache::from_dyn(Arc::new(utopia_cache::Memory::new()));
        let r = Redelivery::new(&cache, "evt-123", "pid-999", 1, true);
        let expected = hex::encode(Md5::digest(b"evt-123:fn-abc"));
        assert_eq!(r.key("fn-abc"), format!("redelivery:functions:{expected}"));
    }

    #[test]
    fn builds_unified_usage_message_and_execution_model() {
        let project = ProjectContext {
            id: "proj1".into(),
            sequence: "42".into(),
            team_id: "team1".into(),
            team_internal_id: "7".into(),
            region: "fra".into(),
            database: "appwrite://database_db_fra1?namespace=_1".into(),
            parent_internal_id: "99".into(),
            ..Default::default()
        };
        let func = FunctionRecord { id: "fn1".into(), sequence: "11".into(), ..Default::default() };
        let mut execution = Map::new();
        execution.insert("$id".into(), json!("ex1"));
        execution.insert("resourceId".into(), json!("fn1"));
        execution.insert("requestMethod".into(), json!("POST"));
        execution.insert("requestPath".into(), json!("/hello"));
        execution.insert("responseStatusCode".into(), json!(200));
        execution.insert("duration".into(), json!(1.5));
        execution.insert("requestHeaders".into(), json!([{"name": "content-length", "value": 42}]));

        let spec = crate::runtimes::specification("s-2vcpu-2gb");
        let usage = build_usage_message(&project, &execution, &func, spec);
        assert_eq!(usage["project"]["$id"], "proj1");
        assert_eq!(usage["project"]["parentInternalId"], "99");
        let metrics = usage["metrics"].as_array().unwrap();
        assert_eq!(metrics.len(), 6);
        assert_eq!(metrics[2]["key"], "executions.compute");
        assert_eq!(metrics[2]["value"], 1500);
        assert_eq!(metrics[4]["key"], "executions.mbSeconds");
        assert_eq!(metrics[4]["value"], 6144);

        let public = execution_public_payload(&execution, true);
        assert_eq!(public["requestHeaders"][0]["value"], "42");
        assert_eq!(public["resourceId"], "fn1");
        assert_eq!(public["resourceType"], "functions");

        let rates = HashMap::from([(383496, 0.0), (1, 1.0)]);
        assert!(should_drop_execution_log(Some(383496), &rates));
        assert!(!should_drop_execution_log(Some(1), &rates));
        assert!(!should_drop_execution_log(Some(999), &rates));
    }

    #[test]
    fn reports_a_failed_or_noisy_execution_to_errors() {
        let project = ProjectContext { id: "proj1".into(), sequence: "10".into(), ..Default::default() };
        let function = FunctionRecord { id: "fn1".into(), runtime: "python-3.12".into(), ..Default::default() };
        let mut execution = Map::new();
        execution.insert("$id".into(), json!("ex1"));
        execution.insert("$updatedAt".into(), json!("2026-12-29 10:00:00.000"));
        execution.insert("deploymentId".into(), json!("dep1"));
        execution.insert("trigger".into(), json!("schedule"));
        execution.insert("status".into(), json!("completed"));
        execution.insert("errors".into(), json!(""));
        assert!(build_error_message(&project, &function, &execution).is_none());

        execution.insert("status".into(), json!("failed"));
        execution.insert("responseStatusCode".into(), json!(500));
        let message: Message =
            serde_json::from_value(build_error_message(&project, &function, &execution).unwrap()).unwrap();
        assert_eq!((message.project.id.as_str(), message.project.sequence.as_str()), ("proj1", "10"));
        let event = &message.event;
        assert_eq!(event.event_id, hex::encode(Md5::digest(b"ex1")));
        assert_eq!((event.release.as_str(), event.platform.as_str(), event.level), ("dep1", "python", Level::Error));
        assert_eq!(
            (event.resource_type.as_str(), event.resource_id.as_str(), event.execution_id.as_str()),
            ("function", "fn1", "ex1")
        );
        assert_eq!(event.message, "The execution failed with status code 500.");
        assert_eq!(event.tags["trigger"], "schedule");

        execution.insert("status".into(), json!("completed"));
        execution.insert("errors".into(), json!(format!("{}ValueError: é", "x".repeat(ERROR_TAIL))));
        let message: Message =
            serde_json::from_value(build_error_message(&project, &function, &execution).unwrap()).unwrap();
        assert_eq!(message.event.level, Level::Warning);
        assert!(message.event.message.ends_with("ValueError: é"));
        assert!(message.event.message.len() <= ERROR_TAIL);
    }
}
