//! `Modules/Databases/Http/Databases/Transactions/Operations/Create.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};

use crate::DOCUMENTS_WRITE;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::operations::{Operations, check_databases, stage};
use crate::write::WRITE_LIMITS;
use crate::{Api, LABELS};

params! { Params {
    transaction_id: param!("transactionId", ProjectUid, "Transaction ID."),
    operations: param!("operations", Operations(Api::Collections), "Array of staged operations."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/databases/transactions/:transactionId/operations",
    namespace: "databases",
    name: "createDatabasesTransactionOperations",
    sdk: "createOperations",
    scopes: DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels {
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_abuse: Some(|context| Box::pin(check_databases(context, Api::Collections))),
        ..LABELS
    },
    summary: "Create operations",
    description: "/docs/references/databases/create-operations.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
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
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.createOperations" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        transaction_id,
        // Operations are staged together in request order.
        operations,
    } = params;

    stage(context, Api::Collections, transaction_id, operations).await
}
