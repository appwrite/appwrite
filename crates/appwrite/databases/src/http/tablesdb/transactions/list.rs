//! `GET /v1/tablesdb/transactions`:
//! `Modules/Databases/Http/TablesDB/Transactions/XList.php`.

use utopia_http::Method;

use appwrite_core::platform::Route;

use crate::LABELS;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::get::SCOPES;
use crate::http::databases::transactions::list::action;

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/transactions",
    namespace: "tablesDB",
    name: "listTransactions",
    sdk: "listTransactions",
    scopes: SCOPES,
    groups: GROUPS,
    labels: LABELS,
    action: action,
);
