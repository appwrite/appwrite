//! `POST /v1/tablesdb/:databaseId/tables/:tableId/rows/query` (Queries/Create.php).

use appwrite_core::platform::{Labels, Route};
use utopia_http::Method;

use crate::write::WRITE_LIMITS;
use crate::{LABELS, ROWS_READ};

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/rows/query",
    namespace: "tablesDB",
    name: "createRowsQuery",
    sdk: "createQuery",
    scopes: ROWS_READ,
    groups: crate::GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/table/{request.tableId}", abuse: WRITE_LIMITS, ..LABELS },
    action: super::list::action,
);
