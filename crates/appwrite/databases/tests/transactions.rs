//! `GET .../documents/:documentId?transactionId=` as its callers see it: the document as the
//! transaction's staged operations leave it (`TransactionState::getDocument()`), with the
//! transaction checks of `Get.php:109-124`; and the transactions' own create, get and delete
//! (`Http/Databases/Transactions`), whose cases mirror `tests/e2e/Services/Databases/Transactions`.

mod support;

use serde_json::json;
use support::{
    ADA, Answer, BOB, Stack, document, key, messages, remove_databases, send_json, stack, transaction_collections,
};
use utopia_database::{Query, Value};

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

/// What Rust does not replay as PHP does goes to PHP: queries, collections with relationships,
/// bulk updates and deletes, an update after a delete, and increments of values that are not
/// plain numbers.
#[utopia_async::test]
async fn unported_transaction_reads_go_to_php() {
    let stack = serving("tx-unported").await;
    stage(&stack, "bulk", "pending", &[], &[("bulkUpdate", None, json!({"queries": [], "data": {"title": "x"}}))])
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
/// served from the list cache. A key naming a missing transaction is refused as not found; a
/// list over rows staged by a bulk delete, and any aggregation or `groupBy` within a transaction, still
/// goes to PHP.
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
    stage(&stack, "here", "pending", &[], &[("bulkDelete", None, json!({"queries": []}))]).await;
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
    let cases: [(&[&str], &[&str], i64); 6] = [
        // No order: `orders()` (`:442-459`) adds `$sequence` ascending; `sortKey()` (`:523-538`)
        // puts the pending `n1` ([2, 0, 0]) after every stored row ([1, sequence, 0]). Total
        // (`:259`): 3 counted - 2 stored staged rows (b1, b2) + 2 matching (n1, b1) = 3.
        (&[], &["b1", "b3", "n1"], 3),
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
    remove_databases("tx-bulk-lists");
}

/// `resolveStaged()` reads the stored copies of the staged rows in batches of as many IDs as a
/// query takes: a list over more staged rows than that is served, its total counting them all.
#[utopia_async::test]
async fn lists_over_more_staged_rows_than_a_query_takes() {
    let stack = serving("tx-many").await;
    let rows: Vec<serde_json::Value> =
        (0..5001).map(|i| json!({"$id": format!("m{i}"), "title": "M", "pages": i})).collect();
    stage(&stack, "t1", "pending", &[], &[("bulkCreate", None, serde_json::Value::Array(rows))]).await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let listed = stack.get(&listing("t1", &[r#"{"method":"limit","values":[2]}"#]), &keyed).await;
    assert_eq!((listed.status, listed.body["total"].clone()), (200, json!(5003)), "{}", listed.raw);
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
    stage(&stack, "bulk", "pending", &[], &[("bulkUpdate", None, json!({"queries": [], "data": {"title": "x"}}))])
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
    let stack = serving("tx-staged-rows").await;
    // `people`'s table is `database_<tables>_collection_<people>`.
    let table = stack.seeded.people.clone();
    let mut parts = table.split('_');
    let (database, collection) = (parts.nth(1).unwrap().to_owned(), parts.nth(1).unwrap().to_owned());
    let operations =
        [("update", Some("r1"), json!({"name": "Grace"})), ("create", Some("r2"), json!({"$id": "r2", "name": "Lin"}))];
    stage_in(&stack, &database, &collection, "rows", "pending", &[], &operations).await;
    let key = key(&["rows.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let order = urlencode(r#"{"method":"orderAsc","attribute":"name"}"#);
    let target = format!("/v1/tablesdb/tables/tables/people/rows?transactionId=rows&queries[]={order}");
    let listed = stack.get(&target, &keyed).await;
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
