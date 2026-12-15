//! `POST /v1/tablesdb/:databaseId/tables/:tableId/rows`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Create.php`, the documents' `Create` under TablesDB's
//! names.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::databases::collections::documents::create::create;
use crate::write::WRITE_LIMITS;
use crate::{Api, ROWS_WRITE};

pub const ROUTE: Route = route!(
    POST "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "createRow",
    sdk: "createRow",
    scopes: ROWS_WRITE,
    event: None,
    audit: ("row.create", "database/{request.databaseId}/table/{request.tableId}"),
    abuse: WRITE_LIMITS,
    check_relationships: Api::Tables,
    usage: "database/{request.databaseId}/table/{request.tableId}",
    action: action
);

/// `POST /v1/tablesdb/:databaseId/tables/:tableId/rows`.
pub async fn action(context: &mut Context) -> Result<Response> {
    create(context, Api::Tables).await
}
