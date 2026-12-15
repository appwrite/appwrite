//! `GET /v1/tablesdb/transactions/:transactionId`:
//! `Modules/Databases/Http/TablesDB/Transactions/Get.php`.

use utopia_http::Method;

use appwrite_core::platform::{Labels, Route};

use crate::LABELS;
use crate::http::databases::transactions::GROUPS;
use crate::http::databases::transactions::get::{SCOPES, action};

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/tablesdb/transactions/:transactionId",
    namespace: "tablesDB",
    name: "getTransaction",
    sdk: "getTransaction",
    scopes: SCOPES,
    groups: GROUPS,
    labels: Labels { usage_resource: "transaction/{request.transactionId}", ..LABELS },
    action: action,
);
