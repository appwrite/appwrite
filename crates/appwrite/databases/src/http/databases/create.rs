use crate::GROUPS;
use crate::LABELS;
use crate::http::database_fields::create_database_params;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{Audit, Labels, Route};
use utopia_http::Method;

create_database_params!(crate::http::database_fields::Field::ProjectCustomId);

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases",
    namespace: "databases",
    name: "createDatabase",
    sdk: "create",
    scopes: &["databases.write"],
    event: Some("databases.[databaseId].create"),
    audit: Some(Audit { event: "database.create", resource: "database/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{response.$id}", ..LABELS },
    summary: "Create database",
    description: "/docs/references/databases/create.md",
    group: "databases",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "database")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.create" },
    sdk_aliases: &[],
    serve: Php,
);
