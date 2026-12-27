use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::params::{Bool, ProjectCustomId, ProjectUid, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{CollectionPermissions, Description, Enabled, SchemaDefinitions};
use crate::http::schema;
use crate::http::schema::collections::New;
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectCustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Collection name. Max length: 128 chars."),
    permissions: param!("permissions", CollectionPermissions, "An array of permissions strings. By default, no user is granted with any permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    document_security: param!("documentSecurity", Bool(false), "Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    enabled: param!("enabled", Enabled, "Is collection enabled? When set to 'disabled', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled."),
    attributes: param!("attributes", SchemaDefinitions, "Array of attribute definitions to create. Each attribute should contain: key (string), type (string: string, varchar, text, mediumtext, longtext, integer, bigint, double, boolean, datetime, point, linestring, polygon, email, url, ip, enum), size (integer, required for string and varchar types), required (boolean, optional), default (mixed, optional), array (boolean, optional), and type-specific options."),
    indexes: param!("indexes", SchemaDefinitions, "Array of index definitions to create. Each index should contain: key (string), type (string: key, fulltext, unique, spatial, trigram), attributes (array of attribute keys), orders (array of ASC/DESC, optional), and lengths (array of integers, optional)."),
    description: param!("description", Description, "Optional description for the collection."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/:databaseId/collections",
    namespace: "databases",
    name: "createCollection",
    sdk: "createCollection",
    scopes: &["collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].create"),
    audit: Some(Audit { event: "collection.create", resource: "database/{request.databaseId}/collection/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{response.$id}", ..LABELS },
    summary: "Create collections",
    description: "/docs/references/databases/create-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "collection")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createTable" },
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        name,
        permissions,
        document_security,
        enabled,
        attributes,
        indexes,
        description,
    } = params;
    let new = New {
        id: collection_id,
        name,
        permissions,
        security: document_security,
        enabled,
        columns: attributes,
        indexes,
        description,
    };
    schema::collections::create(context, Api::Collections, &database_id, new).await
}
