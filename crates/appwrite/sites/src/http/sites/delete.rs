//! `DELETE /v1/sites/:siteId`: `Modules/Sites/Http/Sites/Delete.php`.

use appwrite_compute::removal;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/sites/:siteId",
    namespace: "sites",
    name: "deleteSite",
    sdk: "delete",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].delete"),
    audit: Some(Audit { event: "site.delete", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Delete site",
    description: "Delete a site by its unique ID.",
    group: "sites",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { site_id } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;

    context.commit();
    if !db.delete_document("sites", site.id()).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove site from DB"));
    }

    context.event_param("siteId", site.id());
    removal::clean_up(context, "sites", "site", site).await?;

    Ok(context.no_content())
}
