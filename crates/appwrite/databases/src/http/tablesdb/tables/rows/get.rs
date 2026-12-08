//! `GET /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Get.php`, the documents' `Get` under TablesDB's
//! names.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::get::read;
use crate::{Api, ROWS_READ};

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "getRow",
    sdk: "getRow",
    scopes: ROWS_READ,
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

/// `GET /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    read(context, Api::Tables).await
}
