//! `GET .../documents/:documentId?transactionId=` as its callers see it: the document as the
//! transaction's staged operations leave it (`TransactionState::getDocument()`), with the
//! transaction checks of `Get.php:109-124`.

mod support;

use serde_json::json;
use support::{ADA, BOB, Stack, document, key, remove_databases, stack};
use utopia_database::{Attribute, Collection, Query, Value};

const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";

/// `projects.php`'s `transactions` and `transactionLogs`, in the project's database.
async fn transactions(stack: &Stack) {
    let db = &stack.seeded.db;
    let mut data = Attribute::string("data", 5_000_000);
    data.filters.push("json".to_owned());
    for (id, attributes) in [
        (
            "transactions",
            vec![
                Attribute::string("status", 16),
                Attribute::integer("operations"),
                Attribute::string("expiresAt", 64),
                Attribute::string("type", 32),
            ],
        ),
        (
            "transactionLogs",
            vec![
                Attribute::string("transactionInternalId", 255),
                Attribute::string("databaseInternalId", 255),
                Attribute::string("collectionInternalId", 255),
                Attribute::string("documentId", 255),
                Attribute::string("action", 32),
                data,
            ],
        ),
    ] {
        db.create_collection(Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap())
            .await
            .unwrap();
    }
}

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
    stage_in(stack, &collection, id, status, readers, operations).await;
}

/// As `stage()`, with the operations staged in the collection of sequence `collection`.
async fn stage_in(
    stack: &Stack,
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
            ("databaseInternalId", Value::from(stack.seeded.legacy.as_str())),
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
    transactions(&stack).await;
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
/// stored one it merges. A bulk create stages each document by its `$id`.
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
/// list over staged rows, and any aggregation or `groupBy` within a transaction, still goes to PHP.
#[utopia_async::test]
async fn lists_where_nothing_is_staged_read_the_stored_rows() {
    let stack = serving("tx-lists").await;
    stage(&stack, "empty", "pending", &[], &[]).await;
    stage_in(&stack, "999999", "elsewhere", "pending", &[], &[("update", Some("x1"), json!({"title": "Other"}))]).await;
    stage(&stack, "done", "committed", &[], &[("update", Some("b1"), json!({"title": "Never"}))]).await;
    stage(&stack, "here", "pending", &[], &[("update", Some("b1"), json!({"title": "Staged"}))]).await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];

    let plain = stack.get(BOOKS, &keyed).await;
    assert_eq!(plain.status, 200, "{}", plain.raw);
    assert!(plain.body["total"].as_i64().unwrap() > 0, "{}", plain.raw);
    for transaction in ["empty", "elsewhere", "done"] {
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

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}
