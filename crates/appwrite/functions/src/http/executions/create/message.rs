//! Event/Message/Func.php and the waiting execution shared with Event/Message/Execution.php.
use appwrite_core::auth::{self, KeyType};
use appwrite_core::database::{
    documents::{Attributes, User, sequence_text},
    unique_id,
};
use appwrite_core::platform::Context;
use serde_json::{Map, Value, json};
use utopia_database::{Document, datetime};

use super::Form;

pub(super) fn project(context: &Context) -> Value {
    let mut project = context.project.message_payload();
    if let Some(parent) = context.project.parent_internal_id.as_deref().filter(|s| !s.is_empty()) {
        project["parentInternalId"] = json!(parent);
    }
    for key in ["parentId", "environmentId"] {
        if let Some(value) = context.project.document.string(key).filter(|s| !s.is_empty()) {
            project[key] = Value::String(value);
        }
    }
    let roles = context.project.read_roles();
    if !roles.is_empty() {
        project["readPermissions"] = json!(roles);
    }
    project
}

fn deployment(document: &Document) -> Value {
    let mut result = json!({"$id":document.id(), "$sequence":sequence_text(document)});
    for key in [
        "resourceId",
        "status",
        "buildPath",
        "entrypoint",
        "startCommand",
        "type",
        "providerRepositoryId",
        "providerRepositoryName",
        "providerRepositoryOwner",
        "providerRepositoryUrl",
        "providerBranch",
        "providerBranchUrl",
        "providerCommitHash",
        "providerCommitMessage",
        "providerCommitUrl",
        "providerCommitAuthor",
        "providerCommitAuthorUrl",
        "providerRootDirectory",
    ] {
        result[key] = document
            .get(key)
            .filter(|v| !matches!(v, utopia_database::Value::Null))
            .map_or_else(|| json!(""), |v| v.to_json());
    }
    result
}

fn user_jwt(context: &Context, user: &User, lifetime: i64) -> String {
    // A session id obtained from a JWT isn't proof of the session secret.
    if let Some(session) = auth::execution_session(&user.sessions, &context.store.secret) {
        let claims = Map::from_iter([
            ("projectId".into(), json!(context.project.id)),
            ("userId".into(), json!(user.id)),
            ("sessionId".into(), json!(session.id)),
        ]);
        auth::jwt::encode(&context.state.config.signing_key, claims, lifetime)
    } else {
        context.request.header_or_empty("x-appwrite-jwt").to_owned()
    }
}

// app/config/locale/eu.php
const EU: &[&str] = &[
    "AT", "BE", "HR", "BG", "CY", "CZ", "DK", "EE", "FI", "FR", "DE", "GR", "HU", "IE", "IT", "LV", "LT", "LU", "MT",
    "NL", "PL", "PT", "RO", "SK", "SI", "ES", "SE",
];

async fn geo(context: &Context) -> (String, String) {
    if context.ip.is_empty() {
        return (String::new(), String::new());
    }
    let record = context.geo().record(&context.ip).await;
    if record.as_ref().and_then(|r| r.country_code.as_deref()).is_none_or(|c| c == "--") {
        return (String::new(), String::new());
    }
    let code = |s: Option<&str>| s.unwrap_or("--").to_ascii_uppercase();
    (
        code(record.as_ref().and_then(|r| r.country_code.as_deref())),
        code(record.as_ref().and_then(|r| r.continent_code.as_deref())),
    )
}

pub(super) async fn build(context: &Context, function: &Document, active: &Document, form: Form) -> Value {
    let Form { body, method, path, mut headers } = form;
    let user = context.roles_user().filter(|_| context.key.as_ref().is_none_or(|k| k.kind == KeyType::Account));
    let user_id = user.map_or("", |u| u.id.as_str());
    let lifetime = function.get("timeout").map_or(900, utopia_database::value::to_long).saturating_add(60);
    let jwt = user.map(|u| user_jwt(context, u, lifetime)).unwrap_or_default();
    let claims = Map::from_iter([
        (auth::PURPOSE_CLAIM.into(), json!(auth::PURPOSE)),
        ("projectId".into(), json!(context.project.id)),
        ("projectSequence".into(), json!(context.project.sequence)),
        ("scopes".into(), json!(appwrite_runtimes::function_scopes(&function.strings("scopes")))),
        ("functionId".into(), json!(function.id())),
    ]);
    let key = auth::jwt::encode(&context.state.config.signing_key, claims, lifetime);
    let id = unique_id();
    let (country, continent) = geo(context).await;
    for (name, value) in [
        ("x-appwrite-execution-id", json!(id)),
        ("x-appwrite-key", json!(format!("ephemeral_{key}"))),
        ("x-appwrite-trigger", json!("http")),
        ("x-appwrite-user-id", json!(user_id)),
        ("x-appwrite-user-jwt", json!(jwt)),
        ("x-appwrite-country-code", json!(country)),
        ("x-appwrite-continent-code", json!(continent)),
        ("x-appwrite-continent-eu", json!(EU.contains(&country.as_str()).to_string())),
        ("x-appwrite-client-ip", json!(context.ip)),
    ] {
        headers.insert(name.into(), value);
    }
    let filtered: Vec<_> = headers
        .iter()
        .filter(|(k, _)| {
            matches!(
                k.to_ascii_lowercase().as_str(),
                "content-type" | "agent" | "content-length" | "host" | "x-appwrite-client-ip"
            )
        })
        .map(|(name, value)| json!({"name":name,"value":value}))
        .collect();
    let permissions: Vec<_> = user.into_iter().map(|u| format!("read(\"user:{}\")", u.id)).collect();
    let execution = json!({
        "$id": id,
        "$permissions": permissions,
        "$createdAt": datetime::now(),
        "$updatedAt": datetime::now(),
        "resourceInternalId": sequence_text(function),
        "resourceId": function.id(),
        "resourceType": "functions",
        "deploymentInternalId": sequence_text(active),
        "deploymentId": active.id(),
        "trigger": "http",
        "status": "waiting",
        "responseStatusCode": 0,
        "responseHeaders": [],
        "requestPath": path,
        "requestMethod": method,
        "requestHeaders": filtered,
        "errors": "",
        "logs": "",
        "duration": 0
    });
    let mut job = json!({
        "project": project(context),
        "user": user.map_or_else(appwrite_core::event::empty_user, User::message_payload),
        "userId": null,
        "functionId": function.id(),
        "deployment": deployment(active),
        "type": "http",
        "jwt": jwt,
        "payload": [],
        "events": [],
        "path": path,
        "method": method,
        "platform": context.state.config.platform,
        "eventId": ""
    });
    job["function"] = utopia_database::Value::Array(function.array_copy()).to_json();
    job["execution"] = execution;
    job["headers"] = Value::Object(headers);
    job["body"] = Value::String(body);
    job
}
