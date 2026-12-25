//! `GET /v1/tablesdb/transactions`:
//! `Modules/Databases/Http/TablesDB/Transactions/XList.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::get::SCOPES;
use crate::http::databases::transactions::list::{Params, list};
use crate::{Api, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/transactions",
    namespace: "tablesDB",
    name: "listTransactions",
    sdk: "listTransactions",
    scopes: SCOPES,
    groups: GROUPS,
    labels: LABELS,
    summary: "List transactions",
    description: "/docs/references/tablesdb/list-transactions.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transactionList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    list(context, Api::Tables, params).await
}
