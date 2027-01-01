//! The API's metrics and slow-request log (`appwrite_core::telemetry`) end to end: a Users read
//! records `http.server.request.duration` under its route and status and the size it sent,
//! leaves no request active, and, past the slow-request threshold, is logged
//! once with its route, project, status and the pool time it spent, in all and for each pool.
//! A request no route matches is recorded without a route.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{
    ActionContext, Backends, Context, DefaultHooks, Group, Labels, Module, Platform, Route, State,
};
use appwrite_core::unported;
use bytes::Bytes;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Document, Value};
use utopia_http::Response;
use utopia_telemetry::{Kind, MemoryTelemetry, Telemetry};

const KEY: &str = "standard_0123456789abcdef";

/// A Redis that answers every command (`GET` misses, the rest `+OK`). Returns its port.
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

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-telemetry-{}-{test}-{name}.sqlite", std::process::id()))
}

fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

/// The platform database (`console`), with project `active` and a key of it that reads users,
/// and the project's database (`database_db_main`), on pools recording into `telemetry`.
async fn pools(test: &str, telemetry: &dyn Telemetry) -> HashMap<String, Connections> {
    scoped_pools(test, telemetry, &["users.read"]).await
}

async fn scoped_pools(test: &str, telemetry: &dyn Telemetry, scopes: &[&str]) -> HashMap<String, Connections> {
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = database_file(test, name);
        let _ = std::fs::remove_file(&path);
        let path = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::with_telemetry(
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
            telemetry,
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
    let mut project = Document::default();
    project.put("$id", Value::from("active"));
    project.put("name", Value::from("active"));
    project.put("database", Value::from("database_db_main"));
    project.put("region", Value::from("default"));
    let project = platform.create_document("projects", project).await.unwrap();
    let mut key = Document::default();
    key.put("$id", Value::from("active-key"));
    key.put("resourceType", Value::from("projects"));
    key.put("resourceInternalId", project.sequence().cloned().unwrap_or_default());
    key.put("name", Value::from("Server"));
    key.put("secret", Value::from(KEY));
    key.put("scopes", utopia_database::value::list(scopes.iter().copied().map(Value::from)));
    key.put("sdks", utopia_database::value::list(Vec::<Value>::new()));
    platform.create_document("keys", key).await.unwrap();
    pools
}

/// The Users service over `pools`, recording into `telemetry`, logging every request slower
/// than `slow`, its configuration changed by `configure`.
async fn platform(
    pools: &HashMap<String, Connections>,
    telemetry: Arc<dyn Telemetry>,
    slow: Duration,
    configure: impl FnOnce(&mut Config),
) -> Platform {
    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = Duration::ZERO;
    config.slow_request = slow;
    configure(&mut config);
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
    let state =
        State::with_backends(config, Arc::new(DefaultHooks), None, backends).await.unwrap().with_telemetry(telemetry);
    Platform::new(Arc::new(state)).module(&appwrite_users::Users)
}

/// `GET path` in project `active` with its key: the status.
async fn get(platform: &Platform, path: &str) -> u16 {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [("host", "localhost"), ("x-appwrite-project", "active"), ("x-appwrite-key", KEY)];
    let request = utopia_http::Request::new("GET", path, headers, Bytes::new());
    service.call(request).await.unwrap().into_http().status().as_u16()
}

/// `method path` with a JSON `body` in project `active` with its key: the status.
async fn send(platform: &Platform, method: &str, path: &str, body: &str) -> u16 {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [
        ("host", "localhost"),
        ("x-appwrite-project", "active"),
        ("x-appwrite-key", KEY),
        ("content-type", "application/json"),
    ];
    let request = utopia_http::Request::new(method, path, headers, Bytes::from(body.to_owned()));
    service.call(request).await.unwrap().into_http().status().as_u16()
}

/// The `(name, value)` attributes of each `http.server.request.duration` point.
fn durations(telemetry: &MemoryTelemetry) -> Vec<Vec<(String, String)>> {
    telemetry
        .points(Kind::Histogram, "http.server.request.duration")
        .unwrap_or_default()
        .into_iter()
        .map(|point| point.attributes.into_iter().map(|(k, v)| (k, format!("{v:?}"))).collect())
        .collect()
}

fn active(telemetry: &MemoryTelemetry) -> f64 {
    telemetry
        .values(Kind::UpDownCounter, "http.server.active_requests")
        .unwrap_or_default()
        .into_iter()
        .map(|n| n.as_f64())
        .sum()
}

/// What `tracing` writes while a test runs.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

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
    fn lines(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.0.lock().unwrap()).lines().map(str::to_owned).collect()
    }
}

