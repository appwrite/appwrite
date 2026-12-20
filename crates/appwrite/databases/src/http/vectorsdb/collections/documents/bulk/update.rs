use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::WRITE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID."),
    param!("data", Field::DocumentData, "Document data as JSON object. Include only attribute and value pairs to be updated."),
    param!("queries", Field::DocumentQueries { example: false }, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    param!("transactionId", Field::TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/vectorsdb/:databaseId/collections/:collectionId/documents",
    namespace: "vectorsDB",
    name: "updateVectorsDBDocuments",
    sdk: "updateDocuments",
    scopes: &["vectorsdb.documents.write"],
    audit: Some(Audit { event: "documents.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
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
    serve: Php,
);
