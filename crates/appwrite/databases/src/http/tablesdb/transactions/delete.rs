//! `DELETE /v1/tablesdb/transactions/:transactionId`:
//! `Modules/Databases/Http/TablesDB/Transactions/Delete.php`.

use utopia_http::Method;

use appwrite_core::platform::{Labels, Route};

use super::WRITE;
use crate::LABELS;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::delete::action;
use crate::http::databases::transactions::get::Params;
use crate::write::DELETE_LIMITS;

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/tablesdb/transactions/:transactionId",
    namespace: "tablesDB",
    name: "deleteTransaction",
    sdk: "deleteTransaction",
    scopes: WRITE,
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, dry_run: true, ..LABELS },
    summary: "Delete transaction",
    description: "/docs/references/tablesdb/delete-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action),
);
