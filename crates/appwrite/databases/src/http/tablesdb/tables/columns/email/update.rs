use appwrite_core::platform::{Audit, Group, Labels, Route};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Format;

super::super::update_formatted_params!(
    Format::Email,
    "Default value for column when not provided. Cannot be set when column is required."
);

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/:databaseId/tables/:tableId/columns/email/:key",
    namespace: "tablesDB",
    name: "updateEmailColumn",
    sdk: "updateEmailColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].update"),
    audit: Some(Audit { event: "column.update", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Update email column",
    description: "/docs/references/tablesdb/update-email-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "columnEmail")],
    serve: Ready(action),
);
