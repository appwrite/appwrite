use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/:databaseId",
    namespace: "documentsDB",
    name: "getDocumentsDBDatabase",
    sdk: "get",
    scopes: &["documentsdb.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", ..LABELS },
    summary: "Get database",
    description: "/docs/references/documentsdb/get.md",
    group: "documentsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("database")],
    serve: Php,
);
