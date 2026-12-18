//! `GET /v1/documentsdb/transactions`:
//! `Modules/Databases/Http/DocumentsDB/Transactions/XList.php`.

use utopia_http::Method;

use appwrite_core::ok;
use appwrite_core::platform::Route;

use crate::LABELS;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::list::Params;

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/transactions",
    namespace: "documentsDB",
    name: "listDocumentsDBTransactions",
    sdk: "listTransactions",
    scopes: &["documentsdb.documents.read"],
    groups: GROUPS,
    labels: LABELS,
    summary: "List transactions",
    description: "/docs/references/documentsdb/list-transactions.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transactionList")],
    serve: Php,
);
