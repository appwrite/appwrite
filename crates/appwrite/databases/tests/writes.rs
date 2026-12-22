//! The single document writes as their callers see them: `POST .../documents`,
//! single PUT, PATCH (including numeric changes) and DELETE, and their TablesDB
//! names (`Modules/Databases/Http/Databases/Collections/Documents/*.php`,
//! which `TablesDB/Tables/Rows/*.php` extend). Each case mirrors one of PHP's E2E cases
//! (`tests/e2e/Services/Databases`).

mod support;

use serde_json::{Value as Json, json};
use support::{
    ADA, Answer, BOB, Column, Seeded, Stack, collection_of, column, document, key, messages, relationship,
    remove_databases, send_json, set_encryption_key, settle, stack,
};
use utopia_database::relationship::RelationshipDeleteAction;
use utopia_database::{Attribute, Document, Query, Relationship, Value};

const BOOKS: &str = "/v1/databases/legacy/collections/books/documents";
const NOTES: &str = "/v1/databases/legacy/collections/notes/documents";
const PEOPLE: &str = "/v1/tablesdb/tables/tables/people/rows";

fn write_key() -> String {
    key(&["documents.read", "documents.write", "rows.read", "rows.write"])
}

async fn call(stack: &Stack, method: &str, target: &str, headers: &[(&str, &str)], body: Json) -> Answer {
    send_json(&stack.platform, method, target, headers, Some(&body)).await
}

async fn keyed(stack: &Stack, method: &str, target: &str, body: Json) -> Answer {
    let key = write_key();
    call(stack, method, target, &[("x-appwrite-key", &key)], body).await
}

/// The realtime messages published since the last call.
fn realtime(stack: &Stack) -> Vec<Json> {
    let published = messages(&stack.sent, "PUBLISH", "realtime");
    stack.sent.lock().unwrap().retain(|args| !(args.len() == 3 && args[0].eq_ignore_ascii_case("PUBLISH")));
    published
}

/// `testCreateDocument`: a key creates a document, answered with 201 and as `getDocument` reads
/// it, metered as one write against its database.
#[utopia_async::test]
async fn a_key_creates_a_document() {
    let (log, _guard) = ReceiptLog::capture();
    let stack = stack("create-document").await;
    let created = keyed(
        &stack,
        "POST",
        BOOKS,
        json!({"documentId": "b3", "data": {"title": "Persuasion", "pages": 249, "tags": ["novel"]}}),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.raw);
    assert_eq!(created.body["$id"], "b3");
    assert_eq!(created.body["title"], "Persuasion");
    assert_eq!(created.body["pages"], 249);
    assert_eq!(created.body["$databaseId"], "legacy");
    assert_eq!(created.body["$collectionId"], "books");
    assert_eq!(created.body["$permissions"], json!([]));
    assert!(created.body["$sequence"].is_string(), "{}", created.raw);
    assert!(created.body.get("$collection").is_none());
    let key = write_key();
    let read = stack.get(&format!("{BOOKS}/b3"), &[("x-appwrite-key", &key)]).await;
    assert_eq!(read.status, 200);
    assert_eq!(read.body["title"], "Persuasion");
    let usage = stack.usage().await;
    let writes: Vec<_> = usage.iter().filter(|m| m.0 == "databases.operations.writes").collect();
    assert_eq!(writes.len(), 1, "{usage:?}");
    assert_eq!(writes[0].1, 1);
    assert_eq!((writes[0].2.as_str(), writes[0].3.as_str()), ("database", "legacy"));
    assert!(log.lines().is_empty(), "self-hosted writes should not emit receipts");
    remove_databases("create-document");
}

