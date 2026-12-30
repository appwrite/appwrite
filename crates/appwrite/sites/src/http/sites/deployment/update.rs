//! `PATCH /v1/sites/:siteId/deployment`: `Modules/Sites/Http/Sites/Deployment/Update.php`.

use appwrite_compute::activation;
use appwrite_compute::model::{self, SITE};
use appwrite_core::database::documents::{Attributes, is_text, text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::Document;
use utopia_http::{Method, Response};

use crate::http::sites::internal_id;
use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id, deployment_id } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;
    let deployment = db.get_document("deployments", &deployment_id, Vec::new(), false).await?;
    if deployment.is_empty()
        || !is_text(&deployment, "resourceId", site.id())
        || !is_text(&deployment, "resourceType", "sites")
    {
        return Err(Error::new(ErrorType::DeploymentNotFound));
    }
    if !is_text(&deployment, "status", "ready") {
        return Err(Error::new(ErrorType::BuildNotReady));
    }

    context.commit();
    let update = Document::from_pairs([
        ("deploymentInternalId", internal_id(&deployment)),
        ("deploymentId", deployment.id().into()),
        ("deploymentScreenshotDark", deployment.string_or_empty("screenshotDark").as_str().into()),
        ("deploymentScreenshotLight", deployment.string_or_empty("screenshotLight").as_str().into()),
        ("deploymentCreatedAt", text(deployment.created_at())),
    ])?;
    let site = db.update_document("sites", site.id(), update).await?;
    activation::point_rules(context, "site", &site, &deployment).await?;

    context.event_param("siteId", site.id());
    context.event_param("deploymentId", deployment.id());

    model::render_one(context.render(), &SITE, &site, context.site_attributes())
}
