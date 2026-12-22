//! `GET /v1/users` end to end: the user its cursor names is read to order the list, so none of the
//! user sub-queries runs for it, and the list after it is what the cursor selects; the page and its
//! total are read at once; a project's lists share a configurable fraction of its pool.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::config::{Config, project_share_percent};
use appwrite_core::database::{Connections, Databases, Project, filters};
use appwrite_core::platform::{Backends, Context, Hooks, Platform, State};
use bytes::Bytes;
use http_body_util::BodyExt;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::event::Domain;
use utopia_database::{Attribute, Collection, Database, Document, Value};
use utopia_telemetry::{Kind, MemoryTelemetry};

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

/// The SQLite file of database `name` for test `test`.
fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-cursor-{}-{test}-{name}.sqlite", std::process::id()))
}

fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

fn collection(id: &str, attributes: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap()
}

fn document(pairs: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    for (key, value) in pairs {
        document.put(*key, value.clone());
    }
    document
}

/// A `users` attribute `filter` fills.
fn sub_query(key: &str, filter: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 16384);
    attribute.filters.push(filter.to_owned());
    attribute
}

/// The platform database (`console`), with projects `p1` and `p2` and a key of each that reads
/// users, and the projects' database (`database_db_main`), with, for each, users `u1` to `u3`, whose `sessions` and
/// `targets` are sub-queries, and a session and a target of each.
async fn pools(test: &str) -> HashMap<String, Connections> {
    pools_of(test, 1).await
}

/// [`pools`] of `size` connections each.
async fn pools_of(test: &str, size: usize) -> HashMap<String, Connections> {
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = database_file(test, name);
        let _ = std::fs::remove_file(&path);
        let path = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            name,
            size,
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
    let attributes = vec![
        Attribute::string("name", 128),
        Attribute::string("database", 256),
        Attribute::string("region", 128),
        sub_query("keys", "subQueryKeys"),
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
    for id in ["p1", "p2"] {
        let project = document(&[
            ("$id", Value::from(id)),
            ("name", Value::from("Cursor")),
            ("database", Value::from("database_db_main")),
            ("region", Value::from("default")),
        ]);
        let project = platform.create_document("projects", project).await.unwrap();
        let sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
        let key = document(&[
            ("$id", Value::from(format!("key-{id}").as_str())),
            ("resourceType", Value::from("projects")),
            ("resourceInternalId", Value::from(sequence.as_str())),
            ("name", Value::from("Server")),
            ("secret", Value::from(KEY)),
            ("scopes", utopia_database::value::list([Value::from("users.read")])),
            ("sdks", utopia_database::value::list(Vec::<Value>::new())),
        ]);
        platform.create_document("keys", key).await.unwrap();

        let mut owner = Project::empty();
        owner.id = id.to_owned();
        owner.sequence = sequence;
        owner.database = "database_db_main".to_owned();
        let project = databases.project(&owner, Databases::unchecked()).unwrap();
        project.create(None).await.unwrap();
        let attributes = vec![
            Attribute::string("name", 128),
            Attribute::string("email", 320),
            Attribute::string("search", 16384),
            sub_query("sessions", "subQuerySessions"),
            sub_query("targets", "subQueryTargets"),
        ];
        let search = vec![utopia_database::Index::fulltext("_key_search", ["search"])];
        let users = Collection::create("users", "users", attributes, search, None, false, Default::default()).unwrap();
        project.create_collection(users).await.unwrap();
        for owned in ["sessions", "targets"] {
            let mut attributes = vec![Attribute::string("userInternalId", 64)];
            if owned == "targets" {
                attributes.push(Attribute::string("userId", 64));
            }
            project.create_collection(collection(owned, attributes)).await.unwrap();
        }
        for user_id in ["u1", "u2", "u3"] {
            let email = format!("{user_id}@example.com");
            let name = if user_id == "u3" { "missing@example.com" } else { user_id };
            let user = document(&[
                ("$id", Value::from(user_id)),
                ("name", Value::from(name)),
                ("email", Value::from(email.as_str())),
                ("search", Value::from(format!("{user_id} {email} {name}").as_str())),
            ]);
            let user = project.create_document("users", user).await.unwrap();
            let sequence = user.sequence().map(utopia_database::value::to_text).unwrap_or_default();
            for owned in ["sessions", "targets"] {
                let mut of_user = document(&[("userInternalId", Value::from(sequence.as_str()))]);
                if owned == "targets" {
                    of_user.put("$id", Value::from(format!("target-{user_id}").as_str()));
                    of_user.put("userId", Value::from(user_id));
                }
                project.create_document(owned, of_user).await.unwrap();
            }
        }
    }
    pools
}

/// Records the collections a request's database finds documents in.
#[derive(Default)]
struct Finds(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Finds {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        if let Domain::DocumentFound { collection, .. } = event {
            self.0.lock().unwrap().push(collection.clone());
        }
        Ok(())
    }
}

/// Holds the page of `users` back until its total is counted, for at most a second: the
/// page sees the count only when the two are read at once.
#[derive(Default)]
struct Overlap {
    counted: utopia_async::sync::Notify,
    overlapped: AtomicBool,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Overlap {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        match event {
            Domain::DocumentCounted { collection, .. } if collection == "users" => self.counted.notify_one(),
            Domain::DocumentFound { collection, .. } if collection == "users" => {
                let counted = utopia_async::timeout(Duration::from_secs(1), self.counted.notified()).await;
                self.overlapped.store(counted.is_ok(), Ordering::SeqCst);
            }
            _ => {}
        }
        Ok(())
    }
}

struct Watching<T>(Arc<T>);

impl<T: utopia_database::hook::Lifecycle + 'static> Hooks for Watching<T> {
    fn database(&self, _context: &Context, db: &Database) -> appwrite_core::Result<()> {
        db.add_hook(utopia_database::database::Hook::lifecycle(self.0.clone()))
            .map(drop)
            .map_err(|e| appwrite_core::Error::internal(e.to_string()))
    }
}

