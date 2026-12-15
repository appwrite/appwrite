//! Shadow mode (`appwrite_core::shadow`): every Databases read served by a shadow process
//! answers as the live one does and writes nothing to the databases, the cache or Redis, nor
//! attempts a write the guards have to refuse. The same reads live do write (the cache fills,
//! the usage job is queued), which shows the counting sees writes when there are some.

mod support;

use std::sync::Arc;

use appwrite_core::shadow::Shadow;
use support::{
    ADA, Commands, CountingCache, document, effects, fake_redis, get, key, platform, pools, remove_databases, rows,
    seed, settle, transaction_collections,
};
use utopia_database::Value;

const READS: [&str; 9] = [
    "/v1/databases/legacy/collections/books/documents",
    // A cached list: a shadow reads the list cache and never fills it.
    "/v1/databases/legacy/collections/books/documents?ttl=60",
    "/v1/databases/legacy/collections/notes/documents",
    "/v1/databases/legacy/collections/books/documents?queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22b1%22%5D%7D",
    "/v1/tablesdb/tables/tables/people/rows",
    "/v1/databases/legacy/collections/books/documents/b1",
    "/v1/databases/legacy/collections/notes/documents/n1",
    "/v1/databases/legacy/collections/posts/documents/p1?queries[]=%7B%22method%22%3A%22select%22%2C%22values%22%3A%5B%22%2A%22%2C%22author.%2A%22%5D%7D",
    "/v1/tablesdb/tables/tables/people/rows/r1",
];

/// Whether the caller reads `target`: the project has TablesDB turned off for users.
fn reaches(headers: &[(&str, &str)], target: &str) -> bool {
    headers != [ADA] || !target.starts_with("/v1/tablesdb/")
}

#[utopia_async::test]
async fn shadow_database_reads_write_nothing() {
    let pools = pools("shadow").await;
    let seeded = seed(&pools).await;
    let before = rows(&seeded).await;
    let key = key(&["documents.read"]);
    let callers: [&[(&str, &str)]; 2] = [&[ADA], &[("x-appwrite-key", &key)]];

    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::default());
    let shadowed = platform(&pools, cache.clone(), fake_redis(commands.clone()), Some(shadow.clone())).await;
    let mut shadow_bodies = Vec::new();
    for headers in callers {
        for target in READS.iter().filter(|target| reaches(headers, target)) {
            let answer = get(&shadowed, target, headers).await;
            assert_eq!(answer.status, 200, "{target}: {}", answer.raw);
            shadow_bodies.push(answer.raw);
        }
    }
    // A missing document's and a refused read's errors write nothing either.
    let missing = get(&shadowed, "/v1/databases/legacy/collections/books/documents/nope", &[ADA]).await;
    assert_eq!(missing.status, 404);
    let remote = get(&shadowed, "/v1/databases/remote/collections/books/documents/b1", &[ADA]).await;
    assert_eq!(remote.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("dedicatedDatabase"));
    // A path with no route keeps its 404, named as one Rust has no port of.
    let unrouted = get(&shadowed, "/v1/databases/legacy/collections/books/documents/b1/logs", &[ADA]).await;
    assert_eq!(unrouted.status, 404, "{}", unrouted.raw);
    assert!(unrouted.raw.contains("<span class='type'>general_route_not_found</span>"), "{}", unrouted.raw);
    assert_eq!(unrouted.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("notFound"));
    settle().await;
    assert_eq!(rows(&seeded).await, before, "a shadow read changed the databases");
    assert_eq!(cache.writes(), 0, "a shadow read wrote to the cache");
    assert_eq!(effects(&commands), Vec::<String>::new(), "a shadow read sent Redis commands");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    // Live: the same answers, and the cache and Redis are written.
    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let live = platform(&pools, cache.clone(), fake_redis(commands.clone()), None).await;
    let mut shadow_bodies = shadow_bodies.into_iter();
    for headers in callers {
        for target in READS.iter().filter(|target| reaches(headers, target)) {
            let answer = get(&live, target, headers).await;
            assert_eq!(answer.status, 200, "{target}: {}", answer.raw);
            assert_eq!(Some(answer.raw), shadow_bodies.next(), "{target}: live and shadow answers differ");
        }
    }
    settle().await;
    assert!(cache.writes() > 0, "the live reads wrote nothing to the cache: the count would miss a shadow write");
    assert!(effects(&commands).iter().any(|c| c.starts_with("LPUSH ")), "the live reads queued no usage");
    remove_databases("shadow");
}

