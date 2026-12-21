use crate::GROUPS;
use crate::LABELS;
use crate::http::database_fields::create_database_params;
use appwrite_core::platform::{Audit, Labels, Route};
use utopia_http::Method;

create_database_params!(crate::http::database_fields::Field::ProjectCustomId);

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb",
    namespace: "tablesDB",
    name: "createTablesDatabase",
    sdk: "create",
    scopes: &["databases.write"],
    event: Some("databases.[databaseId].create"),
    audit: Some(Audit { event: "database.create", resource: "database/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{response.$id}", ..LABELS },
    summary: "Create database",
    description: "/docs/references/tablesdb/create.md",
    group: "tablesdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "database")],
    serve: Php,
);
