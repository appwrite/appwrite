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
    operations: param!("operations", ProductOperations(Api::Documents, None), "Array of staged operations."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/transactions/:transactionId/operations",
    namespace: "documentsDB",
    name: "createDocumentsDBOperations",
    sdk: "createOperations",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, before_abuse: Some(|context| Box::pin(check_databases(context, Api::Documents))), ..PRODUCT_LABELS },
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { transaction_id, operations } = params;

    stage(context, Api::Documents, transaction_id, operations).await
}
