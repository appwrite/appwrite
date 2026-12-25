//! Typed transaction views for the two document APIs.

use appwrite_core::database::documents::Attributes;
use serde::Serialize;
use utopia_database::value::to_long;
use utopia_database::{Document, Query};

use crate::Api;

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
    /// `getAttribute('type') ?: 'legacy'`.
    #[serde(skip)]
    kind: String,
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
            kind: doc
                .string("type")
                .filter(|kind| !matches!(kind.as_str(), "" | "0"))
                .unwrap_or_else(|| "legacy".into()),
        }
    }
}

impl Transaction {
    /// The database has already checked read permission. Lookups and cursors also require a matching API family.
    pub(crate) fn is_visible(&self, api: Api) -> bool {
        api.allowed_types().contains(&self.kind.as_str())
    }

    /// `getTransactionTypeQueryFilters()`: transactions stored before the type field was introduced belong to the legacy family.
    pub(crate) fn of(api: Api) -> Query {
        let types = api.allowed_types();
        let kind = Query::equal("type", types);
        if types.contains(&"legacy") { Query::or([kind, Query::is_null("type")]) } else { kind }
    }
}
