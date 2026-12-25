use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::params::{Bool, ProjectUid};
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{
    CollectionPermissions, UpdateDescription, UpdateEnabled, UpdateName, UpdateSecurity,
};
use crate::http::schema;
use crate::http::schema::collections::Changes;
use crate::{Api, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    name: param!("name", UpdateName, "Collection name. Max length: 128 chars."),
    permissions: param!("permissions", CollectionPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    document_security: param!("documentSecurity", UpdateSecurity, "Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    enabled: param!("enabled", UpdateEnabled, "Is collection enabled? When set to 'disabled', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled."),
    purge: param!("purge", Bool(false), "When true, purge all cached list responses for this collection as part of the update. Use this to force readers to see fresh data immediately instead of waiting for the cache TTL to expire."),
    description: param!("description", UpdateDescription, "Optional description for the collection."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/databases/:databaseId/collections/:collectionId",
    namespace: "databases",
    name: "updateCollection",
    sdk: "updateCollection",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].update"),
    audit: Some(Audit { event: "collection.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update collection",
    description: "/docs/references/databases/update-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "collection")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateTable" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, name, permissions, document_security, enabled, purge, description } =
        params;
    let changes =
        Changes { name, permissions, security: document_security, enabled, description, dimension: None, purge };
    schema::collections::update(context, Api::Collections, &database_id, &collection_id, changes).await
}
