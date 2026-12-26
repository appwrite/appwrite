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
    table_id: param!("tableId", ProjectCustomId, "Unique Id. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Table name. Max length: 128 chars."),
    permissions: param!("permissions", CollectionPermissions, "An array of permissions strings. By default, no user is granted with any permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    row_security: param!("rowSecurity", Bool(false), "Enables configuring permissions for individual rows. A user needs one of row or table level permissions to access a row. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    enabled: param!("enabled", Enabled, "Is table enabled? When set to 'disabled', users cannot access the table but Server SDKs with and API key can still read and write to the table. No data is lost when this is toggled."),
    columns: param!("columns", SchemaDefinitions, "Array of column definitions to create. Each column should contain: key (string), type (string: string, varchar, text, mediumtext, longtext, integer, bigint, double, boolean, datetime, point, linestring, polygon, email, url, ip, enum), size (integer, required for string and varchar types), required (boolean, optional), default (mixed, optional), array (boolean, optional), and type-specific options."),
    indexes: param!("indexes", SchemaDefinitions, "Array of index definitions to create. Each index should contain: key (string), type (string: key, fulltext, unique, spatial, trigram), attributes (array of column keys), orders (array of ASC/DESC, optional), and lengths (array of integers, optional)."),
    description: param!("description", Description, "Optional description for the table."),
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
    serve: Ready(action),
);

pub(crate) async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, table_id, name, permissions, row_security, enabled, columns, indexes, description } =
        params;
    let new = New { id: table_id, name, permissions, security: row_security, enabled, columns, indexes, description };
    schema::collections::create(context, Api::Tables, &database_id, new).await
}
