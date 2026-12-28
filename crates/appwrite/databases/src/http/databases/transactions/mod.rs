//! The transactions themselves (`Modules/Databases/Http/Databases/Transactions`): what they
//! stage is read by [`crate::transaction`].

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod operations;
pub mod update;

use appwrite_core::platform::Group;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::value::to_plain;
use utopia_database::{Database, Document, Value};
use utopia_http::Response;

use crate::{Api, model, transaction};

pub(crate) const GROUPS: &[Group] = &[Group::Api, Group::Database, Group::Transactions];

/// The transaction `transactionId` as `Get.php` and `Delete.php` find it: with the caller's own
/// permissions, refused as not found when missing or of a type the API does not serve.
async fn find(db: &Database, api: Api, id: &str) -> Result<Document> {
    let found = db.get_document("transactions", id, Vec::new(), false).await?;
    if found.is_empty() || transaction::mismatch(api, &found) {
        return Err(Error::with_params(ErrorType::TransactionNotFound, &[id]));
    }
    Ok(found)
}

/// The `transaction` response model (`Response\Model\Transaction`): its attributes in the order of
/// its rules, each its default when unset.
fn content(transaction: &Document) -> php_std::Array {
    let rules = [
        ("$id", Value::from("")),
        ("$createdAt", Value::from("")),
        ("$updatedAt", Value::from("")),
        ("status", Value::from("pending")),
        ("operations", Value::Int(0)),
        ("expiresAt", Value::from("")),
    ];
    rules
        .into_iter()
        .map(|(key, default)| {
            let value = match transaction.get(key) {
                None | Some(Value::Null) => to_plain(&default),
                Some(value) => to_plain(value),
            };
            (php_std::types::ArrayKey::normalize(php_std::Str::from(key)), value)
        })
        .collect()
}

fn render(transaction: &Document) -> Result<Response> {
    model::json(&content(transaction))
}
