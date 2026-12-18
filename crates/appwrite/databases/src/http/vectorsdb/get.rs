use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{ok, param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/vectorsdb/:databaseId",
    namespace: "vectorsDB",
    name: "getVectorsDBDatabase",
    sdk: "get",
    scopes: &["vectorsdb.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}", ..LABELS },
    summary: "Get database",
    description: "/docs/references/vectorsdb/get.md",
    group: "vectorsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("database")],
    serve: Php,
);
