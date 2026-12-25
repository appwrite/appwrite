use appwrite_compute::executions::store::Store;
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::bus::events::ExecutionCancelled;
use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use serde_json::json;
use utopia_database::{Database, Document, Query, Value, datetime};
use utopia_http::Method;

use super::{belongs_to, fail_when_timed_out, timeout};
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    execution_id: param!("executionId", ProjectUid, "Execution ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/functions/:functionId/executions/:executionId",
    namespace: "functions",
    name: "deleteExecution",
    sdk: "deleteExecution",
    scopes: &["executions.write", "execution.write"],
    event: Some("functions.[functionId].executions.[executionId].delete"),
    audit: Some(Audit { event: "executions.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete execution",
    description: "Delete a function execution by its unique ID.",
    group: "executions",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { function_id, execution_id } = params;

    let function = context.db()?.get_document("functions", &function_id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }

    let unrestricted = context.is_key() || context.is_privileged();
    let roles = (!unrestricted).then(|| context.authorization().role_names());
    let project = context.project().id.clone();
    let execution = Store::new(context).get(&project, &execution_id, roles.as_deref()).await?;

    let (execution, sensitive): (_, &[&'static str]) = if execution.is_empty() {
        // Its schedule exists before the worker has stored the execution.
        (cancel_unstored(context, &function, &execution_id, unrestricted).await?, &[])
    } else {
        delete_stored(context, &function, &execution).await?;
        (execution, &["logs", "errors"])
    };

    context.event_param("functionId", function.id());
    context.event_param("executionId", execution.id());
    let payload = model::payload(context.render(), &EXECUTION, &execution, &[])?;
    context.event_payload_sensitive(&payload, sensitive);

    Ok(context.no_content())
}

async fn delete_stored(context: &mut ActionContext<'_>, function: &Document, execution: &Document) -> Result<()> {
    if !belongs_to(execution, function) {
        return Err(Error::new(ErrorType::ExecutionNotFound));
    }

    if is_text(execution, "status", "scheduled") {
        let cancelled = match schedule(context, execution.id()).await? {
            Some(schedule) => cancel(context, schedule.id()).await?,
            None => false,
        };
        if !cancelled {
            return Err(Error::new(ErrorType::ExecutionInProgress));
        }
        dispatch(context, execution).await;
        return Ok(());
    }

    let mut current = execution.clone();
    fail_when_timed_out(&mut current, timeout(function));
    if !is_text(&current, "status", "completed") && !is_text(&current, "status", "failed") {
        return Err(Error::new(ErrorType::ExecutionInProgress));
    }

    context.commit();
    Store::new(context).delete(&context.project().id, execution).await
}

/// Deletes the schedule of an execution that isn't stored yet, and returns the execution it would
/// have become. A schedule carries no permissions, so a user can cancel only their own.
async fn cancel_unstored(
    context: &mut ActionContext<'_>,
    function: &Document,
    execution_id: &str,
    unrestricted: bool,
) -> Result<Document> {
    let not_found = || Error::new(ErrorType::ExecutionNotFound);
    let schedule = schedule(context, execution_id).await?.ok_or_else(not_found)?;

    let data = schedule.json("data").unwrap_or_default();
    let owner = data["userId"].as_str().filter(|owner| !owner.is_empty());
    let own = owner.is_some() && owner == context.user().map(|user| user.id.as_str());
    if data["functionId"] != function.id() || !(unrestricted || own) || !cancel(context, schedule.id()).await? {
        return Err(not_found());
    }

    let now = datetime::now();
    let fields = json!({
        "$id": execution_id,
        "$createdAt": now,
        "$updatedAt": now,
        "$permissions": [],
        "functionId": function.id(),
        "resourceInternalId": function.sequence_text(),
        "resourceId": function.id(),
        "resourceType": "functions",
        "deploymentId": "",
        "trigger": "schedule",
        "status": "scheduled",
        "requestMethod": "",
        "requestPath": "",
        "requestHeaders": [],
        "responseStatusCode": 0,
        "responseBody": "",
        "responseHeaders": [],
        "logs": "",
        "errors": "",
        "duration": 0.0,
    });
    let Value::Array(fields) = Value::from_json(&fields) else {
        return Err(Error::internal("Invalid execution document"));
    };
    let execution = Document::new(fields)?;
    dispatch(context, &execution).await;
    Ok(execution)
}

/// The schedule that will start the execution.
async fn schedule(context: &ActionContext<'_>, execution_id: &str) -> Result<Option<Document>> {
    let queries = vec![
        Query::equal("resourceId", [execution_id]),
        Query::equal("resourceType", ["execution"]),
        Query::equal("projectInternalId", [context.project().sequence.as_str()]),
        Query::equal("active", [true]),
    ];
    let db = context.platform_db()?;
    let schedule = db.authorization().skip(db.find_one("schedules", queries)).await?;
    Ok((!schedule.is_empty()).then_some(schedule))
}

/// Deletes the schedule, unless the scheduler has claimed it: `active` is false from then on, and
/// the execution will run.
async fn cancel(context: &mut ActionContext<'_>, schedule_id: &str) -> Result<bool> {
    let db = context.platform_db()?;
    context.commit();
    let deleted = db.authorization().skip(db.with_transaction(|| delete_unclaimed(&db, schedule_id))).await?;
    Ok(deleted)
}

async fn delete_unclaimed(db: &Database, schedule_id: &str) -> utopia_database::Result<bool> {
    let schedule = db.get_document("schedules", schedule_id, Vec::new(), true).await?;
    if schedule.is_empty() || schedule.boolean("active") != Some(true) {
        return Ok(false);
    }
    db.delete_document("schedules", schedule_id).await
}

/// The worker deletes the execution after the insert that may still be in its queue.
async fn dispatch(context: &mut ActionContext<'_>, execution: &Document) {
    let project = context.project().message_payload();
    let execution = php_std::Value::Array(execution.plain_copy()).to_json();
    context.dispatch(&ExecutionCancelled { project, execution }).await;
}
