//! Related documents, as `getDocument` and `listDocuments` load them for a `select`
//! (`Documents/Get.php:120-124`, `XList.php:152-155`) and `Hook\Metadata` stamps and counts
//! them.

mod support;

use support::{Stack, key, remove_databases, stack, stack_of};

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

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}
