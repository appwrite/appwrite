//! Exercise the real HTTP flush boundary and the SQL writer.

mod support;

use std::sync::Arc;
use std::time::Duration;

use appwrite_core::platform::{DefaultHooks, Platform};
use serde_json::json;
use tower::Service;
use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
use utopia_async::net::{TcpListener, TcpStream};
use utopia_database::database::readback::{Verdict, capture, capture_update};
use utopia_database::{Document, Value};
use utopia_telemetry::{Kind, MemoryTelemetry};

#[utopia_async::test]
async fn live_creates_and_updates_check_the_writer_after_send() {
    support::set_encryption_key();
    check_http("readback-http", "cloud", 1.0, 5).await;
    check_http("readback-off", "cloud", 0.0, 5).await;
    check_http("readback-ce", "self-hosted", 1.0, 0).await;
}

async fn check_http(test: &str, edition: &str, rate: f64, expected: usize) {
    let pools = support::pools(test).await;
    let seeded = support::seed(&pools).await;
    use utopia_database::Attribute;
    let vaults = support::collection_of(
        &seeded.db,
        &seeded.legacy,
        "legacy",
        "vaults",
        &[],
        false,
        true,
        vec![
            support::column(Attribute::string("text", 128), "string"),
            support::column(Attribute::string("secret", 2048).filters(["encrypt"]), "string"),
        ],
    )
    .await;
    let fields = [("text", Value::from("old")), ("secret", Value::from("sealed"))];
    seeded.db.create_document(&vaults, support::document("v", &["any"], &fields)).await.unwrap();
    let redis = support::fake_redis(Default::default());
    let telemetry = Arc::new(MemoryTelemetry::new());
    let state = support::state_configured(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        redis,
        None,
        edition,
        Arc::new(DefaultHooks),
        |config| config.create_readback_rate = rate,
    )
    .await
    .with_telemetry(telemetry.clone());
    let platform = Platform::new(Arc::new(state)).module(&appwrite_databases::Databases);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(utopia_http::serve_listener(
        listener,
        platform.clone().into_service(),
        Default::default(),
        async {
            let _ = stopped.await;
        },
    ));
    let key = support::key(&["documents.write", "rows.write"]);
    let points = || telemetry.points(Kind::Counter, "databases.creates.readback").unwrap_or_default();
    for (method, path, body) in [
        (
            "POST",
            "/v1/databases/legacy/collections/books/documents",
            json!({"documentId":"unique()", "data":{"title":"First","tags":["one"],"pages":3},"permissions":["read(\"any\")"]}),
        ),
        ("POST", "/v1/tablesdb/tables/tables/people/rows", json!({"rowId":"next","data":{"name":"Second"}})),
        ("POST", "/v1/tablesdb/tables/tables/people/rows", json!({"rowId":"another","data":{"name":"Third"}})),
        ("PATCH", "/v1/tablesdb/tables/tables/people/rows/r1", json!({"permissions":["read(\"any\")"]})),
        (
            "PATCH",
            "/v1/databases/legacy/collections/vaults/documents/v",
            json!({"data":{"text":"new"},"permissions":[]}),
        ),
    ] {
        if expected > 0 && method == "PATCH" {
            utopia_async::timeout(Duration::from_secs(5), async {
                while points().len() < 3 {
                    utopia_async::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
        }
        let body = body.to_string();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nX-Appwrite-Project: p1\r\nX-Appwrite-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        if method == "PATCH" {
            assert!(answer.starts_with(b"HTTP/1.1 200"));
            if expected > 0 {
                // MemoryTelemetry retains only the last per-request receipt counter.
                let receipts = telemetry.points(Kind::Counter, "databases.writes.committed").unwrap();
                let route = if path.ends_with("/v") { "updateDocument" } else { "updateRow" };
                assert_eq!(receipts.len(), 1);
                assert_eq!(receipts[0].attributes, vec![("operation".into(), route.into())]);
            }
            if path.ends_with("/v") {
                let body = String::from_utf8_lossy(&answer);
                assert!(body.contains(r#""secret":"sealed""#) && body.contains(r#""$permissions":[]"#));
            }
        } else {
            assert!(answer.starts_with(b"HTTP/1.1 201"));
        }
    }
    if expected == 0 {
        utopia_async::sleep(Duration::from_millis(100)).await;
    }
    utopia_async::timeout(Duration::from_secs(5), async {
        while points().len() < expected {
            utopia_async::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    assert_eq!(points().len(), expected);
    let eligible = || telemetry.points(Kind::Counter, "databases.creates.eligible").unwrap_or_default();
    assert_eq!(eligible().len(), expected);
    if expected > 0 {
        let (word, reason) = if rate == 0.0 { ("skipped", "sampling") } else { ("match", "none") };
        for (operation, count) in [("createDocument", 1), ("createRow", 2), ("updateDocument", 1), ("updateRow", 1)] {
            let labels = vec![("operation".into(), operation.into())];
            assert_eq!(eligible().iter().filter(|p| p.attributes == labels).count(), count);
            assert_eq!(count_outcomes(&telemetry, operation, word, reason), count, "{operation} {word}");
        }
        if rate == 1.0 {
            // A missing encrypted column in both response and storage must not
            // agree with the independent reference captured under the row lock.
            let db = &seeded.db;
            let table = format!("{}_{vaults}", db.namespace());
            let sql = db.adapter().raw_query().unwrap();
            let mut patch = Document::default();
            patch.put("text", Value::from("edited"));
            let (result, snapshot) = capture_update(async {
                let mut answer = db.update_document(&vaults, "v", patch).await?;
                answer.remove("secret");
                Ok(answer)
            })
            .await;
            result.unwrap();
            let loss = format!("UPDATE {table} SET secret = NULL WHERE _uid = 'v'");
            assert_eq!(sql.raw_mutation(&loss, Default::default()).await.unwrap(), 1);
            assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Mismatch);

            // Inline permissions still agree with the response. Only the access rows differ.
            let mut patch = Document::default();
            patch.put("$permissions", support::strings(&[r#"read("any")"#]));
            let (result, snapshot) = capture_update(db.update_document(&vaults, "v", patch)).await;
            result.unwrap();
            let loss = format!("DELETE FROM {table}_perms WHERE _document = 'v'");
            assert_eq!(sql.raw_mutation(&loss, Default::default()).await.unwrap(), 1);
            assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Mismatch);
            exercise_drops_and_failure(platform, &seeded, &telemetry).await;
            assert_eq!(eligible().len(), expected + 6);
            assert_eq!(points().len(), eligible().len());
        }
    }
    support::remove_databases(test);
}

#[utopia_async::test]
async fn permission_change_with_preserved_date_is_a_mismatch() {
    support::set_encryption_key();
    let test = "readback-writer";
    let seeded = support::seed(&support::pools(test).await).await;
    let db = &seeded.db;
    let table = &seeded.books;
    for (id, verdict) in [
        ("same", Verdict::Match),
        ("grants", Verdict::Mismatch),
        ("field", Verdict::Mismatch),
        ("later", Verdict::Changed),
        ("gone", Verdict::Missing),
    ] {
        let item = support::document(id, &["any"], &[("title", Value::from("Title"))]);
        let mut collect = |_: (Document, Option<Document>)| Ok(());
        let (result, snapshot) = capture(db.create_documents(table, vec![item], 1, Some(&mut collect))).await;
        result.unwrap();
        let original = db.get_document(table, id, vec![], false).await.unwrap();
        match verdict {
            Verdict::Match => {}
            Verdict::Mismatch => {
                let mut patch = Document::default();
                if id == "grants" {
                    patch.put("$permissions", utopia_database::value::list([]));
                } else {
                    patch.put("title", Value::from("Different"));
                }
                patch.put("$updatedAt", Value::from(original.updated_at().unwrap()));
                db.with_preserve_dates(true, db.update_document(table, id, patch)).await.unwrap();
            }
            Verdict::Changed => {
                utopia_async::sleep(Duration::from_millis(5)).await;
                let mut patch = Document::default();
                patch.put("title", Value::from("Later"));
                db.update_document(table, id, patch).await.unwrap();
            }
            Verdict::Missing => {
                db.delete_document(table, id).await.unwrap();
            }
        }
        assert_eq!(snapshot.unwrap().verify().await.unwrap(), verdict);
    }
    support::remove_databases(test);
}

#[utopia_async::test]
async fn readback_uses_primary_after_stickiness_ends() {
    support::set_encryption_key();
    use utopia_database::adapter::pool::Pool;
    use utopia_database::{Authorization, Collection, Database};

    let test = "readback-replica";
    let pools = support::pools(test).await;
    // The second SQLite file is empty. A replica read cannot find the table.
    let pool = Arc::new(Pool::read_write(pools["database_db_main"].pool.clone(), pools["console"].pool.clone()));
    let db = Database::new(pool.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("x").set_namespace("ns");
    db.create(None).await.unwrap();
    db.create_collection(Collection::create("t", "t", vec![], vec![], None, false, Default::default()).unwrap())
        .await
        .unwrap();
    let mut collect = |_: (Document, Option<Document>)| Ok(());
    let item = support::document("sample", &[], &[]);
    let (result, snapshot) = capture(db.create_documents("t", vec![item], 1, Some(&mut collect))).await;
    result.unwrap();
    pool.set_sticky(false);
    assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Match);
    support::remove_databases(test);
}

fn count_outcomes(telemetry: &MemoryTelemetry, operation: &str, word: &str, reason: &str) -> usize {
    let labels = vec![
        ("operation".into(), operation.to_owned().into()),
        ("word".into(), word.to_owned().into()),
        ("reason".into(), reason.to_owned().into()),
    ];
    telemetry
        .points(Kind::Counter, "databases.creates.readback")
        .unwrap_or_default()
        .iter()
        .filter(|p| p.attributes == labels)
        .count()
}

// Hold four committed responses before transport. The fifth has no slot.
// Drop three responses and remove the table before sending the fourth.
async fn exercise_drops_and_failure(platform: Platform, seeded: &support::Seeded, telemetry: &MemoryTelemetry) {
    use utopia_http::{Request, Response};
    let mut service = platform.into_service();
    let key = support::key(&["rows.write"]);
    let mut held = Vec::new();
    for i in [1, 2, 3, 4, 5, 5] {
        let request = Request::new(
            "POST",
            "/v1/tablesdb/tables/tables/people/rows",
            [
                ("host", "localhost"),
                ("x-appwrite-project", "p1"),
                ("x-appwrite-key", key.as_str()),
                ("content-type", "application/json"),
            ],
            json!({"rowId":format!("held{i}"),"data":{"name":"Held"}}).to_string().into(),
        );
        std::future::poll_fn(|cx| service.poll_ready(cx)).await.unwrap();
        let response = service.call(request).await.unwrap();
        if held.len() == 5 {
            assert_eq!(response.status().as_u16(), 409);
        } else {
            assert_eq!(response.status().as_u16(), 201);
            held.push(response);
        }
    }
    let count = |word, reason| count_outcomes(telemetry, "createRow", word, reason);
    assert_eq!(count("skipped", "capacity"), 1);
    let request = Request::new(
        "PATCH",
        "/v1/tablesdb/tables/tables/people/rows/another",
        [
            ("host", "localhost"),
            ("x-appwrite-project", "p1"),
            ("x-appwrite-key", key.as_str()),
            ("content-type", "application/json"),
        ],
        json!({"data":{"name":"Updated"}}).to_string().into(),
    );
    std::future::poll_fn(|cx| service.poll_ready(cx)).await.unwrap();
    assert_eq!(service.call(request).await.unwrap().status().as_u16(), 200);
    assert_eq!(count_outcomes(telemetry, "updateRow", "skipped", "capacity"), 1);
    let response = held.remove(0);
    drop(held);
    assert_eq!(count("skipped", "send"), 3);
    seeded.db.delete_collection(&seeded.people).await.unwrap();

    #[derive(Clone)]
    struct Held(Response);
    impl Service<Request> for Held {
        type Response = Response;
        type Error = std::convert::Infallible;
        type Future = std::future::Ready<Result<Response, Self::Error>>;
        fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
            std::task::Poll::Ready(Ok(()))
        }
        fn call(&mut self, _: Request) -> Self::Future {
            std::future::ready(Ok(self.0.clone()))
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server =
        utopia_async::spawn(utopia_http::serve_listener(listener, Held(response), Default::default(), async {
            let _ = stopped.await;
        }));
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.unwrap();
    assert!(answer.starts_with(b"HTTP/1.1 201"));
    utopia_async::timeout(Duration::from_secs(5), async {
        while count("error", "none") == 0 {
            utopia_async::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    assert_eq!(count("error", "none"), 1);
}
