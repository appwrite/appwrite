//! `GET /v1/databases/:databaseId/collections/:collectionId/documents`:
//! `Modules/Databases/Http/Databases/Collections/Documents/XList.php`, which TablesDB's
//! `listRows` extends ([`list`]).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures_util::TryFutureExt;
use serde_json::Value as Json;
use utopia_async::sync::{Notify, OwnedSemaphorePermit, Semaphore};
use utopia_database::adapter::{ExtraConnection, Spare};
use utopia_database::database::Hook;
use utopia_database::event::Event;
use utopia_database::query::ParsedQuery;
use utopia_database::{Document, Kind as Failure, PermissionType, Query};
use utopia_http::{Method as HttpMethod, Response};
use utopia_query::{CursorDirection, Method};
use utopia_validators::object::Range;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, server};
use appwrite_core::platform::params::{Bool, Input, Parameter, ProjectUid, SdkOptions, Uid};
use appwrite_core::platform::{ActionContext, Context, Labels, ListedQuery, Route, TimedOutQuery};
use appwrite_core::telemetry::ListTimeoutStage as Stage;
use appwrite_core::unported::Reason as _;
use appwrite_core::{Error, ErrorType, Result, ok, params};

use super::get::{QUERY_LENGTH, ReadQueries, TransactionId};
use crate::api::{self, Parents};
use crate::http::database_fields::Field;
use crate::list_cache::{self, ListCache};
use crate::metadata::{Graph, Metadata};
use crate::model::{self, Kind};
use crate::transaction::{self, Staged};
use crate::unported::{TimingOut, Unported};
use crate::{Api, DOCUMENTS_READ, GROUPS, LABELS};

params! { Params {
    database_id: param!("databaseId", ListDatabaseId(Api::Collections), "Database ID."),
    collection_id: param!("collectionId", ProjectUid, "Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection)."),
    queries: param!("queries", ReadQueries(QUERY_LENGTH), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long."),
    transaction_id: param!("transactionId", TransactionId, "Transaction ID to read uncommitted changes within the transaction."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    ttl: param!("ttl", CacheTtl, "TTL (seconds) for caching list responses. Responses are stored in an in-memory key-value cache, keyed per project, collection, schema version (attributes and indexes), caller authorization roles, and the exact query — so users with different permissions never share cached entries. Schema changes invalidate cached entries automatically; document writes do not, so choose a TTL you are comfortable serving as stale data. Set to 0 to disable caching. Lists with join queries are not cached. Must be between 0 and 86400 (24 hours)."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    HttpMethod::GET, "/v1/databases/:databaseId/collections/:collectionId/documents",
    namespace: "databases",
    name: "listDocuments",
    sdk: "listDocuments",
    scopes: DOCUMENTS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "database/{request.databaseId}/collection/{request.collectionId}/documents", ..LABELS },
    summary: "List documents",
    description: "/docs/references/databases/list-documents.md",
    group: "documents",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("documentList")],
    sdk_options: SdkOptions::Deprecated { since: "1.8.0", replacement: "tablesDB.listRows" },
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        database_id,
        collection_id,
        queries,
        transaction_id,
        total,
        // A zero TTL bypasses the list cache.
        ttl,
    } = params;

    let page = Page { queries, transaction_id, total, ttl };

    list(context, Api::Collections, database_id, collection_id, page).await
}

// Tag only the error selected for the response. The outer layer owns the counter.
fn tagged(context: &mut ActionContext<'_>, api: Api, stage: Stage, error: Error) -> Error {
    if error.kind == ErrorType::DatabaseTimeout && api != Api::Tables {
        context.tag_list_timeout(stage);
    }
    error
}

/// The answer to a list that got no database connection: its query never ran.
const WAITED: &str = "The request timed out while waiting for a database connection. Retry the request.";

/// The longest `ttl` (`Range(0, 86400)`).
const TTL_MAX: i64 = 86400;

/// POST must reject a transaction ID supplied only in the URL before parsing
/// other inputs. A failure opening the parent database keeps its timeout stage.
pub struct ListDatabaseId(pub Api);

impl Parameter for ListDatabaseId {
    fn metadata(&self) -> Json {
        ProjectUid.metadata()
    }
}

impl Input for ListDatabaseId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        if context.request.method() == "POST" {
            crate::write::transaction_param(context)?;
        }
        ProjectUid
            .read(context, name)
            .map_err(|error| tagged(&mut ActionContext::new(context), self.0, Stage::Parent, error))
    }
}

/// [`ListDatabaseId`] checked by `new UID()`, as DocumentsDB and VectorsDB take it.
pub struct ProductDatabaseId(pub Api);

impl Parameter for ProductDatabaseId {
    fn metadata(&self) -> Json {
        Uid.metadata()
    }
}

impl Input for ProductDatabaseId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        if context.request.method() == "POST" {
            crate::write::transaction_param(context)?;
        }
        Uid.read(context, name).map_err(|error| tagged(&mut ActionContext::new(context), self.0, Stage::Parent, error))
    }
}

pub struct CacheTtl;

impl Parameter for CacheTtl {
    fn metadata(&self) -> Json {
        Field::CacheTtl.metadata()
    }
}

impl Input for CacheTtl {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let ttl = context.optional(name, Json::from(0), &Range::new(0, TTL_MAX))?;
        Ok(Range::value(&ttl).unwrap_or(0))
    }
}

pub(crate) struct Page {
    pub queries: Vec<String>,
    pub transaction_id: Option<String>,
    pub total: bool,
    pub ttl: i64,
}

