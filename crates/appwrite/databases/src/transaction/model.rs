//! Typed transaction views for the two document APIs.

use appwrite_core::database::documents::Attributes;
use serde::Serialize;
use utopia_database::value::to_long;
use utopia_database::{Document, Query};

use crate::api::ALLOWED_TYPES;

#[derive(Serialize)]
pub(crate) struct TransactionList {
    pub total: i64,
    pub transactions: Vec<Transaction>,
}

/// Keep the order and defaults of `transaction` in `app/config/models/databases.json`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Transaction {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    status: String,
    operations: i64,
    expires_at: String,
    #[serde(skip)]
    visible: bool,
}

impl From<&Document> for Transaction {
    fn from(doc: &Document) -> Self {
        Self {
            id: doc.string_or_empty("$id"),
            created_at: doc.string_or_empty("$createdAt"),
            updated_at: doc.string_or_empty("$updatedAt"),
            status: doc.string("status").unwrap_or_else(|| "pending".into()),
            operations: doc.get("operations").map(to_long).unwrap_or_default(),
            expires_at: doc.string_or_empty("expiresAt"),
            visible: !super::mismatch(doc),
        }
    }
}

impl Transaction {
    /// The database has already checked read permission. Lookups and cursors also require a matching API family.
    pub(crate) fn is_visible(&self) -> bool {
        self.visible
    }

    /// Transactions stored before the type field was introduced belong to the legacy family.
    pub(crate) fn current_or_legacy() -> Query {
        Query::or([Query::equal("type", ALLOWED_TYPES), Query::is_null("type")])
    }
}
