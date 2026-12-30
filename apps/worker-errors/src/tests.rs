//! Batches flushed against a project database in memory and a ClickHouse that answers as told.
//! The queue tests need JetStream: `NATS_URL=nats://localhost:4222 cargo test -- --include-ignored`.

use std::sync::Mutex;
use std::time::Instant;

use appwrite_errors::event::{Breadcrumb, Client, Event, Exception, Frame, Project, Stacktrace};
use async_nats::jetstream::{self, Context, consumer};
use serde_json::{Value as Json, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use utopia_cache::Memory as MemoryCache;
use utopia_config::{Config as _, Environment};
use utopia_database::adapter::memory::Memory;
use utopia_database::value::{Value, to_text};
use utopia_database::{Collection, Document, PermissionType, Query};
use utopia_queue::Provision;

use super::*;
use crate::db::build_database;
use crate::releases::Release;

/// The project database of `p1`, or none once it is deleted.
struct Projects(Option<Database>);

impl Store for Projects {
    async fn database(&self, project: &event::Project) -> Result<Option<Database>, String> {
        Ok(self.0.clone().filter(|_| project.id == "p1"))
    }
}

/// The configuration of an install that sets only the required ClickHouse DSN.
fn config() -> Config {
    let dsn = "http://appwrite:secret@clickhouse:8123/appwrite";
    Config::load(&[&Environment::from_iter([("_APP_CONNECTIONS_DB_USAGE", dsn)])]).unwrap()
}

/// Maps read from a folder of this process, on the local device.
fn maps(config: &Config) -> Maps {
    Maps::new(config.storage.clone(), &artifacts().to_string_lossy())
}

fn artifacts() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-worker-errors-{}", std::process::id()))
}

/// A project database with the collections `projects.json` defines for Errors.
async fn database() -> Database {
    let path = format!("{}/../../app/config/collections/projects.json", env!("CARGO_MANIFEST_DIR"));
    let projects: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
    let db = build_database(Arc::new(Memory::new()), cache, "appwrite", "_1", None).unwrap();
    db.create(None).await.unwrap();
    for id in ["deployments", "errorIssues", "errorReleases", "errorArtifacts"] {
        let definition = &projects[id];
        let definition =
            json!({"$id": id, "name": id, "attributes": definition["attributes"], "indexes": definition["indexes"]});
        let Value::Array(fields) =
            php_std::json::decode_ext(definition.to_string().as_bytes(), Some(true), 512, php_std::json::Flags::NONE)
                .unwrap()
        else {
            unreachable!()
        };
        db.create_collection(Collection::from_array(fields).unwrap()).await.unwrap();
    }
    db
}

fn message(id: &str, value: &str, release: &str) -> Message {
    let exception = Exception { kind: "TypeError".into(), value: value.into(), ..Exception::default() };
    Message {
        project: Project { id: "p1".into(), sequence: "1".into() },
        event: Event {
            event_id: format!("{id:0>32}"),
            timestamp: "2026-12-29 10:00:00.000".into(),
            release: release.into(),
            environment: "production".into(),
            exception: vec![exception],
            ..Event::default()
        },
        received_at: "2026-12-29 10:00:01.000".into(),
        client: Client { ip_hash: "ab".into(), user_agent: "Mozilla/5.0".into(), country: "DE".into() },
    }
}

fn held(message: Message) -> Held {
    let fingerprint = fingerprint::resolve(&message.event);
    Held::Event(Box::new((message, fingerprint)))
}

async fn flush<S: Store>(state: &State<'_, S>, held: Vec<Held>) -> Flushed {
    Events { state, held, bytes: 0, attempt: 1 }.flush().await
}

async fn rows(db: &Database, collection: &str) -> Vec<Document> {
    db.find(collection, vec![Query::limit(100)], PermissionType::Read).await.unwrap()
}

fn text(document: &Document, key: &str) -> String {
    document.get(key).map(to_text).unwrap_or_default()
}