/// Read a collection or table with the same filters for GET and POST.
pub(crate) async fn list(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: String,
    collection_id: String,
    page: Page,
) -> Result<Response> {
    let Page { queries, transaction_id, total: include_total, ttl } = page;
    let db = context.db().map_err(|e| tagged(context, api, Stage::Parent, e))?;

    let database =
        api::database(context, api, &db, &database_id).await.map_err(|e| tagged(context, api, Stage::Parent, e))?;
    let parents = api::collection(context, api, &db, database, &collection_id)
        .await
        .map_err(|e| tagged(context, api, Stage::Parent, e))?;

    let mut queries = Query::parse_queries(&queries, false)?;
    let Some(databases_db) =
        context.databases_db(&parents.database).await.map_err(|e| tagged(context, api, Stage::Tenant, e))?
    else {
        return Err(context.refuse(Unported::DedicatedDatabase));
    };
    // A list within a transaction that stages nothing in the collection reads the stored rows
    // as a plain list does (`TransactionState::listDocuments()`). One that stages rows there
    // lays them over the stored ones (`listPlainDocuments()`), served here for the queries
    // `transaction::listable()` accepts and the operations `transaction::replay_table()`
    // replays. Its `find()` keeps relationships a plain list skips, and it refuses
    // aggregations: both stay with PHP, as does any other list over staged rows.
    let mut staged = None;
    if let Some(transaction_id) = &transaction_id {
        if parents.has_relationships() {
            return Err(context.refuse(Unported::Transaction));
        }
        if let Some(transaction) = transaction::transaction(context, api, &db, transaction_id).await? {
            let logs = transaction::logs(&db, &transaction).await?;
            if transaction::touches(&logs, &parents.table) {
                match transaction::replay_table(&logs, &parents.table) {
                    Some(entries) if entries.is_empty() => {}
                    Some(entries) if transaction::listable(&queries, &parents.collection) => staged = Some(entries),
                    _ => return Err(context.refuse(Unported::Transaction)),
                }
            }
        }
    }
    if queries.iter().any(|q| q.method().is_join()) {
        return Err(context.refuse(Unported::Join));
    }
    let spare = databases_db.adapter().spare_connections();
    let admitted = match spare.filter(|_| context.fallback_serves()) {
        Some(spare) => {
            let count = |outcome| context.count_list_turn(outcome);
            let spare = || databases_db.adapter().spare_connections().unwrap_or(spare);
            Some(LISTS.enter(&context.project().id, &parents.table, spare, TURN_WAIT, count).await)
        }
        None => None,
    };
    let in_flight = match admitted.transpose() {
        Ok(in_flight) => in_flight,
        Err(Refusal::ProjectLists { calm }) => {
            return Err(context.refuse_with_pool_state(Unported::ProjectLists, calm));
        }
        Err(Refusal::Php(reason)) => return Err(context.refuse(reason)),
        Err(Refusal::TimingOut(reason)) => {
            let error = Error { message: WAITED.into(), ..timing_out(context, reason.name()) };
            return Err(tagged(context, api, Stage::Refusal, error));
        }
        Err(Refusal::Capped) => {
            let error = timing_out(context, CAPPED);
            return Err(tagged(context, api, Stage::Refusal, error));
        }
        Err(Refusal::NoTurn) => {
            context.count_list_turn("refused");
            let error = timing_out(context, NO_TURN);
            return Err(tagged(context, api, Stage::Refusal, error));
        }
    };
    let project_sequence = context.project().sequence.clone();
    let project_dsn = context.project().database.clone();
    let running = Instant::now();
    // A list that times out here marks its collection's lists as timing out.
    let answered = |error: &Error| {
        if error.kind == ErrorType::DatabaseTimeout {
            let dsn = parents.database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
            tracing::warn!(
                project = project_sequence,
                table = parents.table,
                server = server(&dsn, &project_dsn),
                duration_ms = running.elapsed().as_millis() as u64,
                one_at_a_time = in_flight.as_ref().is_some_and(InFlight::alone),
                "a list timed out"
            );
        }
        if in_flight.as_ref().is_some_and(|in_flight| in_flight.answered(error)) {
            tracing::warn!(
                project = project_sequence,
                table = parents.table,
                "a table's lists keep timing out: they run one at a time"
            );
        }
    };
    let fail = |error: utopia_database::Error| {
        let error = failed(api, &collection_id, error);
        answered(&error);
        error
    };
    let selects = queries.iter().any(|q| q.method() == Method::Select);
    let graph = Graph::load(&db, &parents, selects).await.map_err(|error| {
        let error = Error::from(error);
        answered(&error);
        tagged(context, api, Stage::Graph, error)
    })?;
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
            let readable = databases_db
                .skip_relationships(read)
                .await
                .map_err(|e| tagged(context, api, Stage::Cursor, fail(e)))?;
            if readable.is_empty() {
                return Err(not_found());
            }
        }
        let resolved = databases_db.resolve_cursor(&parents.table, &id, direction, queries.clone()).await;
        let document = resolved.map_err(|e| tagged(context, api, Stage::Cursor, fail(e)))?;
        if document.is_empty() {
            return Err(not_found());
        }
        set_cursor(&mut queries, document);
    }

    let started = Instant::now();
    let parsed = Query::group_by_type(&queries).map_err(&fail)?;
    if transaction_id.is_some() && parsed.is_aggregation() {
        return Err(context.refuse(Unported::Transaction));
    }
    let kind = if parsed.is_aggregation() || parsed.distinct { Kind::Aggregate } else { Kind::Document };
    // `Operations::counts()`: a row of an aggregation or of a `distinct` read is one operation.
    let counts = |documents: &[Document]| match kind {
        Kind::Document => metadata.counts(&parents.table, documents),
        Kind::Aggregate => vec![1; documents.len()],
    };
    let read = || read(&databases_db, &parents, &queries, parsed.is_aggregation(), selects);
    let count = || databases_db.count(&parents.table, queries.clone(), Some(LIMIT_COUNT));
    // The edition hears of a page or count the database stopped at its time limit (`Hooks::query_timeout`).
    let timeout_ms = databases_db.adapter().timeouts().map_or(0, |timeouts| timeouts.timeout(Event::All));
    let timed_out = |context: &ActionContext<'_>, error: &utopia_database::Error, stage: &'static str| {
        if error.kind() == Failure::Timeout {
            context.query_timeout(&TimedOutQuery {
                duration_ms: started.elapsed().as_secs_f64() * 1000.0,
                timeout_ms,
                stage,
                database: &parents.database,
                collection: &parents.collection,
                queries: &queries,
            });
        }
    };

    // A list within a transaction is never cached (`XList.php`).
    let (documents, total, reads) = if let Some(staged) = staged {
        if let Some(in_flight) = &in_flight {
            in_flight.reading();
        }
        let listed = staged_list(&databases_db, &parents, &queries, &parsed, &staged, include_total);
        let Some((mut documents, total)) = listed.await.map_err(&fail)? else {
            return Err(context.refuse(Unported::Transaction));
        };
        // `stampTransactionRead()`.
        for document in &mut documents {
            document.put("$databaseId", database_id.as_str().into());
            document.put(api.context_attribute(), collection_id.as_str().into());
        }
        let reads = counts(&documents).iter().sum();
        (documents, total, reads)
    } else if ttl > 0 && transaction_id.is_none() {
        let cache = ListCache::new(db.cache(), list_cache::key(&db, &parents.database, &collection_id).await);
        let roles = db.authorization().roles();
        let field = |kind: &str| list_cache::field(api, &parents.collection, &roles, &queries, kind);
        // A shadow reads what PHP cached, and never writes to the cache PHP serves from.
        let saves = !context.is_shadow();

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
                if let Some(in_flight) = &in_flight {
                    in_flight.reading();
                }
                let documents = read().await.map_err(|e| {
                    timed_out(context, &e, "page");
                    tagged(context, api, Stage::Page, fail(e))
                })?;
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
                    let total = count().await.map_err(|e| {
                        timed_out(context, &e, "count");
                        tagged(context, api, Stage::Count, fail(e))
                    })?;
                    if saves {
                        cache.save(vec![(total_field, list_cache::total_value(total))], version).await;
                    }
                    total
                }
            }
        } else {
            0
        };
        context.list_cache_status(list_cache::HEADER, hit);
        (documents, total, reads)
    } else {
        // A table's only list reads its total after its page: one statement at a time.
        let alone = in_flight.as_ref().is_some_and(InFlight::alone);
        let extra = (include_total && !context.is_shadow() && !alone).then(|| extra(&databases_db)).flatten();
        let total = include_total.then(count);
        if let Some(in_flight) = &in_flight {
            in_flight.reading();
        }
        let page = read().map_err(|e| (Stage::Page, e));
        let total = total.map(|future| future.map_err(|e| (Stage::Count, e)));
        let (documents, total) = page_and_total(page, total, extra.is_some()).await.map_err(|(stage, e)| {
            timed_out(context, &e, if matches!(stage, Stage::Count) { "count" } else { "page" });
            tagged(context, api, stage, fail(e))
        })?;
        drop(extra);
        let reads = counts(&documents).iter().sum();
        (documents, total, reads)
    };
    let duration_ms = started.elapsed().as_secs_f64() * 1000.0;

    let database_sequence = parents.database_sequence();
    context.resource_metric(api.reads_metric(), reads.max(1), "database", parents.database.id(), &database_sequence);

    let response = model::list(context.render(), api, total, documents, kind)?;
    let listed =
        ListedQuery { duration_ms, database: &parents.database, collection: &parents.collection, queries: &queries };
    context.after_query(&listed);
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

