//! `PATCH /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Update.php`, the documents' `Update` under TablesDB's
//! names.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::update::update;
use crate::write::WRITE_LIMITS;
use crate::{Api, ROWS_WRITE};

pub const ROUTE: Route = route!(
    PATCH "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "updateRow",
    sdk: "updateRow",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].update"),
    audit: ("row.update", "database/{request.databaseId}/table/{request.tableId}/row/{response.$id}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Tables,
    usage: "database/{request.databaseId}/table/{request.tableId}/row/{response.$id}",
    action: action
);

/// `PATCH /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    update(context, Api::Tables).await
}
