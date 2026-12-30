//! `GET .../documents/:documentId` and `GET .../rows/:rowId` as their callers see them
//! (`Modules/Databases/Http/Databases/Collections/Documents/Get.php`, which
//! `TablesDB/Tables/Rows/Get.php` extends).

mod support;

use support::{ADA, BOB, EVE, Stack, bearer, key, remove_databases, stack};
use utopia_database::Query;

const B1: &str = "/v1/databases/legacy/collections/books/documents/b1";
const R1: &str = "/v1/tablesdb/tables/tables/people/rows/r1";

async fn serving(test: &str) -> Stack {
    stack(test).await
}

/// `Get.php:145-147`, `Response\Model\Document::filter()` and `Hook\Metadata::decorate()`:
/// the stored attributes as text, `$databaseId` and `$collectionId` after them.
#[utopia_async::test]
async fn a_key_reads_a_document_as_php_answers_it() {
    let stack = serving("key-document").await;
    let key = key(&["documents.read"]);
    let answer = stack.get(B1, &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let body = &answer.body;
    assert_eq!(body["$id"], "b1");
    assert_eq!(body["title"], "Dune");
    assert_eq!(body["pages"], 412);
    assert_eq!(body["price"], 9.5);
    assert_eq!(body["available"], true);
    assert_eq!(body["tags"], serde_json::json!(["novel", "classic"]));
    assert_eq!(body["$databaseId"], "legacy");
    assert_eq!(body["$collectionId"], "books");
    assert!(body["$sequence"].is_string(), "{}", answer.raw);
    assert!(body.get("$collection").is_none() && body.get("$tenant").is_none());
    assert_eq!(answer.headers.get("x-debug-operations").map(String::as_str), Some("1"));
    // The adapter's columns, then the internal ones it renames (`SQL::getDocument()`).
    let keys = keys(&answer.raw);
    let expected = [
        "title",
        "pages",
        "price",
        "available",
        "tags",
        "released",
        "$sequence",
        "$id",
        "$createdAt",
        "$updatedAt",
        "$permissions",
        "$databaseId",
        "$collectionId",
    ];
    assert_eq!(keys, expected, "{}", answer.raw);
    // `json_encode()` without `JSON_PRESERVE_ZERO_FRACTION` drops a whole float's fraction.
    let b2 = stack.get("/v1/databases/legacy/collections/books/documents/b2", &[("x-appwrite-key", &key)]).await;
    assert!(b2.raw.contains(r#""price":4,"#), "{}", b2.raw);
    remove_databases("key-document");
}

/// `Get.php:139-143`: one read, counted against the database.
#[utopia_async::test]
async fn a_read_is_metered_against_the_database() {
    let stack = serving("metered").await;
    let key = key(&["documents.read"]);
    stack.get(B1, &[("x-appwrite-key", &key)]).await;
    let usage = stack.usage().await;
    let reads: Vec<_> = usage.iter().filter(|m| m.0 == "databases.operations.reads").collect();
    assert_eq!(
        reads,
        [&(
            "databases.operations.reads".to_owned(),
            1,
            "database".to_owned(),
            "legacy".to_owned(),
            stack.seeded.legacy.clone()
        )]
    );
    remove_databases("metered");
}

/// `TablesDB/Tables/Rows/Get.php:37` and `Hook\Metadata`'s `$tableId`.
#[utopia_async::test]
async fn a_row_carries_its_table() {
    let stack = serving("row").await;
    let key = key(&["rows.read"]);
    let answer = stack.get(R1, &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["$tableId"], "people");
    assert_eq!(answer.body["$databaseId"], "tables");
    assert!(answer.body.get("$collectionId").is_none());
    let legacy_scope = support::key(&["documents.read"]);
    assert_eq!(stack.get(R1, &[("x-appwrite-key", &legacy_scope)]).await.status, 200);
    remove_databases("row");
}

/// `shared/api.php:545-556`: a service turned off is refused to all but keys and privileged
/// users, by the lowercased SDK namespace (`tablesdb`).
#[utopia_async::test]
async fn a_service_turned_off_is_refused_to_users() {
    let stack = serving("service").await;
    let answer = stack.get(R1, &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (403, "general_service_disabled"), "{}", answer.raw);
    assert_eq!(stack.get(B1, &[ADA]).await.status, 200);
    remove_databases("service");
}

/// `Get.php:47` (`scope`): `documents.read` alone; TablesDB also takes `rows.read`.
#[utopia_async::test]
async fn a_key_without_the_scope_is_refused() {
    let stack = serving("scope").await;
    let key = key(&["rows.read"]);
    let answer = stack.get(B1, &[("x-appwrite-key", &key)]).await;
    assert_eq!((answer.status, answer.kind()), (401, "general_unauthorized_scope"));
    remove_databases("scope");
}

/// The collection's permissions without document security, and a document's own with it
/// (`Database::getDocument()`), for a session, a JWT and a guest.
#[utopia_async::test]
async fn permissions_decide_who_reads_a_document() {
    let stack = serving("permissions").await;
    assert_eq!(stack.get(B1, &[ADA]).await.status, 200);
    let guest = stack.get(B1, &[]).await;
    assert_eq!((guest.status, guest.kind()), (404, "document_not_found"));
    assert_eq!(guest.body["message"], "Document with the requested ID 'b1' could not be found.");

    let n1 = "/v1/databases/legacy/collections/notes/documents/n1";
    let n2 = "/v1/databases/legacy/collections/notes/documents/n2";
    assert_eq!(stack.get(n1, &[ADA]).await.status, 200);
    assert_eq!(stack.get(n1, &[BOB]).await.status, 404);
    assert_eq!(stack.get(n2, &[]).await.status, 200);
    let jwt = bearer("u1", "s1");
    assert_eq!(stack.get(n1, &[("x-appwrite-jwt", &jwt)]).await.status, 200);
    remove_databases("permissions");
}

/// `app/init/resources/request.php` (`targetUser`) and `api.php` (`$rolesSource`): an
/// impersonator naming a user by ID, email or phone reads as that user, with that user's roles
/// alone. A user who is not an impersonator reads as itself whatever it names.
#[utopia_async::test]
async fn an_impersonator_reads_documents_as_the_user_it_names() {
    let stack = serving("impersonation").await;
    let n1 = "/v1/databases/legacy/collections/notes/documents/n1";
    let n3 = "/v1/databases/legacy/collections/notes/documents/n3";
    let notes = "/v1/databases/legacy/collections/notes/documents";

    // Eve, as herself, reads her own note and not Ada's.
    assert_eq!(stack.get(n3, &[EVE]).await.status, 200);
    assert_eq!(stack.get(n1, &[EVE]).await.status, 404);

    for target in [
        ("x-appwrite-impersonate-user-id", "u1"),
        ("x-appwrite-impersonate-user-email", "ADA@example.com"),
        ("x-appwrite-impersonate-user-phone", "+15550100"),
    ] {
        let headers = [EVE, target];
        let answer = stack.get(n1, &headers).await;
        assert_eq!(answer.status, 200, "{}: {}", target.0, answer.raw);
        assert_eq!(answer.body["$id"], "n1");
        assert_eq!(answer.body["$permissions"], serde_json::json!(["read(\"user:u1\")"]), "{}", target.0);

        // Eve's own roles are not added to Ada's: her note is not found.
        let own = stack.get(n3, &headers).await;
        assert_eq!((own.status, own.kind()), (404, "document_not_found"), "{}: {}", target.0, own.raw);

        let listed = stack.get(notes, &headers).await;
        assert_eq!(listed.status, 200, "{}: {}", target.0, listed.raw);
        let ids: Vec<_> = listed.body["documents"].as_array().unwrap().iter().map(|d| d["$id"].clone()).collect();
        assert_eq!(ids, ["n1", "n2"], "{}", target.0);
        assert_eq!(listed.body["total"], 2, "{}", target.0);
    }

    // Bob is no impersonator: the header changes nothing.
    let headers = [BOB, ("x-appwrite-impersonate-user-id", "u1")];
    assert_eq!(stack.get(n1, &headers).await.status, 404);
    remove_databases("impersonation");
}

/// `Get.php:88-99`: a database or collection that is missing, of another API or disabled is
/// not found, unless a key reads what is disabled.
#[utopia_async::test]
async fn parents_are_found_as_php_finds_them() {
    let stack = serving("parents").await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let cases = [
        (
            "/v1/databases/nope/collections/books/documents/b1",
            &[ADA][..],
            404,
            "database_not_found",
            "Database with the requested ID 'nope' could not be found.",
        ),
        (
            "/v1/databases/docs/collections/books/documents/b1",
            &[ADA][..],
            404,
            "database_not_found",
            "Database with the requested ID 'docs' could not be found.",
        ),
        (
            "/v1/databases/off/collections/books/documents/b1",
            &[ADA][..],
            404,
            "database_not_found",
            "Database with the requested ID 'off' could not be found.",
        ),
        (
            "/v1/databases/legacy/collections/nope/documents/b1",
            &[ADA][..],
            404,
            "collection_not_found",
            "Collection with the requested ID 'nope' could not be found.",
        ),
        (
            "/v1/databases/legacy/collections/hidden/documents/h1",
            &[ADA][..],
            404,
            "collection_not_found",
            "Collection with the requested ID 'hidden' could not be found.",
        ),
        (
            "/v1/tablesdb/tables/tables/nope/rows/r1",
            &keyed[..],
            404,
            "table_not_found",
            "Table with the requested ID 'nope' could not be found.",
        ),
        (
            "/v1/tablesdb/tables/tables/people/rows/nope",
            &keyed[..],
            404,
            "row_not_found",
            "Row with the requested ID 'nope' could not be found.",
        ),
    ];
    for (target, headers, status, kind, message) in cases {
        let answer = stack.get(target, headers).await;
        assert_eq!((answer.status, answer.kind()), (status, kind), "{target}");
        assert_eq!(answer.body["message"], message, "{target}");
    }
    assert_eq!(stack.get("/v1/databases/off/collections/books/documents/b1", &keyed).await.status, 200);
    assert_eq!(stack.get("/v1/databases/legacy/collections/hidden/documents/h1", &keyed).await.status, 200);
    let answer = stack.get("/v1/databases/docs/collections/books/documents/b1", &keyed).await;
    assert_eq!(answer.kind(), "database_not_found");
    remove_databases("parents");
}

/// `Get.php:66-70`: each ID a UID, the queries strings.
#[utopia_async::test]
async fn params_are_validated_in_order() {
    let stack = serving("params").await;
    let answer = stack.get("/v1/databases/bad!id/collections/b!/documents/b1", &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_argument_invalid"));
    assert!(answer.body["message"].as_str().unwrap().starts_with("Invalid `databaseId` param"), "{}", answer.raw);
    let answer = stack.get(&format!("{B1}?transactionId=bad!"), &[ADA]).await;
    assert!(answer.body["message"].as_str().unwrap().starts_with("Invalid `transactionId` param"), "{}", answer.raw);
    remove_databases("params");
}

/// `Get.php:101-105, 114-126`: selected attributes only, and a query that does not parse is
/// `general_query_invalid`.
#[utopia_async::test]
async fn queries_select_attributes() {
    let stack = serving("select").await;
    let select = r#"{"method":"select","values":["title"]}"#;
    let target = format!("{B1}?queries[]={}", urlencode(select));
    let answer = stack.get(&target, &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert_eq!(answer.body["title"], "Dune");
    assert!(answer.body.get("pages").is_none(), "{}", answer.raw);
    let answer = stack.get(&format!("{B1}?queries[]=nope"), &[ADA]).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_query_invalid"), "{}", answer.raw);
    // Keyed as a map (`queries[2]=`), the select still applies.
    let answer = stack.get(&format!("{B1}?queries[2]={}", urlencode(select)), &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    assert!(answer.body.get("pages").is_none(), "{}", answer.raw);
    remove_databases("select");
}

/// What this port does not serve yet is refused with its reason.
#[utopia_async::test]
async fn unported_reads_are_refused_with_their_reason() {
    let stack = serving("unported").await;
    let key = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", key.as_str())];
    let join = Query::join("people", "p", vec![Query::equal("title", ["x"])]).unwrap();
    let join = urlencode(&join.to_json().unwrap());
    for (target, reason) in [
        (format!("{B1}?queries[]={join}"), "join"),
        (format!("{R1}?queries[]={join}"), "join"),
        (format!("{B1}?transactionId=t1&queries[]={join}"), "join"),
        // A transaction read of a collection with relationships stays with PHP.
        ("/v1/databases/legacy/collections/posts/documents/p1?transactionId=t1".to_owned(), "transaction"),
        ("/v1/databases/remote/collections/books/documents/b1".to_owned(), "dedicatedDatabase"),
    ] {
        let answer = stack.get(&target, &keyed).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented"), "{target}: {}", answer.raw);
        assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some(reason), "{target}");
    }
    remove_databases("unported");
}

/// `V21::castSequence()`: before 1.9.0, `$sequence` is an integer.
#[utopia_async::test]
async fn older_formats_read_the_sequence_as_an_integer() {
    let stack = serving("format").await;
    let key = key(&["documents.read"]);
    let answer = stack.get(B1, &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.8.0")]).await;
    assert!(answer.body["$sequence"].is_i64(), "{}", answer.raw);
    remove_databases("format");
}

/// The keys of a JSON object, in order.
fn keys(json: &str) -> Vec<String> {
    let decoded = php_std::json::decode(json.as_bytes(), Some(true), 512, php_std::json::Flags::NONE).unwrap();
    let php_std::Value::Array(object) = decoded else { panic!("{json}") };
    object
        .keys()
        .map(|key| match key {
            php_std::types::KeyRef::Str(key) => String::from_utf8_lossy(key).into_owned(),
            php_std::types::KeyRef::Int(key) => key.to_string(),
        })
        .collect()
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}