/// `TransactionState::listPlainDocuments()` and `countDocuments()` over `staged`, the rows the
/// transaction stages in the collection ([`transaction::replay_table()`]), for the queries
/// [`transaction::listable()`] accepts: the page and its total (`0` without `total`). The
/// filters pick the staged rows and the database the stored ones, read past the staged rows
/// (`limit` raised by their number, so dropping every one still leaves the page full); the
/// order, offset and limit apply to the merged set. `None` where the staged rows hold values
/// Rust does not match or order as PHP does.
async fn staged_list(
    db: &utopia_database::Database,
    parents: &Parents,
    queries: &[Query],
    parsed: &ParsedQuery,
    staged: &[(String, Staged)],
    include_total: bool,
) -> utopia_database::Result<Option<(Vec<Document>, i64)>> {
    // `resolveStaged()`: the staged rows stored and readable by the caller, then those of them
    // the filters match, in batches of as many IDs as a query takes.
    let ids: Vec<String> = staged.iter().map(|(id, _)| id.clone()).collect();
    let chunk = db.max_query_values().max(1) as usize;
    let mut stored = Vec::new();
    for batch in ids.chunks(chunk) {
        let read = vec![Query::equal("$id", batch.to_vec()), Query::limit(batch.len() as i64)];
        stored.extend(db.find(&parents.table, read, PermissionType::Read).await?);
    }
    let mut stored_matches = HashSet::new();
    let stored_ids: Vec<String> = stored.iter().map(|row| row.id().to_owned()).collect();
    for batch in stored_ids.chunks(chunk) {
        let mut filtered = parsed.filters.clone();
        filtered.push(Query::equal("$id", batch.to_vec()));
        filtered.push(Query::limit(batch.len() as i64));
        for row in db.find(&parents.table, filtered, PermissionType::Read).await? {
            stored_matches.insert(row.id().to_owned());
        }
    }
    let stored: HashMap<String, Document> = stored.into_iter().map(|row| (row.id().to_owned(), row)).collect();
    let Some(resolved) = transaction::resolve(staged, &stored, &stored_matches, &parsed.filters) else {
        return Ok(None);
    };

    let limit = parsed.limit.unwrap_or(transaction::DEFAULT_LIMIT);
    let offset = parsed.offset.unwrap_or(0);
    if offset.saturating_add(limit) > LIMIT_COUNT {
        return Err(utopia_database::Error::query(format!(
            "Offset and limit together cannot exceed {LIMIT_COUNT} when reading a transaction's uncommitted changes. Use cursor pagination instead."
        )));
    }
    let mut window: Vec<Query> = queries
        .iter()
        .filter(|q| !matches!(q.method(), Method::Limit | Method::Offset | Method::CursorAfter | Method::CursorBefore))
        .cloned()
        .collect();
    window.push(Query::limit(offset + limit + staged.len() as i64));

    let orders = transaction::orders(&parsed.order_attributes, &parsed.order_types);
    let staged_ids: HashSet<&str> = staged.iter().map(|(id, _)| id.as_str()).collect();
    let mut rows = Vec::new();
    for row in db.find(&parents.table, window, PermissionType::Read).await? {
        if !staged_ids.contains(row.id()) {
            let key = transaction::sort_key(&row, &orders, None);
            rows.push((row, key));
        }
    }
    let matching = resolved.iter().filter(|row| row.matches).count() as i64;
    for row in resolved.into_iter().filter(|row| row.matches) {
        let key = transaction::sort_key(&row.document, &orders, row.pending);
        rows.push((row.document, key));
    }
    let keys: Vec<&[transaction::Key]> = rows.iter().map(|(_, key)| key.as_slice()).collect();
    if !transaction::sortable(&keys, orders.len()) {
        return Ok(None);
    }
    // `usort()` is stable, as is `sort_by()`.
    rows.sort_by(|(_, a), (_, b)| transaction::compare_keys(a, b, &orders));
    let page = rows.into_iter().skip(offset.max(0) as usize).take(limit.max(0) as usize).map(|(row, _)| row).collect();

    // `countDocuments()`: the stored count, less the staged rows it counted, plus those that match.
    let total = if include_total {
        let counted = db.count(&parents.table, queries.to_vec(), Some(LIMIT_COUNT)).await?;
        (counted - stored_matches.len() as i64 + matching).max(0)
    } else {
        0
    };
    Ok(Some((page, total)))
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

/// How many lists one project of a pool of `size` has in flight at most, past [`most`] only
/// while the pool is [`calm`]: half the pool.
fn share(size: usize) -> usize {
    (size / 2).max(most(size))
}

/// The connections a list holds at most: its page and its total.
const PER_LIST: usize = 2;

/// The connections a pool keeps free for other callers while a project lists past [`most`].
const RESERVE: usize = 2;

/// Whether a pool with `spare` connections lends a project one more list past [`most`]: no
/// caller waits, and once this list and the project's `pending` ones (admitted, not reading
/// yet: those of a burst) take [`PER_LIST`] connections each, [`RESERVE`] are still free. The
/// project's lists already reading hold theirs, which `spare` no longer counts as free.
fn calm(spare: Spare, pending: usize) -> bool {
    spare.waiting == 0 && spare.free >= (pending + 1) * PER_LIST + RESERVE
}

/// How long the longest waiter for a connection of a pool has waited, with a quarter of the
/// pool's size waiting ([`most`]), before its new lists are left to PHP.
const SHED_WAIT: Duration = Duration::from_millis(500);

/// How long a collection's lists count as timing out after one of them timed out here
/// ([`Lists::admit`]). Longer than a statement may run (15 s), so a collection whose lists keep
/// timing out stays marked while they do, and it ends a minute after they stop.
const TIMING_OUT: Duration = Duration::from_secs(60);

/// How many lists of a project's collection run here at once while its lists time out
/// ([`Lists::admit`]): each holds up to [`PER_LIST`] connections on a statement that may run to
/// the statement limit (15 s), so a project whose own scans time out does not keep the database
/// scanning for its lists past these.
const TIMING_OUT_LISTS: usize = 2;

/// The reason logged for a list past [`TIMING_OUT_LISTS`] ([`timing_out`]).
const CAPPED: &str = "tableLists";

/// The timeouts of a collection's lists within [`SLOW_WINDOW`] that make it slow.
const SLOW_TIMEOUTS: usize = 3;

/// How long a timeout counts towards [`SLOW_TIMEOUTS`].
const SLOW_WINDOW: Duration = Duration::from_secs(5 * 60);

/// How long a collection stays slow after the last of its lists timed out: longer than
/// [`TIMING_OUT`], so a collection that times out again minutes later is slow still.
const SLOW: Duration = Duration::from_secs(15 * 60);

/// How long a list of a slow collection waits for its turn. Shorter than a statement may run
/// (15 s), which it still has ahead of it then.
const TURN_WAIT: Duration = Duration::from_secs(5);

/// How many lists of a slow collection wait for their turn at once.
const TURN_WAITERS: usize = 20;

/// The reason logged for a list of a slow collection that got no turn ([`timing_out`]).
const NO_TURN: &str = "tableTurn";

/// The lists of each project in flight in this process.
static LISTS: LazyLock<Lists> = LazyLock::new(Lists::default);

/// A pool and a project of it: the project's ID and the pool's [`Spare::pool`].
type Key = (String, usize);

/// A collection of a project on a pool: its [`Key`] and the collection's table.
type Table = (String, usize, String);

/// The lists in flight in a process, by project and the pool they read from
/// ([`Spare::pool`]), and the collections whose lists timed out lately. Where PHP serves
/// what the process declines, a list is left to PHP while its pool is under pressure
/// ([`pressed`]), or while its project already has [`most`] lists in flight here and a caller
/// waits for the pool or its lists would leave less than [`RESERVE`] free ([`calm`]), or [`share`] of them whatever the pool: a
/// project's slow lists hold a quarter of a contended pool (half with their totals read at
/// once), at most half of a calm one plus their totals' quarter, and the rest stays for other
/// projects and reads by id. A project whose lists arrive together while the pool is calm keeps
/// them here, and once others wait for the pool its lists past [`most`] go to PHP again.
///
/// A list left to PHP because its pool is under pressure ([`pressed`]) while its collection's
/// lists time out here is answered with the timeout at once instead. PHP reads the same
/// database, under the same statement limit (15 s, `APP_DATABASE_TIMEOUT_MILLISECONDS_API`): it
/// would time out too, after holding one of its workers and one of the database's connections
/// to do so. A list left to PHP only for its project's share ([`Unported::ProjectLists`]) still
/// goes there, under the cap below: its pool has room, and PHP may well answer it. Its lists of
/// other collections are still left to PHP.
///
/// While a collection's lists time out, its project runs at most [`TIMING_OUT_LISTS`] lists of
/// it here at once, however calm the pool: the rest are answered with the timeout at once
/// ([`Refusal::Capped`]), not left to PHP. PHP would run each of them to its statement limit on
/// the same database (fra1, 2026-12-13 14:15: one project's ~30 lists at once timed out at
/// 15 s on 2 connections each, and the shard read 3-6x its rows).
///
/// A collection whose lists keep timing out ([`SLOW_TIMEOUTS`]) is slow: they run one at a time
/// here, and the others wait for their turn ([`Lists::enter`]) or are answered with the timeout
/// ([`Refusal::NoTurn`]). None is left to PHP for its project's share.
#[derive(Default)]
struct Lists {
    held: Mutex<HashMap<Key, Held>>,
    /// When a list of each collection last timed out.
    timed_out: Mutex<HashMap<Table, Instant>>,
    slow: Mutex<HashMap<Table, Slow>>,
}

/// A collection whose lists timed out within [`SLOW_WINDOW`], or that is slow.
#[derive(Default)]
struct Slow {
    /// Its lists' timeouts within [`SLOW_WINDOW`].
    timeouts: Vec<Instant>,
    /// When the last of its lists timed out, once it is slow.
    since: Option<Instant>,
    line: Arc<Line>,
}

impl Slow {
    fn slow(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now.duration_since(since) < SLOW)
    }
}

