//! `PUT /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId`.

use crate::http::database_fields::{DocumentData, DocumentPermissions};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::http::databases::collections::documents::update::{Mutation, Operation, save};
use crate::write::{WRITE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS, ROWS_WRITE};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    table_id: param!("tableId", ProjectUid, "Table ID."),
    row_id: param!("rowId", ProjectUid, "Row ID."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":33,"isAdmin":false}"#), "Row data as JSON object. Include all required columns of the row to be created or updated."),
    permissions: param!("permissions", DocumentPermissions, "An array of permissions strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId",
    namespace: "tablesDB",
    name: "upsertRow",
    sdk: "upsertRow",
    scopes: ROWS_WRITE,
    event: Some("databases.[databaseId].tables.[tableId].rows.[rowId].upsert"),
    audit: Some(Audit { event: "row.upsert", resource: "database/{request.databaseId}/table/{request.tableId}/row/{response.$id}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/table/{request.tableId}/row/{response.$id}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Tables))),
        ..LABELS
    },
    summary: "Upsert a row",
    description: "/docs/references/tablesdb/upsert-row.md",
    group: "rows",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "row")],
    request_examples: serde_json::json!({
        "upsert": {
            "summary": "Create or update row data",
            "value": {
                "data": {
                    "username": "walter.obrien",
                    "email": "walter.obrien@example.com",
                    "fullName": "Walter O'Brien",
                    "age": 30,
                    "isAdmin": false
                }
            }
        }
    }),
    sdk_aliases: &[],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        table_id,
        row_id,
        data,
        permissions,
        // A staged change is visible through its transaction.
        transaction_id,
    } = params;

    let mutation =
        Mutation { database_id, collection_id: table_id, document_id: row_id, data, permissions, transaction_id };

    save(context, Api::Tables, Operation::Upsert, mutation).await
}
