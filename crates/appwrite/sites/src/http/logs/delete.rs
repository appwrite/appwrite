use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", ProjectUid, "Site ID."),
    param!("logId", ProjectUid, "Log ID."),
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
    serve: Php,
);
