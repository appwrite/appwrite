use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Group, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::schema;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", Uid, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/documentsdb/:databaseId/collections/:collectionId",
    namespace: "documentsDB",
    name: "deleteDocumentsDBCollection",
    sdk: "deleteCollection",
    scopes: &["documentsdb.collections.write"],
    event: Some("databases.[databaseId].collections.[collectionId].delete"),
    audit: Some(Audit { event: "collection.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: &[Group::Api, Group::Database, Group::Schema],
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..PRODUCT_LABELS },
    summary: "Delete collection",
    description: "/docs/references/documentsdb/delete-collection.md",
    group: "collections",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id } = params;
    schema::collections::delete(context, Api::Documents, &database_id, &collection_id).await
}
