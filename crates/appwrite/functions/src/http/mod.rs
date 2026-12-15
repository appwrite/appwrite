//! HTTP actions, one file per route (`Modules/Functions/Http`).

pub mod deployments;
pub mod executions;
pub mod functions;
pub mod variables;

use utopia_database::Document;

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
    executions::create::ROUTE,
    executions::get::ROUTE,
    executions::list::ROUTE,
    // Variables
    variables::get::ROUTE,
    variables::list::ROUTE,
];

/// The `functionId` parameter and its function (`$dbForProject->getDocument('functions', $functionId)`),
/// or `function_not_found`.
pub(crate) async fn function(context: &mut Context) -> Result<Document> {
    let db = context.db()?;
    let id = context.required_str("functionId", &appwrite_core::validators::uid_for(&db))?;
    let function = db.get_document("functions", &id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    Ok(function)
}
