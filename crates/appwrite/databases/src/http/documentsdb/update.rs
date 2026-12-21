use crate::LABELS;
use crate::http::database_fields::update_database_params;
use appwrite_core::platform::Group;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use utopia_http::Method;

update_database_params!(ProjectUid, name_optional: false);

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/documentsdb/:databaseId",
    namespace: "documentsDB",
    name: "updateDocumentsDBDatabase",
    sdk: "update",
    scopes: &["documentsdb.write"],
    event: Some("databases.[databaseId].update"),
    audit: Some(Audit { event: "database.update", resource: "database/{response.$id}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{response.$id}", ..LABELS },
    summary: "Update database",
    description: "/docs/references/documentsdb/update.md",
    group: "documentsdb",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "database")],
    serve: Php,
);
