//! `GET .../documents/:documentId?transactionId=` as its callers see it: the document as the
//! transaction's staged operations leave it (`TransactionState::getDocument()`), with the
//! transaction checks of `Get.php:109-124`; and the transactions' own create, get and delete
//! (`Http/Databases/Transactions`), whose cases mirror `tests/e2e/Services/Databases/Transactions`.

#[path = "../../../utopia/database/tests/probe/mod.rs"]
mod probe;
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use appwrite_core::database::Connections;
use appwrite_core::platform::Platform;
use php_std::types::Value as CacheValue;
use serde_json::json;
use support::{
    ADA, Answer, BOB, Stack, document, grant, key, messages, pools_of, remove_databases, send_json, stack, stack_over,
    transaction_collections,
};
use utopia_cache::{Adapter, Memory};
use utopia_database::adapter::pool::Pooled;
use utopia_database::{Attribute, Collection, Document, Query, Value};
use utopia_telemetry::{Kind, MemoryTelemetry};

const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";

/// Transaction `id`, `status`, readable by `readers`, with its staged `operations` on `books`
/// (`action`, `documentId`, `data`), in order.
async fn stage(
    stack: &Stack,
    id: &str,
    status: &str,
    readers: &[&str],
    operations: &[(&str, Option<&str>, serde_json::Value)],
) {
    // `books`' table is `database_<legacy>_collection_<books>`.
    let collection = stack.seeded.books.rsplit('_').next().unwrap().to_owned();
    stage_in(stack, &stack.seeded.legacy, &collection, id, status, readers, operations).await;
}

/// As `stage()`, with the operations staged in the collection of sequence `collection` of the
/// database of sequence `database`.
async fn stage_in(
    stack: &Stack,
    database: &str,
    collection: &str,
    id: &str,
    status: &str,
    readers: &[&str],
    operations: &[(&str, Option<&str>, serde_json::Value)],
) {
    let db = &stack.seeded.db;
    let fields = [
        ("status", Value::from(status)),
        ("operations", Value::Int(operations.len() as i64)),
        ("type", Value::from("legacy")),
    ];
    let transaction =
        db.authorization().skip(db.create_document("transactions", document(id, readers, &fields))).await.unwrap();
    let sequence = utopia_database::value::to_text(transaction.sequence().unwrap());
    for (n, (action, document_id, data)) in operations.iter().enumerate() {
        let mut fields = vec![
            ("transactionInternalId", Value::from(sequence.as_str())),
            ("databaseInternalId", Value::from(database)),
            ("collectionInternalId", Value::from(collection)),
            ("action", Value::from(*action)),
            ("data", Value::from(data.to_string().as_str())),
        ];
        if let Some(document_id) = document_id {
            fields.push(("documentId", Value::from(*document_id)));
        }
        let log = document(&format!("{id}-{n}"), &[], &fields);
        db.authorization().skip(db.create_document("transactionLogs", log)).await.unwrap();
    }
}

/// A platform over `pools` that records its metrics.
async fn metered(
    pools: &std::collections::HashMap<String, Connections>,
    redis: u16,
    hooks: Arc<dyn appwrite_core::platform::Hooks>,
) -> (Platform, Arc<MemoryTelemetry>) {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let cache = Arc::new(Memory::new());
    let state = support::state_configured(pools, cache, redis, None, "self-hosted", hooks, |_| {}).await;
    let platform = Platform::new(Arc::new(state.with_telemetry(telemetry.clone())));
    (platform.module(&appwrite_databases::Databases), telemetry)
}

/// The states commits have reached so far, in order.
fn commit_states(telemetry: &MemoryTelemetry) -> Vec<String> {
    let points = telemetry.points(Kind::Counter, "databases.transactions.commits").unwrap_or_default();
    let state = |(_, value): &(_, utopia_telemetry::Value)| match value {
        utopia_telemetry::Value::Str(state) => state.to_string(),
        other => format!("{other:?}"),
    };
    let counted = points.iter().filter(|point| point.value != utopia_telemetry::Number::Int(0));
    counted.flat_map(|point| point.attributes.iter().map(state)).collect()
}

async fn serving(test: &str) -> Stack {
    let stack = stack(test).await;
    transaction_collections(&stack.seeded.db).await;
    stack
}

/// A staged create reads as its data, an update over the stored document, an increment as a
/// change to the stored value, and a delete as missing; each carries `$databaseId` and
/// `$collectionId` (`stampTransactionRead()`) and is metered as one read.
#[utopia_async::test]
async fn a_key_reads_the_staged_state() {
    let stack = serving("tx-staged").await;
    stage(
        &stack,
        "t1",
        "pending",
        &[],
        &[
            ("create", Some("new"), json!({"$id": "new", "title": "Staged", "pages": 7})),
            ("update", Some("b1"), json!({"title": "Dune Messiah"})),
            ("increment", Some("b1"), json!({"attribute": "pages", "value": 3})),
            ("increment", Some("new"), json!({"attribute": "pages", "value": 2})),
            ("decrement", Some("b2"), json!({"column": "pages"})),
            ("delete", Some("b2"), json!({})),
        ],
    )
    .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    let created = stack.get(&format!("{BOOKS}/new?transactionId=t1"), &keyed).await;
    assert_eq!(created.status, 200, "{}", created.raw);
    assert_eq!(
        (created.body["title"].clone(), created.body["pages"].clone()),
        (json!("Staged"), json!(9)),
        "{}",
        created.raw
    );
    assert_eq!(
        (created.body["$databaseId"].clone(), created.body["$collectionId"].clone()),
        (json!("legacy"), json!("books"))
    );
    assert_eq!(created.headers.get("x-debug-operations").map(String::as_str), Some("1"));

    let updated = stack.get(&format!("{BOOKS}/b1?transactionId=t1"), &keyed).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    assert_eq!(updated.body["title"], "Dune Messiah", "{}", updated.raw);
    assert_eq!(updated.body["pages"], 415, "{}", updated.raw);
    assert_eq!(updated.body["price"], 9.5, "{}", updated.raw);
    assert_eq!(updated.body["$id"], "b1");

    let deleted = stack.get(&format!("{BOOKS}/b2?transactionId=t1"), &keyed).await;
    assert_eq!((deleted.status, deleted.kind()), (404, "document_not_found"), "{}", deleted.raw);

    // Outside the transaction the stored documents are unchanged.
    let stored = stack.get(&format!("{BOOKS}/b1"), &keyed).await;
    assert_eq!((stored.body["title"].clone(), stored.body["pages"].clone()), (json!("Dune"), json!(412)));
    remove_databases("tx-staged");
}

/// An upsert of a document that is not stored reads as its data, increments added; over a
/// stored one it merges, and over a staged create it keeps the create's other values. After a
/// delete, a bulk upsert reads as a new document, without the deleted one's values. A bulk
/// create stages each document by its `$id`.
#[utopia_async::test]
async fn upserts_and_bulk_creates_read_as_staged() {
    let stack = serving("tx-upsert").await;
    stage(
        &stack,
        "t1",
        "pending",
        &[],
        &[
            ("upsert", Some("u9"), json!({"$id": "u9", "title": "Upserted", "pages": 1})),
            ("increment", Some("u9"), json!({"attribute": "pages", "value": 4})),
            ("upsert", Some("b1"), json!({"$id": "b1", "title": "Over"})),
            ("bulkCreate", None, json!([{"$id": "k1", "title": "One"}, {"$id": "k2", "title": "Two"}])),
            ("create", Some("c1"), json!({"$id": "c1", "title": "Kept", "pages": 2})),
            ("upsert", Some("c1"), json!({"pages": 3})),
            ("delete", Some("b2"), json!({})),
            ("bulkUpsert", None, json!([{"$id": "b2", "title": "Again"}])),
        ],
    )
    .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let upserted = stack.get(&format!("{BOOKS}/u9?transactionId=t1"), &keyed).await;
    assert_eq!((upserted.status, upserted.body["pages"].clone()), (200, json!(5)), "{}", upserted.raw);
    let merged = stack.get(&format!("{BOOKS}/b1?transactionId=t1"), &keyed).await;
    assert_eq!(
        (merged.body["title"].clone(), merged.body["pages"].clone()),
        (json!("Over"), json!(412)),
        "{}",
        merged.raw
    );
    let bulk = stack.get(&format!("{BOOKS}/k2?transactionId=t1"), &keyed).await;
    assert_eq!((bulk.status, bulk.body["title"].clone()), (200, json!("Two")), "{}", bulk.raw);
    let kept = stack.get(&format!("{BOOKS}/c1?transactionId=t1"), &keyed).await;
    assert_eq!((kept.body["title"].clone(), kept.body["pages"].clone()), (json!("Kept"), json!(3)), "{}", kept.raw);
    let recreated = stack.get(&format!("{BOOKS}/b2?transactionId=t1"), &keyed).await;
    assert_eq!(
        (recreated.status, recreated.body["title"].clone(), recreated.body["pages"].clone()),
        (200, json!("Again"), json!(null)),
        "{}",
        recreated.raw
    );
    // A patch has no ID field until the upsert puts the operation's ID on it.
    let ids = Query::equal("$id", ["b1", "b2"]).to_json().unwrap();
    stage(
        &stack,
        "patched",
        "pending",
        &[],
        &[
            ("update", Some("b1"), json!({"title":"First"})),
            ("update", Some("b2"), json!({"title":"Second"})),
            ("upsert", Some("b1"), json!({"$id":"ignored","pages":10})),
            ("bulkUpsert", None, json!([{"$id":"b2","pages":20}])),
            ("bulkUpdate", None, json!({"queries":[ids],"data":{"title":"Matched"}})),
        ],
    )
    .await;
    for (id, pages) in [("b1", 10), ("b2", 20)] {
        let row = stack.get(&format!("{BOOKS}/{id}?transactionId=patched"), &keyed).await;
        assert_eq!(row.body["$id"], id);
        assert_eq!(row.body["title"], "Matched");
        assert_eq!(row.body["pages"], pages);
    }
    remove_databases("tx-upsert");
}

/// `Get.php:113-118`: a key names a missing transaction, refused as not found. A transaction
/// that is not pending stages nothing (`getTransactionState()`).
#[utopia_async::test]
async fn missing_and_settled_transactions() {
    let stack = serving("tx-missing").await;
    stage(&stack, "done", "committed", &[], &[("update", Some("b1"), json!({"title": "Never"}))]).await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let missing = stack.get(&format!("{BOOKS}/b1?transactionId=nope"), &keyed).await;
    assert_eq!((missing.status, missing.kind()), (404, "transaction_not_found"), "{}", missing.raw);
    let settled = stack.get(&format!("{BOOKS}/b1?transactionId=done"), &keyed).await;
    assert_eq!((settled.status, settled.body["title"].clone()), (200, json!("Dune")), "{}", settled.raw);
    remove_databases("tx-missing");
}

/// A user reads the staged state of a transaction it may read, and the stored document of one
/// it may not, or of one that does not exist (`Get.php:110-114`, without authorization skipped).
#[utopia_async::test]
async fn users_see_only_transactions_they_may_read() {
    let stack = serving("tx-users").await;
    stage(&stack, "mine", "pending", &["user:u1"], &[("update", Some("b1"), json!({"title": "Ada's"}))]).await;
    let ada = stack.get(&format!("{BOOKS}/b1?transactionId=mine"), &[ADA]).await;
    assert_eq!((ada.status, ada.body["title"].clone()), (200, json!("Ada's")), "{}", ada.raw);
    let bob = stack.get(&format!("{BOOKS}/b1?transactionId=mine"), &[BOB]).await;
    assert_eq!((bob.status, bob.body["title"].clone()), (200, json!("Dune")), "{}", bob.raw);
    let unknown = stack.get(&format!("{BOOKS}/b1?transactionId=nope"), &[ADA]).await;
    assert_eq!((unknown.status, unknown.body["title"].clone()), (200, json!("Dune")), "{}", unknown.raw);
    remove_databases("tx-users");
}

fn title_prefix() -> String {
    Query::starts_with("title", "Du").to_json().unwrap()
}

