//! HTTP actions, one file per route (`Modules/Functions/Http`).

pub mod deployments;
pub mod executions;
pub mod frameworks;
pub mod functions;
pub mod runtimes;
pub mod specifications;
pub mod templates;
pub mod variables;

use utopia_database::{Database, Document};

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTES: &[Route] = &[
    // Functions
    functions::get::ROUTE,
    functions::list::ROUTE,
    functions::delete::ROUTE,
    runtimes::list::ROUTE,
    frameworks::list::ROUTE,
    specifications::list::ROUTE,
    // Deployments
    deployments::create::ROUTE,
    deployments::get::ROUTE,
    functions::deployment::update::ROUTE,
    deployments::list::ROUTE,
    deployments::delete::ROUTE,
    deployments::template::create::ROUTE,
    deployments::vcs::create::ROUTE,
    deployments::download::get::ROUTE,
    deployments::duplicate::create::ROUTE,
    deployments::status::update::ROUTE,
    // Executions
    executions::create::ROUTE,
    executions::get::ROUTE,
    executions::list::ROUTE,
    executions::delete::ROUTE,
    // Variables
    variables::create::ROUTE,
    variables::get::ROUTE,
    variables::list::ROUTE,
    variables::update::ROUTE,
    variables::delete::ROUTE,
    templates::get::ROUTE,
    templates::list::ROUTE,
];

/// The `functionId` parameter and its function (`$dbForProject->getDocument('functions', $functionId)`),
/// or `function_not_found`.
pub(crate) async fn function(context: &mut Context) -> Result<Document> {
    let db = context.db()?;
    let id = context.required_str("functionId", &appwrite_core::validators::uid_for(&db))?;
    find_function(&db, &id).await
}

pub(crate) async fn find_function(db: &Database, id: &str) -> Result<Document> {
    let function = db.get_document("functions", id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    Ok(function)
}
