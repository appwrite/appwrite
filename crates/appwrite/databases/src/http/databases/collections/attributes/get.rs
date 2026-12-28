//! `GET /v1/databases/:databaseId/collections/:collectionId/attributes/:key`.

use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};
use utopia_http::{Method, Response};

use crate::http::schema::{self, AttributeKey};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ProjectUid, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID."),
    key: param!("key", AttributeKey, "Attribute Key."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/:databaseId/collections/:collectionId/attributes/:key",
    namespace: "databases",
    name: "getAttribute",
    sdk: "getAttribute",
    scopes: &["collections.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Get attribute",
    description: "/docs/references/databases/get-attribute.md",
    group: "attributes",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[
        ok!("attributeBoolean"),
        ok!("attributeBigint"),
        ok!("attributeInteger"),
        ok!("attributeFloat"),
        ok!("attributeEmail"),
        ok!("attributeEnum"),
        ok!("attributeUrl"),
        ok!("attributeIp"),
        ok!("attributeDatetime"),
        ok!("attributeRelationship"),
        ok!("attributePoint"),
        ok!("attributeLine"),
        ok!("attributePolygon"),
        ok!("attributeVarchar"),
        ok!("attributeText"),
        ok!("attributeMediumtext"),
        ok!("attributeLongtext"),
        ok!("attributeString"),
    ],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.getColumn" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        // Both APIs look up the parent in the project catalog.
        collection_id,
        key,
    } = params;

    let db = context.db()?;

    schema::get_attribute(context, &db, Api::Collections, &database_id, &collection_id, &key).await
}
