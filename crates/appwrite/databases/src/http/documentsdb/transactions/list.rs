//! `GET /v1/documentsdb/transactions`:
//! `Modules/Databases/Http/DocumentsDB/Transactions/XList.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::list::{Params, list};
use crate::{Api, PRODUCT_LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/transactions",
    namespace: "documentsDB",
    name: "listDocumentsDBTransactions",
    sdk: "listTransactions",
    scopes: &["documentsdb.documents.read"],
    groups: GROUPS,
    labels: PRODUCT_LABELS,
    summary: "List transactions",
    description: "/docs/references/documentsdb/list-transactions.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transactionList")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    list(context, Api::Documents, params).await
}
