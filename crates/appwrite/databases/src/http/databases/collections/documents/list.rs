//! `GET /v1/databases/:databaseId/collections/:collectionId/documents`:
//! `Modules/Databases/Http/Databases/Collections/Documents/XList.php`, which TablesDB's
//! `listRows` extends ([`list`]).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value as Json;
use utopia_database::adapter::{ExtraConnection, Spare};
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
    let spare = databases_db.adapter().spare_connections();
    let _in_flight = match spare.filter(|_| appwrite_core::fallback::serves(&context.state, &context.request)) {
        Some(spare) => match LISTS.admit(&context.project.id, &server(&parents.database), spare) {
            Ok(in_flight) => Some(in_flight),
            Err(reason) => return Err(refuse(context, reason)),
        },
        None => None,
    };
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
        let extra = (include_total && !context.state.is_shadow()).then(|| extra(&databases_db)).flatten();
        let total = include_total.then(count);
        let (documents, total) =
            page_and_total(read(), total, extra.is_some()).await.map_err(|e| failed(api, &collection_id, e))?;
        drop(extra);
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

/// Leave to read the page and its total on a connection each, when `db` can lend both without
/// waiting, is less than half busy, and fewer than [`most`] lists of its pool already do: a
/// pool outside a transaction. A busier pool (or the database behind it) has no room for a
/// second statement per list, which would only lengthen the queue. A shadow is never asked:
/// its pool is short already.
fn extra(db: &utopia_database::Database) -> Option<ExtraConnection> {
    let adapter = db.adapter();
    adapter.spare_connections().filter(|spare| room(*spare))?;
    adapter.extra_connection(most)
}

/// How many lists of a pool of `size` read their page and total at once: lists arriving
/// together each see the pool idle, and this bounds the connections they add.
fn most(size: usize) -> usize {
    (size / 4).max(1)
}

/// [`extra`]'s half-busy rule for a pool with `spare` connections free.
fn room(spare: Spare) -> bool {
    spare.free >= 2 && spare.free * 2 > spare.size
}

/// How long the longest waiter for a connection of a pool has waited, with a quarter of the
/// pool's size waiting ([`most`]), before its new lists are left to PHP.
const SHED_WAIT: Duration = Duration::from_millis(500);

/// The lists of each project in flight in this process.
static LISTS: LazyLock<Lists> = LazyLock::new(Lists::default);

/// The lists in flight in a process, by project and database server ([`server`]). Where PHP
/// serves what the process declines,
/// a list is left to PHP while its pool is under pressure ([`pressed`]), or while its project already has [`most`] lists in flight here: a project's slow lists hold
/// a quarter of the pool (half with their totals read at once), and the rest stays for other
/// projects and reads by id.
#[derive(Default)]
struct Lists(Mutex<HashMap<(String, String), usize>>);

/// A list counted in its project's [`Lists`] until dropped.
struct InFlight<'a> {
    lists: &'a Lists,
    key: (String, String),
}

/// Whether a pool with `spare` is under pressure: a quarter of its size waits for a connection
/// ([`most`]), the longest of them for [`SHED_WAIT`] or more.
fn pressed(spare: Spare) -> bool {
    spare.waiting >= most(spare.size) && spare.longest_wait >= SHED_WAIT
}

/// The server `database` lives on: its `database` DSN, empty for the project's own.
fn server(database: &Document) -> String {
    database.get("database").map(utopia_database::value::to_text).unwrap_or_default()
}

impl Lists {
    /// Leave for a list of `project` on `server`'s pool with `spare`, or why PHP serves it.
    fn admit(&self, project: &str, server: &str, spare: Spare) -> std::result::Result<InFlight<'_>, Unported> {
        if pressed(spare) {
            return Err(Unported::PoolWait);
        }
        let mut lists = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (project.to_owned(), server.to_owned());
        let held = lists.entry(key.clone()).or_default();
        if *held >= most(spare.size) {
            return Err(Unported::ProjectLists);
        }
        *held += 1;
        Ok(InFlight { lists: self, key })
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        let mut lists = self.lists.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(held) = lists.get_mut(&self.key) {
            *held -= 1;
            if *held == 0 {
                lists.remove(&self.key);
            }
        }
    }
}