/// The writes a shadow process may run as dry runs (`Labels::dry_run`): from the current state,
/// each answers as the live write then does and reports the document it would write, and
/// nothing is written.
#[utopia_async::test]
async fn shadow_database_writes_run_dry() {
    let pools = pools("shadow-writes").await;
    let seeded = seed(&pools).await;
    transaction_collections(&seeded.db).await;
    let pending = [("status", Value::from("pending")), ("type", Value::from("legacy"))];
    for id in ["t1", "t2", "t3"] {
        seeded.db.create_document("transactions", document(id, &[], &pending)).await.unwrap();
    }
    let before = rows(&seeded).await;
    let key = key(&["documents.read", "documents.write", "rows.write"]);
    let writes: [(&str, &str, serde_json::Value, u16, &str); 10] = [
        (
            "POST",
            "/v1/databases/legacy/collections/books/documents",
            serde_json::json!({"documentId": "b7", "data": {"title": "Ulysses"}}),
            201,
            "create",
        ),
        (
            "PATCH",
            "/v1/databases/legacy/collections/books/documents/b1",
            serde_json::json!({"data": {"title": "Dune Messiah"}}),
            200,
            "update",
        ),
        ("DELETE", "/v1/databases/legacy/collections/books/documents/b2", serde_json::json!({}), 204, "delete"),
        (
            "PATCH",
            "/v1/tablesdb/tables/tables/people/rows/r1",
            serde_json::json!({"data": {"name": "Ada Lovelace"}}),
            200,
            "update",
        ),
        ("POST", "/v1/databases/transactions", serde_json::json!({}), 201, "create"),
        ("POST", "/v1/tablesdb/transactions", serde_json::json!({"ttl": 60}), 201, "create"),
        ("DELETE", "/v1/databases/transactions/t1", serde_json::json!({}), 204, "delete"),
        ("DELETE", "/v1/tablesdb/transactions/t2", serde_json::json!({}), 204, "delete"),
        (
            "PATCH",
            "/v1/databases/legacy/collections/books/documents/b1",
            serde_json::json!({"data": {"title": "Dune Messiah"}, "transactionId": "t3"}),
            200,
            "create",
        ),
        (
            "POST",
            "/v1/tablesdb/transactions/t3/operations",
            serde_json::json!({"operations": [
                {"action": "delete", "databaseId": "tables", "tableId": "people", "rowId": "r1"},
            ]}),
            201,
            "create",
        ),
    ];

    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::new("shadow-key"));
    let shadowed = platform(&pools, cache.clone(), fake_redis(commands.clone()), Some(shadow.clone())).await;
    for (method, target, body, status, op) in &writes {
        let headers = [
            ("x-appwrite-key", key.as_str()),
            ("x-appwrite-shadow", "1"),
            ("x-appwrite-shadow-key", "shadow-key"),
            ("x-appwrite-shadow-effects", "1"),
        ];
        let answer = support::send_json(&shadowed, method, target, &headers, Some(body)).await;
        assert_eq!(answer.status, 200, "{method} {target}: {}", answer.raw);
        assert_eq!(answer.body["mode"], "current", "{}", answer.raw);
        assert_eq!(answer.body["status"], *status, "{method} {target}: {}", answer.raw);
        let database = answer.body["effects"]["database"].as_array().cloned().unwrap_or_default();
        assert!(database.iter().any(|write| write["op"] == *op), "{method} {target}: {}", answer.raw);
    }
    settle().await;
    assert_eq!(rows(&seeded).await, before, "a dry run changed the databases");
    assert_eq!(cache.writes(), 0, "a dry run wrote to the cache");
    assert_eq!(shadow.blocked_total(), 0, "a dry run attempted a write the guards had to refuse");

    // Live: the writes are made.
    let live = platform(&pools, Arc::new(CountingCache::default()), fake_redis(Commands::default()), None).await;
    for (method, target, body, status, _) in &writes {
        let answer = support::send_json(&live, method, target, &[("x-appwrite-key", &key)], Some(body)).await;
        assert_eq!(answer.status, *status, "{method} {target}: {}", answer.raw);
    }
    assert_ne!(rows(&seeded).await, before, "the live writes changed nothing");
    remove_databases("shadow-writes");
}

/// A create PHP gave an ID with `ID::unique()`, replayed: the copy names the ID PHP generated
/// (`ids`) and the created row as null in its state, and the dry run creates the document under
/// that ID, as Cloud's tee sends it. Documents and rows alike.
#[utopia_async::test]
async fn a_replayed_create_takes_the_id_php_generated() {
    let pools = pools("shadow-create-ids").await;
    let seeded = seed(&pools).await;
    let before = rows(&seeded).await;
    let key = key(&["documents.write", "rows.write"]);
    let shadow = Arc::new(Shadow::new("shadow-key"));
    let cache = Arc::new(CountingCache::default());
    let shadowed = platform(&pools, cache.clone(), fake_redis(Commands::default()), Some(shadow.clone())).await;
    let creates = [
        (
            "/v1/databases/legacy/collections/books/documents",
            seeded.books.clone(),
            r#"{"documentId":"unique()","data":{"title":"Ulysses"}}"#,
        ),
        (
            "/v1/tablesdb/tables/tables/people/rows",
            seeded.people.clone(),
            r#"{"rowId":"unique()","data":{"name":"Grace"}}"#,
        ),
    ];
    for (target, table, body) in creates {
        let id = "6762b3d7000b1e2a9f4c";
        let copy = serde_json::json!({
            "state": {table.as_str(): {id: null}},
            "ids": [id],
            "contentType": "application/json",
            "body": body,
        });
        let headers = [
            ("x-appwrite-key", key.as_str()),
            ("x-appwrite-shadow", "1"),
            ("x-appwrite-shadow-key", "shadow-key"),
            ("x-appwrite-shadow-effects", "1"),
        ];
        let answer = support::send_raw(
            &shadowed,
            "POST",
            target,
            &headers,
            "application/vnd.appwrite.shadow+json",
            copy.to_string().as_bytes(),
        )
        .await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.raw);
        assert_eq!(answer.body["mode"], "replay", "{}", answer.raw);
        assert_eq!(answer.body["status"], 201, "{target}: {}", answer.raw);
        assert_eq!(answer.body["body"]["$id"], id, "{target}: {}", answer.raw);
        let database = answer.body["effects"]["database"].as_array().cloned().unwrap_or_default();
        assert!(database.iter().any(|write| write["op"] == "create"), "{target}: {}", answer.raw);
    }
    settle().await;
    assert_eq!(rows(&seeded).await, before, "a replayed create changed the databases");
    assert_eq!(cache.writes(), 0, "a replayed create wrote to the cache");
    assert_eq!(shadow.blocked_total(), 0, "a replayed create attempted a write the guards had to refuse");
    remove_databases("shadow-create-ids");
}
