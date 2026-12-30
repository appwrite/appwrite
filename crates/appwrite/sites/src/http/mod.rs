//! HTTP actions, one file per route (`Modules/Sites/Http`).

pub mod deployments;
pub mod frameworks;
pub mod logs;
pub mod runtimes;
pub mod sites;
pub mod specifications;
pub mod templates;
pub mod variables;

use utopia_database::{Database, Document, Kind};

use appwrite_compute::{report, vcs};
use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::unported::Unported;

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

/// The deployment `id` of `site`, or `deployment_not_found`.
pub(crate) async fn deployment(db: &Database, site: &Document, id: &str) -> Result<Document> {
    let deployment = db.get_document("deployments", id, Vec::new(), false).await?;
    if deployment.is_empty()
        || !is_text(&deployment, "resourceId", site.id())
        || !is_text(&deployment, "resourceType", "sites")
    {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    Ok(deployment)
}

/// The installation a change of `deployment` is reported through ([`appwrite_compute::report`]),
/// empty when nothing shows the deployment.
pub(crate) async fn reporter(
    context: &mut ActionContext<'_>,
    site: &Document,
    deployment: &Document,
) -> Result<Document> {
    let id = site.string_or_empty("installationId");
    if id.is_empty() || !report::is_shown(deployment) {
        return Ok(Document::default());
    }
    let platform = context.platform_db()?;
    let installation =
        platform.authorization().skip(platform.get_document("installations", &id, Vec::new(), false)).await?;
    check_credentials(context, &installation)?;
    Ok(installation)
}

/// Leaves an installation to PHP when this process has no credentials for its provider.
pub(crate) fn check_credentials(context: &mut ActionContext<'_>, installation: &Document) -> Result<()> {
    if vcs::is_configured(context.config(), installation) {
        return Ok(());
    }
    Err(context.refuse(Unported::ProviderCredentials))
}

/// Stopping a build calls Jobs and removes its staged source from build storage.
pub(crate) fn check_jobs(context: &mut ActionContext<'_>) -> Result<()> {
    let config = context.config();
    if config.jobs_host.is_empty()
        || config.jobs_secret.expose().is_empty()
        || !appwrite_core::device::code_configured()
        || context.is_shadow()
        || appwrite_core::shadow::dry_run().is_some()
    {
        return Err(context.refuse(Unported::DeploymentAccess));
    }
    Ok(())
}

/// Whether a write may or may not have been stored, so that it has to be read again.
pub(crate) fn is_uncertain(error: &utopia_database::Error) -> bool {
    matches!(error.kind(), Kind::Transaction | Kind::Unconfirmed)
}