/// The Users service over `pools`, its databases watched by `hook`.
async fn platform<T: utopia_database::hook::Lifecycle + 'static>(
    pools: &HashMap<String, Connections>,
    hook: Arc<T>,
) -> Platform {
    platform_with(pools, Arc::new(Watching(hook)), Arc::new(MemoryTelemetry::new()), Config::from_env()).await
}

/// The Users service over `pools` with the edition's `hooks`, recording into `telemetry`.
async fn platform_with(
    pools: &HashMap<String, Connections>,
    hooks: Arc<dyn Hooks>,
    telemetry: Arc<MemoryTelemetry>,
    mut config: Config,
) -> Platform {
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = Duration::ZERO;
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

/// `GET /v1/users` in project `p1` with `query`: the status and the body.
async fn list(platform: &Platform, query: &str) -> (u16, serde_json::Value) {
    list_of(platform, "p1", query).await
}

/// [`list`] in `project`.
async fn list_of(platform: &Platform, project: &str, query: &str) -> (u16, serde_json::Value) {
    get(platform, project, &format!("/v1/users?{query}")).await
}

async fn get(platform: &Platform, project: &str, path: &str) -> (u16, serde_json::Value) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [("host", "localhost"), ("x-appwrite-project", project), ("x-appwrite-key", KEY)];
    let request = utopia_http::Request::new("GET", path, headers, Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

#[utopia_async::test]
async fn target_reads_stay_scoped_to_the_requested_user() {
    let pools = pools("target-reads").await;
    let platform = platform(&pools, Arc::new(Finds::default())).await;
    let path = "/v1/users/u1/targets";
    let (status, page) = get(&platform, "p1", path).await;
    assert_eq!(status, 200);
    assert_eq!(page["total"], 1);
    assert_eq!(page["targets"].as_array().unwrap().len(), 1);
    assert_eq!(page["targets"][0]["$id"], "target-u1");

    let (status, target) = get(&platform, "p1", &format!("{path}/target-u1")).await;
    assert_eq!(status, 200);
    assert_eq!(target, page["targets"][0]);
    let (status, error) = get(&platform, "p1", &format!("{path}/target-u2")).await;
    assert_eq!(status, 404);
    assert_eq!(error["type"], "user_target_not_found");

    let (status, page) = get(&platform, "p1", &format!("{path}?total=false")).await;
    assert_eq!(status, 200);
    assert_eq!(page["total"], 0);
    assert_eq!(page["targets"][0]["$id"], "target-u1");

    let cursor = "queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22target-u1%22%5D%7D";
    let (status, page) = get(&platform, "p1", &format!("{path}?{cursor}")).await;
    assert_eq!(status, 200);
    assert_eq!(page["total"], 1);
    assert!(page["targets"].as_array().unwrap().is_empty());
    remove_databases("target-reads");
}

#[utopia_async::test]
async fn the_cursor_of_a_users_list_is_read_without_the_user_sub_queries() {
    let pools = pools("cursor").await;
    let finds = Arc::new(Finds::default());
    let platform = platform(&pools, finds.clone()).await;

    // queries[]={"method":"cursorAfter","values":["u1"]}
    let cursor = "queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22u1%22%5D%7D";
    let (status, body) = list(&platform, cursor).await;

    assert_eq!(status, 200, "{body}");
    let users = body["users"].as_array().unwrap();
    assert_eq!(users.iter().map(|u| u["$id"].as_str().unwrap()).collect::<Vec<_>>(), ["u2", "u3"], "{body}");
    assert!(users.iter().all(|u| u["targets"].as_array().unwrap().len() == 1), "{body}");
    assert_eq!(users[0]["targets"][0]["$id"], "target-u2");
    assert_eq!(users[1]["targets"][0]["$id"], "target-u3");
    // The list's users, and their targets read for all of them at once.
    assert_eq!(*finds.0.lock().unwrap(), ["users", "targets"]);

    let missing = "queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22nobody%22%5D%7D";
    let (status, body) = list(&platform, missing).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["type"], "general_cursor_not_found", "{body}");
    assert_eq!(body["message"], "User 'nobody' for the 'cursor' value not found.", "{body}");

    remove_databases("cursor");
}

#[utopia_async::test]
async fn a_complete_email_matches_only_the_users_email() {
    let pools = pools("email").await;
    let platform = platform(&pools, Arc::new(Finds::default())).await;

    let (status, body) = list(&platform, "search=U2%40Example.com").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], 1);
    assert_eq!(body["users"][0]["$id"], "u2");

    // This address appears in another user's name. A miss must not retry full-text search.
    let (status, body) = list(&platform, "search=missing%40example.com").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], 0);
    assert_eq!(body["users"], serde_json::json!([]));

    remove_databases("email");
}

