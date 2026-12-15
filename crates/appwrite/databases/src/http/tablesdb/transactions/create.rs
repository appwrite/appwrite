//! `POST /v1/tablesdb/transactions`: `Modules/Databases/Http/TablesDB/Transactions/Create.php`.

use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Route};

use super::WRITE;
use crate::http::databases::transactions::{GROUPS, create::create};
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
    action: action,
);

/// `POST /v1/tablesdb/transactions`.
pub async fn action(context: &mut Context) -> Result<Response> {
    create(context, Api::Tables).await
}