/// A ClickHouse that answers each request with the next of `answers`, a status and a body. Each
/// request is recorded as its target and body.
async fn clickhouse(answers: &[(u16, &str)]) -> (ClickHouse, Arc<Mutex<Vec<(String, String)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let answers: Vec<(u16, String)> = answers.iter().map(|(status, body)| (*status, (*body).to_owned())).collect();
    let seen = requests.clone();
    tokio::spawn(async move {
        for (status, answer) in answers {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            let body = loop {
                let read = socket.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&request).into_owned();
                let Some(end) = text.find("\r\n\r\n") else {
                    continue;
                };
                let length: usize = text[..end]
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())
                    })
                    .unwrap_or(0);
                if text.len() >= end + 4 + length {
                    let target = text.split(' ').nth(1).unwrap_or_default().to_string();
                    break (target, text[end + 4..end + 4 + length].to_string());
                }
            };
            seen.lock().unwrap().push(body);
            let response =
                format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len());
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    let dsn = format!("http://appwrite:secret@127.0.0.1:{port}/appwrite");
    (ClickHouse::from_dsn(&dsn).unwrap(), requests)
}

fn event_ids(body: &str) -> Vec<String> {
    body.lines()
        .map(|line| serde_json::from_str::<Json>(line).unwrap()["eventId"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn events_of_one_fingerprint_are_one_issue_written_in_one_insert() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let counts = r#"{"issueId":"ID","events":"2","users":"1","lastSeen":"2026-12-29 10:00:00.000"}"#;
    let (clickhouse, requests) = clickhouse(&[(200, ""), (200, ""), (200, counts)]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };

    let batch = vec![held(message("1", "User 1 not found", "1.0.0")), held(message("2", "User 2 not found", "1.0.0"))];
    assert_eq!(flush(&state, batch).await, Ok(Vec::new()));

    let issues = rows(&db, "errorIssues").await;
    assert_eq!(issues.len(), 1);
    let issue = &issues[0];
    assert_eq!(text(issue, "title"), "TypeError: User 1 not found");
    assert_eq!(text(issue, "status"), "unresolved");
    assert_eq!(text(issue, "firstRelease"), "1.0.0");
    let releases = rows(&db, "errorReleases").await;
    assert_eq!((releases.len(), text(&releases[0], "environment")), (1, "production".to_owned()));

    let requests = requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 3, "a look for stored events, one insert, then one read of the counts");
    assert!(requests[0].1.contains("eventId IN"), "{}", requests[0].1);
    assert!(requests[1].0.contains("errors_events"), "{}", requests[1].0);
    let rows: Vec<Json> = requests[1].1.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(event_ids(&requests[1].1), [format!("{:0>32}", 1), format!("{:0>32}", 2)]);
    for row in &rows {
        assert_eq!((&row["projectId"], &row["issueId"]), (&json!("1"), &json!(issue.id())));
        assert_eq!((&row["retentionDays"], &row["groupingVersion"]), (&json!(30), &json!("2026-12")));
        assert_eq!((&row["ip"], &row["country"], &row["handled"]), (&json!("ab"), &json!("DE"), &json!(1)));
    }
    assert!(requests[2].1.contains("errors_issue_hourly"), "{}", requests[2].1);
}

/// An event that threw in `frames`, each `(url, function, line, column)`.
fn thrown(id: &str, frames: &[(&str, &str, u32, u32)]) -> Message {
    let mut message = message(id, "Cannot read properties of undefined (reading 'toFixed')", "web@1.0.0");
    let frames = frames.iter().map(|(url, function, line, column)| Frame {
        abs_path: (*url).into(),
        function: (*function).into(),
        lineno: Some(*line),
        colno: Some(*column),
        ..Frame::default()
    });
    message.event.exception[0].stacktrace = Some(Stacktrace { frames: frames.collect() });
    message
}

#[tokio::test]
async fn a_minified_event_is_mapped_and_grouped_with_one_already_mapped() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let map = include_bytes!("../../../crates/appwrite/errors/tests/fixtures/sourcemaps/vite/main-vRHGFB4m.js.map");
    let folder = artifacts().join("app-p1/r1");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("f1"), map).unwrap();
    let release = [("version", "web@1.0.0"), ("environment", "production"), ("status", "active"), ("search", "")];
    let release = Document::from_pairs([("$id", "r1".into())].into_iter().chain(release.map(|(k, v)| (k, v.into()))));
    db.create_document("errorReleases", release.unwrap()).await.unwrap();
    let artifact = [
        ("$id", "a1"),
        ("releaseId", "r1"),
        ("type", "sourcemap"),
        ("name", "~/assets/main-vRHGFB4m.js.map"),
        ("fileId", "f1"),
        ("checksum", "c1"),
    ];
    db.create_document("errorArtifacts", Document::from_pairs(artifact.map(|(k, v)| (k, v.into()))).unwrap())
        .await
        .unwrap();
    let counts = r#"{"issueId":"ID","events":"2","users":"1","lastSeen":"2026-12-29 10:00:00.000"}"#;
    let (clickhouse, requests) = clickhouse(&[(200, ""), (200, ""), (200, counts)]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };
    let url = "https://shop.example.com/assets/main-vRHGFB4m.js";
    let dev = "http://localhost:5173";
    let minified = thrown("1", &[(url, "", 2, 66), (url, "globalThis.renderCart", 1, 132), (url, "e", 1, 29)]);
    let mapped = thrown(
        "2",
        &[
            (&format!("{dev}/src/main.js"), "", 14, 19),
            (&format!("{dev}/src/main.js"), "globalThis.renderCart", 6, 16),
            (&format!("{dev}/src/util/format.js"), "formatPrice", 2, 29),
        ],
    );

    assert_eq!(flush(&state, vec![held(minified), held(mapped)]).await, Ok(Vec::new()));

    assert_eq!(rows(&db, "errorIssues").await.len(), 1);
    let requests = requests.lock().unwrap().clone();
    let row: Json = serde_json::from_str(requests[1].1.lines().next().unwrap()).unwrap();
    let exception: Json = serde_json::from_str(row["exception"].as_str().unwrap()).unwrap();
    let innermost = &exception[0]["stacktrace"]["frames"][2];
    assert_eq!((&innermost["filename"], &innermost["lineno"]), (&json!("src/util/format.js"), &json!(2)));
    assert_eq!(innermost["function"], "formatPrice");
    assert_eq!(exception[0]["raw_stacktrace"]["frames"][2]["abs_path"], url);
}

