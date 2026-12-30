use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::operations::{ProductOperations, check_databases, stage};
use crate::write::WRITE_LIMITS;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    transaction_id: param!("transactionId", Uid, "Transaction ID."),
    operations: param!("operations", ProductOperations(Api::Vectors, Some(r#"[{"action":"create","databaseId":"<DATABASE_ID>","collectionId":"<COLLECTION_ID>","documentId":"<DOCUMENT_ID>","data":{"embeddings":[0.12,-0.55,0.88,1.02],"metadata":{"name":"First document"}}}]"#)), "Array of staged operations."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/vectorsdb/transactions/:transactionId/operations",
    namespace: "vectorsDB",
    name: "createVectorsDBOperations",
    sdk: "createOperations",
    scopes: &["vectorsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, before_abuse: Some(|context| Box::pin(check_databases(context, Api::Vectors))), ..PRODUCT_LABELS },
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { transaction_id, operations } = params;

    stage(context, Api::Vectors, transaction_id, operations).await
}