/// The page and its total (`0` without `total`): read at once, on two connections, when
/// `together`, else the page first. The page's error comes first either way, as PHP reads them,
/// and answers as soon as the page fails: the count still running is dropped with its statement.
async fn page_and_total<T, E>(
    page: impl Future<Output = Result<T, E>>,
    total: Option<impl Future<Output = Result<i64, E>>>,
    together: bool,
) -> Result<(T, i64), E> {
    match total {
        None => Ok((page.await?, 0)),
        Some(total) if together => {
            let mut page = std::pin::pin!(page);
            let mut total = std::pin::pin!(total);
            utopia_async::select! {
                read = &mut page => Ok((read?, total.await?)),
                counted = &mut total => {
                    let read = page.await?;
                    Ok((read, counted?))
                }
            }
        }
        Some(total) => {
            let page = page.await?;
            Ok((page, total.await?))
        }
    }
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

    /// A pool of 24 lets 6 lists read at once, 10 lets 2, Cloud's dedicated pools of 4 one.
    #[test]
    fn a_pool_lends_a_quarter_of_its_connections_to_lists_reading_at_once() {
        assert_eq!([24, 10, 4, 2, 1].map(most), [6, 2, 1, 1, 1]);
    }

    /// Server-ce's pools of 24 read at once while 11 are out at most, Cloud's dedicated pools of
    /// 4 while one is; a pool of 1, or one over a transaction, never.
    #[test]
    fn a_list_reads_at_once_only_on_a_pool_less_than_half_busy() {
        let spare = |free, size| room(Spare { free, size, waiting: 0, longest_wait: Duration::ZERO });
        assert!(spare(24, 24) && spare(13, 24));
        assert!(!spare(12, 24) && !spare(1, 24));
        assert!(spare(4, 4) && spare(3, 4) && !spare(2, 4));
        assert!(spare(2, 2) && !spare(1, 1) && !spare(0, 24));
    }

    /// A project has a quarter of its pool's connections in lists at once, the next answered
    /// by PHP until one ends; other projects, and its lists on another server, are not held by it.
    #[test]
    fn a_project_lists_at_once_on_a_quarter_of_its_pool() {
        let lists = Lists::default();
        let pool = Spare { free: 24, size: 24, waiting: 0, longest_wait: Duration::ZERO };
        let mut held: Vec<_> = (0..6).map(|_| lists.admit("p1", "", pool).ok().unwrap()).collect();
        assert!(matches!(lists.admit("p1", "", pool), Err(Unported::ProjectLists)));
        let other = lists.admit("p2", "", pool).ok().unwrap();
        let dedicated = lists.admit("p1", "mysql://dedicated", pool).ok().unwrap();
        held.pop();
        let again = lists.admit("p1", "", pool).ok().unwrap();
        assert!(matches!(lists.admit("p1", "", pool), Err(Unported::ProjectLists)));
        drop((held, again, other, dedicated));
        assert!(lists.0.lock().unwrap().is_empty());
        let small = Spare { free: 4, size: 4, waiting: 0, longest_wait: Duration::ZERO };
        let only = lists.admit("p1", "", small).ok().unwrap();
        assert!(matches!(lists.admit("p1", "", small), Err(Unported::ProjectLists)));
        drop(only);
    }

    /// A list joins a short or thin wait for the pool, and is left to PHP once a quarter of the
    /// pool waits and the longest waiter has waited [`SHED_WAIT`].
    #[test]
    fn a_list_is_left_to_php_only_under_pool_pressure() {
        let lists = Lists::default();
        let waited = |waiting, ms| Spare { free: 0, size: 24, waiting, longest_wait: Duration::from_millis(ms) };
        assert!(matches!(lists.admit("p1", "", waited(6, 500)), Err(Unported::PoolWait)));
        assert!(matches!(lists.admit("p1", "", waited(40, 15_000)), Err(Unported::PoolWait)));
        let short = [waited(0, 0), waited(1, 5_000), waited(5, 2_000), waited(40, 499)]
            .map(|spare| lists.admit("p1", "", spare).ok().unwrap());
        drop(short);
        assert!(lists.0.lock().unwrap().is_empty());
    }

    type Read<T> = std::pin::Pin<Box<dyn Future<Output = std::result::Result<T, &'static str>> + Send>>;

    fn ok<T: Send + 'static>(value: T) -> Read<T> {
        Box::pin(async move { Ok(value) })
    }

    fn err<T: Send + 'static>(error: &'static str) -> Read<T> {
        Box::pin(async move { Err(error) })
    }

    /// The page's error answers when both fail, read at once or one after the other; the total's
    /// only when the page is read.
    #[utopia_async::test]
    async fn the_page_s_error_comes_before_the_total_s() {
        for together in [true, false] {
            assert_eq!(page_and_total(err::<()>("page"), Some(err("total")), together).await, Err("page"));
            assert_eq!(page_and_total(ok(()), Some(err("total")), together).await, Err("total"));
            assert_eq!(page_and_total(err::<()>("page"), Some(ok(2)), together).await, Err("page"));
            assert_eq!(page_and_total(ok("page"), Some(ok(2)), together).await, Ok(("page", 2)));
            assert_eq!(page_and_total(ok("page"), None::<Read<i64>>, together).await, Ok(("page", 0)));
        }
    }

    /// One after the other, the total is not read once the page failed.
    #[utopia_async::test]
    async fn a_failed_page_is_not_counted_one_after_the_other() {
        let counted = std::sync::atomic::AtomicBool::new(false);
        let total = async {
            counted.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(2)
        };
        assert_eq!(page_and_total(err::<()>("page"), Some(total), false).await, Err("page"));
        assert!(!counted.load(std::sync::atomic::Ordering::SeqCst));
    }

    /// Together, a failed page answers at once, without waiting for a count still running.
    #[utopia_async::test]
    async fn together_a_failed_page_does_not_wait_for_the_count() {
        let total = std::future::pending::<std::result::Result<i64, &str>>();
        let answered = page_and_total(err::<()>("page"), Some(total), true);
        let answered = utopia_async::timeout(std::time::Duration::from_secs(5), answered).await;
        assert_eq!(answered.ok(), Some(Err("page")));
    }

    /// Together, the page sees the total counted before it ends: the two overlap.
    #[utopia_async::test]
    async fn together_the_total_is_counted_while_the_page_is_read() {
        let counted = utopia_async::sync::Notify::new();
        let page = async {
            let waited = utopia_async::timeout(std::time::Duration::from_secs(5), counted.notified()).await;
            Ok::<_, &str>(waited.is_ok())
        };
        let total = async {
            counted.notify_one();
            Ok(2)
        };
        assert_eq!(page_and_total(page, Some(total), true).await, Ok((true, 2)));
    }
}
