//! Related documents, as `getDocument` and `listDocuments` load them for a `select`
//! (`Documents/Get.php:120-124`, `XList.php:152-155`) and `Hook\Metadata` stamps and counts
//! them.

mod support;

use std::sync::Arc;

use serde_json::{Value as Json, json};
use support::{
    Answer, Hashes, Stack, collection_of, column, document, key, remove_databases, send_json, stack, stack_of,
    stack_with_cache,
};
use utopia_database::{Attribute, Relationship, Value};

const P1: &str = "/v1/databases/legacy/collections/posts/documents/p1";
const POSTS: &str = "/v1/databases/legacy/collections/posts/documents";
const A1: &str = "/v1/databases/legacy/collections/authors/documents/a1";

/// `target` with the `select` of `values`, as the SDKs send it.
fn select(target: &str, values: &[&str]) -> String {
    let values: Vec<String> = values.iter().map(|v| format!("\"{v}\"")).collect();
    let query = format!(r#"{{"method":"select","values":[{}]}}"#, values.join(","));
    format!("{target}?queries[]={}", urlencode(&query))
}

async fn keyed(stack: &Stack, target: &str) -> support::Answer {
    let key = key(&["documents.read"]);
    stack.get(target, &[("x-appwrite-key", &key)]).await
}

/// `Hook\Metadata::decorateRelationships()`: a related document carries the database's ID and
/// its own collection's public ID, and counts one more read.
#[utopia_async::test]
async fn a_selected_relationship_is_loaded_and_stamped() {
    let stack = stack("related").await;
    let answer = keyed(&stack, &select(P1, &["*", "author.*"])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let author = &answer.body["author"];
    assert_eq!(author["$id"], "a1", "{}", answer.raw);
    assert_eq!(author["name"], "Ada");
    assert_eq!(author["$databaseId"], "legacy");
    assert_eq!(author["$collectionId"], "authors", "{}", answer.raw);
    assert!(author["$sequence"].is_string(), "{}", answer.raw);
    assert!(author.get("$collection").is_none(), "{}", answer.raw);
    assert_eq!(answer.body["$collectionId"], "posts");
    assert_eq!(answer.headers.get("x-debug-operations").map(String::as_str), Some("2"));
    remove_databases("related");
}

/// `decorateRelationships()` recurses: a document related to a related document (a post's
/// author's publisher) is stamped with its own collection and counts one more read.
#[utopia_async::test]
async fn a_relationship_of_a_relationship_is_loaded_and_stamped() {
    let stack = stack("two-hops").await;
    let answer = keyed(&stack, &select(P1, &["*", "author.*", "author.publisher.*"])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let publisher = &answer.body["author"]["publisher"];
    assert_eq!(publisher["$id"], "pub1", "{}", answer.raw);
    assert_eq!(publisher["name"], "Penguin");
    assert_eq!(publisher["$databaseId"], "legacy");
    assert_eq!(publisher["$collectionId"], "publishers", "{}", answer.raw);
    assert_eq!(answer.body["author"]["$collectionId"], "authors");
    assert_eq!(answer.headers.get("x-debug-operations").map(String::as_str), Some("3"));
    remove_databases("two-hops");
}

/// The other side: a list of related documents, each one more read; an empty list is one.
#[utopia_async::test]
async fn a_list_of_related_documents_counts_each() {
    let stack = stack("many").await;
    let answer = keyed(&stack, &select(A1, &["*", "posts.*"])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let posts = answer.body["posts"].as_array().unwrap_or_else(|| panic!("{}", answer.raw));
    assert_eq!(posts.len(), 2);
    assert!(posts.iter().all(|post| post["$collectionId"] == "posts" && post["$databaseId"] == "legacy"));
    assert_eq!(answer.headers.get("x-debug-operations").map(String::as_str), Some("3"));

    let none = keyed(&stack, &select("/v1/databases/legacy/collections/authors/documents/a2", &["*", "posts.*"])).await;
    assert_eq!(none.body["posts"], serde_json::json!([]), "{}", none.raw);
    assert_eq!(none.headers.get("x-debug-operations").map(String::as_str), Some("2"));
    remove_databases("many");
}

/// With a connection to spare, the relationships of one level (an author's posts and publisher)
/// are read at the same time, and each is loaded and stamped as when they are read one by one.
#[utopia_async::test]
async fn the_relationships_of_a_level_read_at_once_are_loaded_and_stamped() {
    for size in [1, 4] {
        let test = format!("level-{size}");
        let stack = stack_of(&test, size).await;
        let answer = keyed(&stack, &select(A1, &["*", "posts.*", "publisher.*"])).await;
        assert_eq!(answer.status, 200, "size {size}: {}", answer.raw);
        let posts = answer.body["posts"].as_array().unwrap_or_else(|| panic!("{}", answer.raw));
        assert_eq!(posts.len(), 2, "size {size}: {}", answer.raw);
        assert!(posts.iter().all(|post| post["$collectionId"] == "posts" && post["$databaseId"] == "legacy"));
        let publisher = &answer.body["publisher"];
        assert_eq!(publisher["$id"], "pub1", "size {size}: {}", answer.raw);
        assert_eq!(publisher["$collectionId"], "publishers", "size {size}: {}", answer.raw);
        assert_eq!(publisher["$databaseId"], "legacy");
        assert_eq!(answer.body["$collectionId"], "authors");
        assert_eq!(answer.headers.get("x-debug-operations").map(String::as_str), Some("4"), "size {size}");
        remove_databases(&test);
    }
}

/// Without a `select`, relationships are not loaded (`skipRelationships()`), and each document
/// is one read.
#[utopia_async::test]
async fn relationships_are_loaded_only_when_selected() {
    let stack = stack("unselected").await;
    let answer = keyed(&stack, P1).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert!(!answer.body["author"].is_object(), "{}", answer.raw);
    assert_eq!(answer.headers.get("x-debug-operations").map(String::as_str), Some("1"));
    remove_databases("unselected");
}

/// A list meters each document and what it loaded: two posts, each with its author.
#[utopia_async::test]
async fn a_list_meters_its_related_documents() {
    let stack = stack("list-related").await;
    let answer = keyed(&stack, &select(POSTS, &["*", "author.*"])).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let documents = answer.body["documents"].as_array().unwrap();
    assert!(documents.iter().all(|post| post["author"]["$collectionId"] == "authors"), "{}", answer.raw);
    let reads: Vec<i64> =
        stack.usage().await.into_iter().filter(|m| m.0 == "databases.operations.reads").map(|m| m.1).collect();
    assert_eq!(reads, [4]);
    remove_databases("list-related");
}

/// Sets the `enabled` flag of a collection of the `legacy` database through its update route.
async fn enable(stack: &Stack, collection: &str, enabled: bool) {
    let key = key(&["collections.write"]);
    let target = format!("/v1/databases/legacy/collections/{collection}");
    let body = json!({"name": collection, "enabled": enabled});
    let answer = send_json(&stack.platform, "PUT", &target, &[("x-appwrite-key", &key)], Some(&body)).await;
    assert_eq!((answer.status, &answer.body["enabled"]), (200, &json!(enabled)), "{}", answer.raw);
}

fn query(target: &str, query: &str) -> String {
    format!("{target}?queries[]={}", urlencode(query))
}

fn assert_refused(answer: &Answer, collection: &str) {
    assert_eq!((answer.status, answer.kind()), (404, "collection_not_found"), "{}", answer.raw);
    assert!(answer.raw.contains(&format!("'{collection}'")), "{}", answer.raw);
}

/// `RelatedCollections::assertQueries()`: a disabled collection answers a client that reaches it
/// through a relationship as it answers one that names it.
#[utopia_async::test]
async fn a_disabled_collection_is_not_read_through_a_relationship() {
    let stack = stack("disabled-read").await;
    let targets = [
        select(P1, &["title", "author.*"]),
        select(POSTS, &["title", "author.name"]),
        query(POSTS, r#"{"method":"startsWith","attribute":"author.name","values":["A"]}"#),
        query(
            POSTS,
            r#"{"method":"or","values":[{"method":"equal","attribute":"title","values":["Hello"]},{"method":"equal","attribute":"author.name","values":["Ada"]}]}"#,
        ),
        // The second hop is enabled, the first is not.
        select(POSTS, &["author.publisher.name"]),
    ];
    for target in &targets[..2] {
        assert_eq!(stack.get(target, &[]).await.status, 200, "{target}");
    }

    enable(&stack, "authors", false).await;
    assert_refused(&stack.get(A1, &[]).await, "authors");
    for target in &targets {
        assert_refused(&stack.get(target, &[]).await, "authors");
    }
    let plain = stack.get(POSTS, &[]).await;
    assert_eq!(plain.status, 200, "{}", plain.raw);
    assert!(!plain.raw.contains("Ada"), "{}", plain.raw);
    let data = query(POSTS, r#"{"method":"equal","attribute":"title","values":["author.name"]}"#);
    assert_eq!(stack.get(&data, &[]).await.status, 200, "a value that looks like a path is not one");
    let trusted = keyed(&stack, &targets[0]).await;
    assert_eq!(trusted.body["author"]["name"], "Ada", "{}", trusted.raw);

    enable(&stack, "authors", true).await;
    enable(&stack, "publishers", false).await;
    assert_eq!(stack.get(&targets[0], &[]).await.status, 200);
    assert_refused(&stack.get(&targets[4], &[]).await, "publishers");
    remove_databases("disabled-read");
}

/// A list cached while the related collection was enabled is not served once it is disabled.
#[utopia_async::test]
async fn a_cached_list_does_not_outlive_the_related_collection() {
    let stack = stack_with_cache("disabled-cache", Arc::new(Hashes::default())).await;
    let target = format!("{}&ttl=3600", select(POSTS, &["title", "author.*"]));
    assert_eq!(stack.get(&target, &[]).await.status, 200);
    let cached = stack.get(&target, &[]).await;
    assert_eq!(cached.headers.get("x-appwrite-cache").map(String::as_str), Some("hit"), "{}", cached.raw);
    enable(&stack, "authors", false).await;
    assert_refused(&stack.get(&target, &[]).await, "authors");
    remove_databases("disabled-cache");
}

/// `RelatedCollections::assertData()` and `strip()`: a client neither writes a disabled
/// collection through a relationship nor reads it in the answer to a write.
#[utopia_async::test]
async fn a_disabled_collection_is_not_written_through_a_relationship() {
    const DRAFTS: &str = "/v1/databases/legacy/collections/drafts/documents";
    const EDITORS: &str = "/v1/databases/legacy/collections/editors/documents";
    let stack = stack("disabled-write").await;
    let (db, legacy) = (&stack.seeded.db, &stack.seeded.legacy);
    let any = [r#"read("any")"#, r#"create("any")"#, r#"update("any")"#];
    let columns = |key, related, two_way_key, side| {
        vec![
            column(Attribute::string("name", 128), "string"),
            column(Attribute::integer("count"), "integer"),
            support::relationship(key, related, "manyToOne", two_way_key, side),
        ]
    };
    let editor_columns = columns("drafts", "drafts", "editor", "child");
    let editors = collection_of(db, legacy, "legacy", "editors", &any, false, true, editor_columns).await;
    let draft_columns = columns("editor", "editors", "drafts", "parent");
    let drafts = collection_of(db, legacy, "legacy", "drafts", &any, false, true, draft_columns).await;
    let link = Relationship::many_to_one(&editors).key("editor").two_way(true).two_way_key("drafts");
    db.create_relationship(&drafts, link).await.unwrap();
    for id in ["e1", "e2"] {
        db.create_document(&editors, document(id, &[], &[("name", Value::from("Secret"))])).await.unwrap();
    }
    let fields = [("name", Value::from("Draft")), ("count", Value::Int(1)), ("editor", Value::from("e1"))];
    db.create_document(&drafts, document("d1", &[], &fields)).await.unwrap();
    let d1 = format!("{DRAFTS}/d1");
    let call = async |method: &str, target: &str, body: Json| {
        send_json(&stack.platform, method, target, &[], Some(&body)).await
    };

    let answer = call("PATCH", &d1, json!({"data": {"name": "Open"}})).await;
    assert_eq!(answer.body["editor"]["name"], "Secret", "an enabled one is answered: {}", answer.raw);

    enable(&stack, "editors", false).await;
    let nested = json!({"$id": "e1", "name": "Changed"});
    for (method, target, body) in [
        ("POST", DRAFTS, json!({"documentId": "d2", "data": {"editor": {"$id": "e3", "name": "New"}}})),
        ("PATCH", d1.as_str(), json!({"data": {"editor": nested}})),
        ("PUT", d1.as_str(), json!({"data": {"name": "Put", "editor": nested}})),
    ] {
        assert_refused(&call(method, target, body).await, "editors");
    }
    let stored = db.find(&editors, Vec::new(), utopia_database::PermissionType::Read);
    let stored = db.authorization().skip(db.skip_relationships(stored)).await.unwrap();
    let names: Vec<_> = stored.iter().map(|editor| editor.get("name").cloned()).collect();
    assert_eq!(names, [Some(Value::from("Secret")), Some(Value::from("Secret"))], "nothing was written");

    // The link is the draft's own: it is set and answered as the ID a plain read returns.
    for (method, target, body, editor) in [
        ("PATCH", d1.as_str(), json!({"data": {"name": "Still open"}}), "e1"),
        ("PATCH", d1.as_str(), json!({"data": {"editor": "e2"}}), "e2"),
        ("PUT", d1.as_str(), json!({"data": {"name": "Put", "count": 1, "editor": "e2"}}), "e2"),
        ("PATCH", &format!("{d1}/count/increment"), json!({"value": 1}), "e2"),
        ("POST", DRAFTS, json!({"documentId": "d2", "data": {"name": "Two", "editor": "e1"}}), "e1"),
    ] {
        let answer = call(method, target, body).await;
        assert!(matches!(answer.status, 200 | 201), "{method}: {}", answer.raw);
        assert!(!answer.raw.contains("Secret"), "{method}: {}", answer.raw);
        assert!(answer.body["editor"] == editor || answer.body.get("editor").is_none(), "{method}: {}", answer.raw);
    }

    // From the other side the link is stored on the disabled drafts.
    enable(&stack, "editors", true).await;
    enable(&stack, "drafts", false).await;
    let e1 = format!("{EDITORS}/e1");
    for (method, drafts) in [("PATCH", json!(["d1"])), ("PATCH", json!([])), ("PATCH", Json::Null), ("PUT", json!([]))]
    {
        let body = json!({"data": {"name": "Unlinked", "drafts": drafts}});
        assert_refused(&call(method, &e1, body).await, "drafts");
    }
    let answer = call("PATCH", &e1, json!({"data": {"name": "Renamed"}})).await;
    assert_eq!((answer.status, &answer.body["drafts"]), (200, &json!([])), "{}", answer.raw);
    let answer = call("PUT", &e1, json!({"data": {"name": "Replaced"}})).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let answer = call("POST", EDITORS, json!({"documentId": "e4", "data": {"name": "New", "drafts": []}})).await;
    assert_eq!(answer.status, 201, "a new document has no link to clear: {}", answer.raw);
    let linked = keyed(&stack, &select(&e1, &["*", "drafts.*"])).await;
    assert_eq!(linked.body["drafts"].as_array().map(Vec::len), Some(1), "the link is kept: {}", linked.raw);
    remove_databases("disabled-write");
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}