#[tokio::test]
async fn an_event_no_map_covers_passes_through() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let counts = r#"{"issueId":"ID","events":"1","users":"1","lastSeen":"2026-12-29 10:00:00.000"}"#;
    let (clickhouse, requests) = clickhouse(&[(200, ""), (200, ""), (200, counts)]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };
    let url = "https://shop.example.com/assets/other-1a2b3c4d.js";

    assert_eq!(flush(&state, vec![held(thrown("1", &[(url, "e", 1, 29)]))]).await, Ok(Vec::new()));

    let requests = requests.lock().unwrap().clone();
    let row: Json = serde_json::from_str(requests[1].1.lines().next().unwrap()).unwrap();
    let exception: Json = serde_json::from_str(row["exception"].as_str().unwrap()).unwrap();
    assert_eq!(exception[0]["stacktrace"]["frames"][0]["abs_path"], url);
    assert!(exception[0].get("raw_stacktrace").is_none());
}

#[tokio::test]
async fn the_issue_takes_its_counts_from_the_rollup_at_most_once_a_minute() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let (probe, _) = clickhouse(&[(200, "")]).await;
    let state = State {
        config: &config,
        clickhouse: &probe,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };
    let issue = state
        .issues
        .resolve(
            &db,
            &message("1", "boom", ""),
            &fingerprint::resolve(&message("1", "boom", "").event),
            &Release::default(),
        )
        .await
        .unwrap();

    let counts = format!(r#"{{"issueId":"{issue}","events":"7","users":3,"lastSeen":"2026-12-29 11:00:00.000"}}"#);
    let (clickhouse, requests) = clickhouse(&[(200, ""), (200, ""), (200, &counts), (200, ""), (200, "")]).await;
    let state = State { clickhouse: &clickhouse, ..state };
    assert_eq!(flush(&state, vec![held(message("1", "boom", ""))]).await, Ok(Vec::new()));
    let row = db.get_document("errorIssues", &issue, Vec::new(), false).await.unwrap();
    assert_eq!((text(&row, "count"), text(&row, "userCount")), ("7".into(), "3".into()));
    assert!(text(&row, "lastSeen").starts_with("2026-12-29T11:00:00"), "{}", text(&row, "lastSeen"));

    assert_eq!(flush(&state, vec![held(message("2", "boom", ""))]).await, Ok(Vec::new()));
    assert_eq!(requests.lock().unwrap().len(), 5, "the second batch reads no counts");
}

