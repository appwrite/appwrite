use crate::GROUPS;
use crate::LABELS;
use crate::http::database_fields::create_database_params;
use appwrite_core::platform::{Audit, Labels, Route};
use utopia_http::Method;

create_database_params!(appwrite_core::platform::params::CustomId);

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/vectorsdb",
    namespace: "vectorsDB",
    name: "createVectorsDBDatabase",
    sdk: "create",
    scopes: &["vectorsdb.write"],
    event: Some("databases.[databaseId].create"),
    audit: Some(Audit { event: "database.create", resource: "database/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{response.$id}", ..LABELS },
    summary: "Create database",
    description: "/docs/references/vectorsdb/create.md",
    group: "vectorsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "database")],
    serve: Php,
);
