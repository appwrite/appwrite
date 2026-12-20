//! `GET /v1/vectorsdb/transactions/:transactionId`:
//! `Modules/Databases/Http/VectorsDB/Transactions/Get.php`.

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
    Method::GET, "/v1/vectorsdb/transactions/:transactionId",
    namespace: "vectorsDB",
    name: "getVectorsDBTransaction",
    sdk: "getTransaction",
    scopes: &["vectorsdb.documents.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..LABELS },
    summary: "Get transaction",
    description: "/docs/references/vectorsdb/get-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transaction")],
    serve: Php,
);
