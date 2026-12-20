use appwrite_core::platform::params::{Bool, Uid};
use appwrite_core::platform::{Audit, Group, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID."),
    param!("name", Field::UpdateName { optional: false }, "Collection name. Max length: 128 chars."),
    param!("permissions", Field::CollectionPermissions { nullable: false }, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("documentSecurity", Field::UpdateSecurity, "Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("enabled", Field::UpdateEnabled, "Is collection enabled? When set to 'disabled', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled."),
    param!("purge", Bool(false), "When true, purge all cached list responses for this collection as part of the update. Use this to force readers to see fresh data immediately instead of waiting for the cache TTL to expire."),
    param!("description", Field::UpdateDescription, "Optional description for the collection."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/documentsdb/:databaseId/collections/:collectionId",
    namespace: "documentsDB",
    name: "updateDocumentsDBCollection",
    sdk: "updateCollection",
    scopes: &["documentsdb.collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].update"),
    audit: Some(Audit { event: "collection.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update collection",
    description: "/docs/references/documentsdb/update-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "collection")],
    serve: Php,
);
