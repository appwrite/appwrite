//! Error reporting (`appwrite_core::span`) end to end, against a local Sentry: a request that
//! fails with a server error sends one event, tagged with its region and project, and with
//! `shadow` in shadow mode; a client error sends none; nothing of the request's credentials,
//! query string or body is in the event; and a Sentry that never answers costs a request nothing.
//!
//! The exporters are the process's, so one test runs every case in turn.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BoxFuture, Context, Hooks, Platform, State};
use appwrite_core::shadow::Shadow;
use appwrite_core::{Error, Result};
use appwrite_logging::Logging;
use bytes::Bytes;
use serde_json::Value as Json;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Document, Value};
use utopia_span::{Exporter, Span};

const KEY: &str = "standard_0123456789abcdef";
const COOKIE: &str = "a_session_active=c2Vzc2lvbi1zZWNyZXQ";
const QUERY_SECRET: &str = "query-secret-value";
const BODY_SECRET: &str = "body-password-value";
const SENTRY_KEY: &str = "public-sentry-key";

/// What a replay's body holds, as a stored row would.
const MARKER: &str = "stored-row-marker-value";
const SHADOW_KEY: &str = "shadow-key";
const REPLAY: [(&str, &str); 5] = [
    ("x-appwrite-key", KEY),
    ("x-appwrite-shadow", "1"),
    ("x-appwrite-shadow-key", SHADOW_KEY),
    ("content-type", "application/vnd.appwrite.shadow+json"),
    ("x-test-fail", "body"),
];

/// What was logged while it was the subscriber's writer.
#[derive(Clone, Default)]
struct Captured(Arc<std::sync::Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

/// Fails a request that asks for it with a server error, once CE authenticated it; asked for
/// `body`, with an error whose message quotes the request's body; asked for `panic`, by
/// panicking.
struct Failing;

impl Hooks for Failing {
    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match context.request.header_or_empty("x-test-fail") {
                "" => Ok(()),
                "panic" => panic!("the hook panicked"),
                "body" => {
                    Err(Error::internal(format!("failed on {}", String::from_utf8_lossy(context.request.body()))))
                }
                _ => Err(Error::internal("the database is gone")),
            }
        })
    }
}

/// A Redis that answers `GET` with a miss and anything else with `+OK`. Returns its port.
fn fake_redis() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || redis_session(stream));
        }
    });
    port
}

fn redis_session(stream: TcpStream) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let Some(Ok(count)) = line.trim_end().strip_prefix('*').map(str::parse::<usize>) else { return };
        let mut name = String::new();
        for i in 0..count {
            line.clear();
            reader.read_line(&mut line).unwrap();
            let length: usize = line.trim_end().trim_start_matches('$').parse().unwrap();
            let mut arg = vec![0; length + 2];
            reader.read_exact(&mut arg).unwrap();
            if i == 0 {
                name = String::from_utf8_lossy(&arg[..length]).to_uppercase();
            }
        }
        let reply: &[u8] = if name == "GET" { b"$-1\r\n" } else { b"+OK\r\n" };
        if writer.write_all(reply).is_err() {
            return;
        }
    }
}

/// A Sentry that answers every envelope with 200 and hands back its head and body. Returns its
/// port.
fn fake_sentry() -> (u16, mpsc::Receiver<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, received) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let sent = sent.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut head = String::new();
                    let mut length = 0;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = value.trim().parse().unwrap();
                        }
                        if line == "\r\n" {
                            break;
                        }
                        head.push_str(&line);
                    }
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    let _ = sent.send((head, String::from_utf8(body).unwrap()));
                    if (&stream).write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n").is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, received)
}

/// A Sentry that accepts connections and never answers. Returns its port.
fn silent_sentry() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    port
}

fn file(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-sentry-{}-{name}.sqlite", std::process::id()))
}