#[utopia_async::test]
async fn a_read_is_recorded_under_its_route_and_logged_when_slow() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("slow", &*telemetry).await;
    // Every request is slow past a nanosecond.
    let platform = platform(&pools, telemetry.clone(), Duration::from_nanos(1), |_| {}).await;

    let status = get(&platform, "/v1/users").await;

    let recorded = durations(&telemetry);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    let attribute = |name: &str| recorded[0].iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    assert!(attribute("http.route").unwrap().contains("\"/v1/users\""), "{recorded:?}");
    assert!(attribute("http.request.method").unwrap().contains("\"GET\""), "{recorded:?}");
    assert_eq!(attribute("http.response.status_code").unwrap(), format!("Int({status})"));
    assert_eq!(active(&telemetry), 0.0);
    let sizes = telemetry.values(Kind::Histogram, "http.server.response.body.size").unwrap();
    assert!(sizes.iter().all(|n| n.as_f64() > 0.0), "{sizes:?}");

    let slow: Vec<String> = captured.lines().into_iter().filter(|l| l.contains("slow request")).collect();
    assert_eq!(slow.len(), 1, "{:?}", captured.lines());
    let line = &slow[0];
    assert!(line.contains("WARN"), "{line}");
    // A key's request has no user: its ID and sizes are empty.
    for field in [
        "method=\"GET\"",
        "route=\"/v1/users\"",
        "project=\"active\"",
        "user=\"\"",
        "user_sessions=0",
        "user_targets=0",
        "user_memberships=0",
        &format!("status={status}"),
    ] {
        assert!(line.contains(field), "{field} is not in {line}");
    }
    let connections = line.split("connections=").nth(1).and_then(|rest| rest.split(' ').next()).unwrap();
    assert!(connections.parse::<u64>().unwrap() > 0, "{line}");
    let by_pool = line.split("pools=").nth(1).and_then(|rest| rest.split(' ').next()).unwrap();
    assert!(by_pool.starts_with("console{connections:"), "{line}");
    let taken = by_pool.split("{connections:").skip(1).map(|rest| rest.split(',').next().unwrap());
    assert_eq!(taken.map(|n| n.parse::<u64>().unwrap()).sum::<u64>().to_string(), connections, "{line}");
    // Each kind of call by pool, named and timed: nothing they were given.
    let calls = line.split("calls=").nth(1).and_then(|rest| rest.split(' ').next()).unwrap();
    let events: Vec<&str> = calls.split("},").map(|call| call.split('@').next().unwrap()).collect();
    assert!(events.contains(&"getDocument") && events.contains(&"find"), "{line}");
    assert!(
        calls.split("},").all(|call| call.contains("{calls:") && call.contains(",ms:") && call.contains(",max_ms:")),
        "{line}"
    );
    // The steps of its reads, named and timed.
    let phases = line.split("phases=").nth(1).and_then(|rest| rest.split(' ').next()).unwrap();
    let steps: Vec<&str> = phases.split("},").map(|phase| phase.split('{').next().unwrap()).collect();
    assert!(steps.contains(&"sql_query") && steps.contains(&"sql_decode"), "{line}");
    assert!(!line.contains(KEY), "{line}");

    remove_databases("slow");
}

/// A write this process answers records where its time went, `http.server.write.part.duration`
/// by method, route and part, whatever its status; a read records none. Its slow line names
/// `commit_ms` and the `sql_begin` and `sql_commit` phases.
#[utopia_async::test]
async fn a_write_records_its_parts() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = scoped_pools("write-parts", &*telemetry, &["users.read", "users.write"]).await;
    let platform = platform(&pools, telemetry.clone(), Duration::from_nanos(1), |_| {}).await;

    // Refused by its parameters: answered here all the same.
    let status = send(&platform, "POST", "/v1/users", r#"{"userId":"u1","email":"not-an-email"}"#).await;
    assert_eq!(status, 400);
    // A read, whatever it answers, records no part.
    get(&platform, "/v1/users").await;

    let points = telemetry.points(Kind::Histogram, "http.server.write.part.duration").unwrap();
    let attribute = |point: &utopia_telemetry::Point, name: &str| {
        point.attributes.iter().find(|(k, _)| k == name).map(|(_, v)| format!("{v:?}")).unwrap_or_default()
    };
    let parts: Vec<String> = points.iter().map(|p| attribute(p, "part")).collect();
    assert_eq!(parts.len(), 6, "{parts:?}");
    for part in ["pool_wait", "console", "queries", "commit", "held", "other"] {
        assert!(parts.iter().any(|p| p.contains(part)), "{part} not in {parts:?}");
    }
    assert!(points.iter().all(|p| attribute(p, "http.request.method").contains("POST")));
    assert!(points.iter().all(|p| attribute(p, "http.route").contains("\"/v1/users\"")));

    let lines = captured.lines();
    let post = lines.iter().find(|l| l.contains("slow request") && l.contains("method=\"POST\"")).unwrap();
    // The key's `accessedAt` is written in a transaction: its `BEGIN` and `COMMIT` are named.
    assert!(post.contains("commit_ms="), "{post}");
    let phases = post.split("phases=").nth(1).unwrap();
    assert!(phases.contains("sql_begin{count:1") && phases.contains("sql_commit{count:1"), "{post}");

    remove_databases("write-parts");
}

#[utopia_async::test]
async fn a_request_no_route_matches_has_no_route_and_a_fast_one_is_not_logged() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("unmatched", &*telemetry).await;
    let platform = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |_| {}).await;

    let status = get(&platform, "/v1/nothing-here").await;

    assert_eq!(status, 404);
    let recorded = durations(&telemetry);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert!(recorded[0].iter().all(|(k, _)| k != "http.route"), "{recorded:?}");
    assert_eq!(active(&telemetry), 0.0);
    assert!(captured.lines().iter().all(|l| !l.contains("slow request")), "{:?}", captured.lines());

    remove_databases("unmatched");
}

