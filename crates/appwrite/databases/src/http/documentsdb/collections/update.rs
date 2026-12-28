use appwrite_core::platform::params::{Bool, Uid};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{NewName, ProductPermissions, UpdateDescription, UpdateEnabled, UpdateSecurity};
use crate::http::schema;
use crate::http::schema::collections::Changes;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
    name: param!("name", NewName, "Collection name. Max length: 128 chars."),
    permissions: param!("permissions", ProductPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    document_security: param!("documentSecurity", UpdateSecurity, "Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    enabled: param!("enabled", UpdateEnabled, "Is collection enabled? When set to 'disabled', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled."),
    purge: param!("purge", Bool(false), "When true, purge all cached list responses for this collection as part of the update. Use this to force readers to see fresh data immediately instead of waiting for the cache TTL to expire."),
    description: param!("description", UpdateDescription, "Optional description for the collection."),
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
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Update collection",
    description: "/docs/references/documentsdb/update-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "collection")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, name, permissions, document_security, enabled, purge, description } =
        params;
    let changes = Changes {
        name: Some(name),
        permissions,
        security: document_security,
        enabled,
        description,
        dimension: None,
        purge,
    };
    schema::collections::update(context, Api::Documents, &database_id, &collection_id, changes).await
}
