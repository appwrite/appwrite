use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::delete::delete;
use crate::write::DELETE_LIMITS;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    transaction_id: param!("transactionId", Uid, "Transaction ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/documentsdb/transactions/:transactionId",
    namespace: "documentsDB",
    name: "deleteDocumentsDBTransaction",
    sdk: "deleteTransaction",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, ..PRODUCT_LABELS },
    summary: "Delete transaction",
    description: "/docs/references/documentsdb/delete-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    delete(context, Api::Documents, &params.transaction_id).await
}
