//! Staged operations whose data is stored sealed (`StagedData`): they read and commit as the ones
//! stored as they are, both can be in one transaction, and writes to a collection with an
//! encrypted attribute are staged that way.

mod support;

use serde_json::json;
use support::{column, document, key, remove_databases, send_json, stack, transaction_collections};
use utopia_database::{Attribute, PermissionType, Value};

const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";

#[utopia_async::test]
async fn sealed_operations_read_and_commit_as_the_ones_stored_as_they_are() {
    support::set_encryption_key();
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
        json!({"$sealed": appwrite_core::crypto::encrypt(support::OPENSSL_KEY, "1", data.to_string().as_bytes())})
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

/// Writes to a collection with an encrypted attribute are staged encrypted, by each endpoint, and
/// committed; those to one without are staged as they are.
#[utopia_async::test]
async fn writes_to_a_collection_with_an_encrypted_attribute_are_staged_sealed() {
    support::set_encryption_key();
    let stack = stack("tx-seal").await;
    let (db, legacy) = (&stack.seeded.db, &stack.seeded.legacy);
    transaction_collections(db).await;
    let any = ["read(\"any\")"];
    let mut secret = Attribute::string("secret", 1024);
    secret.filters = vec!["encrypt".to_owned()];
    let columns = vec![column(Attribute::string("title", 128), "string"), column(secret, "string")];
    support::collection_of(db, legacy, "legacy", "safes", &any, false, true, columns).await;
    let fields = [("status", Value::from("pending")), ("operations", Value::Int(0)), ("type", Value::from("legacy"))];
    db.authorization().skip(db.create_document("transactions", document("t1", &[], &fields))).await.unwrap();

    let key = key(&["documents.read", "documents.write"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let safes = "/v1/databases/legacy/collections/safes/documents";
    let of = |action: &str, collection: &str, id: &str, data: serde_json::Value| json!({"action": action, "databaseId": "legacy", "collectionId": collection, "documentId": id, "data": data});
    for (method, target, body) in [
        (
            "POST",
            safes.to_owned(),
            json!({"documentId": "s1", "data": {"title": "One", "secret": "plain-one"}, "transactionId": "t1"}),
        ),
        ("PATCH", format!("{safes}/s1"), json!({"data": {"secret": "plain-two"}, "transactionId": "t1"})),
        (
            "POST",
            "/v1/databases/transactions/t1/operations".to_owned(),
            json!({"operations": [
                of("create", "safes", "s2", json!({"title": "Two", "secret": "plain-three"})),
                of("create", "books", "n1", json!({"title": "Not secret"})),
            ]}),
        ),
    ] {
        let answer = send_json(&stack.platform, method, &target, &keyed, Some(&body)).await;
        assert!(answer.status < 300, "{method} {target}: {}", answer.raw);
    }

    let logs =
        db.skip_filters(None::<&[&str]>, db.find("transactionLogs", Vec::new(), PermissionType::Read)).await.unwrap();
    let stored: Vec<String> =
        logs.iter().map(|log| utopia_database::value::to_text(log.get("data").unwrap())).collect();
    assert_eq!(stored.len(), 4);
    assert!(!stored.iter().any(|data| data.contains("plain-")), "{stored:?}");
    assert_eq!(stored.iter().filter(|data| data.contains("$sealed")).count(), 3, "{stored:?}");
    assert!(stored.iter().any(|data| data.contains("Not secret")), "{stored:?}");

    let staged = stack.get(&format!("{safes}/s1?transactionId=t1"), &keyed).await;
    assert_eq!(staged.body["secret"], "plain-two", "{}", staged.raw);
    let commit = json!({"commit": true});
    let committed = send_json(&stack.platform, "PATCH", "/v1/databases/transactions/t1", &keyed, Some(&commit)).await;
    assert_eq!(committed.body["status"], "committed", "{}", committed.raw);
    for (id, secret) in [("s1", "plain-two"), ("s2", "plain-three")] {
        assert_eq!(stack.get(&format!("{safes}/{id}"), &keyed).await.body["secret"], secret);
    }
    remove_databases("tx-seal");
}
