use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::StrictFlag;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::update::update;
use crate::write::WRITE_LIMITS;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    transaction_id: param!("transactionId", Uid, "Transaction ID."),
    commit: param!("commit", StrictFlag, "Commit transaction?"),
    rollback: param!("rollback", StrictFlag, "Rollback transaction?"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/documentsdb/transactions/:transactionId",
    namespace: "documentsDB",
    name: "updateDocumentsDBTransaction",
    sdk: "updateTransaction",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, ..PRODUCT_LABELS },
    summary: "Update transaction",
    description: "/docs/references/documentsdb/update-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(200, "transaction")],
    request_examples: crate::http::database_fields::transaction_examples(),
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { transaction_id, commit, rollback } = params;

    update(context, Api::Documents, &transaction_id, commit, rollback).await
}
