use appwrite_core::ok;
use appwrite_core::platform::Route;
use utopia_http::Method;

use crate::http::database_fields::list_database_params;
use crate::{GROUPS, LABELS};

list_database_params!();

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb",
    namespace: "documentsDB",
    name: "listDocumentsDBDatabases",
    sdk: "list",
    scopes: &["documentsdb.read"],
    groups: GROUPS,
    labels: LABELS,
    summary: "List databases",
    description: "/docs/references/documentsdb/list.md",
    group: "documentsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("databaseList")],
    serve: Php,
);
