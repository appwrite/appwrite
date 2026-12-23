//! `GET /v1/databases/:databaseId/collections/:collectionId/documents`:
//! `Modules/Databases/Http/Databases/Collections/Documents/XList.php`, which TablesDB's
//! `listRows` extends ([`list`]).

use std::sync::Arc;
use std::time::Instant;

use serde_json::Value as Json;
use utopia_database::database::Hook;
use utopia_database::{Document, Kind as Failure, PermissionType, Query};
use utopia_http::Response;
use utopia_query::{CursorDirection, Method};
use utopia_validators::object::{Nullable, Range};

use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::platform::{Context, ListedQuery, Route};
use appwrite_core::unported::refuse;
use appwrite_core::{Error, ErrorType, Result};

use super::get::queries;
use crate::api::{self, METRIC_READS, Parents};
use crate::list_cache::{self, ListCache};
use crate::metadata::{Graph, Metadata};
use crate::model::{self, Kind};
use crate::unported::Unported;
use crate::{Api, DOCUMENTS_READ};

pub const ROUTE: Route = route!(
    GET "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "listDocuments",
    sdk: "listDocuments",
    scopes: DOCUMENTS_READ,
    usage: "database/{request.databaseId}/collection/{request.collectionId}/documents",
    action: action
);

/// The longest `ttl` (`Range(0, 86400)`).
const TTL_MAX: i64 = 86400;

/// `GET /v1/databases/:databaseId/collections/:collectionId/documents`.
pub async fn action(context: &mut Context) -> Result<Response> {
    list(context, Api::Collections).await
}

/// `Documents\XList::action()`: the documents (rows) of the collection the queries select, and
/// how many there are up to `APP_LIMIT_COUNT` unless `total` is false.
pub(crate) async fn list(context: &mut Context, api: Api) -> Result<Response> {
    let db = context.db()?;
    let uid = api::uid(&db);
    let database_id = context.required_str("databaseId", &uid)?;
    let collection_id = context.required_str(api.group_param(), &uid)?;
    let queries = queries(context)?;
    let transaction_id = context.optional("transactionId", Json::Null, &Nullable(uid))?;
    let include_total = context.optional_bool("total", true)?;
    let ttl = context.optional("ttl", Json::from(0), &Range::new(0, TTL_MAX))?;
    let ttl = Range::value(&ttl).unwrap_or(0);

    let database = api::database(context, &db, &database_id).await?;
    let parents = api::collection(context, api, &db, database, &collection_id).await?;

    let mut queries = Query::parse_queries(&queries, false)?;
    let Some(databases_db) = context.databases_db(&parents.database).await? else {
        return Err(refuse(context, Unported::DedicatedDatabase));
    };
    if !transaction_id.is_null() {
        return Err(refuse(context, Unported::Transaction));
    }
    if queries.iter().any(|q| q.method().is_join()) {
        return Err(refuse(context, Unported::Join));
    }
    let selects = queries.iter().any(|q| q.method() == Method::Select);
    let graph = Graph::load(&db, &parents, selects).await?;
    let metadata = Arc::new(Metadata::new(&database_id, api.context_attribute(), graph));
    databases_db.add_hook(Hook::decorator(metadata.clone()))?;

    if let Some(id) = cursor_id(&queries)? {
        let cursor = queries.iter().find(|q| matches!(q.method(), Method::CursorAfter | Method::CursorBefore));
        let direction = match cursor.map(|q| q.method()) {
            Some(Method::CursorBefore) => CursorDirection::Before,
            _ => CursorDirection::After,
        };
        let not_found = || {
            let kind = php_std::string::ucfirst(api.resource().as_bytes()).into_owned();
            let kind = String::from_utf8_lossy(&kind);
            Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("{kind} '{id}' for the 'cursor' value not found."),
            )
        };
        // `resolve_cursor()` reads the cursor with authorization skipped and copies its order
        // values into the cursor: read it as the caller first, so a cursor they cannot read
        // answers exactly like one that does not exist (`XList.php`).
        if !api::trusted(context) {
            let read = databases_db.get_document(&parents.table, &id, Vec::new(), false);
            let readable = databases_db.skip_relationships(read).await.map_err(|e| failed(api, &collection_id, e))?;
            if readable.is_empty() {
                return Err(not_found());
            }
        }
        let resolved = databases_db.resolve_cursor(&parents.table, &id, direction, queries.clone()).await;
        let document = resolved.map_err(|e| failed(api, &collection_id, e))?;
        if document.is_empty() {
            return Err(not_found());
        }
        set_cursor(&mut queries, document);
    }

    let started = Instant::now();
    let parsed = Query::group_by_type(&queries).map_err(|e| failed(api, &collection_id, e))?;
    let kind = if parsed.is_aggregation() || parsed.distinct { Kind::Aggregate } else { Kind::Document };
    // `Operations::counts()`: a row of an aggregation or of a `distinct` read is one operation.
    let counts = |documents: &[Document]| match kind {
        Kind::Document => metadata.counts(&parents.table, documents),
        Kind::Aggregate => vec![1; documents.len()],
    };
    let read = || read(&databases_db, &parents, &queries, parsed.is_aggregation(), selects);
    let count = || databases_db.count(&parents.table, queries.clone(), Some(LIMIT_COUNT));

    let (documents, total, reads) = if ttl > 0 {
        let cache = ListCache::new(db.cache(), list_cache::key(&db, &parents.database, &collection_id).await);
        let roles = db.authorization().roles();
        let field = |kind: &str| list_cache::field(&parents.collection, &roles, &queries, kind);
        // A shadow reads what PHP cached, and never writes to the cache PHP serves from.
        let saves = !context.state.is_shadow();

        // The version is taken before every query below, so this response is read from and
        // saved under the version it was queried at (`XList.php`).
        let version = cache.version().await;
        let version = version.as_deref();
        let cached = cache.load(&field(list_cache::DOCUMENTS), ttl, version).await;
        let cached = cached.and_then(list_cache::cached_documents);
        let hit = cached.is_some();
        let (documents, reads) = match cached {
            Some(documents) => {
                let operations = cache.load(&field(list_cache::OPERATIONS), ttl, version).await;
                let reads = match list_cache::cached_operations(operations, documents.len()) {
                    Some(counts) => counts.iter().sum(),
                    None => documents.len() as i64,
                };
                (documents, reads)
            }
            None => {
                let documents = read().await.map_err(|e| failed(api, &collection_id, e))?;
                let counts = counts(&documents);
                if saves && !documents.is_empty() {
                    let fields = vec![
                        (field(list_cache::DOCUMENTS), list_cache::documents_value(&documents)),
                        (field(list_cache::OPERATIONS), list_cache::operations_value(&counts)),
                    ];
                    cache.save(fields, version).await;
                }
                (documents, counts.iter().sum())
            }
        };

        let total = if include_total {
            let total_field = field(list_cache::TOTAL);
            match list_cache::cached_total(cache.load(&total_field, ttl, version).await) {
                Some(total) => total,
                None => {
                    let total = count().await.map_err(|e| failed(api, &collection_id, e))?;
                    if saves {
                        cache.save(vec![(total_field, list_cache::total_value(total))], version).await;
                    }
                    total
                }
            }
        } else {
            0
        };
        context.response_headers.push((list_cache::HEADER, if hit { "hit" } else { "miss" }.to_owned()));
        (documents, total, reads)
    } else {
        let documents = read().await.map_err(|e| failed(api, &collection_id, e))?;
        let total = if include_total { count().await.map_err(|e| failed(api, &collection_id, e))? } else { 0 };
        let reads = counts(&documents).iter().sum();
        (documents, total, reads)
    };
    let duration_ms = started.elapsed().as_secs_f64() * 1000.0;

    let database_sequence = parents.database_sequence();
    context.resource_metric(METRIC_READS, reads.max(1), "database", parents.database.id(), &database_sequence);

    let response = model::list(context, api, total, documents, kind);
    let listed =
        ListedQuery { duration_ms, database: &parents.database, collection: &parents.collection, queries: &queries };
    context.state.hooks.after_query(context, &listed);
    Ok(response)
}

