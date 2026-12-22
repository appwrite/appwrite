//! `GET /v1/sites/:siteId/deployments/:deploymentId`: `Modules/Sites/Http/Deployments/Get.php`.

use utopia_http::{Method, Response};

use appwrite_compute::model::{self, DEPLOYMENT};
use appwrite_core::database::documents::is_text;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/:siteId/deployments/:deploymentId",
    namespace: "sites",
    name: "getDeployment",
    sdk: "getDeployment",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Get deployment",
    description: "Get a site deployment by its unique ID.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("deployment")],
    serve: Rust(action),
);

/// `GET /v1/sites/:siteId/deployments/:deploymentId`: a deployment of the site.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        site_id,
        // The deployment must belong to this site.
        deployment_id,
    } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;

    let deployment = db.get_document("deployments", &deployment_id, Vec::new(), false).await?;
    if deployment.is_empty() {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    if !is_text(&deployment, "resourceId", site.id()) || !is_text(&deployment, "resourceType", "sites") {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }

    model::render_one(context.render(), &DEPLOYMENT, &deployment, &[])
}