#[utopia_async::test]
async fn a_users_list_counts_its_total_while_it_reads_the_page() {
    // A quarter of 8 connections: one for the page and one for the total.
    let pools = pools_of("total", 8).await;
    let overlap = Arc::new(Overlap::default());
    let platform = platform(&pools, overlap.clone()).await;

    let (status, body) = list(&platform, "").await;

    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], 3, "{body}");
    assert_eq!(body["users"].as_array().unwrap().len(), 3, "{body}");
    assert!(overlap.overlapped.load(Ordering::SeqCst), "the total was counted only after the page was read");

    // A search, with the same room: one connection at a time.
    let (status, body) = list(&platform, "search=u2").await;

    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], 1, "{body}");
    assert_eq!(body["users"][0]["$id"], "u2", "{body}");
    assert!(!overlap.overlapped.load(Ordering::SeqCst), "a search read its page and its total at once");

    let (status, body) = list(&platform, "total=false").await;
    assert_eq!(status, 200);
    assert_eq!(body["total"], 0);
    assert_eq!(body["users"].as_array().unwrap().len(), 3);

    remove_databases("total");
}

/// Holds each page of `users` project `p1` reads back until let go, with a connection of the pool
/// as a slow statement would, and counts those reached.
struct Slow {
    pool: Connections,
    reached: AtomicUsize,
    go: utopia_async::sync::Semaphore,
}

impl Slow {
    fn new(pools: &HashMap<String, Connections>) -> Arc<Self> {
        let pool = pools["database_db_main"].clone();
        Arc::new(Slow { pool, reached: AtomicUsize::new(0), go: utopia_async::sync::Semaphore::new(0) })
    }

    fn reached(&self) -> usize {
        self.reached.load(Ordering::SeqCst)
    }
}

struct SlowIn(Arc<Slow>);

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for SlowIn {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        if let Domain::DocumentFound { collection, .. } = event
            && collection == "users"
        {
            let connection = self.0.pool.pool.pop().await.unwrap();
            self.0.reached.fetch_add(1, Ordering::SeqCst);
            self.0.go.acquire().await.unwrap().forget();
            connection.reclaim();
        }
        Ok(())
    }
}

/// Slows the lists of `p1` alone.
struct SlowProject(Arc<Slow>);

impl Hooks for SlowProject {
    fn database(&self, context: &Context, db: &Database) -> appwrite_core::Result<()> {
        if context.project.id != "p1" {
            return Ok(());
        }
        db.add_hook(utopia_database::database::Hook::lifecycle(Arc::new(SlowIn(self.0.clone()))))
            .map(drop)
            .map_err(|e| appwrite_core::Error::internal(e.to_string()))
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        utopia_async::sleep(Duration::from_millis(10)).await;
    }
    panic!("never: {what}");
}

