//! Exercise the real HTTP flush boundary and the SQL writer.

mod support;

use std::sync::Arc;
use std::time::Duration;

use appwrite_core::platform::{DefaultHooks, Platform};
use serde_json::json;
use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
use utopia_async::net::{TcpListener, TcpStream};
use utopia_database::database::readback::{Verdict, capture};
use utopia_database::{Document, Value};
use utopia_telemetry::{Kind, MemoryTelemetry};

#[utopia_async::test]
async fn live_creates_check_the_writer_after_send() {
    check_http("readback-http", "cloud", 1.0, 3).await;
    check_http("readback-off", "cloud", 0.0, 0).await;
    check_http("readback-ce", "self-hosted", 1.0, 0).await;
}

async fn check_http(test: &str, edition: &str, rate: f64, expected: usize) {
    let pools = support::pools(test).await;
    let _seeded = support::seed(&pools).await;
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
        platform.into_service(),
        Default::default(),
        async {
            let _ = stopped.await;
        },
    ));
    let key = support::key(&["documents.write", "rows.write"]);
    let points = || telemetry.points(Kind::Counter, "databases.creates.readback").unwrap_or_default();
    for (path, body) in [
        (
            "/v1/databases/legacy/collections/books/documents",
            json!({"documentId":"unique()", "data":{"title":"First","tags":["one"],"pages":3},"permissions":["read(\"any\")"]}),
        ),
        ("/v1/tablesdb/tables/tables/people/rows", json!({"rowId":"next","data":{"name":"Second"}})),
        ("/v1/tablesdb/tables/tables/people/rows", json!({"rowId":"another","data":{"name":"Third"}})),
    ] {
        let body = body.to_string();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nX-Appwrite-Project: p1\r\nX-Appwrite-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        assert!(answer.starts_with(b"HTTP/1.1 201"));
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
    for point in points() {
        assert_eq!(point.attributes, vec![("word".into(), "match".into())]);
    }
    support::remove_databases(test);
}

#[utopia_async::test]
async fn permission_change_with_preserved_date_is_a_mismatch() {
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