/// The platform database (`console`) with project `active` and a key that reads its users, and
/// the projects' database (`database_db_main`), in files.
async fn pools() -> HashMap<String, Connections> {
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = file(name);
        let _ = std::fs::remove_file(&path);
        let path = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            name,
            1,
            move || {
                let path = path.clone();
                async move {
                    let config = utopia_database::adapter::sql::driver::Config::sqlite(&path);
                    Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::Sqlite, config).await?))
                }
            },
            1.0,
        )
        .unwrap();
        Pool::new(pool.clone()).warm().await.unwrap();
        pools.insert(name.to_owned(), Connections { pool });
    }

    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases = Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), Duration::ZERO);
    let platform = databases.platform(Databases::unchecked()).unwrap();
    platform.create(None).await.unwrap();
    let collection =
        |id: &str, attributes| Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
    let mut keys = Attribute::string("keys", 16384);
    keys.filters.push("subQueryKeys".to_owned());
    let attributes = vec![
        Attribute::string("name", 128),
        Attribute::string("database", 256),
        Attribute::string("region", 128),
        Attribute::string("status", 32),
        keys,
    ];
    platform.create_collection(collection("projects", attributes)).await.unwrap();
    let attributes = vec![
        Attribute::string("resourceType", 64),
        Attribute::string("resourceInternalId", 64),
        Attribute::string("name", 128),
        Attribute::string("secret", 512),
        Attribute::string("scopes", 128).array(true),
        Attribute::datetime("expire"),
        Attribute::datetime("accessedAt"),
        Attribute::string("sdks", 128).array(true),
    ];
    platform.create_collection(collection("keys", attributes)).await.unwrap();
    let attributes = vec![
        Attribute::string("domain", 256),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
    ];
    platform.create_collection(collection("rules", attributes)).await.unwrap();
    let mut project = Document::default();
    project.put("$id", Value::from("active"));
    project.put("name", Value::from("active"));
    project.put("database", Value::from("database_db_main"));
    project.put("region", Value::from("default"));
    project.put("status", Value::from("active"));
    let project = platform.create_document("projects", project).await.unwrap();
    let mut key = Document::default();
    key.put("$id", Value::from("active-key"));
    key.put("resourceType", Value::from("projects"));
    key.put("resourceInternalId", project.sequence().cloned().unwrap_or_default());
    key.put("name", Value::from("Server"));
    key.put("secret", Value::from(KEY));
    key.put("scopes", utopia_database::value::list([Value::from("users.read"), Value::from("users.write")]));
    key.put("sdks", utopia_database::value::list(Vec::<Value>::new()));
    platform.create_document("keys", key).await.unwrap();
    pools
}

async fn platform(pools: &HashMap<String, Connections>, shadow: Option<Arc<Shadow>>) -> Platform {
    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = Duration::ZERO;
    config.region = "fra".to_owned();
    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{}/", fake_redis())).unwrap();
    let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let backends = Backends {
        cache: Arc::new(Memory::new()),
        abuse: Some(redis.clone()),
        locks: redis.clone(),
        pubsub: Some(redis.clone()),
        queue: Some(redis),
        pools: pools.clone(),
    };
    let state = State::with_backends(config, Arc::new(Failing), shadow, backends).await.unwrap();
    Platform::new(Arc::new(state)).module(&appwrite_users::Users)
}

/// `GET path` in project `active` with the headers given, a session cookie and a body: the status.
async fn get(platform: &Platform, path: &str, headers: &[(&str, &str)]) -> u16 {
    send(platform, "GET", path, headers, format!("{{\"password\":\"{BODY_SECRET}\"}}")).await
}

async fn send(platform: &Platform, method: &str, path: &str, headers: &[(&str, &str)], body: String) -> u16 {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = vec![("host", "localhost"), ("x-appwrite-project", "active"), ("cookie", COOKIE)];
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new(method, path, all, Bytes::from(body));
    service.call(request).await.unwrap().into_http().status().as_u16()
}

/// A request that fails with a server error.
async fn fail(platform: &Platform) -> u16 {
    let path = format!("/v1/users?secret={QUERY_SECRET}");
    get(platform, &path, &[("x-appwrite-key", KEY), ("x-test-fail", "1")]).await
}

