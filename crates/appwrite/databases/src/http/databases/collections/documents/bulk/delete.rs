use appwrite_core::platform::params::{ProjectUid, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::database_fields::{BulkQueries, Field};
use crate::http::databases::collections::documents::bulk::{Target, delete};
use crate::http::databases::collections::documents::get::TransactionId;
use crate::write::{DELETE_LIMITS, WriteDatabaseId};
use crate::{Api, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", WriteDatabaseId, "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    queries: param!("queries", BulkQueries(Field::DocumentQueries { example: true }), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID for staging the operation."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "deleteDocuments",
    sdk: "deleteDocuments",
    scopes: &["documents.write"],
    audit: Some(Audit { event: "documents.delete", resource: "database/{request.databaseId}/collection/{request.collectionId}" }),
    groups: GROUPS,
    labels: Labels { abuse: DELETE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", before_auth: Some(crate::write::bulk_before_auth), before_abuse: Some(|context| Box::pin(crate::write::check_relationships(context, Api::Collections))), ..LABELS },
    summary: "Delete documents",
    description: "/docs/references/databases/delete-documents.md",
    group: "documents",
    auth: &["Admin", "Key"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "documentList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.deleteRows" },
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { database_id, collection_id, queries, transaction_id } = params;
    let target = Target { database_id, collection_id, transaction_id };
    delete(context, Api::Collections, target, queries).await
}
