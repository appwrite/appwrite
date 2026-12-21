use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::WRITE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", ProjectUid, "Database ID."),
    param!("tableId", ProjectUid, "Table ID."),
    param!("rows", Field::DocumentBatch(r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#), "Array of row data as JSON objects. May contain partial rows."),
    param!("transactionId", Field::ProjectTransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "upsertRows",
    sdk: "upsertRows",
    scopes: &["rows.write", "documents.write"],
    audit: Some(Audit { event: "row.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/table/{request.tableId}", ..LABELS },
    summary: "Upsert rows",
    description: "/docs/references/tablesdb/upsert-rows.md",
    group: "rows",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "rowList")],
    sdk_aliases: &[],
    serve: Php,
);