/// A PHP API answering every request with a `200` of 12 bytes. Returns its endpoint and received bodies.
fn fake_php() -> (String, std::sync::mpsc::Receiver<Vec<u8>>) {
    let (sent, received) = std::sync::mpsc::channel();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            let mut length = 0;
            while reader.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let _ = sent.send(body);
            let answer = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 12\r\n\
                connection: close\r\n\r\n{\"php\":true}";
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (endpoint, received)
}

/// Startup reports what the registered routes matched, even before the first refusal.
#[utopia_async::test]
async fn fallback_retirement_at_startup() {
    let pools = pools("retirement", &MemoryTelemetry::new()).await;
    for (edition, export, entries, expected) in [
        ("cloud", true, vec!["GET /v1/users", "get /v1/users", "POST /v1/users", "typo"], Some((2, 1))),
        ("cloud", true, vec![], Some((0, 0))),
        ("cloud", false, vec!["GET /v1/users"], None),
        ("self-hosted", true, vec!["GET /v1/users"], None),
    ] {
        let telemetry = Arc::new(MemoryTelemetry::new());
        let api = platform(&pools, telemetry.clone(), Duration::ZERO, |config| {
            config.edition = edition.to_owned();
            config.telemetry_endpoint = export.then(|| "http://localhost:4318/v1/metrics".to_owned());
            config.fallback = Some("http://localhost".to_owned());
            config.fallback_retired = entries.into_iter().map(str::to_owned).collect();
        })
        .await;
        let _service = api.into_service();
        let points = telemetry.points(Kind::Gauge, "fallback.retirement").unwrap_or_default();
        let Some((retired, unknown)) = expected else {
            assert!(points.is_empty());
            continue;
        };
        assert_eq!(points.len(), 2);
        for (status, count) in [("retired", retired), ("unknown", unknown)] {
            let point = points.iter().find(|p| p.attributes == [("status".to_owned(), status.into())]).unwrap();
            assert_eq!(point.value, count.into());
        }
    }
}

#[utopia_async::test]
async fn an_unrepresentable_body_reaches_php_unchanged_before_authentication() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("form-password", &*telemetry).await;
    let (php, received) = fake_php();
    let form = (
        "application/x-www-form-urlencoded",
        &b"userId=alice&email=alice%40example.org&password=abcdefgh%FF"[..],
        "invalidFormEncoding",
    );
    let json = ("application/json", &br#"{"userId":"alice","email":1e999}"#[..], "infiniteNumber");
    for (retired, (content_type, body, reason)) in [(false, form), (true, form), (false, json), (true, json)] {
        let api = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
            config.fallback = Some(php.clone());
            if retired {
                config.fallback_retired = vec!["POST /v1/users".to_owned()];
            }
        })
        .await;
        let mut service = api.into_service();
        std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
        // No project or key. Authentication must not run ahead of the decline.
        let headers = [("host", "localhost"), ("content-type", content_type)];
        let request = utopia_http::Request::new("POST", "/v1/users", headers, Bytes::from_static(body));
        let answer = service.call(request).await.unwrap();
        if retired {
            assert_eq!(answer.status().as_u16(), 400);
            assert_eq!(answer.header_line("x-appwrite-unported-reason").as_deref(), Some(reason));
            assert!(received.try_recv().is_err());
        } else {
            assert_eq!(answer.status().as_u16(), 200);
            assert_eq!(received.try_recv().unwrap().as_slice(), body);
            let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap();
            assert!(points.iter().any(|point| {
                point.attributes.iter().any(|(name, value)| name == "reason" && value.as_str() == Some(reason))
            }));
        }
    }
    remove_databases("form-password");
}

/// A deployment owns the request even when its path matches a retired API route.
#[utopia_async::test]
async fn a_custom_domain_receives_invalid_form_text_despite_api_retirement() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("form-domain", &*telemetry).await;
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases = Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), Duration::ZERO);
    let db = databases.platform(Databases::unchecked()).unwrap();
    let attributes = vec![Attribute::string("domain", 256), Attribute::string("type", 64)];
    let rules = Collection::create("rules", "rules", attributes, vec![], None, false, Default::default()).unwrap();
    db.create_collection(rules).await.unwrap();
    let mut rule = Document::default();
    rule.put("domain", Value::from("site.example"));
    rule.put("type", Value::from("deployment"));
    db.create_document("rules", rule).await.unwrap();

    let (php, received) = fake_php();
    let api = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.rules_md5 = false;
        config.fallback = Some(php);
        config.fallback_retired = vec!["POST /v1/users".to_owned()];
    })
    .await;
    let mut service = api.into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [("host", "site.example"), ("content-type", "application/x-www-form-urlencoded")];
    let body = b"field=%FF";
    let request = utopia_http::Request::new("POST", "/v1/users", headers, Bytes::from_static(body));
    let answer = service.call(request).await.unwrap();
    assert_eq!(answer.status().as_u16(), 200);
    assert_eq!(received.try_recv().unwrap().as_slice(), body);
    let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap();
    assert!(points.iter().any(|point| {
        point.attributes.iter().any(|(name, value)| name == "reason" && value.as_str() == Some("domainDeployment"))
    }));
    remove_databases("form-domain");
}