/// `find()`, or `aggregate()` for an aggregation; relationships are loaded only for a select.
async fn read(
    db: &utopia_database::Database,
    parents: &Parents,
    queries: &[Query],
    aggregation: bool,
    selects: bool,
) -> utopia_database::Result<Vec<Document>> {
    if aggregation {
        let rows = db.aggregate(&parents.table, queries.to_vec()).await?;
        return rows.into_iter().map(Document::new).collect();
    }
    let find = db.find(&parents.table, queries.to_vec(), PermissionType::Read);
    if selects { find.await } else { db.skip_relationships(find).await }
}

/// The error a database failure of the list is answered with (`XList.php`'s `catch` blocks).
fn failed(api: Api, collection_id: &str, error: utopia_database::Error) -> Error {
    match error.kind() {
        Failure::NotFound => api.parent_not_found(collection_id),
        Failure::Order => {
            let (documents, attribute) = match api {
                Api::Collections => ("documents", "attribute"),
                Api::Tables => ("rows", "column"),
            };
            Error::with_message(
                ErrorType::DatabaseQueryOrderNull,
                format!(
                    "The order {attribute} '{}' had a null value. Cursor pagination requires all {documents} order {attribute} values are non-null.",
                    error.attribute().unwrap_or("")
                ),
            )
        }
        Failure::Limit => Error::new(ErrorType::DatabaseQueryOutOfRange),
        _ => Error::from(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `XList.php:207-221`.
    #[test]
    fn failures_answer_as_php_s_catch_blocks() {
        let order = || utopia_database::Error::order("null", Some("pages".to_owned()));
        let error = failed(Api::Tables, "people", order());
        assert_eq!(error.kind.name(), "database_query_order_null");
        assert_eq!(
            error.message,
            "The order column 'pages' had a null value. Cursor pagination requires all rows order column values are non-null."
        );
        let error = failed(Api::Collections, "books", order());
        assert_eq!(
            error.message,
            "The order attribute 'pages' had a null value. Cursor pagination requires all documents order attribute values are non-null."
        );
        let missing = utopia_database::Error::new(Failure::NotFound, "Collection not found");
        let error = failed(Api::Collections, "books", missing);
        assert_eq!(error.kind.name(), "collection_not_found");
        assert_eq!(error.message, "Collection with the requested ID 'books' could not be found.");
        let limit = utopia_database::Error::new(Failure::Limit, "too big");
        assert_eq!(failed(Api::Tables, "people", limit).kind.name(), "database_query_out_of_range");
        let timeout = utopia_database::Error::new(Failure::Timeout, "slow");
        assert_eq!(failed(Api::Tables, "people", timeout).kind.name(), "database_timeout");
        let query = utopia_database::Error::new(Failure::Query, "Invalid query");
        assert_eq!(failed(Api::Tables, "people", query).kind.name(), "general_query_invalid");
    }
}
