//! `GET /v1/tablesdb/:databaseId/tables/:tableId/rows`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/XList.php`, the documents' `XList` under
//! TablesDB's names.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::list::list;
use crate::{Api, ROWS_READ};

pub const ROUTE: Route = route!(
    GET "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "listRows",
    sdk: "listRows",
    scopes: ROWS_READ,
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

/// `GET /v1/tablesdb/:databaseId/tables/:tableId/rows`.
pub async fn action(context: &mut Context) -> Result<Response> {
    list(context, Api::Tables).await
}
