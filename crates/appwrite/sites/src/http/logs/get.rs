//! `GET /v1/sites/:siteId/logs/:logId`: `Modules/Sites/Http/Logs/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_functions::model::{self, EXECUTION};

use crate::LOG_READ;
use crate::http::logs::{fail_when_timed_out, site, timeout};
use appwrite_core::database::documents::{is_text, sequence_text};
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId/logs/:logId",
    name: "getLog",
    sdk: "getLog",
    scopes: LOG_READ,
    usage: "",
    action: action
);

/// `GET /v1/sites/:siteId/logs/:logId`: a log of the site, `failed` once it has waited past the
/// site's timeout.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let site_id = context.required_str("siteId", &uid_for(&db))?;
    let log_id = context.required_str("logId", &uid_for(&db))?;
    let site = site(&db, &site_id).await?;
    let mut log = context.state.executions.get(&context.project.id, &log_id, None).await?;
    if log.is_empty()
        || !is_text(&log, "resourceType", "sites")
        || !is_text(&log, "resourceInternalId", &sequence_text(&site))
    {
        return Err(Error::new(ErrorType::LogNotFound));
    }
    fail_when_timed_out(&mut log, timeout(&site));
    model::one(context, &EXECUTION, &log, &[])
}
