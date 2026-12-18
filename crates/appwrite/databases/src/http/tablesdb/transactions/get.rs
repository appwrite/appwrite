//! `GET /v1/tablesdb/transactions/:transactionId`:
//! `Modules/Databases/Http/TablesDB/Transactions/Get.php`.

use utopia_http::Method;

use appwrite_core::ok;
use appwrite_core::platform::{Labels, Route};

use crate::LABELS;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::get::{Params, SCOPES, action};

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