#[tokio::test]
async fn a_newer_build_reopens_a_resolved_issue_and_an_older_one_does_not() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let (clickhouse, _) = clickhouse(&[(200, ""); 7]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };
    for (version, ordinal) in [("1.0", 100_i64), ("2.0", 200), ("3.0", 300)] {
        let release = Document::from_pairs([
            ("$id", version.replace('.', "-").as_str().into()),
            ("version", version.into()),
            ("environment", "production".into()),
            ("ordinal", ordinal.into()),
        ])
        .unwrap();
        db.create_document("errorReleases", release).await.unwrap();
    }
    assert_eq!(flush(&state, vec![held(message("1", "boom", "2.0"))]).await, Ok(Vec::new()));
    let issue = rows(&db, "errorIssues").await.remove(0);
    let resolve = Document::from_pairs([("status", "resolved".into()), ("resolvedInRelease", "2.0".into())]).unwrap();
    db.update_document("errorIssues", issue.id(), resolve.clone()).await.unwrap();

    assert_eq!(flush(&state, vec![held(message("2", "boom", "1.0"))]).await, Ok(Vec::new()));
    let row = db.get_document("errorIssues", issue.id(), Vec::new(), false).await.unwrap();
    assert_eq!(text(&row, "status"), "resolved", "an event from an older build is only counted");

    assert_eq!(flush(&state, vec![held(message("3", "boom", "3.0"))]).await, Ok(Vec::new()));
    let row = db.get_document("errorIssues", issue.id(), Vec::new(), false).await.unwrap();
    assert_eq!((text(&row, "status"), text(&row, "substatus")), ("unresolved".into(), "regressed".into()));
    assert_eq!(text(&row, "lastRelease"), "3.0");
}

#[tokio::test]
async fn a_refused_row_fails_only_its_message() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    // The look for stored events, the batch, then each message on its own, then the counts of the stored one.
    let (clickhouse, requests) = clickhouse(&[(200, ""), (400, ""), (200, ""), (400, ""), (200, "")]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };

    let batch = vec![held(message("1", "one", "")), held(message("2", "two", ""))];
    assert_eq!(flush(&state, batch).await, Ok(vec![(1, utopia_queue::Failure::Permanent)]));

    let requests = requests.lock().unwrap().clone();
    let inserts: Vec<Vec<String>> = requests[1..4].iter().map(|(_, body)| event_ids(body)).collect();
    assert_eq!(
        inserts,
        [vec![format!("{:0>32}", 1), format!("{:0>32}", 2)], vec![format!("{:0>32}", 1)], vec![format!("{:0>32}", 2)]]
    );
    assert_eq!(requests.len(), 5);
}

#[tokio::test]
async fn a_failed_insert_is_retried_and_its_retry_makes_no_second_issue() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let (clickhouse, requests) = clickhouse(&[(200, ""), (500, ""), (200, ""), (200, ""), (200, "")]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };

    let failed = flush(&state, vec![held(message("1", "boom", "1.0")), Held::Noise]).await;
    assert_eq!(failed, Ok(vec![(0, utopia_queue::Failure::Retry)]), "noise is acknowledged");
    assert_eq!(requests.lock().unwrap().len(), 2, "no counts are read for an event not stored");

    // A restarted worker starts with nothing cached.
    let state = State { issues: Issues::default(), releases: Releases::default(), ..state };
    assert_eq!(flush(&state, vec![held(message("1", "boom", "1.0"))]).await, Ok(Vec::new()));
    assert_eq!(rows(&db, "errorIssues").await.len(), 1);
    assert_eq!(rows(&db, "errorReleases").await.len(), 1);
}