/// The lists that waited and that timed out waiting (`project.share.waits`).
fn waits(telemetry: &MemoryTelemetry) -> (f64, f64) {
    let points = telemetry.points(Kind::Counter, "project.share.waits").unwrap_or_default();
    let of = |outcome: &str| {
        let of_outcome = points.iter().filter(|point| {
            let attributes: Vec<_> = point.attributes.iter().map(|(k, v)| (k.to_string(), format!("{v:?}"))).collect();
            assert!(attributes.iter().all(|(k, _)| ["http.route", "outcome"].contains(&k.as_str())), "{attributes:?}");
            attributes.iter().any(|(k, v)| k == "outcome" && v.contains(outcome))
        });
        of_outcome.map(|point| point.value.as_f64()).sum()
    };
    (of("waited"), of("timeout"))
}

/// Six slow lists share four connections. Raising the percentage admits a second
/// list without growing the pool or blocking a different project.
#[utopia_async::test]
async fn a_project_with_slow_lists_leaves_the_pool_to_the_others() {
    let read = |value: &str| {
        project_share_percent(&|name| {
            assert_eq!(name, "_APP_RUST_DB_PROJECT_SHARE_PERCENT");
            Some(value.to_owned())
        })
    };
    let mut config = Config::from_env();
    assert_eq!(config.db_project_share_percent, project_share_percent(&|name| std::env::var(name).ok()));
    config.db_project_share_percent = project_share_percent(&|_| None);
    assert_eq!(config.db_project_share_percent, 25);
    for invalid in ["", "0", "-1", "100", "3.5", "invalid"] {
        assert_eq!(read(invalid), 25);
    }
    assert_eq!((read("1"), read("99")), (1, 99));
    check_share("share", config.clone(), 1).await;
    config.db_project_share_percent = read(" 50 ");
    assert_eq!(config.db_project_share_percent, 50);
    check_share("half", config, 2).await;
}

async fn check_share(name: &str, config: Config, admitted: usize) {
    let pools = pools_of(name, 4).await;
    let slow = Slow::new(&pools);
    let telemetry = Arc::new(MemoryTelemetry::new());
    let platform = platform_with(&pools, Arc::new(SlowProject(slow.clone())), telemetry.clone(), config).await;

    let lists: Vec<_> = (0..6)
        .map(|_| {
            let platform = platform.clone();
            utopia_async::spawn(async move { list(&platform, "total=false").await.0 })
        })
        .collect();
    let waiting = (6 - admitted) as f64;
    until("excess lists wait", || slow.reached() == admitted && waits(&telemetry).0 == waiting).await;

    let (status, body) = list_of(&platform, "p2", "").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], 3, "{body}");
    assert_eq!(slow.reached(), admitted, "a list past the project's share read");

    until("excess lists time out", || waits(&telemetry) == (waiting, waiting)).await;
    slow.go.add_permits(admitted);
    let mut statuses = Vec::new();
    for list in lists {
        statuses.push(list.await.unwrap());
    }
    statuses.sort_unstable();
    assert_eq!(&statuses[..admitted], vec![200; admitted]);
    assert_eq!(&statuses[admitted..], vec![500; 6 - admitted]);

    remove_databases(name);
}

/// A list whose client leaves while its statement runs keeps its share until the statement ends;
/// one whose client leaves while it waits never reads.
#[utopia_async::test]
async fn a_list_left_by_its_client_keeps_its_share_until_its_statement_ends() {
    let pools = pools_of("left", 4).await;
    let slow = Slow::new(&pools);
    let telemetry = Arc::new(MemoryTelemetry::new());
    let platform =
        platform_with(&pools, Arc::new(SlowProject(slow.clone())), telemetry.clone(), Config::from_env()).await;
    let reading = || {
        let platform = platform.clone();
        utopia_async::spawn(async move { list(&platform, "total=false").await.0 })
    };

    let running = reading();
    until("the list reads", || slow.reached() == 1).await;
    let queued = reading();
    until("the next one waits", || waits(&telemetry).0 == 1.0).await;
    for left in [running, queued] {
        left.abort();
        assert!(left.await.is_err());
    }

    assert_eq!(list(&platform, "total=false").await.0, 500, "the share was given back before the statement ended");
    assert_eq!(slow.reached(), 1);

    slow.go.add_permits(2);
    assert_eq!(list(&platform, "total=false").await.0, 200);
    assert_eq!(slow.reached(), 2, "the list that left the queue read");
    assert_eq!(waits(&telemetry).1, 1.0);

    remove_databases("left");
}
