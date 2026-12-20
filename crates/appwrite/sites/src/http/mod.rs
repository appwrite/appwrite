//! HTTP actions, one file per route (`Modules/Sites/Http`).

pub mod deployments;
pub mod frameworks;
pub mod logs;
pub mod sites;
pub mod specifications;
pub mod templates;
pub mod variables;

use utopia_database::{Database, Document};

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTES: &[Route] = &[
    // Sites
    sites::get::ROUTE,
    sites::list::ROUTE,
    sites::delete::ROUTE,
    frameworks::list::ROUTE,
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

/// The `siteId` parameter's site.
pub(crate) async fn site_param(context: &mut Context) -> Result<(Database, Document)> {
    let db = context.db()?;
    let id = context.required_str("siteId", &appwrite_core::validators::uid_for(&db))?;
    let site = site(&db, &id).await?;
    Ok((db, site))
}
