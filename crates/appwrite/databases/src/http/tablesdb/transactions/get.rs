//! `GET /v1/tablesdb/transactions/:transactionId`:
//! `Modules/Databases/Http/TablesDB/Transactions/Get.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::get::{Params, SCOPES, get};
use crate::{Api, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/transactions/:transactionId",
    namespace: "tablesDB",
    name: "getTransaction",
    sdk: "getTransaction",
    scopes: SCOPES,
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..LABELS },
    summary: "Get transaction",
    description: "/docs/references/tablesdb/get-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transaction")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    get(context, Api::Tables, &params.transaction_id).await
}
