use appwrite_core::platform::{Audit, Group, Labels, Route};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Format;

super::super::create_formatted_params!(
    Format::Url,
    "Default value for column when not provided. Cannot be set when column is required."
);

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/columns/url",
    namespace: "tablesDB",
    name: "createUrlColumn",
    sdk: "createUrlColumn",
    scopes: &["tables.write", "collections.write", "columns.write", "attributes.write"],
    event: Some("databases.[databaseId].tables.[tableId].columns.[columnId].create"),
    audit: Some(Audit { event: "column.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Create URL column",
    description: "/docs/references/tablesdb/create-url-column.md",
    group: "columns",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(202, "columnUrl")],
    serve: Ready(action),
);
