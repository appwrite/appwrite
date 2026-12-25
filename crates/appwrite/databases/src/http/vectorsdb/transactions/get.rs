//! `GET /v1/vectorsdb/transactions/:transactionId`:
//! `Modules/Databases/Http/VectorsDB/Transactions/Get.php`.

use utopia_http::{Method, Response};

use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::get::get;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    transaction_id: param!("transactionId", Uid, "Transaction ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/vectorsdb/transactions/:transactionId",
    namespace: "vectorsDB",
    name: "getVectorsDBTransaction",
    sdk: "getTransaction",
    scopes: &["vectorsdb.documents.read"],
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..PRODUCT_LABELS },
    summary: "Get transaction",
    description: "/docs/references/vectorsdb/get-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[ok!("transaction")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    get(context, Api::Vectors, &params.transaction_id).await
}
