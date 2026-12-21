use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::WRITE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("collectionId", ProjectUid, "Collection ID."),
    param!("data", Field::CreateDocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":33,"isAdmin":false}"#), "Document data as JSON object. Include only attribute and value pairs to be updated."),
    param!("queries", Field::DocumentQueries { example: false }, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    param!("transactionId", Field::ProjectTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "updateDocuments",
    sdk: "updateDocuments",
    scopes: &["documents.write"],
    audit: Some(Audit { event: "documents.update", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Update documents",
    description: "/docs/references/databases/update-documents.md",
    group: "documents",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "documentList")],
    request_examples: serde_json::json!({
        "updateSelected": {
            "summary": "Update explicitly selected documents",
            "value": {
                "data": {"username": "walter.obrien"},
                "queries": [r#"{"method":"equal","attribute":"$id","values":["<DOCUMENT_ID>"]}"#],
            },
        },
    }),
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateRows" },
    serve: Php,
);
