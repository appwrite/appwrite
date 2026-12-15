//! `DELETE /v1/databases/transactions/:transactionId`:
//! `Modules/Databases/Http/Databases/Transactions/Delete.php`, which TablesDB's
//! `deleteTransaction` extends.

use utopia_database::Value;
use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::database::documents::sequence_text;
use appwrite_core::event::delete_message;
use appwrite_core::platform::{Context, Labels, Route};

use super::GROUPS;
use crate::write::DELETE_LIMITS;
use crate::{DOCUMENTS_WRITE, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/transactions/:transactionId",
    namespace: "databases",
    name: "deleteDatabasesTransaction",
    sdk: "deleteTransaction",
    scopes: DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, dry_run: true, ..LABELS },
    action: action,
);

/// `DELETE /v1/databases/transactions/:transactionId`, and TablesDB's: the deletes worker removes
/// what the transaction staged.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let mut transaction = super::find(context, &db).await?;
    db.delete_document("transactions", transaction.id()).await?;

    // The worker finds the staged operations by `$sequence`, which PHP sends as a string.
    let sequence = sequence_text(&transaction);
    transaction.put("$sequence", Value::from(sequence.as_str()));
    let document = php_std::Value::Array(transaction.plain_copy()).to_json();
    context.events.deletes.push(delete_message(&context.project.message_payload(), "document", document));
    Ok(context.no_content())
}
