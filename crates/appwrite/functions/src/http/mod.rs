//! HTTP actions, one file per route (`Modules/Functions/Http`).

pub mod deployments;
pub mod executions;
pub mod functions;
pub mod variables;

use utopia_database::validator::uid::Uid;
use utopia_database::{Database, Document, Value};

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTES: &[Route] = &[
    // Functions
    functions::get::ROUTE,
    functions::list::ROUTE,
    // Deployments
    deployments::get::ROUTE,
    deployments::list::ROUTE,
    // Executions
    executions::get::ROUTE,
    executions::list::ROUTE,
    // Variables
    variables::get::ROUTE,
    variables::list::ROUTE,
];

/// `new UID($dbForProject->getMaxUidLength())`.
pub(crate) fn uid(db: &Database) -> Uid {
    Uid::new(db.max_uid_length())
}

/// The `functionId` parameter and its function (`$dbForProject->getDocument('functions', $functionId)`),
/// or `function_not_found`.
pub(crate) async fn function(context: &mut Context) -> Result<Document> {
    let db = context.db()?;
    let id = context.required_str("functionId", &uid(&db))?;
    let function = db.get_document("functions", &id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    Ok(function)
}

/// `$document->getSequence()`, as the string PHP holds it.
pub(crate) fn sequence(document: &Document) -> String {
    document.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// `$document->getAttribute($key) === $text`: a string equal to `text`.
pub(crate) fn is_text(document: &Document, key: &str, text: &str) -> bool {
    matches!(document.get(key), Some(Value::Str(value)) if value.as_bytes() == text.as_bytes())
}

/// `$queries[] = Query::equal('resourceInternalId', [$function->getSequence()])`, as PHP casts it.
pub(crate) fn resource_internal_id(function: &Document) -> utopia_database::Query {
    utopia_database::Query::equal("resourceInternalId", [sequence(function)])
}

/// A query value as text (`(string)`).
pub(crate) fn text(value: &utopia_query::Value) -> String {
    utopia_database::value::to_text(&utopia_database::value::from_query(value))
}
