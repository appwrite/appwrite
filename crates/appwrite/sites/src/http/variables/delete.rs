//! `DELETE /v1/sites/:siteId/variables/:variableId`: `Modules/Sites/Http/Variables/Delete.php`.

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site unique ID."),
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/sites/:siteId/variables/:variableId",
    namespace: "sites",
    name: "deleteVariable",
    sdk: "deleteVariable",
    scopes: &["sites.write"],
    event: Some("variables.[variableId].delete"),
    audit: Some(Audit { event: "variable.delete", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Delete variable",
    description: "Delete a variable by its unique ID.",
    group: "variables",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { site_id, variable_id } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;
    let variable = appwrite_compute::variables::get(&db, &site, "site", &variable_id).await?;

    context.commit();
    db.delete_document("variables", variable.id()).await?;
    crate::http::outdate(&db, &site).await?;
    context.event_param("variableId", variable.id());

    Ok(context.no_content())
}
