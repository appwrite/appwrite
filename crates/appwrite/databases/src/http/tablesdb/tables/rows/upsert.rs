//! `PUT /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::update;
use crate::write::WRITE_LIMITS;
use crate::{Api, ROWS_WRITE};

pub const ROUTE: Route = route!(
    PUT "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "upsertRow",
    sdk: "upsertRow",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].upsert"),
    audit: ("row.upsert", "database/{request.databaseId}/table/{request.tableId}/row/{response.$id}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Tables,
    usage: "database/{request.databaseId}/table/{request.tableId}/row/{response.$id}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    update::save(context, Api::Tables, update::Operation::Upsert).await
}
