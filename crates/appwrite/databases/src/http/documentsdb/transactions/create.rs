use appwrite_core::platform::{Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::LABELS;
use crate::http::database_fields::Field;
use crate::http::databases::transactions::GROUPS;
use crate::write::WRITE_LIMITS;

params! { spec Params {
    param!("ttl", Field::TransactionTtl, "Seconds before the transaction expires."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/transactions",
    namespace: "documentsDB",
    name: "createDocumentsDBTransaction",
    sdk: "createTransaction",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, ..LABELS },
    summary: "Create transaction",
    description: "/docs/references/documentsdb/create-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(201, "transaction")],
    serve: Php,
);