/// The lists of a slow collection waiting for their turn.
struct Line {
    turn: Arc<Semaphore>,
    /// Leave to wait, for [`TURN_WAITERS`] at once.
    waiting: Semaphore,
    /// A list of the project ended: the one with the turn may have waited for lists admitted
    /// before the collection was slow, or for the project's [`share`].
    ended: Notify,
}

impl Default for Line {
    fn default() -> Self {
        Self { turn: Arc::new(Semaphore::new(1)), waiting: Semaphore::new(TURN_WAITERS), ended: Notify::new() }
    }
}

/// A project's lists in flight on a pool: all of them, those not reading yet, and how many of
/// each collection (its table).
#[derive(Default)]
struct Held {
    lists: usize,
    pending: usize,
    tables: HashMap<String, usize>,
}

/// Why a list is not read here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    /// PHP serves it.
    Php(Unported),
    /// PHP serves it. Keep the same snapshot used to decide whether to lend another list.
    ProjectLists { calm: bool },
    /// It would be left to PHP for this reason, under pool pressure, but its collection's lists
    /// time out.
    TimingOut(Unported),
    /// Its collection's lists time out and its project already runs [`TIMING_OUT_LISTS`] of
    /// them here.
    Capped,
    /// Its collection is slow, and it got no turn within [`TURN_WAIT`] or [`TURN_WAITERS`] lists
    /// already wait for one.
    NoTurn,
}

/// A list counted in its project's [`Lists`] until dropped.
struct InFlight<'a> {
    lists: &'a Lists,
    key: Key,
    table: String,
    pending: AtomicBool,
    /// Held by the only list of a slow collection.
    turn: Option<OwnedSemaphorePermit>,
}

/// Whether a pool with `spare` is under pressure: a quarter of its size waits for a connection
/// ([`most`]), the longest of them for [`SHED_WAIT`] or more.
fn pressed(spare: Spare) -> bool {
    spare.waiting >= most(spare.size) && spare.longest_wait >= SHED_WAIT
}

impl Lists {
    /// Leave for a list as [`Lists::admit`] gives it, or its turn when its collection is slow: at
    /// once while none of the collection's lists runs, else after waiting up to `wait` for it,
    /// without a connection. Past the wait it still runs only on a pool that is not [`pressed`].
    /// `count` is told of a list that `waited` and of one then `served`, or `refused` for its pool.
    async fn enter(
        &self,
        project: &str,
        table: &str,
        now: impl Fn() -> Spare,
        wait: Duration,
        count: impl Fn(&'static str),
    ) -> std::result::Result<InFlight<'_>, Refusal> {
        let spare = now();
        let key = (project.to_owned(), spare.pool);
        let line = self.line(&key, table, Instant::now()).filter(|_| !pressed(spare));
        let Some(line) = line else { return self.admit(project, table, spare) };
        let mut turn = line.turn.clone().try_acquire_owned().ok();
        if let Some(in_flight) = self.alone(&key, table, spare.size, &mut turn) {
            return Ok(in_flight);
        }
        let Ok(_waiting) = line.waiting.try_acquire() else { return Err(Refusal::NoTurn) };
        count("waited");
        let served = async {
            if turn.is_none() {
                turn = line.turn.clone().acquire_owned().await.ok();
            }
            loop {
                if let Some(in_flight) = self.alone(&key, table, spare.size, &mut turn) {
                    return in_flight;
                }
                line.ended.notified().await;
            }
        };
        let in_flight = utopia_async::timeout(wait, served).await.map_err(|_| Refusal::NoTurn)?;
        if pressed(now()) {
            count("refused");
            return Err(Refusal::TimingOut(Unported::PoolWait));
        }
        count("served");
        Ok(in_flight)
    }

