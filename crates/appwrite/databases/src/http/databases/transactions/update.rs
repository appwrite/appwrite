use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::params::SdkOptions;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;
use crate::http::databases::transactions::GROUPS;
use crate::write::WRITE_LIMITS;

params! { spec Params {
    param!("transactionId", ProjectUid, "Transaction ID."),
    param!("commit", Field::OptionalStrictFlag, "Commit transaction?"),
    param!("rollback", Field::OptionalStrictFlag, "Rollback transaction?"),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/databases/transactions/:transactionId",
    namespace: "databases",
    name: "updateDatabasesTransaction",
    sdk: "updateTransaction",
    scopes: crate::DOCUMENTS_WRITE,
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, ..LABELS },
    summary: "Update transaction",
    description: "/docs/references/databases/update-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(200, "transaction")],
    request_examples: crate::http::database_fields::transaction_examples(),
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.updateTransaction" },
    serve: Php,
);
