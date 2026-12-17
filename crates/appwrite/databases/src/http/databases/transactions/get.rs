//! `GET /v1/databases/transactions/:transactionId`:
//! `Modules/Databases/Http/Databases/Transactions/Get.php`, which TablesDB's `getTransaction`
//! extends.

use utopia_http::{Method, Response};

use appwrite_core::database::documents;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use super::GROUPS;
use crate::LABELS;
use crate::transaction::model::Transaction;

/// Both APIs' scopes: PHP's legacy route takes `rows.read` too.
pub(crate) const SCOPES: &[&str] = &["documents.read", "rows.read"];

params! { Params {
    transaction_id: param!("transactionId", ProjectUid, "Transaction ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/transactions/:transactionId",
    namespace: "databases",
    name: "getDatabasesTransaction",
    sdk: "getTransaction",
    scopes: SCOPES,
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..LABELS },
    summary: "Get transaction",
    description: "Get a transaction by its unique ID.",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transaction")],
    action: action,
);

/// `GET /v1/databases/transactions/:transactionId`, and TablesDB's.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let transaction = documents::get::<Transaction>(&db, "transactions", &params.transaction_id)
        .await?
        .filter(Transaction::is_visible)
        .ok_or_else(|| Error::with_params(ErrorType::TransactionNotFound, &[&params.transaction_id]))?;
    Ok(context.ok(&transaction))
}
