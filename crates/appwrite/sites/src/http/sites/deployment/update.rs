use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", ProjectUid, "Site ID."),
    param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/sites/:siteId/deployment",
    namespace: "sites",
    name: "updateSiteDeployment",
    sdk: "updateSiteDeployment",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].deployments.[deploymentId].update"),
    audit: Some(Audit { event: "deployment.update", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Update site's deployment",
    description: "Update the site active deployment. Use this endpoint to switch the code deployment that should be used when visitor opens your site.",
    group: "sites",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "site")],
    serve: Php,
);
