use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{BulkQueries, Field, ProductData};
use crate::http::databases::collections::documents::bulk::{Target, update};
use crate::http::databases::collections::documents::get::ProductTransactionId;
use crate::write::{ProductWriteDatabaseId, WRITE_LIMITS};
use crate::{Api, GROUPS, PRODUCT_LABELS};

params! { Params {
    database_id: param!("databaseId", ProductWriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", Uid, "Collection ID."),
    data: param!("data", ProductData, "Document data as JSON object. Include only attribute and value pairs to be updated."),
    queries: param!("queries", BulkQueries(Field::DocumentQueries { example: false }), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", ProductTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
    namespace: "vectorsDB",
    name: "updateVectorsDBDocuments",
    sdk: "updateDocuments",
    scopes: &["vectorsdb.documents.write"],
    audit: Some(Audit { event: "documents.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(crate::write::bulk_before_auth), ..PRODUCT_LABELS },
    summary: "Update documents",
    description: "/docs/references/vectorsdb/update-documents.md",
    group: "documents",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "documentList")],
    request_examples: serde_json::json!({
        "updateSelected": {
            "summary": "Update metadata on explicitly selected documents",
            "value": {
                "data": {"metadata": {"name": "Updated document"}},
                "queries": [r#"{"method":"equal","attribute":"$id","values":["<DOCUMENT_ID>"]}"#],
            },
        },
    }),
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, data, queries, transaction_id } = params;
    let target = Target { database_id, collection_id, transaction_id };
    update(context, Api::Vectors, target, data, queries).await
}