/// A request PHP serves in Rust's place (`_APP_RUST_FALLBACK_ENDPOINT`) is recorded with PHP's
/// status and size, under the route Rust matched.
#[utopia_async::test]
async fn a_fallback_is_recorded_as_php_answered_it() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("fallback", &*telemetry).await;
    let (php, _) = fake_php();
    let platform = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.fallback = Some(php);
        config.routes_disabled = vec!["users".to_owned()];
    })
    .await;

    let status = get(&platform, "/v1/users").await;

    assert_eq!(status, 200);
    let recorded = durations(&telemetry);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    let attribute = |name: &str| recorded[0].iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
    assert!(attribute("http.route").unwrap().contains("\"/v1/users\""), "{recorded:?}");
    assert_eq!(attribute("http.response.status_code").unwrap(), "Int(200)");
    let sizes = telemetry.values(Kind::Histogram, "http.server.response.body.size").unwrap();
    assert!(sizes.iter().all(|n| n.as_f64() >= 12.0), "{sizes:?}");
    assert_eq!(active(&telemetry), 0.0);
    let counted = |name: &str, attribute: &str| -> Vec<String> {
        let points = telemetry.points(Kind::Counter, name).unwrap_or_default();
        let value = |point: &utopia_telemetry::Point| {
            point.attributes.iter().find(|(k, _)| k == attribute).and_then(|(_, v)| v.as_str().map(str::to_owned))
        };
        points.iter().filter_map(value).collect()
    };
    assert_eq!(counted("unported.requests", "reason"), ["disabled"]);
    assert_eq!(counted("fallback.requests", "outcome"), ["forwarded"]);
    assert_eq!(counted("fallback.requests", "http.route"), ["/v1/users"]);

    remove_databases("fallback");
}

/// `POST /v1/commits`: declines, after it committed when `?commit=` says when it does.
struct Commits;

impl Module for Commits {
    fn name(&self) -> &'static str {
        "commits"
    }

    fn routes(&self) -> Vec<Route> {
        vec![
            appwrite_core::route! {
                utopia_http::Method::POST, "/v1/commits",
                namespace: "commits",
                name: "createCommit",
                sdk: "create",
                scopes: &[],
                groups: &[Group::Mock],
                labels: Labels::NONE,
                action: commits,
            },
            appwrite_core::route! {
                utopia_http::Method::DELETE, "/v1/commits/:stage",
                namespace: "commits",
                name: "deleteCommit",
                sdk: "delete",
                scopes: &[],
                groups: &[Group::Mock],
                labels: Labels::NONE,
                summary: "Delete commit",
                description: "Exercise the typed action's fallback boundary.",
                group: "commits",
                auth: &[],
                params: CommitParams,
                responses: &[(204, "none")],
                action: delete_commit,
            },
        ]
    }
}

appwrite_core::params! { CommitParams {
    stage: param!("stage", Uid, "When to decline the request."),
} }

async fn delete_commit(context: &mut ActionContext<'_>, params: CommitParams) -> appwrite_core::Result<Response> {
    assert!(!context.is_shadow());
    match params.stage.as_str() {
        "decline" => Err(context.refuse(unported::Disabled)),
        "early" => {
            let error = context.refuse(unported::Disabled);
            context.commit();
            Err(error)
        }
        "late" => {
            context.commit();
            Err(context.refuse(unported::Disabled))
        }
        _ => {
            context.commit();
            Ok(context.no_content())
        }
    }
}

/// `POST /v1/ported`: PHP serves it, and its Rust handler is complete.
struct Ported;

impl Module for Ported {
    fn name(&self) -> &'static str {
        "ported"
    }

    fn routes(&self) -> Vec<Route> {
        vec![appwrite_core::route! {
            utopia_http::Method::POST, "/v1/ported",
            namespace: "ported",
            aliases: &["/v1/ported/alias"],
            name: "createPorted",
            sdk: "create",
            scopes: &[],
            groups: &[Group::Mock],
            labels: Labels::NONE,
            serve: Ready(ported),
        }]
    }
}

async fn ported(context: &mut Context) -> appwrite_core::Result<Response> {
    context.commit();
    Ok(Response::with_body(utopia_http::StatusCode::ACCEPTED, "application/json", "{}"))
}

/// A route that is only ready stays with PHP, alias and all, unless a development process asks for
/// it and does not switch it off.
#[utopia_async::test]
async fn php_serves_a_ready_route_outside_development() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("ready", &*telemetry).await;
    let (php, received) = fake_php();
    let cases = [
        (true, false, "", 200),
        (false, true, "", 200),
        (true, true, "ported", 200),
        (true, true, "POST /v1/ported/alias", 200),
        (true, true, "", 202),
    ];
    for (development, ready, disabled, status) in cases {
        let case = format!("development {development}, ready {ready}, disabled {disabled:?}");
        let platform = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
            config.development = development;
            config.ready_routes = ready;
            config.routes_disabled = Vec::from_iter((!disabled.is_empty()).then(|| disabled.to_owned()));
            config.fallback = Some(php.clone());
        })
        .await
        .module(&Ported);
        let listed = platform.paths().iter().any(|(_, path)| path.starts_with("/v1/ported"));
        assert_eq!(listed, development && ready, "{case}");
        for path in ["/v1/ported", "/v1/ported/alias"] {
            assert_eq!(send(&platform, "POST", path, "{}").await, status, "{case}: {path}");
            assert_eq!(received.try_recv().is_ok(), status == 200, "{case}: {path}");
        }
    }
    remove_databases("ready");
}

static ACCEPTED: AtomicUsize = AtomicUsize::new(0);

