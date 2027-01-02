//! Staged operations whose data is stored sealed (`StagedData`): they read and commit as the ones
//! stored as they are, and both can be in one transaction.
//!
//! On its own in this file: `_APP_OPENSSL_KEY_V1` is read from the environment once per process.

mod support;

use serde_json::json;
use support::{document, key, remove_databases, send_json, stack, transaction_collections};
use utopia_database::Value;

const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";

#[utopia_async::test]
async fn sealed_operations_read_and_commit_as_the_ones_stored_as_they_are() {
    // SAFETY: the only test of this process, before anything else reads the environment.
    unsafe { std::env::set_var("_APP_OPENSSL_KEY_V1", "server-key") };
    let stack = stack("tx-sealed").await;
    let db = &stack.seeded.db;
    transaction_collections(db).await;

    // `books`' table is `database_<legacy>_collection_<books>`.
    let collection = stack.seeded.books.rsplit('_').next().unwrap();
    let fields = [("status", Value::from("pending")), ("operations", Value::Int(4)), ("type", Value::from("legacy"))];
    let transaction =
        db.authorization().skip(db.create_document("transactions", document("t1", &[], &fields))).await.unwrap();
    let sequence = utopia_database::value::to_text(transaction.sequence().unwrap());

    let sealed = |data: serde_json::Value| {
        let data = json!({"transaction": sequence, "data": data});
        json!({"$sealed": appwrite_core::crypto::encrypt("server-key", "1", data.to_string().as_bytes())})
    };
    let operations = [
        ("create", "new", sealed(json!({"$id": "new", "title": "Sealed", "pages": 7}))),
        ("update", "b1", json!({"title": "As it is"})),
        ("increment", "new", sealed(json!({"attribute": "pages", "value": 2}))),
        ("bulkCreate", "", sealed(json!([{"$id": "b3", "title": "One"}, {"$id": "b4", "title": "Two"}]))),
    ];
    for (n, (action, id, data)) in operations.iter().enumerate() {
        let fields = [
            ("transactionInternalId", Value::from(sequence.as_str())),
            ("databaseInternalId", Value::from(stack.seeded.legacy.as_str())),
            ("collectionInternalId", Value::from(collection)),
            ("documentId", Value::from(*id)),
            ("action", Value::from(*action)),
            ("data", Value::from(data.to_string().as_str())),
        ];
        let log = document(&format!("t1-{n}"), &[], &fields);
        db.authorization().skip(db.create_document("transactionLogs", log)).await.unwrap();
    }

    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let staged = stack.get(&format!("{BOOKS}/new?transactionId=t1"), &keyed).await;
    assert_eq!((staged.body["title"].clone(), staged.body["pages"].clone()), (json!("Sealed"), json!(9)));

    let commit = json!({"commit": true});
    let path = "/v1/databases/transactions/t1";
    let committed = send_json(&stack.platform, "PATCH", path, &keyed, Some(&commit)).await;
    assert_eq!(committed.body["status"], "committed", "{}", committed.raw);
    let created = stack.get(&format!("{BOOKS}/new"), &keyed).await;
    assert_eq!((created.body["title"].clone(), created.body["pages"].clone()), (json!("Sealed"), json!(9)));
    assert_eq!(stack.get(&format!("{BOOKS}/b1"), &keyed).await.body["title"], "As it is");
    for (id, title) in [("b3", "One"), ("b4", "Two")] {
        assert_eq!(stack.get(&format!("{BOOKS}/{id}"), &keyed).await.body["title"], title);
    }
    remove_databases("tx-sealed");
}
