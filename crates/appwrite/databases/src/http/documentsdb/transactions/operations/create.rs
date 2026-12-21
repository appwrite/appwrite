use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;
use crate::http::databases::transactions::GROUPS;
use crate::write::WRITE_LIMITS;

params! { spec Params {
    param!("transactionId", Uid, "Transaction ID."),
    param!("operations", Field::DocumentOperations { example: None }, "Array of staged operations."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/transactions/:transactionId/operations",
    namespace: "documentsDB",
    name: "createDocumentsDBOperations",
    sdk: "createOperations",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, ..LABELS },
    summary: "Create operations",
    description: "/docs/references/documentsdb/create-operations.md",
    group: "transactions",
    auth: &["Key", "Session", "JWT"],
    params: Params,
    responses: &[(201, "transaction")],
    request_examples: serde_json::json!({
        "createDocument": {
            "summary": "Stage a document creation",
            "value": {"operations": [{
                "action": "create",
                "databaseId": "<DATABASE_ID>",
                "collectionId": "<COLLECTION_ID>",
                "documentId": "<DOCUMENT_ID>",
                "data": {"username": "walter.obrien"},
            }]},
        },
    }),
    serve: Php,
);
