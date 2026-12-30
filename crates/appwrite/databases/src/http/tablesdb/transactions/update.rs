//! `PATCH /v1/tablesdb/transactions/:transactionId`:
//! `Modules/Databases/Http/TablesDB/Transactions/Update.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};

use crate::http::database_fields::StrictFlag;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::update::update;
use crate::write::WRITE_LIMITS;
use crate::{Api, LABELS};

params! { Params {
    transaction_id: param!("transactionId", ProjectUid, "Transaction ID."),
    commit: param!("commit", StrictFlag, "Commit transaction?"),
    rollback: param!("rollback", StrictFlag, "Rollback transaction?"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/tablesdb/transactions/:transactionId",
    namespace: "tablesDB",
    name: "updateTransaction",
    sdk: "updateTransaction",
    scopes: super::WRITE,
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, dry_run: true, ..LABELS },
    summary: "Update transaction",
    description: "/docs/references/tablesdb/update-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(200, "transaction")],
    request_examples: crate::http::database_fields::transaction_examples(),
    serve: Rust(action),
);

/// `PATCH /v1/tablesdb/transactions/:transactionId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    update(context, Api::Tables, &params.transaction_id, params.commit, params.rollback).await
}