async fn commits(context: &mut Context) -> appwrite_core::Result<Response> {
    let commit = context.request.query_value("commit").map(str::to_owned);
    if commit.as_deref() == Some("before") {
        context.commit();
    }
    if matches!(commit.as_deref(), Some("early" | "late")) {
        if commit.as_deref() == Some("late") {
            context.commit();
        }
        context.response_headers.push((unported::HEADER, "extension".into()));
        return Err(appwrite_core::Error::with_message(appwrite_core::ErrorType::GeneralNotImplemented, "declined"));
    }
    if let Some(case @ ("panic" | "cancel" | "lost" | "drop")) = commit.as_deref() {
        context.commit();
        // An extension can signal a decline directly, even during error recovery.
        context.response_headers.push((unported::HEADER, "extension".into()));
        let publish = async {
            ACCEPTED.fetch_add(1, Ordering::SeqCst);
            match case {
                "panic" => panic!("panic after acceptance"),
                "cancel" | "drop" => std::future::pending().await,
                _ => Err(appwrite_core::Error::internal("lost acknowledgement")),
            }
        };
        if case == "drop" {
            return publish.await;
        }
        let result = utopia_async::timeout(Duration::from_millis(10), publish).await;
        return result.unwrap_or_else(|_| Err(appwrite_core::Error::internal("cancelled")));
    }
    let error = unported::refuse(context, unported::Disabled);
    if commit.as_deref() == Some("after") {
        context.commit();
    }
    Err(error)
}

/// PHP serves what a route declines, but never once the route has committed: it would run the same
/// job again.
#[utopia_async::test]
async fn a_committed_request_is_never_sent_to_php() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("commits", &*telemetry).await;
    let (php, received) = fake_php();
    let platform =
        platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| config.fallback = Some(php)).await;
    let platform = platform.module(&Commits);
    let forwarded = || telemetry.points(Kind::Counter, "fallback.requests").map_or(0, |points| points.len());

    assert_eq!(send(&platform, "POST", "/v1/commits", "{}").await, 200);
    assert_eq!(received.try_recv().unwrap().as_slice(), b"{}");
    assert_eq!(send(&platform, "POST", "/v1/commits?commit=before", "{}").await, 500);
    assert_ne!(send(&platform, "POST", "/v1/commits?commit=after", "{}").await, 200);
    assert_eq!(send(&platform, "POST", "/v1/commits?commit=early", "{}").await, 200);
    assert_eq!(received.try_recv().unwrap().as_slice(), b"{}");
    assert_eq!(send(&platform, "POST", "/v1/commits?commit=late", "{}").await, 405);
    for case in ["lost", "cancel", "panic"] {
        let before = ACCEPTED.load(Ordering::SeqCst);
        let path = format!("/v1/commits?commit={case}");
        assert_eq!(send(&platform, "POST", &path, "{}").await, 500, "{case}");
        assert_eq!(ACCEPTED.load(Ordering::SeqCst), before + 1, "{case}");
    }
    // A disconnect drops the whole service future while the publisher still awaits its reply.
    let before = ACCEPTED.load(Ordering::SeqCst);
    {
        let mut call = std::pin::pin!(send(&platform, "POST", "/v1/commits?commit=drop", "{}"));
        std::future::poll_fn(|cx| {
            assert!(call.as_mut().poll(cx).is_pending());
            if ACCEPTED.load(Ordering::SeqCst) == before {
                return std::task::Poll::Pending;
            }
            std::task::Poll::Ready(())
        })
        .await;
    }
    assert_eq!(ACCEPTED.load(Ordering::SeqCst), before + 1);
    assert!(received.try_recv().is_err());
    assert_eq!(forwarded(), 2);

    assert_eq!(send(&platform, "DELETE", "/v1/commits/decline", "{}").await, 200);
    assert_eq!(received.try_recv().unwrap().as_slice(), b"{}");
    assert_eq!(send(&platform, "DELETE", "/v1/commits/early", "{}").await, 405);
    assert_eq!(send(&platform, "DELETE", "/v1/commits/late", "{}").await, 500);
    assert!(received.try_recv().is_err());
    assert_eq!(forwarded(), 3);

    let mut service = platform.into_service();
    std::future::poll_fn(|cx| service.poll_ready(cx)).await.unwrap();
    let request = utopia_http::Request::new("DELETE", "/v1/commits/success", [("host", "localhost")], Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    assert_eq!(response.status(), 204);
    assert_eq!(response.headers()["content-type"], "text/html");
    assert!(http_body_util::BodyExt::collect(response.into_body()).await.unwrap().to_bytes().is_empty());
    remove_databases("commits");
}

/// `method path` with `headers` from 203.0.113.9 through the platform's service: the response.
async fn call(platform: &Platform, method: &str, path: &str, headers: &[(&str, &str)]) -> Response {
    call_with(platform, method, path, headers, "").await
}

/// [`call`] with `body`.
async fn call_with(platform: &Platform, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Response {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let request = utopia_http::Request::new(method, path, headers.iter().copied(), Bytes::from(body.to_owned()))
        .with_remote("203.0.113.9", Some(40_000));
    service.call(request).await.unwrap()
}

/// The `X-Request-Id` the client gets: a header set after the response was written is not in it.
fn sent_id(answer: Response) -> Option<String> {
    answer.into_http().headers().get("x-request-id").map(|value| value.to_str().unwrap().to_owned())
}

/// A request keeps an `X-Request-Id` of the allowed shape, gets a new UUID otherwise, and is
/// answered with it, whatever its status.
#[utopia_async::test]
async fn every_answer_carries_the_request_s_id() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("request-id", &*telemetry).await;
    let platform = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |_| {}).await;
    let headers = |id: Option<&'static str>| {
        let mut headers = vec![("host", "localhost"), ("x-appwrite-project", "active"), ("x-appwrite-key", KEY)];
        headers.extend(id.map(|id| ("x-request-id", id)));
        headers
    };

    for path in ["/v1/users", "/v1/nothing-here"] {
        let kept = call(&platform, "GET", path, &headers(Some("edge-0123:abc_DEF.9"))).await;
        assert_eq!(sent_id(kept).as_deref(), Some("edge-0123:abc_DEF.9"), "{path}");
        for sent in [None, Some("short"), Some("has spaces in it"), Some("semi;colon;value")] {
            let answer = call(&platform, "GET", path, &headers(sent)).await;
            let id = sent_id(answer).unwrap();
            assert_ne!(Some(id.as_str()), sent, "{path}");
            assert!(appwrite_core::request_id::valid(&id), "{id}");
            assert_eq!(id.len(), 36, "a UUID: {id}");
            assert_eq!(id.as_bytes()[14], b'7', "version 7: {id}");
        }
    }
    let first = sent_id(call(&platform, "GET", "/v1/users", &headers(None)).await);
    let second = sent_id(call(&platform, "GET", "/v1/users", &headers(None)).await);
    assert_ne!(first, second);

    remove_databases("request-id");
}

