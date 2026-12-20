use appwrite_core::platform::params::{Bool, ProjectUid, RequiredText};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", Field::ProjectCustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Table name. Max length: 128 chars."),
    param!("permissions", Field::CollectionPermissions { nullable: true }, "An array of permissions strings. By default, no user is granted with any permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("rowSecurity", Bool(false), "Enables configuring permissions for individual rows. A user needs one of row or table level permissions to access a row. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("enabled", Field::Enabled, "Is table enabled? When set to 'disabled', users cannot access the table but Server SDKs with and API key can still read and write to the table. No data is lost when this is toggled."),
    param!("columns", Field::SchemaDefinitions, "Array of column definitions to create. Each column should contain: key (string), type (string: string, varchar, text, mediumtext, longtext, integer, bigint, double, boolean, datetime, point, linestring, polygon, email, url, ip, enum), size (integer, required for string and varchar types), required (boolean, optional), default (mixed, optional), array (boolean, optional), and type-specific options."),
    param!("indexes", Field::SchemaDefinitions, "Array of index definitions to create. Each index should contain: key (string), type (string: key, fulltext, unique, spatial, trigram), attributes (array of column keys), orders (array of ASC/DESC, optional), and lengths (array of integers, optional)."),
    param!("description", Field::Description, "Optional description for the table."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables",
    namespace: "tablesDB",
    name: "createTable",
    sdk: "createTable",
    scopes: &["tables.write", "collections.write"],
    event: Some("databases.[databaseId].tables.[tableId].create"),
    audit: Some(Audit { event: "table.create", resource: "database/{request.databaseId}/table/{response.$id}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{response.$id}", ..LABELS },
    summary: "Create table",
    description: "/docs/references/tablesdb/create-table.md",
    group: "tables",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "table")],
    serve: Php,
);
