//! `GET /v1/documentsdb/transactions/:transactionId`:
//! `Modules/Databases/Http/DocumentsDB/Transactions/Get.php`.

use utopia_http::Method;

use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{ok, param, params};

use crate::LABELS;
use crate::http::databases::transactions::GROUPS;

params! { spec Params {
    param!("transactionId", Uid, "Transaction ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/documentsdb/transactions/:transactionId",
    namespace: "documentsDB",
    name: "getDocumentsDBTransaction",
    sdk: "getTransaction",
    scopes: &["documentsdb.documents.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..LABELS },
    summary: "Get transaction",
    description: "/docs/references/documentsdb/get-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transaction")],
    serve: Php,
);
