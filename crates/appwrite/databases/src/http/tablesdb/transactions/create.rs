//! `POST /v1/tablesdb/transactions`: `Modules/Databases/Http/TablesDB/Transactions/Create.php`.

use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Labels, Route};

use super::WRITE;
use crate::http::databases::transactions::{
    GROUPS,
    create::{Params, create},
};
use crate::write::WRITE_LIMITS;
use crate::{Api, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/transactions",
    namespace: "tablesDB",
    name: "createTransaction",
    sdk: "createTransaction",
    scopes: WRITE,
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, dry_run: true, ..LABELS },
    summary: "Create transaction",
    description: "/docs/references/tablesdb/create-transaction.md",
    group: "transactions",
    auth: &["Admin", "Key", "Session", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "transaction")],
    serve: Rust(action),
);

/// `POST /v1/tablesdb/transactions`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { ttl } = params;

    create(context, Api::Tables, ttl).await
}
