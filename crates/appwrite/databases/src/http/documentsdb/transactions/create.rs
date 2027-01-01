use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::create::{Ttl, create};
use crate::write::WRITE_LIMITS;
use crate::{Api, PRODUCT_LABELS};

params! { Params {
    ttl: param!("ttl", Ttl, "Seconds before the transaction expires."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/transactions",
    namespace: "documentsDB",
    name: "createDocumentsDBTransaction",
    sdk: "createTransaction",
    scopes: &["documentsdb.documents.write"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, ..PRODUCT_LABELS },
    summary: "Create transaction",
    description: "/docs/references/documentsdb/create-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    params: Params,
    responses: &[(201, "transaction")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    create(context, Api::Documents, params.ttl).await
}
