//! HTTP actions, one file per route (`Modules/Sites/Http`).

pub mod deployments;
pub mod frameworks;
pub mod logs;
pub mod runtimes;
pub mod sites;
pub mod specifications;
pub mod templates;
pub mod variables;

use utopia_database::{Database, Document, Value};

use appwrite_core::platform::Route;
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTES: &[Route] = &[
    // Sites
    sites::create::ROUTE,
    sites::get::ROUTE,
    sites::list::ROUTE,
    sites::update::ROUTE,
    sites::delete::ROUTE,
    frameworks::list::ROUTE,
    runtimes::list::ROUTE,
    // Deployments
    deployments::create::ROUTE,
    deployments::template::create::ROUTE,
    deployments::vcs::create::ROUTE,
    deployments::get::ROUTE,
    deployments::list::ROUTE,
    sites::deployment::update::ROUTE,
    deployments::delete::ROUTE,
    deployments::download::get::ROUTE,
    deployments::duplicate::create::ROUTE,
    deployments::status::update::ROUTE,
    // Logs
    logs::get::ROUTE,
    logs::list::ROUTE,
    logs::delete::ROUTE,
    // Variables
    variables::create::ROUTE,
    variables::get::ROUTE,
    variables::list::ROUTE,
    variables::update::ROUTE,
    variables::delete::ROUTE,
    templates::list::ROUTE,
    templates::get::ROUTE,
    specifications::list::ROUTE,
];

/// `$dbForProject->getDocument('sites', $siteId)`, or `site_not_found`.
pub(crate) async fn site(db: &Database, id: &str) -> Result<Document> {
    let site = db.get_document("sites", id, Vec::new(), false).await?;
    if site.is_empty() {
        return Err(Error::new(ErrorType::SiteNotFound));
    }
    Ok(site)
}

/// Marks a site as changed since its active deployment was built.
pub(crate) async fn outdate(db: &Database, site: &Document) -> Result<()> {
    let update = Document::from_pairs([("live", Value::Bool(false))])?;
    db.update_document("sites", site.id(), update).await?;
    Ok(())
}