/// A PHP API answering every request with a `200` that carries an ID of its own. Returns its
/// endpoint and the header lines of each request it received.
fn fake_php_headers() -> (String, std::sync::mpsc::Receiver<Vec<String>>) {
    let (sent, received) = std::sync::mpsc::channel();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut line, mut lines) = (String::new(), Vec::new());
            while reader.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
                lines.push(line.trim_end().to_ascii_lowercase());
                line.clear();
            }
            let _ = sent.send(lines);
            let answer = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nx-request-id: php-own-id-0001\r\n\
                content-length: 12\r\nconnection: close\r\n\r\n{\"php\":true}";
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    (endpoint, received)
}

/// PHP serves a declined request under the same ID, generated here or kept, and gets its
/// `traceparent` as it came; the answer carries the ID this process gave it.
#[utopia_async::test]
async fn php_serves_a_declined_request_under_its_id() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("request-id-fallback", &*telemetry).await;
    let (php, received) = fake_php_headers();
    let platform = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.fallback = Some(php);
        config.routes_disabled = vec!["users".to_owned()];
    })
    .await;
    let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let base = [("host", "localhost"), ("x-appwrite-project", "active"), ("x-appwrite-key", KEY)];

    let mut headers = base.to_vec();
    headers.extend([("x-request-id", "edge-request-0001"), ("traceparent", traceparent)]);
    let answer = call(&platform, "GET", "/v1/users", &headers).await;
    assert_eq!(answer.status().as_u16(), 200);
    assert_eq!(answer.header_line("x-request-id").as_deref(), Some("edge-request-0001"));
    let lines = received.try_recv().unwrap();
    assert!(lines.contains(&"x-request-id: edge-request-0001".to_owned()), "{lines:?}");
    assert!(lines.contains(&format!("traceparent: {traceparent}")), "{lines:?}");

    let mut headers = base.to_vec();
    headers.push(("x-request-id", "bad id"));
    let answer = call(&platform, "GET", "/v1/users", &headers).await;
    let id = answer.header_line("x-request-id").unwrap();
    assert!(appwrite_core::request_id::valid(&id) && id != "php-own-id-0001", "{id}");
    let lines = received.try_recv().unwrap();
    let sent: Vec<&String> = lines.iter().filter(|line| line.starts_with("x-request-id:")).collect();
    assert_eq!(sent, [&format!("x-request-id: {id}")], "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("traceparent:")), "none is made up: {lines:?}");

    remove_databases("request-id-fallback");
}

/// With `_APP_RUST_ACCESS_LOG`, each request is logged once with its ID, client, route template
/// and outcome, and never its query string or credentials; the lines a request logs on its way
/// carry its ID too, in the request's span; the access line itself is written without it. One
/// PHP answered is marked `forwarded`.
#[utopia_async::test]
async fn the_access_log_writes_one_line_a_request() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("access", &*telemetry).await;
    let enabled = Some(appwrite_core::config::AccessLog { sample_authenticated_2xx_get: 1.0 });
    // Every request is slow past a nanosecond: its slow line is logged inside the request.
    let api = platform(&pools, telemetry.clone(), Duration::from_nanos(1), |config| {
        config.access_log = enabled;
        config.region = "fra".to_owned();
    })
    .await;
    let headers = [
        ("host", "localhost"),
        ("x-appwrite-project", "active"),
        ("x-appwrite-key", KEY),
        ("x-request-id", "access-test-0001"),
        ("user-agent", "AppwriteTest/1.0"),
    ];

    let answer = call(&api, "GET", "/v1/users/missing-user?secret=query-secret", &headers).await;

    // Whatever it answers (no `users` table here): every status is logged.
    let status = answer.status().as_u16();
    let lines = captured.lines();
    let access: Vec<&String> = lines.iter().filter(|line| line.contains(" access ")).collect();
    assert_eq!(access.len(), 1, "{lines:?}");
    let line = access[0];
    for field in [
        "request.id=\"access-test-0001\"",
        "client.ip=\"203.0.113.9\"",
        "user_agent.original=\"AppwriteTest/1.0\"",
        "http.host=\"localhost\"",
        "http.request.method=\"GET\"",
        "http.route=\"/v1/users/:userId\"",
        &format!("http.response.status_code={status}"),
        "project.id=\"active\"",
        "user.id=\"\"",
        "auth.scheme=\"key\"",
        "key.type=\"standard\"",
        "key.id=\"active-key\"",
        "auth.credentials=\"key\"",
        "http.request.body.size=0",
        &format!("http.response.body.size={}", answer.body_size()),
        "request.mode=\"default\"",
        "duration_ms=",
        "forwarded=false",
    ] {
        assert!(line.contains(field), "{field} is not in {line}");
    }
    // The line has the request span's fields of its own; the log stream's labels name the
    // region and service.
    for absent in ["request{", "region=", "service="] {
        assert!(!line.contains(absent), "{absent} is in {line}");
    }
    // An error answered here names its type.
    assert_eq!(line.contains("error.type=\""), status >= 400, "{line}");
    for secret in ["query-secret", "secret=", "missing-user", KEY] {
        assert!(lines.iter().all(|line| !line.contains(secret)), "{secret} logged: {lines:?}");
    }
    let slow = lines.iter().find(|line| line.contains("slow request")).unwrap();
    assert!(slow.contains("request{request.id=access-test-0001 project.id=\"active\"}"), "{slow}");

    // PHP's answer is marked, so it is told from the line PHP writes.
    let (php, _) = fake_php();
    let api = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.access_log = enabled;
        config.fallback = Some(php);
        config.routes_disabled = vec!["users".to_owned()];
    })
    .await;
    let before = captured.lines().len();
    let answer = call(&api, "GET", "/v1/users", &headers).await;
    assert_eq!(answer.status().as_u16(), 200);
    let lines = captured.lines().split_off(before);
    let access: Vec<&String> = lines.iter().filter(|line| line.contains(" access ")).collect();
    assert_eq!(access.len(), 1, "{lines:?}");
    assert!(access[0].contains("forwarded=true") && access[0].contains("http.route=\"/v1/users\""), "{}", access[0]);
    // Declined before its key was resolved: PHP's own line names the credential.
    assert!(access[0].contains("auth.scheme=\"unknown\"") && !access[0].contains("key.id"), "{}", access[0]);
    assert!(access[0].contains("http.response.body.size=12"), "{}", access[0]);

    remove_databases("access");
}

