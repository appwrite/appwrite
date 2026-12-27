//! `Modules/Databases/Http/TablesDB/Transactions/Operations/Create.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::operations::{Operations, check_databases, stage};
use crate::http::tablesdb::transactions::WRITE;
use crate::write::WRITE_LIMITS;
use crate::{Api, LABELS};

params! { Params {
    transaction_id: param!("transactionId", ProjectUid, "Transaction ID."),
    operations: param!("operations", Operations(Api::Tables), "Array of staged operations."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/transactions/:transactionId/operations",
    namespace: "tablesDB",
    name: "createOperations",
    sdk: "createOperations",
    scopes: WRITE,
    groups: GROUPS,
    labels: Labels {
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_abuse: Some(|context| Box::pin(check_databases(context, Api::Tables))),
        ..LABELS
    },
    summary: "Create operations",
    description: "/docs/references/tablesdb/create-operations.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(201, "transaction")],
    request_examples: serde_json::json!({
        "createRow": {
            "summary": "Stage a row creation",
            "value": {"operations": [{
                "action": "create",
                "databaseId": "<DATABASE_ID>",
                "tableId": "<TABLE_ID>",
                "rowId": "<ROW_ID>",
                "data": {"username": "walter.obrien"},
            }]},
        },
    }),
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        transaction_id,
        // Operations are staged together in request order.
        operations,
    } = params;

    stage(context, Api::Tables, transaction_id, operations).await
}