#[tokio::test]
async fn a_failed_issue_update_is_retried_and_its_retry_writes_no_second_row() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let (probe, _) = clickhouse(&[(200, "")]).await;
    let state = State {
        config: &config,
        clickhouse: &probe,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };
    let issue = state
        .issues
        .resolve(
            &db,
            &message("1", "boom", ""),
            &fingerprint::resolve(&message("1", "boom", "").event),
            &Release::default(),
        )
        .await
        .unwrap();
    let stored = format!(r#"{{"eventId":"{:0>32}"}}"#, 1);
    let counts = format!(r#"{{"issueId":"{issue}","events":"1","users":1,"lastSeen":"2026-12-29 11:00:00.000"}}"#);
    let (clickhouse, requests) = clickhouse(&[(200, ""), (200, ""), (500, ""), (200, &stored), (200, &counts)]).await;
    let state = State { clickhouse: &clickhouse, ..state };

    let failed = flush(&state, vec![held(message("1", "boom", ""))]).await;
    assert_eq!(failed, Ok(vec![(0, utopia_queue::Failure::Retry)]), "the counts could not be read");

    assert_eq!(flush(&state, vec![held(message("1", "boom", ""))]).await, Ok(Vec::new()));
    assert_eq!(
        requests.lock().unwrap().len(),
        5,
        "the retry looks for stored events and reads the counts, nothing more"
    );
    let row = db.get_document("errorIssues", &issue, Vec::new(), false).await.unwrap();
    assert_eq!(text(&row, "count"), "1");
}

#[tokio::test]
async fn an_event_already_stored_or_repeated_is_written_once() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let stored = format!(r#"{{"eventId":"{:0>32}"}}"#, 1);
    let (clickhouse, requests) = clickhouse(&[(200, &stored), (200, ""), (200, "")]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };

    let batch = vec![held(message("1", "boom", "")), held(message("2", "boom", "")), held(message("2", "boom", ""))];
    assert_eq!(flush(&state, batch).await, Ok(Vec::new()));

    let requests = requests.lock().unwrap().clone();
    assert_eq!(event_ids(&requests[1].1), [format!("{:0>32}", 2)]);
}

#[tokio::test]
async fn breadcrumb_times_are_stored_as_sent_either_iso_or_seconds() {
    let config = config();
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    let (clickhouse, requests) = clickhouse(&[(200, ""); 3]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };
    let mut sent = message("1", "boom", "");
    sent.event.breadcrumbs = vec![
        Breadcrumb { timestamp: json!("2026-12-29T10:00:00.000Z"), ..Breadcrumb::default() },
        Breadcrumb { timestamp: json!(1_798_538_400.25), ..Breadcrumb::default() },
    ];

    assert_eq!(flush(&state, vec![held(sent)]).await, Ok(Vec::new()));

    let requests = requests.lock().unwrap().clone();
    let row: Json = serde_json::from_str(requests[1].1.trim()).unwrap();
    let breadcrumbs: Json = serde_json::from_str(row["breadcrumbs"].as_str().unwrap()).unwrap();
    assert_eq!(breadcrumbs[0]["timestamp"], json!("2026-12-29T10:00:00.000Z"));
    assert_eq!(breadcrumbs[1]["timestamp"], json!(1_798_538_400.25));
}

#[tokio::test]
async fn events_of_a_deleted_project_are_dropped() {
    let config = config();
    let projects = Projects(None);
    let (clickhouse, requests) = clickhouse(&[]).await;
    let state = State {
        config: &config,
        clickhouse: &clickhouse,
        store: &projects,
        issues: Issues::default(),
        releases: Releases::default(),
        maps: maps(&config),
    };

    assert_eq!(flush(&state, vec![held(message("1", "boom", ""))]).await, Ok(Vec::new()));
    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_function_release_is_its_deployment() {
    let db = database().await;
    let deployment = Document::from_pairs([
        ("$id", "d1".into()),
        ("resourceType", "functions".into()),
        ("providerBranch", "main".into()),
        ("providerCommitHash", "abc123".into()),
        ("type", "vcs".into()),
    ])
    .unwrap();
    db.create_document("deployments", deployment).await.unwrap();
    let releases = Releases::default();
    let mut event = message("1", "boom", "d1").event;
    event.environment.clear();
    event.resource_type = "function".into();

    let release = releases.resolve(&db, "1", &event).await.unwrap();

    assert_eq!(release, Release { version: "d1".into(), environment: "main".into(), deployment_id: "d1".into() });
    let row = rows(&db, "errorReleases").await.remove(0);
    assert_eq!((text(&row, "commit"), text(&row, "deploymentId")), ("abc123".into(), "d1".into()));
    let row = insert::row(
        &Message { event, ..message("1", "boom", "d1") },
        "i1",
        &fingerprint::resolve(&Event::default()),
        &release,
        30,
    );
    assert_eq!((&row["deploymentId"], &row["environment"]), (&json!("d1"), &json!("main")));
}

/// Messages still to deliver or awaiting an acknowledgement, and those dead-lettered.
async fn left(js: &Context, queue: &str) -> (u64, u64) {
    let stream = format!("Q_{}", queue.to_uppercase());
    let mut worker: consumer::PullConsumer = js.get_consumer_from_stream("worker", &stream).await.unwrap();
    let info = worker.info().await.unwrap();
    let dead = js.get_stream(format!("{stream}_DEAD")).await.unwrap().cached_info().state.messages;
    (info.num_pending + info.num_ack_pending as u64, dead)
}

/// A fresh queue, provisioned by its worker, whose retries come back after `ack_wait`.
async fn queue(name: &str, ack_wait: Duration) -> (Context, String, Worker) {
    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").unwrap()).await.unwrap());
    let queue = format!("test-errors-{name}-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    let provision = Provision { ack_wait, max_deliver: 3, backoff: Some(vec![ack_wait]), ..Default::default() };
    let worker = Worker::join(js.clone(), &queue, &provision).await.unwrap();
    (js, queue, worker)
}

async fn remove(js: &Context, queue: &str) {
    let stream = format!("Q_{}", queue.to_uppercase());
    js.delete_stream(&stream).await.unwrap();
    js.delete_stream(format!("{stream}_DEAD")).await.unwrap();
}

/// Publishes `payload` in the envelope `Broker\Nats` writes.
async fn publish(js: &Context, queue: &str, payload: Json) {
    let message = json!({"pid": "1", "queue": queue, "timestamp": 0, "payload": payload});
    js.publish(format!("q.{queue}.normal"), message.to_string().into()).await.unwrap().await.unwrap();
}

/// Until `done` holds, checking every 20 ms, for at most 10 s.
async fn until(done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// An insert ClickHouse fails leaves the event on the queue and the retry stores and acknowledges
/// it; a message without an event is dead-lettered and noise acknowledged, neither inserted.
#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_failed_insert_is_retried_not_acknowledged() {
    let (js, queue, worker) = queue("retried", Duration::from_secs(1)).await;
    let db = database().await;
    let projects = Projects(Some(db.clone()));
    publish(&js, &queue, serde_json::to_value(message("1", "boom", "")).unwrap()).await;
    publish(&js, &queue, json!({"project": {"$id": "p1"}})).await;
    let mut bot = message("2", "boom", "");
    bot.client.user_agent = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)".into();
    publish(&js, &queue, serde_json::to_value(bot).unwrap()).await;
    // Each attempt looks for stored events first: the failed insert, its retry, and the counts after it.
    let (clickhouse, requests) = clickhouse(&[(200, ""), (500, ""), (200, ""), (200, ""), (200, "")]).await;
    let config = config();

    run(&config, &clickhouse, &projects, &worker, until(|| requests.lock().unwrap().len() == 5)).await;

    assert_eq!(left(&js, &queue).await, (0, 1), "the stored event is acknowledged, the empty message dead");
    let requests = requests.lock().unwrap().clone();
    assert_eq!(event_ids(&requests[1].1), event_ids(&requests[3].1), "the retry writes the same row");
    assert_eq!(event_ids(&requests[3].1), [format!("{:0>32}", 1)]);
    assert_eq!(rows(&db, "errorIssues").await.len(), 1);
    remove(&js, &queue).await;
}

/// When ClickHouse refuses a batch's rows, each message is written on its own: the one that holds
/// the bad row is dead-lettered, and the other is stored and acknowledged.
#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_refused_row_dead_letters_only_its_message() {
    let (js, queue, worker) = queue("split", Duration::from_secs(30)).await;
    let projects = Projects(Some(database().await));
    publish(&js, &queue, serde_json::to_value(message("1", "one", "")).unwrap()).await;
    publish(&js, &queue, serde_json::to_value(message("2", "two", "")).unwrap()).await;
    let (clickhouse, requests) = clickhouse(&[(200, ""), (400, ""), (200, ""), (400, ""), (200, "")]).await;

    run(&config(), &clickhouse, &projects, &worker, until(|| requests.lock().unwrap().len() == 5)).await;

    assert_eq!(left(&js, &queue).await, (0, 1), "only the second is dead-lettered");
    remove(&js, &queue).await;
}
