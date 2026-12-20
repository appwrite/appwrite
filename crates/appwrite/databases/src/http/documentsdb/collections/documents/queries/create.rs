use appwrite_core::platform::params::{Bool, Uid};
use appwrite_core::platform::{Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::http::database_fields::Field;
use crate::write::WRITE_LIMITS;
use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("databaseId", Uid, "Database ID."),
    param!("collectionId", Uid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    param!("queries", Field::ReadQueries(0), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed."),
    param!("transactionId", Field::TransactionId, "Transaction ID to read uncommitted changes within the transaction."),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("ttl", Field::CacheTtl, "TTL (seconds) for cached responses when caching is enabled for select queries. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/documentsdb/:databaseId/collections/:collectionId/documents/query",
    namespace: "documentsDB",
    name: "createDocumentsDBDocumentsQuery",
    sdk: "createQuery",
    scopes: &["documentsdb.documents.read"],
    groups: GROUPS,
    labels: Labels { abuse: WRITE_LIMITS, usage_resource: "database/{request.databaseId}/collection/{request.collectionId}", ..LABELS },
    summary: "Create query",
    description: "/docs/references/documentsdb/create-query.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    content_type: "application/json",
    params: Params,
    responses: &[(200, "documentList")],
    serve: Php,
);
