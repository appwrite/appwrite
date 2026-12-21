//! `GET /v1/sites/:siteId/logs/:logId`: `Modules/Sites/Http/Logs/Get.php`.

use utopia_http::{Method, Response};

use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::http::logs::{fail_when_timed_out, site, timeout};
use crate::{GROUPS, LABELS, LOG_READ};
use appwrite_core::database::documents::{is_text, sequence_text};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    log_id: param!("logId", ProjectUid, "Log ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/sites/:siteId/logs/:logId",
    namespace: "sites",
    name: "getLog",
    sdk: "getLog",
    scopes: LOG_READ,
    groups: GROUPS,
    labels: LABELS,
    summary: "Get log",
    description: "Get a site request log by its unique ID.",
    group: "logs",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("execution")],
    serve: Rust(action),
);

/// `GET /v1/sites/:siteId/logs/:logId`: a log of the site, `failed` once it has waited past the
/// site's timeout.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        site_id,
        // The log must belong to this site.
        log_id,
    } = params;

    let db = context.db()?;
    let site = site(&db, &site_id).await?;

    let mut log = context.execution_store().get(&context.project().id, &log_id, None).await?;
    if log.is_empty()
        || !is_text(&log, "resourceType", "sites")
        || !is_text(&log, "resourceInternalId", &sequence_text(&site))
    {
        return Err(Error::new(ErrorType::LogNotFound));
    }
    fail_when_timed_out(&mut log, timeout(&site));

    model::render_one(context.render(), &EXECUTION, &log, &[])
}
