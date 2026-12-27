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
    check_http("readback-http", "cloud", 1.0, 10).await;
    check_http("readback-off", "cloud", 0.0, 10).await;
    check_http("readback-ce", "self-hosted", 1.0, 0).await;
}

#[derive(Clone, Default)]
struct ReadbackLog(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for ReadbackLog {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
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
            support::column(Attribute::float("ratio"), "double"),
            support::column(Attribute::double("weights").array(true), "double"),
            support::column(Attribute::string("secret", 2048).filters(["encrypt"]), "string"),
        ],
    )
    .await;
    let fields = [("text", Value::from("old")), ("secret", Value::from("sealed"))];
    seeded.db.create_document(&vaults, support::document("v", &["any"], &fields)).await.unwrap();
    let prior = support::document("prior", &["user:grant-marker"], &[("name", Value::from("Before"))]);
    seeded.db.create_document(&seeded.people, prior).await.unwrap();
    let loss = format!("DELETE FROM {}_{}_perms WHERE _document = 'prior'", seeded.db.namespace(), seeded.people);
    assert_eq!(seeded.db.adapter().raw_query().unwrap().raw_mutation(&loss, Default::default()).await.unwrap(), 1);
    // Change just the stored value after the insert, preserving the version.
    let probe = expected > 0 && rate == 1.0;
    let log = ReadbackLog::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    // With a single subscriber, another test's thread could turn a log line off for this one too.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    if probe {
        let table = format!("{}_{}", seeded.db.namespace(), seeded.people);
        let trigger = format!(
            "CREATE TRIGGER alter_name AFTER INSERT ON {table} WHEN NEW._uid = 'another'
            BEGIN UPDATE {table} SET name = 'stored-marker' WHERE _uid = NEW._uid; END"
        );
        seeded.db.adapter().raw_query().unwrap().raw_mutation(&trigger, Default::default()).await.unwrap();
    }
    let redis = support::fake_redis(Default::default());
    let telemetry = Arc::new(MemoryTelemetry::new());
    let state = support::state_configured(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        redis,
        None,
        edition,
        Arc::new(DefaultHooks),
        |config| {
            config.create_readback_rate = rate;
            config.openssl_key_v1 = support::OPENSSL_KEY.to_owned();
            // Force the burst through one active reader.
            config.db_pool_size = 2;
        },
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
    let mut started = std::time::Instant::now();
    for (method, path, body) in [
        (
            "POST",
            "/v1/databases/legacy/collections/books/documents",
            json!({"documentId":"unique()", "data":{"title":"First","tags":["one"],"pages":3},"permissions":["read(\"any\")"]}),
        ),
        ("POST", "/v1/tablesdb/tables/tables/people/rows", json!({"rowId":"next","data":{"name":"Second"}})),
        ("POST", "/v1/tablesdb/tables/tables/people/rows", json!({"rowId":"another","data":{"name":"Third"}})),
        ("PATCH", "/v1/tablesdb/tables/tables/people/rows/prior", json!({"data":{"name":"After"}})),
        ("PATCH", "/v1/tablesdb/tables/tables/people/rows/r1", json!({"permissions":["read(\"any\")"]})),
        (
            "PATCH",
            "/v1/databases/legacy/collections/vaults/documents/v",
            json!({"data":{"text":"new","ratio":42,"weights":[-2,0.5]},"permissions":[]}),
        ),
        ("PATCH", "/v1/databases/legacy/collections/books/documents/b1/pages/increment", json!({"max":413})),
        ("PATCH", "/v1/tablesdb/legacy/tables/books/rows/b2/pages/decrement", json!({"min":473})),
        // An upsert reads back whether it creates the row or replaces one whose own readback is done.
        ("PUT", "/v1/tablesdb/tables/tables/people/rows/fresh", json!({"data":{"name":"Fourth"}})),
        (
            "PUT",
            "/v1/tablesdb/tables/tables/people/rows/next",
            json!({"data":{"name":"Fifth"},"permissions":["read(\"any\")"]}),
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
        if body["rowId"] == "another" {
            started = std::time::Instant::now();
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
                let route = match path.rsplit('/').next().unwrap() {
                    "increment" => "incrementDocumentAttribute",
                    "decrement" => "decrementRowColumn",
                    "v" => "updateDocument",
                    _ => "updateRow",
                };
                assert_eq!(receipts.len(), 1);
                assert_eq!(receipts[0].attributes, vec![("operation".into(), route.into())]);
            }
            if path.ends_with("/v") {
                let body = String::from_utf8_lossy(&answer);
                assert!(body.contains(r#""ratio":42,"#) || body.contains(r#""ratio":42}"#));
                assert!(body.contains(r#""secret":"sealed""#) && body.contains(r#""$permissions":[]"#));
            }
        } else if method == "PUT" {
            let created = path.ends_with("/fresh");
            // PHP answers 200 on both paths.
            assert!(answer.starts_with(b"HTTP/1.1 200"), "{path}");
            let body = String::from_utf8_lossy(&answer);
            assert!(body.contains(if created { r#""name":"Fourth""# } else { r#""name":"Fifth""# }), "{path}");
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
    if probe {
        utopia_async::timeout(Duration::from_secs(5), async {
            loop {
                let output = log.0.lock().unwrap().clone();
                let logs = String::from_utf8_lossy(&output);
                if let Some(line) =
                    logs.lines().find(|line| line.contains("database create readback") && line.contains("mismatch"))
                {
                    assert!(started.elapsed() >= Duration::from_millis(50));
                    assert!(line.contains("attribute") && line.contains("name") && line.contains("unchanged"));
                    // An insert has no request to compare with and no earlier value.
                    assert!(line.contains("requested: None, stored_is_old: None"), "{line}");
                    // The row is named by its sequence, as the write receipt names it.
                    assert!(line.contains(" row_sequence=4 ") && !line.contains("linked_row_sequence"), "{line}");
                    // The line names the engine and says no row was read first for an insert.
                    assert!(line.contains(r#"adapter="sqlite""#) && line.contains(r#"row_lock="none""#), "{line}");
                    assert!(!line.contains("Third") && !line.contains("stored-marker") && !line.contains("another"));
                    if let Some(drift) = logs.lines().find(|line| line.contains("drift-preserved")) {
                        assert!(drift.contains("updateRow") && drift.contains(r#"pre="drift""#));
                        assert!(drift.contains("grant_rows") && drift.contains("unchanged"));
                        assert!(!drift.contains("grant-marker") && !drift.contains("prior"));
                        // The line carries the receipt of its write.
                        for field in ["time_ms", "build", "project_sequence", "database_sequence", "table_sequence"] {
                            assert!(drift.contains(&format!(" {field}=")), "{field}: {drift}");
                        }
                        assert!(drift.contains(" row_sequence=") && !drift.contains("linked_row_sequence"), "{drift}");
                        break;
                    }
                }
                utopia_async::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    if probe {
        let output = log.0.lock().unwrap();
        let logs = String::from_utf8_lossy(&output);
        // A row stored as written is only counted, and so is a committed update.
        assert!(!logs.contains(r#"word="match""#));
        for (route, logged) in [
            ("updateDocument", false),
            ("updateRow", false),
            ("createDocument", true),
            ("createRow", true),
            ("upsertRow", true),
            ("incrementDocumentAttribute", true),
            ("decrementRowColumn", true),
        ] {
            let receipt = logs.lines().any(|line| line.contains(route) && line.contains("database write receipt"));
            assert_eq!(receipt, logged, "{route}");
        }
    }
    assert_eq!(points().len(), expected);
    let eligible = || telemetry.points(Kind::Counter, "databases.creates.eligible").unwrap_or_default();
    assert_eq!(eligible().len(), expected);
    if expected > 0 {
        let (word, reason) = if rate == 0.0 { ("skipped", "sampling") } else { ("match", "none") };
        for (operation, count) in [
            ("createDocument", 1),
            ("createRow", 2),
            ("updateDocument", 1),
            ("updateRow", 2),
            ("upsertRow", 2),
            ("incrementDocumentAttribute", 1),
            ("decrementRowColumn", 1),
        ] {
            let labels = vec![("operation".into(), operation.into())];
            assert_eq!(eligible().iter().filter(|p| p.attributes == labels).count(), count);
            let mismatches = usize::from(probe && operation == "createRow");
            assert_eq!(count_outcomes(&telemetry, operation, "mismatch", "none"), mismatches);
            let preserved = usize::from(probe && operation == "updateRow");
            assert_eq!(count_outcomes(&telemetry, operation, "drift-preserved", "none"), preserved);
            assert_eq!(
                count_outcomes(&telemetry, operation, word, reason),
                count - mismatches - preserved,
                "{operation} {word}"
            );
        }
        if rate == 1.0 {
            // A missing encrypted column in both response and storage must not
            // agree with the independent reference captured under the row lock.
            let db = &seeded.db;
            let table = format!("{}_{vaults}", db.namespace());
            let sql = db.adapter().raw_query().unwrap();
            for (id, number, verdict) in
                [("exact", 42, Verdict::Match), ("rounded", 9_007_199_254_740_993, Verdict::Mismatch)]
            {
                let numbers = utopia_database::value::list([Value::Int(number), Value::Float(0.5)]);
                let item = support::document(id, &[], &[("ratio", Value::Int(number)), ("weights", numbers)]);
                let mut collect = |_: (Document, Option<Document>)| Ok(());
                let (result, snapshot) = capture(db.create_documents(&vaults, vec![item], 1, Some(&mut collect))).await;
                result.unwrap();
                assert_eq!(snapshot.unwrap().verify().await.unwrap(), verdict);
            }
            // An upsert reads back on both of its paths: the row it creates and the row it
            // replaces. Permissions and dates are part of the comparison.
            let upserted = |ratio: i64| support::document("upserted", &["any"], &[("ratio", Value::Int(ratio))]);
            for ratio in [7, 9] {
                // Test for SUCCESS: first the create path, then the replace path.
                let (written, snapshot) = capture(db.upsert_document(&vaults, upserted(ratio))).await;
                assert_eq!(written.unwrap().get("ratio"), Some(&Value::Int(ratio)));
                assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Match, "upsert {ratio}");
            }
            // Test for FAILURE: a later write to the row reads back as Changed.
            let (written, snapshot) = capture(db.upsert_document(&vaults, upserted(11))).await;
            written.unwrap();
            let mut later = Document::default();
            later.put("ratio", Value::Int(12));
            db.update_document(&vaults, "upserted", later).await.unwrap();
            assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Changed);
            // Test for FAILURE: a stored value that differs at the same version is a Mismatch.
            let (written, snapshot) = capture(db.upsert_document(&vaults, upserted(13))).await;
            written.unwrap();
            let change = format!("UPDATE {table} SET ratio = 14 WHERE _uid = 'upserted'");
            sql.raw_mutation(&change, Default::default()).await.unwrap();
            assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Mismatch);
            // Test for FAILURE: so are stored permissions that differ from the ones written.
            let (written, snapshot) = capture(db.upsert_document(&vaults, upserted(15))).await;
            written.unwrap();
            let loss = format!("UPDATE {table} SET _permissions = '[]' WHERE _uid = 'upserted'");
            assert_eq!(sql.raw_mutation(&loss, Default::default()).await.unwrap(), 1);
            assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Mismatch);

            // A counter returns the old timestamp. Using it for the comparison
            // would misclassify corruption at the written version as Changed.
            let (written, snapshot) =
                capture_update(db.increase_document_attribute(&vaults, "v", "ratio", Value::Int(1), None)).await;
            written.unwrap();
            let change = format!("UPDATE {table} SET ratio = 99 WHERE _uid = 'v'");
            sql.raw_mutation(&change, Default::default()).await.unwrap();
            assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Mismatch);

            // The integer response must agree exactly with the writer. Rounding
            // an integer to a double or accepting a nearby fraction would hide loss.
            for (input, stored) in [(42_i64, "42.000000000001"), (9_007_199_254_740_993, "9007199254740992")] {
                let mut patch = Document::default();
                patch.put("ratio", Value::Int(input));
                let (response, snapshot) = capture_update(db.update_document(&vaults, "v", patch)).await;
                assert_eq!(response.unwrap().get("ratio"), Some(&Value::Int(input)));
                let change = format!("UPDATE {table} SET ratio = {stored} WHERE _uid = 'v'");
                sql.raw_mutation(&change, Default::default()).await.unwrap();
                let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
                assert_eq!(verdict, Verdict::Mismatch);
                assert_eq!(detail.unwrap().fields(), &[("attribute", "ratio".into())]);
            }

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
            let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
            assert_eq!(verdict, Verdict::Mismatch);
            let detail = detail.unwrap();
            assert_eq!(detail.fields(), &[("encryption", "secret".into())]);
            assert!(!detail.changed().await.unwrap());

            // Inline permissions still agree with the response. Only the access rows differ.
            let mut patch = Document::default();
            patch.put("$permissions", support::strings(&[r#"read("any")"#]));
            let (result, snapshot) = capture_update(db.update_document(&vaults, "v", patch)).await;
            result.unwrap();
            let loss = format!("DELETE FROM {table}_perms WHERE _document = 'v'");
            assert_eq!(sql.raw_mutation(&loss, Default::default()).await.unwrap(), 1);
            let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
            assert_eq!(verdict, Verdict::Mismatch);
            let detail = detail.unwrap();
            assert_eq!(detail.fields(), &[("grant_rows", "$permissions".into())]);
            // An update records the engine and that it held its row until commit.
            assert_eq!(detail.engine(), "sqlite");
            assert_eq!(detail.row_locked(), Some(true));
            let edit = format!("UPDATE {table} SET text = 'later' WHERE _uid = 'v'");
            assert_eq!(sql.raw_mutation(&edit, Default::default()).await.unwrap(), 1);
            assert!(detail.changed().await.unwrap());
            exercise_drops_and_failure(platform, &seeded, &telemetry).await;
            let output = log.0.lock().unwrap();
            let logs = String::from_utf8_lossy(&output);
            let gone =
                logs.lines().find(|line| line.contains("database create readback") && line.contains("gone")).unwrap();
            assert!(gone.contains("absent"));
            let sequence = gone.split_whitespace().find(|field| field.starts_with("row_sequence=")).unwrap();
            let key = gone.split_once("correlation=\"").unwrap().1.split('"').next().unwrap();
            assert_eq!(key.len(), 32);
            assert!(key.bytes().all(|b| b.is_ascii_hexdigit()));
            for route in ["createRow", "deleteRow"] {
                assert!(logs.lines().any(|line| line.contains("database write receipt")
                    && line.contains(route)
                    && line.contains(key)
                    && line.split_whitespace().any(|field| field == sequence)));
            }
            let missing: Vec<_> = logs
                .lines()
                .filter(|line| line.contains("database create readback") && line.contains("word=\"missing\""))
                .collect();
            assert_eq!(missing.len(), 3);
            assert!(
                missing
                    .iter()
                    .all(|line| line.contains("absent") && line.contains("correlation=") && !line.contains(key))
            );
            for line in logs
                .lines()
                .filter(|line| line.contains("database write receipt") || line.contains("database create readback"))
            {
                assert!(
                    !line.contains("held3")
                        && !line.contains("held4")
                        && !line.contains("held5")
                        && !line.contains("held6")
                );
                assert!(!line.contains(support::OPENSSL_KEY));
            }
            assert_eq!(eligible().len(), expected + 66);
            assert_eq!(points().len(), eligible().len());
        }
    }
    support::remove_databases(test);
}

/// A commit reads one of its rows back after the answer and logs the result once. One that holds
/// only bulk writes counts as skipped, and a rollback counts and logs nothing.
#[utopia_async::test]
async fn a_committed_transaction_reads_one_row_back() {
    support::set_encryption_key();
    let log = ReadbackLog::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    // With a single subscriber, another test's thread could turn a log line off for this one too.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let test = "readback-commit";
    let pools = support::pools(test).await;
    let seeded = support::seed(&pools).await;
    let db = &seeded.db;
    support::transaction_collections(db).await;
    // Change just the stored value after one insert, preserving the version.
    let table = format!("{}_{}", db.namespace(), seeded.books);
    let trigger = format!(
        "CREATE TRIGGER alter_title AFTER INSERT ON {table} WHEN NEW._uid = 'altered'
         BEGIN UPDATE {table} SET title = 'Stored' WHERE _uid = NEW._uid; END"
    );
    db.adapter().raw_query().unwrap().raw_mutation(&trigger, Default::default()).await.unwrap();
    let telemetry = Arc::new(MemoryTelemetry::new());
    let state = support::state_configured(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        support::fake_redis(Default::default()),
        None,
        "cloud",
        Arc::new(DefaultHooks),
        |config| config.create_readback_rate = 1.0,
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
    let points = |name: &str| telemetry.points(Kind::Counter, name).unwrap_or_default().len();
    let collection = seeded.books.rsplit('_').next().unwrap();
    let book = |title: &str| json!({"title": title, "pages": 1});
    let cases = [
        ("created", "commit", vec![("create", "n1", book("New"))], Some(("match", "none"))),
        // The update leaves the row as committed, so it is the write to check.
        (
            "updated",
            "commit",
            vec![("create", "n2", book("New")), ("update", "n2", json!({"pages": 2})), ("delete", "b2", json!({}))],
            Some(("match", "none")),
        ),
        (
            "counted",
            "commit",
            vec![("increment", "b1", json!({"column": "pages", "value": 1}))],
            Some(("match", "none")),
        ),
        ("upserted", "commit", vec![("upsert", "n5", book("New"))], Some(("match", "none"))),
        ("corrupt", "commit", vec![("create", "altered", book("Sent"))], Some(("mismatch", "none"))),
        ("bulk", "commit", vec![("bulkCreate", "", json!([{"$id": "n3", "title": "New"}]))], Some(("skipped", "bulk"))),
        // A bulk write that lists its rows leaves the others to check.
        (
            "beside",
            "commit",
            vec![("create", "n6", book("New")), ("bulkCreate", "", json!([{"$id": "n7", "title": "New"}]))],
            Some(("match", "none")),
        ),
        (
            "over",
            "commit",
            vec![("create", "n8", book("New")), ("bulkUpsert", "", json!([{"$id": "n8", "title": "Newer"}]))],
            Some(("skipped", "bulk")),
        ),
        ("undone", "rollback", vec![("create", "n4", book("New"))], None),
    ];
    let mut checked = 0;
    for (id, finish, operations, outcome) in cases {
        let fields = [
            ("status", Value::from("pending")),
            ("operations", Value::Int(operations.len() as i64)),
            ("type", Value::from("legacy")),
        ];
        let staged = db.create_document("transactions", support::document(id, &[], &fields));
        let staged = db.authorization().skip(staged).await.unwrap();
        let sequence = utopia_database::value::to_text(staged.sequence().unwrap());
        for (n, (action, row, data)) in operations.iter().enumerate() {
            let mut fields = vec![
                ("transactionInternalId", Value::from(sequence.as_str())),
                ("databaseInternalId", Value::from(seeded.legacy.as_str())),
                ("collectionInternalId", Value::from(collection)),
                ("action", Value::from(*action)),
                ("data", Value::from(data.to_string().as_str())),
            ];
            if !row.is_empty() {
                fields.push(("documentId", Value::from(*row)));
            }
            let log = support::document(&format!("{id}-{n}"), &[], &fields);
            db.authorization().skip(db.create_document("transactionLogs", log)).await.unwrap();
        }
        let before = outcome.map(|(word, reason)| count_outcomes(&telemetry, "updateTransaction", word, reason));
        let body = json!({finish: true}).to_string();
        let request = format!(
            "PATCH /v1/tablesdb/transactions/{id} HTTP/1.1\r\nHost: localhost\r\nX-Appwrite-Project: p1\r\nX-Appwrite-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        assert!(answer.starts_with(b"HTTP/1.1 200"), "{id}: {}", String::from_utf8_lossy(&answer));
        if let (Some((word, reason)), Some(before)) = (outcome, before) {
            checked += 1;
            utopia_async::timeout(Duration::from_secs(5), async {
                while count_outcomes(&telemetry, "updateTransaction", word, reason) == before {
                    utopia_async::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap_or_else(|_| {
                let recorded = telemetry.points(Kind::Counter, "databases.creates.readback").unwrap_or_default();
                let recorded: Vec<_> = recorded.iter().map(|p| &p.attributes).collect();
                panic!("{id}: no {word} {reason} in {recorded:?}")
            });
        } else {
            utopia_async::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(points("databases.creates.eligible"), checked, "{id}");
        assert_eq!(points("databases.creates.readback"), checked, "{id}");
        let logs = std::mem::take(&mut *log.0.lock().unwrap());
        let logs = String::from_utf8(logs).unwrap();
        let lines: Vec<_> = logs.lines().filter(|line| line.contains("database transaction committed")).collect();
        let Some((word, reason)) = outcome else {
            assert!(lines.is_empty(), "{id}: {lines:?}");
            continue;
        };
        let [line] = lines[..] else { panic!("{id}: {lines:?}") };
        let expected = format!(
            "route=\"updateTransaction\" project_sequence={} operations={} word=\"{word}\" reason=\"{reason}\"",
            seeded.project,
            operations.len()
        );
        assert!(line.ends_with(&expected), "{id}: {line}");
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    support::remove_databases(test);
}

// A correct foreign key alone cannot prove the nested write was stored.
#[utopia_async::test]
async fn readback_checks_the_child_even_after_the_parent_changes() {
    use utopia_database::database::{Hook, readback::capture_link};
    use utopia_database::hook::relationships::Relationships;
    use utopia_database::{Attribute, Relationship};

    support::set_encryption_key();
    let test = "readback-linked";
    let seeded = support::seed(&support::pools(test).await).await;
    let db = &seeded.db;
    let name = support::column(Attribute::string("name", 128), "string");
    let teams = support::collection_of(db, &seeded.legacy, "legacy", "teams", &[], false, true, vec![name]).await;
    let team = support::relationship_column("team", "teams", "manyToOne", "players", "parent", false);
    let players = support::collection_of(db, &seeded.legacy, "legacy", "players", &[], false, true, vec![team]).await;
    let link = Relationship::many_to_one(&teams).key("team").two_way(false).two_way_key("players");
    db.create_relationship(&players, link).await.unwrap();
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    let sql = db.adapter().raw_query().unwrap();
    for (id, verdict) in [
        ("same", Verdict::Match),
        ("moved", Verdict::Changed),
        ("corrupt", Verdict::Mismatch),
        ("gone", Verdict::Missing),
    ] {
        let child = support::document(id, &[], &[("name", Value::from("New"))]);
        let parent = support::document(id, &[], &[("team", Value::from(child))]);
        let insert = db.with_transaction(|| db.create_documents(&players, vec![parent.clone()], 1, None));
        let (result, snapshot) = capture_link(&players, "team", &teams, capture(insert)).await;
        assert_eq!(result.unwrap(), 1);
        let table = format!("{}_{teams}", db.namespace());
        if verdict == Verdict::Mismatch {
            let edit = format!("UPDATE {table} SET name = 'other' WHERE _uid = 'corrupt'");
            assert_eq!(sql.raw_mutation(&edit, Default::default()).await.unwrap(), 1);
        }
        if matches!(verdict, Verdict::Changed | Verdict::Mismatch) {
            let move_link = format!("UPDATE {}_{players} SET team = 'same' WHERE _uid = '{id}'", db.namespace());
            assert_eq!(sql.raw_mutation(&move_link, Default::default()).await.unwrap(), 1);
        } else if verdict == Verdict::Missing {
            let clear = format!("UPDATE {}_{players} SET team = NULL WHERE _uid = 'gone'", db.namespace());
            sql.raw_mutation(&clear, Default::default()).await.unwrap();
            let delete = format!("DELETE FROM {table} WHERE _uid = 'gone'");
            assert_eq!(sql.raw_mutation(&delete, Default::default()).await.unwrap(), 1);
        }
        let (found, detail) = snapshot.unwrap().diagnose().await.unwrap();
        assert_eq!(found, verdict);
        assert_eq!(detail.map(|detail| detail.is_linked()), (verdict == Verdict::Mismatch).then_some(true));
    }
    // A link by ID writes only the parent. Under nested sampling this
    // must produce a skipped sample even though the linked row exists.
    let parent = support::document("link-only", &[], &[("team", Value::from("same"))]);
    let insert = db.with_transaction(|| db.create_documents(&players, vec![parent.clone()], 1, None));
    let (result, snapshot) = capture_link(&players, "team", &teams, capture(insert)).await;
    assert_eq!(result.unwrap(), 1);
    assert!(snapshot.is_none());

    // Parent and child share an ID. The child must use its own locked
    // image, including when a previously absent ID is created by PATCH.
    for (id, name, verdict) in
        [("same", "Edited", Verdict::Match), ("new", "Created", Verdict::Match), ("new", "Again", Verdict::Mismatch)]
    {
        let mut child = Document::default();
        child.put("$id", Value::from(id)).put("name", Value::from(name));
        let mut patch = Document::default();
        patch.put("team", Value::from(child));
        let update = db.update_document(&players, "same", patch);
        let (result, snapshot) = capture_link(&players, "team", &teams, capture_update(update)).await;
        result.unwrap();
        if verdict == Verdict::Mismatch {
            let edit = format!("UPDATE {}_{teams} SET name = 'other' WHERE _uid = 'new'", db.namespace());
            assert_eq!(sql.raw_mutation(&edit, Default::default()).await.unwrap(), 1);
        }
        assert_eq!(snapshot.unwrap().verify().await.unwrap(), verdict);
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
        ("dates", Verdict::Mismatch),
        ("later", Verdict::Changed),
        ("gone", Verdict::Missing),
    ] {
        let mut item = support::document(id, &["any"], &[("title", Value::from("Title"))]);
        // Keep the array stable across the same-version updates so these
        // cases isolate changes to permissions and title.
        if matches!(id, "grants" | "field") {
            item.put("tags", support::strings(&["novel"]));
        }
        let mut collect = |_: (Document, Option<Document>)| Ok(());
        let (result, snapshot) = capture(db.create_documents(table, vec![item], 1, Some(&mut collect))).await;
        result.unwrap();
        let original = db.get_document(table, id, vec![], false).await.unwrap();
        match verdict {
            Verdict::DriftPreserved | Verdict::SameDate => unreachable!("insert snapshots have no locked pre-image"),
            Verdict::Match => {}
            Verdict::Mismatch if id == "dates" => {
                let edit = format!(
                    "UPDATE {}_{table} SET _createdAt = '2001-01-01 00:00:00', _updatedAt = '2002-01-01 00:00:00' WHERE _uid = 'dates'",
                    db.namespace()
                );
                let sql = db.adapter().raw_query().unwrap();
                assert_eq!(sql.raw_mutation(&edit, Default::default()).await.unwrap(), 1);
            }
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
        let (actual, detail) = snapshot.unwrap().diagnose().await.unwrap();
        assert_eq!(actual, verdict);
        match id {
            "dates" => {
                assert_eq!(
                    detail.unwrap().fields(),
                    &[("timestamp", "$updatedAt".into()), ("timestamp", "$createdAt".into())]
                );
            }
            "grants" => {
                let detail = detail.unwrap();
                assert_eq!(detail.fields(), &[("permissions", "$permissions".into())]);
                assert!(!detail.changed().await.unwrap());
            }
            "field" => {
                let detail = detail.unwrap();
                assert_eq!(detail.fields(), &[("attribute", "title".into())]);
                db.delete_document(table, id).await.unwrap();
                assert!(detail.changed().await.unwrap());
            }
            _ => assert!(detail.is_none()),
        }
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

// Hold 64 committed responses before transport. Flush 44 together through
// one reader, drop 14, exhaust the wait budget once and fail the final read.
async fn exercise_drops_and_failure(platform: Platform, seeded: &support::Seeded, telemetry: &MemoryTelemetry) {
    use utopia_http::{Request, Response};
    let readers = platform.state().readback_readers.clone();
    assert_eq!(readers.available_permits(), 1);
    let mut service = platform.into_service();
    let key = support::key(&["rows.write"]);
    // Replace the row before get_sequences can fetch its ID. SQLite restores
    // last_insert_rowid to the outer INSERT when the trigger returns.
    let table = format!("{}_{}", seeded.db.namespace(), seeded.people);
    let (tenant, value) = if seeded.db.shared_tables() { (", _tenant", ", NEW._tenant") } else { ("", "") };
    let trigger = format!(
        "CREATE TRIGGER reuse_before_capture AFTER INSERT ON {table} WHEN NEW._uid = 'held6' AND NEW.name = 'Held'
         BEGIN
           DELETE FROM {table} WHERE _id = NEW._id;
           INSERT INTO {table} (_id, _uid, _createdAt, _updatedAt, _permissions, name{tenant})
           VALUES (NEW._id + 10000, NEW._uid, NEW._createdAt, NEW._updatedAt, NEW._permissions, 'Replacement'{value});
         END"
    );
    seeded.db.adapter().raw_query().unwrap().raw_mutation(&trigger, Default::default()).await.unwrap();
    let mut held = Vec::new();
    for i in (1..=65).chain([65]) {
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
        if held.len() == 65 {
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
    // Hold the committed POST responses while independent DELETE requests run.
    // The writer sees Missing in all four cases. Only the first DELETE has a
    // confirmed receipt for the original sequence.
    let witnessed = held.remove(2);
    let unobserved = held.remove(2);
    let reused = held.remove(2);
    let early_reuse = held.remove(2);
    assert!(seeded.db.delete_document(&seeded.people, "held4").await.unwrap());
    assert!(seeded.db.delete_document(&seeded.people, "held5").await.unwrap());
    let replacement = support::document("held5", &[], &[("name", Value::from("Replacement"))]);
    seeded.db.create_document(&seeded.people, replacement).await.unwrap();
    for id in ["held3", "held5", "held6"] {
        let request = Request::new(
            "DELETE",
            &format!("/v1/tablesdb/tables/tables/people/rows/{id}"),
            [("host", "localhost"), ("x-appwrite-project", "p1"), ("x-appwrite-key", key.as_str())],
            Default::default(),
        );
        std::future::poll_fn(|cx| service.poll_ready(cx)).await.unwrap();
        assert_eq!(service.call(request).await.unwrap().status().as_u16(), 204);
    }

    let failure = held.remove(0);
    let delayed = held.remove(0);
    let burst = Arc::new(std::sync::Mutex::new(held.drain(..44).collect::<Vec<_>>()));
    drop(held);
    assert_eq!(count("skipped", "send"), 14);

    #[derive(Clone)]
    struct Held(Arc<std::sync::Mutex<Vec<Response>>>);
    impl Service<Request> for Held {
        type Response = Response;
        type Error = std::convert::Infallible;
        type Future = std::future::Ready<Result<Response, Self::Error>>;
        fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
            std::task::Poll::Ready(Ok(()))
        }
        fn call(&mut self, _: Request) -> Self::Future {
            std::future::ready(Ok(self.0.lock().unwrap().pop().unwrap()))
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server =
        utopia_async::spawn(utopia_http::serve_listener(listener, Held(burst.clone()), Default::default(), async {
            let _ = stopped.await;
        }));
    let flush = || async {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        assert!(answer.starts_with(b"HTTP/1.1 201"));
    };
    let before = count("match", "none");
    let busy = readers.acquire().await.unwrap();
    futures_util::future::join_all((0..44).map(|_| flush())).await;
    assert_eq!(count("match", "none"), before);
    drop(busy);
    utopia_async::timeout(Duration::from_secs(5), async {
        while count("match", "none") < before + 44 {
            utopia_async::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(count("skipped", "capacity"), 1);
    for (response, word, expected) in
        [(witnessed, "gone", 1), (unobserved, "missing", 1), (reused, "missing", 2), (early_reuse, "missing", 3)]
    {
        burst.lock().unwrap().push(response);
        flush().await;
        utopia_async::timeout(Duration::from_secs(5), async {
            while count(word, "none") < expected {
                utopia_async::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }
    assert_eq!(count("missing", "none"), 3);
    assert_eq!(count("gone", "none"), 1);
    let busy = readers.acquire().await.unwrap();
    burst.lock().unwrap().push(delayed);
    flush().await;
    utopia_async::timeout(Duration::from_secs(2), async {
        while count("skipped", "capacity") < 2 {
            utopia_async::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    drop(busy);
    seeded.db.delete_collection(&seeded.people).await.unwrap();
    burst.lock().unwrap().push(failure);
    flush().await;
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

#[utopia_async::test]
async fn locked_patch_then_delete_is_changed() {
    let test = "readback-patch-delete";
    let seeded = support::seed(&support::pools(test).await).await;
    let db = &seeded.db;
    let mut item = support::document("doomed", &["any"], &[("title", Value::from("Title"))]);
    item.put("tags", support::strings(&["novel"]));
    db.create_document(&seeded.books, item).await.unwrap();
    let mut patch = Document::default();
    patch.put("title", Value::from("Edited"));
    let (response, snapshot) = capture_update(db.update_document(&seeded.books, "doomed", patch)).await;
    response.unwrap();
    // The row lock was held through commit, so a missing row means a later delete.
    db.delete_document(&seeded.books, "doomed").await.unwrap();
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    assert_eq!(verdict, Verdict::Changed);
    assert!(detail.is_none());
    support::remove_databases(test);
}

/// An update whose date the caller sent has its own verdict when a later one sends the same date.
#[utopia_async::test]
async fn an_update_knows_whether_its_date_was_sent() {
    const SENT: &str = "2026-01-01T00:00:00.000+00:00";
    let test = "readback-date-sent";
    let seeded = support::seed(&support::pools(test).await).await;
    let db = &seeded.db;
    let change = |title: &str, date: Option<&str>| {
        let mut patch = Document::default();
        patch.put("title", Value::from(title));
        if let Some(date) = date {
            patch.put("$updatedAt", Value::from(date));
        }
        db.with_preserve_dates(true, db.update_document(&seeded.books, "dated", patch))
    };
    let mut item = support::document("dated", &["any"], &[("title", Value::from("Title"))]);
    item.put("tags", support::strings(&["novel"]));
    db.create_document(&seeded.books, item).await.unwrap();

    let (first, snapshot) = capture_update(change("First", Some(SENT))).await;
    first.unwrap();
    change("Second", Some(SENT)).await.unwrap();
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    assert_eq!((verdict, detail.unwrap().date_sent()), (Verdict::SameDate, Some(true)));

    // A stored value from before the update stays a mismatch.
    let (third, snapshot) = capture_update(change("Third", Some(SENT))).await;
    third.unwrap();
    change("Second", Some(SENT)).await.unwrap();
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    assert_eq!((verdict, detail.unwrap().date_sent()), (Verdict::Mismatch, Some(true)));

    // So does an attribute the request did not hold.
    let (untouched, snapshot) = capture_update(change("Untouched", Some(SENT))).await;
    untouched.unwrap();
    let mut patch = Document::default();
    patch.put("title", Value::from("Tagged"));
    patch.put("tags", support::strings(&["other"]));
    patch.put("$updatedAt", Value::from(SENT));
    db.with_preserve_dates(true, db.update_document(&seeded.books, "dated", patch)).await.unwrap();
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    let detail = detail.unwrap();
    assert_eq!((verdict, detail.date_sent()), (Verdict::Mismatch, Some(true)));
    assert_eq!(detail.fields().len(), 2);

    // So does any other value without a sent date.
    let (fourth, snapshot) = capture_update(change("Fourth", None)).await;
    let date = fourth.unwrap().updated_at().unwrap().to_owned();
    change("Fifth", Some(&date)).await.unwrap();
    let (verdict, detail) = snapshot.unwrap().diagnose().await.unwrap();
    assert_eq!((verdict, detail.unwrap().date_sent()), (Verdict::Mismatch, Some(false)));

    let (last, snapshot) = capture_update(change("Last", Some(SENT))).await;
    last.unwrap();
    assert_eq!(snapshot.unwrap().verify().await.unwrap(), Verdict::Match);
    support::remove_databases(test);
}
