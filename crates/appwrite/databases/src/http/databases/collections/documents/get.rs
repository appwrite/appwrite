//! `GET /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Get.php`, which TablesDB's
//! `getRow` extends ([`read`]).

use std::sync::Arc;

use serde_json::Value as Json;
use utopia_database::Query;
use utopia_http::Response;
use utopia_validators::object::{ArrayList, Nullable, Text};

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::unported::refuse;
use utopia_database::database::Hook;

use crate::api::{self, METRIC_READS};
use crate::metadata::Metadata;
use crate::unported::Unported;
use crate::{Api, DOCUMENTS_READ, model};

pub const ROUTE: Route = route!(
    GET "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "getDocument",
    sdk: "getDocument",
    scopes: DOCUMENTS_READ,
    action: action
);

/// `APP_LIMIT_ARRAY_ELEMENT_SIZE`.
pub(crate) const QUERY_LENGTH: usize = 4096;
/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
pub(crate) const QUERY_COUNT: usize = 100;

/// `GET /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    read(context, Api::Collections).await
}

/// `queries`: `ArrayList(Text(APP_LIMIT_ARRAY_ELEMENT_SIZE), APP_LIMIT_ARRAY_PARAMS_SIZE)`,
/// `[]` when not given.
pub(crate) fn queries(context: &Context) -> Result<Vec<String>> {
    let validator = ArrayList::new(Text::new(QUERY_LENGTH), QUERY_COUNT);
    let value = context.optional("queries", Json::Array(Vec::new()), &validator)?;
    let Json::Array(items) = value else {
        return Ok(Vec::new());
    };
    Ok(items.iter().map(|item| php_std::value::to_string(item).unwrap_or_default()).collect())
}

/// `Documents\Get::action()`: the document `documentId` (`rowId`) of the collection, with
/// `$databaseId` and `$collectionId` (`$tableId`), metered in the database's reads.
pub(crate) async fn read(context: &mut Context, api: Api) -> Result<Response> {
    let db = context.db()?;
    let uid = api::uid(&db);
    let database_id = context.required_str("databaseId", &uid)?;
    let collection_id = context.required_str(api.group_param(), &uid)?;
    let document_id = context.required_str(api.resource_param(), &uid)?;
    let queries = queries(context)?;
    let transaction_id = context.optional("transactionId", Json::Null, &Nullable(uid))?;

    let database = api::database(context, &db, &database_id).await?;
    let parents = api::collection(context, api, &db, database, &collection_id).await?;

    let queries = Query::parse_queries(&queries, false)?;
    let selects = Query::group_by_type(&queries)?.selections;
    if !transaction_id.is_null() {
        return Err(refuse(context, Unported::Transaction));
    }
    let dsn = parents.database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
    let Some(databases_db) = context.databases_db(&dsn)? else {
        return Err(refuse(context, Unported::DedicatedDatabase));
    };
    if !selects.is_empty() && parents.has_relationships() {
        return Err(refuse(context, Unported::RelationshipSelect));
    }
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), &parents.table, &collection_id));
    databases_db.add_hook(Hook::decorator(metadata.clone()))?;

    let read = databases_db.get_document(&parents.table, &document_id, queries, false);
    let document = if selects.is_empty() { databases_db.skip_relationships(read).await? } else { read.await? };
    if document.is_empty() {
        return Err(api.not_found(&document_id));
    }

    let reads = metadata.reads(&parents.table, [&document]);
    let database_sequence = parents.database_sequence();
    context.resource_metric(METRIC_READS, reads, "database", parents.database.id(), &database_sequence);
    context.response_headers.push(("x-debug-operations", reads.to_string()));
    Ok(model::document(context, api, document))
}
