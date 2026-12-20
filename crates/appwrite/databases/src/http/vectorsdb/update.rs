use crate::LABELS;
use crate::http::database_fields::update_database_params;
use appwrite_core::platform::Group;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use utopia_http::Method;

update_database_params!(Uid, name_optional: false);

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/vectorsdb/:databaseId",
    namespace: "vectorsDB",
    name: "updateVectorsDBDatabase",
    sdk: "update",
    scopes: &["vectorsdb.write"],
    event: Some("databases.[databaseId].update"),
    audit: Some(Audit { event: "database.update", resource: "database/{response.$id}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{response.$id}", ..LABELS },
    summary: "Update database",
    description: "/docs/references/vectorsdb/update.md",
    group: "vectorsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "database")],
    serve: Php,
);
