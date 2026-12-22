use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use appwrite_core::platform::Group;

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/documentsdb/:databaseId/collections/:collectionId",
    namespace: "documentsDB",
    name: "deleteDocumentsDBCollection",
    sdk: "deleteCollection",
    scopes: &["documentsdb.collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].delete"),
    audit: Some(Audit { event: "collection.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Delete collection",
    description: "/docs/references/documentsdb/delete-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
