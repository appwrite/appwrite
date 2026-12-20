use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::databases::transactions::GROUPS;
use crate::write::DELETE_LIMITS;

params! { spec Params {
    param!("transactionId", Uid, "Transaction ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/documentsdb/transactions/:transactionId",
    namespace: "documentsDB",
    name: "deleteDocumentsDBTransaction",
    sdk: "deleteTransaction",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, ..LABELS },
    summary: "Delete transaction",
    description: "/docs/references/documentsdb/delete-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
