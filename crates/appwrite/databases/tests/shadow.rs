//! Shadow mode (`appwrite_core::shadow`): every Databases read served by a shadow process
//! answers as the live one does and writes nothing to the databases, the cache or Redis, nor
//! attempts a write the guards have to refuse. The same reads live do write (the cache fills,
//! the usage job is queued), which shows the counting sees writes when there are some.

mod support;

use std::sync::Arc;

use appwrite_core::shadow::Shadow;
use support::{
    ADA, Commands, CountingCache, collection_of, column, document, effects, fake_redis, get, key, platform, pools,
    remove_databases, rows, seed, settle, transaction_collections,
};
use utopia_database::Value;

const READS: [&str; 13] = [
    "/v1/databases/transactions",
    "/v1/tablesdb/transactions?total=false",
    "/v1/databases/transactions/t1",
    "/v1/tablesdb/transactions/t1",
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
    transaction_collections(&seeded.db).await;
    let pending = [("status", Value::from("pending")), ("type", Value::from("legacy"))];
    seeded.db.create_document("transactions", document("t1", &["user:u1"], &pending)).await.unwrap();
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
/// nothing is written. An operator is applied in the answer and in the document reported, which
/// also holds the fields the write leaves alone. An upsert answers as live, for a new document and
/// for a stored one.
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
    let operator = |method: &str, values| serde_json::json!({"method": method, "values": values}).to_string();
    let operators = serde_json::json!({"data": {
        "pages": operator("increment", serde_json::json!([1.5])),
        "price": operator("multiply", serde_json::json!([3, 20])),
        "available": operator("toggle", serde_json::json!([])),
        "tags": operator("arrayAppend", serde_json::json!(["new"])),
    }});
    let operated = serde_json::json!([414, 9.5, false, ["novel", "classic", "new"]]);
    let fields = |row: &serde_json::Value| ["pages", "price", "available", "tags"].map(|key| row[key].clone());
    let writes: [(&str, &str, serde_json::Value, u16, &str); 14] = [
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
        ("PATCH", "/v1/databases/legacy/collections/books/documents/b1", operators.clone(), 200, "update"),
        (
            "PATCH",
            "/v1/databases/legacy/collections/authors/documents/a2",
            serde_json::json!({"data": {"name": "Somebody"}}),
            200,
            "update",
        ),
        ("PUT", "/v1/databases/legacy/collections/books/documents/b2", operators.clone(), 200, "update"),
        (
            "PUT",
            "/v1/databases/legacy/collections/books/documents/b8",
            serde_json::json!({"data": {"title": "Ulysses", "pages": operator("increment", serde_json::json!([5]))}}),
            200,
            "create",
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

    let settled = |row: &serde_json::Value| {
        let mut row = row.clone();
        for key in ["$sequence", "$createdAt", "$updatedAt"] {
            assert!(row.as_object_mut().unwrap().remove(key).is_some(), "{key}: {row}");
        }
        row
    };
    let mut upserted = Vec::new();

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
        if *method == "PATCH" && *body == operators {
            assert_eq!(serde_json::json!(fields(&answer.body["body"])), operated, "{}", answer.raw);
            let stored = database.iter().find(|write| write["op"] == *op).unwrap();
            assert_eq!(serde_json::json!(fields(&stored["document"])), operated, "{}", answer.raw);
        }
        if *method == "PUT" {
            upserted.push(settled(&answer.body["body"]));
        }
        if target.ends_with("/a2") {
            let stored = database.iter().find(|write| write["op"] == *op).unwrap();
            assert_eq!(stored["document"].get("publisher"), Some(&serde_json::Value::Null), "{}", answer.raw);
        }
    }
    settle().await;
    assert_eq!(rows(&seeded).await, before, "a dry run changed the databases");
    assert_eq!(cache.writes(), 0, "a dry run wrote to the cache");
    assert_eq!(shadow.blocked_total(), 0, "a dry run attempted a write the guards had to refuse");

    // Live: the writes are made.
    let live = platform(&pools, Arc::new(CountingCache::default()), fake_redis(Commands::default()), None).await;
    let mut upserted = upserted.into_iter();
    for (method, target, body, status, _) in &writes {
        let answer = support::send_json(&live, method, target, &[("x-appwrite-key", &key)], Some(body)).await;
        assert_eq!(answer.status, *status, "{method} {target}: {}", answer.raw);
        if *method == "PATCH" && *body == operators {
            assert_eq!(serde_json::json!(fields(&answer.body)), operated, "{}", answer.raw);
        }
        if *method == "PUT" {
            assert_eq!(upserted.next(), Some(settled(&answer.body)), "{method} {target}");
        }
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

/// A replay's values that JSON cannot hold, such as a geometry's bytes, arrive as base64 and are
/// read as what they stand for. Its effects give them the same way. A text column here, as
/// SQLite has no geometries.
#[utopia_async::test]
async fn a_replay_reads_the_values_sent_as_base64() {
    let pools = pools("shadow-base64").await;
    let seeded = seed(&pools).await;
    let columns = vec![
        column(utopia_database::Attribute::string("text", 128), "string"),
        column(utopia_database::Attribute::string("spot", 128), "string"),
        column(utopia_database::Attribute::string("raw", 128), "string"),
    ];
    let places = collection_of(&seeded.db, &seeded.legacy, "legacy", "places", &[], false, true, columns).await;
    seeded.db.create_document(&places, document("p1", &[], &[("text", "live".into())])).await.unwrap();
    let before = rows(&seeded).await;
    let key = key(&["documents.write"]);
    let shadow = Arc::new(Shadow::new("shadow-key"));
    let shadowed =
        platform(&pools, Arc::new(CountingCache::default()), fake_redis(Commands::default()), Some(shadow.clone()))
            .await;
    let mut row = serde_json::json!({
        "$id": "p1",
        "$sequence": "1",
        "$createdAt": "2026-12-01 00:00:00.000",
        "$updatedAt": "2026-12-01 00:00:00.000",
        "$permissions": [],
        "text": "old",
        "spot": "aGVyZQ==",
        "raw": "aGVyZQ==",
    });
    // Last a row with a value the answer cannot hold either: the effects still give what is stored.
    for (method, body, status, raw) in [
        ("PATCH", r#"{"data":{"text":"new"}}"#, 200, "aGVyZQ=="),
        ("DELETE", "", 204, "aGVyZQ=="),
        ("PATCH", r#"{"data":{"text":"new"}}"#, 500, "eP8="),
    ] {
        row["raw"] = raw.into();
        let copy = serde_json::json!({
            "state": {places.as_str(): {"p1": row}},
            "base64": {places.as_str(): {"p1": ["spot", "raw"]}},
            "ids": [],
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
            method,
            "/v1/databases/legacy/collections/places/documents/p1",
            &headers,
            "application/vnd.appwrite.shadow+json",
            copy.to_string().as_bytes(),
        )
        .await;
        assert_eq!(answer.body["status"], status, "{method}: {}", answer.raw);
        let write = &answer.body["effects"]["database"][0];
        if status == 500 {
            assert_eq!(write["document"]["spot"], "here", "{}", answer.raw);
            assert_eq!(write["document"]["raw"], raw, "{}", answer.raw);
            assert_eq!(write["base64"], serde_json::json!([["raw"]]), "{}", answer.raw);
        }
        if status == 200 {
            assert_eq!(write.get("base64"), None, "{}", answer.raw);
            assert_eq!(answer.body["body"]["text"], "new", "{}", answer.raw);
            assert_eq!(answer.body["body"]["spot"], "here", "{}", answer.raw);
        }
    }
    settle().await;
    assert_eq!(rows(&seeded).await, before, "a replay changed the databases");
    assert_eq!(shadow.blocked_total(), 0, "a replay attempted a write the guards had to refuse");
    remove_databases("shadow-base64");
}

#[utopia_async::test]
async fn partial_updates_replay_the_seeded_row() {
    let pools = pools("shadow-partial").await;
    let seeded = seed(&pools).await;
    let before = rows(&seeded).await;
    let shadow = Arc::new(Shadow::new("shadow-key"));
    let service =
        platform(&pools, Arc::new(CountingCache::default()), fake_redis(Commands::default()), Some(shadow.clone()))
            .await;
    let key = key(&["documents.write", "rows.write"]);
    let headers = [
        ("x-appwrite-key", key.as_str()),
        ("x-appwrite-shadow", "1"),
        ("x-appwrite-shadow-key", "shadow-key"),
        ("x-appwrite-shadow-effects", "1"),
    ];
    let path = "/v1/databases/legacy/collections/books/documents/b1";
    let row = "/v1/tablesdb/tables/tables/people/rows/r1";
    for (table, id, url, data, field) in [
        (&seeded.books, "b1", path.to_owned(), serde_json::json!({"data":{"pages":5}}), "title"),
        (&seeded.books, "b1", format!("{path}/pages/increment"), serde_json::json!({"value":1}), "title"),
        (&seeded.people, "r1", row.to_owned(), serde_json::json!({"data":{"name":"edited"}}), "name"),
    ] {
        let grants = serde_json::json!(["read(\"user:u1\")"]);
        let mut stored = serde_json::json!({
            "$id":id, "$sequence":"1", "$permissions":grants,
            "$createdAt":"2026-12-01 00:00:00.000","$updatedAt":"2026-12-01 00:00:00.000",
        });
        stored[field] = serde_json::json!("seed");
        if id == "b1" {
            stored["pages"] = serde_json::json!(4);
        }
        let copy = serde_json::json!({"state":{table.as_str():{(id):stored}},"ids":[],"contentType":"application/json","body":data.to_string()});
        let answer = support::send_raw(
            &service,
            "PATCH",
            &url,
            &headers,
            "application/vnd.appwrite.shadow+json",
            copy.to_string().as_bytes(),
        )
        .await;
        assert_eq!(answer.body["status"], 200, "{}", answer.raw);
        let write = &answer.body["effects"]["database"][0]["document"];
        for document in [&answer.body["body"], write] {
            assert_eq!(document["$permissions"], grants, "{}", answer.raw);
            assert_eq!(document[field], if id == "b1" { "seed" } else { "edited" });
            if id == "b1" {
                assert_eq!(document["pages"], 5);
            }
        }
    }
    settle().await;
    assert_eq!(rows(&seeded).await, before);
    assert_eq!(shadow.blocked_total(), 0);
    remove_databases("shadow-partial");
}
