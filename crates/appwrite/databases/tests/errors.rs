//! Every refusal of `getDocument` and `getRow` with the status and body PHP answers it with
//! (`type`, `code`, `message`), and the order PHP checks in, where two refusals apply at once:
//! the route's scope (`shared/api.php:567-571`, an `init` hook, before any param), then each
//! param in declaration order (`Get.php:66-70`), the database (`Get.php:88-91`), the collection
//! (`Get.php:93-98`), the queries (`Get.php:100-104`, then `getDocument()`'s own validation,
//! `Get.php:126-128`) and last the document (`Get.php:131-133`).
//!
//! The validators' and queries' descriptions come from the Utopia libraries, which PHP runs as
//! this same Rust code (the `utopia` extension): the tests pin them so a change is seen.

mod support;

use support::{ADA, BOB, key, remove_databases, stack};

const B1: &str = "/v1/databases/legacy/collections/books/documents/b1";

const UID: &str = "UID must contain at most 36 chars. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a leading period, hyphen, or underscore";
const QUERIES: &str = "Invalid `queries` param: Value must a valid array no longer than 100 items and Value must be a valid string and at least 1 chars and no longer than 4096 chars";

fn query(json: &str) -> String {
    json.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

#[utopia_async::test]
async fn refusals_answer_as_php_does_in_php_s_order() {
    let stack = stack("errors").await;
    let reader = key(&["documents.read"]);
    let keyed = [("x-appwrite-key", reader.as_str())];
    let unscoped = key(&["users.read"]);
    let bad_query = format!("queries[]={}", query(r#"{"method":"nope"}"#));
    let unknown = format!("queries[]={}", query(r#"{"method":"select","values":["nope"]}"#));
    let filter = format!("queries[]={}", query(r#"{"method":"equal","attribute":"title","values":["x"]}"#));
    let many: String = (0..101).map(|_| "queries[]=x").collect::<Vec<_>>().join("&");
    let long = format!("queries[]={}", "a".repeat(4097));
    let not_found = |kind: &str, id: &str| format!("{kind} with the requested ID '{id}' could not be found.");

    type Case<'a> = (String, &'a [(&'a str, &'a str)], u16, &'a str, String);
    let scope = [("x-appwrite-key", unscoped.as_str())];
    let cases: Vec<Case> = vec![
        // The scope, before the params.
        (
            "/v1/databases/_bad/collections/books/documents/b1".into(),
            &scope,
            401,
            "general_unauthorized_scope",
            "app.p1@service.localhost (role: applications) missing scopes ([\"documents.read\"])".into(),
        ),
        (
            "/v1/tablesdb/_bad/tables/people/rows/r1".into(),
            &scope,
            401,
            "general_unauthorized_scope",
            "app.p1@service.localhost (role: applications) missing scopes ([\"rows.read\",\"documents.read\"])".into(),
        ),
        // The params, in order, before any lookup.
        (
            "/v1/databases/_bad/collections/_bad/documents/_bad".into(),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `databaseId` param: {UID}"),
        ),
        (
            format!("/v1/databases/{}/collections/books/documents/b1", "a".repeat(37)),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `databaseId` param: {UID}"),
        ),
        (
            "/v1/databases/nope/collections/_bad/documents/_bad".into(),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `collectionId` param: {UID}"),
        ),
        (
            "/v1/tablesdb/nope/tables/_bad/rows/b1".into(),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `tableId` param: {UID}"),
        ),
        (
            "/v1/databases/nope/collections/nope/documents/_bad".into(),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `documentId` param: {UID}"),
        ),
        (
            "/v1/tablesdb/nope/tables/nope/rows/_bad".into(),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `rowId` param: {UID}"),
        ),
        (
            format!("/v1/databases/nope/collections/nope/documents/x?{many}"),
            &keyed,
            400,
            "general_argument_invalid",
            QUERIES.into(),
        ),
        (
            format!("/v1/databases/nope/collections/nope/documents/x?{long}"),
            &keyed,
            400,
            "general_argument_invalid",
            QUERIES.into(),
        ),
        (
            format!("/v1/databases/nope/collections/nope/documents/x?queries=x"),
            &keyed,
            400,
            "general_argument_invalid",
            QUERIES.into(),
        ),
        (
            "/v1/databases/nope/collections/nope/documents/x?transactionId=_bad".into(),
            &keyed,
            400,
            "general_argument_invalid",
            format!("Invalid `transactionId` param: {UID} or null"),
        ),
        // The database before the collection, the collection before the queries.
        (
            "/v1/databases/nope/collections/nope/documents/x".into(),
            &keyed,
            404,
            "database_not_found",
            not_found("Database", "nope"),
        ),
        (
            format!("/v1/databases/nope/collections/books/documents/b1?{bad_query}"),
            &keyed,
            404,
            "database_not_found",
            not_found("Database", "nope"),
        ),
        (
            format!("/v1/databases/legacy/collections/nope/documents/b1?{bad_query}"),
            &keyed,
            404,
            "collection_not_found",
            not_found("Collection", "nope"),
        ),
        (
            format!("/v1/tablesdb/tables/tables/nope/rows/r1?{bad_query}"),
            &keyed,
            404,
            "table_not_found",
            not_found("Table", "nope"),
        ),
        // The queries before the document.
        (
            format!("/v1/databases/legacy/collections/books/documents/nope?{bad_query}"),
            &keyed,
            400,
            "general_query_invalid",
            "Invalid query method: nope".into(),
        ),
        (
            "/v1/databases/legacy/collections/books/documents/nope?queries[]=nope".into(),
            &keyed,
            400,
            "general_query_invalid",
            "Invalid query: Syntax error".into(),
        ),
        (
            format!("/v1/databases/legacy/collections/books/documents/nope?{unknown}"),
            &keyed,
            400,
            "general_query_invalid",
            "Invalid query: Attribute not found in schema: nope".into(),
        ),
        (
            format!("/v1/databases/legacy/collections/books/documents/b1?{filter}"),
            &keyed,
            400,
            "general_query_invalid",
            "Invalid query method: equal".into(),
        ),
        // Missing, or not readable: the same answer.
        (
            "/v1/databases/legacy/collections/books/documents/nope".into(),
            &keyed,
            404,
            "document_not_found",
            not_found("Document", "nope"),
        ),
        ("/v1/tablesdb/tables/tables/people/rows/nope".into(), &keyed, 404, "row_not_found", not_found("Row", "nope")),
        (B1.into(), &[], 404, "document_not_found", not_found("Document", "b1")),
        (
            "/v1/databases/legacy/collections/notes/documents/n1".into(),
            &[BOB],
            404,
            "document_not_found",
            not_found("Document", "n1"),
        ),
        (
            "/v1/databases/legacy/collections/notes/documents/n1".into(),
            &[],
            404,
            "document_not_found",
            not_found("Document", "n1"),
        ),
        // Disabled parents are missing for a user.
        (
            "/v1/databases/off/collections/books/documents/b1".into(),
            &[ADA],
            404,
            "database_not_found",
            not_found("Database", "off"),
        ),
        (
            "/v1/databases/docs/collections/books/documents/b1".into(),
            &keyed,
            404,
            "database_not_found",
            not_found("Database", "docs"),
        ),
        (
            "/v1/databases/legacy/collections/hidden/documents/h1".into(),
            &[ADA],
            404,
            "collection_not_found",
            not_found("Collection", "hidden"),
        ),
    ];
    for (target, headers, status, kind, message) in &cases {
        let answer = stack.get(target, headers).await;
        assert_eq!(answer.error(), (*status, *kind, i64::from(*status), message.as_str()), "{target}: {}", answer.raw);
    }
    remove_databases("errors");
}