#[utopia_async::test]
async fn an_unrepresentable_body_without_fallback_neither_creates_nor_updates() {
    let stack = stack("form-text").await;
    let key = write_key();
    let headers = [("x-appwrite-key", key.as_str())];
    let form = "application/x-www-form-urlencoded";
    let update = format!("{BOOKS}/b1");
    for (method, path, body) in
        [("POST", BOOKS, &b"documentId=b3&data[title]=caf%E9"[..]), ("PATCH", update.as_str(), b"data[title]=caf%E9")]
    {
        let sent = support::send_raw(&stack.platform, method, path, &headers, form, body).await;
        assert_eq!(sent.status, 400, "{}", sent.raw);
        assert_eq!(sent.headers["x-appwrite-unported-reason"], "invalidFormEncoding");
    }
    for (method, path, body) in [
        ("POST", BOOKS, &br#"{"documentId":"b3","data":{"title":"Emma","price":1e999}}"#[..]),
        ("PATCH", update.as_str(), br#"{"data":{"title":"Emma","price":-1e999}}"#),
    ] {
        let sent = support::send_raw(&stack.platform, method, path, &headers, "application/json", body).await;
        assert_eq!(sent.status, 400, "{}", sent.raw);
        assert_eq!(sent.headers["x-appwrite-unported-reason"], "infiniteNumber");
    }
    assert_eq!(stack.get(&format!("{BOOKS}/b3"), &headers).await.status, 404);
    assert_eq!(stack.get(&update, &headers).await.body["title"], "Dune");

    let valid = support::send_raw(&stack.platform, "PATCH", &update, &headers, form, b"data[title]=caf%EF%BF%BD").await;
    assert_eq!(valid.status, 200, "{}", valid.raw);
    assert_eq!(valid.body["title"], "caf\u{fffd}");
    remove_databases("form-text");
}

#[derive(Clone, Default)]
struct ReceiptLog(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl ReceiptLog {
    fn capture() -> (Self, tracing::subscriber::DefaultGuard) {
        let log = Self::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        (log, tracing::subscriber::set_default(subscriber))
    }

    /// What follows `message` in each line that has it.
    fn fields(&self, message: &str) -> Vec<String> {
        let log = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        log.lines().filter_map(|line| line.split_once(message)).map(|(_, fields)| fields.trim().to_owned()).collect()
    }

    fn lines(&self) -> Vec<String> {
        String::from_utf8(self.0.lock().unwrap().clone())
            .unwrap()
            .lines()
            .filter(|line| line.contains("database write receipt"))
            .map(str::to_owned)
            .collect()
    }
}

impl std::io::Write for ReceiptLog {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[utopia_async::test]
async fn numeric_and_delete_receipts_identify_the_committed_row() {
    let (log, _guard) = ReceiptLog::capture();
    let stack = support::cloud_stack("numeric-delete-receipts").await;
    let document = format!("{BOOKS}/b1");
    let row = "/v1/tablesdb/legacy/tables/books/rows/b1";
    let before = stack.get(&document, &[("x-appwrite-key", &write_key())]).await;
    assert_eq!(before.status, 200, "{}", before.raw);
    let sequence = before.body["$sequence"].as_str().unwrap();
    let table = stack.seeded.books.split_once("_collection_").unwrap().1;
    let increment = format!("{document}/pages/increment");
    let decrement = format!("{row}/pages/decrement");
    assert_eq!(keyed(&stack, "PATCH", &increment, json!({})).await.status, 200);
    assert_eq!(keyed(&stack, "PATCH", &increment, json!({"max":413})).await.status, 400);
    assert_eq!(keyed(&stack, "PATCH", &decrement, json!({})).await.status, 200);
    assert_eq!(keyed(&stack, "DELETE", row, json!({})).await.status, 204);
    assert_eq!(keyed(&stack, "DELETE", row, json!({})).await.status, 404);

    let lines = log.lines();
    let operations = ["incrementDocumentAttribute", "decrementRowColumn", "deleteRow"];
    assert_eq!(lines.len(), operations.len(), "{lines:?}");
    for (line, operation) in lines.iter().zip(operations) {
        assert!(line.contains(operation) && line.contains("committed"), "{line}");
        for field in [
            format!("project_sequence={}", stack.seeded.project),
            format!("database_sequence={}", stack.seeded.legacy),
            format!("table_sequence={table}"),
            format!("row_sequence={sequence}"),
        ] {
            assert!(line.split_whitespace().any(|part| part == field), "{line}");
        }
    }
    remove_databases("numeric-delete-receipts");
}

/// `ID::unique()`: the document gets a generated ID; a second create of a taken ID is a 409 that
/// names it.
#[utopia_async::test]
async fn unique_ids_and_duplicates() {
    let (log, _guard) = ReceiptLog::capture();
    let stack = support::cloud_stack("create-unique").await;
    let created = keyed(&stack, "POST", BOOKS, json!({"documentId": "unique()", "data": {"title": "Emma"}})).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let id = created.body["$id"].as_str().unwrap();
    assert_eq!(id.len(), 20, "{id}");
    let again = keyed(&stack, "POST", BOOKS, json!({"documentId": "b1", "data": {"title": "Dune"}})).await;
    assert_eq!(
        again.error(),
        (
            409,
            "document_already_exists",
            409,
            "Document with the requested ID 'b1' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."
        )
    );
    let row = keyed(&stack, "POST", PEOPLE, json!({"rowId": "r1", "data": {"name": "Ada"}})).await;
    assert_eq!(row.kind(), "row_already_exists", "{}", row.raw);
    let lines = log.lines();
    // Two duplicate attempts rolled back. Only the generated document committed.
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = &lines[0];
    assert!(line.contains("createDocument") && line.contains("committed"), "{line}");
    assert!(!line.contains(id) && !line.contains("Emma") && !line.contains("legacy"));
    let sequence = |field: &str| line.split_whitespace().find_map(|part| part.strip_prefix(field)).unwrap().to_owned();
    assert_eq!(sequence("project_sequence="), stack.seeded.project);
    assert_eq!(sequence("database_sequence="), stack.seeded.legacy);
    let table = format!("database_{}_collection_{}", sequence("database_sequence="), sequence("table_sequence="));
    assert_eq!(table, stack.seeded.books);
    let rows = stack
        .seeded
        .db
        .authorization()
        .skip(stack.seeded.db.find(&table, vec![], utopia_database::PermissionType::Read))
        .await
        .unwrap();
    let stored = rows
        .iter()
        .find(|row| row.sequence().map(utopia_database::value::to_text) == Some(sequence("row_sequence=")))
        .unwrap();
    assert_eq!(stored.id(), id);
    remove_databases("create-unique");
}

/// `Create.php:174-194`: no data, and data without an ID, are refused as missing data.
#[utopia_async::test]
async fn a_create_without_data_or_id_is_refused() {
    let stack = stack("create-missing").await;
    let empty = keyed(&stack, "POST", BOOKS, json!({"documentId": "b9"})).await;
    assert_eq!(
        empty.error(),
        (400, "document_missing_data", 400, "The document data is missing. Try again with document data populated")
    );
    let unnamed = keyed(&stack, "POST", BOOKS, json!({"data": {"title": "Dune"}})).await;
    assert_eq!(
        unnamed.error(),
        (400, "document_missing_data", 400, "Document ID is required when creating a single document.")
    );
    let row = keyed(&stack, "POST", PEOPLE, json!({"data": {"name": "Ada"}})).await;
    assert_eq!(row.error(), (400, "row_missing_data", 400, "Row ID is required when creating a single row."));
    let invalid = keyed(&stack, "POST", BOOKS, json!({"documentId": "b9", "data": {"title": 5}})).await;
    assert_eq!(invalid.kind(), "document_invalid_structure", "{}", invalid.raw);
    let invalid = keyed(&stack, "POST", PEOPLE, json!({"rowId": "r9", "data": {"unknown": "x"}})).await;
    assert_eq!(invalid.kind(), "row_invalid_structure", "{}", invalid.raw);
    remove_databases("create-missing");
}

/// What is not ported yet goes to PHP: several documents at once, and a staged write
/// of a collection with relationships.
#[utopia_async::test]
async fn bulk_and_staged_writes_are_left_to_php() {
    let (log, _guard) = ReceiptLog::capture();
    let stack = support::cloud_stack("create-bulk").await;
    let bulk = keyed(&stack, "POST", BOOKS, json!({"documents": [{"$id": "b8", "title": "Dune"}]})).await;
    assert_eq!(bulk.status, 405, "{}", bulk.raw);
    assert_eq!(bulk.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("bulk"));
    let rows = keyed(&stack, "POST", PEOPLE, json!({"rows": [{"$id": "r8", "name": "Ada"}]})).await;
    assert_eq!(rows.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("bulk"));
    let post = "/v1/databases/legacy/collections/posts/documents/p1";
    let staged = keyed(&stack, "PATCH", post, json!({"data": {"title": "Hi"}, "transactionId": "t1"})).await;
    assert_eq!(staged.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("transaction"));
    assert!(log.lines().is_empty());
    remove_databases("create-bulk");
}

/// `testBulkOperationsWithRelationships`: a bulk write of a collection with relationships keeps
/// each row's links, and a bulk delete applies their delete rules.
#[utopia_async::test]
async fn bulk_writes_keep_the_relationships_they_do_not_name() {
    for (test, base, plural) in [
        ("bulk-related", "/v1/databases/legacy/collections", "documents"),
        ("bulk-related-rows", "/v1/tablesdb/legacy/tables", "rows"),
    ] {
        let stack = support::ready_stack(test, "self-hosted").await;
        let (posts, authors) = (format!("{base}/posts/{plural}"), format!("{base}/authors/{plural}"));
        let key = write_key();
        let headers = [("x-appwrite-key", key.as_str())];
        let read = async |target: &str, path: &str| {
            let select = Query::select(["*", path]).to_json().unwrap();
            let select: String = select.bytes().map(|byte| format!("%{byte:02X}")).collect();
            stack.get(&format!("{target}?queries[]={select}"), &headers).await.body
        };

        let titled = |title: &str| Query::equal("title", [title]).to_json().unwrap();
        let body = json!({"data": {"title": "Updated"}, "queries": [titled("Hello")]});
        let updated = keyed(&stack, "PATCH", &posts, body).await;
        assert_eq!((updated.status, updated.body["total"].clone()), (200, json!(1)), "{}", updated.raw);
        assert_eq!(updated.body[plural][0]["$id"], "p1");
        let post = read(&format!("{posts}/p1"), "author.*").await;
        assert_eq!((&post["title"], &post["author"]["$id"]), (&json!("Updated"), &json!("a1")), "{post}");

        let body = json!({plural: [{"$id": "p1", "title": "Upserted"}, {"$id": "p3", "title": "New"}]});
        let upserted = keyed(&stack, "PUT", &posts, body).await;
        assert_eq!((upserted.status, upserted.body["total"].clone()), (200, json!(2)), "{}", upserted.raw);
        let post = read(&format!("{posts}/p1"), "author.*").await;
        assert_eq!((&post["title"], &post["author"]["$id"]), (&json!("Upserted"), &json!("a1")), "{post}");

        // The author's posts restrict its delete, so nothing of the batch goes.
        let restricted = keyed(&stack, "DELETE", &authors, json!({"queries": []})).await;
        assert_eq!(restricted.status, 403, "{}", restricted.raw);
        assert_eq!(read(&format!("{authors}/a2"), "posts.*").await["name"], "Nobody");

        let body = json!({"queries": [titled("Upserted")]});
        let deleted = keyed(&stack, "DELETE", &posts, body).await;
        assert_eq!((deleted.status, deleted.body["total"].clone()), (200, json!(1)), "{}", deleted.raw);
        let author = read(&format!("{authors}/a1"), "posts.*").await;
        let left: Vec<&Json> = author["posts"].as_array().unwrap().iter().map(|post| &post["$id"]).collect();
        assert_eq!(left, ["p2"], "{author}");
        remove_databases(test);
    }
}

/// `touchesRelationships()`: a bulk write that sets or queries a relationship is refused, and
/// writes nothing.
#[utopia_async::test]
async fn bulk_writes_refuse_the_relationships_they_name() {
    let stack = support::ready_stack("bulk-touches", "self-hosted").await;
    let posts = "/v1/databases/legacy/collections/posts/documents";
    let title = json!({"title": "Changed"});
    let update = "Bulk update cannot set or query relationship attributes";
    let upsert = "Bulk upsert cannot set relationship attributes";
    let delete = "Bulk delete cannot query relationship attributes";
    let mut cases = vec![
        ("PATCH", json!({"data": {"title": "Changed", "author": "a2"}}), update),
        ("PATCH", json!({"data": {"author": null}}), update),
        ("PUT", json!({"documents": [{"$id": "p1", "title": "Changed"}, {"$id": "p2", "author": null}]}), upsert),
    ];
    let named = || Query::equal("author", ["a1"]);
    for query in [
        named().to_json().unwrap(),
        Query::equal("author.name", ["Ada"]).to_json().unwrap(),
        Query::is_null("author").to_json().unwrap(),
        r#"{"method":"exists","values":["author"]}"#.to_owned(),
        r#"{"method":"notExists","values":["title","author"]}"#.to_owned(),
        Query::select(["title", "author.name"]).to_json().unwrap(),
        Query::order_asc("author", None).to_json().unwrap(),
        Query::or([Query::equal("title", ["Hello"]), Query::and([Query::equal("title", ["World"]), named()])])
            .to_json()
            .unwrap(),
    ] {
        cases.push(("PATCH", json!({"data": title, "queries": [query]}), update));
        cases.push(("DELETE", json!({"queries": [query]}), delete));
    }
    for (method, body, message) in cases {
        let refused = keyed(&stack, method, posts, body.clone()).await;
        assert_eq!((refused.status, refused.kind()), (400, "general_bad_request"), "{method} {body}: {}", refused.raw);
        assert_eq!(refused.body["message"], message, "{method} {body}");
    }
    let key = write_key();
    let listed = stack.get(posts, &[("x-appwrite-key", &key)]).await;
    let titles: Vec<&Json> = listed.body["documents"].as_array().unwrap().iter().map(|post| &post["title"]).collect();
    assert_eq!(titles, ["Hello", "World"]);
    remove_databases("bulk-touches");
}

/// Cloud leaves a bulk delete that can change related rows to PHP, as it does a single one.
#[utopia_async::test]
async fn cloud_bulk_deletes_with_relationships_are_left_to_php() {
    let stack = support::ready_stack("bulk-related-cloud", "cloud").await;
    let first = json!({"queries": [Query::limit(1).to_json().unwrap()]});
    for (collections, plural) in
        [("/v1/databases/legacy/collections", "documents"), ("/v1/tablesdb/legacy/tables", "rows")]
    {
        for collection in ["posts", "authors"] {
            let target = format!("{collections}/{collection}/{plural}");
            let refused = keyed(&stack, "DELETE", &target, first.clone()).await;
            assert_eq!(refused.headers["x-appwrite-unported-reason"], "relationshipWrite", "{target}");
        }
        let deleted = keyed(&stack, "DELETE", &format!("{collections}/books/{plural}"), first.clone()).await;
        assert_eq!((deleted.status, deleted.body["total"].clone()), (200, json!(1)), "{}", deleted.raw);
    }
    remove_databases("bulk-related-cloud");
}

/// Exercise the real fallback transport. Repeat with the loop marker to observe the reason
/// Rust would otherwise strip and ensure a request that cannot be forwarded stays refused.
#[test]
fn excluded_writes_reach_php_before_effects() {
    run_nested_write_test(check_write_fallback);
}

async fn check_write_fallback() {
    use appwrite_core::platform::DefaultHooks;
    use std::sync::{Arc, Mutex};

    let test = "write-fallback";
    let pools = support::pools(test).await;
    let Seeded { db, legacy, platform, .. } = support::seed(&pools).await;
    let mut enabled = Document::default();
    enabled.put("services", Value::from("{}"));
    platform.update_document("projects", "p1", enabled).await.unwrap();
    drop(platform);
    // Only the declaring side has a relationship in Appwrite's catalog.
    let name = column(Attribute::string("name", 128), "string");
    let teams = collection_of(&db, &legacy, "legacy", "teams", &[r#"read("any")"#], false, true, vec![name]).await;
    let team = support::relationship_column("team", "teams", "manyToOne", "players", "parent", false);
    let players = collection_of(
        &db,
        &legacy,
        "legacy",
        "players",
        &[r#"read("any")"#, r#"update("any")"#],
        false,
        true,
        vec![team],
    )
    .await;
    let link = Relationship::many_to_one(&teams).key("team").two_way(false).two_way_key("players");
    db.create_relationship(&players, link).await.unwrap();
    // Staged single writes look up their transaction here instead of handing off.
    support::transaction_collections(&db).await;
    db.create_document(&teams, document("t1", &[], &[("name", Value::from("Blue"))])).await.unwrap();
    db.create_document(&teams, document("t2", &[], &[("name", Value::from("Green"))])).await.unwrap();
    db.create_document(&players, document("p1", &[], &[("team", Value::from("t1"))])).await.unwrap();
    let player_table = db.get_collection(&players).await.unwrap();
    let commands = support::Commands::default();
    let redis = support::fake_redis(commands.clone());
    let cache = Arc::new(support::CountingCache::default());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let php = support::fake_php(sent.clone());
    let platform =
        support::platform_configured(&pools, cache.clone(), redis, None, "cloud", Arc::new(DefaultHooks), |config| {
            config.fallback = Some(php);
            config.abuse = true;
        })
        .await
        .module(&appwrite_databases::Databases);
    let files =
        || ["console", "database_db_main"].map(|name| std::fs::read(support::database_file(test, name)).unwrap());
    let before = files();
    let key = write_key();
    let operator = json!({"method":"increment","values":[8]});
    let grant = json!({"permissions": ["read(\"any\")", "update(\"any\")"]});
    let mut staged = Vec::new();
    for (base, id, plural, singular, field) in
        [(BOOKS, "b1", "documents", "documentId", "title"), (PEOPLE, "r1", "rows", "rowId", "name")]
    {
        let item = format!("{base}/{id}");
        let create = json!({singular:"new","data":{field:"New"}});
        let update = json!({"data":{field:"Changed"}});
        let mut mixed = create.clone();
        mixed[plural] = json!([]);
        let remote = if base == BOOKS {
            "/v1/databases/remote/collections/books/documents"
        } else {
            "/v1/tablesdb/remote/tables/books/rows"
        };
        let mut cases = Vec::new();
        for (method, target, body) in [
            ("POST", remote.to_owned(), create.clone()),
            ("POST", remote.to_owned(), json!({singular:"new","data":{}})),
            ("POST", remote.to_owned(), json!({singular:"new"})),
            ("PATCH", format!("{remote}/{id}"), update.clone()),
            ("PATCH", format!("{remote}/{id}"), grant.clone()),
            ("PATCH", format!("{remote}/{id}"), json!({"permissions":[]})),
            ("PATCH", format!("{remote}/{id}/pages/increment"), json!({"value":2,"max":100})),
            ("PATCH", format!("{remote}/{id}/pages/decrement"), json!({"value":3,"min":0})),
        ] {
            let answer = send_json(&platform, method, &target, &[ADA], Some(&body)).await;
            assert_eq!(answer.body, json!({"php":true}), "{method} {target} {body}: {}", answer.raw);
            assert!(sent.lock().unwrap().pop().unwrap().ends_with(&format!("\r\n\r\n{body}")));
            cases.push((method, target, body, "dedicatedDatabase"));
        }
        cases.extend([
            ("DELETE", format!("{remote}/{id}"), json!({}), "dedicatedDatabase"),
            ("PATCH", format!("{remote}/{id}"), json!({}), "writeShape"),
            ("POST", base.to_owned(), json!({singular:"new","data":{}}), "writeShape"),
            ("POST", base.to_owned(), json!({singular:"new"}), "writeShape"),
            ("PATCH", item.clone(), json!({"data":{"pages":operator.to_string()}}), "operator"),
            ("PATCH", item.clone(), json!({"data":{"pages":operator}}), "operator"),
            ("PATCH", item.clone(), json!({"data":{"nested":[{"pages":operator}]}}), "operator"),
            ("POST", base.to_owned(), json!({plural:[{"$id":"new",field:"New"}]}), "bulk"),
            ("POST", base.to_owned(), mixed, "bulk"),
            ("PATCH", item.clone(), json!({plural:[], "data":{field:"Changed"}}), "bulk"),
            ("PATCH", item.clone(), json!({"data":[{field:"Changed"}]}), "writeShape"),
            ("POST", base.to_owned(), json!({singular:"new","data":false}), "writeShape"),
            ("POST", base.to_owned(), json!({"data":{field:"New"}}), "writeShape"),
            ("PATCH", item.clone(), json!({}), "writeShape"),
            ("PUT", item.clone(), json!({}), "writeShape"),
            ("PUT", item.clone(), json!({"data":{"pages":operator}}), "operator"),
            ("PATCH", item.clone(), json!({"data":update["data"].to_string()}), "writeShape"),
            ("PATCH", item.clone(), json!({"data":{field:"Changed"}, "permissions":{}}), "writeShape"),
            ("PATCH", item.clone(), json!({"data":{field:"Changed"}, "queries":[]}), "writeShape"),
            ("DELETE", item.clone(), json!([{"id":id}]), "writeShape"),
            ("DELETE", item.clone(), Json::Null, "writeShape"),
            ("POST", base.to_owned(), json!({plural:null}), "bulk"),
            (
                "PATCH",
                format!("{item}?transactionId=tx"),
                json!({"data":{field:"Changed"},"transactionId":null}),
                "transaction",
            ),
        ]);
        for (method, path, mut body) in [
            ("POST", base.to_owned(), create),
            ("PATCH", item.clone(), update.clone()),
            ("PUT", item.clone(), update),
            ("DELETE", item.clone(), json!({})),
            ("PATCH", format!("{item}/pages/increment"), json!({"value":1})),
            ("PATCH", format!("{item}/pages/decrement"), json!({"value":1})),
        ] {
            cases.push((method, format!("{path}?transactionId=tx"), body.clone(), "transaction"));
            body["transactionId"] = json!("tx");
            // Single creates, updates, upserts and deletes named in the body are staged here, not handed off.
            let mut empty = body.clone();
            empty["transactionId"] = json!("");
            cases.push((method, path.clone(), empty, "transaction"));
            if path.ends_with("crement") {
                cases.push((method, path, body, "transaction"));
            } else {
                staged.push((method, path, body));
            }
        }
        if base == BOOKS {
            cases.push(("PATCH", format!("{NOTES}/n2?transactionId=tx"), grant.clone(), "transaction"));
        }
        let (posts, authors) = if base == BOOKS {
            ("/v1/databases/legacy/collections/posts/documents", "/v1/databases/legacy/collections/authors/documents")
        } else {
            ("/v1/tablesdb/legacy/tables/posts/rows", "/v1/tablesdb/legacy/tables/authors/rows")
        };
        let (players, teams) = if base == BOOKS {
            ("/v1/databases/legacy/collections/players/documents", "/v1/databases/legacy/collections/teams/documents")
        } else {
            ("/v1/tablesdb/legacy/tables/players/rows", "/v1/tablesdb/legacy/tables/teams/rows")
        };
        cases.extend([
            (
                "POST",
                players.to_owned(),
                json!({singular:"p4","data":{"team":{"$id":"t2","name":"Edited"}}}),
                "relationshipWrite",
            ),
            (
                "POST",
                players.to_owned(),
                json!({singular:"p4","data":{"team":{"name":"New","$permissions":[]}}}),
                "relationshipWrite",
            ),
            (
                "POST",
                players.to_owned(),
                json!({singular:"p4","data":{"team":{"name":{"nested":"New"}}}}),
                "relationshipWrite",
            ),
            ("POST", players.to_owned(), json!({singular:"p4","data":{"team":null}}), "relationshipWrite"),
            ("PATCH", format!("{players}/p1"), json!({"data":{"team":{"name":"No ID"}}}), "relationshipWrite"),
            (
                "PATCH",
                format!("{players}/p1"),
                json!({"data":{"team":{"$id":"t2","name":"Edited","$permissions":[]}}}),
                "relationshipWrite",
            ),
            (
                "PATCH",
                format!("{players}/p1"),
                json!({"data":{"team":{"$id":"t2","name":"Edited"}},"transactionId":"tx"}),
                "relationshipWrite",
            ),
            ("PATCH", format!("{players}/p1"), json!({"data":{"team":null}}), "relationshipWrite"),
            ("PATCH", format!("{players}/p1"), json!({"data":{"team":{"$id":"t2"}}}), "relationshipWrite"),
            ("PATCH", format!("{players}/p1"), json!({"data":{"team":"t2"},"transactionId":"tx"}), "relationshipWrite"),
            ("PATCH", format!("{players}/p1"), json!({"data":{"team":"t2"},"permissions":[]}), "relationshipWrite"),
            ("DELETE", format!("{players}/p1"), json!({}), "relationshipWrite"),
            ("DELETE", format!("{teams}/t1"), json!({}), "relationshipWrite"),
            // The schema decides even when the row has no links (a2) or does not exist.
            ("DELETE", format!("{posts}/p1"), json!({}), "relationshipWrite"),
            ("DELETE", format!("{authors}/a2"), json!({}), "relationshipWrite"),
            ("DELETE", format!("{posts}/absent"), json!({}), "relationshipWrite"),
            (
                "POST",
                posts.to_owned(),
                json!({singular:"p3","data":{"title":"New","author":"a1"}}),
                "relationshipWrite",
            ),
            ("POST", posts.to_owned(), json!({singular:"p3","data":{"author":{"name":"New"}}}), "relationshipWrite"),
            ("PATCH", format!("{posts}/p1"), json!({"data":{"author":"a2"}}), "relationshipWrite"),
            // An upsert that names a relationship stays with PHP, on either path.
            ("PUT", format!("{posts}/p1"), json!({"data":{"author":"a2"}}), "relationshipWrite"),
            (
                "PUT",
                format!("{posts}/p9"),
                json!({"data":{"title":"New","author":{"name":"New"}}}),
                "relationshipWrite",
            ),
            ("PATCH", format!("{posts}/p1"), json!({"data":{"author":null}}), "relationshipWrite"),
            ("PATCH", format!("{authors}/a1"), json!({"data":{"posts":[]}}), "relationshipWrite"),
            ("PATCH", format!("{authors}/a1"), json!({"data":{"posts":["p2"]}}), "relationshipWrite"),
        ]);
        for (method, target, body, reason) in cases {
            let headers = [("x-appwrite-key", key.as_str())];
            let answer = send_json(&platform, method, &target, &headers, Some(&body)).await;
            assert_eq!(answer.body, json!({"php":true}), "{method} {target} {body}: {}", answer.raw);
            let request = sent.lock().unwrap().pop().unwrap();
            assert!(request.starts_with(&format!("{method} {target} HTTP/1.1\r\n")));
            assert!(request.ends_with(&format!("\r\n\r\n{body}")));
            let marked = [headers[0], ("x-appwrite-fallback", "1")];
            let refusal = send_json(&platform, method, &target, &marked, Some(&body)).await;
            assert_eq!(refusal.headers["x-appwrite-unported-reason"], reason, "{method} {target} {body}");
            assert!(sent.lock().unwrap().is_empty());
        }
    }
    // A session must not stamp the project or user, or reserve an abuse hit before handoff.
    let target = "/v1/databases/legacy/collections/posts/documents/p1";
    let link = json!({"data":{"author":"a2"}});
    let answer = send_json(&platform, "PATCH", target, &[ADA], Some(&link)).await;
    assert_eq!(answer.body, json!({"php":true}), "{}", answer.raw);
    assert!(sent.lock().unwrap().pop().unwrap().ends_with(&format!("\r\n\r\n{link}")));
    // A plain-text empty object must reach PHP before the default increment can run.
    let headers = [("x-appwrite-key", key.as_str())];
    let increment = format!("{BOOKS}/b1/pages/increment");
    let answer = support::send_raw(&platform, "PATCH", &increment, &headers, "text/plain", b"{}").await;
    assert_eq!(answer.body, json!({"php":true}), "{}", answer.raw);
    let request = sent.lock().unwrap().pop().unwrap();
    assert!(request.starts_with(&format!("PATCH {increment} HTTP/1.1\r\n")));
    assert!(request.ends_with("\r\n\r\n{}"));
    settle().await;
    assert_eq!(support::effects(&commands), Vec::<String>::new());
    assert!(files() == before, "SQLite changed");
    assert!(cache.take_purged().is_empty());
    // A one-way link can move without writing to the related row.
    for (path, id) in [
        ("/v1/databases/legacy/collections/players/documents/p1", "t2"),
        ("/v1/tablesdb/legacy/tables/players/rows/p1", "t1"),
    ] {
        let body = json!({"data":{"team":id}});
        let answer = send_json(&platform, "PATCH", path, &headers, Some(&body)).await;
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body["team"]["$id"], id);
        let stored = db.adapter().get_document(&player_table, "p1", Vec::new(), false).await.unwrap();
        assert_eq!(stored.get("team"), Some(&Value::from(id)));
        assert!(sent.lock().unwrap().is_empty());
    }
    for (path, param, id) in [
        ("/v1/databases/legacy/collections/players/documents", "documentId", "p2"),
        ("/v1/tablesdb/legacy/tables/players/rows", "rowId", "p3"),
    ] {
        let body = json!({param:id,"data":{"team":"t2"}});
        let answer = send_json(&platform, "POST", path, &headers, Some(&body)).await;
        assert_eq!(answer.status, 201);
        assert_eq!(answer.body["team"]["$id"], "t2");
        let stored = db.adapter().get_document(&player_table, id, Vec::new(), false).await.unwrap();
        assert_eq!(stored.get("team"), Some(&Value::from("t2")));
        assert!(sent.lock().unwrap().is_empty());
    }
    let team_table = db.get_collection(&teams).await.unwrap();
    for (path, param, prefix) in [
        ("/v1/databases/legacy/collections/players/documents", "documentId", "doc"),
        ("/v1/tablesdb/legacy/tables/players/rows", "rowId", "row"),
    ] {
        let mut previous = None;
        for (suffix, team) in
            [("implicit", json!({"name":"New"})), ("explicit", json!({"$id":"unique()","name":"New"}))]
        {
            let id = format!("{prefix}-{suffix}");
            let body = json!({param:id,"data":{"team":team}});
            let answer = send_json(&platform, "POST", path, &headers, Some(&body)).await;
            assert_eq!(answer.status, 201);
            let child = answer.body["team"]["$id"].as_str().unwrap();
            assert!(!child.is_empty());
            assert_ne!(child, "unique()");
            assert_ne!(previous.as_deref(), Some(child));
            previous = Some(child.to_owned());
            let stored = db.adapter().get_document(&player_table, &id, Vec::new(), false).await.unwrap();
            assert_eq!(stored.get("team"), Some(&Value::from(child)));
            let team = db.adapter().get_document(&team_table, child, Vec::new(), false).await.unwrap();
            assert_eq!(team.get("name"), Some(&Value::from("New")));

            // The child insert precedes the duplicate parent. Neither can survive a failed attempt.
            let before = db.adapter().count(&team_table, vec![], None).await.unwrap();
            let duplicate = send_json(&platform, "POST", path, &headers, Some(&body)).await;
            assert_eq!(duplicate.status, 409);
            assert_eq!(db.adapter().count(&team_table, vec![], None).await.unwrap(), before);
            assert!(sent.lock().unwrap().is_empty());
        }
    }
    // A caller who can edit the parent and read the child still needs
    // permission to edit the child. A rejected edit must leave the link alone.
    let path = "/v1/databases/legacy/collections/players/documents/p1";
    let edit = json!({"data":{"team":{"$id":"t2","name":"Edited"}}});
    let denied = send_json(&platform, "PATCH", path, &[ADA], Some(&edit)).await;
    assert_eq!(denied.kind(), "user_unauthorized");
    let stored = db.adapter().get_document(&player_table, "p1", Vec::new(), false).await.unwrap();
    assert_eq!(stored.get("team"), Some(&Value::from("t1")));
    let stored = db.adapter().get_document(&team_table, "t2", Vec::new(), false).await.unwrap();
    assert_eq!(stored.get("name"), Some(&Value::from("Green")));

    for (path, id, name) in [
        (path, "t2", "Edited"),
        ("/v1/tablesdb/legacy/tables/players/rows/p1", "t3", "Created"),
        ("/v1/tablesdb/legacy/tables/players/rows/p1", "t3", "Renamed"),
    ] {
        let body = json!({"data":{"team":{"$id":id,"name":name}}});
        let answer = send_json(&platform, "PATCH", path, &headers, Some(&body)).await;
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body["team"]["$id"], id);
        assert_eq!(answer.body["team"]["name"], name);
        let stored = db.adapter().get_document(&player_table, "p1", Vec::new(), false).await.unwrap();
        assert_eq!(stored.get("team"), Some(&Value::from(id)));
        let team = db.adapter().get_document(&team_table, id, Vec::new(), false).await.unwrap();
        assert_eq!(team.get("name"), Some(&Value::from(name)));
    }

    // Only abort if the nested edit or insert reached the writer before
    // the owner update. Both rows must roll back without a PHP retry.
    let reject = format!(
        "CREATE TRIGGER reject_owner BEFORE UPDATE ON {ns}_{players} WHEN OLD._uid = 'p1'
        AND EXISTS (SELECT 1 FROM {ns}_{teams} WHERE _uid = NEW.team AND name = 'Rolled back')
        BEGIN SELECT RAISE(ABORT, 'owner refused'); END",
        ns = db.namespace()
    );
    db.adapter().raw_query().unwrap().raw_mutation(&reject, Default::default()).await.unwrap();
    for id in ["t2", "t4"] {
        let body = json!({"data":{"team":{"$id":id,"name":"Rolled back"}}});
        let failed = send_json(&platform, "PATCH", path, &headers, Some(&body)).await;
        assert!(failed.status >= 400);
        let stored = db.adapter().get_document(&player_table, "p1", Vec::new(), false).await.unwrap();
        assert_eq!(stored.get("team"), Some(&Value::from("t3")));
        let child = db.adapter().get_document(&team_table, id, Vec::new(), false).await.unwrap();
        if id == "t2" {
            assert_eq!(child.get("name"), Some(&Value::from("Edited")));
        } else {
            assert!(child.is_empty());
        }
        assert!(sent.lock().unwrap().is_empty());
    }
    drop(db);
    // A single upsert is served here, for a document and for a row. It is not handed off.
    for (target, field) in [(format!("{BOOKS}/b1"), "title"), (format!("{PEOPLE}/r1"), "name")] {
        let body = json!({"data":{field:"Upserted"}});
        let answer = send_json(&platform, "PUT", &target, &headers, Some(&body)).await;
        assert_eq!(answer.status, 200, "PUT {target}: {}", answer.raw);
        assert_eq!(answer.body[field], "Upserted", "PUT {target}");
        assert!(!answer.headers.contains_key("x-appwrite-unported-reason"), "PUT {target}");
        assert!(sent.lock().unwrap().is_empty(), "PUT {target}");
    }
    assert_eq!(staged.len(), 8);
    for (method, target, body) in staged {
        let answer = send_json(&platform, method, &target, &headers, Some(&body)).await;
        assert_eq!(answer.kind(), "transaction_not_found", "{method} {target} {body}: {}", answer.raw);
        assert!(!answer.headers.contains_key("x-appwrite-unported-reason"), "{method} {target}");
        assert!(sent.lock().unwrap().is_empty(), "{method} {target}");
    }

    // A single write stays here and exercises the same recorders.
    let create = json!({"rowId":"r2", "data":{"name":"Grace"}});
    let created = send_json(&platform, "POST", PEOPLE, &headers, Some(&create)).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let answer = send_json(&platform, "PATCH", &format!("{NOTES}/n2"), &headers, Some(&grant)).await;
    assert_eq!(answer.body["$id"], "n2", "{}", answer.raw);
    settle().await;
    assert!(sent.lock().unwrap().is_empty());
    assert!(files() != before);
    let effects = support::effects(&commands);
    assert!(effects.iter().any(|c| c.starts_with("PUBLISH ")));
    assert!(effects.iter().any(|c| c.ends_with("v1-stats-usage")));
    assert!(cache.take_purged().iter().any(|k| k.ends_with(":collection:notes")));
    remove_databases(test);
}

/// DocumentRead is emitted even on cache hits, so a second lookup in the action cannot hide
/// behind the collection loaded by the check.
#[utopia_async::test]
async fn checking_relationships_reuses_the_actions_schema_reads() {
    use appwrite_core::platform::{Context, Hooks};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use utopia_database::database::Hook;
    use utopia_database::event::Domain;

    #[derive(Clone, Default)]
    struct Reads {
        parents: Arc<Mutex<Vec<(String, String)>>>,
        handles: Arc<AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl utopia_database::hook::Lifecycle for Reads {
        async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
            if let Domain::DocumentRead { collection, document } = event
                && (collection == "databases" || collection.starts_with("database_"))
            {
                self.parents.lock().unwrap().push((collection.clone(), document.id().to_owned()));
            }
            Ok(())
        }
    }

    impl Hooks for Reads {
        fn databases_db<'a>(
            &'a self,
            _: &'a mut Context,
            _: &'a Document,
        ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<Option<utopia_database::Database>>> {
            self.handles.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { Ok(None) })
        }

        fn database(&self, _: &Context, db: &utopia_database::Database) -> appwrite_core::Result<()> {
            db.add_hook(Hook::lifecycle(Arc::new(self.clone())))?;
            Ok(())
        }
    }

    let key = write_key();
    let headers = [("x-appwrite-key", key.as_str())];
    for edition in ["self-hosted", "cloud"] {
        let test = format!("write-schema-{edition}");
        let pools = support::pools(&test).await;
        let seeded = support::seed(&pools).await;
        let reads = Reads::default();
        let platform = support::platform_with(
            &pools,
            Arc::new(utopia_cache::Memory::new()),
            support::fake_redis(support::Commands::default()),
            None,
            edition,
            Arc::new(reads.clone()),
        )
        .await
        .module(&appwrite_databases::Databases);
        let posts = "/v1/databases/legacy/collections/posts/documents";
        let rows = "/v1/tablesdb/legacy/tables/posts/rows";
        // A caller without the write scope must not reach the schema check.
        let reader = support::key(&["documents.read"]);
        let denied = send_json(
            &platform,
            "PATCH",
            &format!("{posts}/p1"),
            &[("x-appwrite-key", &reader)],
            Some(&json!({"data":{"author":"a2"}})),
        )
        .await;
        assert_eq!((denied.status, denied.kind()), (401, "general_unauthorized_scope"));
        assert!(reads.parents.lock().unwrap().is_empty());

        // Both editions should read each parent exactly once. The existing author of p1 is untouched.
        for (method, target, body, status) in [
            ("POST", posts.to_owned(), json!({"documentId":"p3","data":{"title":"New"}}), 201),
            ("PATCH", format!("{posts}/p1"), json!({"data":{"title":"Edited"}}), 200),
            ("POST", rows.to_owned(), json!({"rowId":"p4","data":{"title":"New"}}), 201),
            ("PATCH", format!("{rows}/p1"), json!({"data":{"title":"Revised"}}), 200),
        ] {
            let answer = send_json(&platform, method, &target, &headers, Some(&body)).await;
            assert_eq!(answer.status, status, "{edition} {method} {target}: {}", answer.raw);
            assert_eq!(reads.handles.swap(0, Ordering::Relaxed), 1, "{edition} {method} {target}");
            let actual = std::mem::take(&mut *reads.parents.lock().unwrap());
            assert_eq!(
                actual,
                [
                    ("databases".to_owned(), "legacy".to_owned()),
                    (format!("database_{}", seeded.legacy), "posts".to_owned()),
                ],
                "{edition} {method} {target}"
            );
        }
        // Both editions reuse the two parent reads. Cloud DELETE also checks the database
        // library's table definition once before rate limiting, outside this catalog hook.
        for target in [format!("{BOOKS}/b1"), "/v1/tablesdb/legacy/tables/books/rows/b2".to_owned()] {
            for (method, path, body, status) in [
                ("PATCH", format!("{target}/pages/increment"), Some(json!({})), 200),
                ("PATCH", format!("{target}/pages/decrement"), Some(json!({})), 200),
                ("DELETE", target, None, 204),
            ] {
                let answer = send_json(&platform, method, &path, &headers, body.as_ref()).await;
                assert_eq!(answer.status, status, "{edition} {path}: {}", answer.raw);
                assert_eq!(reads.handles.swap(0, Ordering::Relaxed), 1, "{edition} {path}");
                assert_eq!(
                    std::mem::take(&mut *reads.parents.lock().unwrap()),
                    [
                        ("databases".to_owned(), "legacy".to_owned()),
                        (format!("database_{}", seeded.legacy), "books".to_owned()),
                    ],
                    "{edition} {path}"
                );
            }
        }
        remove_databases(&test);
    }
}

/// `testUpdateDocument`: the attributes given change, the rest stay; the event, its mirrored
/// table events and realtime channels go out.
#[utopia_async::test]
async fn a_key_updates_a_document() {
    let stack = stack("update-document").await;
    let updated = keyed(&stack, "PATCH", &format!("{BOOKS}/b1"), json!({"data": {"title": "Dune Messiah"}})).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    assert_eq!(updated.body["title"], "Dune Messiah");
    assert_eq!(updated.body["pages"], 412);
    assert_eq!(updated.body["$collectionId"], "books");
    settle().await;
    let published = realtime(&stack);
    assert_eq!(published.len(), 1, "{published:?}");
    let data = &published[0]["data"];
    let events: Vec<&str> = data["events"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
    assert_eq!(events[0], "databases.legacy.collections.books.documents.b1.update");
    assert_eq!(events[1], "databases.legacy.tables.books.rows.b1.update");
    assert!(events.contains(&"databases.*.collections.*.documents.*.update"), "{events:?}");
    assert!(events.contains(&"databases.*.tables.*.rows.*"), "{events:?}");
    let channels: Vec<&str> = data["channels"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
    assert_eq!(
        channels,
        [
            "documents",
            "databases.legacy.collections.books.documents",
            "databases.legacy.collections.books.documents.b1",
            "rows",
            "databases.legacy.tables.books.rows",
            "databases.legacy.tables.books.rows.b1",
            "tablesdb.legacy.tables.books.rows",
            "tablesdb.legacy.tables.books.rows.b1",
            "documents.update",
            "databases.legacy.collections.books.documents.update",
            "databases.legacy.collections.books.documents.b1.update",
            "rows.update",
            "databases.legacy.tables.books.rows.update",
            "databases.legacy.tables.books.rows.b1.update",
            "tablesdb.legacy.tables.books.rows.update",
            "tablesdb.legacy.tables.books.rows.b1.update",
        ]
    );
    assert_eq!(published[0]["roles"], json!(["users"]));
    assert_eq!(data["payload"]["title"], "Dune Messiah");
    assert_eq!(data["payload"]["$sequence"], updated.body["$sequence"]);

    // Older clients get integer sequences. Events keep the current wire format.
    let key = write_key();
    let legacy = call(
        &stack,
        "PATCH",
        &format!("{BOOKS}/b1"),
        &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.8.0")],
        json!({"data": {"title": "Children of Dune"}}),
    )
    .await;
    assert_eq!(legacy.status, 200);
    assert!(legacy.body["$sequence"].is_number());
    settle().await;
    let published = realtime(&stack);
    assert_eq!(published.len(), 1);
    assert_eq!(published[0]["data"]["payload"]["$sequence"], updated.body["$sequence"]);
    remove_databases("update-document");
}

#[utopia_async::test]
async fn empty_updates_without_fallback_validate_before_opening_the_database() {
    let test = "empty-update-remote";
    let stack = support::cloud_stack(test).await;
    for (path, kind) in [
        ("/v1/databases/remote/collections/books/documents/b1", "document_missing_payload"),
        ("/v1/tablesdb/remote/tables/books/rows/b1", "row_missing_payload"),
    ] {
        let answer = keyed(&stack, "PATCH", path, json!({})).await;
        assert_eq!((answer.status, answer.kind()), (400, kind), "{}", answer.raw);
        let clear = keyed(&stack, "PATCH", path, json!({"permissions":[]})).await;
        assert_eq!(clear.headers["x-appwrite-unported-reason"], "dedicatedDatabase");
    }
    remove_databases(test);
}

/// `Update.php:111-115` and `147-149`: nothing to change, and a missing document.
#[utopia_async::test]
async fn an_update_of_nothing_or_of_no_document_is_refused() {
    let stack = stack("update-missing").await;
    let nothing = keyed(&stack, "PATCH", &format!("{BOOKS}/b1"), json!({})).await;
    assert_eq!(nothing.kind(), "document_missing_payload", "{}", nothing.raw);
    let row = keyed(&stack, "PATCH", &format!("{PEOPLE}/r1"), json!({"data": {}})).await;
    assert_eq!(row.kind(), "row_missing_payload", "{}", row.raw);
    let missing = keyed(&stack, "PATCH", &format!("{BOOKS}/nope"), json!({"data": {"title": "x"}})).await;
    assert_eq!(
        missing.error(),
        (404, "document_not_found", 404, "Document with the requested ID 'nope' could not be found.")
    );
    let missing = keyed(&stack, "PATCH", &format!("{PEOPLE}/nope"), json!({"data": {"name": "x"}})).await;
    assert_eq!(missing.kind(), "row_not_found");
    remove_databases("update-missing");
}

/// `testUpdateDocument`'s operators: an increment given as its JSON.
#[utopia_async::test]
async fn an_operator_updates_in_place() {
    let stack = stack("update-operator").await;
    let increment = json!({"method": "increment", "values": [8]}).to_string();
    let updated = keyed(&stack, "PATCH", &format!("{BOOKS}/b1"), json!({"data": {"pages": increment}})).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    assert_eq!(updated.body["pages"], 420);
    let invalid = json!({"method": "increment", "values": "x"}).to_string();
    let refused = keyed(&stack, "PATCH", &format!("{BOOKS}/b1"), json!({"data": {"pages": invalid}})).await;
    assert_eq!(
        refused.error(),
        (
            400,
            "general_bad_request",
            400,
            "Invalid operator for attribute \"pages\": Invalid operator values. Must be an array, got string"
        )
    );
    remove_databases("update-operator");
}

/// `testDocumentsWithPermissions`: a user creates a document of a collection with document
/// security, holding all its permissions by default, and may grant only roles they hold.
#[utopia_async::test]
async fn a_user_grants_only_roles_they_hold() {
    let stack = stack("user-permissions").await;
    support::grant(&stack.seeded, "notes", &["create(\"users\")"]).await;
    let created = call(&stack, "POST", NOTES, &[ADA], json!({"documentId": "n9", "data": {"text": "mine"}})).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    assert_eq!(
        created.body["$permissions"],
        json!(["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"])
    );
    let refused = call(
        &stack,
        "POST",
        NOTES,
        &[ADA],
        json!({"documentId": "n8", "data": {"text": "theirs"}, "permissions": ["read(\"user:u2\")"]}),
    )
    .await;
    assert_eq!(refused.status, 401, "{}", refused.raw);
    assert_eq!(refused.kind(), "user_unauthorized");
    assert!(refused.body["message"].as_str().unwrap().starts_with("Permissions must be one of: ("), "{}", refused.raw);
    // Bob holds no update permission on Ada's note.
    let other = call(&stack, "PATCH", &format!("{NOTES}/n9"), &[BOB], json!({"data": {"text": "hijacked"}})).await;
    assert_eq!(other.status, 401, "{}", other.raw);
    // `write` stands for update and delete.
    let written = call(
        &stack,
        "PATCH",
        &format!("{NOTES}/n9"),
        &[ADA],
        json!({"permissions": ["read(\"user:u1\")", "write(\"user:u1\")"]}),
    )
    .await;
    assert_eq!(written.status, 200, "{}", written.raw);
    assert_eq!(
        written.body["$permissions"],
        json!(["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"])
    );
    remove_databases("user-permissions");
}

/// `testDeleteDocument`: 204, the document gone, one write with `X-Debug-Operations: 1`.
#[utopia_async::test]
async fn a_key_deletes_a_document() {
    let stack = stack("delete-document").await;
    let deleted = keyed(&stack, "DELETE", &format!("{BOOKS}/b2"), json!({})).await;
    assert_eq!(deleted.status, 204, "{}", deleted.raw);
    assert_eq!(deleted.headers.get("x-debug-operations").map(String::as_str), Some("1"));
    let key = write_key();
    let read = stack.get(&format!("{BOOKS}/b2"), &[("x-appwrite-key", &key)]).await;
    assert_eq!(read.kind(), "document_not_found");
    let again = keyed(&stack, "DELETE", &format!("{BOOKS}/b2"), json!({})).await;
    assert_eq!(again.kind(), "document_not_found");
    let row = keyed(&stack, "DELETE", &format!("{PEOPLE}/r1"), json!({})).await;
    assert_eq!(row.status, 204, "{}", row.raw);
    settle().await;
    let published = realtime(&stack);
    let events: Vec<&str> = published.iter().filter_map(|m| m["data"]["events"][0].as_str()).collect();
    assert!(events.contains(&"databases.legacy.collections.books.documents.b2.delete"), "{events:?}");
    // A TablesDB database names its events as TablesDB does, paired with the legacy names.
    assert!(events.contains(&"tablesdb.tables.tables.people.rows.r1.delete"), "{events:?}");
    remove_databases("delete-document");
}

/// `testCreateRow`, `testUpdateRow`: TablesDB's names for the same writes.
#[utopia_async::test]
async fn rows_are_created_and_updated() {
    let (log, _guard) = ReceiptLog::capture();
    let stack = support::cloud_stack("rows-write").await;
    let created = keyed(&stack, "POST", PEOPLE, json!({"rowId": "r2", "data": {"name": "Grace"}})).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    assert_eq!(created.body["$tableId"], "people");
    assert_eq!(created.body["$databaseId"], "tables");
    assert!(created.body.get("$collectionId").is_none(), "{}", created.raw);
    let updated = keyed(&stack, "PATCH", &format!("{PEOPLE}/r2"), json!({"data": {"name": "Grace Hopper"}})).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    assert_eq!(updated.body["name"], "Grace Hopper");
    let lines = log.lines();
    // The committed update is counted, not logged.
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("createRow"), "{lines:?}");
    assert_eq!(lines[0].split_whitespace().filter(|part| part.contains("_sequence=")).count(), 4, "{lines:?}");
    remove_databases("rows-write");
}

/// `testOneToManyRelationship`: a nested related document is created with its parent, metered
/// as two writes, and gets a generated ID.
#[utopia_async::test]
async fn nested_creates_and_upserts_commit_with_the_parent() {
    let stack = stack("nested-create").await;
    let created = keyed(
        &stack,
        "POST",
        "/v1/databases/legacy/collections/posts/documents",
        json!({"documentId": "p9", "data": {"title": "Nested", "author": {"name": "Grace"}}}),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let usage = stack.usage().await;
    let writes: Vec<_> = usage.iter().filter(|m| m.0 == "databases.operations.writes").map(|m| m.1).collect();
    assert_eq!(writes, [2], "{usage:?}");
    let invalid = keyed(
        &stack,
        "POST",
        "/v1/databases/legacy/collections/posts/documents",
        json!({"documentId": "p8", "data": {"title": "Nested", "author": 5}}),
    )
    .await;
    assert_eq!(
        invalid.error(),
        (
            400,
            "relationship_value_invalid",
            400,
            "Relationship value must be an object, document ID string, or associative array"
        )
    );
    let target = "/v1/databases/legacy/collections/posts/documents/p8";
    let saved =
        keyed(&stack, "PUT", target, json!({"data": {"title": "Nested", "author": {"$id": "a8", "name": "Grace"}}}))
            .await;
    assert_eq!(saved.status, 200, "{}", saved.raw);
    let author =
        stack.get("/v1/databases/legacy/collections/authors/documents/a8", &[("x-appwrite-key", &write_key())]).await;
    assert_eq!(author.body["name"], "Grace", "{}", author.raw);
    let failed =
        keyed(&stack, "PUT", target, json!({"data": {"title": 5, "author": {"$id": "a9", "name": "Rollback"}}})).await;
    assert_eq!(failed.kind(), "document_invalid_structure", "{}", failed.raw);
    let absent =
        stack.get("/v1/databases/legacy/collections/authors/documents/a9", &[("x-appwrite-key", &write_key())]).await;
    assert_eq!(absent.kind(), "document_not_found", "{}", absent.raw);
    remove_databases("nested-create");
}

/// `Delete.php`'s `triggerRelationshipUpdates()`: deleting a post changes its author on the other
/// side of their two-way relationship, and the author's subscribers get an update of it, after
/// which the delete's own event goes out.
#[utopia_async::test]
async fn a_delete_tells_the_two_way_related_documents_subscribers() {
    let stack = stack("delete-related").await;
    realtime(&stack);
    let deleted = keyed(&stack, "DELETE", "/v1/databases/legacy/collections/posts/documents/p1", json!({})).await;
    assert_eq!(deleted.status, 204, "{}", deleted.raw);
    settle().await;
    let published = realtime(&stack);
    let first: Vec<&str> = published.iter().filter_map(|m| m["data"]["events"][0].as_str()).collect();
    let update = published
        .iter()
        .find(|m| m["data"]["events"][0] == "databases.legacy.collections.authors.documents.a1.update")
        .unwrap_or_else(|| panic!("no update of the author: {first:?}"));
    let data = &update["data"];
    assert_eq!(data["payload"]["$id"], "a1");
    assert_eq!(data["payload"]["$collectionId"], "authors");
    assert_eq!(data["payload"]["$databaseId"], "legacy");
    // The author's relationships are left out of what its subscribers get.
    assert!(data["payload"].get("posts").is_none() && data["payload"].get("publisher").is_none(), "{data}");
    let channels: Vec<&str> = data["channels"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
    assert!(channels.contains(&"databases.legacy.collections.authors.documents.a1.update"), "{channels:?}");
    assert_eq!(update["roles"], json!(["any"]));
    assert_eq!(first.last(), Some(&"databases.legacy.collections.posts.documents.p1.delete"), "{first:?}");
    remove_databases("delete-related");
}

/// `withPermissionPurge()`: an update that sets permissions on a collection with document
/// security purges the collection's cached list responses before and after the write; one that
/// keeps them, or on a collection without document security, purges none.
#[utopia_async::test]
async fn a_permission_update_purges_the_cached_lists_of_a_secured_collection() {
    let cache = std::sync::Arc::new(support::CountingCache::default());
    let stack = support::stack_with_cache("permission-purge", cache.clone()).await;
    let lists = |purged: &[String], collection: &str| {
        let suffix = format!(":collection:{collection}");
        purged.iter().filter(|key| key.ends_with(&suffix)).count()
    };
    cache.take_purged();
    for method in ["PATCH", "PUT"] {
        let granted =
            keyed(&stack, method, &format!("{NOTES}/n2"), json!({"permissions": ["read(\"any\")", "update(\"any\")"]}))
                .await;
        assert_eq!(granted.status, 200, "{}", granted.raw);
        let purged = cache.take_purged();
        assert_eq!(lists(&purged, "notes"), 2, "{purged:?}");
        let kept = keyed(&stack, method, &format!("{NOTES}/n2"), json!({"data": {"text": "still anyone's"}})).await;
        assert_eq!(kept.status, 200, "{}", kept.raw);
        assert_eq!(lists(&cache.take_purged(), "notes"), 0);
    }
    let unsecured = keyed(&stack, "PATCH", &format!("{BOOKS}/b1"), json!({"permissions": ["read(\"any\")"]})).await;
    assert_eq!(unsecured.status, 200, "{}", unsecured.raw);
    assert_eq!(lists(&cache.take_purged(), "books"), 0);
    remove_databases("permission-purge");
}

/// `Http/Init/TransactionParam.php`: a `transactionId` sent in a write's query string alone is
/// refused, so the write is never applied where the caller meant to stage it.
#[utopia_async::test]
async fn a_transaction_in_the_query_string_is_refused() {
    let stack = stack("transaction-query").await;
    let refused =
        keyed(&stack, "PATCH", &format!("{BOOKS}/b1?transactionId=t1"), json!({"data": {"title": "x"}})).await;
    assert_eq!(
        refused.error(),
        (
            400,
            "general_argument_invalid",
            400,
            "Param \"transactionId\" must be sent in the request body for PATCH requests. It was sent in the query string, where it would be ignored and the operation applied immediately instead of being staged."
        )
    );
    let deleted = keyed(&stack, "DELETE", &format!("{BOOKS}/b2?transactionId=t1"), json!({})).await;
    assert_eq!(deleted.kind(), "general_argument_invalid", "{}", deleted.raw);
    let key = write_key();
    let kept = stack.get(&format!("{BOOKS}/b1"), &[("x-appwrite-key", &key)]).await;
    assert_eq!(kept.body["title"], "Dune");
    remove_databases("transaction-query");
}

fn format(name: &str, options: Json) -> utopia_database::attribute::Format {
    let (utopia_database::Value::Array(options) | utopia_database::Value::Object(options)) =
        utopia_database::Value::from_json(&options)
    else {
        unreachable!()
    };
    utopia_database::attribute::Format::new(name, options).unwrap()
}

/// `app/init/database/formats.php`: an attribute's `enum`, `intRange` and `floatRange` format
/// checks what a create or an update writes, refused as PHP's `Structure` words it.
#[utopia_async::test]
async fn attribute_formats_check_what_is_written() {
    use utopia_database::Attribute;
    let stack = stack("attribute-formats").await;
    support::collection_of(
        &stack.seeded.db,
        &stack.seeded.legacy,
        "legacy",
        "orders",
        &["read(\"any\")"],
        false,
        true,
        vec![
            support::column(
                Attribute::string("status", 16).format(format("enum", json!({"elements": ["draft", "paid"]}))),
                "string",
            ),
            support::column(
                Attribute::integer("units").format(format("intRange", json!({"min": 1, "max": 10}))),
                "integer",
            ),
            support::column(
                Attribute::double("ratio").format(format("floatRange", json!({"min": 0, "max": 1}))),
                "double",
            ),
            support::column(Attribute::string("contact", 64).format(format("email", json!({}))), "string"),
        ],
    )
    .await;
    const ORDERS: &str = "/v1/databases/legacy/collections/orders/documents";
    let created = keyed(
        &stack,
        "POST",
        ORDERS,
        json!({"documentId": "o1", "data": {"status": "draft", "units": 3, "ratio": 0.5, "contact": "ada@example.com"}}),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let updated =
        keyed(&stack, "PATCH", &format!("{ORDERS}/o1"), json!({"data": {"status": "paid", "units": 10}})).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    for (data, message) in [
        (
            json!({"status": "Paid"}),
            "Invalid document structure: Attribute \"status\" has invalid format. Value must be one of (draft, paid)",
        ),
        (
            json!({"units": 11}),
            "Invalid document structure: Attribute \"units\" has invalid format. Value must be a valid range between 1 and 10",
        ),
        (
            json!({"ratio": 1.5}),
            "Invalid document structure: Attribute \"ratio\" has invalid format. Value must be a valid range between 0 and 1",
        ),
        (
            json!({"contact": "ada"}),
            "Invalid document structure: Attribute \"contact\" has invalid format. Value must be a valid email address",
        ),
    ] {
        let refused = keyed(&stack, "PATCH", &format!("{ORDERS}/o1"), json!({ "data": data })).await;
        assert_eq!(refused.error(), (400, "document_invalid_structure", 400, message), "{data}");
    }
    let refused = keyed(&stack, "POST", ORDERS, json!({"documentId": "o2", "data": {"status": "lost"}})).await;
    assert_eq!(refused.kind(), "document_invalid_structure", "{}", refused.raw);
    for (field, direction, body, limit) in [
        ("ratio", "increment", json!({"value": 0.25, "max": 0.6}), "maximum value of 0.6"),
        ("ratio", "decrement", json!({"value": 0.25, "min": 0.4}), "minimum value of 0.4"),
        ("ratio", "increment", json!({}), "maximum value of 1"),
        ("ratio", "decrement", json!({}), "minimum value of 0"),
        ("units", "increment", json!({}), "maximum value of 10"),
    ] {
        let refused = keyed(&stack, "PATCH", &format!("{ORDERS}/o1/{field}/{direction}"), body).await;
        assert_eq!(refused.kind(), "attribute_limit_exceeded", "{}", refused.raw);
        assert_eq!(refused.body["message"], format!("Attribute \"{field}\" has reached the {limit}"));
    }
    remove_databases("attribute-formats");
}

/// `Realtime::send()`: a write no connection could hear of publishes nothing. `notes` has no
/// collection permission, so a note without read permissions reaches no role; one Ada reads
/// reaches her.
#[utopia_async::test]
async fn a_write_nobody_can_read_publishes_no_realtime_message() {
    let stack = stack("realtime-unread").await;
    let created =
        keyed(&stack, "POST", NOTES, json!({"documentId": "n7", "data": {"text": "private"}, "permissions": []})).await;
    assert_eq!(created.status, 201, "{}", created.raw);
    let updated = keyed(&stack, "PATCH", &format!("{NOTES}/n7"), json!({"data": {"text": "still private"}})).await;
    assert_eq!(updated.status, 200, "{}", updated.raw);
    let deleted = keyed(&stack, "DELETE", &format!("{NOTES}/n7"), json!({})).await;
    assert_eq!(deleted.status, 204, "{}", deleted.raw);
    settle().await;
    assert_eq!(realtime(&stack), Vec::<Json>::new());
    let read = keyed(&stack, "PATCH", &format!("{NOTES}/n1"), json!({"data": {"text": "Ada's"}})).await;
    assert_eq!(read.status, 200, "{}", read.raw);
    settle().await;
    let published = realtime(&stack);
    assert_eq!(published.len(), 1, "{published:?}");
    assert_eq!(published[0]["roles"], json!(["user:u1"]));
    remove_databases("realtime-unread");
}

#[utopia_async::test]
async fn upsert_defaults_inherits_and_checks_only_supplied_permissions() {
    let stack = stack("upsert-permissions").await;
    support::grant(&stack.seeded, "notes", &["create(\"users\")"]).await;
    let target = format!("{NOTES}/n9");
    let created = call(&stack, "PUT", &target, &[ADA], json!({"data":{"text":"new"}})).await;
    assert_eq!(created.status, 200, "{}", created.raw);
    assert_eq!(
        created.body["$permissions"],
        json!(["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"])
    );
    assert_eq!(created.body["$collectionId"], "notes");
    let denied = call(&stack, "PUT", &target, &[BOB], json!({"data": {"text": "refused"}})).await;
    assert_eq!(denied.kind(), "user_unauthorized", "{}", denied.raw);
    let grants = json!(["read(\"user:u2\")", "update(\"user:u1\")"]);
    let granted = keyed(&stack, "PUT", &target, json!({"permissions":grants})).await;
    assert_eq!(granted.status, 200, "{}", granted.raw);
    let inherited = call(&stack, "PUT", &target, &[ADA], json!({"data":{"text":"changed"}})).await;
    assert_eq!(inherited.status, 200, "{}", inherited.raw);
    assert_eq!(inherited.body["$permissions"], grants);
    let unchanged = call(&stack, "PUT", &target, &[ADA], json!({"data":{"text":"changed"}})).await;
    assert_eq!(unchanged.status, 200, "{}", unchanged.raw);
    assert_eq!(unchanged.body, json!({}), "{}", unchanged.raw);
    let refused = call(&stack, "PUT", &target, &[ADA], json!({"permissions":grants})).await;
    assert_eq!(refused.kind(), "user_unauthorized", "{}", refused.raw);
    let row = format!("{PEOPLE}/r2");
    for name in ["Ada", "Grace", "Grace"] {
        let saved = keyed(&stack, "PUT", &row, json!({"data":{"name":name}})).await;
        assert_eq!(saved.status, 200, "{}", saved.raw);
        assert_eq!(saved.body["name"], name);
        assert_eq!(saved.body["$tableId"], "people");
        assert!(saved.body["$sequence"].is_string());
    }
    remove_databases("upsert-permissions");
}

#[utopia_async::test]
async fn atomic_changes_round_and_enforce_bounds_on_both_apis() {
    let (log, _guard) = ReceiptLog::capture();
    let stack = stack("numeric-changes").await;
    let document = format!("{BOOKS}/b1");
    let row = "/v1/tablesdb/legacy/tables/books/rows/b1";
    let increment = format!("{document}/pages/increment");
    let decrement = format!("{row}/pages/decrement");
    let added = keyed(&stack, "PATCH", &increment, json!({})).await;
    assert_eq!(added.status, 200, "{}", added.raw);
    assert_eq!(added.body["pages"], 413);
    assert_eq!(added.body["$collectionId"], "books");
    let refused = keyed(&stack, "PATCH", &increment, json!({"max":413.9})).await;
    assert_eq!(
        refused.error(),
        (400, "attribute_limit_exceeded", 400, "Attribute \"pages\" has reached the maximum value of 413")
    );
    let subtracted = keyed(&stack, "PATCH", &decrement, json!({"value":"1.5"})).await;
    assert_eq!(subtracted.status, 200, "{}", subtracted.raw);
    assert_eq!(subtracted.body["pages"], 411);
    assert_eq!(subtracted.body["$tableId"], "books");
    let refused = keyed(&stack, "PATCH", &decrement, json!({"min":410.1})).await;
    assert_eq!(
        refused.error(),
        (400, "column_limit_exceeded", 400, "Column \"pages\" has reached the minimum value of 411")
    );
    // Explicit null leaves the bound unset, just like omitting it.
    for (target, parent) in [(document.as_str(), "$collectionId"), (row, "$tableId")] {
        let added = keyed(&stack, "PATCH", &format!("{target}/pages/increment"), json!({"max":null})).await;
        assert_eq!(added.status, 200, "{}", added.raw);
        assert_eq!(added.body[parent], "books");
        assert_eq!(added.body["pages"], 412);
        let subtracted = keyed(&stack, "PATCH", &format!("{target}/pages/decrement"), json!({"min":null})).await;
        assert_eq!(subtracted.status, 200, "{}", subtracted.raw);
        assert_eq!(subtracted.body[parent], "books");
        assert_eq!(subtracted.body["pages"], 411);
    }
    let invalid = keyed(&stack, "PATCH", &format!("{row}/title/increment"), json!({})).await;
    assert_eq!(invalid.kind(), "attribute_type_invalid", "{}", invalid.raw);
    let missing = keyed(&stack, "PATCH", &format!("{row}/absent/increment"), json!({})).await;
    assert_eq!(missing.kind(), "column_not_found", "{}", missing.raw);
    let bad = keyed(&stack, "PATCH", &decrement, json!({"value":0})).await;
    assert_eq!(bad.kind(), "general_argument_invalid", "{}", bad.raw);
    let denied = call(&stack, "PATCH", &increment, &[ADA], json!({})).await;
    assert_eq!(denied.kind(), "user_unauthorized", "{}", denied.raw);
    let unreadable = call(&stack, "PATCH", &increment, &[], json!({})).await;
    assert_eq!(unreadable.kind(), "document_not_found", "{}", unreadable.raw);

    let gone = keyed(&stack, "PATCH", &format!("{BOOKS}/absent/pages/decrement"), json!({})).await;
    assert_eq!(gone.kind(), "document_not_found", "{}", gone.raw);

    // Every refusal is logged with its reason, and nothing else of the request.
    let documents = "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId/:attribute";
    let rows = "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column";
    let refusals = [
        (documents, "increment", 400, "attribute_limit_exceeded"),
        (rows, "decrement", 400, "column_limit_exceeded"),
        (rows, "increment", 400, "attribute_type_invalid"),
        (rows, "increment", 404, "column_not_found"),
        (rows, "decrement", 400, "general_argument_invalid"),
        (documents, "increment", 401, "user_unauthorized"),
        (documents, "increment", 404, "document_not_found"),
        (documents, "decrement", 404, "document_not_found"),
    ];
    let expected = refusals.map(|(route, change, status, error)| {
        format!("method=\"PATCH\" route=\"{route}/{change}\" project=\"p1\" request_mode=\"default\" status={status} error=\"{error}\"")
    });
    assert_eq!(log.fields("request refused"), expected);

    support::transaction_collections(&stack.seeded.db).await;
    let tx = keyed(&stack, "POST", "/v1/databases/transactions", json!({})).await;
    assert_eq!(tx.status, 201);
    let id = tx.body["$id"].as_str().unwrap();
    for path in [&increment, &decrement] {
        let missing = keyed(&stack, "PATCH", path, json!({"transactionId":"missing"})).await;
        assert_eq!(missing.kind(), "general_bad_request");
        let delta = keyed(&stack, "PATCH", path, json!({"transactionId":id, "value":"3"})).await;
        assert_eq!(delta.status, 200);
        assert_eq!(delta.body["pages"], 3);
    }
    let transaction = stack.get(&format!("/v1/databases/transactions/{id}"), &[("x-appwrite-key", &write_key())]).await;
    assert_eq!(transaction.body["operations"], 2);
    let read = stack.get(&document, &[("x-appwrite-key", &write_key())]).await;
    assert_eq!(read.body["pages"], 411);
    remove_databases("numeric-changes");
}

#[utopia_async::test]
async fn timestamps_are_validated_after_params_before_the_action() {
    let stack = stack("timestamp-order").await;
    let key = write_key();
    let headers = [("x-appwrite-key", key.as_str()), ("x-appwrite-timestamp", "not-a-date")];
    let target = "/v1/databases/missing/collections/books/documents/b1";
    for method in ["PUT", "PATCH"] {
        let invalid = call(&stack, method, target, &headers, json!({"permissions": ["invalid"]})).await;
        assert!(invalid.body["message"].as_str().unwrap().contains("permissions"), "{}", invalid.raw);
        for body in [json!({}), json!({"data": {"pages": 42}, "transactionId": "tx"})] {
            let refused = call(&stack, method, target, &headers, body).await;
            assert_eq!(
                refused.error(),
                (400, "general_argument_invalid", 400, "Invalid X-Appwrite-Timestamp header value")
            );
        }
    }
    // A delete reads the header before it looks for the database or the document.
    for target in [
        target,
        &format!("{BOOKS}/missing"),
        &format!("{BOOKS}/b1"),
        "/v1/tablesdb/missing/tables/books/rows/b1",
        &format!("{PEOPLE}/missing"),
    ] {
        for body in [json!({}), json!({"transactionId": "tx"})] {
            let refused = call(&stack, "DELETE", target, &headers, body).await;
            assert_eq!(
                refused.error(),
                (400, "general_argument_invalid", 400, "Invalid X-Appwrite-Timestamp header value"),
                "{target}"
            );
        }
        let long = call(&stack, "DELETE", &format!("{target}{}", "a".repeat(37)), &headers, json!({})).await;
        assert!(long.body["message"].as_str().unwrap().contains("Invalid `"), "{target}: {}", long.raw);
    }
    // PHP's `empty()` skips "0" as it does a missing header.
    let zero = [("x-appwrite-key", key.as_str()), ("x-appwrite-timestamp", "0")];
    for method in ["PATCH", "DELETE"] {
        let answer = call(&stack, method, target, &zero, json!({"data": {"pages": 42}})).await;
        assert_eq!(answer.body["type"], "database_not_found", "{method}: {}", answer.raw);
    }
    assert!(!stack.usage().await.iter().any(|metric| metric.0 == "databases.operations.writes"));
    remove_databases("timestamp-order");
}

#[utopia_async::test]
async fn upserts_and_counters_publish_the_result_and_meter_one_write() {
    let stack = stack("upsert-events").await;
    let record = format!("{BOOKS}/b3");
    for (method, target, body, event, pages) in [
        ("PUT", record.clone(), json!({"data": {"title": "Dune", "pages": 412}}), "upsert", 412),
        ("PATCH", format!("{record}/pages/increment"), json!({}), "update", 413),
    ] {
        let answer = keyed(&stack, method, &target, body).await;
        assert_eq!(answer.status, 200, "{}", answer.raw);
        let usage = stack.usage().await;
        let writes: Vec<_> = usage.iter().filter(|m| m.0 == "databases.operations.writes").collect();
        assert_eq!(writes.len(), 1, "{usage:?}");
        assert_eq!((writes[0].1, writes[0].2.as_str(), writes[0].3.as_str()), (1, "database", "legacy"));
        let published = realtime(&stack);
        assert_eq!(published.len(), 1, "{published:?}");
        let data = &published[0]["data"];
        assert_eq!(data["events"][0], format!("databases.legacy.collections.books.documents.b3.{event}"));
        assert_eq!(data["events"][1], format!("databases.legacy.tables.books.rows.b3.{event}"));
        assert_eq!(data["payload"]["pages"], pages);
        assert_eq!(data["payload"]["$id"], "b3");
    }
    remove_databases("upsert-events");
}

/// An update writes a row's encrypted columns back as they were: the bytes `encrypt` was given,
/// UTF-8 or not, in a column, an array and a related row. A value that does not decrypt stays as
/// stored until a write replaces it.
#[test]
fn encrypted_values_are_written_back_exactly() {
    run_nested_write_test(encrypted_values);
}

// Updating a row and its related row in one request needs more than the
// default 2 MiB test thread stack in an unoptimized build.
fn run_nested_write_test<F: Future<Output = ()> + 'static>(test: fn() -> F) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || utopia_async::Builder::current_thread().build().expect("a runtime").block_on(test()))
        .expect("a thread")
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e));
}

async fn encrypted_values() {
    set_encryption_key();
    let stack = stack("encrypted-bytes").await;
    let Seeded { db, legacy, .. } = &stack.seeded;
    let columns = |related: Column| {
        vec![
            column(Attribute::string("text", 128), "string"),
            column(Attribute::string("secret", 2048).filters(["encrypt"]), "string"),
            column(Attribute::string("codes", 2048).array(true).filters(["encrypt"]), "string"),
            column(Attribute::string("api.key", 2048).filters(["encrypt"]), "string"),
            related,
        ]
    };
    let boxes = relationship("box", "boxes", "manyToOne", "vaults", "parent");
    let vaults = relationship("vaults", "vaults", "manyToOne", "box", "child");
    let boxes_table = collection_of(db, legacy, "legacy", "boxes", &[], false, true, columns(vaults)).await;
    let vaults_table = collection_of(db, legacy, "legacy", "vaults", &[], false, true, columns(boxes)).await;
    let link = Relationship::many_to_one(&boxes_table).key("box").two_way(true).two_way_key("vaults");
    db.create_relationship(&vaults_table, link).await.unwrap();

    let vault = relationship("vault", "vaults", "oneToOne", "lid", "parent");
    let lids_table = collection_of(db, legacy, "legacy", "lids", &[], false, true, vec![vault]).await;
    let link = Relationship::one_to_one(&vaults_table)
        .key("vault")
        .two_way(true)
        .two_way_key("lid")
        .on_delete(RelationshipDeleteAction::SetNull);
    db.create_relationship(&lids_table, link).await.unwrap();

    let secret = Value::Str(b"caf\xe9"[..].into());
    let codes = Value::Array([(0.into(), secret.clone()), (1.into(), Value::from("b"))].into_iter().collect());
    let fields = [("text", Value::from("old")), ("secret", secret.clone()), ("codes", codes.clone())];
    db.create_document(&boxes_table, document("b", &[], &fields)).await.unwrap();
    let mut vault = document("v", &[], &fields);
    vault.put("box", Value::from("b"));
    db.create_document(&vaults_table, vault).await.unwrap();

    const VAULT: &str = "/v1/databases/legacy/collections/vaults/documents/v";
    keyed(&stack, "PATCH", VAULT, json!({"data": {"text": "new", "box": {"$id": "b", "text": "new"}}})).await;
    for (table, id) in [(&vaults_table, "v"), (&boxes_table, "b")] {
        let stored = db.skip_relationships(db.get_document(table, id, Vec::new(), true)).await.unwrap();
        assert_eq!(stored.get("text"), Some(&Value::from("new")), "{id}");
        assert_eq!(stored.get("secret"), Some(&secret), "{id}");
        assert_eq!(stored.get("codes"), Some(&codes), "{id}");
    }
    // Deleting the other side of a one-to-one relationship clears the row's link to it. `db` has no
    // relationships hook, so both sides are set here.
    db.create_document(&lids_table, document("d", &[], &[("vault", Value::from("v"))])).await.unwrap();
    let mut linked = Document::default();
    linked.put("lid", Value::from("d"));
    db.update_document(&vaults_table, "v", linked).await.unwrap();
    let stored = db.get_document(&vaults_table, "v", Vec::new(), true).await.unwrap();
    assert_eq!(stored.get("lid"), Some(&Value::from("d")));
    let key = write_key();
    let deleted = support::send(
        &stack.platform,
        "DELETE",
        "/v1/databases/legacy/collections/lids/documents/d",
        &[("x-appwrite-key", &key)],
    )
    .await;
    assert_eq!(deleted.status, 204, "{}", deleted.raw);
    let stored = db.skip_relationships(db.get_document(&vaults_table, "v", Vec::new(), true)).await.unwrap();
    assert_eq!(stored.raw("lid"), Some(&Value::Null));
    assert_eq!(stored.get("secret"), Some(&secret));

    // `json_encode()` refuses the bytes, as PHP's answer does.
    assert_eq!(stack.get(VAULT, &[("x-appwrite-key", &key)]).await.status, 500);

    let lost = r#"{"data":"AAAA","method":"aes-128-gcm","iv":"000000000000000000000000","tag":"00000000000000000000000000000000","version":"1"}"#;
    let lost_codes = Value::Array([(0.into(), Value::from(lost))].into_iter().collect());
    let skipped = ["encrypt".to_owned()];
    let raw = Some(&skipped[..]);
    let fields = [
        ("text", Value::from("old")),
        ("secret", Value::from(lost)),
        ("codes", lost_codes.clone()),
        ("api.key", Value::from(lost)),
    ];
    // Writes always encrypt, so the row is created while the columns are plain.
    let filters = |names: &[&str]| utopia_database::attribute::Update {
        filters: Some(names.iter().map(|name| (*name).into()).collect()),
        ..Default::default()
    };
    for key in ["secret", "codes", "api.key"] {
        db.update_attribute(&vaults_table, key, filters(&[])).await.unwrap();
    }
    db.create_document(&vaults_table, document("l", &[], &fields)).await.unwrap();
    for key in ["secret", "codes", "api.key"] {
        db.update_attribute(&vaults_table, key, filters(&["encrypt"])).await.unwrap();
    }
    const LOST: &str = "/v1/databases/legacy/collections/vaults/documents/l";
    let unread = stack.get(LOST, &[("x-appwrite-key", &key)]).await;
    for (column, read) in [("secret", json!(false)), ("codes", json!([false])), ("api.key", json!(false))] {
        assert_eq!(unread.body[column], read, "{column} {}", unread.raw);
    }
    for (method, text) in [("PATCH", "new"), ("PUT", "newer")] {
        let kept = keyed(&stack, method, LOST, json!({"data": {"text": text}})).await;
        assert_eq!(kept.status, 200, "{method} {}", kept.raw);
        let stored = db.skip_filters(raw, db.get_document(&vaults_table, "l", Vec::new(), true)).await.unwrap();
        assert_eq!(stored.get("text"), Some(&Value::from(text)), "{method}");
        assert_eq!(stored.get("secret"), Some(&Value::from(lost)), "{method}");
        assert_eq!(stored.get("codes"), Some(&lost_codes), "{method}");
        assert_eq!(stored.get("api.key"), Some(&Value::from(lost)), "{method}");
    }
    let replaced = keyed(&stack, "PATCH", LOST, json!({"data": {"secret": "again"}})).await;
    assert_eq!(replaced.body["secret"], "again", "{}", replaced.raw);
    remove_databases("encrypted-bytes");
}

/// An update leaves the stored value of a JSON and encrypted column exact, whether it holds an
/// empty list or bytes that are not JSON, which read as one. A null column doesn't fail it, and
/// setting the column replaces it.
#[utopia_async::test]
async fn encrypted_json_values_are_written_back_exactly() {
    set_encryption_key();
    let stack = stack("encrypted-json").await;
    let db = &stack.seeded.platform;
    // `p1` is there already, so its new columns are null.
    for key in ["smtp", "oAuthProviders"] {
        let attribute = Attribute::string(key, 16384).default(Value::Array(Default::default()));
        let attribute = attribute.filters(["json", "encrypt"]);
        db.create_attribute("projects", attribute).await.unwrap();
    }
    // Each with its key, made once the row is inserted and has the internal id the key is found by.
    let fields = [("name", Value::from("old")), ("encryptionKeyVersion", Value::Int(1))];
    for id in ["defaults", "bytes"] {
        let created = db.create_document("projects", document(id, &[], &fields)).await.unwrap();
        let sequence = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
        appwrite_core::database::project_keys::create(db, &sequence, id, 1).await.unwrap();
    }
    let mut bytes = Document::default();
    bytes.put("smtp", Value::Str(b"caf\xe9"[..].into()));
    db.update_document("projects", "bytes", bytes).await.unwrap();

    let skipped = ["json".to_owned(), "encrypt".to_owned()];
    let stored = async |id: &str, key: &str| {
        let read = db.get_document("projects", id, Vec::new(), true);
        db.skip_filters(Some(&skipped[..]), read).await.unwrap().raw(key).cloned().unwrap_or(Value::Null)
    };
    let empty = Value::Array(Default::default());
    assert_eq!(stored("p1", "smtp").await, Value::Null);
    for id in ["p1", "defaults", "bytes"] {
        let before = [stored(id, "smtp").await, stored(id, "oAuthProviders").await];
        if id != "p1" {
            assert!(before.iter().all(|value| matches!(value, Value::Str(_))), "{id} {before:?}");
            let read = db.get_document("projects", id, Vec::new(), true).await.unwrap();
            assert_eq!(read.get("smtp"), Some(&empty), "{id}");
        }
        let mut updates = Document::default();
        updates.put("name", Value::from("new"));
        db.update_document("projects", id, updates).await.unwrap();
        assert_eq!(stored(id, "name").await, Value::from("new"), "{id}");
        if id != "p1" {
            assert_eq!([stored(id, "smtp").await, stored(id, "oAuthProviders").await], before, "{id}");
        }

        let smtp = Value::Array([("host".into(), Value::from("mail.test"))].into_iter().collect());
        let mut updates = Document::default();
        updates.put("smtp", smtp.clone());
        db.update_document("projects", id, updates).await.unwrap();
        let read = db.get_document("projects", id, Vec::new(), true).await.unwrap();
        assert_eq!(read.get("smtp"), Some(&smtp), "{id}");
    }
    remove_databases("encrypted-json");
}

/// A write nests 32 levels of related documents at most: one that nests more is refused before
/// anything is stored.
#[test]
fn a_write_nesting_33_levels_of_related_documents_is_refused() {
    run_nested_write_test(too_many_levels);
}

async fn too_many_levels() {
    let stack = stack("nesting").await;
    let posts = "/v1/databases/legacy/collections/posts/documents";
    // A post's author, whose posts have authors in turn.
    let mut data = json!({"$id": "level33"});
    for level in (0..33).rev() {
        let next = if level % 2 == 0 { json!({"author": data}) } else { json!({"posts": [data]}) };
        data = next;
        data["$id"] = json!(format!("level{level}"));
    }
    data.as_object_mut().unwrap().remove("$id");
    data["title"] = json!("Nested");

    for (method, target, body) in [
        ("POST", posts.to_owned(), json!({"documentId": "root", "data": data})),
        ("PUT", format!("{posts}/root"), json!({"data": data})),
        ("PATCH", format!("{posts}/p1"), json!({"data": data})),
        ("PUT", format!("{posts}/p1"), json!({"data": data})),
    ] {
        let refused = keyed(&stack, method, &target, body).await;
        assert_eq!(
            refused.error(),
            (
                400,
                "relationship_value_invalid",
                400,
                "Invalid relationship value. Related documents can be nested at most 32 levels deep."
            ),
            "{method} {target}"
        );
    }

    let key = [("x-appwrite-key", &*write_key())];
    for (collection, id) in [("posts", "root"), ("authors", "level1"), ("posts", "level2")] {
        let target = format!("/v1/databases/legacy/collections/{collection}/documents/{id}");
        assert_eq!(stack.get(&target, &key).await.kind(), "document_not_found", "{target}");
    }
    assert_ne!(stack.get(&format!("{posts}/p1"), &key).await.body["title"], "Nested");
    remove_databases("nesting");
}

/// The deepest body the API reads is refused the same way.
#[test]
fn a_write_nesting_as_deep_as_json_allows_is_refused() {
    run_nested_write_test(deepest_json);
}

async fn deepest_json() {
    let stack = stack("nesting-json").await;
    let posts = "/v1/databases/legacy/collections/posts/documents";
    // With the body and its data, 511 levels: `json_decode()` reads no more.
    let mut data = String::from("{\"$id\":\"last\"}");
    for level in (0..509).rev() {
        let key = if level % 2 == 0 { "author" } else { "posts" };
        let id = if level == 0 { String::new() } else { format!("\"$id\":\"level{level}\",") };
        data = format!("{{{id}\"{key}\":{data}}}");
    }
    let key = write_key();
    let headers = [("x-appwrite-key", key.as_str())];
    for (method, target, body) in [
        ("POST", posts.to_owned(), format!("{{\"documentId\":\"root\",\"data\":{data}}}")),
        ("PUT", format!("{posts}/root"), format!("{{\"data\":{data}}}")),
        ("PATCH", format!("{posts}/p1"), format!("{{\"data\":{data}}}")),
    ] {
        let body = body.as_bytes();
        let refused = support::send_raw(&stack.platform, method, &target, &headers, "application/json", body).await;
        assert_eq!((refused.status, refused.kind()), (400, "relationship_value_invalid"), "{method}: {}", refused.raw);
    }
    for (collection, id) in [("posts", "root"), ("authors", "level1"), ("posts", "level2"), ("authors", "last")] {
        let target = format!("/v1/databases/legacy/collections/{collection}/documents/{id}");
        assert_eq!(stack.get(&target, &headers).await.kind(), "document_not_found", "{target}");
    }
    remove_databases("nesting-json");
}
