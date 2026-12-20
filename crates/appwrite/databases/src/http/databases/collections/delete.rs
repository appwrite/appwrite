use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use appwrite_core::platform::Group;
use appwrite_core::platform::params::SdkOptions;

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/:databaseId/collections/:collectionId",
    namespace: "databases",
    name: "deleteCollection",
    sdk: "deleteCollection",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].delete"),
    audit: Some(Audit { event: "collection.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Delete collection",
    description: "/docs/references/databases/delete-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.deleteTable" },
    serve: Php,
);
