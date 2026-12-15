//! `GET /v1/databases/transactions/:transactionId`:
//! `Modules/Databases/Http/Databases/Transactions/Get.php`, which TablesDB's `getTransaction`
//! extends.

use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Route};

use super::GROUPS;
use crate::LABELS;

/// Both APIs' scopes: PHP's legacy route takes `rows.read` too.
pub(crate) const SCOPES: &[&str] = &["documents.read", "rows.read"];

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/databases/transactions/:transactionId",
    namespace: "databases",
    name: "getDatabasesTransaction",
    sdk: "getTransaction",
    scopes: SCOPES,
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..LABELS },
    action: action,
);

/// `GET /v1/databases/transactions/:transactionId`, and TablesDB's.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    Ok(super::render(&super::find(context, &db).await?))
}
