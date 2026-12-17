//! `GET /v1/databases/:databaseId/collections/:collectionId/documents/:documentId`:
//! `Modules/Databases/Http/Databases/Collections/Documents/Get.php`, which TablesDB's
//! `getRow` extends ([`read`]).

use std::sync::Arc;

use serde_json::Value as Json;
use utopia_database::Query;
use utopia_http::Response;
use utopia_validators::object::{ArrayList, Nullable, Text, Validator};

use appwrite_core::platform::{Context, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Error, Result};
use utopia_database::database::Hook;

use crate::api::{self, METRIC_READS};
use crate::metadata::{Graph, Metadata};
use crate::transaction::{self, Read, Staged};
use crate::unported::Unported;
use crate::{Api, DOCUMENTS_READ, model};

pub const ROUTE: Route = route!(
    GET "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId",
    namespace: "databases",
    name: "getDocument",
    sdk: "getDocument",
    scopes: DOCUMENTS_READ,
    usage: "database/{request.databaseId}/collection/{request.collectionId}/document/{request.documentId}",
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

/// GET caps each query at APP_LIMIT_ARRAY_ELEMENT_SIZE. Queries/Create.php uses Text(0)
/// for POST, keeping the same query count limit.
///
/// The validator takes any PHP array, so a list arrives as a JSON array and an array with other
/// keys (`queries[1]=…&queries[0]=…`) as a JSON object, whose values are read in their order as
/// PHP's `foreach` reads them.
pub(crate) fn queries(context: &Context) -> Result<Vec<String>> {
    let length = if context.request.method() == "POST" { 0 } else { QUERY_LENGTH };
    let validator = ArrayList::new(Text::new(length), QUERY_COUNT);
    let value = context.optional("queries", Json::Array(Vec::new()), &validator)?;
    let items: Vec<&Json> = match &value {
        Json::Array(items) => items.iter().collect(),
        Json::Object(items) => items.values().collect(),
        _ => return Err(Error::invalid_param("queries", &validator.description())),
    };
    Ok(items.into_iter().map(|item| php_std::value::to_string(item).unwrap_or_default()).collect())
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
    // A read within a transaction is served here when it names no queries and the collection
    // has no relationships (PHP's transaction read neither projects nor skips relationships
    // the way the plain read does), and only where the staged operations replay exactly.
    if !transaction_id.is_null() && (!queries.is_empty() || parents.has_relationships()) {
        return Err(refuse(context, Unported::Transaction));
    }
    let Some(databases_db) = context.databases_db(&parents.database).await? else {
        return Err(refuse(context, Unported::DedicatedDatabase));
    };
    if let Json::String(transaction_id) = &transaction_id {
        let staged = match transaction::transaction(context, &db, transaction_id).await? {
            Some(transaction) => {
                transaction::replay(&transaction::logs(&db, &transaction).await?, &parents.table, &document_id)
            }
            None => Staged::None,
        };
        if matches!(staged, Staged::Unported) {
            return Err(refuse(context, Unported::Transaction));
        }
        let graph = Graph::load(&db, &parents, false).await?;
        let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
        databases_db.add_hook(Hook::decorator(metadata.clone()))?;
        let stored = if transaction::needs_stored(&staged) {
            databases_db.get_document(&parents.table, &document_id, Vec::new(), false).await?
        } else {
            utopia_database::Document::empty()
        };
        let mut document = match transaction::overlay(stored, staged) {
            Read::Found(document) => document,
            Read::Missing => return Err(api.not_found(&document_id)),
            Read::Unported => return Err(refuse(context, Unported::Transaction)),
        };
        // `stampTransactionRead()`.
        document.put("$databaseId", database_id.as_str().into());
        document.put(api.context_attribute(), collection_id.as_str().into());

        let reads = metadata.reads(&parents.table, [&document]);
        let database_sequence = parents.database_sequence();
        context.resource_metric(METRIC_READS, reads, "database", parents.database.id(), &database_sequence);
        context.response_headers.push(("x-debug-operations", reads.to_string()));
        return model::document(context, api, document);
    }
    let graph = Graph::load(&db, &parents, !selects.is_empty()).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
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
    model::document(context, api, document)
}
