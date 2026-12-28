//! `DELETE /v1/databases/transactions/:transactionId`:
//! `Modules/Databases/Http/Databases/Transactions/Delete.php`, which TablesDB's
//! `deleteTransaction` extends.

use utopia_database::Value;
use utopia_http::{Method, Response};

use super::get::Params;
use appwrite_core::Result;
use appwrite_core::database::documents::sequence_text;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{ActionContext, Labels, Route};

use super::GROUPS;
use crate::write::DELETE_LIMITS;
use crate::{Api, DOCUMENTS_WRITE, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/transactions/:transactionId",
    namespace: "databases",
    name: "deleteDatabasesTransaction",
    sdk: "deleteTransaction",
    scopes: DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, dry_run: true, ..LABELS },
    summary: "Delete transaction",
    description: "/docs/references/databases/delete-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.deleteTransaction" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    delete(context, Api::Collections, &params.transaction_id).await
}

/// `Transactions\Delete::action()`: the deletes worker removes what the transaction staged.
pub(crate) async fn delete(context: &mut ActionContext<'_>, api: Api, transaction_id: &str) -> Result<Response> {
    let db = context.db()?;
    let mut transaction = super::find(&db, api, transaction_id).await?;

    db.delete_document("transactions", transaction.id()).await?;

    // The worker finds the staged operations by `$sequence`, which PHP sends as a string.
    let sequence = sequence_text(&transaction);
    transaction.put("$sequence", Value::from(sequence.as_str()));
    let document = php_std::Value::Array(transaction.plain_copy()).to_json();
    context.queue_delete("document", document);

    Ok(context.no_content())
}