    /// The only list of `key`'s `table` in flight, for the holder of its `turn`: `None` without
    /// one, while a list admitted before the collection was slow still runs, or while the project
    /// has its [`share`] of the pool of `size`.
    fn alone(
        &self,
        key: &Key,
        table: &str,
        size: usize,
        turn: &mut Option<OwnedSemaphorePermit>,
    ) -> Option<InFlight<'_>> {
        let mut lists = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let full = |held: &Held| held.lists >= share(size) || held.tables.contains_key(table);
        if turn.is_none() || lists.get(key).is_some_and(full) {
            return None;
        }
        Some(self.hold(lists.entry(key.clone()).or_default(), key, table, turn.take()))
    }

    /// Counts a list of `key`'s `table` in `held`.
    fn hold(&self, held: &mut Held, key: &Key, table: &str, turn: Option<OwnedSemaphorePermit>) -> InFlight<'_> {
        held.lists += 1;
        held.pending += 1;
        *held.tables.entry(table.to_owned()).or_default() += 1;
        InFlight { lists: self, key: key.clone(), table: table.to_owned(), pending: AtomicBool::new(true), turn }
    }

    /// The line of `key`'s `table` while it is slow.
    fn line(&self, (project, pool): &Key, table: &str, now: Instant) -> Option<Arc<Line>> {
        let slow = self.slow.lock().unwrap_or_else(PoisonError::into_inner);
        let slow = slow.get(&(project.clone(), *pool, table.to_owned())).filter(|slow| slow.slow(now))?;
        Some(slow.line.clone())
    }

    /// Leave for a list of `project`'s `table` on a pool with `spare`, or why it is not read
    /// here. Decided before the list asks for a connection, so it never waits to be refused.
    fn admit(&self, project: &str, table: &str, spare: Spare) -> std::result::Result<InFlight<'_>, Refusal> {
        let key = (project.to_owned(), spare.pool);
        let marked = self.timing_out(&key, table) || self.line(&key, table, Instant::now()).is_some();
        if pressed(spare) {
            return Err(if marked { Refusal::TimingOut(Unported::PoolWait) } else { Refusal::Php(Unported::PoolWait) });
        }
        let mut lists = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let held = lists.entry(key.clone()).or_default();
        if marked && held.tables.get(table).copied().unwrap_or(0) >= TIMING_OUT_LISTS {
            return Err(Refusal::Capped);
        }
        if held.lists >= most(spare.size) {
            let calm = calm(spare, held.pending);
            if held.lists >= share(spare.size) || !calm {
                return Err(Refusal::ProjectLists { calm });
            }
        }
        Ok(self.hold(held, &key, table, None))
    }

    /// Whether a list of `key`'s `table` timed out here in the last [`TIMING_OUT`].
    fn timing_out(&self, (project, pool): &Key, table: &str) -> bool {
        let timed_out = self.timed_out.lock().unwrap_or_else(PoisonError::into_inner);
        timed_out.get(&(project.clone(), *pool, table.to_owned())).is_some_and(|at| at.elapsed() < TIMING_OUT)
    }

    /// A list of `table` timed out at `now`: forgets the tables whose last timeout is past
    /// [`TIMING_OUT`]. Whether it made the table slow, which it was not.
    fn time_out(&self, table: Table, now: Instant) -> bool {
        let mut timed_out = self.timed_out.lock().unwrap_or_else(PoisonError::into_inner);
        timed_out.retain(|_, at| at.elapsed() < TIMING_OUT);
        timed_out.insert(table.clone(), now);
        drop(timed_out);

        let mut tables = self.slow.lock().unwrap_or_else(PoisonError::into_inner);
        tables.retain(|_, slow| {
            slow.timeouts.retain(|at| now.duration_since(*at) < SLOW_WINDOW);
            // A line still in use stays the table's only one.
            !slow.timeouts.is_empty() || slow.slow(now) || Arc::strong_count(&slow.line) > 1
        });
        let slow = tables.entry(table).or_default();
        let before = slow.slow(now);
        slow.timeouts.push(now);
        if before || slow.timeouts.len() >= SLOW_TIMEOUTS {
            slow.since = Some(now);
        }
        !before && slow.slow(now)
    }

    /// A list of `key`'s project ended: tells the project's lines.
    fn ended(&self, key: &Key) {
        let slow = self.slow.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, slow) in slow.iter().filter(|((project, pool, _), _)| (project, pool) == (&key.0, &key.1)) {
            slow.line.ended.notify_one();
        }
    }
}

impl InFlight<'_> {
    /// The list starts reading: the connections it takes are no longer free in the pool's
    /// [`Spare`], so [`calm`] stops counting them for it.
    fn reading(&self) {
        if self.pending.swap(false, Ordering::Relaxed) {
            let mut lists = self.lists.held.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(held) = lists.get_mut(&self.key) {
                held.pending -= 1;
            }
        }
    }

    /// Whether it is its collection's only list, which reads on one connection at a time.
    fn alone(&self) -> bool {
        self.turn.is_some()
    }

    /// The list failed with `error`: a timeout marks its collection's lists. Whether it made the
    /// collection slow.
    fn answered(&self, error: &Error) -> bool {
        let (project, pool) = &self.key;
        error.kind == ErrorType::DatabaseTimeout
            && self.lists.time_out((project.clone(), *pool, self.table.clone()), Instant::now())
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        let mut lists = self.lists.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(held) = lists.get_mut(&self.key) {
            held.lists -= 1;
            if *self.pending.get_mut() {
                held.pending -= 1;
            }
            if let Some(count) = held.tables.get_mut(&self.table) {
                *count -= 1;
                if *count == 0 {
                    held.tables.remove(&self.table);
                }
            }
            if held.lists == 0 {
                lists.remove(&self.key);
            }
        }
        drop(lists);
        self.lists.ended(&self.key);
    }
}

