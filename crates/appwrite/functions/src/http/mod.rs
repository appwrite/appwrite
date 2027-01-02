//! HTTP actions, one file per route (`Modules/Functions/Http`).

pub mod deployments;
pub mod executions;
pub mod frameworks;
pub mod functions;
mod jobs;
pub mod runtimes;
pub mod specifications;
pub mod templates;
pub mod variables;

use utopia_database::{Database, Document};

use appwrite_core::platform::Route;
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTES: &[Route] = &[
    // Functions
    functions::create::ROUTE,
    functions::get::ROUTE,
    functions::update::ROUTE,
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
    jobs::event::create::ROUTE,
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

/// Load the parent function before reading its resources.
pub(crate) async fn find_function(db: &Database, id: &str) -> Result<Document> {
    let function = db.get_document("functions", id, Vec::new(), false).await?;
    if function.is_empty() {
        return Err(Error::new(ErrorType::FunctionNotFound));
    }
    Ok(function)
}
