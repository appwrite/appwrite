use appwrite_core::platform::params::{Bool, ProjectCustomId, ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{Description, Dimension, Enabled, ProductPermissions};
use crate::http::schema;
use crate::http::schema::vectors::New;
use crate::{GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectCustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Collection name. Max length: 128 chars."),
    dimension: param!("dimension", Dimension, "Embedding dimension."),
    permissions: param!("permissions", ProductPermissions, "An array of permissions strings. By default, no user is granted with any permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    document_security: param!("documentSecurity", Bool(false), "Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    enabled: param!("enabled", Enabled, "Is collection enabled? When set to 'disabled', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled."),
    description: param!("description", Description, "Optional description for the collection."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/vectorsdb/:databaseId/collections",
    namespace: "vectorsDB",
    name: "createVectorsDBCollection",
    sdk: "createCollection",
    scopes: &["vectorsdb.collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].create"),
    audit: Some(Audit { event: "collection.create", resource: "database/{request.databaseId}/collection/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{response.$id}", ..PRODUCT_LABELS },
    summary: "Create collection",
    description: "/docs/references/vectorsdb/create-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "vectorsdbCollection")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, name, dimension, permissions, document_security, enabled, description } =
        params;
    let new =
        New { id: collection_id, name, dimension, permissions, security: document_security, enabled, description };
    schema::vectors::create(context, &database_id, new).await
}
