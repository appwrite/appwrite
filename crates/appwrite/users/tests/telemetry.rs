//! The API's metrics and slow-request log (`appwrite_core::telemetry`) end to end: a Users read
//! records `http.server.request.duration` under its route and status and the size it sent,
//! leaves no request active, and, past the slow-request threshold, is logged
//! once with its route, project, status and the pool time it spent, in all and for each pool.
//! A request no route matches is recorded without a route.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BoxFuture, Context, DefaultHooks, Finished, Hooks, Platform, State};
use bytes::Bytes;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Document, Value};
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
    with_hooks(pools, telemetry, slow, Arc::new(DefaultHooks), configure).await
}

async fn with_hooks(
    pools: &HashMap<String, Connections>,
    telemetry: Arc<dyn Telemetry>,
    slow: Duration,
    hooks: Arc<dyn Hooks>,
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
    let state = State::with_backends(config, hooks, None, backends).await.unwrap().with_telemetry(telemetry);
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

/// A PHP API answering every request with a `200` of 12 bytes. Returns its endpoint.
fn fake_php() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
                line.clear();
            }
            let answer = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 12\r\n\
                connection: close\r\n\r\n{\"php\":true}";
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    endpoint
}

/// A request PHP serves in Rust's place (`_APP_RUST_FALLBACK_ENDPOINT`) is recorded with PHP's
/// status and size, under the route Rust matched.
#[utopia_async::test]
async fn a_fallback_is_recorded_as_php_answered_it() {
    let telemetry = Arc::new(MemoryTelemetry::new());
    let pools = pools("fallback", &*telemetry).await;
    let php = fake_php();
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

/// Stage a response after authentication. Exercise the real Users routes and shutdown
/// accounting without creating accounts or signing tokens.
#[derive(Default)]
struct UsageFixture(utopia_async::sync::Notify);

impl Hooks for UsageFixture {
    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            match context.request.header_or_empty("x-fixture") {
                "console" => context.project = context.state.projects.console(),
                "owner" => context.roles.push("owner".into()),
                "disabled" => context.key.as_mut().unwrap().disabled_metrics.push("network.requests".into()),
                "ok" => {
                    context.send(context.ok(&()));
                    return Ok(());
                }
                _ => {}
            }
            context.send(context.created(&()));
            Ok(())
        })
    }

    fn shutdown<'a>(&'a self, _: &'a Finished) -> BoxFuture<'a, ()> {
        Box::pin(async move { self.0.notify_one() })
    }
}

#[utopia_async::test]
async fn users_usage_decisions_are_opt_in_and_bounded() {
    const FLAG: &str = "_APP_FRA_RUST_USERS_USAGE_DECISIONS";
    const CHILD: &str = "APPWRITE_TEST_USAGE_CHILD";
    const NAME: &str = "users.rust.usage.decisions";

    // State reads the environment at registration. Never mutate it in the shared test process.
    let Ok(mode) = std::env::var(CHILD) else {
        for mode in ["unset", "enabled"] {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child.args(["--exact", "users_usage_decisions_are_opt_in_and_bounded"]).env(CHILD, mode).env_remove(FLAG);
            if mode == "enabled" {
                child.env(FLAG, mode);
            }
            let output = child.output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed"),
                "{mode}: {stdout} {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        return;
    };

    let pools = scoped_pools("usage", &MemoryTelemetry::new(), &["users.read", "users.write"]).await;
    for stats in [true, false] {
        let telemetry = Arc::new(MemoryTelemetry::new());
        let hooks = Arc::new(UsageFixture::default());
        let platform = with_hooks(&pools, telemetry.clone(), Duration::ZERO, hooks.clone(), |config| {
            config.region = "fra".into();
            config.telemetry_service = "appwrite-rust-live".into();
            config.usage_stats = stats;
            config.geo_endpoint = None;
        })
        .await;
        let enabled = mode == "enabled";
        assert_eq!(platform.state().users_usage_decisions.is_some(), enabled);

        let mut service = platform.into_service();
        for (method, path, operation) in [
            ("POST", "/v1/users", "create"),
            ("POST", "/v1/users/u1/jwts", "jwt"),
            ("POST", "/v1/users/md5", ""),
            ("GET", "/v1/users", ""),
        ] {
            for (fixture, label) in [
                ("ordinary", "attempted"),
                ("owner", "privileged"),
                ("disabled", "filtered"),
                ("console", "console"),
                ("ok", ""),
            ] {
                if fixture != "ordinary" && (!enabled || operation.is_empty()) {
                    continue;
                }
                let headers = [
                    ("host", "localhost"),
                    ("x-appwrite-project", "active"),
                    ("x-appwrite-key", KEY),
                    ("x-fixture", fixture),
                ];
                let before = telemetry.points(Kind::Counter, NAME).unwrap_or_default().len();
                std::future::poll_fn(|cx| service.poll_ready(cx)).await.unwrap();
                let request = utopia_http::Request::new(method, path, headers, Bytes::new());
                let response = service.call(request).await.unwrap().into_http();
                assert_eq!(response.status().as_u16(), if fixture == "ok" { 200 } else { 201 });
                utopia_async::timeout(Duration::from_secs(30), hooks.0.notified()).await.unwrap();

                let points = telemetry.points(Kind::Counter, NAME).unwrap_or_default();
                if !enabled || operation.is_empty() || label.is_empty() {
                    assert_eq!(points.len(), before);
                    continue;
                }
                let decision = if stats || fixture == "console" { label } else { "stats_off_early" };
                assert_eq!(points.len(), before + 1);
                let point = &points[before];
                assert_eq!(point.value.as_f64(), 1.0);
                assert_eq!(point.attributes.len(), 2);
                for (name, value) in [("operation", operation), ("decision", decision)] {
                    assert!(point.attributes.contains(&(name.into(), value.into())), "{point:?}");
                }
            }
        }
    }
    remove_databases("usage");
}