/// What Rust does not replay as PHP does goes to PHP: queries, collections with relationships,
/// bulk changes filtered by prefix, an update after a delete, and increments of values that are not
/// plain numbers.
#[utopia_async::test]
async fn unported_transaction_reads_go_to_php() {
    let stack = serving("tx-unported").await;
    stage(
        &stack,
        "bulk",
        "pending",
        &[],
        &[("bulkUpdate", None, json!({"queries": [title_prefix()], "data": {"title": "x"}}))],
    )
    .await;
    stage(
        &stack,
        "gone",
        "pending",
        &[],
        &[("delete", Some("b1"), json!({})), ("update", Some("b1"), json!({"title": "x"}))],
    )
    .await;
    stage(&stack, "text", "pending", &[], &[("increment", Some("b1"), json!({"attribute": "title", "value": 1}))])
        .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let select = urlencode(r#"{"method":"select","values":["title"]}"#);
    for target in [
        format!("{BOOKS}/b1?transactionId=bulk"),
        format!("{BOOKS}/b1?transactionId=gone"),
        format!("{BOOKS}/b1?transactionId=text"),
        format!("{BOOKS}/b1?transactionId=bulk&queries[]={select}"),
        "/v1/databases/legacy/collections/posts/documents/p1?transactionId=bulk".to_owned(),
    ] {
        let answer = stack.get(&target, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{target}: {}", answer.raw);
        assert_eq!(
            answer.headers.get("x-appwrite-unported-reason").map(String::as_str),
            Some("transaction"),
            "{target}"
        );
    }
    remove_databases("tx-unported");
}

/// `XList.php` over `TransactionState::listDocuments()` and `countDocuments()`: a transaction
/// that stages nothing in the collection (none at all, only in another collection, or no longer
/// pending) lists the stored rows exactly as a plain list does, total included, and is never
/// served from the list cache. A missing transaction returns 404. Prefix-filtered bulk deletes,
/// aggregations and `groupBy` still go to PHP.
#[utopia_async::test]
async fn lists_where_nothing_is_staged_read_the_stored_rows() {
    let stack = serving("tx-lists").await;
    stage(&stack, "empty", "pending", &[], &[]).await;
    stage_in(
        &stack,
        &stack.seeded.legacy,
        "999999",
        "elsewhere",
        "pending",
        &[],
        &[("update", Some("x1"), json!({"title": "Other"}))],
    )
    .await;
    stage(&stack, "done", "committed", &[], &[("update", Some("b1"), json!({"title": "Never"}))]).await;
    // `replay()` keys a create without an ID nowhere: the collection's state stays empty
    // (`TransactionState.php:744-753`), and `listDocuments()` reads the stored rows (`:139-141`).
    stage(&stack, "noop", "pending", &[], &[("create", None, json!({"title": "No ID"}))]).await;
    stage(&stack, "here", "pending", &[], &[("bulkDelete", None, json!({"queries": [title_prefix()]}))]).await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    let plain = stack.get(BOOKS, &keyed).await;
    assert_eq!(plain.status, 200, "{}", plain.raw);
    assert!(plain.body["total"].as_i64().unwrap() > 0, "{}", plain.raw);
    for transaction in ["empty", "elsewhere", "done", "noop"] {
        let listed = stack.get(&format!("{BOOKS}?transactionId={transaction}&ttl=60"), &keyed).await;
        assert_eq!(listed.status, 200, "{transaction}: {}", listed.raw);
        assert_eq!(listed.body, plain.body, "{transaction}");
        assert_eq!(listed.headers.get("x-appwrite-cache"), None, "{transaction}: a transaction list is not cached");
    }

    let missing = stack.get(&format!("{BOOKS}?transactionId=nope"), &keyed).await;
    assert_eq!((missing.status, missing.kind()), (404, "transaction_not_found"), "{}", missing.raw);
    let staged = stack.get(&format!("{BOOKS}?transactionId=here"), &keyed).await;
    assert_eq!((staged.status, staged.kind()), (405, "general_not_implemented"), "{}", staged.raw);
    assert_eq!(staged.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("transaction"));

    // An aggregation or `groupBy` within a transaction stays on PHP even when nothing is staged.
    for query in [Query::sum("pages", "pages"), Query::group_by(["available"])] {
        let query = urlencode(&query.to_json().unwrap());
        let target = format!("{BOOKS}?transactionId=empty&queries[]={query}");
        let answer = stack.get(&target, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{target}: {}", answer.raw);
        assert_eq!(
            answer.headers.get("x-appwrite-unported-reason").map(String::as_str),
            Some("transaction"),
            "{target}"
        );
    }
    remove_databases("tx-lists");
}

/// `b3`, a third stored book after `b1` (Dune, 412 pages) and `b2` (Emma, 474 pages).
async fn persuasion(stack: &Stack) {
    let fields = [("title", Value::from("Persuasion")), ("pages", Value::Int(249)), ("price", Value::Float(7.0))];
    stack.seeded.db.create_document(&stack.seeded.books, document("b3", &[], &fields)).await.unwrap();
}

/// `BOOKS` within `transaction`, with `queries` (each a query's JSON).
fn listing(transaction: &str, queries: &[&str]) -> String {
    let mut target = format!("{BOOKS}?transactionId={transaction}");
    for query in queries {
        target.push_str(&format!("&queries[]={}", urlencode(query)));
    }
    target
}

/// The IDs of a list's rows, in order, and its total.
fn ids(listed: &Answer) -> (Vec<String>, i64) {
    let documents = listed.body["documents"].as_array().unwrap_or_else(|| panic!("{}", listed.raw));
    let ids = documents.iter().map(|d| d["$id"].as_str().unwrap().to_owned()).collect();
    (ids, listed.body["total"].as_i64().unwrap())
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// `listPlainDocuments()` (`TransactionState.php:308-379`) and `countDocuments()` (`:235-262`)
/// over a transaction staging a create (`n1`, 7 pages), an update and an increment of `b1`
/// (Dune Messiah, 412 + 100 pages) and a delete of `b2`; `b3` (Persuasion, 249) is stored only.
/// Staged state order (`replay()`): `n1` (pending 0), `b1` (merged), `b2` (deleted).
#[utopia_async::test]
async fn lists_lay_the_staged_rows_over_the_stored_ones() {
    let stack = serving("tx-staged-lists").await;
    persuasion(&stack).await;
    stage(
        &stack,
        "t1",
        "pending",
        &["user:u1"],
        &[
            ("create", Some("n1"), json!({"$id": "n1", "title": "Staged", "pages": 7})),
            ("update", Some("b1"), json!({"title": "Dune Messiah"})),
            ("increment", Some("b1"), json!({"attribute": "pages", "value": 100})),
            ("delete", Some("b2"), json!({})),
        ],
    )
    .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let selected = r#"{"method":"equal","attribute":"$id","values":["b1","n1","b2"]}"#;
    let cases: [(&[&str], &[&str], i64); 14] = [
        // No order: `orders()` (`:442-459`) adds `$sequence` ascending; `sortKey()` (`:523-538`)
        // puts the pending `n1` ([2, 0, 0]) after every stored row ([1, sequence, 0]). Total
        // (`:259`): 3 counted - 2 stored staged rows (b1, b2) + 2 matching (n1, b1) = 3.
        (&[], &["b1", "b3", "n1"], 3),
        // A stored update and pending create survive the ID filter. The staged delete does not.
        (&[selected], &["b1", "n1"], 2),
        // Apply the window after replay. Even an empty page retains the filtered total.
        (&[selected, r#"{"method":"offset","values":[1]}"#, r#"{"method":"limit","values":[1]}"#], &["n1"], 2),
        (&[selected, r#"{"method":"offset","values":[2]}"#], &[], 2),
        (&[r#"{"method":"equal","attribute":"$id","values":["b2"]}"#], &[], 0),
        (&[r#"{"method":"notEqual","attribute":"$id","values":["b1"]}"#], &["b3", "n1"], 2),
        (&[r#"{"method":"notEqual","attribute":"$id","values":["n1"]}"#], &["b1", "b3"], 2),
        // By pages: n1 7, b3 249, b1 412 + 100.
        (&[r#"{"method":"orderAsc","attribute":"pages"}"#], &["n1", "b3", "b1"], 3),
        // `array_slice($rows, 1, 1)` (`:374`) of the same order; the total ignores the window.
        (
            &[
                r#"{"method":"orderAsc","attribute":"pages"}"#,
                r#"{"method":"limit","values":[1]}"#,
                r#"{"method":"offset","values":[1]}"#,
            ],
            &["b3"],
            3,
        ),
        // `pages > 300`: n1 (pending) fails in memory; b1's increment touches `pages`
        // (`:428-432`), so 512 > 300 matches in memory. Stored: b1 and b2 count and match:
        // 2 - 2 + 1 = 1.
        (&[r#"{"method":"greaterThan","attribute":"pages","values":[300]}"#], &["b1"], 1),
        // A pending and a stored row sit exactly on the two inclusive endpoints.
        (&[r#"{"method":"between","attribute":"pages","values":[7,249]}"#], &["b3", "n1"], 2),
        (&[r#"{"method":"notBetween","attribute":"pages","values":[7,249]}"#], &["b1"], 1),
        // `title == "Dune"`: b1's staged title touches the filter and no longer matches:
        // 1 counted (b1) - 1 stored match (b1) + 0 = 0.
        (&[r#"{"method":"equal","attribute":"title","values":["Dune"]}"#], &[], 0),
        // `pages < 300`, by pages descending: b3 249 (stored), n1 7 (pending); b1's 512 fails.
        // 1 counted (b3) - 0 stored staged matches + 1 (n1) = 2.
        (
            &[
                r#"{"method":"lessThan","attribute":"pages","values":[300]}"#,
                r#"{"method":"orderDesc","attribute":"pages"}"#,
            ],
            &["b3", "n1"],
            2,
        ),
    ];
    for (queries, expected, total) in cases {
        let listed = stack.get(&listing("t1", queries), &keyed).await;
        assert_eq!(listed.status, 200, "{queries:?}: {}", listed.raw);
        assert_eq!(ids(&listed), (owned(expected), total), "{queries:?}: {}", listed.raw);
    }

    // The rows read as staged: `merge()` (`:200-209`) for b1, `increment()` for n1, each
    // stamped (`stampTransactionRead()`).
    let listed = stack.get(&listing("t1", &[]), &keyed).await;
    let documents = listed.body["documents"].as_array().unwrap();
    assert_eq!((documents[0]["title"].clone(), documents[0]["pages"].clone()), (json!("Dune Messiah"), json!(512)));
    assert_eq!(documents[0]["price"], 9.5);
    assert_eq!((documents[2]["title"].clone(), documents[2]["pages"].clone()), (json!("Staged"), json!(7)));
    assert_eq!(
        (documents[2]["$databaseId"].clone(), documents[2]["$collectionId"].clone()),
        (json!("legacy"), json!("books"))
    );

    // `total=false` reads no count (`XList.php`: `$includeTotal ? ... : 0`).
    let untotalled = stack.get(&format!("{}&total=false", listing("t1", &[])), &keyed).await;
    assert_eq!(ids(&untotalled), (owned(&["b1", "b3", "n1"]), 0), "{}", untotalled.raw);

    // Ada may read the transaction and sees the staged rows; Bob may not, and reads the stored
    // ones (`getTransactionState()`, `:677-683`).
    let ada = stack.get(&listing("t1", &[]), &[ADA]).await;
    assert_eq!(ids(&ada), (owned(&["b1", "b3", "n1"]), 3), "{}", ada.raw);
    let bob = stack.get(&listing("t1", &[]), &[BOB]).await;
    assert_eq!(ids(&bob), (owned(&["b1", "b2", "b3"]), 3), "{}", bob.raw);
    // The same filter selects a pending create for the owner and the stored row
    // hidden by the pending delete for another reader.
    let filter = Query::equal("$id", ["n1", "b2"]).to_json().unwrap();
    let target = listing("t1", &[&filter]);
    for (reader, expected) in [(ADA, "n1"), (BOB, "b2")] {
        let listed = stack.get(&target, &[reader]).await;
        assert_eq!(ids(&listed), (owned(&[expected]), 1), "{}", listed.raw);
    }
    remove_databases("tx-staged-lists");
}

/// Bulk staging through a list (`replay()`'s `bulkCreate` and `bulkUpsert` cases): a bulk
/// create stages `k1` (3 pages) and `k2` (600); a bulk upsert then sets `b1` over its stored
/// row (900 pages, merged), `k2` over its staged create (5 pages) and creates `u1` (50). Staged
/// state order: `k1`, `k2` (pending 0, 1), `b1` (stored), `u1` (pending 2).
#[utopia_async::test]
async fn lists_lay_bulk_staged_rows_over_the_stored_ones() {
    let stack = serving("tx-bulk-lists").await;
    persuasion(&stack).await;
    stage(
        &stack,
        "t1",
        "pending",
        &[],
        &[
            (
                "bulkCreate",
                None,
                json!([{"$id": "k1", "title": "K1", "pages": 3}, {"$id": "k2", "title": "K2", "pages": 600}]),
            ),
            (
                "bulkUpsert",
                None,
                json!([
                    {"$id": "b1", "pages": 900},
                    {"$id": "k2", "pages": 5},
                    {"$id": "u1", "title": "U1", "pages": 50}
                ]),
            ),
        ],
    )
    .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let cases: [(&[&str], &[&str], i64); 4] = [
        // Stored rows by `$sequence`, then the pending ones in staged order. Total: 3 counted -
        // 1 stored staged row (b1) + 4 matching (k1, k2, b1, u1) = 6.
        (&[], &["b1", "b2", "b3", "k1", "k2", "u1"], 6),
        // By pages: k1 3, k2 5 (upserted over 600), u1 50, b3 249, b2 474, b1 900 (upserted).
        (&[r#"{"method":"orderAsc","attribute":"pages"}"#], &["k1", "k2", "u1", "b3", "b2", "b1"], 6),
        // `pages > 300`: k2's 600 no longer holds; b1 (900) and b2 (474). 2 counted - 1 + 1 = 2.
        (&[r#"{"method":"greaterThan","attribute":"pages","values":[300]}"#], &["b1", "b2"], 2),
        // A page of the same order: the total ignores the window.
        (
            &[
                r#"{"method":"orderAsc","attribute":"pages"}"#,
                r#"{"method":"limit","values":[2]}"#,
                r#"{"method":"offset","values":[1]}"#,
            ],
            &["k2", "u1"],
            6,
        ),
    ];
    for (queries, expected, total) in cases {
        let listed = stack.get(&listing("t1", queries), &keyed).await;
        assert_eq!(listed.status, 200, "{queries:?}: {}", listed.raw);
        assert_eq!(ids(&listed), (owned(expected), total), "{queries:?}: {}", listed.raw);
    }
    // b1 merges: the upsert's pages over its stored title and price.
    let listed = stack.get(&listing("t1", &[]), &keyed).await;
    let b1 = &listed.body["documents"][0];
    assert_eq!(
        (b1["title"].clone(), b1["pages"].clone(), b1["price"].clone()),
        (json!("Dune"), json!(900), json!(9.5))
    );
    assert_eq!(listed.body["documents"][4]["title"], "K2", "{}", listed.raw);
    let by_id = |ids: &[&str]| json!({"method":"equal","attribute":"$id","values":ids}).to_string();
    stage(
        &stack,
        "filtered",
        "pending",
        &[],
        &[
            ("bulkCreate", None, json!([{"$id":"k1","title":"K1"},{"$id":"k2","title":"K2"}])),
            ("bulkUpdate", None, json!({"queries":[by_id(&["k1","k2","b1"])],"data":{"title":"Edited"}})),
            ("bulkDelete", None, json!({"queries":[by_id(&["k2"])]})),
        ],
    )
    .await;
    let listed = stack.get(&listing("filtered", &[]), &keyed).await;
    assert_eq!(ids(&listed), (owned(&["b1", "b2", "b3", "k1"]), 4), "{}", listed.raw);
    assert_eq!(listed.body["documents"][0]["title"], "Dune");
    assert_eq!(listed.body["documents"][3]["title"], "Edited");
    let edited = stack.get(&format!("{BOOKS}/k1?transactionId=filtered"), &keyed).await;
    assert_eq!(edited.body["title"], "Edited", "{}", edited.raw);
    let deleted = stack.get(&format!("{BOOKS}/k2?transactionId=filtered"), &keyed).await;
    assert_eq!(deleted.status, 404, "{}", deleted.raw);
    // The pending row has no page count. Neither range predicate matches it.
    for method in ["between", "notBetween"] {
        let filter = json!({"method":method,"attribute":"pages","values":[7,249]}).to_string();
        let listed = stack.get(&listing("filtered", &[&filter]), &keyed).await;
        assert_eq!(listed.status, 200, "{}", listed.raw);
        assert!(!ids(&listed).0.iter().any(|id| id == "k1"), "{}", listed.raw);
    }
    let exclude = Query::not_equal("$id", "k2").to_json().unwrap();
    let minimum = Query::greater_than_equal("pages", 2).to_json().unwrap();
    let maximum = Query::less_than("pages", 3).to_json().unwrap();
    let edited = Query::equal("title", ["Edited"]).to_json().unwrap();
    stage(
        &stack,
        "scalar",
        "pending",
        &[],
        &[
            // Both k1 and k2 become Edited. Only the ID exclusion protects k2.
            (
                "bulkCreate",
                None,
                json!([
                    {"$id":"k1","title":"K1","pages":2},
                    {"$id":"k2","title":"K2","pages":2},
                    {"$id":"k3","title":"K3","pages":3}
                ]),
            ),
            ("bulkUpdate", None, json!({"queries":[minimum,maximum],"data":{"title":"Edited"}})),
            ("bulkDelete", None, json!({"queries":[edited,exclude]})),
        ],
    )
    .await;
    let listed = stack.get(&listing("scalar", &[]), &keyed).await;
    assert_eq!(ids(&listed), (owned(&["b1", "b2", "b3", "k2", "k3"]), 5), "{}", listed.raw);
    let kept = stack.get(&format!("{BOOKS}/k2?transactionId=scalar"), &keyed).await;
    assert_eq!(kept.body["title"], "Edited");
    let outside = stack.get(&format!("{BOOKS}/k3?transactionId=scalar"), &keyed).await;
    assert_eq!(outside.body["title"], "K3");
    let deleted = stack.get(&format!("{BOOKS}/k1?transactionId=scalar"), &keyed).await;
    assert_eq!(deleted.status, 404, "{}", deleted.raw);
    remove_databases("tx-bulk-lists");
}

/// `resolveStaged()` reads the stored copies of the staged rows in batches of as many IDs as a
/// query takes: a list over more staged rows than that is served, its total counting them all.
#[utopia_async::test]
async fn lists_over_more_staged_rows_than_a_query_takes() {
    let stack = serving("tx-many").await;
    let rows: Vec<serde_json::Value> =
        (0..5001).map(|i| json!({"$id": format!("m{i}"), "title": "M", "pages": i})).collect();
    let selected = Query::equal("$id", ["m0", "m4999", "m5000"]).to_json().unwrap();
    stage(
        &stack,
        "t1",
        "pending",
        &[],
        &[
            ("bulkCreate", None, serde_json::Value::Array(rows)),
            ("bulkUpdate", None, json!({"queries":[selected],"data":{"title":"Selected"}})),
        ],
    )
    .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let listed = stack.get(&listing("t1", &[r#"{"method":"limit","values":[2]}"#]), &keyed).await;
    assert_eq!((listed.status, listed.body["total"].clone()), (200, json!(5003)), "{}", listed.raw);
    let filter = Query::equal("title", ["Selected", "Also selected"]).to_json().unwrap();
    let listed = stack.get(&listing("t1", &[&filter]), &keyed).await;
    assert_eq!(ids(&listed), (owned(&["m0", "m4999", "m5000"]), 3), "{}", listed.raw);
    remove_databases("tx-many");
}

/// `sortKey()` (`TransactionState.php:523-538`): a staged create without `$createdAt` takes
/// `[2, 0, pending]`, after every stored row ascending and before them descending, staged rows
/// in the order the transaction stages them; the `$sequence` tie break follows a leading
/// `$createdAt` order's direction (`orders()`, `:453-456`).
#[utopia_async::test]
async fn staged_creates_sort_as_pending() {
    let stack = serving("tx-pending").await;
    persuasion(&stack).await;
    stage(
        &stack,
        "t1",
        "pending",
        &[],
        &[
            ("create", Some("n1"), json!({"$id": "n1", "title": "A"})),
            ("create", Some("n2"), json!({"$id": "n2", "title": "B"})),
            ("update", Some("b1"), json!({"title": "C"})),
        ],
    )
    .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for (query, expected) in [
        (r#"{"method":"orderAsc","attribute":"$createdAt"}"#, ["b1", "b2", "b3", "n1", "n2"]),
        (r#"{"method":"orderDesc","attribute":"$createdAt"}"#, ["n2", "n1", "b3", "b2", "b1"]),
        (r#"{"method":"orderDesc","attribute":"$sequence"}"#, ["n2", "n1", "b3", "b2", "b1"]),
        // By title: A, B, C (b1, staged), Emma, Persuasion, byte by byte.
        (r#"{"method":"orderAsc","attribute":"title"}"#, ["n1", "n2", "b1", "b2", "b3"]),
    ] {
        let listed = stack.get(&listing("t1", &[query]), &keyed).await;
        assert_eq!(listed.status, 200, "{query}: {}", listed.raw);
        assert_eq!(ids(&listed), (owned(&expected), 5), "{query}: {}", listed.raw);
    }
    remove_databases("tx-pending");
}

/// `listPlainDocuments()` (`TransactionState.php:316-318`) refuses an offset and limit past
/// `APP_LIMIT_COUNT` over staged rows, an `Exception\Query` `XList.php` answers as
/// `general_query_invalid` with its message.
#[utopia_async::test]
async fn deep_pages_over_staged_rows_are_refused() {
    let stack = serving("tx-deep").await;
    stage(&stack, "t1", "pending", &[], &[("update", Some("b1"), json!({"title": "Staged"}))]).await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let target = listing("t1", &[r#"{"method":"limit","values":[100]}"#, r#"{"method":"offset","values":[4901]}"#]);
    let deep = stack.get(&target, &keyed).await;
    assert_eq!((deep.status, deep.kind()), (400, "general_query_invalid"), "{}", deep.raw);
    assert_eq!(
        deep.body["message"],
        "Offset and limit together cannot exceed 5000 when reading a transaction's uncommitted changes. Use cursor pagination instead."
    );
    // At the bound it reads.
    let target = listing("t1", &[r#"{"method":"limit","values":[100]}"#, r#"{"method":"offset","values":[4900]}"#]);
    let bound = stack.get(&target, &keyed).await;
    assert_eq!(ids(&bound), (Vec::new(), 2), "{}", bound.raw);
    remove_databases("tx-deep");
}

/// Lists over staged rows Rust does not serve go to PHP: a cursor, a select, a random order,
/// filters it does not evaluate in memory as `documentMatchesFilters()` does (datetimes, arrays,
/// text matching), orders by an array, two numeric strings to order (PHP compares them as
/// numbers and other strings byte by byte), and the operations `replay()` leaves to PHP.
#[utopia_async::test]
async fn unported_lists_over_staged_rows_go_to_php() {
    let stack = serving("tx-staged-unported").await;
    stage(&stack, "t1", "pending", &[], &[("update", Some("b1"), json!({"title": "Staged"}))]).await;
    stage(
        &stack,
        "numbers",
        "pending",
        &[],
        &[
            ("create", Some("n1"), json!({"$id": "n1", "title": "10"})),
            ("create", Some("n2"), json!({"$id": "n2", "title": "9"})),
        ],
    )
    .await;
    stage(
        &stack,
        "bulk",
        "pending",
        &[],
        &[("bulkUpdate", None, json!({"queries": [title_prefix()], "data": {"title": "x"}}))],
    )
    .await;
    stage(
        &stack,
        "gone",
        "pending",
        &[],
        &[("delete", Some("b1"), json!({})), ("update", Some("b1"), json!({"title": "x"}))],
    )
    .await;
    stage(&stack, "text", "pending", &[], &[("increment", Some("b1"), json!({"attribute": "title", "value": 1}))])
        .await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for target in [
        listing("t1", &[r#"{"method":"cursorAfter","values":["b2"]}"#]),
        listing("t1", &[r#"{"method":"select","values":["title"]}"#]),
        listing("t1", &[r#"{"method":"orderRandom"}"#]),
        listing("t1", &[r#"{"method":"equal","attribute":"released","values":["1965-08-01T00:00:00.000+00:00"]}"#]),
        listing("t1", &[r#"{"method":"contains","attribute":"tags","values":["novel"]}"#]),
        listing("t1", &[r#"{"method":"startsWith","attribute":"title","values":["D"]}"#]),
        listing("t1", &[r#"{"method":"orderAsc","attribute":"tags"}"#]),
        listing("numbers", &[r#"{"method":"orderAsc","attribute":"title"}"#]),
        listing("bulk", &[]),
        listing("gone", &[]),
        listing("text", &[]),
    ] {
        let answer = stack.get(&target, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{target}: {}", answer.raw);
        assert_eq!(
            answer.headers.get("x-appwrite-unported-reason").map(String::as_str),
            Some("transaction"),
            "{target}"
        );
    }
    // The same numeric titles are served when nothing orders by them.
    let listed = stack.get(&listing("numbers", &[]), &keyed).await;
    assert_eq!(ids(&listed), (owned(&["b1", "b2", "n1", "n2"]), 4), "{}", listed.raw);
    remove_databases("tx-staged-unported");
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

/// The same staged list through TablesDB: `GET /v1/tablesdb/.../rows` answers `rows`, each
/// stamped with `$tableId` and `$databaseId` (`stampTransactionRead()`), never `$collectionId`.
#[utopia_async::test]
async fn staged_lists_through_tablesdb_answer_rows() {
    let stack = support::stack_with_cache("tx-staged-rows", Arc::new(support::Hashes::default())).await;
    transaction_collections(&stack.seeded.db).await;
    // `people`'s table is `database_<tables>_collection_<people>`.
    let table = stack.seeded.people.clone();
    let mut parts = table.split('_');
    let (database, collection) = (parts.nth(1).unwrap().to_owned(), parts.nth(1).unwrap().to_owned());
    let operations =
        [("update", Some("r1"), json!({"name": "Grace"})), ("create", Some("r2"), json!({"$id": "r2", "name": "Lin"}))];
    stage_in(&stack, &database, &collection, "rows", "pending", &[], &operations).await;
    let key = key(&["rows.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let path = "/v1/tablesdb/tables/tables/people/rows";
    let query = r#"{"method":"orderAsc","attribute":"name"}"#;
    let ordered = format!("{path}?queries[]={}", urlencode(query));
    let plain = format!("{ordered}&ttl=60");
    let warm = stack.get(&plain, &keyed).await;
    assert_eq!(warm.status, 200);
    assert_eq!(warm.headers["x-appwrite-cache"], "miss");
    assert_eq!(warm.body["total"], 1);

    let baseline = stack.get(&format!("{ordered}&transactionId=rows"), &keyed).await;
    assert_eq!(baseline.status, 200);
    let listed = stack.get(&format!("{plain}&transactionId=rows"), &keyed).await;
    assert_eq!(listed.body, baseline.body);
    assert!(!listed.headers.contains_key("x-appwrite-cache"));
    assert_eq!(listed.status, 200, "{}", listed.raw);
    assert_eq!(listed.body["total"], 2, "{}", listed.raw);
    assert!(listed.body.get("documents").is_none(), "{}", listed.raw);
    let rows = listed.body["rows"].as_array().unwrap_or_else(|| panic!("{}", listed.raw));
    let read: Vec<_> = rows.iter().map(|row| (row["$id"].clone(), row["name"].clone())).collect();
    assert_eq!(read, [(json!("r1"), json!("Grace")), (json!("r2"), json!("Lin"))], "{}", listed.raw);
    for row in rows {
        assert_eq!((&row["$tableId"], &row["$databaseId"]), (&json!("people"), &json!("tables")), "{}", listed.raw);
        assert!(row.get("$collectionId").is_none(), "{}", listed.raw);
    }
    let body = json!({"ttl": 60, "transactionId": "rows", "queries": [query]});
    let posted = send_json(&stack.platform, "POST", &format!("{path}/query"), &keyed, Some(&body)).await;
    assert_eq!(posted.status, 200);
    assert!(!posted.headers.contains_key("x-appwrite-cache"));
    assert_eq!(posted.body, listed.body);

    let outside = stack.get(&plain, &keyed).await;
    assert_eq!(outside.headers["x-appwrite-cache"], "hit");
    assert_eq!(outside.body, warm.body);
    remove_databases("tx-staged-rows");
}

const TRANSACTIONS: [&str; 2] = ["/v1/databases/transactions", "/v1/tablesdb/transactions"];

/// `Transactions/Create.php`: a key's transaction, of either API, is answered with the model's
/// attributes alone and expires `ttl` seconds after it was made; `ttl` is 60 to 3600.
#[utopia_async::test]
async fn a_key_creates_reads_and_deletes_a_transaction() {
    let stack = serving("tx-lifecycle").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for (path, kind) in TRANSACTIONS.into_iter().zip(["legacy", "tablesdb"]) {
        let invalid = stack.get(&format!("{path}/_invalid"), &keyed).await;
        assert_eq!((invalid.status, invalid.kind()), (400, "general_argument_invalid"));
        for (body, ttl) in [(json!({}), 300), (json!({"ttl": 900}), 900), (json!({"ttl": "60"}), 60)] {
            let created = send_json(&stack.platform, "POST", path, &keyed, Some(&body)).await;
            assert_eq!(created.status, 201, "{path} {body}: {}", created.raw);
            let names: Vec<&String> = created.body.as_object().unwrap().keys().collect();
            assert_eq!(names.len(), 6, "{}", created.raw);
            assert!(created.raw.starts_with(r#"{"$id":""#), "{}", created.raw);
            assert_eq!(
                (created.body["status"].clone(), created.body["operations"].clone()),
                (json!("pending"), json!(0))
            );
            let at = |name: &str| {
                let text = created.body[name].as_str().unwrap();
                assert!(text.ends_with("+00:00"), "{name}: {text}");
                utopia_database::datetime::Timestamp::parse(text).unwrap().unix()
            };
            assert!((ttl - 1..=ttl + 1).contains(&(at("expiresAt") - at("$createdAt"))), "{}", created.raw);

            let id = created.body["$id"].as_str().unwrap();
            let db = &stack.seeded.db;
            let stored = db.authorization().skip(db.get_document("transactions", id, Vec::new(), false)).await.unwrap();
            assert_eq!(stored.get("type"), Some(&Value::from(kind)));
            assert!(stored.permissions().unwrap().is_empty());

            // Each API serves the other's transactions.
            for path in TRANSACTIONS {
                let read = stack.get(&format!("{path}/{id}"), &keyed).await;
                assert_eq!((read.status, &read.raw), (200, &created.raw));
            }
        }
        for ttl in [59, 3601] {
            let refused = send_json(&stack.platform, "POST", path, &keyed, Some(&json!({"ttl": ttl}))).await;
            assert_eq!((refused.status, refused.kind()), (400, "general_argument_invalid"), "{}", refused.raw);
        }
    }
    remove_databases("tx-lifecycle");
}

/// `Transactions/Delete.php`: the transaction is gone and the deletes worker is told its
/// `$sequence`, by which it finds what it staged. One that is missing, or of another product, is
/// not found.
#[utopia_async::test]
async fn a_deleted_transaction_is_queued_for_the_worker() {
    let stack = serving("tx-delete").await;
    let db = &stack.seeded.db;
    stage(&stack, "t1", "pending", &[], &[("delete", Some("b1"), json!({}))]).await;
    let fields = [("status", Value::from("pending")), ("type", Value::from("documentsdb"))];
    db.create_document("transactions", document("docs", &[], &fields)).await.unwrap();
    let stored = db.get_document("transactions", "t1", Vec::new(), false).await.unwrap();
    let sequence = utopia_database::value::to_text(stored.sequence().unwrap());

    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    db.create_document("transactions", document("old", &[], &[("status", Value::from("pending"))])).await.unwrap();
    // Both APIs include old transactions without a type and exclude DocumentsDB from the count and page.
    for path in TRANSACTIONS {
        let list = stack.get(path, &keyed).await;
        assert_eq!(list.status, 200);
        assert_eq!(list.body["total"], 2);
        let ids: Vec<_> =
            list.body["transactions"].as_array().unwrap().iter().map(|doc| doc["$id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["t1", "old"]);

        // Pagination does not change the count, and the internal type filter is not a public input.
        let offset = urlencode(r#"{"method":"offset","values":[2]}"#);
        let empty = stack.get(&format!("{path}?queries[]={offset}"), &keyed).await;
        assert_eq!(empty.status, 200);
        assert_eq!(empty.body["total"], 2);
        assert_eq!(empty.body["transactions"], json!([]));
        let internal = urlencode(r#"{"method":"equal","attribute":"type","values":["legacy"]}"#);
        let refused = stack.get(&format!("{path}?queries[]={internal}"), &keyed).await;
        assert_eq!((refused.status, refused.kind()), (400, "general_argument_invalid"));

        // A legacy transaction can anchor a page. An excluded product cannot, even for a key.
        let before = |id: &str| {
            let query = json!({"method": "cursorBefore", "values": [id]});
            format!("{path}?queries[]={}&total=false", urlencode(&query.to_string()))
        };
        let page = stack.get(&before("old"), &keyed).await;
        assert_eq!(page.status, 200);
        assert_eq!(page.body["total"], 0);
        assert_eq!(page.body["transactions"].as_array().unwrap().len(), 1);
        assert_eq!(page.body["transactions"][0]["$id"], "t1");
        let excluded = stack.get(&before("docs"), &keyed).await;
        assert_eq!((excluded.status, excluded.kind()), (400, "general_cursor_not_found"));
    }
    let deleted = send_json(&stack.platform, "DELETE", &format!("{}/t1", TRANSACTIONS[1]), &keyed, None).await;
    assert_eq!((deleted.status, deleted.raw.as_str()), (204, ""));
    support::settle().await;
    let queued = messages(&stack.sent, "LPUSH", "utopia-queue.queue.v1-deletes");
    let [message] = &queued[..] else { panic!("{queued:?}") };
    let payload = &message["payload"];
    assert_eq!((payload["type"].clone(), payload["project"]["$id"].clone()), (json!("document"), json!("p1")));
    let document = &payload["document"];
    assert_eq!(
        (document["$id"].clone(), document["$collection"].clone(), document["$sequence"].clone()),
        (json!("t1"), json!("transactions"), json!(sequence))
    );

    for id in ["t1", "docs", "nope"] {
        for path in TRANSACTIONS {
            for method in ["GET", "DELETE"] {
                let missing = send_json(&stack.platform, method, &format!("{path}/{id}"), &keyed, None).await;
                assert_eq!(
                    (missing.status, missing.kind()),
                    (404, "transaction_not_found"),
                    "{method} {path}/{id}: {}",
                    missing.raw
                );
            }
        }
    }
    remove_databases("tx-delete");
}

/// `Create.php`'s permissions: the user who made a transaction reads and deletes it, and it is
/// missing for anyone else.
#[utopia_async::test]
async fn a_transaction_belongs_to_the_user_who_made_it() {
    let stack = serving("tx-owner").await;
    let path = TRANSACTIONS[0];
    let created = send_json(&stack.platform, "POST", path, &[ADA], Some(&json!({}))).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let target = format!("{path}/{}", created.body["$id"].as_str().unwrap());
    for method in ["GET", "DELETE"] {
        let refused = send_json(&stack.platform, method, &target, &[BOB], None).await;
        assert_eq!((refused.status, refused.kind()), (404, "transaction_not_found"), "{method}: {}", refused.raw);
    }
    assert_eq!(stack.get(&target, &[ADA]).await.status, 200);
    assert_eq!(send_json(&stack.platform, "DELETE", &target, &[ADA], None).await.status, 204);
    assert_eq!(stack.get(&target, &[ADA]).await.status, 404);
    remove_databases("tx-owner");
}

/// `write` as `headers`' caller.
async fn write(stack: &Stack, method: &str, target: &str, headers: &[(&str, &str)], body: serde_json::Value) -> Answer {
    send_json(&stack.platform, method, target, headers, Some(&body)).await
}

/// The operations counted on transaction `id`, and how many are staged in it.
async fn staged(stack: &Stack, id: &str) -> (i64, usize) {
    let db = &stack.seeded.db;
    let transaction = db.get_document("transactions", id, Vec::new(), true).await.unwrap();
    let sequence = utopia_database::value::to_text(transaction.sequence().unwrap());
    let queries = vec![Query::equal("transactionInternalId", [sequence.as_str()])];
    let logs = db.find("transactionLogs", queries, utopia_database::PermissionType::Read).await.unwrap();
    let Some(Value::Int(operations)) = transaction.get("operations") else { panic!("{transaction:?}") };
    (*operations, logs.len())
}

#[utopia_async::test]
async fn unavailable_databases_hand_off_the_entire_batch_before_metering() {
    use appwrite_core::platform::{BoxFuture, Context, Hooks};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Opens(Mutex<Vec<String>>);

    impl Hooks for Opens {
        fn databases_db<'a>(
            &'a self,
            _: &'a mut Context,
            database: &'a utopia_database::Document,
        ) -> BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
            self.0.lock().unwrap().push(database.id().to_owned());
            Box::pin(async { Ok(None) })
        }
    }

    let test = "tx-stage-handoff";
    let pools = support::pools(test).await;
    let seeded = support::seed(&pools).await;
    let mut enabled = utopia_database::Document::default();
    enabled.put("services", Value::from("{}"));
    seeded.platform.update_document("projects", "p1", enabled).await.unwrap();
    transaction_collections(&seeded.db).await;
    let commands = support::Commands::default();
    let sent = support::Arguments::default();
    let redis = support::recording_redis(commands.clone(), sent.clone());
    let cache = Arc::new(support::CountingCache::default());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let php = support::fake_php(requests.clone());
    let opens = Arc::new(Opens::default());
    let platform = support::platform_configured(&pools, cache.clone(), redis, None, "cloud", opens.clone(), |config| {
        config.fallback = Some(php);
        config.abuse = true;
    })
    .await
    .module(&appwrite_databases::Databases);
    let stack = Stack { platform, seeded, sent };
    stage(&stack, "t1", "pending", &["user:u1"], &[]).await;
    let files =
        || ["console", "database_db_main"].map(|name| std::fs::read(support::database_file(test, name)).unwrap());
    let before = files();
    let key = key(&["documents.write", "rows.write"]);
    for (base, group, resource) in
        [(TRANSACTIONS[0], "collectionId", "documentId"), (TRANSACTIONS[1], "tableId", "rowId")]
    {
        let path = format!("{base}/t1/operations");
        let delete = |db: &str| json!({"action":"delete", "databaseId":db, group:"books", resource:"b1"});
        let local = json!({
            "action":"create", "databaseId":"legacy", group:"books", resource:"unique()", "data":{"title":"First"}
        });
        for body in [json!({"operations":[delete("remote")]}), json!({"operations":[local, delete("remote")]})] {
            let answer = send_json(&stack.platform, "POST", &path, &[ADA], Some(&body)).await;
            assert_eq!(answer.body, json!({"php":true}), "{path}: {}", answer.raw);
            let request = requests.lock().unwrap().pop().unwrap();
            assert!(request.starts_with(&format!("POST {path} HTTP/1.1\r\n")));
            assert!(request.ends_with(&format!("\r\n\r\n{body}")));
            let marked = [("x-appwrite-key", key.as_str()), ("x-appwrite-fallback", "1")];
            let refused = send_json(&stack.platform, "POST", &path, &marked, Some(&body)).await;
            assert_eq!(refused.headers["x-appwrite-unported-reason"], "dedicatedDatabase");
        }
    }
    support::settle().await;
    assert!(requests.lock().unwrap().is_empty());
    assert_eq!(support::effects(&commands), Vec::<String>::new());
    assert!(files() == before, "SQLite changed");
    assert!(cache.take_purged().is_empty());
    assert_eq!(staged(&stack, "t1").await, (0, 0));

    opens.0.lock().unwrap().clear();
    let path = format!("{}/t1/operations", TRANSACTIONS[0]);
    // A caller may not probe databases through an unreadable transaction or an invalid batch.
    let remote = json!({"action":"delete","databaseId":"remote","collectionId":"books","documentId":"b1"});
    let denied = write(&stack, "POST", &path, &[BOB], json!({"operations":[remote]})).await;
    assert_eq!((denied.status, denied.kind()), (404, "transaction_not_found"), "{}", denied.raw);
    let invalid = write(&stack, "POST", &path, &[ADA], json!({"operations":[remote,{}]})).await;
    assert_eq!(invalid.status, 400, "{}", invalid.raw);
    assert!(opens.0.lock().unwrap().is_empty());
    assert!(requests.lock().unwrap().is_empty());

    let body = json!({"operations":[
        {"action":"delete","databaseId":"legacy","collectionId":"books","documentId":"b1"},
        {"action":"delete","databaseId":"legacy","collectionId":"books","documentId":"b2"}
    ]});
    let answer = write(&stack, "POST", &path, &[("x-appwrite-key", &key)], body).await;
    assert_eq!(answer.status, 201, "{}", answer.raw);
    assert_eq!(*opens.0.lock().unwrap(), ["legacy"]);
    assert_eq!(staged(&stack, "t1").await, (2, 2));
    remove_databases(test);
}

/// `Documents/{Create,Update,Delete}.php` with a `transactionId`: each write is answered as made,
/// counted and read back within the transaction, changes no stored document and sends no event.
#[utopia_async::test]
async fn a_key_stages_the_single_writes() {
    let stack = serving("tx-stage-writes").await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    let body = json!({"documentId": "n1", "data": {"title": "Staged", "pages": 7}, "transactionId": "t1"});
    let created = write(&stack, "POST", BOOKS, &keyed, body).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    assert!(
        created.raw.starts_with(r#"{"$id":"n1","$collectionId":"books","$databaseId":"legacy","title":"Staged""#),
        "{}",
        created.raw
    );
    let body = json!({"data": {"pages": 8}, "permissions": ["write(\"any\")"], "transactionId": "t1"});
    let updated = write(&stack, "PATCH", &format!("{BOOKS}/n1"), &keyed, body).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    assert_eq!((&updated.body["title"], &updated.body["pages"]), (&json!("Staged"), &json!(8)), "{}", updated.raw);
    assert_eq!(updated.body["$permissions"], json!(["update(\"any\")", "delete(\"any\")"]), "{}", updated.raw);
    let body = json!({"data": {"title": "Dune Messiah"}, "transactionId": "t1"});
    let stored = write(&stack, "PATCH", &format!("{BOOKS}/b1"), &keyed, body).await;
    assert_eq!((&stored.body["title"], &stored.body["pages"]), (&json!("Dune Messiah"), &json!(412)), "{}", stored.raw);
    let deleted = write(&stack, "DELETE", &format!("{BOOKS}/b2"), &keyed, json!({"transactionId": "t1"})).await;
    assert_eq!((deleted.status, deleted.raw.as_str()), (204, ""));
    let again = write(&stack, "DELETE", &format!("{BOOKS}/b2"), &keyed, json!({"transactionId": "t1"})).await;
    assert_eq!((again.status, again.kind()), (404, "document_not_found"), "{}", again.raw);

    assert_eq!(staged(&stack, "t1").await, (4, 4));
    let read = stack.get(&format!("{TRANSACTION}/t1", TRANSACTION = TRANSACTIONS[0]), &keyed).await;
    assert_eq!(read.body["operations"], 4, "{}", read.raw);
    let listed = stack.get(&format!("{BOOKS}?transactionId=t1"), &keyed).await;
    assert_eq!(ids(&listed), (owned(&["b1", "n1"]), 2), "{}", listed.raw);
    let listed = stack.get(BOOKS, &keyed).await;
    assert_eq!(ids(&listed), (owned(&["b1", "b2"]), 2), "{}", listed.raw);
    support::settle().await;
    assert_eq!(messages(&stack.sent, "PUBLISH", "realtime"), Vec::<serde_json::Value>::new());
    // Staging plain fields is independent of the collection's other relationships.
    stage(&stack, "plain", "pending", &[], &[]).await;
    let posts = "/v1/databases/legacy/collections/posts/documents";
    for author in [json!(null), json!("a1"), json!({"name":"New"})] {
        let body = json!({"documentId":"p3","data":{"title":"Draft","author":author},"transactionId":"plain"});
        let refused = write(&stack, "POST", posts, &keyed, body).await;
        assert_eq!(refused.status, 405, "{}", refused.raw);
        assert_eq!(refused.headers["x-appwrite-unported-reason"], "transaction");
    }
    assert_eq!(staged(&stack, "plain").await, (0, 0));
    let body = json!({"documentId":"p3","data":{"title":"Draft"},"transactionId":"plain"});
    let user = write(&stack, "POST", posts, &[ADA], body.clone()).await;
    assert_eq!(user.status, 405, "{}", user.raw);
    assert_eq!(user.headers["x-appwrite-unported-reason"], "transaction");
    assert_eq!(staged(&stack, "plain").await, (0, 0));
    let created = write(&stack, "POST", posts, &keyed, body).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    assert_eq!(created.body["title"], "Draft");
    assert_eq!(staged(&stack, "plain").await, (1, 1));
    assert_eq!(stack.get(&format!("{posts}/p3"), &keyed).await.status, 404);
    support::settle().await;
    assert!(messages(&stack.sent, "PUBLISH", "realtime").is_empty());
    remove_databases("tx-stage-writes");
}

/// `Operations/Create.php`: operations are staged together, each checked as the ones before it
/// leave its document, through either API.
#[utopia_async::test]
async fn operations_are_staged_in_order() {
    let stack = serving("tx-operations").await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let of = |action: &str, id: &str, data: serde_json::Value| json!({"action": action, "databaseId": "legacy", "collectionId": "books", "documentId": id, "data": data});
    let target = format!("{}/t1/operations", TRANSACTIONS[0]);
    let operations = json!({"operations": [
        of("create", "n1", json!({"title": "Staged"})),
        of("update", "n1", json!({"pages": 7, "$permissions": ["write(\"any\")"]})),
        of("delete", "b2", json!([])),
    ]});
    let answer = write(&stack, "POST", &target, &keyed, operations).await;
    assert_eq!((answer.status, &answer.body["operations"]), (201, &json!(3)), "{}", answer.raw);
    assert_eq!(answer.body.as_object().unwrap().len(), 6, "{}", answer.raw);

    let rows = json!({"operations": [
        {"action": "update", "databaseId": "tables", "tableId": "people", "rowId": "r1", "data": {"name": "Grace"}},
    ]});
    let answer = write(&stack, "POST", &format!("{}/t1/operations", TRANSACTIONS[1]), &keyed, rows).await;
    assert_eq!((answer.status, &answer.body["operations"]), (201, &json!(4)), "{}", answer.raw);
    assert_eq!(staged(&stack, "t1").await, (4, 4));

    let read = stack.get(&format!("{BOOKS}/n1?transactionId=t1"), &keyed).await;
    assert_eq!((&read.body["title"], &read.body["pages"]), (&json!("Staged"), &json!(7)), "{}", read.raw);
    assert_eq!(read.body["$permissions"], json!(["update(\"any\")", "delete(\"any\")"]), "{}", read.raw);
    let missing = json!({"operations": [
        of("create", "n2", json!({"title": "Never"})),
        of("update", "b2", json!({"title": "Gone"})),
    ]});
    let answer = write(&stack, "POST", &target, &keyed, missing).await;
    assert_eq!((answer.status, answer.kind()), (404, "document_not_found"), "{}", answer.raw);
    assert_eq!(staged(&stack, "t1").await, (4, 4), "nothing of a refused request is staged");
    remove_databases("tx-operations");
}

#[utopia_async::test]
async fn counter_operations_validate_the_whole_batch_before_staging() {
    let stack = serving("tx-stage-counters").await;
    stage(&stack, "open", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let path = format!("{}/open", TRANSACTIONS[0]);
    let target = format!("{path}/operations");
    let operation = |action: &str, id: &str, data: serde_json::Value| {
        json!({
            "action":action,"databaseId":"legacy","collectionId":"books","documentId":id,"data":data
        })
    };
    let increment = operation("increment", "b1", json!({"attribute":"pages","value":"3"}));
    for (second, message) in [
        (
            operation("increment", "unique()", json!({"attribute":"pages"})),
            "Key 'documentId' must not be 'unique()' for action 'increment'",
        ),
        (operation("decrement", "b1", json!([])), "Key 'attribute' is required in data for decrement"),
        (
            operation("decrement", "b1", json!({"attribute":"pages","value":null})),
            "Key 'value' must be a numeric value for decrement",
        ),
    ] {
        let response = write(&stack, "POST", &target, &keyed, json!({"operations":[increment,second]})).await;
        assert_eq!(response.status, 400);
        assert!(response.body["message"].as_str().unwrap().ends_with(message));
    }
    let missing = operation("decrement", "absent", json!({"attribute":"pages"}));
    let refused = write(&stack, "POST", &target, &keyed, json!({"operations":[increment,missing]})).await;
    assert_eq!(refused.kind(), "document_not_found");
    assert_eq!(staged(&stack, "open").await, (0, 0));
    let decrement = operation("decrement", "b1", json!({"attribute":"pages"}));
    let added = write(&stack, "POST", &target, &keyed, json!({"operations":[increment,decrement]})).await;
    assert_eq!(added.status, 201);
    assert_eq!(staged(&stack, "open").await, (2, 2));
    assert_eq!(stack.get(&format!("{BOOKS}/b1?transactionId=open"), &keyed).await.body["pages"], 414);
    assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["pages"], 412);
    let committed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed");
    assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["pages"], 414);
    stage(&stack, "text", "pending", &[], &[]).await;
    let target = format!("{}/text/operations", TRANSACTIONS[0]);
    let numeric = operation("increment", "b1", json!({"attribute":"pages","value":" 3e1 "}));
    let subtract = operation("decrement", "b1", json!({"attribute":"pages","value":"2"}));
    let added = write(&stack, "POST", &target, &keyed, json!({"operations":[numeric,subtract]})).await;
    assert_eq!(added.status, 201);
    assert_eq!(staged(&stack, "text").await, (2, 2));
    let view = stack.get(&format!("{BOOKS}/b1?transactionId=text"), &keyed).await;
    assert_eq!(view.body["pages"].as_f64(), Some(442.0));
    // The integer writer still receives the original exponent string.
    let path = format!("{}/text", TRANSACTIONS[0]);
    let rejected = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(rejected.kind(), "attribute_type_invalid");
    assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["pages"], 414);
    remove_databases("tx-stage-counters");
}

/// A create of `unique()` is staged under its generated ID, the one answered: PHP's commit stores
/// the ID the operation names.
#[utopia_async::test]
async fn a_create_of_unique_is_staged_under_its_generated_id() {
    let stack = serving("tx-unique").await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    let body = json!({"documentId": "unique()", "data": {"title": "Route"}, "transactionId": "t1"});
    let created = write(&stack, "POST", BOOKS, &keyed, body).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let answered = created.body["$id"].as_str().unwrap();
    let read = stack.get(&format!("{BOOKS}/{answered}?transactionId=t1"), &keyed).await;
    assert_eq!((read.status, &read.body["title"]), (200, &json!("Route")), "{}", read.raw);

    let of = |data: serde_json::Value| json!({"action": "create", "databaseId": "legacy", "collectionId": "books", "documentId": "unique()", "data": data});
    let operations = json!({"operations": [of(json!({"title": "One"})), of(json!({"$id": null, "title": "Two"}))]});
    let answer = write(&stack, "POST", &format!("{}/t1/operations", TRANSACTIONS[0]), &keyed, operations).await;
    assert_eq!((answer.status, &answer.body["operations"]), (201, &json!(3)), "{}", answer.raw);

    let logs =
        stack.seeded.db.find("transactionLogs", Vec::new(), utopia_database::PermissionType::Read).await.unwrap();
    let named: std::collections::HashSet<String> =
        logs.iter().map(|log| utopia_database::value::to_text(log.get("documentId").unwrap())).collect();
    assert_eq!(named.len(), 3, "{named:?}");
    assert!(named.contains(answered) && !named.contains("unique()"), "{named:?}");
    let listed = stack.get(&format!("{BOOKS}?transactionId=t1"), &keyed).await;
    let (listed, _) = ids(&listed);
    assert!(named.iter().all(|id| listed.contains(id)), "{listed:?} {named:?}");

    // Another operation on `unique()` would reach a document already stored under that text.
    let fields = [("title", Value::from("Stored"))];
    stack.seeded.db.create_document(&stack.seeded.books, document("unique()", &[], &fields)).await.unwrap();
    for later in [json!({"action": "update", "data": {"title": "Changed"}}), json!({"action": "delete"})] {
        let mut operation = of(json!({"title": "Three"}));
        let create = operation.clone();
        operation.as_object_mut().unwrap().remove("data");
        operation.as_object_mut().unwrap().extend(later.as_object().unwrap().clone());
        for operations in [vec![create, operation.clone()], vec![operation.clone()]] {
            let target = format!("{}/t1/operations", TRANSACTIONS[0]);
            let answer = write(&stack, "POST", &target, &keyed, json!({"operations": operations})).await;
            assert_eq!((answer.status, answer.kind()), (400, "general_argument_invalid"), "{}", answer.raw);
        }
    }
    assert_eq!(staged(&stack, "t1").await, (3, 3), "nothing of a refused request is staged");
    remove_databases("tx-unique");
}

/// The transaction's checks before a write is staged, and the `Operation` validator's.
#[utopia_async::test]
async fn refused_stagings_stage_nothing() {
    let stack = serving("tx-stage-refused").await;
    let db = &stack.seeded.db;
    stage(&stack, "open", "pending", &[], &[]).await;
    stage(&stack, "done", "committed", &[], &[]).await;
    for (id, operations, expires) in
        [("late", 0, "2020-01-01T00:00:00.000+00:00"), ("full", 100, "2999-01-01T00:00:00.000+00:00")]
    {
        let fields = [
            ("status", Value::from("pending")),
            ("type", Value::from("legacy")),
            ("operations", Value::Int(operations)),
            ("expiresAt", Value::from(expires)),
        ];
        db.create_document("transactions", document(id, &[], &fields)).await.unwrap();
    }
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let delete = json!({"action": "delete", "databaseId": "legacy", "collectionId": "books", "documentId": "b1"});
    let full = "Transaction already has 100 operations, adding 1 would exceed the maximum of 100";
    for (id, status, row, operations, message) in [
        ("nope", 404, "transaction_not_found", "transaction_not_found", None),
        ("done", 400, "transaction_not_ready", "general_bad_request", None),
        ("late", 410, "transaction_expired", "transaction_expired", None),
        ("full", 400, "transaction_limit_exceeded", "transaction_limit_exceeded", Some(full)),
    ] {
        let answer = write(&stack, "DELETE", &format!("{BOOKS}/b1"), &keyed, json!({"transactionId": id})).await;
        assert_eq!((answer.status, answer.kind()), (status, row), "{id}: {}", answer.raw);
        let body = json!({"data": {"title": "New"}, "transactionId": id});
        let upsert = write(&stack, "PUT", &format!("{BOOKS}/b1"), &keyed, body).await;
        assert_eq!((upsert.status, upsert.kind()), (status, row), "{id}: {}", upsert.raw);
        let target = format!("{}/{id}/operations", TRANSACTIONS[0]);
        let batch = write(&stack, "POST", &target, &keyed, json!({"operations": [delete]})).await;
        assert_eq!((batch.status, batch.kind()), (status, operations), "{id}: {}", batch.raw);
        if let Some(message) = message {
            assert_eq!((&answer.body["message"], &batch.body["message"]), (&json!(message), &json!(message)));
        }
    }

    let with = |key: &str, value: serde_json::Value| {
        let mut operation = delete.clone();
        operation[key] = value;
        json!([operation])
    };
    for (operations, message) in [
        (json!([]), "Operations array cannot be empty"),
        (json!(["delete"]), "Value must be an array"),
        (json!([{"action": "delete"}]), "Missing required key: databaseId"),
        (with("databaseId", json!(" ")), "Key 'databaseId' must be a non\u{2011}empty string"),
        (
            with("action", json!("drop")),
            "Key 'action' must be one of: create, update, upsert, delete, increment, decrement, bulkCreate, bulkUpdate, bulkUpsert, bulkDelete",
        ),
        (with("documentId", json!("")), "Key 'documentId' must be a non-empty string"),
        (with("action", json!("update")), "Missing required key: data"),
        (with("data", json!({})), "Key 'data' must be an array"),
        (with("data", json!({"title": "x"})), "Key 'data' must be empty for delete"),
    ] {
        let target = format!("{}/open/operations", TRANSACTIONS[0]);
        let answer = write(&stack, "POST", &target, &keyed, json!({"operations": operations})).await;
        assert_eq!(answer.status, 400, "{}", answer.raw);
        assert!(answer.body["message"].as_str().unwrap().ends_with(message), "{message}: {}", answer.raw);
    }
    // PHP's `empty()` takes the ID "0" for none.
    for (api, operation, message) in [
        (0, with("documentId", json!("0")), "Document ID is required for delete operations"),
        (
            1,
            json!([{"action": "update", "databaseId": "tables", "tableId": "people", "rowId": "0", "data": {"name": "x"}}]),
            "Row ID is required for update operations",
        ),
    ] {
        let target = format!("{}/open/operations", TRANSACTIONS[api]);
        let answer = write(&stack, "POST", &target, &keyed, json!({"operations": operation})).await;
        assert_eq!((answer.status, answer.kind()), (400, "general_bad_request"), "{}", answer.raw);
        assert_eq!(answer.body["message"], message, "{}", answer.raw);
    }
    assert_eq!(staged(&stack, "open").await, (0, 0));
    remove_databases("tx-stage-refused");
}

/// A memory cache that holds each load of the book `b1` until two requests are at it, and fails
/// every purge of the transaction `t1` from the `refused`th on.
struct Meeting {
    inner: Memory,
    barrier: utopia_async::sync::Barrier,
    met: AtomicUsize,
    purges: AtomicUsize,
    refused: AtomicUsize,
}

impl Meeting {
    fn new() -> Arc<Meeting> {
        Arc::new(Meeting {
            inner: Memory::new(),
            barrier: utopia_async::sync::Barrier::new(2),
            met: AtomicUsize::new(0),
            purges: AtomicUsize::new(0),
            refused: AtomicUsize::new(usize::MAX),
        })
    }
}

impl Adapter for Meeting {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        if key.ends_with(":b1") {
            let met = utopia_async::timeout(Duration::from_secs(10), self.barrier.wait()).await;
            if met.expect("two requests read the book").is_leader() {
                self.met.fetch_add(1, SeqCst);
            }
        }
        self.inner.load(key, ttl, hash).await
    }
    async fn save(&self, key: &str, data: &CacheValue, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        self.inner.save(key, data, hash, ttl).await
    }
    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.inner.touch(key, hash).await
    }
    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        self.inner.list(key).await
    }
    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        if key.ends_with(":t1") && self.purges.fetch_add(1, SeqCst) + 1 >= self.refused.load(SeqCst) {
            return Err(utopia_cache::Error::Runtime("The cache refused the purge".into()));
        }
        self.inner.purge(key, hash).await
    }
    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.inner.flush().await
    }
    async fn ping(&self) -> utopia_cache::Result<bool> {
        self.inner.ping().await
    }
    async fn size(&self) -> utopia_cache::Result<i64> {
        self.inner.size().await
    }
    fn name(&self, key: Option<&str>) -> &str {
        self.inner.name(key)
    }
    // Documents are read through a cache that keeps versions only.
    fn supports_versioning(&self) -> bool {
        true
    }
    async fn version(&self, key: &str) -> utopia_cache::Result<String> {
        self.inner.version(key).await
    }
    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<utopia_cache::Snapshot> {
        self.inner.load_versioned(key).await
    }
    async fn compare_and_swap(
        &self,
        key: &str,
        data: &CacheValue,
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        self.inner.compare_and_swap(key, data, hash, version).await
    }
}

/// Two requests at once for the last place in a transaction. Both read the document once the
/// first check has passed them, so only the check under the lock can refuse one.
#[utopia_async::test]
async fn concurrent_stagings_cannot_pass_the_limit() {
    let cache = Meeting::new();
    let stack = stack_over(pools_of("tx-stage-limit", 4).await, cache.clone()).await;
    transaction_collections(&stack.seeded.db).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for round in 0..5 {
        let id = format!("t{round}");
        let fields = [
            ("status", Value::from("pending")),
            ("type", Value::from("legacy")),
            ("operations", Value::Int(99)),
            ("expiresAt", Value::from("2999-01-01T00:00:00.000+00:00")),
        ];
        stack.seeded.db.create_document("transactions", document(&id, &[], &fields)).await.unwrap();
        let target = format!("{}/{id}/operations", TRANSACTIONS[0]);
        let operations = json!({"operations": [{"action": "delete", "databaseId": "legacy", "collectionId": "books", "documentId": "b1"}]});
        let (first, second) = utopia_async::join!(
            write(&stack, "POST", &target, &keyed, operations.clone()),
            write(&stack, "POST", &target, &keyed, operations),
        );
        assert_eq!(cache.met.load(SeqCst), round + 1, "the requests met once, at the document");
        let (kept, refused) = if first.status == 201 { (first, second) } else { (second, first) };
        assert_eq!((kept.status, &kept.body["operations"]), (201, &json!(100)), "{}", kept.raw);
        assert_eq!((refused.status, refused.kind()), (400, "transaction_limit_exceeded"), "{}", refused.raw);
        assert_eq!(staged(&stack, &id).await, (100, 1));
    }
    remove_databases("tx-stage-limit");
}

/// An operation is staged once its transaction commits: a purge that fails after that is logged,
/// and the write is answered as staged.
#[utopia_async::test]
async fn a_failed_purge_after_staging_is_not_answered() {
    let cache = Meeting::new();
    let stack = stack_over(pools_of("tx-stage-purge", 4).await, cache.clone()).await;
    transaction_collections(&stack.seeded.db).await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let staging = |id: &str| json!({"documentId": id, "data": {"title": "Staged"}, "transactionId": "t1"});

    // The first write shows how many purges one takes: the last is the one after the commit.
    cache.purges.store(0, SeqCst);
    assert_eq!(write(&stack, "POST", BOOKS, &keyed, staging("n1")).await.status, 201);
    support::settle().await;
    let purges = cache.purges.swap(0, SeqCst);
    assert!(purges > 0, "a write purges its transaction");
    cache.refused.store(purges, SeqCst);
    let answer = write(&stack, "POST", BOOKS, &keyed, staging("n2")).await;
    support::settle().await;
    assert!(cache.purges.load(SeqCst) >= cache.refused.load(SeqCst), "a purge failed");
    cache.refused.store(usize::MAX, SeqCst);
    assert_eq!(answer.status, 201, "{}", answer.raw);
    assert_eq!(staged(&stack, "t1").await, (2, 2));
    remove_databases("tx-stage-purge");
}

/// A user's write the collection does not allow is refused before anything is staged.
#[utopia_async::test]
async fn users_stage_nothing_they_may_not_write() {
    let stack = serving("tx-stage-forbidden").await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap().to_owned();
    let notes = "/v1/databases/legacy/collections/notes/documents";
    let operations = format!("{}/{id}/operations", TRANSACTIONS[0]);
    let update = json!({"data": {"text": "Changed"}, "transactionId": id});
    let of = |action: &str, note: &str, data: serde_json::Value| {
        json!({"operations": [
            {"action": action, "databaseId": "legacy", "collectionId": "notes", "documentId": note, "data": data},
        ]})
    };

    // `n2` is anyone's to read and nobody's to change.
    for (method, target, body) in [
        ("PATCH", format!("{notes}/n2"), update),
        ("POST", notes.to_owned(), json!({"documentId": "n9", "data": {"text": "New"}, "transactionId": id})),
        ("POST", operations.clone(), of("update", "n2", json!({"text": "Changed"}))),
        ("POST", operations.clone(), of("create", "n9", json!({"text": "New"}))),
        ("POST", operations.clone(), of("delete", "n2", json!([]))),
        ("POST", operations.clone(), of("increment", "n2", json!({"attribute":"count"}))),
        ("POST", operations.clone(), of("decrement", "n2", json!({"attribute":"count","value":" 3e1 "}))),
    ] {
        let refused = write(&stack, method, &target, &[ADA], body).await;
        assert_eq!((refused.status, refused.kind()), (401, "user_unauthorized"), "{target}: {}", refused.raw);
    }

    assert_eq!(staged(&stack, &id).await, (0, 0));
    remove_databases("tx-stage-forbidden");
}

/// A user stages what the collection lets them write, only in a transaction of their own; a grant
/// of a role they do not hold is refused.
#[utopia_async::test]
async fn users_stage_what_they_may_write() {
    let stack = serving("tx-stage-users").await;
    // Before the first request: the server keeps the definition it read.
    grant(&stack.seeded, "notes", &["create(\"users\")", "update(\"users\")", "delete(\"users\")"]).await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap().to_owned();
    let notes = "/v1/databases/legacy/collections/notes/documents";
    let operations = format!("{}/{id}/operations", TRANSACTIONS[0]);
    let update = json!({"data": {"text": "Changed"}, "transactionId": id});
    let of = |data: serde_json::Value| {
        json!({"operations": [
            {"action": "create", "databaseId": "legacy", "collectionId": "notes", "documentId": "n9", "data": data},
        ]})
    };

    let updated = write(&stack, "PATCH", &format!("{notes}/n2"), &[ADA], update.clone()).await;
    assert_eq!((updated.status, &updated.body["text"]), (200, &json!("Changed")), "{}", updated.raw);
    let foreign = of(json!({"text": "New", "$permissions": ["read(\"user:u2\")"]}));
    let foreign = write(&stack, "POST", &operations, &[ADA], foreign).await;
    assert_eq!((foreign.status, foreign.kind()), (401, "user_unauthorized"), "{}", foreign.raw);
    let created = write(&stack, "POST", &operations, &[ADA], of(json!({"text": "New"}))).await;
    assert_eq!((created.status, &created.body["operations"]), (201, &json!(2)), "{}", created.raw);

    let others = write(&stack, "PATCH", &format!("{notes}/n2"), &[BOB], update).await;
    assert_eq!((others.status, others.kind()), (404, "transaction_not_found"), "{}", others.raw);
    assert_eq!(staged(&stack, &id).await, (2, 2));
    remove_databases("tx-stage-users");
}

/// An upsert after an insert needs update permission even if the row is still pending.
#[utopia_async::test]
async fn staged_upserts_authorize_against_the_current_transaction_view() {
    let stack = serving("tx-stage-upsert").await;
    grant(&stack.seeded, "notes", &["create(\"users\")"]).await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap();
    let target = format!("{}/{id}/operations", TRANSACTIONS[0]);
    let upsert = |id: &str| json!({"action":"upsert","databaseId":"legacy","collectionId":"notes","documentId":id,"data":{"text":"New"}});
    for existing in ["n2", "fresh"] {
        let batch = json!({"operations":[upsert("fresh"),upsert(existing)]});
        let denied = write(&stack, "POST", &target, &[ADA], batch).await;
        assert_eq!((denied.status, denied.kind()), (401, "user_unauthorized"));
        assert_eq!(staged(&stack, id).await, (0, 0));
    }
    let accepted = write(&stack, "POST", &target, &[ADA], json!({"operations":[upsert("fresh")]})).await;
    assert_eq!(accepted.status, 201);
    assert_eq!(staged(&stack, id).await, (1, 1));
    let denied = write(&stack, "POST", &target, &[ADA], json!({"operations":[upsert("fresh")]})).await;
    assert_eq!((denied.status, denied.kind()), (401, "user_unauthorized"));
    assert_eq!(staged(&stack, id).await, (1, 1));
    remove_databases("tx-stage-upsert");
}

#[utopia_async::test]
async fn operation_upserts_keep_literal_ids_and_merge_partial_writes() {
    let stack = serving("tx-stage-upsert-id").await;
    stage(&stack, "open", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let path = format!("{}/open", TRANSACTIONS[0]);
    let target = format!("{path}/operations");
    let upsert = |id: &str, data: serde_json::Value| json!({"action":"upsert","databaseId":"legacy","collectionId":"books","documentId":id,"data":data});
    let zero =
        write(&stack, "POST", &target, &keyed, json!({"operations":[upsert("0",json!({"title":"None"}))]})).await;
    assert_eq!(zero.body["message"], "Document ID is required for upsert operations");
    let batch = json!({"operations":[
        upsert("unique()",json!({"title":"Initial","pages":7})),
        upsert("unique()",json!({"title":"Changed"})),
        upsert("b1",json!({"pages":413}))
    ]});
    let added = write(&stack, "POST", &target, &keyed, batch).await;
    assert_eq!(added.status, 201);
    assert_eq!(staged(&stack, "open").await, (3, 3));
    // Check the literal ID in the response as well as the partial update.
    let filter = urlencode(r#"{"method":"equal","attribute":"title","values":["Changed"]}"#);
    let list = format!("{BOOKS}?queries[]={filter}");
    let check_row = |rows: Answer| {
        assert_eq!(rows.status, 200, "{}", rows.raw);
        assert_eq!(ids(&rows), (owned(&["unique()"]), 1));
        assert_eq!(rows.body["documents"][0]["title"], "Changed");
        assert_eq!(rows.body["documents"][0]["pages"], 7);
    };
    check_row(stack.get(&format!("{list}&transactionId=open"), &keyed).await);
    let committed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed", "{}", committed.raw);
    check_row(stack.get(&list, &keyed).await);
    let stored = stack.get(&format!("{BOOKS}/b1"), &keyed).await;
    assert_eq!(stored.body["title"], "Dune");
    assert_eq!(stored.body["pages"], 413);
    remove_databases("tx-stage-upsert-id");
}

#[utopia_async::test]
async fn bulk_operations_validate_access_and_stage_one_log_per_action() {
    let stack = serving("tx-stage-bulk").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap();
    let target = format!("{}/{id}/operations", TRANSACTIONS[0]);
    let op = |action: &str, data: serde_json::Value| json!({"action":action,"databaseId":"legacy","collectionId":"books","data":data});
    let create = op(
        "bulkCreate",
        json!([
            {"$id":"unique()","title":"Generated","$permissions":["write(\"any\")"]},
            {"$id":"b3","title":"First","pages":7}
        ]),
    );
    let upsert = op("bulkUpsert", json!([{"$id":"b3","title":"Edited"}]));
    let update = op("bulkUpdate", json!({"queries":[],"data":{"$permissions":["write(\"any\")"]}}));
    let delete = op("bulkDelete", json!({"queries":[]}));
    for action in [&create, &upsert, &update, &delete] {
        let denied = write(&stack, "POST", &target, &[ADA], json!({"operations":[action]})).await;
        assert_eq!((denied.status, denied.kind()), (401, "general_unauthorized_scope"));
    }
    for (invalid, message) in [
        (op("bulkUpdate", json!({"queries":[]})), "Key 'data' is required in data for bulkUpdate"),
        (op("bulkDelete", json!({"queries":[1]})), "Key 'data.queries' must contain only strings for bulkDelete"),
        (
            op("bulkUpsert", json!([{"$id":"b3","$permissions":"bad"}])),
            "Permissions must be an array of permission strings.",
        ),
    ] {
        let bad = write(&stack, "POST", &target, &keyed, json!({"operations":[create,invalid]})).await;
        assert_eq!(bad.status, 400);
        assert!(bad.body["message"].as_str().unwrap().ends_with(message));
    }
    let mut related = create.clone();
    related["collectionId"] = json!("posts");
    let bad = write(&stack, "POST", &target, &keyed, json!({"operations":[create,related]})).await;
    assert_eq!(bad.body["message"], "Bulk create is not supported for collectionId with relationship attributes");
    let by_author = Query::equal("author.name", ["Ada"]).to_json().unwrap();
    for (action, data) in [
        ("bulkUpsert", json!([{"$id":"p1","title":"Hi"}, {"$id":"p2","author":null}])),
        ("bulkUpdate", json!({"queries":[],"data":{"author":"a2"}})),
        ("bulkUpdate", json!({"queries":[by_author],"data":{"title":"Hi"}})),
        ("bulkDelete", json!({"queries":[by_author]})),
    ] {
        let mut related = op(action, data);
        related["collectionId"] = json!("posts");
        let bad = write(&stack, "POST", &target, &keyed, json!({"operations":[create,related]})).await;
        assert_eq!((bad.status, bad.kind()), (400, "general_bad_request"), "{related}: {}", bad.raw);
        assert_eq!(bad.body["message"], "Bulk operations cannot set or query relationship attributes", "{related}");
    }
    // A single write of the collection still goes to PHP, with the bulk write before it.
    let mut related = update.clone();
    related["collectionId"] = json!("posts");
    let single = json!({"action":"delete","databaseId":"legacy","collectionId":"posts","documentId":"p1"});
    let refused = write(&stack, "POST", &target, &keyed, json!({"operations":[related,single]})).await;
    assert_eq!(refused.headers["x-appwrite-unported-reason"], "transaction");
    assert_eq!(staged(&stack, id).await, (0, 0));
    let answer = write(&stack, "POST", &target, &keyed, json!({"operations":[create,upsert]})).await;
    assert_eq!(answer.status, 201);
    let read = stack.get(&format!("{BOOKS}/b3?transactionId={id}"), &keyed).await;
    assert_eq!(read.body["title"], "Edited");
    assert_eq!(read.body["pages"], 7);
    let listed = stack.get(&format!("{BOOKS}?transactionId={id}"), &keyed).await;
    let generated =
        listed.body["documents"].as_array().unwrap().iter().find(|row| row["title"] == "Generated").unwrap();
    assert_ne!(generated["$id"], "unique()");
    assert!(!generated["$id"].as_str().unwrap().is_empty());
    assert_eq!(generated["$permissions"], json!(["update(\"any\")", "delete(\"any\")"]));
    let single = json!({"action":"delete","databaseId":"legacy","collectionId":"books","documentId":"b1"});
    let unsupported = op("bulkUpdate", json!({"queries":[title_prefix()],"data":{"title":"Other"}}));
    let refused = write(&stack, "POST", &target, &keyed, json!({"operations":[unsupported,single]})).await;
    assert_eq!(refused.headers["x-appwrite-unported-reason"], "transaction");
    assert_eq!(staged(&stack, id).await, (2, 2));
    let added = write(&stack, "POST", &target, &keyed, json!({"operations":[update]})).await;
    assert_eq!(added.status, 201);
    let read = stack.get(&format!("{BOOKS}/b3?transactionId={id}"), &keyed).await;
    assert_eq!(read.body["$permissions"], json!(["update(\"any\")", "delete(\"any\")"]), "{}", read.raw);
    let removed = write(&stack, "POST", &target, &keyed, json!({"operations":[delete]})).await;
    assert_eq!(removed.status, 201);
    assert_eq!(stack.get(&format!("{BOOKS}/b3?transactionId={id}"), &keyed).await.status, 404);
    let listed = stack.get(&format!("{BOOKS}?transactionId={id}"), &keyed).await;
    let plain = stack.get(BOOKS, &keyed).await;
    assert_eq!(ids(&listed), ids(&plain));
    assert_eq!(staged(&stack, id).await, (4, 4));
    let logs = stack
        .seeded
        .db
        .find("transactionLogs", vec![Query::equal("action", ["bulkUpdate"])], utopia_database::PermissionType::Read)
        .await
        .unwrap();
    let update = logs[0].plain_copy();
    let json = php_std::Value::Array(update).to_json();
    assert_eq!(json["data"]["data"]["$permissions"], json!(["update(\"any\")", "delete(\"any\")"]));
    assert_eq!(stack.get(&format!("{BOOKS}/b3"), &keyed).await.status, 404);
    remove_databases("tx-stage-bulk");
}

#[utopia_async::test]
async fn documentsdb_bulk_queries_are_validated_before_staging() {
    bulk_queries_are_validated_before_staging("tx-documentsdb-bulk-queries", "documentsdb").await;
}

#[utopia_async::test]
async fn vectorsdb_bulk_queries_are_validated_before_staging() {
    bulk_queries_are_validated_before_staging("tx-vectorsdb-bulk-queries", "vectorsdb").await;
}

async fn bulk_queries_are_validated_before_staging(test: &str, product: &'static str) {
    let transactions = format!("/v1/{product}/transactions");
    let documents = format!("/v1/{product}/docs/collections/books/documents");
    let pools = support::pools(test).await;
    let seeded = support::seed(&pools).await;
    if product == "vectorsdb" {
        let database = Document::from_pairs([("type", Value::from(product))]).unwrap();
        seeded.db.update_document("databases", "docs", database).await.unwrap();
    }
    transaction_collections(&seeded.db).await;
    let sent = support::Arguments::default();
    let redis = support::recording_redis(support::Commands::default(), sent.clone());
    let platform = support::platform_configured(
        &pools,
        Arc::new(Memory::new()),
        redis,
        None,
        "self-hosted",
        Arc::new(appwrite_core::platform::DefaultHooks),
        |config| {
            config.development = true;
            config.ready_routes = true;
            config.products = vec![(product, true)];
        },
    )
    .await
    .module(&appwrite_databases::Databases);
    let stack = Stack { platform, seeded, sent };

    let key = key(&[&format!("{product}.documents.read"), &format!("{product}.documents.write")]);
    let headers = [("x-appwrite-key", key.as_str())];
    let created = write(&stack, "POST", &transactions, &headers, json!({})).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let id = created.body["$id"].as_str().unwrap();
    let staged_path = format!("{transactions}/{id}/operations");
    let join = Query::cross_join("fixture", "related").unwrap();
    let nested = Query::and([Query::equal("title", ["Preview"]), join.clone()]).to_string().unwrap();
    let join = join.to_string().unwrap();
    let valid = json!({
        "action": "create", "databaseId": "docs", "collectionId": "books",
        "documentId": "preview", "data": {"title": "Preview"}
    });

    for (method, action, data, message) in [
        (
            "PATCH",
            "bulkUpdate",
            json!({"queries": [join], "data": {"title": "Preview"}}),
            "Join queries are not supported for bulk updates",
        ),
        ("DELETE", "bulkDelete", json!({"queries": [nested]}), "Join queries are not supported for bulk deletes"),
    ] {
        let mut direct = data.clone();
        direct["transactionId"] = json!(id);
        let refused = write(&stack, method, &documents, &headers, direct).await;
        assert_eq!((refused.status, refused.kind()), (400, "general_query_invalid"), "{}", refused.raw);
        assert_eq!(refused.body["message"], message);
        assert_eq!(staged(&stack, id).await, (0, 0));

        let invalid = json!({"action":action,"databaseId":"docs","collectionId":"books","data":data});
        let refused = write(&stack, "POST", &staged_path, &headers, json!({"operations":[valid,invalid]})).await;
        assert_eq!((refused.status, refused.kind()), (400, "general_query_invalid"), "{}", refused.raw);
        assert_eq!(refused.body["message"], message);
        assert_eq!(staged(&stack, id).await, (0, 0));
    }

    let accepted = write(&stack, "POST", &staged_path, &headers, json!({"operations":[valid]})).await;
    assert_eq!(accepted.status, 201, "{}", accepted.raw);
    assert_eq!(staged(&stack, id).await, (1, 1));
    remove_databases(test);
}

/// Unsupported collections and dedicated databases leave earlier operations unstaged.
#[utopia_async::test]
async fn unported_operations_go_to_php() {
    let stack = serving("tx-stage-unported").await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let first = json!({"action": "delete", "databaseId": "legacy", "collectionId": "books", "documentId": "b1"});
    for (second, reason) in [
        (
            json!({"action": "delete", "databaseId": "legacy", "collectionId": "posts", "documentId": "p1"}),
            "transaction",
        ),
        (
            json!({"action": "delete", "databaseId": "remote", "collectionId": "books", "documentId": "b1"}),
            "dedicatedDatabase",
        ),
    ] {
        let target = format!("{}/t1/operations", TRANSACTIONS[0]);
        let answer = write(&stack, "POST", &target, &keyed, json!({"operations": [first, second]})).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{}", answer.raw);
        assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some(reason), "{second}");
    }
    assert_eq!(staged(&stack, "t1").await, (0, 0));
    remove_databases("tx-stage-unported");
}

#[utopia_async::test]
async fn staged_patches_return_inherited_fields_but_log_only_the_patch() {
    let stack = serving("tx-partial").await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write", "rows.read", "rows.write"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let db = &stack.seeded.db;
    for (path, id, field, permissions) in [
        ("/v1/databases/legacy/collections/notes/documents/n1", "n1", "text", json!(["read(\"user:u1\")"])),
        ("/v1/tablesdb/tables/tables/people/rows/r1", "r1", "name", json!([])),
    ] {
        let body = json!({"transactionId":"t1","data":{(field):"edited","$permissions":[]}});
        let answer = write(&stack, "PATCH", path, &headers, body).await;
        assert_eq!(answer.status, 200, "{}", answer.raw);
        assert_eq!(answer.body["$permissions"], permissions);
        let query = Query::equal("documentId", [id]);
        let logs = db.find("transactionLogs", vec![query], utopia_database::PermissionType::Read).await.unwrap();
        assert_eq!(logs.len(), 1);
        let data = logs[0].get("data").unwrap().try_to_json().unwrap();
        assert_eq!(data, json!({"$id":id,(field):"edited"}));
    }
    remove_databases("tx-partial");
}

/// `Upsert.php` with a `transactionId`: answered 201 with what was sent and the permissions the
/// document keeps, those stored or staged before. Only what was sent is logged. The commit lays it
/// over the stored document, and leaves an upsert that sets permissions to PHP, as a new document's does.
#[utopia_async::test]
async fn staged_upserts_are_committed_over_what_is_stored() {
    let stack = serving("tx-upsert-route").await;
    let key = key(&["documents.read", "documents.write", "rows.read", "rows.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let db = &stack.seeded.db;
    let notes = "/v1/databases/legacy/collections/notes/documents";
    let people = "/v1/tablesdb/tables/tables/people/rows";
    for (transactions, base, id, field, group, kept) in [
        (TRANSACTIONS[0], notes, "n1", "text", ("$collectionId", "notes"), json!(["read(\"user:u1\")"])),
        (TRANSACTIONS[1], people, "r1", "name", ("$tableId", "people"), json!([])),
    ] {
        let created = write(&stack, "POST", transactions, &keyed, json!({})).await;
        let transaction = created.body["$id"].as_str().unwrap().to_owned();
        let put = |transaction: &str, id: &str, mut body: serde_json::Value| {
            body["transactionId"] = json!(transaction);
            let target = format!("{base}/{id}");
            let (stack, keyed) = (&stack, &keyed);
            async move { write(stack, "PUT", &target, keyed, body).await }
        };

        let stored = put(&transaction, id, json!({"data": {(field): "Edited"}})).await;
        assert_eq!(stored.status, 201, "{}", stored.raw);
        assert_eq!((&stored.body["$id"], &stored.body[group.0]), (&json!(id), &json!(group.1)), "{}", stored.raw);
        assert_eq!((&stored.body[field], &stored.body["$permissions"]), (&json!("Edited"), &kept), "{}", stored.raw);

        let grants = json!(["read(\"any\")"]);
        let new = put(&transaction, "fresh", json!({"data": {(field): "New"}, "permissions": grants})).await;
        assert_eq!((new.status, &new.body["$permissions"]), (201, &grants), "{}", new.raw);
        // The permissions staged above are kept, and what was not sent is not answered.
        let again = put(&transaction, "fresh", json!({"data": {(field): "Newer"}})).await;
        assert_eq!((again.status, &again.body["$permissions"]), (201, &grants), "{}", again.raw);
        let only = put(&transaction, "fresh", json!({"permissions": grants})).await;
        assert_eq!((only.status, only.body.get(field)), (201, None), "{}", only.raw);
        assert_eq!(staged(&stack, &transaction).await, (4, 4));

        let query = Query::equal("documentId", [id]);
        let logs = db.find("transactionLogs", vec![query], utopia_database::PermissionType::Read).await.unwrap();
        assert_eq!(logs[0].get("action").map(utopia_database::value::to_text).as_deref(), Some("upsert"));
        assert_eq!(logs[0].get("data").unwrap().try_to_json().unwrap(), json!({"$id": id, (field): "Edited"}));

        let within = stack.get(&format!("{base}/fresh?transactionId={transaction}"), &keyed).await;
        assert_eq!(within.body[field], "Newer", "{}", within.raw);
        assert_eq!(stack.get(&format!("{base}/fresh"), &keyed).await.status, 404);
        support::settle().await;
        assert!(messages(&stack.sent, "PUBLISH", "realtime").is_empty());

        let target = format!("{transactions}/{transaction}");
        let declined = write(&stack, "PATCH", &target, &keyed, json!({"commit": true})).await;
        assert_eq!(
            declined.headers.get("x-appwrite-unported-reason").map(String::as_str),
            Some("transactionPermissions")
        );
        assert_eq!(stack.get(&target, &keyed).await.body["status"], "pending");

        let created = write(&stack, "POST", transactions, &keyed, json!({})).await;
        let plain = created.body["$id"].as_str().unwrap();
        // A key has no default permissions, so none are staged for a new document.
        let bare = put(plain, "bare", json!({"data": {(field): "New"}})).await;
        assert_eq!((bare.status, &bare.body["$permissions"]), (201, &json!([])), "{}", bare.raw);
        let query = Query::equal("documentId", ["bare"]);
        let logs = db.find("transactionLogs", vec![query], utopia_database::PermissionType::Read).await.unwrap();
        assert_eq!(
            logs.last().unwrap().get("data").unwrap().try_to_json().unwrap(),
            json!({"$id": "bare", (field): "New"})
        );
        let within = stack.get(&format!("{base}/bare?transactionId={plain}"), &keyed).await;
        assert_eq!(within.body["$permissions"], json!([]), "{}", within.raw);
        for value in ["New", "Newer"] {
            let answer = put(plain, id, json!({"data": {(field): value}})).await;
            assert_eq!(answer.status, 201, "{}", answer.raw);
        }
        let target = format!("{transactions}/{plain}");
        let committed = write(&stack, "PATCH", &target, &keyed, json!({"commit": true})).await;
        assert_eq!(committed.body["status"], "committed", "{}", committed.raw);
        let read = stack.get(&format!("{base}/{id}"), &keyed).await;
        assert_eq!((&read.body[field], &read.body["$permissions"]), (&json!("Newer"), &kept), "{}", read.raw);
        support::settle().await;
        stack.sent.lock().unwrap().clear();
    }
    remove_databases("tx-upsert-route");
}

/// A user stages an upsert only in a transaction of their own and grants only roles they hold.
/// Whether they may write the document is decided by the commit, as in PHP.
#[utopia_async::test]
async fn the_commit_authorizes_a_users_staged_upsert() {
    let stack = serving("tx-upsert-user").await;
    grant(&stack.seeded, "notes", &["create(\"users\")"]).await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap();
    let notes = "/v1/databases/legacy/collections/notes/documents";
    let body = |permissions: serde_json::Value| json!({"data": {"text": "New"}, "permissions": permissions, "transactionId": id});

    let foreign = write(&stack, "PUT", &format!("{notes}/n9"), &[BOB], body(json!(null))).await;
    assert_eq!((foreign.status, foreign.kind()), (404, "transaction_not_found"), "{}", foreign.raw);
    let grants = write(&stack, "PUT", &format!("{notes}/n9"), &[ADA], body(json!(["read(\"user:u2\")"]))).await;
    assert_eq!((grants.status, grants.kind()), (401, "user_unauthorized"), "{}", grants.raw);
    assert_eq!(staged(&stack, id).await, (0, 0));

    // A new document gets the caller's own permissions.
    let new = write(&stack, "PUT", &format!("{notes}/n9"), &[ADA], body(json!(null))).await;
    assert_eq!(new.status, 201, "{}", new.raw);
    let own = json!(["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"]);
    assert_eq!(new.body["$permissions"], own, "{}", new.raw);
    // The log marks them as the default ones, and none that were sent.
    let sent = write(&stack, "PUT", &format!("{notes}/n9"), &[ADA], body(own.clone())).await;
    assert_eq!(sent.status, 201, "{}", sent.raw);
    let db = &stack.seeded.db;
    let query = vec![Query::equal("documentId", ["n9"]), Query::order_asc("", None)];
    let logs = db.find("transactionLogs", query, utopia_database::PermissionType::Read).await.unwrap();
    let marks: Vec<_> = logs.iter().map(|log| json!(log.permissions().unwrap())).collect();
    assert_eq!(marks, [own, json!([])]);

    // `n2` is anyone's to read and nobody's to change.
    let before = stack.get(&format!("{notes}/n2"), &[ADA]).await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap();
    let change = json!({"data": {"text": "New"}, "transactionId": id});
    let other = write(&stack, "PUT", &format!("{notes}/n2"), &[ADA], change).await;
    assert_eq!(other.status, 201, "{}", other.raw);
    let target = format!("{}/{id}", TRANSACTIONS[0]);
    let refused = write(&stack, "PATCH", &target, &[ADA], json!({"commit": true})).await;
    assert_eq!((refused.status, refused.kind()), (401, "user_unauthorized"), "{}", refused.raw);
    assert_eq!(stack.get(&format!("{notes}/n2"), &[ADA]).await.body, before.body);
    remove_databases("tx-upsert-user");
}

/// `Transactions/Update.php`, rollback and an empty commit: the claim marks the transaction
/// `rolled_back` or `committed`, the deletes worker is told, and a transaction that is no longer
/// pending, expired or missing answers as PHP does. A commit that has operations to replay goes to
/// PHP, with nothing written.
#[utopia_async::test]
async fn a_transaction_is_rolled_back_or_committed_empty() {
    let stack = serving("tx-update").await;
    let db = &stack.seeded.db;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let status_of = |id: String| async move {
        let stored = db.authorization().skip(db.get_document("transactions", &id, Vec::new(), false)).await.unwrap();
        stored.get("status").map(utopia_database::value::to_text)
    };

    for (n, path) in TRANSACTIONS.into_iter().enumerate() {
        stage(&stack, &format!("rb{n}"), "pending", &[], &[("update", Some("b1"), json!({"title": "x"}))]).await;
        let rolled =
            send_json(&stack.platform, "PATCH", &format!("{path}/rb{n}"), &keyed, Some(&json!({"rollback": true})))
                .await;
        assert_eq!(rolled.status, 200, "{path}: {}", rolled.raw);
        assert_eq!(rolled.body["status"], "rolled_back");
        assert_eq!(status_of(format!("rb{n}")).await.as_deref(), Some("rolled_back"));
        support::settle().await;
        let queued = messages(&stack.sent, "LPUSH", "utopia-queue.queue.v1-deletes");
        let message = queued.last().unwrap();
        assert_eq!(message["payload"]["document"]["$id"], format!("rb{n}"));
        assert_eq!(message["payload"]["document"]["status"], "rolled_back");
        // A second rollback or a commit of a settled transaction is not ready.
        for body in [json!({"rollback": true}), json!({"commit": true})] {
            let again = send_json(&stack.platform, "PATCH", &format!("{path}/rb{n}"), &keyed, Some(&body)).await;
            assert_eq!((again.status, again.kind()), (400, "transaction_not_ready"), "{}", again.raw);
        }
        remove_transaction(db, &format!("rb{n}")).await;

        stage(&stack, &format!("empty{n}"), "pending", &[], &[]).await;
        let committed =
            send_json(&stack.platform, "PATCH", &format!("{path}/empty{n}"), &keyed, Some(&json!({"commit": true})))
                .await;
        assert_eq!(committed.status, 200, "{path}: {}", committed.raw);
        assert_eq!(
            (committed.body["status"].clone(), committed.body["operations"].clone()),
            (json!("committed"), json!(0))
        );
        assert_eq!(status_of(format!("empty{n}")).await.as_deref(), Some("committed"));
        remove_transaction(db, &format!("empty{n}")).await;

        // Operations this port does not replay: PHP serves it, and nothing is claimed.
        stage(
            &stack,
            &format!("replay{n}"),
            "pending",
            &[],
            &[("bulkUpdate", None, json!({"queries": [], "data": {"title": "x"}}))],
        )
        .await;
        let declined =
            send_json(&stack.platform, "PATCH", &format!("{path}/replay{n}"), &keyed, Some(&json!({"commit": true})))
                .await;
        assert_eq!((declined.status, declined.kind()), (405, "general_not_implemented"), "{}", declined.raw);
        assert_eq!(declined.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("transaction"));
        assert_eq!(status_of(format!("replay{n}")).await.as_deref(), Some("pending"));
        remove_transaction(db, &format!("replay{n}")).await;

        // The flags.
        stage(&stack, &format!("flags{n}"), "pending", &[], &[]).await;
        for (body, kind) in [
            (json!({}), "general_bad_request"),
            (json!({"commit": true, "rollback": true}), "general_bad_request"),
            (json!({"commit": "yes"}), "general_argument_invalid"),
            (json!({"rollback": "true"}), "general_argument_invalid"),
        ] {
            let refused = send_json(&stack.platform, "PATCH", &format!("{path}/flags{n}"), &keyed, Some(&body)).await;
            assert_eq!((refused.status, refused.kind()), (400, kind), "{body}: {}", refused.raw);
        }
        assert_eq!(status_of(format!("flags{n}")).await.as_deref(), Some("pending"));
        remove_transaction(db, &format!("flags{n}")).await;

        let missing =
            send_json(&stack.platform, "PATCH", &format!("{path}/nope"), &keyed, Some(&json!({"commit": true}))).await;
        assert_eq!((missing.status, missing.kind()), (404, "transaction_not_found"), "{}", missing.raw);
    }

    let past = [("status", Value::from("pending")), ("expiresAt", Value::from("2020-01-01T00:00:00.000+00:00"))];
    db.create_document("transactions", document("expired", &[], &past)).await.unwrap();
    let expired = send_json(
        &stack.platform,
        "PATCH",
        &format!("{}/expired", TRANSACTIONS[0]),
        &keyed,
        Some(&json!({"rollback": true})),
    )
    .await;
    assert_eq!((expired.status, expired.kind()), (410, "transaction_expired"), "{}", expired.raw);
    assert_eq!(status_of("expired".to_owned()).await.as_deref(), Some("pending"));
    remove_databases("tx-update");
}

async fn remove_transaction(db: &utopia_database::Database, id: &str) {
    db.authorization().skip(db.delete_document("transactions", id)).await.unwrap();
}

/// A commit compares the operations it read with the locked transaction: PHP serves one whose
/// `operations` differ, and nothing is claimed.
#[utopia_async::test]
async fn a_commit_compares_the_operations_it_read_with_the_transaction() {
    let stack = serving("tx-compare").await;
    let db = &stack.seeded.db;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let status_of = async |id: &str| {
        let stored = db.authorization().skip(db.get_document("transactions", id, Vec::new(), false)).await.unwrap();
        stored.get("status").map(utopia_database::value::to_text)
    };
    for (n, path) in TRANSACTIONS.into_iter().enumerate() {
        let id = format!("compare{n}");
        let row = format!("compared{n}");
        let target = format!("{path}/{id}");
        let commit = json!({"commit": true});
        stage(&stack, &id, "pending", &[], &[("create", Some(&row), json!({"$id": row, "title": "x"}))]).await;

        for counted in [0, 2] {
            let mut operations = utopia_database::Document::default();
            operations.put("operations", Value::Int(counted));
            db.update_document("transactions", &id, operations).await.unwrap();
            let declined = send_json(&stack.platform, "PATCH", &target, &keyed, Some(&commit)).await;
            assert_eq!((declined.status, declined.kind()), (405, "general_not_implemented"), "{}", declined.raw);
            assert_eq!(declined.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("transaction"));
            assert_eq!(status_of(&id).await.as_deref(), Some("pending"));
            assert_eq!(stack.get(&format!("{BOOKS}/{row}"), &keyed).await.status, 404);
        }

        let mut operations = utopia_database::Document::default();
        operations.put("operations", Value::Int(1));
        db.update_document("transactions", &id, operations).await.unwrap();
        let committed = send_json(&stack.platform, "PATCH", &target, &keyed, Some(&commit)).await;
        assert_eq!((committed.status, &committed.body["status"]), (200, &json!("committed")), "{}", committed.raw);
        assert_eq!(stack.get(&format!("{BOOKS}/{row}"), &keyed).await.status, 200);

        // Without a number there is nothing to compare, even when no operation was read.
        let id = format!("uncounted{n}");
        let fields = [("status", Value::from("pending")), ("operations", Value::Null), ("type", Value::from("legacy"))];
        db.create_document("transactions", document(&id, &[], &fields)).await.unwrap();
        let declined = send_json(&stack.platform, "PATCH", &format!("{path}/{id}"), &keyed, Some(&commit)).await;
        assert_eq!((declined.status, declined.kind()), (405, "general_not_implemented"), "{}", declined.raw);
        assert_eq!(status_of(&id).await.as_deref(), Some("pending"));
    }
    remove_databases("tx-compare");
}

/// Only the user who made a transaction may settle it; for anyone else it is not found. Two
/// rollbacks of the same transaction at once settle it once.
#[utopia_async::test]
async fn a_transaction_is_settled_by_its_owner_once() {
    let stack = serving("tx-settle").await;
    let path = TRANSACTIONS[0];
    let created = send_json(&stack.platform, "POST", path, &[ADA], Some(&json!({}))).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let target = format!("{path}/{}", created.body["$id"].as_str().unwrap());
    let refused = send_json(&stack.platform, "PATCH", &target, &[BOB], Some(&json!({"rollback": true}))).await;
    assert_eq!((refused.status, refused.kind()), (404, "transaction_not_found"), "{}", refused.raw);

    let body = json!({"rollback": true});
    let (a, b) = futures_util::join!(
        send_json(&stack.platform, "PATCH", &target, &[ADA], Some(&body)),
        send_json(&stack.platform, "PATCH", &target, &[ADA], Some(&body)),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 400], "{} / {}", a.raw, b.raw);
    let settled = stack.get(&target, &[ADA]).await;
    assert_eq!(settled.body["status"], "rolled_back");
    remove_databases("tx-settle");
}

/// The commit of staged creates, updates and deletes: written in order as one transaction, one
/// realtime event for each document, the transaction `committed`; a failing operation writes
/// nothing, marks the transaction `failed` and answers as PHP does.
#[utopia_async::test]
async fn staged_writes_are_committed_in_order() {
    let stack = serving("tx-commit").await;
    stage(&stack, "t1", "pending", &[], &[]).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let created = write(
        &stack,
        "POST",
        BOOKS,
        &keyed,
        json!({"documentId": "n1", "data": {"title": "Staged", "pages": 7}, "transactionId": "t1"}),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.raw);
    for (method, target, body) in [
        ("PATCH", format!("{BOOKS}/n1"), json!({"data": {"pages": 8}, "transactionId": "t1"})),
        ("PATCH", format!("{BOOKS}/b1"), json!({"data": {"title": "Dune Messiah"}, "transactionId": "t1"})),
        ("DELETE", format!("{BOOKS}/b2"), json!({"transactionId": "t1"})),
    ] {
        let staged = write(&stack, method, &target, &keyed, body).await;
        assert!(staged.status == 200 || staged.status == 204, "{method} {target}: {}", staged.raw);
    }
    support::settle().await;
    stack.sent.lock().unwrap().clear();

    let path = format!("{}/t1", TRANSACTIONS[0]);
    let committed = send_json(&stack.platform, "PATCH", &path, &keyed, Some(&json!({"commit": true}))).await;
    assert_eq!(committed.status, 200, "{}", committed.raw);
    assert_eq!(
        (committed.body["status"].clone(), committed.body["operations"].clone()),
        (json!("committed"), json!(4))
    );

    let listed = stack.get(BOOKS, &keyed).await;
    assert_eq!(ids(&listed), (owned(&["b1", "n1"]), 2), "{}", listed.raw);
    let books = |id: &str| format!("{BOOKS}/{id}");
    let (n1, b1) = (stack.get(&books("n1"), &keyed).await, stack.get(&books("b1"), &keyed).await);
    assert_eq!((n1.body["title"].clone(), n1.body["pages"].clone()), (json!("Staged"), json!(8)), "{}", n1.raw);
    assert_eq!((b1.body["title"].clone(), b1.body["pages"].clone()), (json!("Dune Messiah"), json!(412)), "{}", b1.raw);

    support::settle().await;
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    let events: Vec<String> =
        published.iter().map(|message| message["data"]["events"][0].as_str().unwrap_or_default().to_owned()).collect();
    assert_eq!(
        events,
        [
            "databases.legacy.collections.books.documents.n1.create",
            "databases.legacy.collections.books.documents.n1.update",
            "databases.legacy.collections.books.documents.b1.update",
            "databases.legacy.collections.books.documents.b2.delete",
        ],
        "{published:?}"
    );
    let payload = &published[0]["data"]["payload"];
    assert_eq!(
        (payload["$id"].clone(), payload["$databaseId"].clone(), payload["$collectionId"].clone()),
        (json!("n1"), json!("legacy"), json!("books"))
    );
    let queued = messages(&stack.sent, "LPUSH", "utopia-queue.queue.v1-deletes");
    assert_eq!(queued.last().unwrap()["payload"]["document"]["status"], "committed");

    // A commit that cannot finish writes nothing and fails the transaction.
    stage(
        &stack,
        "t2",
        "pending",
        &[],
        &[("update", Some("b1"), json!({"title": "Never"})), ("update", Some("ghost"), json!({"title": "Never"}))],
    )
    .await;
    let failed =
        send_json(&stack.platform, "PATCH", &format!("{}/t2", TRANSACTIONS[0]), &keyed, Some(&json!({"commit": true})))
            .await;
    assert_eq!((failed.status, failed.kind()), (404, "document_not_found"), "{}", failed.raw);
    let b1 = stack.get(&books("b1"), &keyed).await;
    assert_eq!(b1.body["title"], "Dune Messiah", "{}", b1.raw);
    let db = &stack.seeded.db;
    let stored = db.authorization().skip(db.get_document("transactions", "t2", Vec::new(), false)).await.unwrap();
    assert_eq!(stored.get("status").map(utopia_database::value::to_text).as_deref(), Some("failed"));

    // A delete clears the prior state. The second delete must fail and roll back the first.
    stage(&stack, "t3", "pending", &[], &[("delete", Some("b1"), json!({})), ("delete", Some("b1"), json!({}))]).await;
    let failed = write(&stack, "PATCH", &format!("{}/t3", TRANSACTIONS[0]), &keyed, json!({"commit": true})).await;
    assert_eq!((failed.status, failed.kind()), (404, "document_not_found"));
    assert_eq!(stack.get(&books("b1"), &keyed).await.body["title"], "Dune Messiah");
    remove_databases("tx-commit");
}

/// A transaction whose commit result is unknown keeps the status `committing`: it cannot be
/// settled or staged in again. A commit that fails is still `failed`.
#[utopia_async::test]
async fn a_commit_with_an_unknown_result_stays_committing() {
    let mut pools = pools_of("tx-unconfirmed", 1).await;
    let project = Arc::new(probe::Probe::new("project"));
    let pooled = Pooled(project.clone());
    let pool = utopia_pools::Pool::new(
        utopia_pools::Channel::new(),
        "database_db_main",
        1,
        move || {
            let pooled = pooled.clone();
            async move { Ok::<_, utopia_database::Error>(pooled) }
        },
        1.0,
    );
    pools.insert("database_db_main".into(), Connections { pool: pool.unwrap() });
    let seeded = support::seed(&pools).await;
    let redis = support::fake_redis(Default::default());
    let (platform, telemetry) = metered(&pools, redis, Arc::new(appwrite_core::platform::DefaultHooks)).await;
    let stack = Stack { platform, seeded, sent: Default::default() };
    transaction_collections(&stack.seeded.db).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let target = |id: &str| format!("{}/{id}", TRANSACTIONS[0]);

    let change = ("increment", Some("b1"), json!({"attribute": "pages", "value": 1}));
    stage(&stack, "t1", "pending", &[], std::slice::from_ref(&change)).await;
    // The claim commits first, then the staged operations.
    project.unconfirm_commit(2);
    let unknown = write(&stack, "PATCH", &target("t1"), &keyed, json!({"commit": true})).await;
    assert_eq!((unknown.status, unknown.kind()), (500, "general_unknown"), "{}", unknown.raw);
    let stored = stack.get(&target("t1"), &keyed).await;
    assert_eq!(stored.body["status"], "committing", "{}", stored.raw);

    for body in [json!({"commit": true}), json!({"rollback": true})] {
        let again = write(&stack, "PATCH", &target("t1"), &keyed, body).await;
        assert_eq!((again.status, again.kind()), (400, "transaction_not_ready"), "{}", again.raw);
    }
    let staging = json!({"data": {"title": "Late"}, "transactionId": "t1"});
    let staging = write(&stack, "PATCH", &format!("{BOOKS}/b1"), &keyed, staging).await;
    assert_eq!((staging.status, staging.kind()), (400, "transaction_not_ready"), "{}", staging.raw);
    let book = stack.get(&format!("{BOOKS}/b1"), &keyed).await;
    assert_eq!(book.body["pages"], 413, "{}", book.raw);

    stage(&stack, "t2", "pending", &[], &[change, ("update", Some("ghost"), json!({"title": "Never"}))]).await;
    let failed = write(&stack, "PATCH", &target("t2"), &keyed, json!({"commit": true})).await;
    assert_eq!((failed.status, failed.kind()), (404, "document_not_found"), "{}", failed.raw);
    assert_eq!(stack.get(&target("t2"), &keyed).await.body["status"], "failed");

    stage(&stack, "t3", "pending", &[], &[("update", Some("b1"), json!({"title": "Kept"}))]).await;
    let committed = write(&stack, "PATCH", &target("t3"), &keyed, json!({"commit": true})).await;
    assert_eq!(committed.status, 200, "{}", committed.raw);
    stage(&stack, "t4", "pending", &[], &[]).await;
    let rolled_back = write(&stack, "PATCH", &target("t4"), &keyed, json!({"rollback": true})).await;
    assert_eq!(rolled_back.status, 200, "{}", rolled_back.raw);
    let states = ["claimed", "unconfirmed", "claimed", "failed", "claimed", "committed"];
    assert_eq!(commit_states(&telemetry), states, "a refused commit and a rollback are not counted");
    remove_databases("tx-unconfirmed");
}

/// An edition that keeps each database on a server whose pool is full, while `full` is set.
struct FullServer {
    server: Arc<dyn utopia_database::Adapter>,
    full: Arc<AtomicBool>,
}

impl appwrite_core::platform::Hooks for FullServer {
    fn databases_db<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
        _database: &'a utopia_database::Document,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
        Box::pin(async move {
            if !self.full.load(SeqCst) {
                return Ok(None);
            }
            let (project, authorization) = (&context.project, context.authorization.clone());
            let databases = &context.state.databases;
            databases.dedicated(self.server.clone(), None, "full", "full", project, authorization).map(Some)
        })
    }
}

/// A commit that gets no connection for its staged operations writes nothing and ends `failed`, also
/// when that status cannot be stored at first. The caller gets the commit's own error, at once.
#[utopia_async::test]
async fn a_commit_without_a_connection_ends_failed() {
    let mut pools = pools_of("tx-no-connection", 1).await;
    let project = Arc::new(probe::Probe::new("project"));
    let pool = |name: &str, adapter: Arc<probe::Probe>| {
        let pooled = Pooled(adapter);
        let connect = move || {
            let pooled = pooled.clone();
            async move { Ok::<_, utopia_database::Error>(pooled) }
        };
        utopia_pools::Pool::new(utopia_pools::Channel::new(), name, 1, connect, 0.2).unwrap()
    };
    pools.insert("database_db_main".into(), Connections { pool: pool("database_db_main", project.clone()) });
    let connections = pool("full", Arc::new(probe::Probe::new("full")));
    let server = utopia_database::adapter::pool::Pool::new(connections.clone());
    server.warm().await.unwrap();
    let _taken = connections.pop().await.unwrap();
    let full = Arc::new(AtomicBool::new(false));
    let seeded = support::seed(&pools).await;
    let hooks = Arc::new(FullServer { server: Arc::new(server), full: full.clone() });
    let redis = support::fake_redis(Default::default());
    let (platform, telemetry) = metered(&pools, redis, hooks).await;
    let stack = Stack { platform, seeded, sent: Default::default() };
    transaction_collections(&stack.seeded.db).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let target = |id: &str| format!("{}/{id}", TRANSACTIONS[0]);
    // Once the claim is stored, the next `count` commits on the project's database fail.
    let lose = |count: usize| {
        let failing = project.clone();
        project.pause_next_commit(move || {
            Box::pin(async move {
                let lost = || utopia_database::Error::transaction("the connection no longer holds the transaction");
                failing.fail_commits((0..count).map(|_| lost()).collect());
            })
        });
    };
    let change = [("increment", Some("b1"), json!({"attribute": "pages", "value": 1}))];
    for id in ["t1", "t2"] {
        stage(&stack, id, "pending", &[], &change).await;
    }
    full.store(true, SeqCst);
    // A transaction is tried three times, so the first try to store `failed` fails.
    lose(3);
    let started = std::time::Instant::now();
    let refused = write(&stack, "PATCH", &target("t1"), &keyed, json!({"commit": true})).await;
    // The status's own failure would answer 400.
    assert!(refused.status >= 500, "{}", refused.raw);
    assert!(started.elapsed() < Duration::from_millis(900), "{:?}", started.elapsed());
    let mut status = stack.get(&target("t1"), &keyed).await.body["status"].clone();
    assert_eq!(status, "committing");
    for _ in 0..40 {
        if status == "failed" {
            break;
        }
        utopia_async::sleep(Duration::from_millis(100)).await;
        status = stack.get(&target("t1"), &keyed).await.body["status"].clone();
    }
    assert_eq!(status, "failed");
    assert_eq!(commit_states(&telemetry), ["claimed", "failed"]);

    // Test for FAILURE: `failed` can never be stored.
    lose(100);
    let started = std::time::Instant::now();
    let again = write(&stack, "PATCH", &target("t2"), &keyed, json!({"commit": true})).await;
    assert_eq!((again.status, again.kind()), (refused.status, refused.kind()), "{}", again.raw);
    assert!(started.elapsed() < Duration::from_millis(900), "{:?}", started.elapsed());
    assert_eq!(stack.get(&target("t2"), &keyed).await.body["status"], "committing");
    // No end is stored, so none is counted.
    assert_eq!(commit_states(&telemetry), ["claimed", "failed", "claimed"]);

    full.store(false, SeqCst);
    let book = stack.get(&format!("{BOOKS}/b1"), &keyed).await;
    assert_eq!(book.body["pages"], 412, "{}", book.raw);
    remove_databases("tx-no-connection");
}

/// An edition that notes the stored status of transaction `n` while the row `n` is read.
struct StatusDuringRead {
    db: utopia_database::Database,
    statuses: std::sync::Mutex<Vec<(String, String)>>,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for StatusDuringRead {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        if let utopia_database::event::Domain::DocumentRead { document, .. } = event
            && ["n1", "n2"].contains(&document.id())
        {
            let read = self.db.get_document("transactions", document.id(), Vec::new(), false);
            let transaction = self.db.authorization().skip(read).await?;
            let status = transaction.get("status").map(utopia_database::value::to_text).unwrap_or_default();
            self.statuses.lock().unwrap().push((document.id().to_owned(), status));
        }
        Ok(())
    }
}

/// An edition that adds a hook to each database it opens.
struct Watched<T>(Arc<T>);

impl<T: utopia_database::hook::Lifecycle + 'static> appwrite_core::platform::Hooks for Watched<T> {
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

/// Fails after the commit of a write to a collection whose name ends in `suffix`, when the purge of
/// its row is announced.
struct RefusedPurge {
    suffix: &'static str,
    calls: AtomicUsize,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for RefusedPurge {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        if let utopia_database::event::Domain::DocumentPurged { collection, .. } = event
            && collection.ends_with(self.suffix)
        {
            self.calls.fetch_add(1, SeqCst);
            return Err(utopia_database::Error::database("refused by the hook"));
        }
        Ok(())
    }
}

/// An edition that adds a hook to the project's database.
struct WatchedProject<T>(Arc<T>);

impl<T: utopia_database::hook::Lifecycle + 'static> appwrite_core::platform::Hooks for WatchedProject<T> {
    fn database(
        &self,
        _context: &appwrite_core::platform::Context,
        db: &utopia_database::Database,
    ) -> appwrite_core::Result<()> {
        db.add_hook(utopia_database::database::Hook::lifecycle(self.0.clone()))?;
        Ok(())
    }
}

/// A commit publishes its events before it answers: the cleanup, then each row's events in the order
/// of the operations. A rollback publishes its cleanup. Nothing is published again afterwards.
#[utopia_async::test]
async fn a_commit_publishes_its_events_before_it_answers() {
    let stack = serving("tx-events-first").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let changes = [
        ("update", Some("b1"), json!({"title": "first"})),
        ("create", Some("n1"), json!({"$id": "n1", "title": "second"})),
        ("delete", Some("b2"), json!({})),
    ];
    stage(&stack, "changed", "pending", &[], &changes).await;
    stage(&stack, "undone", "pending", &[], &changes).await;
    stage(&stack, "empty", "pending", &[], &[]).await;

    for (id, body, status, events) in [
        ("changed", json!({"commit": true}), "committed", 3),
        ("undone", json!({"rollback": true}), "rolled_back", 0),
        ("empty", json!({"commit": true}), "committed", 0),
    ] {
        stack.sent.lock().unwrap().clear();
        let target = format!("{}/{id}", TRANSACTIONS[0]);
        let settled = send_json(&stack.platform, "PATCH", &target, &keyed, Some(&body)).await;
        let answered = stack.sent.lock().unwrap().clone();
        assert_eq!(settled.status, 200, "{id}: {}", settled.raw);
        support::settle().await;
        let later = stack.sent.lock().unwrap().clone();

        for sent in [answered, later] {
            let sent: support::Arguments = Arc::new(std::sync::Mutex::new(sent));
            let cleanups = messages(&sent, "LPUSH", "utopia-queue.queue.v1-deletes");
            let [cleanup] = &cleanups[..] else { panic!("{id}: {cleanups:?}") };
            assert_eq!(cleanup["payload"]["document"]["status"], status, "{id}");
            let published = messages(&sent, "PUBLISH", "realtime");
            let names: Vec<_> = published
                .iter()
                .map(|message| message["data"]["events"][0].as_str().unwrap().rsplit('.').next().unwrap().to_owned())
                .collect();
            assert_eq!(names, ["update", "create", "delete"][..events], "{id}");
            let sent = sent.lock().unwrap();
            let place = |key: &str| sent.iter().position(|args| args.get(1).is_some_and(|name| name == key));
            if events > 0 {
                assert!(place("utopia-queue.queue.v1-deletes") < place("realtime"), "{id}");
            }
        }
    }
    remove_databases("tx-events-first");
}

/// What happens to a function's message.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    Panics,
    Refused,
    /// None is sent: the functions cannot be listed.
    Unlisted,
    /// It is taken once the broker is `released`.
    Waits,
}

/// A broker that takes every message but a function's.
struct Stuck {
    fault: Fault,
    /// The only function's message the fault concerns, counted from one. Zero for every one.
    only: AtomicUsize,
    released: AtomicBool,
    functions: AtomicUsize,
}

impl appwrite_core::queue::Broker for Stuck {
    fn publish<'a>(
        &'a self,
        queue: &'a str,
        _payload: &'a serde_json::Value,
    ) -> appwrite_core::platform::BoxFuture<'a, Result<(), appwrite_core::queue::PublishError>> {
        Box::pin(async move {
            if queue == "v1-functions" {
                let message = self.functions.fetch_add(1, SeqCst) + 1;
                if ![0, message].contains(&self.only.load(SeqCst)) {
                    return Ok(());
                }
                assert!(self.fault != Fault::Panics, "the broker panicked");
                if self.fault == Fault::Refused {
                    return Err("refused by the broker".into());
                }
                while !self.released.load(SeqCst) {
                    utopia_async::sleep(Duration::from_millis(10)).await;
                }
            }
            Ok(())
        })
    }
}

/// An edition whose jobs go to `Stuck`.
struct StuckEdition(Arc<Stuck>);

impl appwrite_core::platform::Hooks for StuckEdition {
    fn broker<'a>(
        &'a self,
        _config: &'a appwrite_core::config::Config,
    ) -> appwrite_core::platform::BoxFuture<
        'a,
        Result<Option<Arc<dyn appwrite_core::queue::Broker>>, appwrite_core::platform::BootError>,
    > {
        Box::pin(async { Ok(Some(self.0.clone() as Arc<dyn appwrite_core::queue::Broker>)) })
    }
}

/// A server whose functions listen to updates and whose broker is `Stuck`, with a staged update `t1`.
async fn stuck(
    test: &str,
    fault: Fault,
    port: u16,
    telemetry: Arc<MemoryTelemetry>,
) -> (Arc<appwrite_core::platform::State>, Arc<Stuck>, Stack) {
    let pools = pools_of(test, 1).await;
    let seeded = support::seed(&pools).await;
    if fault != Fault::Unlisted {
        let events = vec![Attribute::string("events", 256).array(true)];
        let functions = Collection::create("functions", "functions", events, vec![], None, true, Default::default());
        seeded.db.create_collection(functions.unwrap()).await.unwrap();
        let listener = document(
            "listener",
            &["any"],
            &[("events", support::strings(&["databases.*.collections.*.documents.*.update"]))],
        );
        seeded.db.create_document("functions", listener).await.unwrap();
    }
    let broker = Arc::new(Stuck {
        fault,
        only: AtomicUsize::new(0),
        released: AtomicBool::new(false),
        functions: AtomicUsize::new(0),
    });
    let sent = support::Arguments::default();
    let redis = support::recording_redis(Default::default(), sent.clone());
    let hooks = Arc::new(StuckEdition(broker.clone()));
    let cache = Arc::new(Memory::new());
    let configure = |config: &mut appwrite_core::config::Config| {
        config.port = port;
        config.create_readback_rate = 1.0;
    };
    let state = support::state_configured(&pools, cache, redis, None, "cloud", hooks, configure).await;
    let state = Arc::new(state.with_telemetry(telemetry));
    let platform = Platform::new(state.clone()).module(&appwrite_databases::Databases);
    let stack = Stack { platform, seeded, sent };
    transaction_collections(&stack.seeded.db).await;
    stage(&stack, "t1", "pending", &[], &[("update", Some("b1"), json!({"title": "stored"}))]).await;
    (state, broker, stack)
}

/// The commits whose events were sent, by how it ended and for how many seconds.
fn sent_events(telemetry: &MemoryTelemetry) -> Vec<(String, u64)> {
    let points = telemetry.points(Kind::Histogram, "databases.transactions.events.duration").unwrap_or_default();
    let point = |point: utopia_telemetry::Point| {
        let utopia_telemetry::Number::Float(seconds) = point.value else { panic!("{:?}", point.value) };
        let [(name, utopia_telemetry::Value::Str(result))] = &point.attributes[..] else {
            panic!("{:?}", point.attributes)
        };
        assert_eq!(*name, "result");
        (result.to_string(), seconds as u64)
    };
    points.into_iter().map(point).collect()
}

/// What the checks of committed rows found.
fn checks(telemetry: &MemoryTelemetry) -> Vec<String> {
    let points = telemetry.points(Kind::Counter, "databases.creates.readback").unwrap_or_default();
    let word = |point: utopia_telemetry::Point| {
        let word = point.attributes.into_iter().find(|(name, _)| name == "word").map(|(_, value)| value);
        let Some(utopia_telemetry::Value::Str(word)) = word else { panic!("{word:?}") };
        assert_eq!(point.value, utopia_telemetry::Number::Int(1));
        word.to_string()
    };
    points.into_iter().filter(|point| point.value != utopia_telemetry::Number::Int(0)).map(word).collect()
}

/// An answer waits for its commit's events for a limited time, and a failure to publish them does
/// not change it. The check of the row does not wait for them. What is still being sent counts as
/// the process's work, and is measured to its end.
#[utopia_async::test]
async fn a_commit_answers_when_its_events_cannot_be_published() {
    for (test, fault, result) in [
        ("tx-events-slow", Fault::Waits, "late"),
        ("tx-events-panic", Fault::Panics, "failed"),
        ("tx-events-refused", Fault::Refused, "failed"),
        ("tx-events-unlisted", Fault::Unlisted, "failed"),
    ] {
        let telemetry = Arc::new(MemoryTelemetry::new());
        let (state, broker, stack) = stuck(test, fault, 0, telemetry.clone()).await;
        let jobs = state.jobs.clone();
        let key = key(&["documents.read", "documents.write"]);
        let keyed = [("x-appwrite-key", key.as_str())];

        let target = format!("{}/t1", TRANSACTIONS[0]);
        let started = std::time::Instant::now();
        let settled = send_json(&stack.platform, "PATCH", &target, &keyed, Some(&json!({"commit": true}))).await;
        let waited = started.elapsed().as_secs();
        assert_eq!((settled.status, &settled.body["status"]), (200, &json!("committed")), "{test}: {}", settled.raw);
        let messages = usize::from(fault != Fault::Unlisted);
        assert_eq!(broker.functions.load(SeqCst), messages, "{test}");
        let waits = fault == Fault::Waits;
        assert!(if waits { (10..15).contains(&waited) } else { waited < 5 }, "{test}: {waited} s");

        let soon = || std::time::Instant::now() + Duration::from_secs(1);
        assert_eq!(jobs.finish(soon()).await, usize::from(waits), "{test}: still being sent");
        assert_eq!(sent_events(&telemetry).len(), usize::from(!waits), "{test}: measured at the end");
        assert_eq!(checks(&telemetry), ["match"], "{test}: checked beside the sending");
        broker.released.store(true, SeqCst);
        assert_eq!(jobs.finish(soon()).await, 0, "{test}");
        let measured = sent_events(&telemetry);
        let [(ended, seconds)] = &measured[..] else { panic!("{test}: {measured:?}") };
        assert_eq!((ended.as_str(), *seconds >= 10), (result, waits), "{test}: {seconds} s");
        assert_eq!(broker.functions.load(SeqCst), messages, "{test}: sent once");
        assert_eq!(checks(&telemetry), ["match"], "{test}: checked once");
        assert_eq!(stack.get(&target, &keyed).await.body["status"], "committed", "{test}");
        assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["title"], "stored", "{test}");
        remove_databases(test);
    }
}

/// A commit whose events could not all be sent logs once how many are missing: those that failed, and
/// those left when the process ends. One whose events were all sent logs nothing.
#[test]
fn a_commit_logs_how_many_of_its_events_were_not_sent() {
    let log = CommitLog::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    // With a single subscriber, another test's thread could turn a log line off for this one too.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    for (test, fault, only, missing) in [
        ("tx-unsent-none", Fault::Waits, 4, None),
        ("tx-unsent-one", Fault::Refused, 2, Some("unsent=1 sent=2")),
        ("tx-unsent-rest", Fault::Waits, 2, Some("unsent=2 sent=1")),
    ] {
        log.0.lock().unwrap().clear();
        let runtime = utopia_async::Builder::current_thread().build().unwrap();
        runtime.block_on(async {
            let (_state, broker, stack) = stuck(test, fault, 0, Arc::new(MemoryTelemetry::new())).await;
            broker.only.store(only, SeqCst);
            let updates = ["b1", "b2", "b1"].map(|id| ("update", Some(id), json!({"title": "stored"})));
            stage(&stack, "t3", "pending", &[], &updates).await;
            let key = key(&["documents.read", "documents.write"]);
            let keyed = [("x-appwrite-key", key.as_str())];
            let target = format!("{}/t3", TRANSACTIONS[0]);
            let body = json!({"commit": true});
            let commit = send_json(&stack.platform, "PATCH", &target, &keyed, Some(&body));
            let waits = only == 2 && fault == Fault::Waits;
            match utopia_async::timeout(Duration::from_secs(3), commit).await {
                Ok(answer) => assert!(!waits && answer.status == 200, "{test}: {}", answer.raw),
                Err(_) => assert!(waits, "{test}: no answer"),
            }
            assert_eq!(broker.functions.load(SeqCst), if waits { 2 } else { 3 }, "{test}");
        });
        // What still runs is dropped with the runtime, as at the end of a process.
        drop(runtime);
        let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        let lines = log.lines().filter(|line| line.contains("a commit's events were not all sent")).collect::<Vec<_>>();
        assert_eq!(lines.len(), usize::from(missing.is_some()), "{test}: {log}");
        if let Some(missing) = missing {
            let expected = format!("project=\"p1\" transaction=\"t3\" {missing}");
            assert!(lines[0].contains("ERROR") && lines[0].ends_with(&expected), "{test}: {}", lines[0]);
        }
        remove_databases(test);
    }
}

/// A server told to stop while a commit sends its events finishes sending them and answers.
#[utopia_async::test]
async fn a_stopping_server_sends_a_commits_events_and_answers() {
    use std::io::{Read, Write};

    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let telemetry = Arc::new(MemoryTelemetry::new());
    let (state, broker, stack) = stuck("tx-events-stop", Fault::Waits, port, telemetry.clone()).await;
    let stop = Arc::new(utopia_async::sync::Notify::new());
    let (serving, stopping) = (state.clone(), stop.clone());
    let service = stack.platform.clone().into_service();
    let server = utopia_async::spawn(async move {
        appwrite_core::process::serve_until(&serving, service, async move { stopping.notified().await }).await
    });

    let request = format!(
        "PATCH {}/t1 HTTP/1.1\r\nhost: localhost\r\nx-appwrite-project: p1\r\nx-appwrite-key: {}\r\n\
         content-type: application/json\r\ncontent-length: 15\r\nconnection: close\r\n\r\n{{\"commit\":true}}",
        TRANSACTIONS[0],
        key(&["documents.read", "documents.write"]),
    );
    let client = std::thread::spawn(move || {
        let connect = || std::net::TcpStream::connect(("127.0.0.1", port)).ok();
        let mut stream = (0..100)
            .find_map(|_| connect().or_else(|| (std::thread::sleep(Duration::from_millis(20)), None).1))
            .expect("the server listens");
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    });
    for _ in 0..500 {
        if broker.functions.load(SeqCst) == 1 {
            break;
        }
        utopia_async::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(broker.functions.load(SeqCst), 1, "the events are being sent");

    stop.notify_one();
    utopia_async::sleep(Duration::from_secs(1)).await;
    assert!(!client.is_finished() && !server.is_finished(), "the answer waits for the events");
    broker.released.store(true, SeqCst);
    utopia_async::timeout(Duration::from_secs(5), server).await.expect("the server stops").unwrap().unwrap();
    let answer = client.join().unwrap();
    assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("\"status\":\"committed\""), "{answer}");
    assert_eq!(broker.functions.load(SeqCst), 1, "sent once");
    assert_eq!(commit_states(&telemetry), ["claimed", "committed"]);
    assert_eq!(sent_events(&telemetry).iter().map(|sent| sent.0.as_str()).collect::<Vec<_>>(), ["sent"]);
    remove_databases("tx-events-stop");
}

/// An error raised after a commit changes no transaction's outcome, whether the staged operations
/// were committed or the transaction's status: each operation is written once, and its event, the
/// usage and the cleanup are sent once.
#[utopia_async::test]
async fn an_error_raised_after_a_commit_keeps_the_outcome() {
    for (test, project) in [("tx-after-replay", false), ("tx-after-claim", true)] {
        let pools = pools_of(test, 1).await;
        let seeded = support::seed(&pools).await;
        let suffix = if project { "transactions" } else { seeded.books.clone().leak() };
        let refused = Arc::new(RefusedPurge { suffix, calls: AtomicUsize::new(0) });
        let hooks: Arc<dyn appwrite_core::platform::Hooks> =
            if project { Arc::new(WatchedProject(refused.clone())) } else { Arc::new(Watched(refused.clone())) };
        let sent = support::Arguments::default();
        let redis = support::recording_redis(Default::default(), sent.clone());
        let (platform, telemetry) = metered(&pools, redis, hooks).await;
        let stack = Stack { platform, seeded, sent };
        transaction_collections(&stack.seeded.db).await;
        let key = key(&["documents.read", "documents.write"]);
        let keyed = [("x-appwrite-key", key.as_str())];
        let change = [("increment", Some("b1"), json!({"attribute": "pages", "value": 1}))];
        stage(&stack, "changed", "pending", &[], &change).await;
        stage(&stack, "undone", "pending", &[], &change).await;
        stage(&stack, "empty", "pending", &[], &[]).await;

        for (id, body, status) in [
            ("changed", json!({"commit": true}), "committed"),
            ("undone", json!({"rollback": true}), "rolled_back"),
            ("empty", json!({"commit": true}), "committed"),
        ] {
            let target = format!("{}/{id}", TRANSACTIONS[0]);
            let before = refused.calls.load(SeqCst);
            let settled = write(&stack, "PATCH", &target, &keyed, body).await;
            assert_eq!((settled.status, &settled.body["status"]), (200, &json!(status)), "{id}: {}", settled.raw);
            let failed = refused.calls.load(SeqCst) > before;
            assert_eq!(failed, project || id == "changed", "{test} {id}: the hook failed");
            assert_eq!(stack.get(&target, &keyed).await.body["status"], status, "{test} {id}");

            let usage = stack.usage().await;
            let writes = usage.iter().filter(|metric| metric.0 == "databases.operations.writes").map(|metric| metric.1);
            let changed = usize::from(id == "changed");
            assert_eq!(writes.collect::<Vec<_>>(), vec![1; changed], "{test} {id}: {usage:?}");
            assert_eq!(messages(&stack.sent, "PUBLISH", "realtime").len(), changed, "{test} {id}");
            let cleanups = messages(&stack.sent, "LPUSH", "utopia-queue.queue.v1-deletes");
            let [cleanup] = &cleanups[..] else { panic!("{test} {id}: {cleanups:?}") };
            assert_eq!(cleanup["payload"]["document"]["status"], status, "{test} {id}");
            stack.sent.lock().unwrap().clear();
        }
        assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["pages"], 413, "{test}");

        stage(&stack, "refused", "pending", &[], &[("create", Some("b1"), json!({"$id": "b1", "title": "x"}))]).await;
        let target = format!("{}/refused", TRANSACTIONS[0]);
        let refusal = write(&stack, "PATCH", &target, &keyed, json!({"commit": true})).await;
        assert_eq!((refusal.status, refusal.kind()), (409, "transaction_conflict"), "{test}: {}", refusal.raw);
        // Stored and counted by the first try: the next one would come a second later.
        let states = ["claimed", "committed", "claimed", "committed", "claimed", "failed"];
        assert_eq!(commit_states(&telemetry), states, "{test}");
        assert_eq!(stack.get(&target, &keyed).await.body["status"], "failed", "{test}");
        remove_databases(test);
    }
}

/// A commit stores its status before it prepares its events. When the status cannot be stored, the
/// events and the usage are sent all the same.
#[utopia_async::test]
async fn a_commit_stores_its_status_before_it_prepares_its_events() {
    let mut pools = pools_of("tx-status-first", 1).await;
    let project = Arc::new(probe::Probe::new("project"));
    let pooled = Pooled(project.clone());
    let connect = move || {
        let pooled = pooled.clone();
        async move { Ok::<_, utopia_database::Error>(pooled) }
    };
    let pool = utopia_pools::Pool::new(utopia_pools::Channel::new(), "database_db_main", 1, connect, 1.0).unwrap();
    pools.insert("database_db_main".into(), Connections { pool });
    let seeded = support::seed(&pools).await;
    let reads = Arc::new(StatusDuringRead { db: seeded.db.clone(), statuses: Default::default() });
    let sent = support::Arguments::default();
    let redis = support::recording_redis(Default::default(), sent.clone());
    let (platform, telemetry) = metered(&pools, redis, Arc::new(Watched(reads.clone()))).await;
    let stack = Stack { platform, seeded, sent };
    transaction_collections(&stack.seeded.db).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for (id, during, after) in [("n1", "committed", "committed"), ("n2", "committing", "committing")] {
        stage(&stack, id, "pending", &[], &[("create", Some(id), json!({"$id": id, "title": "Staged"}))]).await;
        if during == "committing" {
            // Once the claim and the row are stored, each of the three tries to store the status
            // fails, and each is a transaction the library tries three times.
            let (claim, row) = (project.clone(), project.clone());
            project.pause_next_commit(move || {
                Box::pin(async move {
                    claim.pause_next_commit(move || {
                        Box::pin(async move {
                            let lost = || utopia_database::Error::transaction("the connection was lost");
                            row.fail_commits((0..9).map(|_| lost()).collect());
                        })
                    });
                })
            });
        }
        let target = format!("{}/{id}", TRANSACTIONS[0]);
        let committed = write(&stack, "PATCH", &target, &keyed, json!({"commit": true})).await;
        assert_eq!((committed.status, &committed.body["status"]), (200, &json!("committed")), "{}", committed.raw);
        assert_eq!(std::mem::take(&mut *reads.statuses.lock().unwrap()), [(id.to_owned(), during.to_owned())]);
        assert_eq!(stack.get(&target, &keyed).await.body["status"], after, "{id}");

        let usage = stack.usage().await;
        assert!(usage.iter().any(|metric| metric.0 == "databases.operations.writes" && metric.1 == 1), "{usage:?}");
        let published = messages(&stack.sent, "PUBLISH", "realtime");
        assert_eq!(published.len(), 1, "{published:?}");
        let event = format!("databases.legacy.collections.books.documents.{id}.create");
        assert_eq!(published[0]["data"]["events"][0], event);
        stack.sent.lock().unwrap().clear();
    }
    assert_eq!(commit_states(&telemetry), ["claimed", "committed", "claimed"]);
    remove_databases("tx-status-first");
}

/// The writer can commit without reading the document. Only the reader gets the realtime event.
#[utopia_async::test]
async fn a_write_only_commit_publishes_to_the_reader() {
    let stack = serving("tx-write-only").await;
    grant(&stack.seeded, "books", &["create(\"users\")", "read(\"user:u2\")"]).await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    assert_eq!(created.status, 201);
    let id = created.body["$id"].as_str().unwrap();
    let body = json!({"documentId":"b3","data":{"title":"New"},"permissions":[],"transactionId":id});
    let staged = write(&stack, "POST", BOOKS, &[ADA], body).await;
    assert_eq!(staged.status, 201);
    support::settle().await;
    stack.sent.lock().unwrap().clear();

    let path = format!("{}/{id}", TRANSACTIONS[0]);
    let committed = write(&stack, "PATCH", &path, &[ADA], json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed");
    let target = format!("{BOOKS}/b3");
    assert_eq!(stack.get(&target, &[ADA]).await.status, 404);
    assert_eq!(stack.get(&target, &[BOB]).await.body["title"], "New");

    support::settle().await;
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["roles"], json!(["user:u2"]));
    assert_eq!(published[0]["data"]["events"][0], "databases.legacy.collections.books.documents.b3.create");
    assert_eq!(published[0]["data"]["payload"]["title"], "New");
    remove_databases("tx-write-only");
}

/// Only Ada can read n1. Bob can delete it without gaining read access.
#[utopia_async::test]
async fn a_write_only_delete_publishes_the_snapshot_only_to_the_reader() {
    let stack = serving("tx-delete-only").await;
    grant(&stack.seeded, "notes", &["delete(\"user:u2\")"]).await;
    let target = "/v1/databases/legacy/collections/notes/documents/n1";
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    assert_eq!(stack.get(target, &[BOB]).await.status, 404);

    // Stage with a key so the staging read succeeds. Commit as each transaction's owner.
    for owner in [ADA, BOB] {
        let created = write(&stack, "POST", TRANSACTIONS[0], &[owner], json!({})).await;
        assert_eq!(created.status, 201);
        let id = created.body["$id"].as_str().unwrap();
        let staged = write(&stack, "DELETE", target, &keyed, json!({"transactionId": id})).await;
        assert_eq!(staged.status, 204);
        support::settle().await;
        stack.sent.lock().unwrap().clear();

        let path = format!("{}/{id}", TRANSACTIONS[0]);
        let result = write(&stack, "PATCH", &path, &[owner], json!({"commit": true})).await;
        support::settle().await;
        let published = messages(&stack.sent, "PUBLISH", "realtime");
        if owner == ADA {
            assert_eq!((result.status, result.kind()), (401, "user_unauthorized"));
            assert!(published.is_empty());
            assert_eq!(stack.get(target, &[ADA]).await.body["text"], "Ada's");
            continue;
        }

        assert_eq!(result.body["status"], "committed");
        assert_eq!(stack.get(target, &keyed).await.status, 404);
        assert_eq!(published.len(), 1);
        assert_eq!(published[0]["roles"], json!(["user:u1"]));
        assert_eq!(published[0]["data"]["events"][0], "databases.legacy.collections.notes.documents.n1.delete");
        let payload = &published[0]["data"]["payload"];
        assert_eq!(payload["$id"], "n1");
        assert_eq!(payload["text"], "Ada's");
    }
    remove_databases("tx-delete-only");
}

/// Replay the staged log through the HTTP commit route. A dependent upsert must
/// keep the preceding increment, and all four events carry the final stored row.
#[utopia_async::test]
async fn commit_replays_upserts_and_numeric_changes_in_order() {
    let stack = serving("tx-commit-changes").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    stage(
        &stack,
        "changes",
        "pending",
        &[],
        &[
            ("upsert", Some("b3"), json!({"title":"First","pages":7})),
            ("increment", Some("b3"), json!({"column":"pages","value":3,"max":10})),
            ("upsert", Some("b3"), json!({"title":"Last"})),
            ("decrement", Some("b3"), json!({"attribute":"pages","min":9})),
        ],
    )
    .await;
    let path = format!("{}/changes", TRANSACTIONS[0]);
    let committed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed");
    assert_eq!(committed.body["operations"], 4);
    let book = stack.get(&format!("{BOOKS}/b3"), &keyed).await;
    assert_eq!(book.body["title"], "Last");
    assert_eq!(book.body["pages"], 9);
    support::settle().await;
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    assert_eq!(published.len(), 4);
    for event in published {
        assert_eq!(event["data"]["events"][0], "databases.legacy.collections.books.documents.b3.update");
        assert_eq!(event["data"]["payload"]["pages"], 9);
    }
    // A later operation that requires PHP must leave even the first write unclaimed.
    stage(
        &stack,
        "grants",
        "pending",
        &[],
        &[("increment", Some("b3"), json!({"attribute":"pages"})), ("upsert", Some("b3"), json!({"$permissions":[]}))],
    )
    .await;
    let path = format!("{}/grants", TRANSACTIONS[0]);
    let declined = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(declined.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("transactionPermissions"));
    assert_eq!(stack.get(&path, &keyed).await.body["status"], "pending");
    assert_eq!(stack.get(&format!("{BOOKS}/b3"), &keyed).await.body["pages"], 9);
    remove_databases("tx-commit-changes");
}

#[utopia_async::test]
async fn numeric_commit_errors_roll_back_upserts_without_events() {
    let stack = serving("tx-commit-bounds").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    for (api, id, action, data, kind) in [
        (0, "max", "increment", json!({"attribute":"pages","max":412}), "attribute_limit_exceeded"),
        (1, "min", "decrement", json!({"column":"pages","min":412}), "column_limit_exceeded"),
        (1, "type", "increment", json!({"column":"title"}), "attribute_type_invalid"),
        (1, "zero", "increment", json!({"column":"pages","value":0}), "general_argument_invalid"),
        (0, "field", "increment", json!({"column":"absent"}), "attribute_not_found"),
        (1, "column", "decrement", json!({"attribute":"absent"}), "column_not_found"),
    ] {
        stage(
            &stack,
            id,
            "pending",
            &[],
            &[("upsert", Some("b1"), json!({"title":"Never"})), (action, Some("b1"), data)],
        )
        .await;
        let path = format!("{}/{id}", TRANSACTIONS[api]);
        let failed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
        assert_eq!(failed.kind(), kind);
        if id == "type" {
            assert_eq!(failed.body["message"], "Column \"title\" is not a number");
        }
        let book = stack.get(&format!("{BOOKS}/b1"), &keyed).await;
        assert_eq!(book.body["title"], "Dune");
        assert_eq!(book.body["pages"], 412);
        assert_eq!(stack.get(&path, &keyed).await.body["status"], "failed");
    }
    stage(&stack, "missing", "pending", &[], &[("increment", Some("gone"), json!({"column":"absent"}))]).await;
    let path = format!("{}/missing", TRANSACTIONS[1]);
    let missing = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(missing.kind(), "row_not_found");
    support::settle().await;
    assert!(messages(&stack.sent, "PUBLISH", "realtime").is_empty());
    remove_databases("tx-commit-bounds");
}

#[utopia_async::test]
async fn a_missing_counter_does_not_reveal_an_unreadable_document() {
    let stack = serving("tx-private-counter").await;
    let created = write(&stack, "POST", TRANSACTIONS[0], &[BOB], json!({})).await;
    assert_eq!(created.status, 201);
    let id = created.body["$id"].as_str().unwrap();
    let target = "/v1/databases/legacy/collections/notes/documents/n1";
    assert_eq!(stack.get(target, &[BOB]).await.status, 404);
    let staged =
        write(&stack, "PATCH", &format!("{target}/absent/increment"), &[BOB], json!({"transactionId":id})).await;
    assert_eq!(staged.status, 200);
    let path = format!("{}/{id}", TRANSACTIONS[0]);
    let failed = write(&stack, "PATCH", &path, &[BOB], json!({"commit":true})).await;
    assert_eq!((failed.status, failed.kind()), (404, "document_not_found"));
    assert_eq!(stack.get(target, &[ADA]).await.body["text"], "Ada's");
    remove_databases("tx-private-counter");
}

/// Bulk writes that leave a collection's relationships alone are staged here; PHP commits them.
#[utopia_async::test]
async fn bulk_operations_of_a_collection_with_relationships_are_staged() {
    let stack = support::ready_stack("tx-stage-bulk-related", "self-hosted").await;
    transaction_collections(&stack.seeded.db).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let created = write(&stack, "POST", TRANSACTIONS[0], &[ADA], json!({})).await;
    let id = created.body["$id"].as_str().unwrap();
    let operations: Vec<_> = [
        ("bulkUpdate", json!({"queries":[title_prefix()],"data":{"title":"Hi"}})),
        ("bulkUpsert", json!([{"$id":"p1","title":"Hi"}])),
        ("bulkDelete", json!({"queries":[title_prefix()]})),
    ]
    .into_iter()
    .map(|(action, data)| json!({"action":action,"databaseId":"legacy","collectionId":"posts","data":data}))
    .collect();
    let target = format!("{}/{id}/operations", TRANSACTIONS[0]);
    let answer = write(&stack, "POST", &target, &keyed, json!({"operations":operations})).await;
    assert_eq!(answer.status, 201, "{}", answer.raw);
    assert_eq!(staged(&stack, id).await, (3, 3));

    let posts = "/v1/databases/legacy/collections/posts/documents";
    let body = json!({"data":{"title":"Hi"},"transactionId":id});
    let answer = write(&stack, "PATCH", posts, &keyed, body).await;
    assert_eq!((answer.status, answer.body["total"].clone()), (200, json!(0)), "{}", answer.raw);
    assert_eq!(staged(&stack, id).await, (4, 4));
    remove_databases("tx-stage-bulk-related");
}

/// PHP keeps each bulk create's original payload, even when a later operation
/// updates the same row. Two staged operations here account for three writes.
#[utopia_async::test]
async fn bulk_create_commit_keeps_snapshots_and_counts_rows() {
    let stack = serving("tx-commit-bulk").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    stage(
        &stack,
        "batch",
        "pending",
        &[],
        &[
            (
                "bulkCreate",
                None,
                json!([{"$id":"b3","title":"First","pages":7},{"$id":"b4","title":"Second","pages":8}]),
            ),
            ("upsert", Some("b3"), json!({"title":"Edited"})),
        ],
    )
    .await;
    let path = format!("{}/batch", TRANSACTIONS[0]);
    let committed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed");
    assert_eq!(committed.body["operations"], 2);
    let writes: Vec<_> =
        stack.usage().await.into_iter().filter(|m| m.0 == "databases.operations.writes").map(|m| m.1).collect();
    assert_eq!(writes, [3]);
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    assert_eq!(published.len(), 3);
    for (event, (suffix, title)) in
        published.iter().zip([("b3.create", "First"), ("b4.create", "Second"), ("b3.update", "Edited")])
    {
        assert_eq!(event["data"]["events"][0], format!("databases.legacy.collections.books.documents.{suffix}"));
        assert_eq!(event["data"]["payload"]["title"], title);
    }
    let edited = stack.get(&format!("{BOOKS}/b3"), &keyed).await;
    assert_eq!(edited.body["title"], "Edited");
    assert_eq!(edited.body["pages"], 7);
    assert_eq!(stack.get(&format!("{BOOKS}/b4"), &keyed).await.body["title"], "Second");
    remove_databases("tx-commit-bulk");
}

#[utopia_async::test]
async fn failure_after_bulk_create_rolls_back_every_row_and_event() {
    let stack = serving("tx-bulk-rollback").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    stage(
        &stack,
        "batch",
        "pending",
        &[],
        &[
            ("bulkCreate", None, json!([{"$id":"b3","title":"First"},{"$id":"b4","title":"Second"}])),
            ("delete", Some("absent"), json!({})),
        ],
    )
    .await;
    let path = format!("{}/batch", TRANSACTIONS[1]);
    let refused = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(refused.kind(), "row_not_found");
    assert_eq!(stack.get(&path, &keyed).await.body["status"], "failed");
    for id in ["b3", "b4"] {
        assert_eq!(stack.get(&format!("{BOOKS}/{id}"), &keyed).await.status, 404);
    }
    assert!(!stack.usage().await.iter().any(|m| m.0 == "databases.operations.writes"));
    assert!(messages(&stack.sent, "PUBLISH", "realtime").is_empty());
    remove_databases("tx-bulk-rollback");
}

#[derive(Clone, Default)]
struct CommitLog(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for CommitLog {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Both causes answer the same conflict; the log tells them apart. Another refusal logs its type.
#[utopia_async::test]
async fn a_refused_commit_logs_its_cause() {
    let stack = serving("tx-refused-cause").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    stage(&stack, "taken", "pending", &[], &[("create", Some("b1"), json!({"title":"Second"}))]).await;
    stage(&stack, "stale", "pending", &[], &[("update", Some("b1"), json!({"title":"Edited"}))]).await;
    stage(&stack, "absent", "pending", &[], &[("update", Some("absent"), json!({"title":"Edited"}))]).await;
    // Move past the millisecond in which the operation was staged.
    utopia_async::sleep(Duration::from_millis(5)).await;
    let mut patch = utopia_database::Document::default();
    patch.put("title", Value::from("Concurrent"));
    let db = &stack.seeded.db;
    db.authorization().skip(db.update_document(&stack.seeded.books, "b1", patch)).await.unwrap();

    let log = CommitLog::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    // With a single subscriber, another test's thread could turn a log line off for this one too.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    for (id, kind, cause) in [
        ("taken", "transaction_conflict", Some("duplicate")),
        ("stale", "transaction_conflict", Some("changed")),
        ("absent", "document_not_found", None),
    ] {
        log.0.lock().unwrap().clear();
        let path = format!("{}/{id}", TRANSACTIONS[0]);
        let refused = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
        assert_eq!(refused.kind(), kind, "{id}");
        assert_eq!(stack.get(&path, &keyed).await.body["status"], "failed", "{id}");
        let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<_> = text.lines().filter(|line| line.contains("database commit refused")).collect();
        assert_eq!(lines.len(), 1, "{id}: {lines:?}");
        let fields = ["project=\"p1\"".to_owned(), format!("error=\"{kind}\"")];
        assert!(fields.iter().all(|field| lines[0].contains(field.as_str())), "{id}: {lines:?}");
        let logged = cause.map(|cause| format!("cause=\"{cause}\""));
        assert_eq!(lines[0].contains("cause="), logged.is_some(), "{id}: {lines:?}");
        assert!(logged.is_none_or(|cause| lines[0].contains(&cause)), "{id}: {lines:?}");
    }
    remove_databases("tx-refused-cause");
}

/// Only rows written earlier in this transaction may bypass the upsert timestamp check.
#[utopia_async::test]
async fn bulk_upserts_check_independent_rows_and_keep_dependent_fields() {
    let stack = serving("tx-commit-bulk-upsert").await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let operations = [
        ("bulkCreate", None, json!([{"$id":"b3","title":"First","pages":7}])),
        (
            "bulkUpsert",
            None,
            json!([
                {"$id":"b3","title":"Edited"},
                {"$id":"b1","title":"Changed"},
                {"$id":"b4","title":"New","pages":9}
            ]),
        ),
    ];
    stage(&stack, "stale", "pending", &[], &operations).await;
    let db = &stack.seeded.db;
    // Move past the millisecond in which the operation was staged.
    utopia_async::sleep(Duration::from_millis(5)).await;
    let mut patch = utopia_database::Document::default();
    patch.put("title", Value::from("Concurrent"));
    db.authorization().skip(db.update_document(&stack.seeded.books, "b1", patch)).await.unwrap();
    let path = format!("{}/stale", TRANSACTIONS[0]);
    let conflict = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(conflict.kind(), "transaction_conflict");
    assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["title"], "Concurrent");
    for id in ["b3", "b4"] {
        assert_eq!(stack.get(&format!("{BOOKS}/{id}"), &keyed).await.status, 404);
    }
    assert!(!stack.usage().await.iter().any(|m| m.0 == "databases.operations.writes"));
    assert!(messages(&stack.sent, "PUBLISH", "realtime").is_empty());

    stage(&stack, "fresh", "pending", &[], &operations).await;
    let path = format!("{}/fresh", TRANSACTIONS[0]);
    let committed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed");
    let writes: Vec<_> =
        stack.usage().await.into_iter().filter(|m| m.0 == "databases.operations.writes").map(|m| m.1).collect();
    assert_eq!(writes, [4]);
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    assert_eq!(published.len(), 4);
    for (event, (suffix, title)) in published.iter().zip([
        ("b3.create", "First"),
        ("b3.upsert", "Edited"),
        ("b1.upsert", "Changed"),
        ("b4.upsert", "New"),
    ]) {
        assert_eq!(event["data"]["events"][0], format!("databases.legacy.collections.books.documents.{suffix}"));
        assert_eq!(event["data"]["payload"]["title"], title);
    }
    let edited = stack.get(&format!("{BOOKS}/b3"), &keyed).await;
    assert_eq!(edited.body["title"], "Edited");
    assert_eq!(edited.body["pages"], 7);

    for (id, rows) in [
        ("grants", json!([{"$id":"b1","$permissions":[]} ])),
        ("duplicate", json!([{"$id":"b1"},{"$id":"b1"}])),
        ("unnamed", json!([{"title":"Missing ID"}])),
    ] {
        stage(
            &stack,
            id,
            "pending",
            &[],
            &[("update", Some("b1"), json!({"title":"Never"})), ("bulkUpsert", None, rows)],
        )
        .await;
        let path = format!("{}/{id}", TRANSACTIONS[0]);
        let declined = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
        let reason = if id == "grants" { "transactionPermissions" } else { "transaction" };
        assert_eq!(declined.headers["x-appwrite-unported-reason"], reason, "{id}");
        assert_eq!(stack.get(&path, &keyed).await.body["status"], "pending");
        assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["title"], "Changed");
    }
    remove_databases("tx-commit-bulk-upsert");
}

#[utopia_async::test]
async fn bulk_delete_checks_independent_rows_and_emits_only_deleted_snapshots() {
    check_filtered_write("tx-commit-bulk-delete", "bulkDelete").await;
}

#[utopia_async::test]
async fn bulk_update_checks_independent_rows_and_preserves_untouched_fields() {
    check_filtered_write("tx-commit-bulk-update", "bulkUpdate").await;
}

async fn check_filtered_write(test: &str, action: &str) {
    let stack = serving(test).await;
    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let filter = json!({"method":"equal","attribute":"$id","values":["b1","b3","absent"]}).to_string();
    let mut data = json!({"queries":[filter]});
    if action == "bulkUpdate" {
        data["data"] = json!({"title":"Edited"});
    }
    let operations = [("bulkCreate", None, json!([{"$id":"b3","title":"First","pages":7}])), (action, None, data)];
    stage(&stack, "stale", "pending", &[], &operations).await;
    utopia_async::sleep(Duration::from_millis(5)).await;
    let db = &stack.seeded.db;
    let mut patch = utopia_database::Document::default();
    patch.put("title", Value::from("Concurrent"));
    db.authorization().skip(db.update_document(&stack.seeded.books, "b1", patch)).await.unwrap();
    let path = format!("{}/stale", TRANSACTIONS[0]);
    let conflict = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!((conflict.status, conflict.kind()), (409, "transaction_conflict"));
    assert_eq!(stack.get(&path, &keyed).await.body["status"], "failed");
    assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["title"], "Concurrent");
    assert_eq!(stack.get(&format!("{BOOKS}/b3"), &keyed).await.status, 404);
    assert!(!stack.usage().await.iter().any(|m| m.0 == "databases.operations.writes"));
    assert!(messages(&stack.sent, "PUBLISH", "realtime").is_empty());

    stage(&stack, "fresh", "pending", &[], &operations).await;
    let path = format!("{}/fresh", TRANSACTIONS[0]);
    let committed = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
    assert_eq!(committed.body["status"], "committed");
    let writes: Vec<_> =
        stack.usage().await.into_iter().filter(|m| m.0 == "databases.operations.writes").map(|m| m.1).collect();
    assert_eq!(writes, [3]);
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    assert_eq!(published.len(), 3);
    assert_eq!(published[0]["data"]["events"][0], "databases.legacy.collections.books.documents.b3.create");
    assert_eq!(published[0]["data"]["payload"]["title"], "First");
    for (id, title, pages) in [("b1", "Concurrent", 412), ("b3", "First", 7)] {
        let row = stack.get(&format!("{BOOKS}/{id}"), &keyed).await;
        let (suffix, expected) = if action == "bulkUpdate" {
            assert_eq!(row.body["title"], "Edited");
            assert_eq!(row.body["pages"], pages);
            ("update", "Edited")
        } else {
            assert_eq!(row.status, 404);
            ("delete", title)
        };
        let name = format!("databases.legacy.collections.books.documents.{id}.{suffix}");
        assert!(
            published[1..]
                .iter()
                .any(|event| event["data"]["events"][0] == name && event["data"]["payload"]["title"] == expected)
        );
    }
    for (id, mut data) in [
        ("missing", json!({})),
        ("empty", json!({"queries":[]})),
        ("invalid", json!({"queries":["invalid"]})),
        (
            "oversize",
            json!({"queries":[json!({"method":"equal","attribute":"$id","values":vec!["b2"; 1001]}).to_string()]}),
        ),
        ("unfiltered", json!({"queries":[json!({"method":"limit","values":[1]}).to_string()]})),
    ] {
        if action == "bulkUpdate" {
            data["data"] = json!({"title":"Never"});
        }
        stage(&stack, id, "pending", &[], &[(action, None, data)]).await;
        let path = format!("{}/{id}", TRANSACTIONS[0]);
        let declined = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
        assert_eq!(declined.headers["x-appwrite-unported-reason"], "transaction");
        assert_eq!(stack.get(&path, &keyed).await.body["status"], "pending");
    }
    assert_eq!(stack.get(&format!("{BOOKS}/b2"), &keyed).await.body["title"], "Emma");
    if action == "bulkUpdate" {
        for (id, patch) in
            [("blank", json!({})), ("grants", json!({"$permissions":[]})), ("metadata", json!({"$id":"b2"}))]
        {
            stage(&stack, id, "pending", &[], &[(action, None, json!({"queries":[filter],"data":patch}))]).await;
            let path = format!("{}/{id}", TRANSACTIONS[0]);
            let declined = write(&stack, "PATCH", &path, &keyed, json!({"commit":true})).await;
            let reason = if id == "grants" { "transactionPermissions" } else { "transaction" };
            assert_eq!(declined.headers["x-appwrite-unported-reason"], reason, "{id}");
            assert_eq!(stack.get(&path, &keyed).await.body["status"], "pending");
        }
    }
    remove_databases(test);
}
