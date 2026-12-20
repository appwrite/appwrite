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
    param!("operations", Field::DocumentOperations { example: Some(r#"[{"action":"create","databaseId":"<DATABASE_ID>","collectionId":"<COLLECTION_ID>","documentId":"<DOCUMENT_ID>","data":{"embeddings":[0.12,-0.55,0.88,1.02],"metadata":{"name":"First document"}}}]"#) }, "Array of staged operations."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/vectorsdb/transactions/:transactionId/operations",
    namespace: "vectorsDB",
    name: "createVectorsDBOperations",
    sdk: "createOperations",
    scopes: &["vectorsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, ..LABELS },
    summary: "Create operations",
    description: "/docs/references/vectorsdb/create-operations.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(201, "transaction")],
    request_examples: serde_json::json!({
        "createDocument": {
            "summary": "Stage a document creation in a four-dimensional collection",
            "value": {"operations": [{
                "action": "create",
                "databaseId": "<DATABASE_ID>",
                "collectionId": "<COLLECTION_ID>",
                "documentId": "<DOCUMENT_ID>",
                "data": {"embeddings": [0.12, -0.55, 0.88, 1.02], "metadata": {"name": "Example document"}},
            }]},
        },
    }),
    serve: Php,
);
