//! `PATCH /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/increment`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::numeric;
use crate::write::WRITE_LIMITS;
use crate::{Api, ROWS_WRITE};

pub const ROUTE: Route = route!(
    PATCH "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/increment",
    namespace: "tablesDB",
    name: "incrementRowColumn",
    sdk: "incrementRowColumn",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].update"),
    audit: ("rows.update", "database/{request.databaseId}/table/{request.tableId}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Tables,
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

async fn action(context: &mut Context) -> Result<Response> {
    numeric::change(context, Api::Tables, numeric::Change::Increment).await
}
