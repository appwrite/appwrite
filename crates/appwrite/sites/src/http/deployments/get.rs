//! `GET /v1/sites/:siteId/deployments/:deploymentId`: `Modules/Sites/Http/Deployments/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_functions::model::{self, DEPLOYMENT};

use crate::READ;
use appwrite_core::database::documents::is_text;
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId/deployments/:deploymentId",
    name: "getDeployment",
    sdk: "getDeployment",
    scopes: READ,
    usage: "site/{request.siteId}",
    action: action
);

/// `GET /v1/sites/:siteId/deployments/:deploymentId`: a deployment of the site.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let site_id = context.required_str("siteId", &uid_for(&db))?;
    let deployment_id = context.required_str("deploymentId", &uid_for(&db))?;
    let site = crate::http::site(&db, &site_id).await?;
    let deployment = db.get_document("deployments", &deployment_id, Vec::new(), false).await?;
    if deployment.is_empty() {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    if !is_text(&deployment, "resourceId", site.id()) || !is_text(&deployment, "resourceType", "sites") {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    model::one(context, &DEPLOYMENT, &deployment, &[])
}
