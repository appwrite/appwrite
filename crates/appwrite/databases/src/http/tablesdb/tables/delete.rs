use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use appwrite_core::platform::Group;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/tablesdb/:databaseId/tables/:tableId",
    namespace: "tablesDB",
    name: "deleteTable",
    sdk: "deleteTable",
    scopes: &["tables.write", "collections.write"],
    event: Some("databases.[databaseId].tables.[tableId].delete"),
    audit: Some(Audit { event: "table.delete", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Delete table",
    description: "/docs/references/tablesdb/delete-table.md",
    group: "tables",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
