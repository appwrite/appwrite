use appwrite_core::ok;
use appwrite_core::platform::Route;
use utopia_http::Method;

use crate::http::database_fields::list_database_params;
use crate::{GROUPS, LABELS};

list_database_params!();

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/vectorsdb",
    namespace: "vectorsDB",
    name: "listVectorsDBDatabases",
    sdk: "list",
    scopes: &["vectorsdb.read"],
    groups: GROUPS,
    labels: LABELS,
    summary: "List databases",
    description: "/docs/references/vectorsdb/list.md",
    group: "vectorsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("databaseList")],
    serve: Php,
);