/// The answer to a list refused for `reason` while its collection's lists time out:
/// `database_timeout`, as PHP would answer it, logged and counted (`unported.requests`, reason
/// `timingOut`) beside the lists left to PHP.
fn timing_out(context: &ActionContext<'_>, reason: &'static str) -> Error {
    tracing::info!(reason, route = context.route_path(), "list answered as timed out: its collection's lists time out");
    context.count_unported(TimingOut);
    Error::new(ErrorType::DatabaseTimeout)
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
                Api::Collections | Api::Documents | Api::Vectors => ("documents", "attribute"),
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
        let spare = |free, size| room(Spare { free, size, waiting: 0, longest_wait: Duration::ZERO, pool: 1 });
        assert!(spare(24, 24) && spare(13, 24));
        assert!(!spare(12, 24) && !spare(1, 24));
        assert!(spare(4, 4) && spare(3, 4) && !spare(2, 4));
        assert!(spare(2, 2) && !spare(1, 1) && !spare(0, 24));
    }

    /// A project has a quarter of a contended pool's connections in lists at once, the next
    /// answered by PHP until one ends; other projects, and its lists on another pool, are not
    /// held by it.
    #[test]
    fn a_project_lists_at_once_on_a_quarter_of_a_contended_pool() {
        let lists = Lists::default();
        let pool = Spare { free: 0, size: 24, waiting: 1, longest_wait: Duration::ZERO, pool: 1 };
        let mut held: Vec<_> = (0..6).map(|_| lists.admit("p1", "t1", pool).ok().unwrap()).collect();
        assert!(matches!(lists.admit("p1", "t1", pool), Err(Refusal::ProjectLists { calm: false })));
        let other = lists.admit("p2", "t1", pool).ok().unwrap();
        let dedicated = lists.admit("p1", "t1", Spare { pool: 2, ..pool }).ok().unwrap();
        held.pop();
        let again = lists.admit("p1", "t1", pool).ok().unwrap();
        assert!(matches!(lists.admit("p1", "t1", pool), Err(Refusal::ProjectLists { calm: false })));
        drop((held, again, other, dedicated));
        assert!(lists.held.lock().unwrap().is_empty());
        let small = Spare { free: 1, size: 4, waiting: 0, longest_wait: Duration::ZERO, pool: 3 };
        let only = lists.admit("p1", "t1", small).ok().unwrap();
        assert!(matches!(lists.admit("p1", "t1", small), Err(Refusal::ProjectLists { calm: false })));
        drop(only);
    }

    /// While no caller waits for its pool and its lists not reading yet, this one included,
    /// would leave two connections free at two each, a project's lists run here up to half the
    /// pool; once a caller waits, or the next list would eat into the reserve, its lists past a
    /// quarter go to PHP.
    #[test]
    fn a_project_lists_on_half_of_a_calm_pool() {
        assert_eq!([24, 10, 4, 2, 1].map(share), [12, 5, 2, 1, 1]);
        let lists = Lists::default();
        let idle = Spare { free: 24, size: 24, waiting: 0, longest_wait: Duration::ZERO, pool: 1 };
        let mut held: Vec<_> = (0..6).map(|_| lists.admit("p1", "t1", idle).ok().unwrap()).collect();
        held.iter().for_each(InFlight::reading);
        let lent = Spare { free: 12, ..idle };
        let busy = Spare { waiting: 1, ..lent };
        assert!(matches!(lists.admit("p1", "t1", busy), Err(Refusal::ProjectLists { calm: false })));
        held.extend((0..5).map(|_| lists.admit("p1", "t1", lent).ok().unwrap()));
        assert!(matches!(lists.admit("p1", "t1", lent), Err(Refusal::ProjectLists { calm: false })));
        held.push(lists.admit("p1", "t1", Spare { free: 14, ..idle }).ok().unwrap());
        let plenty = Spare { free: 100, ..idle };
        assert!(matches!(lists.admit("p1", "t1", plenty), Err(Refusal::ProjectLists { calm: true })));
        held.truncate(5);
        held.push(lists.admit("p1", "t1", busy).ok().unwrap());
        assert!(matches!(lists.admit("p1", "t1", busy), Err(Refusal::ProjectLists { calm: false })));
        let small = Spare { free: 4, size: 4, waiting: 0, longest_wait: Duration::ZERO, pool: 3 };
        let first = lists.admit("p1", "t1", small).ok().unwrap();
        first.reading();
        let second = lists.admit("p1", "t1", small).ok().unwrap();
        assert!(matches!(lists.admit("p1", "t1", small), Err(Refusal::ProjectLists { calm: false })));
        drop((held, first, second));
        assert!(lists.held.lock().unwrap().is_empty());
    }

    /// A burst admitted before any of it reads counts every list of it at two connections:
    /// with 2, 3, 7 or 15 free its lists past a quarter go to PHP. Once the quarter reads, its
    /// connections are no longer free, and one more list runs with four free, the next, counted
    /// with it, not.
    #[test]
    fn a_burst_past_a_quarter_keeps_the_reserve() {
        for free in [2, 3, 7, 15] {
            let lists = Lists::default();
            let pool = Spare { free, size: 24, waiting: 0, longest_wait: Duration::ZERO, pool: 1 };
            let held: Vec<_> = (0..6).map(|_| lists.admit("p1", "t1", pool).ok().unwrap()).collect();
            for _ in 0..6 {
                assert!(matches!(lists.admit("p1", "t1", pool), Err(Refusal::ProjectLists { calm: false })));
            }
            drop(held);
            assert!(lists.held.lock().unwrap().is_empty());
        }
        let lists = Lists::default();
        let pool = Spare { free: 16, size: 24, waiting: 0, longest_wait: Duration::ZERO, pool: 1 };
        let mut held: Vec<_> = (0..7).map(|_| lists.admit("p1", "t1", pool).ok().unwrap()).collect();
        held.iter().for_each(InFlight::reading);
        let left = Spare { free: 3, ..pool };
        assert!(matches!(lists.admit("p1", "t1", left), Err(Refusal::ProjectLists { calm: false })));
        held.truncate(6);
        let four = Spare { free: 4, ..pool };
        held.push(lists.admit("p1", "t1", four).ok().unwrap());
        assert!(matches!(lists.admit("p1", "t1", four), Err(Refusal::ProjectLists { calm: false })));
        drop(held);
        assert!(lists.held.lock().unwrap().is_empty());
    }

    /// A list joins a short or thin wait for the pool, and is left to PHP once a quarter of the
    /// pool waits and the longest waiter has waited [`SHED_WAIT`].
    #[test]
    fn a_list_is_left_to_php_only_under_pool_pressure() {
        let lists = Lists::default();
        let waited =
            |waiting, ms| Spare { free: 0, size: 24, waiting, longest_wait: Duration::from_millis(ms), pool: 1 };
        assert!(matches!(lists.admit("p1", "t1", waited(6, 500)), Err(Refusal::Php(Unported::PoolWait))));
        assert!(matches!(lists.admit("p1", "t1", waited(40, 15_000)), Err(Refusal::Php(Unported::PoolWait))));
        let short = [waited(0, 0), waited(1, 5_000), waited(5, 2_000), waited(40, 499)]
            .map(|spare| lists.admit("p1", "t1", spare).ok().unwrap());
        drop(short);
        assert!(lists.held.lock().unwrap().is_empty());
    }

    /// While a collection's lists time out, its project runs [`TIMING_OUT_LISTS`] of them at
    /// once on an idle pool, and the next is answered as timed out here: not left to PHP. A
    /// list that ends makes room; other projects and the project's other collections are not
    /// capped; the cap ends with the mark, [`TIMING_OUT`] after the last timeout.
    #[test]
    fn a_collection_whose_lists_time_out_runs_two_of_a_project_s_lists_at_once() {
        let lists = Lists::default();
        let idle = Spare { free: 24, size: 24, waiting: 0, longest_wait: Duration::ZERO, pool: 1 };
        let first = lists.admit("p1", "t1", idle).ok().unwrap();
        first.answered(&Error::new(ErrorType::DatabaseTimeout));
        let second = lists.admit("p1", "t1", idle).ok().unwrap();
        assert!(matches!(lists.admit("p1", "t1", idle), Err(Refusal::Capped)));
        let others = [("p1", "t2"), ("p2", "t1"), ("p2", "t1"), ("p2", "t1")]
            .map(|(project, table)| lists.admit(project, table, idle).ok().unwrap());
        let other_pool = lists.admit("p1", "t1", Spare { pool: 2, ..idle }).ok().unwrap();
        drop(first);
        let third = lists.admit("p1", "t1", idle).ok().unwrap();
        assert!(matches!(lists.admit("p1", "t1", idle), Err(Refusal::Capped)));
        let long_ago = Instant::now().checked_sub(TIMING_OUT).unwrap();
        lists.timed_out.lock().unwrap().insert(("p1".to_owned(), 1, "t1".to_owned()), long_ago);
        let fourth = lists.admit("p1", "t1", idle).ok().unwrap();
        drop((second, third, fourth, others, other_pool));
        assert!(lists.held.lock().unwrap().is_empty());
    }

    /// While a collection's lists time out, what would be left to PHP under pool pressure is
    /// answered as timed out here. Its lists past [`TIMING_OUT_LISTS`] on a pool that is not
    /// pressed are answered so too, and those under it still run; other projects, the
    /// project's other collections and its lists on other pools are still left to PHP; the mark
    /// ends [`TIMING_OUT`] after the last timeout.
    #[test]
    fn a_collection_whose_lists_time_out_is_not_left_to_php_under_pressure() {
        let lists = Lists::default();
        let pool = Spare { free: 0, size: 24, waiting: 1, longest_wait: Duration::ZERO, pool: 1 };
        let pressed = Spare { free: 0, waiting: 6, longest_wait: Duration::from_secs(1), ..pool };
        let held: Vec<_> = (0..6).map(|_| lists.admit("p1", "t1", pool).ok().unwrap()).collect();
        held[0].answered(&Error::new(ErrorType::GeneralQueryInvalid));
        assert!(matches!(lists.admit("p1", "t1", pool), Err(Refusal::ProjectLists { calm: false })));
        held[0].answered(&Error::new(ErrorType::DatabaseTimeout));
        // Six lists of `t1` already run: past [`TIMING_OUT_LISTS`] while they time out.
        assert!(matches!(lists.admit("p1", "t1", pool), Err(Refusal::Capped)));
        assert!(matches!(lists.admit("p1", "t1", pressed), Err(Refusal::TimingOut(Unported::PoolWait))));
        assert!(matches!(lists.admit("p1", "t2", pool), Err(Refusal::ProjectLists { calm: false })));
        assert!(matches!(lists.admit("p2", "t1", pressed), Err(Refusal::Php(Unported::PoolWait))));
        let other_pool = Spare { pool: 2, ..pressed };
        assert!(matches!(lists.admit("p1", "t1", other_pool), Err(Refusal::Php(Unported::PoolWait))));
        let under = lists.admit("p2", "t1", pool).ok().unwrap();
        drop(held);
        let again = lists.admit("p1", "t1", pool).ok().unwrap();
        let long_ago = Instant::now().checked_sub(TIMING_OUT).unwrap();
        lists.timed_out.lock().unwrap().insert(("p1".to_owned(), 1, "t1".to_owned()), long_ago);
        assert!(matches!(lists.admit("p1", "t1", pressed), Err(Refusal::Php(Unported::PoolWait))));
        drop((under, again));
    }

    /// A fresh process after a restart: its pool is full and idle, a project's first quarter of
    /// lists read and time out, and its next lists past that quarter, refused for its share with
    /// no caller waiting long, go to PHP as before the timeout and are never answered as timed
    /// out here (fra1, 2026-12-13). Once the pool is pressed, they are; once it no longer is,
    /// they go to PHP again.
    #[test]
    fn a_timeout_on_an_idle_pool_caps_the_project_s_lists_of_the_collection() {
        let lists = Lists::default();
        let idle = Spare { free: 24, size: 24, waiting: 0, longest_wait: Duration::ZERO, pool: 1 };
        let held: Vec<_> = (0..6).map(|_| lists.admit("p1", "t1", idle).ok().unwrap()).collect();
        held.iter().for_each(InFlight::reading);
        let short = Spare { free: 2, ..idle };
        assert!(matches!(lists.admit("p1", "t1", short), Err(Refusal::ProjectLists { calm: false })));
        for list in &held {
            list.answered(&Error::new(ErrorType::DatabaseTimeout));
        }
        for free in [24, 3, 2, 0] {
            let calm = Spare { free, ..idle };
            assert!(matches!(lists.admit("p1", "t1", calm), Err(Refusal::Capped)));
        }
        let waiting = Spare { free: 0, waiting: 5, longest_wait: Duration::from_secs(10), ..idle };
        assert!(matches!(lists.admit("p1", "t1", waiting), Err(Refusal::Capped)));
        let pressed = Spare { waiting: 6, longest_wait: Duration::from_millis(500), ..waiting };
        assert!(matches!(lists.admit("p1", "t1", pressed), Err(Refusal::TimingOut(Unported::PoolWait))));
        let eased = Spare { longest_wait: Duration::from_millis(499), ..pressed };
        assert!(matches!(lists.admit("p1", "t1", eased), Err(Refusal::Capped)));
        // Its other collections are not capped.
        assert!(matches!(lists.admit("p1", "t2", short), Err(Refusal::ProjectLists { calm: false })));
        drop(held);
        assert!(lists.held.lock().unwrap().is_empty());
        assert!(lists.timed_out.lock().unwrap().contains_key(&("p1".to_owned(), 1, "t1".to_owned())));
    }

    const IDLE: Spare = Spare { free: 24, size: 24, waiting: 0, longest_wait: Duration::ZERO, pool: 1 };

    fn table(name: &str) -> Table {
        ("p1".to_owned(), 1, name.to_owned())
    }

    /// `p1`'s `t1` slow, with none of its lists in flight.
    fn slow() -> Lists {
        let lists = Lists::default();
        for _ in 0..SLOW_TIMEOUTS {
            lists.time_out(table("t1"), Instant::now());
        }
        lists
    }

    /// Three timeouts within five minutes make a collection slow, for fifteen minutes after the
    /// last one. Two do not, nor three further apart, nor another collection's.
    #[test]
    fn a_collection_is_slow_after_three_timeouts_within_five_minutes() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let key = ("p1".to_owned(), 1);
        let lists = Lists::default();
        assert!(!lists.time_out(table("t1"), at(0)) && !lists.time_out(table("t1"), at(299)));
        assert!(!lists.time_out(table("t2"), at(299)));
        assert!(!lists.time_out(table("t1"), at(300)), "the first no longer counts");
        assert!(lists.line(&key, "t1", at(300)).is_none());
        assert!(lists.time_out(table("t1"), at(301)));
        assert!(lists.line(&key, "t1", at(301)).is_some() && lists.line(&key, "t2", at(301)).is_none());
        assert!(!lists.time_out(table("t1"), at(1_000)), "slow already");
        assert!(lists.line(&key, "t1", at(1_899)).is_some());
        assert!(lists.line(&key, "t1", at(1_900)).is_none());
        assert!(!lists.time_out(table("t2"), at(1_900)));
        assert!(!lists.slow.lock().unwrap().contains_key(&table("t1")), "forgotten once it is not");
    }

    /// A slow collection's lists run one at a time, the next once the first ends; its project's
    /// other collections, other projects and other pools are not held by it.
    #[utopia_async::test]
    async fn a_slow_collection_runs_one_list_at_a_time() {
        let lists = slow();
        let counted = Mutex::new(Vec::new());
        let count = |outcome| counted.lock().unwrap().push(outcome);
        let first = lists.enter("p1", "t1", || IDLE, TURN_WAIT, count).await.ok().unwrap();
        assert!(first.alone());
        for (project, table, pool) in [("p1", "t2", 1), ("p2", "t1", 1), ("p1", "t1", 2)] {
            let other = lists.enter(project, table, || Spare { pool, ..IDLE }, TURN_WAIT, count).await.ok().unwrap();
            assert!(!other.alone());
        }
        assert!(counted.lock().unwrap().is_empty());
        let mut second = std::pin::pin!(lists.enter("p1", "t1", || IDLE, TURN_WAIT, count));
        assert!(utopia_async::timeout(Duration::from_millis(50), &mut second).await.is_err());
        assert_eq!(*counted.lock().unwrap(), ["waited"]);
        drop(first);
        let second = second.await.ok().unwrap();
        assert_eq!(*counted.lock().unwrap(), ["waited", "served"]);
        drop(second);
        assert!(lists.held.lock().unwrap().is_empty());
    }

    /// The lists already in flight when their collection becomes slow end first.
    #[utopia_async::test]
    async fn a_turn_waits_for_the_lists_already_in_flight() {
        let lists = Lists::default();
        let mut held: Vec<_> = (0..3).map(|_| lists.admit("p1", "t1", IDLE).ok().unwrap()).collect();
        let timeout = Error::new(ErrorType::DatabaseTimeout);
        assert_eq!([0, 1, 2].map(|list: usize| held[list].answered(&timeout)), [false, false, true]);
        let mut next = std::pin::pin!(lists.enter("p1", "t1", || IDLE, TURN_WAIT, |_| {}));
        while let Some(list) = held.pop() {
            assert!(utopia_async::timeout(Duration::from_millis(20), &mut next).await.is_err());
            drop(list);
        }
        assert!(next.await.ok().unwrap().alone());
    }

    /// Twenty lists wait, the next is refused at once; one whose client leaves makes room, and
    /// one that waited its time is refused without making the collection slow for longer.
    #[utopia_async::test]
    async fn a_slow_collection_s_line_is_short() {
        let lists = slow();
        let since = lists.slow.lock().unwrap()[&table("t1")].since;
        let first = lists.enter("p1", "t1", || IDLE, TURN_WAIT, |_| {}).await.ok().unwrap();
        let mut line: Vec<_> =
            (0..TURN_WAITERS).map(|_| Box::pin(lists.enter("p1", "t1", || IDLE, TURN_WAIT, |_| {}))).collect();
        for waiting in &mut line {
            assert!(utopia_async::timeout(Duration::from_millis(1), waiting).await.is_err());
        }
        let refused = lists.enter("p1", "t1", || IDLE, TURN_WAIT, |_| {});
        let refused = utopia_async::timeout(Duration::from_secs(1), refused).await.expect("refused at once");
        assert!(matches!(refused, Err(Refusal::NoTurn)));
        line.pop();
        let waited = lists.enter("p1", "t1", || IDLE, Duration::from_millis(20), |_| {}).await;
        assert!(matches!(waited, Err(Refusal::NoTurn)));
        assert_eq!(lists.slow.lock().unwrap()[&table("t1")].since, since);
        // The first in line leaves before its turn, which goes to the second.
        drop(line.remove(0));
        drop(first);
        assert!(line.remove(0).await.ok().unwrap().alone());
    }

    /// A slow collection's list is never left to PHP: not with its project's share used up, nor
    /// under pool pressure, long after [`TIMING_OUT`].
    #[utopia_async::test]
    async fn a_slow_collection_s_list_is_not_left_to_php() {
        let lists = slow();
        lists.timed_out.lock().unwrap().clear();
        let busy = Spare { free: 0, waiting: 1, ..IDLE };
        let held: Vec<_> = (0..6).map(|_| lists.admit("p1", "t2", busy).ok().unwrap()).collect();
        assert!(matches!(lists.admit("p1", "t2", busy), Err(Refusal::ProjectLists { .. })));
        let only = lists.enter("p1", "t1", || busy, TURN_WAIT, |_| {}).await.ok().unwrap();
        assert!(only.alone());
        let next = lists.enter("p1", "t1", || busy, Duration::from_millis(20), |_| {}).await;
        assert!(matches!(next, Err(Refusal::NoTurn)));
        let pressed = Spare { waiting: 6, longest_wait: SHED_WAIT, ..busy };
        let next = lists.enter("p1", "t1", || pressed, TURN_WAIT, |_| {}).await;
        assert!(matches!(next, Err(Refusal::TimingOut(Unported::PoolWait))));
        drop((held, only));
    }

    /// A slow collection's list has no turn while its project's other lists hold its share of the
    /// pool.
    #[utopia_async::test]
    async fn a_turn_stays_within_the_project_s_share() {
        let lists = slow();
        let mut held = Vec::new();
        for _ in 0..share(IDLE.size) {
            let list = lists.admit("p1", "t2", IDLE).ok().unwrap();
            list.reading();
            held.push(list);
        }
        let wait = Duration::from_millis(20);
        assert!(matches!(lists.enter("p1", "t1", || IDLE, wait, |_| {}).await, Err(Refusal::NoTurn)));
        // Another collection's list ends while it waits.
        let mut next = std::pin::pin!(lists.enter("p1", "t1", || IDLE, TURN_WAIT, |_| {}));
        assert!(utopia_async::timeout(wait, &mut next).await.is_err());
        held.pop();
        let next = utopia_async::timeout(Duration::from_secs(1), next).await.expect("woken by the free share");
        assert!(next.ok().unwrap().alone());
    }

    /// A list that got its turn does not start on a pool that came under pressure while it waited,
    /// and its turn goes to the next.
    #[utopia_async::test]
    async fn a_turn_ends_on_a_pressed_pool() {
        let lists = slow();
        let busy = AtomicBool::new(false);
        let pressed = Spare { free: 0, waiting: 6, longest_wait: SHED_WAIT, ..IDLE };
        let pool = || if busy.load(Ordering::Relaxed) { pressed } else { IDLE };
        let counted = Mutex::new(Vec::new());
        let count = |outcome| counted.lock().unwrap().push(outcome);
        let first = lists.enter("p1", "t1", pool, TURN_WAIT, count).await.ok().unwrap();
        let mut next = std::pin::pin!(lists.enter("p1", "t1", pool, TURN_WAIT, count));
        assert!(utopia_async::timeout(Duration::from_millis(20), &mut next).await.is_err());
        busy.store(true, Ordering::Relaxed);
        drop(first);
        assert!(matches!(next.await, Err(Refusal::TimingOut(Unported::PoolWait))));
        assert_eq!(*counted.lock().unwrap(), ["waited", "refused"]);
        busy.store(false, Ordering::Relaxed);
        assert!(lists.enter("p1", "t1", pool, TURN_WAIT, |_| {}).await.ok().unwrap().alone());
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
