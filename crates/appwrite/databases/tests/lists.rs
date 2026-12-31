//! `GET .../documents` and `GET .../rows` as their callers see them
//! (`Modules/Databases/Http/Databases/Collections/Documents/XList.php`, which
//! `TablesDB/Tables/Rows/XList.php` extends).

mod support;

use appwrite_databases::unported::Unported;
use serde_json::{Value as Json, json};
use support::{
    ADA, BOB, Hashes, Stack, collection_of, column, document, key, remove_databases, set_encryption_key, stack,
    stack_with_cache,
};
use utopia_database::{Attribute, Query, Value};

const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";
const NOTES: &str = "/v1/databases/legacy/collections/notes/documents";
const PEOPLE: &str = "/v1/tablesdb/tables/tables/people/rows";

/// `target` with `queries`, each as the SDKs send it.
fn with(target: &str, queries: &[Query]) -> String {
    let queries: Vec<String> = queries.iter().map(|q| q.to_json().unwrap()).collect();
    with_json(target, &queries.iter().map(String::as_str).collect::<Vec<_>>())
}

/// `target` with `queries` given as JSON.
fn with_json(target: &str, queries: &[&str]) -> String {
    let queries: Vec<String> = queries.iter().map(|q| format!("queries[]={}", urlencode(q))).collect();
    format!("{target}?{}", queries.join("&"))
}

