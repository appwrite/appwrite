//! `DELETE /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Delete.php`, the documents' `Delete` under TablesDB's
//! names.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::delete::delete;
use crate::write::DELETE_LIMITS;
use crate::{Api, ROWS_WRITE};

pub const ROUTE: Route = route!(
    DELETE "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "deleteRow",
    sdk: "deleteRow",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].delete"),
    audit: ("row.delete", "database/{request.databaseId}/table/{request.tableId}/row/{request.rowId}"),
    abuse: DELETE_LIMITS,
    check_relationships: Api::Tables,
    usage: "database/{request.databaseId}/table/{request.tableId}/row/{request.rowId}",
    action: action
);

/// `DELETE /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    delete(context, Api::Tables).await
}
