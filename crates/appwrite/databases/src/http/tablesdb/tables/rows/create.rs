//! `POST /v1/tablesdb/:databaseId/tables/:tableId/rows`:
//! `Modules/Databases/Http/TablesDB/Tables/Rows/Create.php`, the documents' `Create` under TablesDB's
//! names.

use utopia_http::{Method, Response};

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};

use crate::http::databases::collections::documents::create::{BulkInput, CreateId, Creation, create};
use crate::write::WRITE_LIMITS;
use crate::{Api, GROUPS, LABELS, ROWS_WRITE};

use crate::http::database_fields::{DocumentData, DocumentPermissions};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::WriteDatabaseId;
use appwrite_core::params;
use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{ProjectUid, SdkMethod, SdkOptions};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    row_id: param!("rowId", CreateId, "Row ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    table_id: param!("tableId", ProjectUid, "Table ID. You can create a new table using the Database service [server integration](https://appwrite.io/docs/references/cloud/server-dart/tablesDB#createTable). Make sure to define columns before creating rows."),
    data: param!("data", DocumentData(r#"{"username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}"#), "Row data as JSON object."),
    permissions: param!("permissions", DocumentPermissions, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    rows: param!("rows", BulkInput(r#"[{"$id":"example1","username":"walter.obrien","email":"walter.obrien@example.com","fullName":"Walter O'Brien","age":30,"isAdmin":false}]"#), "Array of rows data as JSON objects."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/tablesdb/:databaseId/tables/:tableId/rows",
    namespace: "tablesDB",
    name: "createRow",
    sdk: "createRow",
    scopes: ROWS_WRITE,
    event: None,
    audit: Some(Audit { event: "row.create", resource: "database/{request.databaseId}/table/{request.tableId}" }),
    groups: GROUPS,
    labels: Labels {
        usage_resource: "database/{request.databaseId}/table/{request.tableId}",
        abuse: WRITE_LIMITS,
        dry_run: true,
        before_auth: Some(crate::write::before_auth),
        before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Tables))),
        ..LABELS
    },
    summary: "Create row",
    description: "/docs/references/tablesdb/create-row.md",
    group: "rows",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(201, "row")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: None,
        parameters: &[
            Required("databaseId"), Required("tableId"), Required("rowId"), Required("data"),
            Optional("permissions"), Optional("transactionId"),
        ],
        additional: &[SdkMethod {
            deprecated: None,
            name: "createRows",
            summary: "Create rows",
            description: "/docs/references/tablesdb/create-rows.md",
            auth: &["Admin", "Key"],
            parameters: &[Required("databaseId"), Required("tableId"), Required("rows"), Optional("transactionId")],
            responses: &[(201, "rowList")],
        }],
    },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        row_id,
        table_id,
        data,
        permissions,
        // Bulk input has already been declined.
        rows: (),
        transaction_id,
    } = params;

    let creation =
        Creation { database_id, collection_id: table_id, document_id: row_id, data, permissions, transaction_id };

    create(context, Api::Tables, creation).await
}
