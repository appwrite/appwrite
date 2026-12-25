use appwrite_core::platform::{Audit, Group, Labels, Route};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Format;

super::super::update_formatted_params!(
    Format::Url,
    "Default value for column when not provided. Cannot be set when column is required."
);

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/:databaseId/tables/:tableId/columns/url/:key",
    namespace: "tablesDB",
    name: "updateUrlColumn",
    sdk: "updateUrlColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].update"),
    audit: Some(Audit { event: "column.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Update URL column",
    description: "/docs/references/tablesdb/update-url-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "columnUrl")],
    serve: Ready(action),
);