/// Without `_APP_RUST_ACCESS_LOG` nothing is logged per request, and the lines that are carry no
/// request span: the text output is as it was.
#[utopia_async::test]
async fn without_the_access_log_the_output_is_unchanged() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("no-access", &*telemetry).await;
    let platform = platform(&pools, telemetry.clone(), Duration::from_nanos(1), |config| {
        config.access_log = None;
        config.log_format = appwrite_core::config::LogFormat::Text;
    })
    .await;

    get(&platform, "/v1/users").await;

    let lines = captured.lines();
    assert!(lines.iter().all(|line| !line.contains(" access ")), "{lines:?}");
    let slow = lines.iter().find(|line| line.contains("slow request")).unwrap();
    assert!(!slow.contains("request{"), "{slow}");

    remove_databases("no-access");
}

/// `GET /v1/whoami`: open to guests (`public`), so a guest's read succeeds.
struct Whoami;

impl Module for Whoami {
    fn name(&self) -> &'static str {
        "whoami"
    }

    fn routes(&self) -> Vec<Route> {
        vec![appwrite_core::route! {
            utopia_http::Method::GET, "/v1/whoami",
            namespace: "whoami",
            name: "getWhoami",
            sdk: "get",
            scopes: &["public"],
            groups: &[Group::Api],
            labels: Labels::NONE,
            action: whoami,
        }]
    }
}

async fn whoami(_context: &mut Context) -> appwrite_core::Result<Response> {
    Ok(Response::with_body(utopia_http::StatusCode::OK, "application/json", r#"{"whoami":"guest"}"#))
}

/// The access lines `run` writes.
async fn access_lines(captured: &Captured, run: impl std::future::Future<Output = ()>) -> Vec<String> {
    let before = captured.lines().len();
    run.await;
    captured.lines().split_off(before).into_iter().filter(|line| line.contains(" access ")).collect()
}

/// The access line names the credential that authenticated the request, not the headers it
/// carried, with its body sizes and the trace ID of a valid `traceparent`. Only a successful
/// `GET` a credential authenticated is sampled: a guest's is always written.
#[utopia_async::test]
async fn the_access_log_names_the_credential_and_samples_only_authenticated_reads() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("access-auth", &*telemetry).await;
    let sampled = |rate: f64| Some(appwrite_core::config::AccessLog { sample_authenticated_2xx_get: rate });
    let none = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.access_log = sampled(0.0);
    })
    .await
    .module(&Whoami);
    let all = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.access_log = sampled(1.0);
    })
    .await
    .module(&Whoami);
    let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
    let traceparent = format!("00-{trace}-00f067aa0ba902b7-01");
    let guest = [("host", "localhost"), ("x-appwrite-project", "active"), ("traceparent", traceparent.as_str())];
    let keyed = [("host", "localhost"), ("x-appwrite-project", "active"), ("x-appwrite-key", KEY)];

    // A guest's successful read is written, even with none sampled.
    let mut body_size = 0;
    let lines = access_lines(&captured, async {
        let answer = call(&none, "GET", "/v1/whoami?token=query-secret", &guest).await;
        assert_eq!(answer.status().as_u16(), 200);
        body_size = answer.body_size();
    })
    .await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(body_size > 0);
    for field in [
        "http.route=\"/v1/whoami\"",
        "http.response.status_code=200",
        "auth.scheme=\"none\"",
        "auth.credentials=\"none\"",
        &format!("trace_id=\"{trace}\""),
        "http.request.body.size=0",
        &format!("http.response.body.size={body_size}"),
    ] {
        assert!(lines[0].contains(field), "{field} is not in {}", lines[0]);
    }
    assert!(!lines[0].contains("key.id") && !lines[0].contains("query-secret"), "{}", lines[0]);

    // A session header that resolves no user is a guest's read: written.
    let mut session = guest.to_vec();
    session.push(("x-appwrite-session", "not-a-session"));
    let lines = access_lines(&captured, async {
        assert_eq!(call(&none, "GET", "/v1/whoami", &session).await.status().as_u16(), 200);
    })
    .await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("auth.scheme=\"none\"") && lines[0].contains("auth.credentials=\"session\""),
        "{}",
        lines[0]
    );
    assert!(!lines[0].contains("not-a-session"), "{}", lines[0]);

    // A read the key authenticated is sampled: none of them at 0, all at 1.
    let lines = access_lines(&captured, async {
        assert_eq!(call(&none, "GET", "/v1/whoami", &keyed).await.status().as_u16(), 200);
    })
    .await;
    assert!(lines.is_empty(), "{lines:?}");
    let lines = access_lines(&captured, async {
        assert_eq!(call(&all, "GET", "/v1/whoami", &keyed).await.status().as_u16(), 200);
    })
    .await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    for field in ["auth.scheme=\"key\"", "key.type=\"standard\"", "key.id=\"active-key\"", "auth.credentials=\"key\""] {
        assert!(lines[0].contains(field), "{field} is not in {}", lines[0]);
    }
    // No traceparent, or an invalid one: no trace ID.
    assert!(!lines[0].contains("trace_id"), "{}", lines[0]);
    let mut invalid = keyed.to_vec();
    invalid.push(("traceparent", "00-00000000000000000000000000000000-00f067aa0ba902b7-01"));
    let lines = access_lines(&captured, async {
        call(&all, "GET", "/v1/whoami", &invalid).await;
    })
    .await;
    assert!(lines.len() == 1 && !lines[0].contains("trace_id"), "{lines:?}");

    // A write the key authenticated is always written, with the size of the body it sent.
    let mut json = keyed.to_vec();
    json.push(("content-type", "application/json"));
    let body = r#"{"userId":"unique()","email":"someone@example.com","password":"a-password-1"}"#;
    let lines = access_lines(&captured, async {
        call_with(&none, "POST", "/v1/users", &json, body).await;
    })
    .await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains(&format!("http.request.body.size={}", body.len())), "{}", lines[0]);
    assert!(lines[0].contains("auth.scheme=\"key\"") && lines[0].contains("key.id=\"active-key\""), "{}", lines[0]);

    for secret in [KEY, "a-password-1", "someone@example.com", "query-secret"] {
        assert!(captured.lines().iter().all(|line| !line.contains(secret)), "{secret} logged");
    }

    remove_databases("access-auth");
}