fn sentry(port: u16) -> Vec<Arc<dyn Exporter>> {
    let logging = Logging {
        config: None,
        environment: "production".to_owned(),
        version: "1.9.0".to_owned(),
        server_name: Some("appwrite-rust-abc".to_owned()),
    };
    let dsn = format!("http://{SENTRY_KEY}@127.0.0.1:{port}/42");
    vec![Arc::new(appwrite_logging::exporter(&dsn, &logging, appwrite_core::span::classify).unwrap())]
}

fn parse(envelope: &str) -> Json {
    serde_json::from_str(envelope.lines().nth(2).expect("the envelope's event")).unwrap()
}

#[utopia_async::test]
async fn server_errors_are_reported_to_sentry() {
    // Before any other thread reads the environment.
    // SAFETY: the only test in this binary, so no other test's thread touches the environment, and nothing it starts reads the variable concurrently.
    unsafe { std::env::remove_var("_APP_LOGGING_CONFIG") };
    assert!(appwrite_core::span::exporters().is_empty(), "reporting is on without _APP_LOGGING_CONFIG");
    for invalid in ["https://key@sentry.io/42", "sentry://onlyhost", "sentry://42@sentry.io/"] {
        // SAFETY: as above.
        unsafe { std::env::set_var("_APP_LOGGING_CONFIG", invalid) };
        assert!(appwrite_core::span::exporters().is_empty(), "{invalid}");
    }
    // SAFETY: as above.
    unsafe { std::env::set_var("_APP_LOGGING_CONFIG", "sentry://42:key@sentry.example.com/") };
    assert_eq!(appwrite_core::span::exporters().len(), 1);
    // SAFETY: as above.
    unsafe { std::env::remove_var("_APP_LOGGING_CONFIG") };

    let pools = pools().await;
    let api = platform(&pools, None).await;
    let (port, received) = fake_sentry();

    // Off: a server error is answered and nothing is sent.
    appwrite_core::span::install();
    assert_eq!(fail(&api).await, 500);
    appwrite_core::span::flush();
    assert!(received.recv_timeout(Duration::from_millis(300)).is_err(), "an event without _APP_LOGGING_CONFIG");

    // On: client errors send nothing.
    Span::set_exporters(sentry(port));
    assert_eq!(get(&api, "/v1/users", &[]).await, 401);
    assert_eq!(get(&api, "/v1/nowhere", &[("x-appwrite-key", KEY)]).await, 404);
    appwrite_core::span::flush();
    assert!(received.recv_timeout(Duration::from_millis(300)).is_err(), "an event for a client error");

    // A server error sends exactly one event.
    assert_eq!(fail(&api).await, 500);
    let (head, envelope) = received.recv_timeout(Duration::from_secs(5)).expect("the event never arrived");
    appwrite_core::span::flush();
    assert!(received.recv_timeout(Duration::from_millis(300)).is_err(), "a second event for one error");
    assert!(head.starts_with("POST /api/42/envelope/ HTTP/1.1\r\n"), "{head}");
    let event = parse(&envelope);
    assert_eq!(event["transaction"], "http.request");
    assert_eq!(event["level"], "error");
    assert_eq!(event["environment"], "production");
    assert_eq!(event["release"], "1.9.0");
    assert_eq!(event["server_name"], "appwrite-rust-abc");
    assert_eq!(event["contexts"]["runtime"]["name"], "rust");
    assert_eq!(event["tags"]["region"], "fra");
    assert_eq!(event["tags"]["project.id"], "active");
    assert!(event["tags"].get("shadow").is_none());
    assert_eq!(event["request"]["method"], "GET");
    assert!(event["request"].get("url").is_none());
    assert_eq!(event["contexts"]["custom"]["http.path"], "/v1/users");
    assert_eq!(event["contexts"]["response"]["status_code"], 500);
    let exception = &event["exception"]["values"][0];
    assert_eq!(exception["type"], "general_unknown");
    assert_eq!(exception["value"], "the database is gone");
    let site = exception["stacktrace"]["frames"].as_array().unwrap().last().unwrap();
    assert!(site["filename"].as_str().unwrap().ends_with("tests/sentry.rs"), "{site}");

    // Nothing of what the request carried.
    for secret in [KEY, COOKIE, "a_session", QUERY_SECRET, "secret=", BODY_SECRET, "password"] {
        assert!(!envelope.contains(secret), "{secret} in {envelope}");
    }

    // A panic is a server error: answered with a 500 and sent as one.
    assert_eq!(get(&api, "/v1/users", &[("x-appwrite-key", KEY), ("x-test-fail", "panic")]).await, 500);
    let (_, envelope) = received.recv_timeout(Duration::from_secs(5)).expect("the panic's event never arrived");
    let exception = &parse(&envelope)["exception"]["values"][0];
    assert_eq!(exception["type"], "general_unknown");
    assert_eq!(exception["value"], "the hook panicked");

    // Shadow mode reports too, tagged.
    let shadow = platform(&pools, Some(Arc::new(Shadow::new(SHADOW_KEY)))).await;
    assert_eq!(fail(&shadow).await, 500);
    let (_, envelope) = received.recv_timeout(Duration::from_secs(5)).expect("the shadow event never arrived");
    let event = parse(&envelope);
    assert_eq!(event["tags"]["shadow"], "true");
    assert_eq!(event["tags"]["project.id"], "active");

    // A replay carries stored rows in its body: one that cannot be parsed is a client error and
    // sends nothing, and one that fails is reported by type, without the message that quotes it.
    assert_eq!(send(&shadow, "POST", "/v1/users", &REPLAY, format!("not json {MARKER}")).await, 400);
    appwrite_core::span::flush();
    assert!(received.recv_timeout(Duration::from_millis(300)).is_err(), "an event for an unreadable replay");
    let write = serde_json::json!({ "userId": "u1", "password": MARKER }).to_string();
    let replay = serde_json::json!({
        "state": { "users": { "u1": { "$id": "u1", "password": MARKER } } },
        "contentType": "application/json",
        "body": write,
    })
    .to_string();
    let logged = Captured::default();
    let writer = logged.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let logging = tracing::subscriber::set_default(subscriber);
    assert_eq!(fail(&api).await, 500);
    received.recv_timeout(Duration::from_secs(5)).expect("the failure's event never arrived");
    assert_eq!(send(&shadow, "POST", "/v1/users", &REPLAY, replay.clone()).await, 500);
    let (_, envelope) = received.recv_timeout(Duration::from_secs(5)).expect("the replay's event never arrived");
    assert!(!envelope.contains(MARKER), "{envelope}");
    assert!(!envelope.contains("failed on"), "{envelope}");
    let event = parse(&envelope);
    assert_eq!(event["exception"]["values"][0]["type"], "general_unknown");
    assert_eq!(event["request"]["method"], "POST");
    // A live process refuses a replay before anything runs: a client error, with no event and
    // no log line.
    assert_eq!(send(&api, "POST", "/v1/users", &REPLAY, replay.clone()).await, 405);
    appwrite_core::span::flush();
    assert!(received.recv_timeout(Duration::from_millis(300)).is_err(), "an event for a refused replay");
    drop(logging);
    // The log line of each failure says the same and no more: the first, which is not a
    // replay, with its message.
    let lines: Vec<String> =
        logged.text().lines().filter(|line| line.contains("request failed")).map(str::to_owned).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("the database is gone"), "{lines:?}");
    assert!(lines[1].contains("general_unknown"), "{lines:?}");
    assert!(!lines[1].contains(MARKER) && !lines[1].contains("failed on"), "{lines:?}");
    assert!(!logged.text().contains(MARKER), "the marker was logged");

    // A Sentry that never answers: more failures than its queue holds are still answered at once.
    Span::set_exporters(sentry(silent_sentry()));
    let started = Instant::now();
    for _ in 0..200 {
        assert_eq!(fail(&api).await, 500);
    }
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(10), "200 failed requests took {elapsed:?}");

    Span::set_exporters(Vec::new());
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(file(name));
    }
}
