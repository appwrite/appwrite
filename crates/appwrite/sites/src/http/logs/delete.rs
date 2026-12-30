//! `DELETE /v1/sites/:siteId/logs/:logId`: `Modules/Sites/Http/Logs/Delete.php`.

use appwrite_compute::executions::store::Store;
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    log_id: param!("logId", ProjectUid, "Log ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/sites/:siteId/logs/:logId",
    namespace: "sites",
    name: "deleteLog",
    sdk: "deleteLog",
    scopes: &["log.write"],
    event: Some("sites.[siteId].logs.[logId].delete"),
    audit: Some(Audit { event: "logs.delete", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Delete log",
    description: "Delete a site log by its unique ID.",
    group: "logs",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

/// A disabled site's logs can be deleted, though not read.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { site_id, log_id } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;
    let log = crate::http::logs::log(context, &site, &log_id).await?;

    context.commit();
    Store::new(context).delete(&context.project().id, &log).await?;
    context.event_param("siteId", site.id());
    context.event_param("logId", log.id());
    let payload = model::payload(context.render(), &EXECUTION, &log, &[])?;
    context.event_payload(&payload);

    Ok(context.no_content())
}