/// `GET /v1/storage/buckets/:bucketId/files/:fileId`: a route whose path names a container.
struct Files;

impl Module for Files {
    fn name(&self) -> &'static str {
        "files"
    }

    fn routes(&self) -> Vec<Route> {
        vec![appwrite_core::route! {
            utopia_http::Method::GET, "/v1/storage/buckets/:bucketId/files/:fileId",
            namespace: "files",
            name: "getFile",
            sdk: "get",
            scopes: &["public"],
            groups: &[Group::Api],
            labels: Labels::NONE,
            action: whoami,
        }]
    }
}

/// A request refused before dispatch (its route switched off, or a replay sent to a live
/// process) still names its route and the containers its path names, never the file's ID.
#[utopia_async::test]
async fn an_early_refusal_s_access_line_names_the_containers() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _logging = tracing::subscriber::set_default(subscriber);

    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("access-refused", &*telemetry).await;
    let api = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.access_log = Some(appwrite_core::config::AccessLog { sample_authenticated_2xx_get: 1.0 });
        config.routes_disabled = vec!["GET /v1/storage/buckets/:bucketId/files/:fileId".to_owned()];
    })
    .await
    .module(&Files);
    let headers = [("host", "localhost"), ("x-appwrite-project", "active")];

    let lines = access_lines(&captured, async {
        call(&api, "GET", "/v1/storage/buckets/bucket-1/files/file-secret-1", &headers).await;
    })
    .await;

    assert_eq!(lines.len(), 1, "{lines:?}");
    for field in [
        "http.route=\"/v1/storage/buckets/:bucketId/files/:fileId\"",
        "http.response.status_code=405",
        "bucket.id=\"bucket-1\"",
        "error.type=\"general_not_implemented\"",
    ] {
        assert!(lines[0].contains(field), "{field} is not in {}", lines[0]);
    }
    assert!(!lines[0].contains("file-secret-1"), "never a file's ID: {}", lines[0]);

    // A live process refuses a request marked as a replay the same way, before dispatch.
    let live = platform(&pools, telemetry.clone(), Duration::from_secs(3600), |config| {
        config.access_log = Some(appwrite_core::config::AccessLog { sample_authenticated_2xx_get: 1.0 });
    })
    .await
    .module(&Files);
    let replay = [
        ("host", "localhost"),
        ("x-appwrite-project", "active"),
        ("content-type", appwrite_core::shadow::REPLAY_CONTENT_TYPE),
    ];
    let lines = access_lines(&captured, async {
        call(&live, "GET", "/v1/storage/buckets/bucket-2/files/file-secret-2", &replay).await;
    })
    .await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    for field in [
        "http.route=\"/v1/storage/buckets/:bucketId/files/:fileId\"",
        "bucket.id=\"bucket-2\"",
        "error.type=\"general_not_implemented\"",
    ] {
        assert!(lines[0].contains(field), "{field} is not in {}", lines[0]);
    }
    assert!(!lines[0].contains("file-secret-2"), "never a file's ID: {}", lines[0]);

    remove_databases("access-refused");
}
