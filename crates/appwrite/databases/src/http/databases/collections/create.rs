use appwrite_core::platform::params::{Bool, ProjectUid, RequiredText, SdkOptions};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", Field::ProjectCustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Collection name. Max length: 128 chars."),
    param!("permissions", Field::CollectionPermissions { nullable: true }, "An array of permissions strings. By default, no user is granted with any permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("documentSecurity", Bool(false), "Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("enabled", Field::Enabled, "Is collection enabled? When set to 'disabled', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled."),
    param!("attributes", Field::SchemaDefinitions, "Array of attribute definitions to create. Each attribute should contain: key (string), type (string: string, varchar, text, mediumtext, longtext, integer, bigint, double, boolean, datetime, point, linestring, polygon, email, url, ip, enum), size (integer, required for string and varchar types), required (boolean, optional), default (mixed, optional), array (boolean, optional), and type-specific options."),
    param!("indexes", Field::SchemaDefinitions, "Array of index definitions to create. Each index should contain: key (string), type (string: key, fulltext, unique, spatial, trigram), attributes (array of attribute keys), orders (array of ASC/DESC, optional), and lengths (array of integers, optional)."),
    param!("description", Field::Description, "Optional description for the collection."),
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
    serve: Php,
);
