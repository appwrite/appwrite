//! `Modules/Functions/Http/Executions`.

pub mod create;
pub mod delete;
pub mod get;
pub mod list;

use php_std::datetime::TzInfo;
use utopia_database::{Document, Value};

use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};

/// `APP_FUNCTION_EXECUTION_QUEUE_ALLOWANCE`: how long an execution may wait for an executor
/// beyond its function's timeout, in seconds.
const QUEUE_ALLOWANCE: i64 = 900;

/// The function an execution read names, as PHP finds it: read without authorization, then
/// `function_not_found` when it is missing, or disabled for a caller who is neither a key nor
/// privileged. Also the roles the executions store checks (`None`: every execution).
pub(crate) async fn function(context: &mut Context) -> Result<(Document, Option<Vec<String>>)> {
    let db = context.db()?;
    let id = context.required_str("functionId", &appwrite_core::validators::uid_for(&db))?;
    let function = load(&ActionContext::new(context), &db, &id).await?;
    let roles =
        if context.is_key() || context.is_privileged() { None } else { Some(context.authorization.role_names()) };
    Ok((function, roles))
}

async fn load(context: &ActionContext<'_>, db: &utopia_database::Database, id: &str) -> Result<Document> {
    let function = context.authorization().skip(db.get_document("functions", id, Vec::new(), false)).await?;
    let unrestricted = context.is_key() || context.is_privileged();
    let enabled = function.get("enabled").is_some_and(|v| utopia_database::value::to_plain(v).truthy());
    if function.is_empty() || (!enabled && !unrestricted) {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    Ok(function)
}

/// `$function->getAttribute('timeout', 900) + APP_FUNCTION_EXECUTION_QUEUE_ALLOWANCE`.
pub(crate) fn timeout(function: &Document) -> i64 {
    let timeout = match function.get("timeout") {
        None => 900,
        Some(value) => utopia_database::value::to_long(value),
    };
    timeout.saturating_add(QUEUE_ALLOWANCE)
}

/// `$execution->getAttribute('status') === 'waiting' || ... 'processing'`.
pub(crate) fn is_pending(execution: &Document) -> bool {
    appwrite_core::database::documents::is_text(execution, "status", "waiting")
        || appwrite_core::database::documents::is_text(execution, "status", "processing")
}

/// Marks a pending execution `failed` when it was created `timeout` seconds ago or more
/// (`time() - strtotime($execution->getCreatedAt()) >= $timeout`).
pub(crate) fn fail_when_timed_out(execution: &mut Document, timeout: i64) {
    if !is_pending(execution) {
        return;
    }
    let now = php_std::datetime::time();
    let created = execution
        .created_at()
        .and_then(|created| php_std::datetime::strtotime(created.as_bytes(), now, &TzInfo::utc()))
        .unwrap_or(0);
    if now.saturating_sub(created) >= timeout {
        execution.put("status", Value::from("failed"));
    }
}

/// An execution of the function: one of `functions` with its internal ID.
pub(crate) fn belongs_to(execution: &Document, function: &Document) -> bool {
    appwrite_core::database::documents::is_text(execution, "resourceType", "functions")
        && appwrite_core::database::documents::is_text(
            execution,
            "resourceInternalId",
            &appwrite_core::database::documents::sequence_text(function),
        )
}
