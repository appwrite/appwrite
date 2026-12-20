//! `POST /v1/tablesdb/transactions/:transactionId/operations`:
//! `Modules/Databases/Http/TablesDB/Transactions/Operations/Create.php`.

use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Route};

use super::WRITE;
use crate::http::databases::transactions::{GROUPS, operations};
use crate::write::WRITE_LIMITS;
use crate::{Api, LABELS};

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/transactions/:transactionId/operations",
    namespace: "tablesDB",
    name: "createOperations",
    sdk: "createOperations",
    scopes: WRITE,
    groups: GROUPS,
    labels: Labels {
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_abuse: Some(|context| Box::pin(operations::check_databases(context, Api::Tables))),
        ..LABELS
    },
    action: action,
);

/// `POST /v1/tablesdb/transactions/:transactionId/operations`.
pub async fn action(context: &mut Context) -> Result<Response> {
    operations::create(context, Api::Tables).await
}