/// `Query::cursorAfter($id)` and `Query::cursorBefore($id)`, as the SDKs send them.
fn cursor(method: &str, id: &str) -> String {
    format!(r#"{{"method":"{method}","values":["{id}"]}}"#)
}

fn ids(answer: &support::Answer, group: &str) -> Vec<String> {
    let items = answer.body[group].as_array().unwrap_or_else(|| panic!("{}", answer.raw));
    items.iter().map(|item| item["$id"].as_str().unwrap_or_default().to_owned()).collect()
}

async fn keyed(stack: &Stack, target: &str) -> support::Answer {
    let key = key(&["documents.read"]);
    stack.get(target, &[("x-appwrite-key", &key)]).await
}

/// `XList.php:239-242` and `BaseList`: `total`, then the documents as `getDocument` renders them.
#[utopia_async::test]
async fn a_list_is_its_total_then_its_documents() {
    let stack = stack("list").await;
    let answer = keyed(&stack, BOOKS).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert!(answer.raw.starts_with(r#"{"total":2,"documents":[{"title":"Dune","#), "{}", answer.raw);
    assert_eq!(ids(&answer, "documents"), ["b1", "b2"]);
    assert_eq!(answer.body["documents"][0]["$collectionId"], "books");
    assert_eq!(answer.body["documents"][0]["$databaseId"], "legacy");
    assert!(answer.body["documents"][0]["$sequence"].is_string());
    assert!(!answer.headers.contains_key("x-debug-operations"));

    let answer = keyed(&stack, &format!("{BOOKS}?total=false")).await;
    assert_eq!(answer.body["total"], 0);
    assert_eq!(ids(&answer, "documents"), ["b1", "b2"]);
    remove_databases("list");
}

/// `TablesDB/Tables/Rows/XList.php`: `rows` and `$tableId`.
#[utopia_async::test]
async fn a_table_lists_rows() {
    let stack = stack("rows").await;
    let key = key(&["rows.read"]);
    let answer = stack.get(PEOPLE, &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["total"], 1);
    assert_eq!(ids(&answer, "rows"), ["r1"]);
    assert_eq!(answer.body["rows"][0]["$tableId"], "people");
    remove_databases("rows");
}

/// Filters, orders, limits, offsets and selects reach `find()` and `count()` as they are.
#[utopia_async::test]
async fn queries_shape_the_list() {
    let stack = stack("queries").await;
    let cases: Vec<(Vec<Query>, Vec<&str>, i64)> = vec![
        (vec![Query::equal("title", ["Emma"])], vec!["b2"], 1),
        (vec![Query::greater_than("pages", 450)], vec!["b2"], 1),
        (vec![Query::order_desc("pages", None)], vec!["b2", "b1"], 2),
        (vec![Query::limit(1)], vec!["b1"], 2),
        (vec![Query::limit(1), Query::offset(1)], vec!["b2"], 2),
        (vec![Query::select(["title"]), Query::order_desc("title", None)], vec!["b2", "b1"], 2),
    ];
    for (queries, expected, total) in cases {
        let answer = keyed(&stack, &with(BOOKS, &queries)).await;
        assert_eq!(answer.status, 200, "{queries:?}: {}", answer.raw);
        assert_eq!(ids(&answer, "documents"), expected, "{queries:?}");
        assert_eq!(answer.body["total"], total, "{queries:?}");
    }
    let selected = keyed(&stack, &with(BOOKS, &[Query::select(["title"])])).await;
    assert!(selected.body["documents"][0].get("pages").is_none(), "{}", selected.raw);

    let answer = keyed(&stack, &with(BOOKS, &[Query::equal("nope", ["x"])])).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_query_invalid"), "{}", answer.raw);
    let answer = keyed(&stack, &format!("{BOOKS}?queries[]=nope")).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_query_invalid"), "{}", answer.raw);

    let token = key(&["documents.read", "rows.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    // Keep the predicate identical across the GET limit and the longer POST body.
    let limit = Query::limit(1).to_json().unwrap();
    let boundary = limit.replacen('{', &format!("{{{}", " ".repeat(4096 - limit.len())), 1);
    let long = boundary.replacen('{', "{ ", 1);
    assert_eq!((boundary.len(), long.len()), (4096, 4097));
    for (path, group) in [(BOOKS, "documents"), (PEOPLE, "rows")] {
        let allowed = stack.get(&with_json(path, &[&boundary]), &headers).await;
        assert_eq!(allowed.status, 200, "{path}");
        assert_eq!(ids(&allowed, group).len(), 1);
        let get = stack.get(&with_json(path, &[&long]), &headers).await;
        assert_eq!((get.status, get.kind()), (400, "general_argument_invalid"), "{path}");
        let body = json!({"queries": [long]});
        let posted = support::send_json(&stack.platform, "POST", &format!("{path}/query"), &headers, Some(&body)).await;
        assert_eq!(posted.status, 200, "{path}");
        assert_eq!(posted.body, allowed.body);
    }
    remove_databases("queries");
}

/// `XList.php:110-145`: a cursor is resolved to its document, or not found.
#[utopia_async::test]
async fn a_cursor_pages_from_its_document() {
    let stack = stack("cursor").await;
    let answer = keyed(&stack, &with_json(BOOKS, &[&cursor("cursorAfter", "b1")])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(ids(&answer, "documents"), ["b2"]);
    let answer = keyed(&stack, &with_json(BOOKS, &[&cursor("cursorBefore", "b2")])).await;
    assert_eq!(ids(&answer, "documents"), ["b1"]);

    let answer = keyed(&stack, &with_json(BOOKS, &[&cursor("cursorAfter", "nope")])).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_cursor_not_found"), "{}", answer.raw);
    assert_eq!(answer.body["message"], "Document 'nope' for the 'cursor' value not found.");
    let key = key(&["rows.read"]);
    let answer = stack.get(&with_json(PEOPLE, &[&cursor("cursorAfter", "nope")]), &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.body["message"], "Row 'nope' for the 'cursor' value not found.");
    remove_databases("cursor");
}

/// The collection's permissions without document security, the documents' with it.
#[utopia_async::test]
async fn permissions_decide_what_is_listed() {
    let stack = stack("permissions").await;
    assert_eq!(ids(&stack.get(NOTES, &[ADA]).await, "documents"), ["n1", "n2"]);
    let bob = stack.get(NOTES, &[BOB]).await;
    assert_eq!(ids(&bob, "documents"), ["n2"]);
    assert_eq!(bob.body["total"], 1);
    assert_eq!(ids(&stack.get(NOTES, &[]).await, "documents"), ["n2"]);
    assert_eq!(ids(&stack.get(BOOKS, &[ADA]).await, "documents"), ["b1", "b2"]);
    let guest = stack.get(BOOKS, &[]).await;
    assert_eq!((guest.status, guest.kind()), (401, "user_unauthorized"), "{}", guest.raw);
    remove_databases("permissions");
}

/// `XList.php:226-230`: the reads are the documents' operations, at least one.
#[utopia_async::test]
async fn a_list_is_metered_against_the_database() {
    let stack = stack("metered").await;
    keyed(&stack, BOOKS).await;
    keyed(&stack, &with(BOOKS, &[Query::equal("title", ["none"])])).await;
    let reads: Vec<i64> =
        stack.usage().await.into_iter().filter(|m| m.0 == "databases.operations.reads").map(|m| m.1).collect();
    assert_eq!(reads, [2, 1]);
    remove_databases("metered");
}

/// `XList.php:150-162`: an aggregation answers rows of no stored document, without their
/// location.
#[utopia_async::test]
async fn an_aggregation_answers_aggregate_rows() {
    let stack = stack("aggregate").await;
    let answer = keyed(&stack, &with(BOOKS, &[Query::sum("pages", "pages")])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let row = &answer.body["documents"][0];
    assert!(row.get("$databaseId").is_none() && row.get("$collectionId").is_none(), "{}", answer.raw);
    assert_eq!(row["pages"], json!(886), "{}", answer.raw);
    let answer = keyed(&stack, &with(BOOKS, &[Query::distinct(), Query::select(["available"])])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["documents"].as_array().map(Vec::len), Some(1), "{}", answer.raw);
    remove_databases("aggregate");
}

/// Each value of an encrypted column has a random IV of its own, so a list that compares or
/// combines the stored values answers 400. One that counts them, or reads another column, is served.
#[utopia_async::test]
async fn aggregations_of_an_encrypted_column_are_refused() {
    const VAULTS: &str = "/v1/databases/legacy/collections/vaults/documents";
    set_encryption_key();
    let stack = stack("encrypted-aggregate").await;
    let seeded = &stack.seeded;
    let columns = vec![
        column(Attribute::string("label", 128), "string"),
        column(Attribute::integer("rank"), "integer"),
        column(Attribute::string("secret", 2048).filters(["encrypt"]), "string"),
    ];
    let vaults =
        collection_of(&seeded.db, &seeded.legacy, "legacy", "vaults", &["read(\"any\")"], false, true, columns).await;
    for (id, rank) in [("v1", 1), ("v2", 2)] {
        let fields = [("label", Value::from("same")), ("rank", Value::Int(rank)), ("secret", Value::from("sealed"))];
        seeded.db.create_document(&vaults, document(id, &["any"], &fields)).await.unwrap();
    }

    let aggregate = "Invalid query: Cannot aggregate encrypted attribute: secret";
    for (queries, message) in [
        (vec![Query::min("secret", "value")], aggregate),
        (vec![Query::max("secret", "value")], aggregate),
        (vec![Query::sum("secret", "value")], aggregate),
        (vec![Query::avg("secret", "value")], aggregate),
        (vec![Query::count_distinct("secret", "value")], aggregate),
        (
            vec![Query::count("*", "value"), Query::group_by(["secret"])],
            "Invalid query: Cannot group by encrypted attribute: secret",
        ),
        (vec![Query::distinct(), Query::select(["secret"])], "Cannot select distinct encrypted attribute: secret"),
    ] {
        let answer = keyed(&stack, &with(VAULTS, &queries)).await;
        assert_eq!(answer.status, 400, "{message}: {}", answer.raw);
        assert_eq!(answer.kind(), "general_query_invalid", "{}", answer.raw);
        assert_eq!(answer.body["message"], message);
    }

    for (queries, expected) in [
        (vec![Query::count("secret", "value")], json!(2)),
        (vec![Query::sum("rank", "value")], json!(3)),
        (vec![Query::count("secret", "value"), Query::group_by(["label"])], json!(2)),
    ] {
        let answer = keyed(&stack, &with(VAULTS, &queries)).await;
        assert_eq!(answer.status, 200, "{}", answer.raw);
        assert_eq!(answer.body["documents"].as_array().map(Vec::len), Some(1), "{}", answer.raw);
        assert_eq!(answer.body["documents"][0]["value"], expected, "{}", answer.raw);
    }
    let answer = keyed(&stack, &with(VAULTS, &[Query::distinct(), Query::select(["label"])])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["documents"].as_array().map(Vec::len), Some(1), "{}", answer.raw);
    remove_databases("encrypted-aggregate");
}

/// Parents are found as `getDocument` finds them.
#[utopia_async::test]
async fn parents_are_found_as_php_finds_them() {
    let stack = stack("parents").await;
    let answer = stack.get("/v1/databases/legacy/collections/hidden/documents", &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (404, "collection_not_found"));
    let answer = stack.get("/v1/databases/nope/collections/books/documents", &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (404, "database_not_found"));
    let answer = stack.get(&format!("{BOOKS}?ttl=86401"), &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_argument_invalid"), "{}", answer.raw);
    remove_databases("parents");
}

/// `XList.php`'s list cache: a `ttl` read is cached under the collection's key, by the caller's
/// roles and the queries, and the same read is then served from it until the version changes.
#[utopia_async::test]
async fn a_ttl_serves_the_list_from_the_cache() {
    let cache = std::sync::Arc::new(Hashes::default());
    let stack = stack_with_cache("cached", cache.clone()).await;
    let cached = |answer: &support::Answer| answer.headers.get("x-appwrite-cache").cloned();
    let target = format!("{BOOKS}?ttl=60");

    let miss = keyed(&stack, &target).await;
    assert_eq!(miss.status, 200, "{}", miss.raw);
    assert_eq!(cached(&miss).as_deref(), Some("miss"));
    let key = cache.keys().into_iter().find(|k| k.contains(":collection:books") && !k.ends_with(":version")).unwrap();
    assert!(key.starts_with("default-cache:") && key.contains(":database:"), "{key}");
    // `documents:2`, `operations:2`, then `total`, each under the version (none was taken yet).
    let fields = cache.fields(&key);
    assert_eq!(fields.len(), 3, "{fields:?}");
    assert!(fields[0].starts_with(':') && fields[0].ends_with(":documents:2"), "{fields:?}");
    assert!(fields[1].ends_with(":operations:2") && fields[2].ends_with(":total"), "{fields:?}");
    assert_eq!(cache.value(&key, &fields[2]), Some(php_std::Value::from("2")));
    assert_eq!(
        cache.value(&key, &fields[1]),
        Some(php_std::Value::Array([php_std::Value::Int(1), php_std::Value::Int(1)].into_iter().collect()))
    );

    let hit = keyed(&stack, &target).await;
    assert_eq!(cached(&hit).as_deref(), Some("hit"));
    assert_eq!(hit.raw, miss.raw);
    assert_eq!(cache.fields(&key), fields);

    // Another caller's roles, other queries: each their own fields.
    let other = stack.get(&target, &[ADA]).await;
    assert_eq!(cached(&other).as_deref(), Some("miss"), "{}", other.raw);
    let filtered = format!("{}&ttl=60", with(BOOKS, &[Query::equal("title", ["Emma"])]));
    assert_eq!(cached(&keyed(&stack, &filtered).await).as_deref(), Some("miss"));
    assert_eq!(cached(&keyed(&stack, &filtered).await).as_deref(), Some("hit"));

    // No total: the cached documents, nothing counted.
    let untotalled = keyed(&stack, &format!("{target}&total=false")).await;
    assert_eq!((cached(&untotalled).as_deref(), untotalled.body["total"].as_i64()), (Some("hit"), Some(0)));

    // An empty list is not cached: its total is.
    let none = format!("{}&ttl=60", with(BOOKS, &[Query::equal("title", ["nothing"])]));
    let fields = cache.fields(&key).len();
    assert_eq!(cached(&keyed(&stack, &none).await).as_deref(), Some("miss"));
    assert_eq!(cached(&keyed(&stack, &none).await).as_deref(), Some("miss"));
    assert_eq!(cache.fields(&key).len(), fields + 1);

    // A purge changes the version: nothing cached before it is read again.
    let list_cache = appwrite_databases::list_cache::ListCache::new(
        std::sync::Arc::new(utopia_cache::Cache::from_dyn(cache.clone())),
        key.clone(),
    );
    list_cache.purge().await.unwrap();
    assert!(cache.fields(&key).is_empty());
    let version = list_cache.version().await.unwrap();
    assert_eq!(version.len(), 32);
    let again = keyed(&stack, &target).await;
    assert_eq!(cached(&again).as_deref(), Some("miss"));
    assert_eq!(again.raw, miss.raw);
    assert!(cache.fields(&key).iter().all(|f| f.starts_with(&format!("{version}:"))));
    assert_eq!(cached(&keyed(&stack, &target).await).as_deref(), Some("hit"));

    // Without a ttl, nothing is cached and nothing said.
    assert_eq!(cached(&keyed(&stack, BOOKS).await), None);

    // GET and POST share the query cache, including when only the reader skips the count.
    let token = support::key(&["documents.read", "rows.read"]);
    let headers = [("x-appwrite-key", token.as_str())];
    let limit = Query::limit(1).to_json().unwrap();
    for (path, group) in [(BOOKS, "documents"), (PEOPLE, "rows")] {
        let get = format!("{}&ttl=86400", with_json(path, &[&limit]));
        let post = format!("{path}/query");
        let body = json!({"queries": [limit], "ttl": 86400});
        let written = support::send_json(&stack.platform, "POST", &post, &headers, Some(&body)).await;
        assert_eq!(written.status, 200, "{path}");
        assert_eq!(cached(&written).as_deref(), Some("miss"));
        assert_eq!(ids(&written, group).len(), 1);
        let served = stack.get(&get, &headers).await;
        assert_eq!(cached(&served).as_deref(), Some("hit"));
        assert_eq!(served.raw, written.raw);

        let other = Query::limit(2).to_json().unwrap();
        let other_get = format!("{}&ttl=86400", with_json(path, &[&other]));
        let counted = stack.get(&other_get, &headers).await;
        assert_eq!(cached(&counted).as_deref(), Some("miss"));
        assert!(counted.body["total"].as_i64().unwrap() > 0);
        let body = json!({"queries": [other], "ttl": 86400, "total": false});
        let uncounted = support::send_json(&stack.platform, "POST", &post, &headers, Some(&body)).await;
        assert_eq!(cached(&uncounted).as_deref(), Some("hit"));
        assert_eq!(uncounted.body["total"], 0);
        assert_eq!(uncounted.body[group], counted.body[group]);
        let again = stack.get(&other_get, &headers).await;
        assert_eq!(cached(&again).as_deref(), Some("hit"));
        assert_eq!(again.raw, counted.raw);
    }
    remove_databases("cached");
}

/// What this port does not serve yet is refused with its reason.
#[utopia_async::test]
async fn unported_lists_are_refused_with_their_reason() {
    let stack = stack("unported").await;
    let join = Query::join("people", "p", vec![Query::equal("title", ["x"])]).unwrap();
    for (target, reason) in [
        ("/v1/databases/legacy/collections/posts/documents?transactionId=t1".to_owned(), "transaction"),
        (with(BOOKS, &[join]), "join"),
        ("/v1/databases/remote/collections/books/documents".to_owned(), "dedicatedDatabase"),
    ] {
        let answer = keyed(&stack, &target).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{target}: {}", answer.raw);
        assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some(reason), "{target}");
    }
    remove_databases("unported");
}

/// `V21::handleList()`: before 1.9.0 each document's `$sequence` is an integer.
#[utopia_async::test]
async fn older_formats_read_each_sequence_as_an_integer() {
    let stack = stack("format").await;
    let key = key(&["documents.read"]);
    let answer = stack.get(BOOKS, &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.8.0")]).await;
    let documents = answer.body["documents"].as_array().unwrap();
    assert!(documents.iter().all(|d| d["$sequence"].is_i64()), "{}", answer.raw);
    assert_eq!(answer.body["total"], Json::from(2));
    remove_databases("format");
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// Records what `Hooks::after_query` is given.
#[derive(Default)]
struct Recording(std::sync::Mutex<Vec<(String, String, usize)>>);

impl appwrite_core::platform::Hooks for Recording {
    fn after_query(
        &self,
        _context: &appwrite_core::platform::Context,
        query: &appwrite_core::platform::ListedQuery<'_>,
    ) {
        let listed = (query.database.id().to_owned(), query.collection.id().to_owned(), query.queries.len());
        self.0.lock().unwrap().push(listed);
    }
}

/// `XList.php:244-248`: `afterQuery()` sees the database, the collection and the queries.
#[utopia_async::test]
async fn an_edition_sees_each_list_after_it_is_read() {
    let pools = support::pools("after").await;
    support::seed(&pools).await;
    let recording = std::sync::Arc::new(Recording::default());
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(utopia_cache::Memory::new());
    let platform = support::platform_with(&pools, cache, redis, None, "self-hosted", recording.clone())
        .await
        .module(&appwrite_databases::Databases);
    let key = key(&["documents.read"]);
    let answer = support::get(&platform, &with(BOOKS, &[Query::limit(1)]), &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    support::get(&platform, &format!("{BOOKS}/b1"), &[("x-appwrite-key", &key)]).await;
    assert_eq!(*recording.0.lock().unwrap(), [("legacy".to_owned(), "books".to_owned(), 1)]);
    remove_databases("after");
}

/// An edition that keeps database `legacy` elsewhere, as Cloud keeps a dedicated database.
#[derive(Default)]
struct Elsewhere;

impl appwrite_core::platform::Hooks for Elsewhere {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
        database: &'a utopia_database::Document,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
        Box::pin(async move {
            if database.id() != "legacy" {
                return Ok(None);
            }
            Err(appwrite_core::unported::refuse(context, Unported::DedicatedDatabase))
        })
    }
}

/// `getDatabasesDB` (`Get.php:107`, `XList.php:117`): an edition may refuse a database before
/// it is opened, after the queries are parsed, on every read.
#[utopia_async::test]
async fn an_edition_may_refuse_a_database_before_it_is_opened() {
    let pools = support::pools("elsewhere").await;
    support::seed(&pools).await;
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(utopia_cache::Memory::new());
    let hooks = std::sync::Arc::new(Elsewhere);
    let platform = support::platform_with(&pools, cache, redis, None, "self-hosted", hooks)
        .await
        .module(&appwrite_databases::Databases);
    let key = key(&["documents.read", "rows.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for target in [BOOKS.to_owned(), format!("{BOOKS}/b1")] {
        let answer = support::get(&platform, &target, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{target}: {}", answer.raw);
        let reason = answer.headers.get("x-appwrite-unported-reason").map(String::as_str);
        assert_eq!(reason, Some("dedicatedDatabase"), "{target}");
        let bad = support::get(&platform, &format!("{target}?queries[]=nope"), &keyed).await;
        assert_eq!(bad.kind(), "general_query_invalid", "{target}: {}", bad.raw);
    }
    let rows = support::get(&platform, "/v1/tablesdb/tables/tables/people/rows/r1", &keyed).await;
    assert_eq!(rows.status, 200, "{}", rows.raw);
    remove_databases("elsewhere");
}

/// `_APP_RUST_FALLBACK_ENDPOINT`: what Rust declines, refused by its action or switched off with
/// `_APP_RUST_ROUTES_DISABLED`, PHP answers, sent the request as it arrived.
#[utopia_async::test]
async fn php_serves_what_rust_declines() {
    let pools = support::pools("fallback").await;
    support::seed(&pools).await;
    let redis = support::fake_redis(support::Commands::default());
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let php = support::fake_php(sent.clone());
    let platform = |fallback: Option<String>, disabled: &[&str], retired: &[&str]| {
        let cache = std::sync::Arc::new(utopia_cache::Memory::new());
        let disabled: Vec<String> = disabled.iter().map(|entry| (*entry).to_owned()).collect();
        let retired: Vec<String> = retired.iter().map(|entry| (*entry).to_owned()).collect();
        let pools = pools.clone();
        async move {
            let configure = |config: &mut appwrite_core::config::Config| {
                config.fallback = fallback;
                config.routes_disabled = disabled;
                config.fallback_retired = retired;
            };
            let hooks = std::sync::Arc::new(Elsewhere);
            support::platform_configured(&pools, cache, redis, None, "self-hosted", hooks, configure)
                .await
                .module(&appwrite_databases::Databases)
        }
    };
    let key = key(&["documents.read", "rows.read"]);
    let headers = [
        ("x-appwrite-key", key.as_str()),
        ("cookie", "a_session_p1=one"),
        ("x-forwarded-for", "203.0.113.9"),
        ("connection", "keep-alive, x-hop"),
        ("x-hop", "this connection's"),
    ];
    let target = format!("{BOOKS}?total=false");
    let body = json!({"sent": "as is"});

    // Test for SUCCESS
    let live = platform(Some(php.clone()), &[], &[]).await;
    let answer = support::send_json(&live, "GET", &target, &headers, Some(&body)).await;
    assert_eq!((answer.status, answer.raw.as_str()), (200, r#"{"php":true}"#));
    assert_eq!(answer.headers.get("set-cookie").map(String::as_str), Some("a=1, b=2"));
    assert!(!answer.headers.contains_key("x-appwrite-unported-reason"));
    assert!(!answer.headers["x-debug-speed"].contains(','), "one X-Debug-Speed, this process's");
    let request = sent.lock().unwrap().pop().unwrap();
    assert!(request.starts_with(&format!("GET {target} HTTP/1.1\r\n")), "{request}");
    for line in [
        "host: localhost",
        "x-appwrite-project: p1",
        &format!("x-appwrite-key: {key}"),
        "cookie: a_session_p1=one",
        "x-forwarded-for: 203.0.113.9",
    ] {
        assert!(request.contains(&format!("{line}\r\n")), "{line} not in {request}");
    }
    assert!(request.ends_with(r#"{"sent":"as is"}"#), "{request}");
    assert!(!request.contains("keep-alive"), "{request}");
    assert!(!request.contains("x-hop"), "{request}");

    let served = support::get(&live, "/v1/tablesdb/tables/tables/people/rows/r1", &headers[..1]).await;
    assert_eq!(served.status, 200, "{}", served.raw);
    assert_eq!(served.body["$id"], "r1", "a read Rust serves stays on Rust");

    let route = "GET /v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId";
    let switched = platform(Some(php.clone()), &[route], &[]).await;
    let answer = support::get(&switched, "/v1/tablesdb/tables/tables/people/rows/r1", &headers[..1]).await;
    assert_eq!(answer.raw, r#"{"php":true}"#);
    assert!(sent.lock().unwrap().pop().unwrap().starts_with("GET /v1/tablesdb/tables/tables/people/rows/r1 "));

    // A module rollback sends transaction creates and operation batches to PHP once on both APIs.
    let rollback = platform(Some(php.clone()), &["databases"], &[]).await;
    let batch_route = "POST /v1/databases/transactions/:transactionId/operations";
    let partial = platform(Some(php.clone()), &["databases"], &[batch_route]).await;
    let received = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let silent = platform(Some(support::silent_php(received.clone())), &["databases"], &[]).await;
    let writer = support::key(&["documents.write", "rows.write"]);
    let auth = ("x-appwrite-key", writer.as_str());
    for (path, body) in [
        ("/v1/databases/transactions", json!({"ttl": 120})),
        ("/v1/tablesdb/transactions", json!({"ttl": 120})),
        (
            "/v1/databases/transactions/t1/operations",
            json!({"operations": [{
                "action": "create", "databaseId": "legacy", "collectionId": "books",
                "documentId": "unique()", "data": {"title": "New"}
            }]}),
        ),
        (
            "/v1/tablesdb/transactions/t1/operations",
            json!({"operations": [{
                "action": "create", "databaseId": "tables", "tableId": "people",
                "rowId": "unique()", "data": {"name": "New"}
            }]}),
        ),
    ] {
        let assert_forwarded_once = |requests: &mut Vec<String>| {
            assert_eq!(requests.len(), 1, "{path}");
            let request = requests.pop().unwrap();
            let (head, payload) = request.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with(&format!("POST {path} HTTP/1.1\r\n")));
            for header in ["x-appwrite-fallback: 1", "x-appwrite-project: p1", "content-type: application/json"] {
                assert_eq!(head.lines().filter(|line| *line == header).count(), 1, "{path}: {header}");
            }
            assert_eq!(payload, body.to_string(), "{path}");
        };
        let reply = support::send_json(&rollback, "POST", path, &[auth], Some(&body)).await;
        assert_eq!(reply.body, json!({"php":true}));
        assert_forwarded_once(&mut sent.lock().unwrap());

        let marked = [auth, ("x-appwrite-fallback", "1")];
        let refused = support::send_json(&rollback, "POST", path, &marked, Some(&body)).await;
        assert_eq!((refused.status, refused.kind()), (405, "general_not_implemented"));
        assert_eq!(refused.headers["x-appwrite-unported-reason"], "disabled");
        assert!(sent.lock().unwrap().is_empty());

        // PHP may have committed before the connection closed. Never send the write twice.
        let lost = support::send_json(&silent, "POST", path, &[auth], Some(&body)).await;
        assert_eq!((lost.status, lost.kind()), (405, "general_not_implemented"));
        assert_eq!(lost.headers["x-appwrite-unported-reason"], "disabled");
        assert_forwarded_once(&mut received.lock().unwrap());

        // Retiring one batch route leaves the TablesDB route and both creates on PHP during rollback.
        let answer = support::send_json(&partial, "POST", path, &[auth], Some(&body)).await;
        if path == "/v1/databases/transactions/t1/operations" {
            assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"));
            assert_eq!(answer.headers["x-appwrite-unported-reason"], "disabled");
            assert!(sent.lock().unwrap().is_empty(), "{path}");
        } else {
            assert_eq!(answer.body, json!({"php":true}));
            assert_forwarded_once(&mut sent.lock().unwrap());
        }
    }

    // Test for FAILURE
    for disabled in ["databases", route] {
        let declining = platform(None, &[disabled], &[]).await;
        let answer = support::get(&declining, "/v1/tablesdb/tables/tables/people/rows/r1", &headers[..1]).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{disabled}: {}", answer.raw);
        assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("disabled"));
    }
    let unreachable = platform(Some("http://127.0.0.1:1".to_owned()), &[route], &[]).await;
    let answer = support::get(&unreachable, "/v1/tablesdb/tables/tables/people/rows/r1", &headers[..1]).await;
    assert_eq!((answer.status, answer.kind()), (503, "general_service_unavailable"), "{}", answer.raw);
    assert!(!answer.headers.contains_key("x-appwrite-unported-reason"));
    // `_APP_RUST_FALLBACK_RETIRED`: the route's own refusal answers, though PHP would.
    for retired in ["databases", route] {
        let retiring = platform(Some(php.clone()), &[route], &[retired]).await;
        let answer = support::get(&retiring, "/v1/tablesdb/tables/tables/people/rows/r1", &headers[..1]).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{retired}: {}", answer.raw);
        assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("disabled"));
    }
    let refused = platform(None, &[], &[]).await;
    let answer = support::get(&refused, BOOKS, &headers[..1]).await;
    assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("dedicatedDatabase"));
    assert!(sent.lock().unwrap().is_empty(), "PHP got a request it was not sent");
    remove_databases("fallback");
}

/// A path PHP serves that Rust has no route for, under a prefix Rust serves: with a fallback,
/// PHP answers any method. Without one, the wildcard still answers 404.
#[utopia_async::test]
async fn php_serves_requests_rust_has_no_route_for() {
    let pools = support::pools("unrouted").await;
    let seeded = support::seed(&pools).await;
    let mut patch = utopia_database::Document::default();
    patch.put("mfa", utopia_database::Value::Bool(true));
    patch.put("emailVerification", utopia_database::Value::Bool(true));
    seeded.db.update_document("users", "u1", patch).await.unwrap();
    let redis = support::fake_redis(support::Commands::default());
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let php = support::fake_php(sent.clone());
    let platform = |fallback: Option<String>| {
        let cache = std::sync::Arc::new(utopia_cache::Memory::new());
        let pools = pools.clone();
        async move {
            let configure = |config: &mut appwrite_core::config::Config| config.fallback = fallback;
            let hooks = std::sync::Arc::new(Elsewhere);
            support::platform_configured(&pools, cache, redis, None, "self-hosted", hooks, configure)
                .await
                .module(&appwrite_databases::Databases)
        }
    };
    let key = key(&["documents.read", "rows.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let unrouted = "/v1/tablesdb/tables/tables/people/rows/r1/logs";

    // Test for SUCCESS
    let live = platform(Some(php.clone())).await;
    for method in ["GET", "HEAD"] {
        let answer = support::send(&live, method, unrouted, &headers).await;
        assert_eq!(answer.status, 200, "{method}: {}", answer.raw);
        assert!(!answer.headers.contains_key("x-appwrite-unported-reason"), "{method}");
        let request = sent.lock().unwrap().pop().unwrap();
        assert!(request.starts_with(&format!("{method} {unrouted} HTTP/1.1\r\n")));
    }
    assert_eq!(support::get(&live, unrouted, &headers).await.raw, r#"{"php":true}"#);
    sent.lock().unwrap().clear();

    let target = format!("{unrouted}?limit=2&offset=1");
    let body = br#"{ "data": { "n": 42 } }"#;
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let answer = support::send_raw(&live, method, &target, &headers, "application/json", body).await;
        assert_eq!(answer.status, 200, "{method}");
        assert!(!answer.headers.contains_key("x-appwrite-unported-reason"));
        let request = sent.lock().unwrap().pop().unwrap();
        let (head, received) = request.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with(&format!("{method} {target} HTTP/1.1\r\n")));
        for header in ["x-appwrite-fallback: 1", "x-appwrite-project: p1", "content-type: application/json"] {
            assert!(head.lines().any(|line| line.eq_ignore_ascii_case(header)));
        }
        assert!(head.lines().any(|line| line.strip_prefix("x-appwrite-key: ") == Some(key.as_str())));
        assert!(received.as_bytes() == body);
    }

    // PHP owns the authentication response for a route Rust does not serve.
    // The same session still owes a second factor on a Rust route.
    let known = support::get(&live, BOOKS, &[ADA]).await;
    assert_eq!(known.status, 401);
    assert_eq!(known.body["type"], "user_more_factors_required");
    assert!(sent.lock().unwrap().is_empty());
    let qr = "/v1/account/tokens/qr/pending/status";
    let answer = support::send_json(&live, "PATCH", qr, &[ADA], Some(&json!({"status":"approved"}))).await;
    assert_eq!(answer.status, 200);
    let request = sent.lock().unwrap().pop().unwrap();
    assert!(request.starts_with(&format!("PATCH {qr} HTTP/1.1\r\n")));

    // Test for FAILURE
    let before = platform(None).await;
    let unchanged = support::get(&before, unrouted, &headers).await;
    assert_eq!(unchanged.status, 404, "{}", unchanged.raw);
    assert_eq!(unchanged.headers.get("content-type").map(String::as_str), Some("text/html; charset=UTF-8"));
    assert!(unchanged.raw.contains("<span class='type'>general_route_not_found</span>"), "{}", unchanged.raw);
    assert!(!unchanged.headers.contains_key("x-appwrite-unported-reason"), "{:?}", unchanged.headers);
    let unknown = support::get(&before, unrouted, &[("x-appwrite-project", "missing")]).await;
    assert_eq!(unknown.status, 404, "{}", unknown.raw);
    assert_eq!(unknown.headers.get("content-type").map(String::as_str), Some("text/html; charset=UTF-8"));
    assert!(unknown.raw.contains("<span class='type'>project_not_found</span>"), "{}", unknown.raw);

    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let answer = support::send_json(&before, method, unrouted, &headers, Some(&json!({}))).await;
        assert_eq!(answer.status, 404);
        assert!(!answer.headers.contains_key("x-appwrite-unported-reason"));
        let marked = [headers[0], ("x-appwrite-fallback", "1")];
        let answer = support::send_json(&live, method, unrouted, &marked, Some(&json!({}))).await;
        assert_eq!((answer.status, answer.raw.as_str()), (404, unchanged.raw.as_str()), "{method}");
        assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("notFound"));
    }
    let unreachable = platform(Some("http://127.0.0.1:1".to_owned())).await;
    let answer = support::send_json(&unreachable, "PATCH", unrouted, &headers, Some(&json!({}))).await;
    // PHP may have the route, so its absence here says nothing.
    assert_eq!((answer.status, answer.kind()), (503, "general_service_unavailable"), "{}", answer.raw);
    assert!(sent.lock().unwrap().is_empty(), "unexpected extra request to PHP");
    remove_databases("unrouted");
}

/// An edition that keeps database `legacy` on a server of its own, which `adapter` reaches, and
/// opens it there, as Cloud opens a dedicated database.
struct Supplied {
    adapter: std::sync::Arc<dyn utopia_database::Adapter>,
}

impl Supplied {
    fn open(&self, context: &appwrite_core::platform::Context) -> appwrite_core::Result<utopia_database::Database> {
        context.state.databases.dedicated(
            self.adapter.clone(),
            utopia_database::adapter::sql::Engine::Sqlite,
            "appwrite",
            "edition",
            &context.project,
            context.authorization.clone(),
        )
    }
}

impl appwrite_core::platform::Hooks for Supplied {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
        database: &'a utopia_database::Document,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
        Box::pin(async move {
            if database.id() != "legacy" {
                return Ok(None);
            }
            self.open(context).map(Some)
        })
    }
}

/// `getDatabasesDB` on the database the edition opened: a document get and list of `legacy`
/// read the edition's server, which holds a `b1` of its own, and not the project's; another
/// database is still opened as server-ce opens it.
#[utopia_async::test]
async fn an_edition_may_open_a_database_on_a_server_of_its_own() {
    use utopia_database::adapter::sql::{Engine, Sql, driver::Config};
    let pools = support::pools("supplied").await;
    let seeded = support::seed(&pools).await;
    let adapter: std::sync::Arc<dyn utopia_database::Adapter> =
        std::sync::Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let hooks = std::sync::Arc::new(Supplied { adapter: adapter.clone() });
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(utopia_cache::Memory::new());
    let platform = support::platform_with(&pools, cache, redis, None, "self-hosted", hooks)
        .await
        .module(&appwrite_databases::Databases);

    let mut project = appwrite_core::database::Project::empty();
    project.id = "p1".to_owned();
    project.sequence = seeded.project.clone();
    project.database = "database_db_main".to_owned();
    let cache = std::sync::Arc::new(utopia_cache::Cache::from_dyn(std::sync::Arc::new(utopia_cache::Memory::new())));
    let databases = appwrite_core::database::Databases::new(
        Default::default(),
        cache,
        "_console",
        appwrite_core::database::filters::FILTERS_PHP,
        Vec::new(),
        std::time::Duration::ZERO,
    );
    let own = databases
        .dedicated(
            adapter,
            Engine::Sqlite,
            "appwrite",
            "edition",
            &project,
            appwrite_core::database::Databases::unchecked(),
        )
        .unwrap();
    own.create(None).await.unwrap();
    let table = utopia_database::Collection::create(
        &seeded.books,
        &seeded.books,
        vec![utopia_database::Attribute::string("title", 128)],
        Vec::new(),
        Some(vec!["read(\"any\")".to_owned()]),
        false,
        Default::default(),
    )
    .unwrap();
    own.create_collection(table).await.unwrap();
    let mut b1 = utopia_database::Document::default();
    b1.put("$id", utopia_database::Value::from("b1"));
    b1.put("title", utopia_database::Value::from("On the edition's server"));
    own.create_document(&seeded.books, b1).await.unwrap();

    let key = key(&["documents.read", "rows.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let list = support::get(&platform, BOOKS, &keyed).await;
    assert_eq!(list.status, 200, "{}", list.raw);
    assert_eq!(ids(&list, "documents"), ["b1"]);
    assert_eq!(list.body["documents"][0]["title"], "On the edition's server");
    let one = support::get(&platform, &format!("{BOOKS}/b1"), &keyed).await;
    assert_eq!(one.status, 200, "{}", one.raw);
    assert_eq!(one.body["title"], "On the edition's server");
    assert_eq!(support::get(&platform, &format!("{BOOKS}/b2"), &keyed).await.status, 404);

    let rows = support::get(&platform, "/v1/tablesdb/tables/tables/people/rows/r1", &keyed).await;
    assert_eq!(rows.status, 200, "{}", rows.raw);
    remove_databases("supplied");
}

/// Holds a page of `table` back until its total is counted, for at most `wait`: the page sees
/// the count only when the two are read at once.
struct Overlap {
    table: String,
    wait: std::time::Duration,
    counted: utopia_async::sync::Notify,
    overlapped: std::sync::Mutex<Vec<bool>>,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Overlap {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        use utopia_database::event::Domain;
        match event {
            Domain::DocumentCounted { collection, .. } if *collection == self.table => self.counted.notify_one(),
            Domain::DocumentFound { collection, .. } if *collection == self.table => {
                let counted = utopia_async::timeout(self.wait, self.counted.notified()).await;
                self.overlapped.lock().unwrap().push(counted.is_ok());
            }
            _ => {}
        }
        Ok(())
    }
}

/// An edition that opens each database as server-ce does, watched by [`Overlap`].
struct Watched(std::sync::Arc<Overlap>);

impl appwrite_core::platform::Hooks for Watched {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
        database: &'a utopia_database::Document,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
        Box::pin(async move {
            let dsn = database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
            let opened = context.state.databases.tenant(&dsn, &context.project, context.authorization.clone())?;
            if let Some(db) = &opened {
                db.add_hook(utopia_database::database::Hook::lifecycle(self.0.clone()))?;
            }
            Ok(opened)
        })
    }
}

/// A list reads its page and then its total, as PHP does, also when the pool has a connection for
/// each, in a shadow process and without a total.
#[utopia_async::test]
async fn a_list_counts_its_total_after_it_reads_the_page() {
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for (size, shadow) in [(2, false), (2, true), (1, false)] {
        let test = format!("overlap-{size}-{shadow}");
        let pools = support::pools_of(&test, size).await;
        let seeded = support::seed(&pools).await;
        let overlap = std::sync::Arc::new(Overlap {
            table: seeded.books.clone(),
            wait: std::time::Duration::from_secs(2),
            counted: Default::default(),
            overlapped: Default::default(),
        });
        let redis = support::fake_redis(support::Commands::default());
        let cache = std::sync::Arc::new(utopia_cache::Memory::new());
        let shadowed = shadow.then(|| std::sync::Arc::new(appwrite_core::shadow::Shadow::default()));
        let hooks = std::sync::Arc::new(Watched(overlap.clone()));
        let platform = support::platform_with(&pools, cache, redis, shadowed, "self-hosted", hooks)
            .await
            .module(&appwrite_databases::Databases);

        let answer = support::get(&platform, BOOKS, &keyed).await;
        assert_eq!(answer.status, 200, "{}", answer.raw);
        assert!(answer.raw.starts_with(r#"{"total":2,"documents":[{"title":"Dune","#), "{}", answer.raw);
        assert_eq!(*overlap.overlapped.lock().unwrap(), [false], "size {size}, shadow {shadow}");

        if size == 2 && !shadow {
            overlap.overlapped.lock().unwrap().clear();
            // The first list's count came after its page and is still noted.
            let _ = utopia_async::timeout(std::time::Duration::ZERO, overlap.counted.notified()).await;
            let answer = support::get(&platform, &format!("{BOOKS}?total=false"), &keyed).await;
            assert_eq!(answer.body["total"], 0, "{}", answer.raw);
            assert_eq!(ids(&answer, "documents"), ["b1", "b2"]);
            assert_eq!(*overlap.overlapped.lock().unwrap(), [false], "a list without its total counts nothing");
        }
        remove_databases(&test);
    }
}

/// Times out the first lists of `table`, as many as `left`, after their page is read.
struct TimesOut {
    table: String,
    left: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for TimesOut {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        use std::sync::atomic::Ordering::SeqCst;
        use utopia_database::event::Domain;
        let listed = matches!(event, Domain::DocumentFound { collection, .. } if *collection == self.table);
        if listed && self.left.try_update(SeqCst, SeqCst, |left| left.checked_sub(1)).is_ok() {
            return Err(utopia_database::Error::new(utopia_database::Kind::Timeout, "Query timed out"));
        }
        Ok(())
    }
}

/// An edition that opens each database as server-ce does, watched by [`TimesOut`] and [`Overlap`].
struct Slowed(std::sync::Arc<TimesOut>, std::sync::Arc<Overlap>);

impl appwrite_core::platform::Hooks for Slowed {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
        database: &'a utopia_database::Document,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
        Box::pin(async move {
            let dsn = database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
            let opened = context.state.databases.tenant(&dsn, &context.project, context.authorization.clone())?;
            if let Some(db) = &opened {
                db.add_hook(utopia_database::database::Hook::lifecycle(self.0.clone()))?;
                db.add_hook(utopia_database::database::Hook::lifecycle(self.1.clone()))?;
            }
            Ok(opened)
        })
    }
}

/// A timeout `Hooks::query_timeout` was given: database, collection, stage, limit and number of queries.
type Timeout = (String, String, &'static str, i64, usize);

/// Times out what `times_out` does, and records what `Hooks::query_timeout` and
/// `Hooks::after_query` are given.
struct Stopped {
    times_out: utopia_database::database::Hook,
    timeouts: std::sync::Mutex<Vec<Timeout>>,
    listed: std::sync::atomic::AtomicUsize,
}

impl appwrite_core::platform::Hooks for Stopped {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
        database: &'a utopia_database::Document,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
        Box::pin(async move {
            let dsn = database.get("database").map(utopia_database::value::to_text).unwrap_or_default();
            let opened = context.state.databases.tenant(&dsn, &context.project, context.authorization.clone())?;
            if let Some(db) = &opened {
                db.add_hook(self.times_out.clone())?;
            }
            Ok(opened)
        })
    }

    fn after_query(
        &self,
        _context: &appwrite_core::platform::Context,
        _query: &appwrite_core::platform::ListedQuery<'_>,
    ) {
        self.listed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    fn query_timeout(
        &self,
        _context: &appwrite_core::platform::Context,
        query: &appwrite_core::platform::TimedOutQuery<'_>,
    ) {
        let stopped = (
            query.database.id().to_owned(),
            query.collection.id().to_owned(),
            query.stage,
            query.timeout_ms,
            query.queries.len(),
        );
        self.timeouts.lock().unwrap().push(stopped);
    }
}

/// An edition is told of a list the database stopped at its time limit, with the database, the
/// collection, the limit and the queries, and only of that: a list that finished is `after_query`'s.
#[utopia_async::test]
async fn an_edition_sees_a_list_the_database_stopped() {
    let pools = support::pools("stopped").await;
    let seeded = support::seed(&pools).await;
    let hooks = std::sync::Arc::new(Stopped {
        times_out: utopia_database::database::Hook::lifecycle(std::sync::Arc::new(TimesOut {
            table: seeded.books.clone(),
            left: 1.into(),
        })),
        timeouts: Default::default(),
        listed: Default::default(),
    });
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(utopia_cache::Memory::new());
    let platform = support::platform_with(&pools, cache, redis, None, "self-hosted", hooks.clone())
        .await
        .module(&appwrite_databases::Databases);
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    let answer = support::get(&platform, &with(BOOKS, &[Query::limit(1)]), &keyed).await;
    assert_eq!((answer.status, answer.kind()), (408, "database_timeout"), "{}", answer.raw);
    // The limit is the adapter's: these SQLite files have none, so it is 0 here. `slow_answers.rs`
    // reads one a server has.
    assert_eq!(*hooks.timeouts.lock().unwrap(), [("legacy".to_owned(), "books".to_owned(), "page", 0, 1)]);
    assert_eq!(hooks.listed.load(std::sync::atomic::Ordering::SeqCst), 0, "a stopped list was not read");

    // The next list finishes: the edition hears of it as before, and of no timeout.
    let answer = support::get(&platform, &with(BOOKS, &[Query::limit(1)]), &keyed).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(hooks.timeouts.lock().unwrap().len(), 1);
    assert_eq!(hooks.listed.load(std::sync::atomic::Ordering::SeqCst), 1);
    remove_databases("stopped");
}

/// Times out the read of `table` in the stage it holds, once.
struct StopsAt {
    table: String,
    stage: std::sync::Mutex<Option<&'static str>>,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for StopsAt {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        use utopia_database::event::Domain;
        let (stage, table) = match event {
            Domain::DocumentRead { collection, .. } => ("cursor", collection),
            Domain::DocumentFound { collection, .. } => ("page", collection),
            Domain::DocumentCounted { collection, .. } => ("count", collection),
            _ => return Ok(()),
        };
        if *table == self.table && self.stage.lock().unwrap().take_if(|at| *at == stage).is_some() {
            return Err(utopia_database::Error::new(utopia_database::Kind::Timeout, "Query timed out"));
        }
        Ok(())
    }
}

/// The edition is told which read of a list the database stopped: the document its cursor names,
/// its page or its count, whether the list is cached or not.
#[utopia_async::test]
async fn an_edition_sees_which_read_of_a_list_the_database_stopped() {
    let pools = support::pools("stopped-stages").await;
    let seeded = support::seed(&pools).await;
    let stops = std::sync::Arc::new(StopsAt { table: seeded.books.clone(), stage: Default::default() });
    let hooks = std::sync::Arc::new(Stopped {
        times_out: utopia_database::database::Hook::lifecycle(stops.clone()),
        timeouts: Default::default(),
        listed: Default::default(),
    });
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(Hashes::default());
    let platform = support::platform_with(&pools, cache, redis, None, "self-hosted", hooks.clone())
        .await
        .module(&appwrite_databases::Databases);
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let after = with_json(BOOKS, &[&cursor("cursorAfter", "b1")]);

    for (stage, target, queries) in [
        ("cursor", after.clone(), 1),
        ("page", after, 1),
        ("count", BOOKS.to_owned(), 0),
        ("page", format!("{BOOKS}?ttl=60"), 0),
        ("count", format!("{BOOKS}?ttl=60"), 0),
    ] {
        *stops.stage.lock().unwrap() = Some(stage);
        let answer = support::get(&platform, &target, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (408, "database_timeout"), "{stage} {target}: {}", answer.raw);
        let told = std::mem::take(&mut *hooks.timeouts.lock().unwrap());
        assert_eq!(told, [("legacy".to_owned(), "books".to_owned(), stage, 0, queries)], "{target}");
        assert_eq!(hooks.listed.load(std::sync::atomic::Ordering::SeqCst), 0, "{stage} {target}");
    }
    remove_databases("stopped-stages");
}

/// A list over a transaction's staged rows is stopped by the database as any other, and the edition
/// is told of it as of the others.
#[utopia_async::test]
async fn an_edition_sees_a_transaction_list_the_database_stopped() {
    let pools = support::pools("stopped-in-transaction").await;
    let seeded = support::seed(&pools).await;
    support::transaction_collections(&seeded.db).await;
    let hooks = std::sync::Arc::new(Stopped {
        times_out: utopia_database::database::Hook::lifecycle(std::sync::Arc::new(TimesOut {
            table: seeded.books.clone(),
            left: 1.into(),
        })),
        timeouts: Default::default(),
        listed: Default::default(),
    });
    // `b1` staged for an update, so the list reads the stored rows under the staged ones.
    let db = &seeded.db;
    let fields = [
        ("status", utopia_database::Value::from("pending")),
        ("operations", utopia_database::Value::Int(1)),
        ("type", utopia_database::Value::from("legacy")),
    ];
    let transaction = db
        .authorization()
        .skip(db.create_document("transactions", support::document("t1", &[], &fields)))
        .await
        .unwrap();
    let sequence = utopia_database::value::to_text(transaction.sequence().unwrap());
    let log = [
        ("transactionInternalId", utopia_database::Value::from(sequence.as_str())),
        ("databaseInternalId", utopia_database::Value::from(seeded.legacy.as_str())),
        ("collectionInternalId", utopia_database::Value::from(seeded.books.rsplit('_').next().unwrap())),
        ("action", utopia_database::Value::from("update")),
        ("data", utopia_database::Value::from(json!({"title": "Dune Messiah"}).to_string().as_str())),
        ("documentId", utopia_database::Value::from("b1")),
    ];
    db.authorization().skip(db.create_document("transactionLogs", support::document("t1-0", &[], &log))).await.unwrap();
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(utopia_cache::Memory::new());
    let platform = support::platform_with(&pools, cache, redis, None, "self-hosted", hooks.clone())
        .await
        .module(&appwrite_databases::Databases);
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let target = format!("{BOOKS}?transactionId=t1");

    let answer = support::get(&platform, &target, &keyed).await;
    assert_eq!((answer.status, answer.kind()), (408, "database_timeout"), "{}", answer.raw);
    assert_eq!(*hooks.timeouts.lock().unwrap(), [("legacy".to_owned(), "books".to_owned(), "transaction", 0, 0)]);
    assert_eq!(hooks.listed.load(std::sync::atomic::Ordering::SeqCst), 0, "a stopped list was not read");

    // The next list over the transaction finishes, and the edition hears of no further timeout.
    let answer = support::get(&platform, &target, &keyed).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(hooks.timeouts.lock().unwrap().len(), 1);
    remove_databases("stopped-in-transaction");
}

/// Once three of a table's lists timed out, the next still answers its page and total, read one
/// after the other, and PHP is asked for none of them.
#[utopia_async::test]
async fn a_slow_table_s_list_reads_its_total_after_its_page() {
    let pools = support::pools_of("slow-table", 24).await;
    let seeded = support::seed(&pools).await;
    let times_out = std::sync::Arc::new(TimesOut { table: seeded.books.clone(), left: 3.into() });
    let overlap = std::sync::Arc::new(Overlap {
        table: seeded.books.clone(),
        wait: std::time::Duration::from_millis(200),
        counted: Default::default(),
        overlapped: Default::default(),
    });
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let php = support::fake_php(sent.clone());
    let redis = support::fake_redis(support::Commands::default());
    let cache = std::sync::Arc::new(utopia_cache::Memory::new());
    let hooks = std::sync::Arc::new(Slowed(times_out, overlap.clone()));
    let configure = |config: &mut appwrite_core::config::Config| config.fallback = Some(php);
    let platform = support::platform_configured(&pools, cache, redis, None, "self-hosted", hooks, configure)
        .await
        .module(&appwrite_databases::Databases);
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    for _ in 0..3 {
        let answer = support::get(&platform, BOOKS, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (408, "database_timeout"), "{}", answer.raw);
    }
    overlap.overlapped.lock().unwrap().clear();
    // The total of a list that timed out may have been counted with no page waiting for it.
    let _ = utopia_async::timeout(std::time::Duration::ZERO, overlap.counted.notified()).await;
    let answer = support::get(&platform, BOOKS, &keyed).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["total"], 2, "{}", answer.raw);
    assert_eq!(ids(&answer, "documents"), ["b1", "b2"]);
    assert_eq!(*overlap.overlapped.lock().unwrap(), [false], "the page was read before the total");

    // With every connection taken and a quarter of the pool waiting, it is refused for the wait.
    let pool = &pools["database_db_main"].pool;
    let taken = futures_util::future::join_all((0..24).map(|_| pool.pop())).await;
    assert!(taken.iter().all(|connection| connection.is_ok()));
    let waiting = futures_util::future::join_all((0..6).map(|_| pool.pop()));
    let asked = async {
        utopia_async::sleep(std::time::Duration::from_millis(600)).await;
        support::get(&platform, BOOKS, &keyed).await
    };
    let (_, answer) = futures_util::future::join(waiting, asked).await;
    assert_eq!((answer.status, answer.kind()), (408, "database_timeout"), "{}", answer.raw);
    let waited = "The request timed out while waiting for a database connection. Retry the request.";
    assert_eq!(answer.body["message"], waited, "{}", answer.raw);
    assert!(sent.lock().unwrap().is_empty(), "PHP was asked");
    remove_databases("slow-table");
}

/// The edition's types for a database that could not take a request, and for a lost write.
struct Handover;

impl appwrite_core::platform::Hooks for Handover {
    fn database_failure(
        &self,
        failure: appwrite_core::platform::DatabaseFailure,
        _pool: Option<&str>,
        may_have_applied: bool,
    ) -> Option<appwrite_core::ErrorType> {
        assert!(failure == appwrite_core::platform::DatabaseFailure::PoolExhausted && !may_have_applied);
        Some(appwrite_core::ErrorType::GeneralCacheUnavailable)
    }

    fn handover_unconfirmed(&self, method: &str, route: &str) -> Option<appwrite_core::ErrorType> {
        (method == "POST" && !route.ends_with("/query")).then_some(appwrite_core::ErrorType::GeneralUnknown)
    }
}

/// A read PHP did not answer may be repeated, also one sent with `POST`; a write only when it never
/// reached PHP. An edition with types of its own answers with them.
#[utopia_async::test]
async fn a_lost_read_may_be_repeated() {
    let pools = support::pools("lost-handover").await;
    support::seed(&pools).await;
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let query = "/v1/tablesdb/tables/tables/people/rows/query";
    for (endpoint, reached) in [(support::silent_php(sent.clone()), true), (format!("http://{closed}"), false)] {
        for (hooks, unavailable, unknown) in [
            (
                std::sync::Arc::new(appwrite_core::platform::DefaultHooks) as std::sync::Arc<_>,
                (503, "general_service_unavailable"),
                (405, "general_not_implemented"),
            ),
            (std::sync::Arc::new(Handover) as _, (503, "general_cache_unavailable"), (500, "general_unknown")),
        ] {
            let hooks: std::sync::Arc<dyn appwrite_core::platform::Hooks> = hooks;
            let configure = |config: &mut appwrite_core::config::Config| {
                config.fallback = Some(endpoint.clone());
                config.routes_disabled = vec!["databases".to_owned()];
            };
            let redis = support::fake_redis(support::Commands::default());
            let cache = std::sync::Arc::new(utopia_cache::Memory::new());
            let platform = support::platform_configured(&pools, cache, redis, None, "self-hosted", hooks, configure)
                .await
                .module(&appwrite_databases::Databases);
            let write = if reached { unknown } else { unavailable };
            for (method, target, expected) in
                [("GET", BOOKS, unavailable), ("POST", query, unavailable), ("POST", BOOKS, write)]
            {
                let answer = support::send(&platform, method, target, &[]).await;
                assert_eq!((answer.status, answer.kind()), expected, "{method} {target}: {}", answer.raw);
                assert_eq!(sent.lock().unwrap().drain(..).count(), usize::from(reached), "{method} {target}");
            }
        }
    }
    remove_databases("lost-handover");
}

/// `queries` as any PHP array: keys out of order, with gaps or not numbers make a map, not a
/// list, and every query in it still applies, in the order PHP's `foreach` reads them.
#[utopia_async::test]
async fn queries_keyed_as_a_map_shape_the_list() {
    let stack = stack("mapped").await;
    let equal = urlencode(&Query::equal("title", ["Emma"]).to_json().unwrap());
    let limit = urlencode(&Query::limit(1).to_json().unwrap());
    for keys in [["1", "0"], ["1", "2"], ["filter", "page"], ["0", "x"]] {
        let target = format!("{BOOKS}?queries[{}]={equal}&queries[{}]={limit}", keys[0], keys[1]);
        let answer = keyed(&stack, &target).await;
        assert_eq!(answer.status, 200, "{keys:?}: {}", answer.raw);
        assert_eq!(ids(&answer, "documents"), ["b2"], "{keys:?}");
        assert_eq!(answer.body["total"], 1, "{keys:?}");
    }

    let order = |direction: &str| urlencode(&format!(r#"{{"method":"{direction}","attribute":"pages"}}"#));
    let target = format!("{BOOKS}?queries[9]={}&queries[3]={}", order("orderDesc"), order("orderAsc"));
    assert_eq!(ids(&keyed(&stack, &target).await, "documents"), ["b2", "b1"], "the first key read first");

    let key = key(&["rows.read"]);
    let nobody = urlencode(&Query::equal("name", ["Nobody"]).to_json().unwrap());
    let answer = stack.get(&format!("{PEOPLE}?queries[1]={nobody}"), &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["total"], 0, "{}", answer.raw);

    let answer = keyed(&stack, &format!("{BOOKS}?queries=nope")).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_argument_invalid"), "{}", answer.raw);
    remove_databases("mapped");
}

/// An older response format runs `queries` through its request filters first (`V17` before
/// 1.5.0, `V20` before 1.8.0): a map keeps every query there too, in its order.
#[utopia_async::test]
async fn older_formats_keep_queries_keyed_as_a_map() {
    let stack = stack("mapformat").await;
    let key = key(&["documents.read"]);
    let target =
        format!("{BOOKS}?queries[1]={}&queries[x]={}", urlencode(r#"equal("title", ["Emma"])"#), urlencode("limit(1)"));
    for format in ["1.4.0", "1.3.0", "0.15.0"] {
        let answer = stack.get(&target, &[("x-appwrite-key", &key), ("x-appwrite-response-format", format)]).await;
        assert_eq!(answer.status, 200, "{format}: {}", answer.raw);
        assert_eq!(ids(&answer, "documents"), ["b2"], "{format}");
        assert_eq!(answer.body["total"], 1, "{format}");
    }
    let equal = urlencode(&Query::equal("title", ["Emma"]).to_json().unwrap());
    let target = format!("{BOOKS}?queries[3]={equal}");
    for format in ["1.5.0", "1.7.0"] {
        let answer = stack.get(&target, &[("x-appwrite-key", &key), ("x-appwrite-response-format", format)]).await;
        assert_eq!(answer.status, 200, "{format}: {}", answer.raw);
        assert_eq!(ids(&answer, "documents"), ["b2"], "{format}");
    }
    let answer = stack
        .get(&format!("{BOOKS}?queries=limit(1)"), &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.4.0")])
        .await;
    assert_eq!((answer.status, answer.kind()), (400, "general_argument_invalid"), "{}", answer.raw);
    remove_databases("mapformat");
}
